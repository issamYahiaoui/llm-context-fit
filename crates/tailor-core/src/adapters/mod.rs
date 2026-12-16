//! Token counter implementations.

mod chars;
#[cfg(any(feature = "o200k", feature = "cl100k"))]
mod tiktoken;

pub use chars::CharEstimate;
#[cfg(any(feature = "o200k", feature = "cl100k"))]
pub use tiktoken::{Encoding, Tiktoken};

use crate::error::FitError;
use crate::ports::TokenCounter;

/// Names [`counter_by_name`] accepts in this build. `chars` is always there; `o200k` and
/// `cl100k` depend on the Cargo features of the same name.
pub const COUNTER_NAMES: &[&str] = &[
    #[cfg(feature = "o200k")]
    "o200k",
    #[cfg(feature = "cl100k")]
    "cl100k",
    "chars",
];

/// Counters a build can leave out; each is added back by the Cargo feature of the same name.
const OPTIONAL_COUNTERS: &[&str] = &["o200k", "cl100k"];

/// Looks up a counter by name: `o200k`, `cl100k` (tiktoken encodings) or `chars`.
pub fn counter_by_name(name: &str) -> Result<Box<dyn TokenCounter + Send + Sync>, FitError> {
    match name {
        "chars" => Ok(Box::new(CharEstimate)),
        #[cfg(feature = "o200k")]
        "o200k" | "o200k_base" => Ok(Box::new(Tiktoken::new(Encoding::O200kBase))),
        #[cfg(feature = "cl100k")]
        "cl100k" | "cl100k_base" => Ok(Box::new(Tiktoken::new(Encoding::Cl100kBase))),
        other => Err(FitError::UnknownCounter(other.to_owned())),
    }
}

/// The text of [`FitError::UnknownCounter`]: what this build has and, for a counter that was
/// left out, the feature that adds it back.
pub(crate) fn unknown_counter_message(name: &str) -> String {
    let have = COUNTER_NAMES.join(", ");
    let base = name.strip_suffix("_base").unwrap_or(name);
    if OPTIONAL_COUNTERS.contains(&base) {
        format!("token counter '{name}' is not in this build (it has: {have}); rebuild with the `{base}` feature")
    } else {
        format!("unknown token counter '{name}' (expected one of: {have})")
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

    #[test]
    fn every_listed_name_resolves() {
        for name in COUNTER_NAMES {
            assert_eq!(counter_by_name(name).unwrap().name(), *name);
        }
    }

    #[test]
    fn unknown_names_list_what_this_build_has() {
        let text = counter_by_name("gpt2").err().unwrap().to_string();
        assert_eq!(text, format!("unknown token counter 'gpt2' (expected one of: {})", COUNTER_NAMES.join(", ")));
    }

    #[cfg(not(feature = "cl100k"))]
    #[test]
    fn a_left_out_encoding_names_its_feature() {
        let text = counter_by_name("cl100k_base").err().unwrap().to_string();
        assert!(text.contains("not in this build"), "{text}");
        assert!(text.ends_with("rebuild with the `cl100k` feature"), "{text}");
    }

    #[cfg(not(feature = "o200k"))]
    #[test]
    fn a_left_out_o200k_names_its_feature() {
        let text = counter_by_name("o200k").err().unwrap().to_string();
        assert!(text.ends_with("rebuild with the `o200k` feature"), "{text}");
    }
}
