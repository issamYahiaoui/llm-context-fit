//! The boundary the Python and Node bindings share: JSON text, or parsed JSON values.

use serde::Deserialize;
use serde_json::Value;

use crate::adapters::counter_by_name;
use crate::application::fit::fit;
use crate::domain::message::{Message, to_value};
use crate::domain::policy::Policy;
use crate::error::FitError;
use crate::ports::{Summarizer, TokenCounter};

/// JSON in, JSON out: the entry point the Node binding uses.
/// `counter` is a name accepted by [`counter_by_name`]. Returns `(messages_json, report_json)`.
pub fn fit_json(
    messages_json: &str,
    budget: usize,
    policy_json: Option<&str>,
    counter: &str,
    summarizer: Option<&dyn Summarizer>,
) -> Result<(String, String), FitError> {
    let counter = counter_by_name(counter)?;
    fit_json_with_counter(messages_json, budget, policy_json, counter.as_ref(), summarizer)
}

/// Like [`fit_json`], with any [`TokenCounter`], such as one that calls back into Python or
/// JavaScript.
pub fn fit_json_with_counter(
    messages_json: &str,
    budget: usize,
    policy_json: Option<&str>,
    counter: &dyn TokenCounter,
    summarizer: Option<&dyn Summarizer>,
) -> Result<(String, String), FitError> {
    let messages: Vec<Message> =
        serde_json::from_str(messages_json).map_err(|e| FitError::InvalidInput(e.to_string()))?;
    let policy = parse_policy(policy_json)?;
    let outcome = fit(messages, budget, &policy, counter, summarizer)?;
    Ok((to_json(&outcome.messages), to_json(&outcome.report)))
}

/// Parsed JSON in and out, for a binding that converts host objects itself and so skips
/// writing and parsing JSON text. Returns `(messages, report_json)`.
pub fn fit_value_with_counter(
    messages: Value,
    budget: usize,
    policy_json: Option<&str>,
    counter: &dyn TokenCounter,
    summarizer: Option<&dyn Summarizer>,
) -> Result<(Value, String), FitError> {
    let messages = messages_from_value(&messages)?;
    let policy = parse_policy(policy_json)?;
    let outcome = fit(messages, budget, &policy, counter, summarizer)?;
    Ok((to_value(&outcome.messages), to_json(&outcome.report)))
}

/// Reads messages straight from the value. serde's buffer for flattened fields cannot hold
/// an integer between 2^64 and 2^128, so when that read fails the value goes through JSON
/// text, which keeps such numbers and gives the same error as [`fit_json`] for bad input.
fn messages_from_value(messages: &Value) -> Result<Vec<Message>, FitError> {
    Vec::<Message>::deserialize(messages)
        .or_else(|_| serde_json::from_str(&messages.to_string()).map_err(|e| FitError::InvalidInput(e.to_string())))
}

fn parse_policy(policy_json: Option<&str>) -> Result<Policy, FitError> {
    match policy_json {
        Some(text) => serde_json::from_str(text).map_err(|e| FitError::InvalidPolicy(e.to_string())),
        None => Ok(Policy::default()),
    }
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data always serialises")
}
