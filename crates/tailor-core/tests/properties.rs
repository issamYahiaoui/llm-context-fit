//! Property tests for the three guarantees in the spec:
//! output never exceeds the budget, pinned messages are never dropped or changed,
//! and truncated JSON always parses.

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use tailor_core::domain::message::{REPLY_OVERHEAD, conversation_tokens, groups};
use tailor_core::{CharEstimate, FitError, Message, Policy, Strategy as Step, Summarizer, TokenCounter, fit};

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

/// Builds a conversation; every message carries a unique `id` field so it can be traced.
fn build(system: bool, turns: Vec<Turn>) -> Vec<Message> {
    let mut out: Vec<Value> = Vec::new();
    if system {
        out.push(json!({"role": "system", "content": "Be brief."}));
    }
    for (t, turn) in turns.into_iter().enumerate() {
        match turn {
            Turn::User(text, pinned) => out.push(json!({"role": "user", "content": text, "pinned": pinned})),
            Turn::Assistant(text) => out.push(json!({"role": "assistant", "content": text})),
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
    let last_user = input.iter().rposition(|m| m.role == "user");
    input[i].pinned
        || (policy.pin_system && input[i].role == "system")
        || (policy.pin_last_user && Some(i) == last_user)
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
        prop::sample::select(vec![
            vec![Step::TruncateToolResults, Step::Summarize, Step::DropOldest],
            vec![Step::DropOldest],
            vec![Step::Summarize, Step::TruncateToolResults, Step::DropOldest],
            vec![Step::TruncateToolResults, Step::DropOldest],
            vec![Step::TruncateToolResultsEvenly, Step::Summarize, Step::DropOldest],
            vec![Step::TruncateToolResultsEvenly, Step::DropOldest],
        ]),
    )
        .prop_map(|(cap, floor, summary, strategies)| Policy {
            tool_result_max_tokens: cap,
            min_tool_result_tokens: floor,
            summary_max_tokens: summary,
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
                let was_container = serde_json::from_str::<Value>(original.text().unwrap())
                    .is_ok_and(|v| v.is_array() || v.is_object());
                if was_container {
                    prop_assert!(
                        serde_json::from_str::<Value>(m.text().unwrap()).is_ok(),
                        "cut JSON does not parse: {}",
                        m.text().unwrap()
                    );
                }
            }
            // Every tool result still follows the call that produced it.
            for (pos, m) in out.messages.iter().enumerate().filter(|(_, m)| m.is_tool_result()) {
                let call_id = m.tool_call_id.as_deref().unwrap();
                let caller = out.messages[..pos].iter().rev().find(|p| !p.is_tool_result());
                let calls = caller.and_then(|c| c.tool_calls.as_ref()).map(Value::to_string).unwrap_or_default();
                prop_assert!(calls.contains(call_id), "tool result {call_id} lost its call");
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
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn guarantees_hold_with_char_estimate(
        system in any::<bool>(),
        turns in prop::collection::vec(turn(), 1..14),
        share in 0.0f64..1.2,
        policy in policies(),
        summarise in any::<bool>(),
    ) {
        check(build(system, turns), share, policy, summarise, &CharEstimate)?;
    }
}

#[cfg(feature = "tiktoken")]
proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn guarantees_hold_with_o200k(
        system in any::<bool>(),
        turns in prop::collection::vec(turn(), 1..10),
        share in 0.0f64..1.2,
        policy in policies(),
        summarise in any::<bool>(),
    ) {
        let counter = tailor_core::Tiktoken::new(tailor_core::Encoding::O200kBase);
        check(build(system, turns), share, policy, summarise, &counter)?;
    }
}
