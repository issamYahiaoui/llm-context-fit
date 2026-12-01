//! Chat messages in the OpenAI chat format, and how they group.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ports::TokenCounter;

/// Fixed tokens charged per message for role and separators.
pub const MESSAGE_OVERHEAD: usize = 3;
/// Fixed tokens charged once per conversation for priming the reply.
pub const REPLY_OVERHEAD: usize = 3;

/// One chat message. Unknown fields are kept as they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// `system`, `developer`, `user`, `assistant` or `tool`.
    pub role: String,
    /// Text, `null`, or an array of content parts (kept opaque).
    #[serde(default)]
    pub content: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Value>,
    /// Input-only marker: a pinned message is never dropped or changed. Not written out.
    #[serde(default, skip_serializing)]
    pub pinned: bool,
    /// Any other field, passed through unchanged.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Message {
    /// A message with a role and text content.
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: Value::String(content.into()),
            name: None,
            tool_call_id: None,
            tool_calls: None,
            pinned: false,
            extra: Map::new(),
        }
    }

    /// The content as text, when it is a plain string.
    pub fn text(&self) -> Option<&str> {
        self.content.as_str()
    }

    /// True for tool results.
    pub fn is_tool_result(&self) -> bool {
        self.role == "tool"
    }

    /// True for an assistant message that calls tools.
    pub fn calls_tools(&self) -> bool {
        self.tool_calls.as_ref().is_some_and(|calls| !calls.is_null() && calls.as_array().is_none_or(|a| !a.is_empty()))
    }

    /// Tokens in the content alone.
    pub fn content_tokens(&self, counter: &dyn TokenCounter) -> usize {
        match &self.content {
            Value::Null => 0,
            Value::String(text) => counter.count(text),
            other => counter.count(&other.to_string()),
        }
    }

    /// Tokens this message costs, overhead included.
    pub fn tokens(&self, counter: &dyn TokenCounter) -> usize {
        self.tokens_with_content(self.content_tokens(counter), counter)
    }

    /// [`Self::tokens`] when the content's tokens are already known.
    pub fn tokens_with_content(&self, content_tokens: usize, counter: &dyn TokenCounter) -> usize {
        let mut total = MESSAGE_OVERHEAD + counter.count(&self.role) + content_tokens;
        if let Some(name) = &self.name {
            total += 1 + counter.count(name);
        }
        if let Some(id) = &self.tool_call_id {
            total += counter.count(id);
        }
        if let Some(calls) = &self.tool_calls {
            total += counter.count(&calls.to_string());
        }
        total
    }
}

/// Tokens for a whole conversation, reply overhead included.
pub fn conversation_tokens(messages: &[Message], counter: &dyn TokenCounter) -> usize {
    REPLY_OVERHEAD + messages.iter().map(|m| m.tokens(counter)).sum::<usize>()
}

/// Serialises messages as a JSON array.
pub fn to_json(messages: &[Message]) -> String {
    serde_json::to_string(messages).expect("plain data always serialises")
}

/// Splits messages into groups that must be kept or removed together: an assistant
/// message that calls tools plus the tool results that follow it. Every other message
/// is a group of one. Returns index ranges into `messages`.
pub fn groups(messages: &[Message]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < messages.len() {
        let start = i;
        i += 1;
        if messages[start].calls_tools() {
            while i < messages.len() && messages[i].is_tool_result() {
                i += 1;
            }
        }
        out.push(start..i);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::CharEstimate;
    use serde_json::json;

    fn call(id: &str) -> Message {
        let mut m = Message::new("assistant", "");
        m.content = Value::Null;
        m.tool_calls = Some(json!([{"id": id, "type": "function", "function": {"name": "f", "arguments": "{}"}}]));
        m
    }

    #[test]
    fn groups_keep_tool_calls_with_their_results() {
        let mut result = Message::new("tool", "ok");
        result.tool_call_id = Some("a".into());
        let msgs =
            vec![Message::new("user", "hi"), call("a"), result.clone(), result, Message::new("assistant", "done")];
        assert_eq!(groups(&msgs), vec![0..1, 1..4, 4..5]);
    }

    #[test]
    fn empty_tool_calls_do_not_open_a_group() {
        let mut m = Message::new("assistant", "x");
        m.tool_calls = Some(json!([]));
        assert!(!m.calls_tools());
    }

    #[test]
    fn unknown_fields_round_trip_and_pinned_is_not_written() {
        let input = json!({"role": "user", "content": "hi", "pinned": true, "cache_control": {"type": "ephemeral"}, "n": 12345678901234567890u64, "f": 0.5});
        let msg: Message = serde_json::from_value(input).unwrap();
        assert!(msg.pinned);
        let out = serde_json::to_value(&msg).unwrap();
        assert_eq!(
            out,
            json!({"role": "user", "content": "hi", "cache_control": {"type": "ephemeral"}, "n": 12345678901234567890u64, "f": 0.5})
        );
        let text = r#"{"role":"user","content":"hi","seed":123456789012345678901234567890}"#;
        let msg: Message = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&msg).unwrap(), text);
    }

    #[test]
    fn tokens_include_overhead() {
        let counter = CharEstimate;
        let m = Message::new("user", "abcdefgh");
        assert_eq!(m.tokens(&counter), MESSAGE_OVERHEAD + 1 + 2);
        assert_eq!(conversation_tokens(&[m], &counter), REPLY_OVERHEAD + MESSAGE_OVERHEAD + 3);
    }
}
