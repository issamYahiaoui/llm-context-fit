//! Terminal rendering of a report.

use std::fmt::Write;

use tailor_core::{Change, Report};

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";
const RESET: &str = "\x1b[0m";

struct Style(bool);

impl Style {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.0 { format!("{code}{text}{RESET}") } else { text.to_owned() }
    }
}

/// Renders the report as a table. `color` adds ANSI colours.
pub fn render(report: &Report, color: bool) -> String {
    let s = Style(color);
    let mut out = String::new();
    let saved = report.tokens_before.saturating_sub(report.tokens_after);
    let _ = writeln!(
        out,
        "{} budget {} tokens, counted with {}",
        s.paint(BOLD, "tailor"),
        thousands(report.budget),
        report.counter
    );
    let _ =
        writeln!(out, "  before {:>9} tokens  {:>4} messages", thousands(report.tokens_before), report.messages_before);
    let _ = writeln!(
        out,
        "  after  {:>9} tokens  {:>4} messages  {}",
        thousands(report.tokens_after),
        report.messages_after,
        s.paint(GREEN, &format!("-{} tokens", thousands(saved)))
    );
    if report.changes.is_empty() {
        let _ = writeln!(out, "\n  {}", s.paint(GREEN, "fits as is: nothing changed"));
        return out;
    }
    let _ = writeln!(
        out,
        "\n  {}",
        s.paint(DIM, &format!("{:<6} {:<10} {:<11} {:<17} detail", "msg", "role", "action", "tokens"))
    );
    for change in &report.changes {
        let (msg, role, action, tokens, detail, why) = row(change, &s);
        let _ = writeln!(out, "  {msg:<6} {role:<10} {action} {tokens:<17} {detail}");
        let _ = writeln!(out, "  {:<29}{}", "", s.paint(DIM, &why));
    }
    out
}

fn row(change: &Change, s: &Style) -> (String, String, String, String, String, String) {
    match change {
        Change::Truncated {
            index,
            block,
            part,
            role,
            kind,
            kept,
            total,
            unit,
            tokens_before,
            tokens_after,
            reason,
        } => (
            match (block, part) {
                (Some(b), Some(p)) => format!("#{index}.{b}.{p}"),
                (Some(b), None) => format!("#{index}.{b}"),
                _ => format!("#{index}"),
            },
            role.clone(),
            s.paint(YELLOW, &format!("{:<11}", "truncated")),
            format!("{} → {}", thousands(*tokens_before), thousands(*tokens_after)),
            format!(
                "{}: kept {kept} of {total} {unit}",
                serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
            ),
            reason.clone(),
        ),
        Change::Summarized { indices, tokens_before, tokens_after, reason } => (
            span(indices),
            "-".to_owned(),
            s.paint(CYAN, &format!("{:<11}", "summarized")),
            format!("{} → {}", thousands(*tokens_before), thousands(*tokens_after)),
            format!("{} messages into one", indices.len()),
            reason.clone(),
        ),
        Change::Dropped { index, role, tokens, reason } => (
            format!("#{index}"),
            role.clone(),
            s.paint(RED, &format!("{:<11}", "dropped")),
            format!("{} → 0", thousands(*tokens)),
            String::new(),
            reason.clone(),
        ),
    }
}

fn span(indices: &[usize]) -> String {
    match (indices.first(), indices.last()) {
        (Some(a), Some(b)) if a != b => format!("#{a}-{b}"),
        (Some(a), _) => format!("#{a}"),
        _ => String::new(),
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_groups_digits() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(1234567), "1,234,567");
    }

    #[test]
    fn renders_without_colour() {
        let report = Report {
            budget: 100,
            counter: "chars".into(),
            tokens_before: 150,
            tokens_after: 90,
            messages_before: 3,
            messages_after: 2,
            changes: vec![Change::Dropped { index: 1, role: "user".into(), tokens: 60, reason: "over budget".into() }],
        };
        let text = render(&report, false);
        assert!(text.contains("#1"));
        assert!(text.contains("dropped"));
        assert!(!text.contains('\x1b'));
    }
}
