//! Token counter implementations.

mod chars;
#[cfg(feature = "tiktoken")]
mod tiktoken;

pub use chars::CharEstimate;
#[cfg(feature = "tiktoken")]
pub use tiktoken::{Encoding, Tiktoken};

use crate::error::FitError;
use crate::ports::TokenCounter;

/// Names accepted by [`counter_by_name`].
pub const COUNTER_NAMES: &[&str] = &["o200k", "cl100k", "chars"];

/// Looks up a counter by name: `o200k`, `cl100k` (tiktoken encodings) or `chars`.
pub fn counter_by_name(name: &str) -> Result<Box<dyn TokenCounter + Send + Sync>, FitError> {
    match name {
        "chars" => Ok(Box::new(CharEstimate)),
        #[cfg(feature = "tiktoken")]
        "o200k" | "o200k_base" => Ok(Box::new(Tiktoken::new(Encoding::O200kBase))),
        #[cfg(feature = "tiktoken")]
        "cl100k" | "cl100k_base" => Ok(Box::new(Tiktoken::new(Encoding::Cl100kBase))),
        other => Err(FitError::UnknownCounter(other.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_resolve_and_unknown_fail() {
        assert_eq!(counter_by_name("chars").unwrap().name(), "chars");
        assert!(matches!(counter_by_name("gpt2"), Err(FitError::UnknownCounter(_))));
    }
}
