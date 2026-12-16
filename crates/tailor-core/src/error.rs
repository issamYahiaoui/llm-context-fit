//! Typed errors raised by `fit`.

use thiserror::Error;

/// Why a conversation could not be fitted.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum FitError {
    /// Every allowed strategy ran and the conversation is still over budget: what is
    /// left is pinned, or the policy allows nothing more.
    #[error("budget of {budget} tokens is unreachable: the policy could only reach {reached}")]
    BudgetUnreachable { budget: usize, reached: usize },
    /// The policy refers to a message that does not exist.
    #[error("invalid policy: {0}")]
    InvalidPolicy(String),
    /// The input could not be read as a list of chat messages.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The token counter name is not known, or names an encoding this build left out.
    #[error("{}", crate::adapters::unknown_counter_message(.0))]
    UnknownCounter(String),
    /// The summariser callback failed.
    #[error("summariser failed: {0}")]
    SummarizerFailed(String),
    /// A token counter supplied by the caller failed or returned something other than a
    /// non-negative integer. Raised by the bindings, which own the callback.
    #[error("token counter failed: {0}")]
    CounterFailed(String),
}

impl FitError {
    /// Stable snake_case name of the error, shared by every binding.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::BudgetUnreachable { .. } => "budget_unreachable",
            Self::InvalidPolicy(_) => "invalid_policy",
            Self::InvalidInput(_) => "invalid_input",
            Self::UnknownCounter(_) => "unknown_counter",
            Self::SummarizerFailed(_) => "summarizer_failed",
            Self::CounterFailed(_) => "counter_failed",
        }
    }
}
