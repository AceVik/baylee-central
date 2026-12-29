//! Log explanation protocol. Central additionally verifies the exact tuples
//! against its catalog before enriching the model context. No rich text.
use super::{Fault, LogAnswer, MAX_PROMPT_CHARS, line};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Scryfall surface treatment, part of the identity of a link.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogFinish {
    /// Ordinary ink.
    Nonfoil,
    /// Foil.
    Foil,
    /// Etched foil.
    Etched,
}

/// Exact printing and finish. Identifiers are lowercase hyphenated UUIDs.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogCard {
    /// Oracle identity.
    pub oracle_id: String,
    /// Scryfall printing identity.
    pub printing_id: String,
    /// Finish on that printing.
    pub finish: LogFinish,
}

/// A single visible log event. Its number is its one-based position.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationLine {
    /// Observed turn, zero for setup.
    pub turn: u32,
    /// Phase label or a setup/unknown placeholder.
    pub phase: String,
    /// Seat-visible text with placeholder names.
    pub text: String,
    /// Printing references from this event only.
    pub cards: Vec<LogCard>,
}

/// One bounded window. A larger window is a separate, metered request.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationAsk {
    /// The user's question.
    pub prompt: String,
    /// Links the user explicitly included.
    pub cards: Vec<LogCard>,
    /// Events in display order.
    pub lines: Vec<ExplanationLine>,
    /// Requested window length (including partially populated windows).
    pub turns: u8,
}

/// Fixed UI treatment of an excerpt.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    /// Cause.
    Cause,
    /// Effect.
    Effect,
    /// Potential error.
    Error,
    /// Additional context.
    Note,
}

/// Inclusive, one-based range within this request only.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogMark {
    /// First included row.
    pub first: u16,
    /// Last included row.
    pub last: u16,
    /// Presentation category.
    pub kind: MarkKind,
}

/// Inert text with client-rendered attachments. The only possible
/// follow-up is to ask the same question about additional turns.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explanation {
    /// Unlinked plain text.
    pub explanation: String,
    /// Links to exact tuples supplied by this question.
    pub cards: Vec<LogCard>,
    /// Highlighted ranges.
    pub marks: Vec<LogMark>,
    /// Number of additional turns needed, zero for a final answer.
    pub more_turns: u8,
    /// Only Central supplies the reviewed allowlist of image-bearing cards.
    /// Provider input must omit it or leave it empty.
    #[serde(default)]
    pub art: Vec<LogCard>,
}

pub(super) fn canonical(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => matches!(b,b'0'..=b'9'|b'a'..=b'f'),
        })
        && s != "00000000-0000-0000-0000-000000000000"
}

impl ExplanationAsk {
    /// All references for catalog resolution. A printing can recur on
    /// multiple lines or in the player's question.
    pub fn references(&self) -> impl Iterator<Item = &LogCard> {
        self.cards
            .iter()
            .chain(self.lines.iter().flat_map(|l| &l.cards))
    }
    pub(super) fn check(&self) -> Result<(), Fault> {
        line(&self.prompt, MAX_PROMPT_CHARS, "prompt")?;
        if !(3..=9).contains(&self.turns)
            || !(1..=100).contains(&self.lines.len())
            || self.cards.len() > 8
        {
            return Err(Fault::List("excerpt"));
        }
        let first = self.lines[0].turn;
        let mut previous = first;
        let mut total = 0;
        for row in &self.lines {
            line(&row.phase, 40, "phase")?;
            line(&row.text, 400, "event")?;
            total += row.text.chars().count();
            if total > 12_000
                || row.cards.len() > 8
                || row.turn < previous
                || row.turn - first >= u32::from(self.turns)
            {
                return Err(Fault::Range("excerpt"));
            }
            previous = row.turn;
        }
        let mut distinct = BTreeSet::new();
        for card in self.references() {
            if !canonical(&card.oracle_id) || !canonical(&card.printing_id) {
                return Err(Fault::Printing);
            }
            distinct.insert(card);
            if distinct.len() > 32 {
                return Err(Fault::List("cards"));
            }
        }
        Ok(())
    }
}

impl Explanation {
    pub(super) fn check(&self, ask: &ExplanationAsk) -> Result<(), Fault> {
        ask.check()?;
        if self.explanation.len() > 4800 {
            return Err(Fault::Line("explanation"));
        }
        LogAnswer {
            explanation: self.explanation.clone(),
            misunderstanding: false,
        }
        .check()?;
        if self.cards.len() > 8 || self.marks.len() > 8 || self.art.len() > 32 {
            return Err(Fault::List("references"));
        }
        if self.more_turns > 9 - ask.turns
            || (self.more_turns != 0 && (!self.marks.is_empty() || !self.cards.is_empty()))
        {
            return Err(Fault::Range("more_turns"));
        }
        if self
            .marks
            .iter()
            .any(|m| m.first == 0 || m.first > m.last || usize::from(m.last) > ask.lines.len())
        {
            return Err(Fault::Range("mark"));
        }
        let allowed: BTreeSet<_> = ask.references().collect();
        if self
            .cards
            .iter()
            .chain(&self.art)
            .any(|card| !allowed.contains(card))
        {
            return Err(Fault::Printing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
