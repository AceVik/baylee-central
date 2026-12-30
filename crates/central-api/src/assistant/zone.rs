//! Help with the cards of a zone (`docs/website/assistant.md` §"Help with a zone's
//! cards").
//!
//! A player has a library, a graveyard or another zone open in the game and
//! asks about its cards. The ask is their words, what the game asks them, and
//! cards as entries of the catalogue; Central puts its own English names and
//! rules texts to them before anything is charged, so no card text comes from
//! a client. Seats are numbers, and there is no field for a name, a chat, a
//! log, a card nobody showed the player or the order of a library.
//!
//! What only advice needs is inside [`Want::Advise`], so an ask to explain has
//! no place for it. The answer is at most [`MAX_MARKS`] sentences on cards of
//! the ask and a few lines of plain text ([`ZoneAnswer::check`]): it chooses
//! nothing, and under advice it points only at what the player may choose.
//!
//! The types are closed on both sides. Once a client that asks this is
//! released, another field needs a new ask, as this one is new.
use super::{
    Fault, LogCard, MAX_NOTE_CHARS, MAX_PROMPT_CHARS, explanation::canonical, inert, line,
    link_shaped, one_line,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// The most different cards an ask names.
pub const MAX_CARDS: usize = 200;
/// The most cards the player points at.
pub const MAX_FOCUS: usize = 8;
/// The most rows of offered cards.
pub const MAX_OFFERED: usize = 120;
/// The most equal cards one offered row stands for.
pub const MAX_COPIES: u8 = 99;
/// The most cards of the player's own hand.
pub const MAX_HAND: usize = 30;
/// The most seats of a game.
pub const MAX_SEATS: usize = 8;
/// The most permanents of one seat.
pub const MAX_PERMANENTS: usize = 60;
/// The most cards a question asks for.
pub const MAX_CHOSEN: u8 = 250;
/// The most a question's sum asks for.
pub const MAX_SUM: u16 = 999;
/// The most cards an ask says it left out; it stands for that many or more.
pub const MAX_UNLISTED: u8 = 250;
/// The most cards a seat's pile counts.
pub const MAX_PILE: u16 = 999;
/// The last turn an ask counts.
pub const MAX_TURN: u16 = 999;
/// A seat's life.
pub const LIFE: RangeInclusive<i16> = -999..=9_999;
/// The most marks an answer sets.
pub const MAX_MARKS: usize = 3;
/// The longest sentence of a mark, in characters.
pub const MAX_WHY_CHARS: usize = MAX_NOTE_CHARS;
/// The longest text beside the marks, in characters.
pub const MAX_SAY_CHARS: usize = 600;
/// The most lines of that text.
pub const MAX_SAY_LINES: usize = 4;
/// The most bytes the model is given to read, card texts included. Central
/// declines a longer ask before it is charged.
pub const MAX_EVIDENCE_BYTES: usize = 128 * 1024;

/// The player's words and the cards they are about.
///
/// A card is its place in `cards`, counted from 0, wherever another field
/// names one, and every entry of `cards` is named by some field: a card that
/// nothing here speaks of is not sent.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneAsk {
    /// To explain, or to advise and on what.
    pub want: Want,
    /// The words, 1 to [`MAX_PROMPT_CHARS`] characters.
    pub prompt: String,
    /// What the game asks the player.
    pub question: Question,
    /// The fewest cards to choose, at most `max`.
    pub min: u8,
    /// The most cards to choose, at most [`MAX_CHOSEN`]; 0 where the player
    /// only looks.
    pub max: u8,
    /// What the chosen cards must add up to, where the question says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sum: Option<Sum>,
    /// The cards, each entry of the catalogue once, at most [`MAX_CARDS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<LogCard>,
    /// The card the question comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<u8>,
    /// The cards the player points at, each once, at most [`MAX_FOCUS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub focus: Vec<u8>,
    /// How many cards belong here and are not in the catalogue (tokens, say),
    /// at most [`MAX_UNLISTED`].
    #[serde(default)]
    pub unlisted: u8,
}

/// What the player wants.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// What the question or a card means. Offered at every table.
    Explain,
    /// What to choose, and why. Only a client knows whether another person
    /// plays along, and asks for this only where none does.
    Advise(Board),
}

/// What the game asks, in one word. The prompt says what each means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    /// Find cards in a library or another zone.
    Search,
    /// Take cards from where they lie.
    Take,
    /// Discard cards.
    Discard,
    /// Pay a cost with cards.
    Pay,
    /// Put cards into an order.
    Order,
    /// Put cards back to places, on top or on the bottom.
    Arrange,
    /// Divide cards into piles, or choose one.
    Piles,
    /// Sacrifice permanents.
    Sacrifice,
    /// Look at cards; nothing is asked.
    Look,
    /// Anything else.
    Other,
}

