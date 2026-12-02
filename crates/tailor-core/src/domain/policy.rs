//! Budget policies: what may be pinned, cut, summarised or dropped, and in which order.

use serde::{Deserialize, Serialize};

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
    /// Cut every unpinned tool result to at most this many tokens, even under budget.
    pub tool_result_max_tokens: Option<usize>,
    /// Never cut a tool result below this many tokens; drop it instead.
    pub min_tool_result_tokens: usize,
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
            tool_result_max_tokens: None,
            min_tool_result_tokens: 32,
            summary_max_tokens: 256,
            summary_role: "system".to_owned(),
            strategies: vec![Strategy::TruncateToolResults, Strategy::Summarize, Strategy::DropOldest],
        }
    }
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
    fn unknown_policy_fields_are_rejected() {
        assert!(serde_json::from_str::<Policy>(r#"{"pin_sytem": false}"#).is_err());
    }
}
