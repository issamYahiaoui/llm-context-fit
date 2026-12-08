use serde_json::{Value, json};
use tailor_core::domain::message::conversation_tokens;
use tailor_core::{
    Change, CharEstimate, FitError, Message, Policy, Strategy, Summarizer, TruncationKind, fit, fit_json,
    fit_value_with_counter,
};

fn msgs(value: Value) -> Vec<Message> {
    serde_json::from_value(value).unwrap()
}

fn rows(n: usize) -> String {
    let rows: Vec<Value> =
        (0..n).map(|i| json!({"id": i, "title": format!("Result number {i}"), "score": 0.5})).collect();
    serde_json::to_string(&rows).unwrap()
}

fn conversation() -> Vec<Message> {
    msgs(json!([
        {"role": "system", "content": "You are a search assistant."},
        {"role": "user", "content": "Find recent results about tokenizers."},
        {"role": "assistant", "content": null, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "search", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c1", "content": rows(60)},
        {"role": "assistant", "content": "I found sixty results. The first is about BPE."},
        {"role": "user", "content": "Summarise the top three."}
    ]))
}

#[test]
fn a_conversation_that_fits_is_returned_unchanged() {
    let input = conversation();
    let out = fit(input.clone(), 100_000, &Policy::default(), &CharEstimate, None).unwrap();
    assert_eq!(out.messages, input);
    assert!(out.report.changes.is_empty());
    assert_eq!(out.report.tokens_after, out.report.tokens_before);
}

#[test]
fn tool_results_are_cut_structurally_before_anything_is_dropped() {
    let input = conversation();
    let before = conversation_tokens(&input, &CharEstimate);
    let out = fit(input, before - 400, &Policy::default(), &CharEstimate, None).unwrap();
    assert_eq!(out.messages.len(), 6, "nothing dropped");
    let tool: Value = serde_json::from_str(out.messages[3].text().unwrap()).expect("still valid JSON");
    assert!(tool.as_array().unwrap().last().unwrap().as_str().unwrap().contains("of 60 items omitted"));
    let [Change::Truncated { index: 3, kind: TruncationKind::JsonArray, total: 60, .. }] =
        out.report.changes.as_slice()
    else {
        panic!("unexpected report: {:?}", out.report.changes);
    };
    assert!(out.report.tokens_after <= before - 400);
}

#[test]
fn dropping_keeps_system_and_last_user_and_removes_tool_calls_with_results() {
    let policy = Policy { strategies: vec![Strategy::DropOldest], ..Policy::default() };
    let input = conversation();
    let out = fit(input.clone(), 30, &policy, &CharEstimate, None).unwrap();
    let roles: Vec<&str> = out.messages.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["system", "user"]);
    assert_eq!(out.messages[1], input[5]);
    let dropped: Vec<usize> = out.report.changes.iter().map(Change::first_index).collect();
    assert_eq!(dropped, [1, 2, 3, 4]);
    let Change::Dropped { reason, .. } = &out.report.changes[2] else { panic!() };
    assert_eq!(reason, "dropped together with message 2, which calls it");
}

#[test]
fn per_result_cap_applies_even_under_budget() {
    let policy = Policy { tool_result_max_tokens: Some(50), ..Policy::default() };
    let out = fit(conversation(), 100_000, &policy, &CharEstimate, None).unwrap();
    let tool = &out.messages[3];
    assert!(tool.content_tokens(&CharEstimate) <= 50);
    assert!(matches!(&out.report.changes[0], Change::Truncated { reason, .. } if reason.contains("50-token cap")));
}

#[test]
fn pinned_messages_are_never_changed() {
    let mut input = conversation();
    input[3].pinned = true;
    let policy = Policy { strategies: vec![Strategy::TruncateToolResults], ..Policy::default() };
    let err = fit(input.clone(), 100, &policy, &CharEstimate, None).unwrap_err();
    assert!(matches!(err, FitError::BudgetUnreachable { budget: 100, .. }));
    let out = fit(input.clone(), 900, &Policy::default(), &CharEstimate, None).unwrap();
    assert!(out.messages.iter().any(|m| m.content == input[3].content));
}