/// What the chosen cards must add up to at least, up to [`MAX_SUM`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sum {
    /// Their mana values.
    ManaValue(u16),
    /// Their power.
    Power(u16),
    /// What the question counts on them, mana symbols say.
    Count(u16),
}

/// What only advice needs: what may be chosen, and how the game stands as the
/// player sees it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    /// The rows of the open zone, at most [`MAX_OFFERED`].
    pub offered: Vec<Offered>,
    /// The player's own hand, one entry for each card, at most [`MAX_HAND`].
    pub hand: Vec<u8>,
    /// The seats in turn order, at most [`MAX_SEATS`], one of them the
    /// player's.
    pub seats: Vec<Seat>,
    /// The turn, 1 to [`MAX_TURN`].
    pub turn: u16,
    /// Its phase.
    pub phase: Phase,
    /// Whether it is the player's.
    pub my_turn: bool,
}

/// One row of offered cards: on the wire `[card, copies, legal]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u8, u8, bool)", into = "(u8, u8, bool)")]
pub struct Offered {
    /// The card.
    pub card: u8,
    /// How many equal ones, 1 to [`MAX_COPIES`].
    pub copies: u8,
    /// Whether the player may choose it. Where the game asks nothing, each
    /// card the player may read is legal.
    pub legal: bool,
}

/// A permanent: on the wire `[card, tapped]`. A face-down one is counted in
/// [`ZoneAsk::unlisted`], never named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u8, bool)", into = "(u8, bool)")]
pub struct Permanent {
    /// The card.
    pub card: u8,
    /// Whether it is tapped.
    pub tapped: bool,
}

/// One seat, by what every player sees of it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// Whether it is the player's own.
    pub me: bool,
    /// Its life, within [`LIFE`].
    pub life: i16,
    /// Its permanents, at most [`MAX_PERMANENTS`].
    pub permanents: Vec<Permanent>,
    /// Cards in its graveyard, at most [`MAX_PILE`], as in each pile below.
    pub graveyard: u16,
    /// Cards in exile that it owns.
    pub exile: u16,
    /// Cards in its library.
    pub library: u16,
    /// Cards in its hand.
    pub hand: u16,
}

/// The phase of a turn, in the words the game's own view has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Untap, upkeep and draw.
    Beginning,
    /// The main phase before combat.
    FirstMain,
    /// Combat.
    Combat,
    /// The main phase after it.
    SecondMain,
    /// The end step and cleanup.
    Ending,
}

/// The answer: marks on cards of the ask, and plain text. At least one of the
/// two says something.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneAnswer {
    /// At most [`MAX_MARKS`], each on another row or card.
    #[serde(default)]
    pub marks: Vec<Mark>,
    /// Up to [`MAX_SAY_CHARS`] characters on up to [`MAX_SAY_LINES`] lines,
    /// none of them empty; the whole may be.
    #[serde(default)]
    pub say: String,
}

/// One mark: on the wire `[at, "why"]`. It points at something and chooses
/// nothing.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u8, String)", into = "(u8, String)")]
pub struct Mark {
    /// Under [`Want::Advise`] the place of a legal row in [`Board::offered`];
    /// under [`Want::Explain`] the place in [`ZoneAsk::cards`] of the source or
    /// of a card in focus. Both count from 0.
    pub at: u8,
    /// One sentence on one line, 1 to [`MAX_WHY_CHARS`] characters.
    pub why: String,
}

impl From<(u8, u8, bool)> for Offered {
    fn from((card, copies, legal): (u8, u8, bool)) -> Self {
        Self {
            card,
            copies,
            legal,
        }
    }
}

impl From<Offered> for (u8, u8, bool) {
    fn from(row: Offered) -> Self {
        (row.card, row.copies, row.legal)
    }
}

impl From<(u8, bool)> for Permanent {
    fn from((card, tapped): (u8, bool)) -> Self {
        Self { card, tapped }
    }
}

impl From<Permanent> for (u8, bool) {
    fn from(permanent: Permanent) -> Self {
        (permanent.card, permanent.tapped)
    }
}

impl From<(u8, String)> for Mark {
    fn from((at, why): (u8, String)) -> Self {
        Self { at, why }
    }
}

impl From<Mark> for (u8, String) {
    fn from(mark: Mark) -> Self {
        (mark.at, mark.why)
    }
}

/// `held` if it is, else `fault`.
const fn hold(held: bool, fault: Fault) -> Result<(), Fault> {
    if held { Ok(()) } else { Err(fault) }
}

