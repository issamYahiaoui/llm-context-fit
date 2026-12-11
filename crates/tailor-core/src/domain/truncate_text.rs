//! Plain-text truncation at sentence, then word, then character boundaries.
//!
//! Two modes: keep the head and put the note at the end, or keep the head and the tail and
//! put the note in the middle.

use super::Truncation;
use super::policy::TextMode;
use super::report::TruncationKind;
use super::search::gallop;
use crate::ports::TokenCounter;

/// The note appended to cut text.
pub fn marker(omitted: usize, total: usize) -> String {
    format!(" [truncated: {omitted} of {total} chars omitted]")
}

const SHORT_MARKER: &str = "[truncated]";

/// Finds the byte offsets where a cut may fall.
type Boundaries = fn(&str) -> Vec<usize>;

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
    let boundaries: [Boundaries; 3] = [sentence_ends, word_ends, char_ends];
    for find in boundaries {
        let cuts = find(text);
        if let Some((_, (content, tokens, kept))) = gallop(cuts.len(), |i| fits(cuts[i])) {
            return Truncation { content, tokens, kind: TruncationKind::Text, kept, total };
        }
    }
    fallback(total, target, counter)
}

/// [`truncate_text_counted`] in the given [`TextMode`].
pub fn truncate_text_in_mode(
    text: &str,
    known: Option<usize>,
    target: usize,
    mode: TextMode,
    counter: &dyn TokenCounter,
) -> Truncation {
    match mode {
        TextMode::Head => truncate_text_counted(text, known, target, counter),
        TextMode::HeadTail => truncate_head_tail(text, known, target, counter),
    }
}

/// Cuts `text` so it counts at most `target` tokens, keeping its start and its end with
/// the note between them. Units are added to the head and the tail in turn, sentences
/// (and lines) first, then words, then characters.
fn truncate_head_tail(text: &str, known: Option<usize>, target: usize, counter: &dyn TokenCounter) -> Truncation {
    let total = text.chars().count();
    let tokens = known.unwrap_or_else(|| counter.count(text));
    if tokens <= target {
        return Truncation { content: text.to_owned(), tokens, kind: TruncationKind::Text, kept: total, total };
    }
    let build = |(head_end, tail_start): (usize, usize)| {
        let head = text[..head_end].trim_end();
        let tail = &text[tail_start..];
        let kept = head.chars().count() + tail.chars().count();
        let omitted = total - kept;
        if tail.is_empty() {
            return (format!("{head}{}", marker(omitted, total)), kept);
        }
        let sep = if text[head_end..tail_start].contains('\n') { "\n" } else { " " };
        (format!("{head}{sep}[truncated: {omitted} of {total} chars omitted]{sep}{tail}"), kept)
    };
    let fits = |cut: (usize, usize)| {
        let (candidate, kept) = build(cut);
        let n = counter.count(&candidate);
        (n <= target).then_some((candidate, n, kept))
    };
    let boundaries: [(Boundaries, Boundaries); 3] =
        [(sentence_ends, sentence_starts), (word_ends, word_starts), (char_ends, char_ends)];
    for (ends, starts) in boundaries {
        let cuts = head_and_tail_cuts(&ends(text), &starts(text), text.len());
        if let Some((_, (content, tokens, kept))) = gallop(cuts.len(), |i| fits(cuts[i])) {
            return Truncation { content, tokens, kind: TruncationKind::Text, kept, total };
        }
    }
    fallback(total, target, counter)
}

/// The shortest note that fits, or nothing.
fn fallback(total: usize, target: usize, counter: &dyn TokenCounter) -> Truncation {
    let content = [SHORT_MARKER, ""].into_iter().find(|s| counter.count(s) <= target).unwrap_or("");
    Truncation {
        content: content.to_owned(),
        tokens: counter.count(content),
        kind: TruncationKind::Text,
        kept: 0,
        total,
    }
}

