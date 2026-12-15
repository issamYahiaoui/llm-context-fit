use bpe_openai::{Tokenizer, cl100k_base, o200k_base};

use crate::ports::TokenCounter;

/// A tiktoken encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// GPT-4o, GPT-4.1, GPT-5 and the o-series.
    O200kBase,
    /// GPT-4 and GPT-3.5.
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
            Encoding::O200kBase => Self { bpe: o200k_base(), name: "o200k" },
            Encoding::Cl100kBase => Self { bpe: cl100k_base(), name: "cl100k" },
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

    #[test]
    fn counts_match_reference_tokenizer() {
        // Reference counts from the Python `tiktoken` package.
        let o200k = Tiktoken::new(Encoding::O200kBase);
        let cl100k = Tiktoken::new(Encoding::Cl100kBase);
        for (text, o200k_tokens, cl100k_tokens) in [
            ("", 0, 0),
            ("hello world", 2, 2),
            ("The quick brown fox.", 5, 5),
            ("日本語のテキスト", 6, 8),
            ("<|endoftext|> x", 8, 8),
        ] {
            assert_eq!(o200k.count(text), o200k_tokens, "o200k {text}");
            assert_eq!(cl100k.count(text), cl100k_tokens, "cl100k {text}");
        }
    }

    #[test]
    fn count_within_agrees_with_count_at_the_limit() {
        let log: String = (0..400).map(|i| format!("line {i}: error E{i:04} in módulo_{i} 日本語\n")).collect();
        let json =
            format!("[{}]", (0..300).map(|i| format!("{{\"id\":{i},\"v\":\"x{i}\"}}")).collect::<Vec<_>>().join(","));
        for encoding in [Encoding::O200kBase, Encoding::Cl100kBase] {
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