impl Board {
    fn check(&self) -> Result<(), Fault> {
        hold(self.offered.len() <= MAX_OFFERED, Fault::List("offered"))?;
        for row in &self.offered {
            hold(
                (1..=MAX_COPIES).contains(&row.copies),
                Fault::Range("copies"),
            )?;
        }
        hold(self.hand.len() <= MAX_HAND, Fault::List("hand"))?;
        hold(
            self.seats.len() <= MAX_SEATS && self.seats.iter().filter(|seat| seat.me).count() == 1,
            Fault::List("seats"),
        )?;
        for seat in &self.seats {
            hold(LIFE.contains(&seat.life), Fault::Range("life"))?;
            hold(
                seat.permanents.len() <= MAX_PERMANENTS,
                Fault::List("permanents"),
            )?;
            let piles = [seat.graveyard, seat.exile, seat.library, seat.hand];
            hold(
                piles.iter().all(|count| *count <= MAX_PILE),
                Fault::Range("pile"),
            )?;
        }
        hold((1..=MAX_TURN).contains(&self.turn), Fault::Range("turn"))
    }

    /// Every card it names.
    fn cards(&self) -> impl Iterator<Item = u8> {
        let permanents = self.seats.iter().flat_map(|seat| &seat.permanents);
        self.offered
            .iter()
            .map(|row| row.card)
            .chain(self.hand.iter().copied())
            .chain(permanents.map(|permanent| permanent.card))
    }
}

impl ZoneAsk {
    /// What only advice has.
    #[must_use]
    pub const fn board(&self) -> Option<&Board> {
        match &self.want {
            Want::Explain => None,
            Want::Advise(board) => Some(board),
        }
    }

    pub(super) fn check(&self) -> Result<(), Fault> {
        line(&self.prompt, MAX_PROMPT_CHARS, "prompt")?;
        hold(
            self.min <= self.max && self.max <= MAX_CHOSEN,
            Fault::Range("bounds"),
        )?;
        if let Some(Sum::ManaValue(least) | Sum::Power(least) | Sum::Count(least)) = self.sum {
            hold(least <= MAX_SUM, Fault::Range("sum"))?;
        }
        hold(self.unlisted <= MAX_UNLISTED, Fault::Range("unlisted"))?;
        hold(self.cards.len() <= MAX_CARDS, Fault::List("cards"))?;
        let mut distinct = BTreeSet::new();
        for card in &self.cards {
            hold(
                canonical(&card.oracle_id) && canonical(&card.printing_id),
                Fault::Printing,
            )?;
            hold(distinct.insert(card), Fault::List("cards"))?;
        }
        let focus: BTreeSet<_> = self.focus.iter().collect();
        hold(
            self.focus.len() <= MAX_FOCUS && focus.len() == self.focus.len(),
            Fault::List("focus"),
        )?;
        if let Some(board) = self.board() {
            board.check()?;
        }
        // Every place names a card that is there, and every card has a place.
        let named: BTreeSet<_> = self
            .source
            .into_iter()
            .chain(self.focus.iter().copied())
            .chain(self.board().into_iter().flat_map(Board::cards))
            .collect();
        hold(
            named
                .last()
                .is_none_or(|last| usize::from(*last) < self.cards.len()),
            Fault::Range("card"),
        )?;
        hold(named.len() == self.cards.len(), Fault::List("cards"))
    }

    /// Whether an answer may put a mark at `at` ([`Mark::at`]).
    fn markable(&self, at: u8) -> bool {
        self.board().map_or_else(
            || self.source == Some(at) || self.focus.contains(&at),
            |board| {
                board
                    .offered
                    .get(usize::from(at))
                    .is_some_and(|row| row.legal)
            },
        )
    }

    /// Whether `unlisted` can be what
    /// [`Response::Unlisted`](super::Response::Unlisted) says of this ask: at
    /// least one of its cards, in order and each once.
    #[must_use]
    pub fn may_lack(&self, unlisted: &[u8]) -> bool {
        unlisted
            .last()
            .is_some_and(|last| usize::from(*last) < self.cards.len())
            && unlisted.windows(2).all(|two| two[0] < two[1])
    }
}

impl ZoneAnswer {
    pub(super) fn check(&self, ask: &ZoneAsk) -> Result<(), Fault> {
        ask.check()?;
        hold(self.marks.len() <= MAX_MARKS, Fault::List("marks"))?;
        hold(
            !self.marks.is_empty() || !self.say.is_empty(),
            Fault::Line("say"),
        )?;
        let mut marked = BTreeSet::new();
        for mark in &self.marks {
            hold(
                ask.markable(mark.at) && marked.insert(mark.at),
                Fault::Range("mark"),
            )?;
            line(&mark.why, MAX_WHY_CHARS, "why")?;
        }
        let lines = || self.say.split('\n');
        hold(
            self.say.is_empty()
                || (self.say.chars().count() <= MAX_SAY_CHARS
                    && lines().count() <= MAX_SAY_LINES
                    && lines().all(|text| one_line(text, MAX_SAY_CHARS))),
            Fault::Line("say"),
        )?;
        for text in std::iter::once(&self.say).chain(self.marks.iter().map(|mark| &mark.why)) {
            hold(!link_shaped(text), Fault::Link)?;
            hold(inert(text), Fault::Line("answer"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
