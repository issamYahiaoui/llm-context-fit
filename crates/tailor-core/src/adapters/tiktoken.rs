use bpe_openai::Tokenizer;

use crate::ports::TokenCounter;

/// A tiktoken encoding. Each variant exists only when its Cargo feature (`o200k`,
/// `cl100k`) is on, so a build links only the tables it can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// GPT-4o, GPT-4.1, GPT-5 and the o-series.
    #[cfg(feature = "o200k")]
    O200kBase,
    /// GPT-4 and GPT-3.5.
    #[cfg(feature = "cl100k")]
    Cl100kBase,
}

/// Exact tiktoken token counts for OpenAI encodings, through GitHub's `bpe-openai`,
/// which produces the same tokens as tiktoken at about twice the speed of `tiktoken-rs`.
/// Special-token text is counted as ordinary text.
pub struct Tiktoken {
    bpe: &'static Tokenizer,
    name: &'static str,
}

impl Tiktoken {
    /// Loads the encoding once per process; later calls reuse it.
    pub fn new(encoding: Encoding) -> Self {
        match encoding {
            #[cfg(feature = "o200k")]
            Encoding::O200kBase => Self { bpe: bpe_openai::o200k_base(), name: "o200k" },
            #[cfg(feature = "cl100k")]
            Encoding::Cl100kBase => Self { bpe: bpe_openai::cl100k_base(), name: "cl100k" },
        }
    }
}

impl TokenCounter for Tiktoken {
    fn count(&self, text: &str) -> usize {
        self.bpe.count(text)
    }

    /// Stops encoding once the count passes `limit`, so text far over a budget costs
    /// about as much as `limit` tokens to reject.
    fn count_within(&self, text: &str, limit: usize) -> Option<usize> {
        self.bpe.count_till_limit(&self.bpe.normalize(text), limit)
    }

    fn name(&self) -> &str {
        self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The encodings in this build, each with its reference counts from the Python
    /// `tiktoken` package for the texts in [`TEXTS`].
    fn encodings() -> Vec<(Encoding, [usize; 5])> {
        vec![
            #[cfg(feature = "o200k")]
            (Encoding::O200kBase, [0, 2, 5, 6, 8]),
            #[cfg(feature = "cl100k")]
            (Encoding::Cl100kBase, [0, 2, 5, 8, 8]),
        ]
    }

    const TEXTS: [&str; 5] = ["", "hello world", "The quick brown fox.", "日本語のテキスト", "<|endoftext|> x"];

    #[test]
    fn counts_match_reference_tokenizer() {
        for (encoding, expected) in encodings() {
            let counter = Tiktoken::new(encoding);
            for (text, tokens) in TEXTS.iter().zip(expected) {
                assert_eq!(counter.count(text), tokens, "{} {text}", counter.name());
            }
        }
    }

    #[test]
    fn count_within_agrees_with_count_at_the_limit() {
        let log: String = (0..400).map(|i| format!("line {i}: error E{i:04} in módulo_{i} 日本語\n")).collect();
        let json =
            format!("[{}]", (0..300).map(|i| format!("{{\"id\":{i},\"v\":\"x{i}\"}}")).collect::<Vec<_>>().join(","));
        for (encoding, _) in encodings() {
            let counter = Tiktoken::new(encoding);
            for text in ["", "hello world", "<|endoftext|> x", log.as_str(), json.as_str()] {
                let exact = counter.count(text);
                assert_eq!(counter.count_within(text, exact), Some(exact), "{text:.20}");
                assert_eq!(counter.count_within(text, exact + 5), Some(exact));
                if exact > 0 {
                    assert_eq!(counter.count_within(text, exact - 1), None, "{text:.20}");
                    assert_eq!(counter.count_within(text, exact / 10), None);
                }
            }
        }
    }
}
