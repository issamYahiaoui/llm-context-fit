//! The `fit` use case: bring a conversation under a token budget.
//!
//! Order of work: pin, apply the per-result cap, then run the policy's strategies in
//! order until the conversation fits. Tool calls and their results are kept or removed
//! together, so the output stays a valid conversation.

use std::collections::BTreeMap;

use crate::domain::message::{Message, REPLY_OVERHEAD, TextPath, groups};
use crate::domain::policy::{Policy, Strategy};
use crate::domain::report::{Change, Report};
use crate::domain::share::even_targets;
use crate::domain::truncate_json::truncate_json_counted;
use crate::domain::truncate_text::{truncate_text, truncate_text_counted};
use crate::error::FitError;
use crate::ports::{Summarizer, TokenCounter};

/// The fitted conversation and what was done to it.
#[derive(Clone, Debug, PartialEq)]
pub struct FitOutcome {
    pub messages: Vec<Message>,
    pub report: Report,
}

/// Fits `messages` into `budget` tokens as counted by `counter`.
///
/// Guarantees on success: the result counts at most `budget` tokens; pinned messages
/// are present and unchanged; every cut JSON tool result still parses.
pub fn fit(
    messages: Vec<Message>,
    budget: usize,
    policy: &Policy,
    counter: &dyn TokenCounter,
    summarizer: Option<&dyn Summarizer>,
) -> Result<FitOutcome, FitError> {
    if let Some(bad) = policy.pin.iter().find(|&&i| i >= messages.len()) {
        return Err(FitError::InvalidPolicy(format!(
            "pin index {bad} is out of range for {} messages",
            messages.len()
        )));
    }
    let mut run = Run::new(messages, budget, policy, counter);
    if let Some(cap) = policy.tool_result_max_tokens {
        run.cap_tool_results(cap);
    }
    for strategy in &policy.strategies {
        if run.fits() {
            break;
        }
        match strategy {
            Strategy::TruncateToolResults => run.truncate_tool_results(),
            Strategy::TruncateToolResultsEvenly => run.truncate_tool_results_evenly(),
            Strategy::Summarize => {
                if let Some(summarizer) = summarizer {
                    run.summarize(summarizer)?;
                }
            }
            Strategy::DropOldest => run.drop_oldest(),
        }
    }
    if !run.fits() {
        return Err(FitError::BudgetUnreachable { budget, reached: run.total });
    }
    Ok(run.finish())
}

/// An input message, as the report describes it.
#[derive(Clone, Debug, PartialEq)]
struct Covered {
    index: usize,
    role: String,
    tokens: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Origin {
    Input(usize),
    Summary(Vec<Covered>),
}

/// One tool-result text inside a message that may be cut.
#[derive(Clone, Debug)]
struct Piece {
    path: TextPath,
    original: String,
    /// Tokens of the original text, counted once.
    original_tokens: usize,
    tokens: usize,
}

#[derive(Clone, Debug)]
struct Slot {
    origin: Origin,
    group: usize,
    message: Message,
    original_tokens: usize,
    /// Tokens of the content outside the pieces; cuts never change it.
    skeleton_tokens: usize,
    pieces: Vec<Piece>,
    tokens: usize,
    pinned: bool,
}

impl Slot {
    fn new(origin: Origin, group: usize, message: Message, pinned: bool, counter: &dyn TokenCounter) -> Self {
        let pieces: Vec<Piece> = message
            .tool_result_texts()
            .into_iter()
            .map(|(path, text)| {
                let tokens = counter.count(text);
                Piece { path, original: text.to_owned(), original_tokens: tokens, tokens }
            })
            .collect();
        let skeleton_tokens = message.skeleton_tokens(counter);
        let content_tokens = skeleton_tokens + pieces.iter().map(|p| p.tokens).sum::<usize>();
        let tokens = message.tokens_with_content(content_tokens, counter);
        Self { origin, group, message, original_tokens: tokens, skeleton_tokens, pieces, tokens, pinned }
    }

    fn content_tokens(&self) -> usize {
        self.skeleton_tokens + self.pieces.iter().map(|p| p.tokens).sum::<usize>()
    }
}

struct Run<'a> {
    slots: Vec<Slot>,
    budget: usize,
    total: usize,
    tokens_before: usize,
    messages_before: usize,
    next_group: usize,
    policy: &'a Policy,
    counter: &'a dyn TokenCounter,
    /// Keyed by input index and piece number.
    truncations: BTreeMap<(usize, usize), Change>,
    changes: Vec<Change>,
}

