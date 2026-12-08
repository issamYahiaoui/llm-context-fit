//! Chat messages, and how they group.
//!
//! Two formats are understood side by side. OpenAI: assistant `tool_calls` and `tool`
//! messages with text content. Anthropic: assistant `tool_use` content blocks and
//! `tool_result` blocks inside the next `user` message.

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

    /// True for tool results: an OpenAI `tool` message, or a message carrying Anthropic
    /// `tool_result` blocks.
    pub fn is_tool_result(&self) -> bool {
        self.role == "tool" || self.has_block("tool_result")
    }

    /// True for an assistant message that calls tools: OpenAI `tool_calls` or Anthropic
    /// `tool_use` blocks.
    pub fn calls_tools(&self) -> bool {
        self.tool_calls.as_ref().is_some_and(|calls| !calls.is_null() && calls.as_array().is_none_or(|a| !a.is_empty()))
            || self.has_block("tool_use")
    }

    fn has_block(&self, kind: &str) -> bool {
        self.content.as_array().is_some_and(|blocks| blocks.iter().any(|b| block_type(b) == Some(kind)))
    }

    /// The tool-result texts that may be cut, in order: the whole content of an OpenAI
    /// `tool` message, or the text of each Anthropic `tool_result` block.
    pub fn tool_result_texts(&self) -> Vec<(TextPath, &str)> {
        match &self.content {
            Value::String(text) if self.role == "tool" => vec![(TextPath::Whole, text.as_str())],
            Value::Array(blocks) => blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| block_type(b) == Some("tool_result"))
                .flat_map(|(b, block)| match block.get("content") {
                    Some(Value::String(text)) => vec![(TextPath::Block(b), text.as_str())],
                    Some(Value::Array(parts)) => parts
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| block_type(p) == Some("text"))
                        .filter_map(|(p, part)| Some((TextPath::BlockPart(b, p), part.get("text")?.as_str()?)))
                        .collect(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Replaces the text at `path`. Does nothing if the path does not hold text.
    pub fn set_text(&mut self, path: TextPath, text: String) {
        let slot = match path {
            TextPath::Whole => Some(&mut self.content),
            TextPath::Block(b) => self.content.get_mut(b).and_then(|block| block.get_mut("content")),
            TextPath::BlockPart(b, p) => self
                .content
                .get_mut(b)
                .and_then(|block| block.get_mut("content"))
                .and_then(|parts| parts.get_mut(p))
                .and_then(|part| part.get_mut("text")),
        };
        if let Some(value @ Value::String(_)) = slot {
            *value = Value::String(text);
        }
    }

    /// Tokens in the content with every tool-result text left out, so that the content's
    /// tokens are this plus the tokens of each text from [`Self::tool_result_texts`].
    pub fn skeleton_tokens(&self, counter: &dyn TokenCounter) -> usize {
        match &self.content {
            Value::Null => 0,
            Value::String(_) if self.role == "tool" => 0,
            Value::String(text) => counter.count(text),
            _ if self.has_block("tool_result") => {
                let mut skeleton = self.clone();
                for (path, _) in self.tool_result_texts() {
                    skeleton.set_text(path, String::new());
                }
                counter.count(&skeleton.content.to_string())
            }
            other => counter.count(&other.to_string()),
        }
    }

    /// Tokens in the content alone.
    pub fn content_tokens(&self, counter: &dyn TokenCounter) -> usize {
        self.skeleton_tokens(counter)
            + self.tool_result_texts().iter().map(|(_, text)| counter.count(text)).sum::<usize>()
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

/// Where a cuttable tool-result text sits inside a message's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextPath {
    /// The content itself (an OpenAI `tool` message).
    Whole,
    /// `content[b].content`, a `tool_result` block whose content is a string.
    Block(usize),
    /// `content[b].content[p].text`, a text part inside a `tool_result` block.
    BlockPart(usize, usize),
}

impl TextPath {
    /// The content block this path points into, if any.
    pub fn block(self) -> Option<usize> {
        match self {
            Self::Whole => None,
            Self::Block(b) | Self::BlockPart(b, _) => Some(b),
        }
    }

    /// The part inside the block, if any.
    pub fn part(self) -> Option<usize> {
        match self {
            Self::BlockPart(_, p) => Some(p),
            _ => None,
        }
    }
}

fn block_type(block: &Value) -> Option<&str> {
    block.get("type")?.as_str()
}

/// Tokens for a whole conversation, reply overhead included.
pub fn conversation_tokens(messages: &[Message], counter: &dyn TokenCounter) -> usize {
    REPLY_OVERHEAD + messages.iter().map(|m| m.tokens(counter)).sum::<usize>()
}

/// Serialises messages as a JSON array.
pub fn to_json(messages: &[Message]) -> String {
    serde_json::to_string(messages).expect("plain data always serialises")
}

/// Converts messages into a JSON array value.
pub fn to_value(messages: &[Message]) -> Value {
    serde_json::to_value(messages).expect("plain data always converts")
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

    fn anthropic_call(id: &str) -> Message {
        serde_json::from_value(json!({"role": "assistant", "content": [
            {"type": "text", "text": "Looking."},
            {"type": "tool_use", "id": id, "name": "search", "input": {"q": "x"}}
        ]}))
        .unwrap()
    }

    fn anthropic_result() -> Message {
        serde_json::from_value(json!({"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "a", "content": "first"},
            {"type": "tool_result", "tool_use_id": "b", "content": [
                {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AAAA"}},
                {"type": "text", "text": "second"}
            ]},
            {"type": "text", "text": "Thanks."}
        ]}))
        .unwrap()
    }

    #[test]
    fn anthropic_tool_use_groups_with_the_next_tool_result_message() {
        let msgs =
            vec![Message::new("user", "hi"), anthropic_call("a"), anthropic_result(), Message::new("user", "next")];
        assert!(msgs[1].calls_tools());
        assert!(msgs[2].is_tool_result());
        assert_eq!(groups(&msgs), vec![0..1, 1..3, 3..4]);
    }

    #[test]
    fn anthropic_tool_result_texts_are_found_and_replaced() {
        let mut m = anthropic_result();
        let texts: Vec<(TextPath, String)> =
            m.tool_result_texts().into_iter().map(|(p, t)| (p, t.to_owned())).collect();
        assert_eq!(
            texts,
            vec![(TextPath::Block(0), "first".to_owned()), (TextPath::BlockPart(1, 1), "second".to_owned())]
        );
        m.set_text(TextPath::BlockPart(1, 1), "2nd".into());
        m.set_text(TextPath::Block(0), "1st".into());
        m.set_text(TextPath::BlockPart(1, 0), "not text".into());
        assert_eq!(m.content[0]["content"], json!("1st"));
        assert_eq!(m.content[1]["content"][1]["text"], json!("2nd"));
        assert_eq!(m.content[1]["content"][0]["type"], json!("image"));
    }

    #[test]
    fn content_tokens_are_the_skeleton_plus_each_text() {
        let counter = CharEstimate;
        let m = anthropic_result();
        let texts: usize = m.tool_result_texts().iter().map(|(_, t)| counter.count(t)).sum();
        assert_eq!(m.content_tokens(&counter), m.skeleton_tokens(&counter) + texts);
        let tool = Message::new("tool", "abcdefgh");
        assert_eq!(tool.skeleton_tokens(&counter), 0);
        assert_eq!(tool.content_tokens(&counter), 2);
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