struct Fixed(&'static str);
impl Summarizer for Fixed {
    fn summarize(&self, messages: &[Message], _max: usize) -> Result<String, String> {
        Ok(format!("{} ({} messages)", self.0, messages.len()))
    }
}

struct Failing;
impl Summarizer for Failing {
    fn summarize(&self, _: &[Message], _: usize) -> Result<String, String> {
        Err("provider down".into())
    }
}

#[test]
fn summariser_replaces_the_oldest_unpinned_run() {
    let policy = Policy { strategies: vec![Strategy::Summarize, Strategy::DropOldest], ..Policy::default() };
    let out = fit(conversation(), 120, &policy, &CharEstimate, Some(&Fixed("User asked about tokenizers."))).unwrap();
    assert_eq!(out.messages[0].role, "system");
    assert_eq!(out.messages[1].role, "system");
    assert!(out.messages[1].text().unwrap().starts_with("User asked about tokenizers."));
    let Change::Summarized { indices, .. } = &out.report.changes[0] else { panic!("{:?}", out.report.changes) };
    assert_eq!(indices.first(), Some(&1));
    assert!(out.report.tokens_after <= 120);
}

#[test]
fn a_dropped_summary_is_reported_as_dropped_messages() {
    let policy = Policy {
        strategies: vec![Strategy::Summarize, Strategy::DropOldest],
        summary_max_tokens: 40,
        ..Policy::default()
    };
    let out = fit(conversation(), 30, &policy, &CharEstimate, Some(&Fixed("x"))).unwrap();
    assert!(out.report.changes.iter().all(|c| matches!(c, Change::Dropped { .. })), "{:?}", out.report.changes);
    assert_eq!(out.report.changes.len(), 4);
}

#[test]
fn summariser_failure_is_a_typed_error() {
    let policy = Policy { strategies: vec![Strategy::Summarize], ..Policy::default() };
    let err = fit(conversation(), 100, &policy, &CharEstimate, Some(&Failing)).unwrap_err();
    assert_eq!(err, FitError::SummarizerFailed("provider down".into()));
}

#[test]
fn out_of_range_pin_is_rejected() {
    let policy = Policy { pin: vec![99], ..Policy::default() };
    assert!(matches!(fit(conversation(), 10, &policy, &CharEstimate, None), Err(FitError::InvalidPolicy(_))));
}

#[test]
fn plain_text_tool_results_are_cut_at_sentences() {
    let text = "Line one is here. ".repeat(40);
    let input = msgs(json!([{"role": "user", "content": "q"}, {"role": "tool", "tool_call_id": "x", "content": text}]));
    let out = fit(input, 60, &Policy::default(), &CharEstimate, None).unwrap();
    let cut = out.messages[1].text().unwrap();
    assert!(
        cut.contains("Line one is here. [truncated:") || cut.starts_with("Line one is here. Line one is here."),
        "{cut}"
    );
    assert!(cut.ends_with("chars omitted]"));
}

#[test]
fn json_entry_point_round_trips() {
    let input = serde_json::to_string(&conversation()).unwrap();
    let (messages, report) = fit_json(&input, 200, Some(r#"{"strategies": ["drop_oldest"]}"#), "chars", None).unwrap();
    let messages: Vec<Message> = serde_json::from_str(&messages).unwrap();
    let report: Value = serde_json::from_str(&report).unwrap();
    assert!(messages.len() < 6);
    assert_eq!(report["counter"], "chars");
    assert!(matches!(fit_json("{", 1, None, "chars", None), Err(FitError::InvalidInput(_))));
    assert!(matches!(fit_json("[]", 1, None, "nope", None), Err(FitError::UnknownCounter(_))));
}

#[test]
fn value_entry_point_matches_the_json_one() {
    let input = serde_json::to_string(&conversation()).unwrap();
    let policy = Some(r#"{"strategies": ["drop_oldest"]}"#);
    let (json_messages, json_report) = fit_json(&input, 200, policy, "chars", None).unwrap();
    let value: Value = serde_json::from_str(&input).unwrap();
    let (messages, report) = fit_value_with_counter(value, 200, policy, &CharEstimate, None).unwrap();
    assert_eq!(messages, serde_json::from_str::<Value>(&json_messages).unwrap());
    assert_eq!(report, json_report);
    let huge: Value =
        serde_json::from_str(r#"[{"role": "user", "content": "hi", "n": 1180591620717411303424}]"#).unwrap();
    let (kept, _) = fit_value_with_counter(huge.clone(), 1000, None, &CharEstimate, None).unwrap();
    assert_eq!(kept.to_string(), huge.to_string());
    let not_messages = fit_value_with_counter(json!({"role": "user"}), 1, None, &CharEstimate, None);
    assert!(matches!(not_messages, Err(FitError::InvalidInput(_))));
}

fn three_results() -> Vec<Message> {
    msgs(json!([
        {"role": "user", "content": "Search three sources."},
        {"role": "assistant", "content": null, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "a", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c1", "content": rows(15)},
        {"role": "assistant", "content": null, "tool_calls": [{"id": "c2", "type": "function", "function": {"name": "b", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c2", "content": rows(30)},
        {"role": "assistant", "content": null, "tool_calls": [{"id": "c3", "type": "function", "function": {"name": "c", "arguments": "{}"}}]},
        {"role": "tool", "tool_call_id": "c3", "content": rows(60)},
        {"role": "user", "content": "Compare them."}
    ]))
}

/// Fraction of its content tokens each cut tool result kept, in message order.
fn kept_shares(input: &[Message], output: &[Message]) -> Vec<f64> {
    input
        .iter()
        .zip(output)
        .filter(|(m, _)| m.is_tool_result())
        .map(|(before, after)| after.content_tokens(&CharEstimate) as f64 / before.content_tokens(&CharEstimate) as f64)
        .collect()
}

#[test]
fn evenly_cuts_every_tool_result_to_the_same_share() {
    let input = three_results();
    let budget = conversation_tokens(&input, &CharEstimate) / 2;
    let policy = Policy { strategies: vec![Strategy::TruncateToolResultsEvenly], ..Policy::default() };
    let out = fit(input.clone(), budget, &policy, &CharEstimate, None).unwrap();
    assert_eq!(out.messages.len(), input.len());
    let shares = kept_shares(&input, &out.messages);
    let (lo, hi) = shares.iter().fold((f64::MAX, 0.0f64), |(lo, hi), &s| (lo.min(s), hi.max(s)));
    assert!(hi < 1.0, "every result is cut: {shares:?}");
    assert!(hi - lo <= 0.1, "shares differ by more than 10%: {shares:?}");
}

#[test]
fn oldest_first_leaves_newer_results_whole_where_evenly_does_not() {
    let input = three_results();
    let budget = conversation_tokens(&input, &CharEstimate) * 3 / 4;
    let oldest = fit(input.clone(), budget, &Policy::default(), &CharEstimate, None).unwrap();
    assert_eq!(kept_shares(&input, &oldest.messages).last(), Some(&1.0));
    let policy = Policy { strategies: vec![Strategy::TruncateToolResultsEvenly], ..Policy::default() };
    let evenly = fit(input.clone(), budget, &policy, &CharEstimate, None).unwrap();
    assert!(kept_shares(&input, &evenly.messages).iter().all(|&s| s < 1.0));
}

#[test]
fn evenly_shares_what_is_left_once_small_results_reach_the_floor() {
    let input = three_results();
    let budget = conversation_tokens(&input, &CharEstimate) * 2 / 5;
    let floor = 150;
    let policy = Policy {
        strategies: vec![Strategy::TruncateToolResultsEvenly],
        min_tool_result_tokens: floor,
        ..Policy::default()
    };
    let out = fit(input.clone(), budget, &policy, &CharEstimate, None).unwrap();
    assert!(conversation_tokens(&out.messages, &CharEstimate) <= budget);
    let shares = kept_shares(&input, &out.messages);
    let smallest = out.messages[2].content_tokens(&CharEstimate);
    assert!(smallest <= floor && smallest >= floor * 3 / 4, "smallest held near the floor: {smallest}");
    assert!(shares[0] > shares[2], "larger results gave up more once the floor bound: {shares:?}");
}

#[test]
fn shared_vector_cuts_three_results_to_the_same_share() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/evenly_shared_cut.json");
    let vector: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let changes = vector["expected"]["report"]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 3);
    let shares: Vec<f64> =
        changes.iter().map(|c| c["tokens_after"].as_f64().unwrap() / c["tokens_before"].as_f64().unwrap()).collect();
    let mean = shares.iter().sum::<f64>() / 3.0;
    assert!(shares.iter().all(|s| (s - mean).abs() <= 0.1 * mean), "{shares:?}");
}
