//! The JSON boundary the Python and Node bindings share.

use crate::adapters::counter_by_name;
use crate::application::fit::fit;
use crate::domain::message::Message;
use crate::domain::policy::Policy;
use crate::error::FitError;
use crate::ports::Summarizer;

/// JSON in, JSON out: the entry point the Python and Node bindings share.
/// Returns `(messages_json, report_json)`.
pub fn fit_json(
    messages_json: &str,
    budget: usize,
    policy_json: Option<&str>,
    counter: &str,
    summarizer: Option<&dyn Summarizer>,
) -> Result<(String, String), FitError> {
    let messages: Vec<Message> =
        serde_json::from_str(messages_json).map_err(|e| FitError::InvalidInput(e.to_string()))?;
    let policy: Policy = match policy_json {
        Some(text) => serde_json::from_str(text).map_err(|e| FitError::InvalidPolicy(e.to_string()))?,
        None => Policy::default(),
    };
    let counter = counter_by_name(counter)?;
    let outcome = fit(messages, budget, &policy, counter.as_ref(), summarizer)?;
    Ok((to_json(&outcome.messages), to_json(&outcome.report)))
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("plain data always serialises")
}
