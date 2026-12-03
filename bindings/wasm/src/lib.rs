//! WebAssembly build of `tailor-core`, used by the browser playground on the project site.
//! It exposes the same JSON boundary as the Python and Node bindings, so the browser runs
//! the real core rather than a port of it. No summariser: the playground spends no tokens.

use wasm_bindgen::prelude::*;

/// Fits a JSON array of messages into `budget` tokens.
///
/// Returns `{"messages": [...], "report": {...}}` as JSON. On failure the thrown error's
/// message starts with the stable error kind (`budget_unreachable: ...`), as in Node.
#[wasm_bindgen(js_name = fitJson)]
pub fn fit_json(
    messages_json: &str,
    budget: u32,
    policy_json: Option<String>,
    counter: &str,
) -> Result<String, JsError> {
    fit_json_inner(messages_json, budget, policy_json.as_deref(), counter).map_err(|text| JsError::new(&text))
}

/// Counts tokens in `text` with the named counter.
#[wasm_bindgen(js_name = countTokens)]
pub fn count_tokens(text: &str, counter: &str) -> Result<u32, JsError> {
    count_tokens_inner(text, counter).map_err(|text| JsError::new(&text))
}

/// Names of the token counters this build includes.
#[wasm_bindgen(js_name = counterNames)]
pub fn counter_names() -> Vec<String> {
    available_counters().iter().map(|name| (*name).to_owned()).collect()
}

fn available_counters() -> &'static [&'static str] {
    if cfg!(feature = "tiktoken") { &["o200k", "cl100k", "chars"] } else { &["chars"] }
}

fn fit_json_inner(
    messages_json: &str,
    budget: u32,
    policy_json: Option<&str>,
    counter: &str,
) -> Result<String, String> {
    let (messages, report) = tailor_core::fit_json(messages_json, budget as usize, policy_json, counter, None)
        .map_err(|err| format!("{}: {err}", err.kind()))?;
    Ok(format!(r#"{{"messages":{messages},"report":{report}}}"#))
}

fn count_tokens_inner(text: &str, counter: &str) -> Result<u32, String> {
    let counter = tailor_core::counter_by_name(counter).map_err(|err| format!("{}: {err}", err.kind()))?;
    Ok(u32::try_from(counter.count(text)).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str =
        r#"[{"role":"system","content":"Be brief."},{"role":"user","content":"Hello there, how are you today?"}]"#;

    #[test]
    fn fit_returns_messages_and_report_in_one_object() {
        let out = fit_json_inner(CHAT, 1000, None, "chars").unwrap();
        let value: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["messages"].as_array().unwrap().len(), 2);
        assert!(value["report"].is_object());
    }

    #[test]
    fn errors_start_with_their_stable_kind() {
        assert!(fit_json_inner("not json", 10, None, "chars").unwrap_err().starts_with("invalid_input: "));
        assert!(fit_json_inner(CHAT, 1, None, "chars").unwrap_err().starts_with("budget_unreachable: "));
        assert!(count_tokens_inner("x", "gpt2").unwrap_err().starts_with("unknown_counter: "));
    }

    #[test]
    fn every_listed_counter_resolves() {
        for name in available_counters() {
            assert!(count_tokens_inner("hello world", name).unwrap() > 0);
        }
    }
}
