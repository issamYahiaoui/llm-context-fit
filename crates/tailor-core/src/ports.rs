//! Ports: the interfaces the use case depends on.

use crate::domain::message::Message;

/// Counts tokens in a piece of text.
///
/// Implementations must be deterministic: the same text always yields the same count.
/// They need not be thread-safe: the bindings wrap Python and JavaScript callables, which
/// must stay on the caller's thread.
pub trait TokenCounter {
    /// Number of tokens in `text`.
    fn count(&self, text: &str) -> usize;
    /// Stable name of this counter, recorded in the report.
    fn name(&self) -> &str;
}

/// Summarises a run of messages into one piece of text.
///
/// Called at most once per `fit`. The returned text should stay within `max_tokens`;
/// longer text is cut at a sentence boundary.
pub trait Summarizer {
    /// Summarise `messages`; return an error message on failure.
    fn summarize(&self, messages: &[Message], max_tokens: usize) -> Result<String, String>;
}