impl<'a> Run<'a> {
    fn new(messages: Vec<Message>, budget: usize, policy: &'a Policy, counter: &'a dyn TokenCounter) -> Self {
        let last_user = messages.iter().rposition(|m| m.role == "user" && !m.is_tool_result());
        let mut group_of = vec![0; messages.len()];
        let all_groups = groups(&messages);
        for (g, range) in all_groups.iter().enumerate() {
            for i in range.clone() {
                group_of[i] = g;
            }
        }
        let slots: Vec<Slot> = messages
            .into_iter()
            .enumerate()
            .map(|(i, message)| {
                let pinned = message.pinned
                    || (policy.pin_system && matches!(message.role.as_str(), "system" | "developer"))
                    || (policy.pin_last_user && Some(i) == last_user)
                    || policy.pin.contains(&i);
                Slot::new(Origin::Input(i), group_of[i], message, pinned, counter)
            })
            .collect();
        let total = REPLY_OVERHEAD + slots.iter().map(|s| s.tokens).sum::<usize>();
        Self {
            messages_before: slots.len(),
            slots,
            budget,
            total,
            tokens_before: total,
            next_group: all_groups.len(),
            policy,
            counter,
            truncations: BTreeMap::new(),
            changes: Vec::new(),
        }
    }

    fn fits(&self) -> bool {
        self.total <= self.budget
    }

    fn excess(&self) -> usize {
        self.total.saturating_sub(self.budget)
    }

