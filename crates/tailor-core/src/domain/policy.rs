//! Budget policies: what may be pinned, cut, summarised or dropped, and in which order.

use serde::{Deserialize, Serialize};

use crate::domain::message::{Message, groups};

/// One way of reducing a conversation, applied in the order the policy lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// Cut tool results structurally, oldest first, down to `min_tool_result_tokens`.
    TruncateToolResults,
    /// Cut every tool result by the same share of its size, so no single result becomes a
    /// stub while others stay whole. Never below `min_tool_result_tokens`.
    TruncateToolResultsEvenly,
    /// Replace the oldest run of unpinned messages with one summary (needs a summariser).
    Summarize,
    /// Drop the oldest unpinned messages, keeping tool calls with their results.
    DropOldest,
}

/// Which part of a plain-text tool result survives a cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextMode {
    /// Keep the start; the note goes at the end.
    #[default]
    Head,
    /// Keep the start and the end; the note goes in the middle. For logs, where the last
    /// lines carry the error.
    HeadTail,
}

/// How `fit` may change a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// Pin every `system` and `developer` message.
    pub pin_system: bool,
    /// Pin the last `user` message.
    pub pin_last_user: bool,
    /// Extra message indices to pin.
    pub pin: Vec<usize>,
    /// Pin the first N messages, not counting `system` and `developer` ones.
    pub keep_first_n: usize,
    /// Pin the last N messages, not counting `system` and `developer` ones.
    pub keep_last_n: usize,
    /// Cut every unpinned tool result to at most this many tokens, even under budget.
    pub tool_result_max_tokens: Option<usize>,
    /// Never cut a tool result below this many tokens; drop it instead.
    pub min_tool_result_tokens: usize,
    /// Which part of a plain-text tool result a cut keeps.
    pub text_mode: TextMode,
    /// Token limit for the summary.
    pub summary_max_tokens: usize,
    /// Role of the summary message.
    pub summary_role: String,
    /// Strategies, in order.
    pub strategies: Vec<Strategy>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            pin_system: true,
            pin_last_user: true,
            pin: Vec::new(),
            keep_first_n: 0,
            keep_last_n: 0,
            tool_result_max_tokens: None,
            min_tool_result_tokens: 32,
            text_mode: TextMode::Head,
            summary_max_tokens: 256,
            summary_role: "system".to_owned(),
            strategies: vec![Strategy::TruncateToolResults, Strategy::Summarize, Strategy::DropOldest],
        }
    }
}

impl Policy {
    /// Which input messages are pinned, by index.
    ///
    /// A message kept by `keep_first_n` or `keep_last_n` pins its whole tool group with it:
    /// a call and its results are kept unchanged together, so the count can exceed N.
    pub fn pinned(&self, messages: &[Message]) -> Vec<bool> {
        let last_user = messages.iter().rposition(|m| m.role == "user" && !m.is_tool_result());
        let mut pinned: Vec<bool> = messages
            .iter()
            .enumerate()
            .map(|(i, m)| {
                m.pinned
                    || (self.pin_system && is_system(m))
                    || (self.pin_last_user && Some(i) == last_user)
                    || self.pin.contains(&i)
            })
            .collect();
        let kept = self.kept_by_position(messages);
        for range in groups(messages) {
            if range.clone().any(|i| kept[i]) {
                range.for_each(|i| pinned[i] = true);
            }
        }
        pinned
    }

    /// Messages within `keep_first_n` of the start or `keep_last_n` of the end.
    fn kept_by_position(&self, messages: &[Message]) -> Vec<bool> {
        let conversation: Vec<usize> = (0..messages.len()).filter(|&i| !is_system(&messages[i])).collect();
        let tail_start = conversation.len().saturating_sub(self.keep_last_n);
        let mut kept = vec![false; messages.len()];
        for (position, &i) in conversation.iter().enumerate() {
            kept[i] = position < self.keep_first_n || position >= tail_start;
        }
        kept
    }
}

fn is_system(message: &Message) -> bool {
    matches!(message.role.as_str(), "system" | "developer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_policy_json_fills_defaults() {
        let p: Policy = serde_json::from_str(r#"{"strategies": ["drop_oldest"], "pin": [2]}"#).unwrap();
        assert_eq!(p.strategies, vec![Strategy::DropOldest]);
        assert_eq!(p.pin, vec![2]);
        assert!(p.pin_system);
    }

    #[test]
    fn evenly_strategy_has_a_snake_case_name() {
        let p: Policy = serde_json::from_str(r#"{"strategies": ["truncate_tool_results_evenly"]}"#).unwrap();
        assert_eq!(p.strategies, vec![Strategy::TruncateToolResultsEvenly]);
    }

    #[test]
    fn text_mode_defaults_to_head_and_reads_head_tail() {
        assert_eq!(Policy::default().text_mode, TextMode::Head);
        let p: Policy = serde_json::from_str(r#"{"text_mode": "head_tail"}"#).unwrap();
        assert_eq!(p.text_mode, TextMode::HeadTail);
        assert!(serde_json::from_str::<Policy>(r#"{"text_mode": "tail"}"#).is_err());
    }

    fn conversation() -> Vec<Message> {
        serde_json::from_value(serde_json::json!([
            {"role": "system", "content": "Be brief."},
            {"role": "user", "content": "Set the task."},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "f", "arguments": "{}"}}
            ]},
            {"role": "tool", "tool_call_id": "c1", "content": "result"},
            {"role": "assistant", "content": "Done."},
            {"role": "user", "content": "Thanks."}
        ]))
        .unwrap()
    }

    fn only(policy: Policy) -> Vec<bool> {
        Policy { pin_system: false, pin_last_user: false, ..policy }.pinned(&conversation())
    }

    #[test]
    fn keep_first_n_skips_system_messages() {
        let pinned = only(Policy { keep_first_n: 1, ..Policy::default() });
        assert_eq!(pinned, [false, true, false, false, false, false]);
    }

    #[test]
    fn keep_last_n_pins_the_whole_tool_group() {
        let pinned = only(Policy { keep_last_n: 3, ..Policy::default() });
        assert_eq!(pinned, [false, false, true, true, true, true]);
    }

    #[test]
    fn keep_n_larger_than_the_conversation_pins_everything_but_system() {
        let pinned = only(Policy { keep_first_n: 99, ..Policy::default() });
        assert_eq!(pinned, [false, true, true, true, true, true]);
    }

    #[test]
    fn keep_fields_default_to_zero() {
        assert_eq!(only(Policy::default()), [false; 6]);
    }

    #[test]
    fn unknown_policy_fields_are_rejected() {
        assert!(serde_json::from_str::<Policy>(r#"{"pin_sytem": false}"#).is_err());
    }
}
