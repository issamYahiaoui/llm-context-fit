//! Domain: pure data and logic, no I/O.

pub mod message;
pub mod policy;
pub mod report;
pub mod share;
pub mod truncate_json;
pub mod truncate_text;

mod search;

/// Result of cutting one piece of content down to a token target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Truncation {
    /// The new content.
    pub content: String,
    /// Tokens in the new content.
    pub tokens: usize,
    /// What kind of cut was made.
    pub kind: report::TruncationKind,
    /// Units kept at the top level (items, fields or characters).
    pub kept: usize,
    /// Units present before the cut.
    pub total: usize,
}
