//! WebAssembly build of `tailor-core` for browsers, Node and Cloudflare Workers.
//! It exposes the same JSON boundary as the Python and Node bindings, so every runtime runs
//! the real core rather than a port of it.

use std::cell::RefCell;

use js_sys::Function;
use tailor_core::{FitError, Message, Summarizer, TokenCounter};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Fits a JSON array of messages into `budget` tokens.
///
/// `summarize`, when given, is called as `(messagesJson, maxTokens) => string` for the
/// `summarize_oldest` strategy. `count`, when given, is called as `(text) => number` and
/// replaces the named `counter`.
///
/// Returns `{"messages": [...], "report": {...}}` as JSON. On failure the thrown error's
/// message starts with the stable error kind (`budget_unreachable: ...`), as in Node.
#[wasm_bindgen(js_name = fitJson)]
pub fn fit_json(
    messages_json: &str,
    budget: u32,
    policy_json: Option<String>,
    counter: &str,
    summarize: Option<Function>,
    count: Option<Function>,
) -> Result<String, JsError> {
    let summarizer = summarize.map(JsSummarizer::new);
    let summarizer = summarizer.as_ref().map(|s| s as &dyn Summarizer);
    let custom = count.map(JsCounter::new);
    let result = match &custom {
        None => fit_json_inner(messages_json, budget, policy_json.as_deref(), counter, summarizer),
        Some(custom) => fit_with_counter(messages_json, budget, policy_json.as_deref(), custom, summarizer),
    };
    result.map_err(|text| JsError::new(&text))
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

/// Calls a JavaScript `(messagesJson, maxTokens) => string`.
struct JsSummarizer {
    callback: Function,
}

impl JsSummarizer {
    fn new(callback: Function) -> Self {
        Self { callback }
    }
}

impl Summarizer for JsSummarizer {
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> Result<String, String> {
        let json = JsValue::from_str(&tailor_core::domain::message::to_json(messages));
        let max = JsValue::from_f64(max_tokens as f64);
        let value = self.callback.call2(&JsValue::NULL, &json, &max).map_err(|err| describe(&err))?;
        value.as_string().ok_or_else(|| "the summariser must return a string".to_owned())
    }
}

/// Calls a JavaScript `(text) => number`. The first failure is kept, later calls return 0,
/// and `fit_json` reports it once the fit returns, as the Node binding does.
struct JsCounter {
    callback: Function,
    failed: RefCell<Option<String>>,
}

impl JsCounter {
    fn new(callback: Function) -> Self {
        Self { callback, failed: RefCell::new(None) }
    }

    fn call(&self, text: &str) -> Result<usize, String> {
        let value = self.callback.call1(&JsValue::NULL, &JsValue::from_str(text)).map_err(|err| describe(&err))?;
        tokens_from(value.as_f64())
    }
}

impl TokenCounter for JsCounter {
    fn count(&self, text: &str) -> usize {
        if self.failed.borrow().is_some() {
            return 0;
        }
        self.call(text).unwrap_or_else(|reason| {
            *self.failed.borrow_mut() = Some(reason);
            0
        })
    }

    fn name(&self) -> &str {
        "custom"
    }
}

/// A token count must be a finite, non-negative number; fractions are rounded down.
fn tokens_from(value: Option<f64>) -> Result<usize, String> {
    match value {
        Some(n) if n.is_finite() && n >= 0.0 => Ok(n as usize),
        _ => Err("the counter must return a non-negative number".to_owned()),
    }
}

/// The message of a thrown JavaScript value.
fn describe(err: &JsValue) -> String {
    match err.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => err.as_string().unwrap_or_else(|| format!("{err:?}")),
    }
}

fn available_counters() -> &'static [&'static str] {
    tailor_core::adapters::COUNTER_NAMES
}

fn with_kind(err: &FitError) -> String {
    format!("{}: {err}", err.kind())
}

fn combine(messages: &str, report: &str) -> String {
    format!(r#"{{"messages":{messages},"report":{report}}}"#)
}

fn fit_json_inner(
    messages_json: &str,
    budget: u32,
    policy_json: Option<&str>,
    counter: &str,
    summarizer: Option<&dyn Summarizer>,
) -> Result<String, String> {
    let (messages, report) = tailor_core::fit_json(messages_json, budget as usize, policy_json, counter, summarizer)
        .map_err(|err| with_kind(&err))?;
    Ok(combine(&messages, &report))
}

fn fit_with_counter(
    messages_json: &str,
    budget: u32,
    policy_json: Option<&str>,
    counter: &JsCounter,
    summarizer: Option<&dyn Summarizer>,
) -> Result<String, String> {
    let result = tailor_core::fit_json_with_counter(messages_json, budget as usize, policy_json, counter, summarizer);
    if let Some(reason) = counter.failed.take() {
        return Err(with_kind(&FitError::CounterFailed(reason)));
    }
    let (messages, report) = result.map_err(|err| with_kind(&err))?;
    Ok(combine(&messages, &report))
}

fn count_tokens_inner(text: &str, counter: &str) -> Result<u32, String> {
    let counter = tailor_core::counter_by_name(counter).map_err(|err| with_kind(&err))?;
    Ok(u32::try_from(counter.count(text)).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str =
        r#"[{"role":"system","content":"Be brief."},{"role":"user","content":"Hello there, how are you today?"}]"#;

    #[test]
    fn fit_returns_messages_and_report_in_one_object() {
        let out = fit_json_inner(CHAT, 1000, None, "chars", None).unwrap();
        let value: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(value["messages"].as_array().unwrap().len(), 2);
        assert!(value["report"].is_object());
    }

    #[test]
    fn errors_start_with_their_stable_kind() {
        assert!(fit_json_inner("not json", 10, None, "chars", None).unwrap_err().starts_with("invalid_input: "));
        assert!(fit_json_inner(CHAT, 1, None, "chars", None).unwrap_err().starts_with("budget_unreachable: "));
        assert!(count_tokens_inner("x", "gpt2").unwrap_err().starts_with("unknown_counter: "));
    }

    #[test]
    fn every_listed_counter_resolves() {
        for name in available_counters() {
            assert!(count_tokens_inner("hello world", name).unwrap() > 0);
        }
    }

    #[test]
    fn token_counts_must_be_non_negative_numbers() {
        assert_eq!(tokens_from(Some(3.7)), Ok(3));
        assert!(tokens_from(Some(-1.0)).is_err());
        assert!(tokens_from(Some(f64::NAN)).is_err());
        assert!(tokens_from(None).is_err());
    }
}
