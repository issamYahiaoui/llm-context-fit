//! Differential test: the `bpe-openai` adapter counts exactly what `tiktoken-rs` counts.
//! Each test runs when its encoding is in the build.
#![cfg(any(feature = "o200k", feature = "cl100k"))]

use proptest::prelude::*;
use tailor_core::{Encoding, Tiktoken, TokenCounter};

fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[ \\t\\n\\ra-zA-Z0-9'.,!?{}\\[\\]\":/_-]{0,200}",
        "([A-Z][a-z]+('s|'re|'ll)? ){0,20}[\\n ]{0,4}",
        "[ \\u{00e9}\\u{4e2d}\\u{0627}\\u{1f600}\\u{0301}a-z]{0,80}",
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[cfg(feature = "o200k")]
    #[test]
    fn o200k_matches_tiktoken_rs(s in text()) {
        let ours = Tiktoken::new(Encoding::O200kBase);
        prop_assert_eq!(ours.count(&s), tiktoken_rs::o200k_base_singleton().count_ordinary(&s));
    }

    #[cfg(feature = "cl100k")]
    #[test]
    fn cl100k_matches_tiktoken_rs(s in text()) {
        let ours = Tiktoken::new(Encoding::Cl100kBase);
        prop_assert_eq!(ours.count(&s), tiktoken_rs::cl100k_base_singleton().count_ordinary(&s));
    }

    /// The early-stopping count gives the same answer as a full count at, just above and
    /// just below the true size.
    #[cfg(feature = "o200k")]
    #[test]
    fn count_within_matches_tiktoken_rs_at_the_limit(s in text()) {
        let ours = Tiktoken::new(Encoding::O200kBase);
        let exact = tiktoken_rs::o200k_base_singleton().count_ordinary(&s);
        prop_assert_eq!(ours.count_within(&s, exact), Some(exact));
        prop_assert_eq!(ours.count_within(&s, exact + 1), Some(exact));
        if exact > 0 {
            prop_assert_eq!(ours.count_within(&s, exact - 1), None);
        }
    }
}

#[cfg(feature = "o200k")]
#[test]
fn example_session_matches_line_by_line() {
    let text = include_str!("../../../examples/agent-session.json");
    let ours = Tiktoken::new(Encoding::O200kBase);
    for line in text.lines() {
        assert_eq!(ours.count(line), tiktoken_rs::o200k_base_singleton().count_ordinary(line), "{line}");
    }
    assert_eq!(ours.count(text), tiktoken_rs::o200k_base_singleton().count_ordinary(text));
}
