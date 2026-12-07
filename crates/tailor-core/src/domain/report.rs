//! The report: every change `fit` made, and why.

use serde::{Deserialize, Serialize};

/// What kind of cut was made to a piece of content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TruncationKind {
    /// A JSON array cut by whole elements.
    JsonArray,
    /// A JSON object cut by whole fields.
    JsonObject,
    /// JSON re-serialised without whitespace; nothing removed.
    JsonCompacted,
    /// Plain text cut at a sentence, word or character boundary.
    Text,
}

impl TruncationKind {
    /// The unit `kept` and `total` count.
    pub fn unit(self) -> &'static str {
        match self {
            Self::JsonArray => "items",
            Self::JsonObject => "fields",
            Self::JsonCompacted | Self::Text => "chars",
        }
    }
}

/// One change to the conversation. Indices refer to the input messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Change {
    /// A message's content was cut. For an Anthropic `tool_result` block, `block` is its
    /// position in the message's content and `part` the text part inside it, if any.
    /// `tokens_before` and `tokens_after` are always for the whole message.
    Truncated {
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<usize>,
        role: String,
        kind: TruncationKind,
        kept: usize,
        total: usize,
        unit: String,
        tokens_before: usize,
        tokens_after: usize,
        reason: String,
    },
    /// A run of messages was replaced by one summary.
    Summarized { indices: Vec<usize>, tokens_before: usize, tokens_after: usize, reason: String },
    /// A message was removed.
    Dropped { index: usize, role: String, tokens: usize, reason: String },
}

impl Change {
    /// The first input index this change touches.
    pub fn first_index(&self) -> usize {
        match self {
            Self::Truncated { index, .. } | Self::Dropped { index, .. } => *index,
            Self::Summarized { indices, .. } => indices.first().copied().unwrap_or(0),
        }
    }
}

/// Summary of one `fit` call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub budget: usize,
    pub counter: String,
    pub tokens_before: usize,
    pub tokens_after: usize,
    pub messages_before: usize,
    pub messages_after: usize,
    /// Changes sorted by the first input index they touch.
    pub changes: Vec<Change>,
}
