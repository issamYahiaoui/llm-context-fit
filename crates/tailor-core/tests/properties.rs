//! Property tests for the three guarantees in the spec:
//! output never exceeds the budget, pinned messages are never dropped or changed,
//! and truncated JSON always parses. Each runs on conversations in the OpenAI format and in
//! the Anthropic format (`tool_use` and `tool_result` content blocks).

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use tailor_core::domain::message::{REPLY_OVERHEAD, conversation_tokens, groups};
use tailor_core::{CharEstimate, FitError, Message, Policy, Strategy as Step, Summarizer, TextMode, TokenCounter, fit};

fn leaf() -> impl proptest::strategy::Strategy<Value = Value> {
    prop_oneof![
        any::<i64>().prop_map(Value::from),
        any::<bool>().prop_map(Value::from),
        "[a-zA-Z .!?é日]{0,60}".prop_map(Value::from),
        Just(Value::Null),
    ]
}

fn json_value() -> impl proptest::strategy::Strategy<Value = Value> {
    leaf().prop_recursive(4, 200, 30, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..30).prop_map(Value::Array),
            prop::collection::vec(("[a-z_]{1,10}", inner), 0..20)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

fn tool_content() -> impl proptest::strategy::Strategy<Value = String> {
    prop_oneof![
        "([A-Z][a-z ]{0,40}[.!?] ){0,30}".prop_map(|s| Value::String(s).to_string()),
        json_value().prop_map(|v| v.to_string()),
        json_value().prop_map(|v| serde_json::to_string_pretty(&v).unwrap()),
        "([A-Z][a-z ]{0,40}[.!?] ){0,30}",
        "([a-z:0-9 ]{0,40}\n){0,40}",
    ]
}

#[derive(Debug, Clone)]
enum Turn {
    User(String, bool),
    Assistant(String),
    Tools(Vec<String>),
}

fn turn() -> impl proptest::strategy::Strategy<Value = Turn> {
    prop_oneof![
        ("[a-z ]{1,80}", prop::bool::weighted(0.1)).prop_map(|(t, p)| Turn::User(t, p)),
        "[a-z .]{1,120}".prop_map(Turn::Assistant),
        prop::collection::vec(tool_content(), 1..4).prop_map(Turn::Tools),
    ]
}

#[derive(Debug, Clone, Copy)]
enum Format {
    OpenAi,
    Anthropic,
}

/// Anthropic tool results: string content, or a list holding one text part.
fn anthropic_results(t: usize, results: Vec<String>) -> Value {
    let blocks: Vec<Value> = results
        .into_iter()
        .enumerate()
        .map(|(r, text)| {
            let content = if r % 2 == 0 { json!(text) } else { json!([{"type": "text", "text": text}]) };
            json!({"type": "tool_result", "tool_use_id": format!("c{t}_{r}"), "content": content})
        })
        .collect();
    json!({"role": "user", "content": blocks})
}

/// Builds a conversation; every message carries a unique `id` field so it can be traced.
fn build(format: Format, system: bool, turns: Vec<Turn>) -> Vec<Message> {
    let mut out: Vec<Value> = Vec::new();
    if system {
        out.push(json!({"role": "system", "content": "Be brief."}));
    }
    for (t, turn) in turns.into_iter().enumerate() {
        match turn {
            Turn::User(text, pinned) => out.push(json!({"role": "user", "content": text, "pinned": pinned})),
            Turn::Assistant(text) => out.push(json!({"role": "assistant", "content": text})),
            Turn::Tools(results) if matches!(format, Format::Anthropic) => {
                let uses: Vec<Value> = (0..results.len())
                    .map(|r| json!({"type": "tool_use", "id": format!("c{t}_{r}"), "name": "f", "input": {}}))
                    .collect();
                out.push(json!({"role": "assistant", "content": uses}));
                out.push(anthropic_results(t, results));
            }
            Turn::Tools(results) => {
                let calls: Vec<Value> = (0..results.len())
                    .map(|r| json!({"id": format!("c{t}_{r}"), "type": "function", "function": {"name": "f", "arguments": "{}"}}))
                    .collect();
                out.push(json!({"role": "assistant", "content": null, "tool_calls": calls}));
                for (r, content) in results.into_iter().enumerate() {
                    out.push(json!({"role": "tool", "tool_call_id": format!("c{t}_{r}"), "content": content}));
                }
            }
        }
    }
    for (i, m) in out.iter_mut().enumerate() {
        m["id"] = json!(i);
    }
    serde_json::from_value(Value::Array(out)).unwrap()
}

fn id(m: &Message) -> u64 {
    m.extra["id"].as_u64().unwrap()
}

fn is_pinned(policy: &Policy, input: &[Message], i: usize) -> bool {
    let last_user = input.iter().rposition(|m| m.role == "user" && !m.is_tool_result());
    input[i].pinned
        || (policy.pin_system && input[i].role == "system")
        || (policy.pin_last_user && Some(i) == last_user)
        || kept_by_count(policy, input, i)
}

/// Whether `keep_first_n` or `keep_last_n` keeps message `i`, directly or through its tool group.
fn kept_by_count(policy: &Policy, input: &[Message], i: usize) -> bool {
    let conversation: Vec<usize> = (0..input.len()).filter(|&j| input[j].role != "system").collect();
    let first = conversation.iter().take(policy.keep_first_n);
    let last = conversation.iter().rev().take(policy.keep_last_n);
    let group = groups(input).into_iter().find(|g| g.contains(&i)).expect("every message is in a group");
    first.chain(last).any(|j| group.contains(j))
}

/// Tokens left if every group without a pinned member were dropped.
fn pinned_floor(policy: &Policy, input: &[Message], counter: &dyn TokenCounter) -> usize {
    REPLY_OVERHEAD
        + groups(input)
            .into_iter()
            .filter(|g| g.clone().any(|i| is_pinned(policy, input, i)))
            .flat_map(|g| g.map(|i| input[i].tokens(counter)))
            .sum::<usize>()
}

/// The call ids a tool result answers, in either format.
fn result_ids(m: &Message) -> Vec<String> {
    match &m.tool_call_id {
        Some(id) => vec![id.clone()],
        None => m
            .content
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b.get("tool_use_id")?.as_str().map(str::to_owned))
            .collect(),
    }
}

