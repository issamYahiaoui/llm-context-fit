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
}