/// Growing (head end, tail start) pairs: one more unit on the head, then one more on the
/// tail, and so on, while the two do not overlap. `ends` and `starts` are ascending.
fn head_and_tail_cuts(ends: &[usize], starts: &[usize], len: usize) -> Vec<(usize, usize)> {
    let head_end = |h: usize| if h == 0 { 0 } else { ends[h - 1] };
    let tail_start = |t: usize| if t == 0 { len } else { starts[starts.len() - t] };
    let (mut h, mut t, mut head_turn) = (0, 0, true);
    let mut out = Vec::new();
    loop {
        let can_head = h < ends.len() && ends[h] <= tail_start(t);
        let can_tail = t < starts.len() && starts[starts.len() - 1 - t] >= head_end(h);
        let take_head = can_head && (head_turn || !can_tail);
        if take_head {
            h += 1;
        } else if can_tail {
            t += 1;
        } else {
            return out;
        }
        head_turn = !take_head;
        out.push((head_end(h), tail_start(t)));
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

/// Byte offsets where a sentence or line starts: after each sentence end and the
/// whitespace that follows it, keeping the indentation of a new line.
fn sentence_starts(text: &str) -> Vec<usize> {
    let mut out: Vec<usize> = sentence_ends(text)
        .into_iter()
        .map(|end| {
            let rest = &text[end..];
            let run = rest.len() - rest.trim_start().len();
            end + rest[..run].rfind('\n').map_or(run, |nl| nl + 1)
        })
        .filter(|&start| start > 0 && !text[start..].trim().is_empty())
        .collect();
    out.dedup();
    out
}

/// Byte offsets of the start of each word after the first.
fn word_starts(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut prev_space = false;
    for (i, c) in text.char_indices() {
        let space = c.is_whitespace();
        if !space && prev_space {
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

    fn head_tail(text: &str, target: usize) -> Truncation {
        truncate_text_in_mode(text, None, target, TextMode::HeadTail, &CharEstimate)
    }

    fn build_log() -> String {
        let mut log = String::from("Compiling tailor v0.9.0\n");
        for i in 0..60 {
            log.push_str(&format!("   Compiling dependency-{i} v1.0.{i}\n"));
        }
        log.push_str("error[E0308]: mismatched types in src/fit.rs:42\n");
        log
    }

    #[test]
    fn head_tail_keeps_the_first_and_last_lines() {
        let t = head_tail(&build_log(), 60);
        assert!(t.content.starts_with("Compiling tailor v0.9.0"), "{}", t.content);
        assert!(t.content.ends_with("error[E0308]: mismatched types in src/fit.rs:42\n"), "{}", t.content);
        assert!(t.content.contains("\n[truncated: "), "{}", t.content);
        assert!(t.tokens <= 60);
    }

    #[test]
    fn head_tail_reports_the_chars_kept_on_both_sides() {
        let log = build_log();
        let t = head_tail(&log, 60);
        let note = t.content.find("[truncated: ").unwrap();
        let shown = t.content.chars().count() - t.content[note..].find(']').map(|e| e + 1).unwrap() - 2;
        assert_eq!(t.kept, shown);
        assert_eq!(t.total, log.chars().count());
    }

    #[test]
    fn head_tail_on_one_line_uses_spaces() {
        let text = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron";
        let t = head_tail(text, 18);
        assert!(t.content.starts_with("alpha"), "{}", t.content);
        assert!(t.content.ends_with("omicron"), "{}", t.content);
        assert!(!t.content.contains('\n'));
    }

    #[test]
    fn head_tail_tiny_targets_still_fit() {
        for target in 0..20 {
            let t = head_tail(&build_log(), target);
            assert!(t.tokens <= target, "target {target}: {}", t.content);
        }
    }

    #[test]
    fn head_tail_short_text_is_unchanged() {
        assert_eq!(head_tail("Short.", 10).content, "Short.");
    }

    #[test]
    fn head_and_tail_alternate_without_overlap() {
        let cuts = head_and_tail_cuts(&[2, 5, 8], &[3, 6, 9], 10);
        assert_eq!(cuts, [(2, 10), (2, 9), (5, 9), (5, 6)]);
    }

    #[test]
    fn multibyte_text_is_cut_on_char_boundaries() {
        let text = "日本語のテキスト。".repeat(40);
        let t = truncate_text(&text, 20, &CharEstimate);
        assert!(t.tokens <= 22);
    }
}
