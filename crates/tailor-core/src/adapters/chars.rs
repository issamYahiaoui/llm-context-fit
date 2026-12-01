use crate::ports::TokenCounter;

/// Fallback estimate: one token per four characters, rounded up. No dependencies.
#[derive(Clone, Copy, Debug, Default)]
pub struct CharEstimate;

impl TokenCounter for CharEstimate {
    fn count(&self, text: &str) -> usize {
        text.chars().count().div_ceil(4)
    }

    fn name(&self) -> &str {
        "chars"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_up_per_four_chars() {
        assert_eq!(CharEstimate.count(""), 0);
        assert_eq!(CharEstimate.count("abc"), 1);
        assert_eq!(CharEstimate.count("abcde"), 2);
        assert_eq!(CharEstimate.count("日本語の"), 1);
    }
}
