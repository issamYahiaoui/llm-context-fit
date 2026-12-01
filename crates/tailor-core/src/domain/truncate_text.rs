//! Plain-text truncation at sentence, then word, then character boundaries.

use super::Truncation;
use super::report::TruncationKind;
use super::search::gallop;
use crate::ports::TokenCounter;

/// The note appended to cut text.
pub fn marker(omitted: usize, total: usize) -> String {
    format!(" [truncated: {omitted} of {total} chars omitted]")
}

const SHORT_MARKER: &str = "[truncated]";

/// Cuts `text` so it counts at most `target` tokens, preferring sentence boundaries.
///
/// The result always fits: when not even the note fits, a shorter note or an empty
/// string is returned.
pub fn truncate_text(text: &str, target: usize, counter: &dyn TokenCounter) -> Truncation {
    truncate_text_counted(text, None, target, counter)
}

/// [`truncate_text`] when the caller already knows how many tokens `text` has.
pub fn truncate_text_counted(
    text: &str,
    known: Option<usize>,
    target: usize,
    counter: &dyn TokenCounter,
) -> Truncation {
    let total = text.chars().count();
    let tokens = known.unwrap_or_else(|| counter.count(text));
    if tokens <= target {
        return Truncation { content: text.to_owned(), tokens, kind: TruncationKind::Text, kept: total, total };
    }
    let build = |end: usize| {
        let kept = text[..end].trim_end();
        let kept_chars = kept.chars().count();
        (format!("{kept}{}", marker(total - kept_chars, total)), kept_chars)
    };
    let fits = |end: usize| {
        let (candidate, kept) = build(end);
        let n = counter.count(&candidate);
        (n <= target).then_some((candidate, n, kept))
    };
    let boundaries: [fn(&str) -> Vec<usize>; 3] = [sentence_ends, word_ends, char_ends];
    for find in boundaries {
        let cuts = find(text);
        if let Some((_, (content, tokens, kept))) = gallop(cuts.len(), |i| fits(cuts[i])) {
            return Truncation { content, tokens, kind: TruncationKind::Text, kept, total };
        }
    }
    let fallback = [SHORT_MARKER, ""].into_iter().find(|s| counter.count(s) <= target).unwrap_or("");
    Truncation {
        content: fallback.to_owned(),
        tokens: counter.count(fallback),
        kind: TruncationKind::Text,
        kept: 0,
        total,
    }
}

/// Byte offsets just after each sentence end (`.`, `!`, `?` before whitespace, or a
/// full-width `。`, `！`, `？`) and before each line break.
fn sentence_ends(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next_is_space = chars.peek().is_none_or(|(_, n)| n.is_whitespace());
        match c {
            '.' | '!' | '?' if next_is_space => out.push(i + 1),
            '。' | '！' | '？' => out.push(i + c.len_utf8()),
            '\n' if i > 0 => out.push(i),
            _ => {}
        }
    }
    out.dedup();
    out
}

/// Byte offsets of the end of each word.
fn word_ends(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut prev_space = true;
    for (i, c) in text.char_indices() {
        let space = c.is_whitespace();
        if space && !prev_space {
            out.push(i);
        }
        prev_space = space;
    }
    out
}

/// Byte offsets of every character boundary after the first character.
fn char_ends(text: &str) -> Vec<usize> {
    text.char_indices().skip(1).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::CharEstimate;

    #[test]
    fn short_text_is_unchanged() {
        let t = truncate_text("Hello.", 10, &CharEstimate);
        assert_eq!(t.content, "Hello.");
        assert_eq!(t.kept, t.total);
    }

    #[test]
    fn cuts_at_the_last_sentence_that_fits() {
        let text = "First sentence here. Second sentence here. Third sentence is long enough to cut. And a fourth one that pushes it further.";
        let t = truncate_text(text, 22, &CharEstimate);
        assert!(t.content.starts_with("First sentence here. Second sentence here."), "{}", t.content);
        assert!(t.content.ends_with("chars omitted]"));
        assert!(t.tokens <= 22);
    }

    #[test]
    fn falls_back_to_words_then_chars() {
        let text = "one two three four five six seven eight nine ten eleven twelve";
        let t = truncate_text(text, 12, &CharEstimate);
        assert!(t.content.starts_with("one two"), "{}", t.content);
        let t = truncate_text(&"x".repeat(400), 12, &CharEstimate);
        assert!(t.content.starts_with("xxx"));
        assert!(t.tokens <= 12);
    }

    #[test]
    fn tiny_targets_still_fit() {
        for target in 0..12 {
            let t = truncate_text(&"word. ".repeat(50), target, &CharEstimate);
            assert!(t.tokens <= target, "target {target}: {}", t.content);
        }
    }

    #[test]
    fn full_width_sentence_ends_are_boundaries() {
        let text = "これは文です。".repeat(30);
        let t = truncate_text(&text, 15, &CharEstimate);
        assert!(t.content.starts_with("これは文です。"));
        assert!(t.content.contains("。 [truncated"), "{}", t.content);
    }

    #[test]
    fn multibyte_text_is_cut_on_char_boundaries() {
        let text = "日本語のテキスト。".repeat(40);
        let t = truncate_text(&text, 20, &CharEstimate);
        assert!(t.tokens <= 22);
    }
}