    /// Every tool-result text that may be cut, oldest first, as (slot, piece) pairs.
    fn cuttable(&self) -> Vec<(usize, usize)> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| !slot.pinned && slot.message.is_tool_result())
            .flat_map(|(i, slot)| (0..slot.pieces.len()).map(move |p| (i, p)))
            .collect()
    }

    fn cap_tool_results(&mut self, cap: usize) {
        for (i, p) in self.cuttable() {
            if self.slots[i].pieces[p].tokens > cap {
                self.cut(i, p, cap, format!("tool result over the {cap}-token cap"));
            }
        }
    }

    fn truncate_tool_results(&mut self) {
        let floor = self.policy.min_tool_result_tokens;
        for (i, p) in self.cuttable() {
            if self.fits() {
                return;
            }
            let current = self.slots[i].pieces[p].tokens;
            let target = current.saturating_sub(self.excess()).max(floor);
            if target < current {
                let reason = format!("over budget by {} tokens; oldest tool results are cut first", self.excess());
                self.cut(i, p, target, reason);
            }
        }
    }

    /// Shares the cut across cuttable tool results by size (see [`even_targets`]). Results at
    /// the floor stop shrinking; the rest of the excess is shared again, for a few rounds.
    fn truncate_tool_results_evenly(&mut self) {
        let floor = self.policy.min_tool_result_tokens;
        for _ in 0..8 {
            let excess = self.excess();
            let before = self.total;
            let cuttable = self.cuttable();
            let sizes: Vec<usize> = cuttable.iter().map(|&(i, p)| self.slots[i].pieces[p].tokens).collect();
            let reason = format!("over budget by {excess} tokens; the cut is shared across tool results by size");
            for (&(i, p), target) in cuttable.iter().zip(even_targets(&sizes, excess, floor)) {
                self.cut(i, p, target, reason.clone());
            }
            if self.fits() || self.total >= before {
                return;
            }
        }
    }

    /// Cuts piece `p` of slot `i` from its original text to `target` tokens if that saves
    /// anything.
    fn cut(&mut self, i: usize, p: usize, target: usize, reason: String) {
        let counter = self.counter;
        let slot = &mut self.slots[i];
        let piece = &mut slot.pieces[p];
        let (text, known) = (piece.original.as_str(), Some(piece.original_tokens));
        let t = truncate_json_counted(text, known, target, counter)
            .unwrap_or_else(|| truncate_text_counted(text, known, target, counter));
        if t.tokens >= piece.tokens {
            return;
        }
        piece.tokens = t.tokens;
        let path = piece.path;
        slot.message.set_text(path, t.content);
        let tokens = slot.message.tokens_with_content(slot.content_tokens(), counter);
        self.total = self.total - slot.tokens + tokens;
        slot.tokens = tokens;
        if let Origin::Input(index) = slot.origin {
            self.truncations.insert(
                (index, p),
                Change::Truncated {
                    index,
                    block: path.block(),
                    part: path.part(),
                    role: slot.message.role.clone(),
                    kind: t.kind,
                    kept: t.kept,
                    total: t.total,
                    unit: t.kind.unit().to_owned(),
                    tokens_before: slot.original_tokens,
                    tokens_after: tokens,
                    reason,
                },
            );
        }
    }

    /// Group ids in conversation order, with whether each may be removed.
    fn group_order(&self) -> Vec<(usize, bool)> {
        let mut out: Vec<(usize, bool)> = Vec::new();
        for slot in &self.slots {
            match out.last_mut() {
                Some((g, removable)) if *g == slot.group => *removable &= !slot.pinned,
                _ => out.push((slot.group, !slot.pinned)),
            }
        }
        out
    }

    fn group_tokens(&self, group: usize) -> usize {
        self.slots.iter().filter(|s| s.group == group).map(|s| s.tokens).sum()
    }

    fn summarize(&mut self, summarizer: &dyn Summarizer) -> Result<(), FitError> {
        let limit = self.policy.summary_max_tokens;
        let role = self.policy.summary_role.clone();
        let summary_cost = Message::new(role.clone(), "").tokens(self.counter) + limit;
        let needed = self.excess() + summary_cost;
        let mut chosen = Vec::new();
        let mut freed = 0;
        for (group, removable) in self.group_order().into_iter().skip_while(|(_, r)| !r) {
            if !removable || freed >= needed {
                break;
            }
            freed += self.group_tokens(group);
            chosen.push(group);
        }
        if freed <= summary_cost {
            return Ok(());
        }
        let taken: Vec<&Slot> = self.slots.iter().filter(|s| chosen.contains(&s.group)).collect();
        let inputs: Vec<Message> = taken.iter().map(|s| s.message.clone()).collect();
        let text = summarizer.summarize(&inputs, limit).map_err(FitError::SummarizerFailed)?;
        let text = truncate_text(&text, limit, self.counter).content;
        let summary =
            Slot::new(Origin::Summary(Vec::new()), self.next_group, Message::new(role, text), false, self.counter);
        let tokens = summary.tokens;
        if tokens >= freed {
            return Ok(());
        }
        let covered: Vec<Covered> = taken.iter().flat_map(|s| covered(s)).collect();
        let indices: Vec<usize> = covered.iter().map(|c| c.index).collect();
        let tokens_before = covered.iter().map(|c| c.tokens).sum();
        let reason = format!("over budget by {} tokens; oldest unpinned messages summarised", self.excess());
        let position = self.slots.iter().position(|s| chosen.contains(&s.group)).expect("chosen is not empty");
        self.slots.retain(|s| !chosen.contains(&s.group));
        self.truncations.retain(|(index, _), _| !indices.contains(index));
        let summary = Slot { origin: Origin::Summary(covered), ..summary };
        self.next_group += 1;
        self.slots.insert(position, summary);
        self.total = self.total - freed + tokens;
        self.changes.push(Change::Summarized { indices, tokens_before, tokens_after: tokens, reason });
        Ok(())
    }

    fn drop_oldest(&mut self) {
        for (group, removable) in self.group_order() {
            if self.fits() {
                return;
            }
            if !removable {
                continue;
            }
            let reason = format!("over budget by {} tokens; oldest unpinned messages are dropped first", self.excess());
            let (gone, kept): (Vec<Slot>, Vec<Slot>) =
                std::mem::take(&mut self.slots).into_iter().partition(|s| s.group == group);
            self.slots = kept;
            let mut first_index = None;
            for slot in gone {
                self.total -= slot.tokens;
                self.record_drop(slot, &reason, &mut first_index);
            }
        }
    }

    fn record_drop(&mut self, slot: Slot, reason: &str, first_index: &mut Option<usize>) {
        if let Origin::Summary(covered) = &slot.origin {
            let indices: Vec<usize> = covered.iter().map(|c| c.index).collect();
            self.changes.retain(|c| !matches!(c, Change::Summarized { indices: s, .. } if *s == indices));
        }
        for c in covered(&slot) {
            self.truncations.retain(|(index, _), _| *index != c.index);
            let reason = match *first_index {
                Some(first) => format!("dropped together with message {first}, which calls it"),
                None => reason.to_owned(),
            };
            if matches!(slot.origin, Origin::Input(_)) {
                first_index.get_or_insert(c.index);
            }
            self.changes.push(Change::Dropped { index: c.index, role: c.role, tokens: c.tokens, reason });
        }
    }

    fn finish(self) -> FitOutcome {
        let final_tokens: BTreeMap<usize, usize> = self
            .slots
            .iter()
            .filter_map(|s| match s.origin {
                Origin::Input(index) => Some((index, s.tokens)),
                Origin::Summary(_) => None,
            })
            .collect();
        let truncations = self.truncations.into_values().map(|mut change| {
            // A message with several cut blocks reports its final size on each of them.
            if let Change::Truncated { index, tokens_after, .. } = &mut change {
                *tokens_after = final_tokens[index];
            }
            change
        });
        let mut changes: Vec<Change> = truncations.chain(self.changes).collect();
        changes.sort_by_key(Change::first_index);
        let report = Report {
            budget: self.budget,
            counter: self.counter.name().to_owned(),
            tokens_before: self.tokens_before,
            tokens_after: self.total,
            messages_before: self.messages_before,
            messages_after: self.slots.len(),
            changes,
        };
        FitOutcome { messages: self.slots.into_iter().map(|s| s.message).collect(), report }
    }
}

/// The input messages a slot stands for.
fn covered(slot: &Slot) -> Vec<Covered> {
    match &slot.origin {
        Origin::Input(index) => {
            vec![Covered { index: *index, role: slot.message.role.clone(), tokens: slot.original_tokens }]
        }
        Origin::Summary(covered) => covered.clone(),
    }
}