fn formats() -> impl proptest::strategy::Strategy<Value = Format> {
    prop_oneof![Just(Format::OpenAi), Just(Format::Anthropic)]
}

struct Echo;
impl Summarizer for Echo {
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> Result<String, String> {
        Ok(format!("Summary of {} messages. ", messages.len()).repeat(max_tokens))
    }
}

fn policies() -> impl proptest::strategy::Strategy<Value = Policy> {
    (
        prop::option::of(8usize..400),
        0usize..64,
        1usize..120,
        (0usize..3, 0usize..4),
        prop::sample::select(vec![TextMode::Head, TextMode::HeadTail]),
        prop::sample::select(vec![
            vec![Step::TruncateToolResults, Step::Summarize, Step::DropOldest],
            vec![Step::DropOldest],
            vec![Step::Summarize, Step::TruncateToolResults, Step::DropOldest],
            vec![Step::TruncateToolResults, Step::DropOldest],
            vec![Step::TruncateToolResultsEvenly, Step::Summarize, Step::DropOldest],
            vec![Step::TruncateToolResultsEvenly, Step::DropOldest],
        ]),
    )
        .prop_map(|(cap, floor, summary, (keep_first_n, keep_last_n), text_mode, strategies)| Policy {
            tool_result_max_tokens: cap,
            min_tool_result_tokens: floor,
            summary_max_tokens: summary,
            keep_first_n,
            keep_last_n,
            text_mode,
            strategies,
            ..Policy::default()
        })
}

fn check(
    input: Vec<Message>,
    budget_share: f64,
    policy: Policy,
    summarise: bool,
    counter: &dyn TokenCounter,
) -> Result<(), TestCaseError> {
    let total = conversation_tokens(&input, counter);
    let budget = (total as f64 * budget_share) as usize;
    let summarizer: Option<&dyn Summarizer> = if summarise { Some(&Echo) } else { None };
    let floor = pinned_floor(&policy, &input, counter);
    match fit(input.clone(), budget, &policy, counter, summarizer) {
        Ok(out) => {
            let used = conversation_tokens(&out.messages, counter);
            prop_assert!(used <= budget, "{used} > {budget}");
            prop_assert_eq!(used, out.report.tokens_after);
            for (i, original) in input.iter().enumerate() {
                if is_pinned(&policy, &input, i) {
                    let kept = out.messages.iter().find(|m| m.extra.get("id") == original.extra.get("id"));
                    prop_assert_eq!(
                        kept.map(|m| &m.content),
                        Some(&original.content),
                        "pinned message {} changed or dropped",
                        i
                    );
                }
            }
            for m in out.messages.iter().filter(|m| m.is_tool_result()) {
                let original = &input[id(m) as usize];
                for ((path, before), (_, after)) in original.tool_result_texts().into_iter().zip(m.tool_result_texts())
                {
                    let was_container =
                        serde_json::from_str::<Value>(before).is_ok_and(|v| v.is_array() || v.is_object());
                    if was_container {
                        prop_assert!(
                            serde_json::from_str::<Value>(after).is_ok(),
                            "cut JSON at {path:?} does not parse: {after}"
                        );
                    }
                }
            }
            // Every tool result still follows the call that produced it.
            for (pos, m) in out.messages.iter().enumerate().filter(|(_, m)| m.is_tool_result()) {
                let caller = out.messages[..pos].iter().rev().find(|p| !p.is_tool_result());
                let calls = caller
                    .map(|c| {
                        format!("{}{}", c.tool_calls.as_ref().map(Value::to_string).unwrap_or_default(), c.content)
                    })
                    .unwrap_or_default();
                for call_id in result_ids(m) {
                    prop_assert!(calls.contains(&call_id), "tool result {call_id} lost its call");
                }
            }
        }
        Err(FitError::BudgetUnreachable { reached, .. }) => {
            prop_assert!(reached > budget);
            if policy.strategies.contains(&Step::DropOldest) {
                prop_assert!(
                    floor > budget,
                    "unreachable reported but dropping every unpinned group reaches {floor} <= {budget}"
                );
            }
        }
        Err(other) => prop_assert!(false, "unexpected error {other}"),
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn guarantees_hold_with_char_estimate(
        format in formats(),
        system in any::<bool>(),
        turns in prop::collection::vec(turn(), 1..14),
        share in 0.0f64..1.2,
        policy in policies(),
        summarise in any::<bool>(),
    ) {
        check(build(format, system, turns), share, policy, summarise, &CharEstimate)?;
    }
}

#[cfg(feature = "tiktoken")]
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn guarantees_hold_with_o200k(
        format in formats(),
        system in any::<bool>(),
        turns in prop::collection::vec(turn(), 1..10),
        share in 0.0f64..1.2,
        policy in policies(),
        summarise in any::<bool>(),
    ) {
        let counter = tailor_core::Tiktoken::new(tailor_core::Encoding::O200kBase);
        check(build(format, system, turns), share, policy, summarise, &counter)?;
    }
}
