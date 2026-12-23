//! Which lists are the same deck, and what a changed list starts with. The
//! settlement, the preview and what the opponent counts all ask here.

use super::{DECK_FLOOR, Deck, UNRANKED_DECK, deck::deck_start};
use std::cmp::Ordering;

/// Two lists are compared without their basic lands, as at least this many
/// copies. Otherwise four new cards beside fifty-six Mountains were a new deck.
const COMPARED_COPIES: i32 = 30;

/// A version the account has played, compared with a list it has not.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relative<Id> {
    pub(crate) id: Id,
    /// The version its family started with; None for that version itself.
    pub(crate) root: Option<Id>,
    /// The version as it stands, with its results including inherited progress.
    pub(crate) deck: Deck,
    /// Its frozen reference rating, if it is one.
    pub(crate) anchor: Option<i32>,
    /// When it was last played, in any unit that orders.
    pub(crate) played: i64,
    /// Copies both lists have, by identity, without basic lands.
    pub(crate) shared: i32,
    /// Copies in the larger list, without basic lands.
    pub(crate) copies: i32,
    /// The deck it is, or is a variant of.
    pub(crate) line: Line<Id>,
}

/// A deck and its variants: lists that share at least half with the version
/// they started from, and so on from there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line<Id> {
    /// The version the line began with; the version itself for one that is no
    /// variant.
    pub(crate) head: Id,
    /// What the line's variants have lost and not won back.
    pub(crate) lost: i32,
    /// How much of that this version stands for itself: how far it is below
    /// [`Variant::start`].
    pub(crate) behind: i32,
}

/// A new list that continues a line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Variant<Id> {
    /// The version its line began with.
    pub(crate) of: Id,
    /// Where it had started if no variant before it had lost.
    pub(crate) start: i32,
}

/// The edit a list was priced as.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Edit<Id> {
    /// The version it was priced from.
    pub(crate) from: Id,
    /// Points deducted from the version it was priced from.
    pub(crate) loss: i32,
    /// Copies that differ from that version.
    pub(crate) changed: i32,
    /// Copies the two were compared as.
    pub(crate) copies: i32,
}

/// What a list the account has not played starts with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Entry<Id> {
    /// Its rating and inherited progress before the first result.
    pub(crate) deck: Deck,
    /// The family it joins; None when it starts one.
    pub(crate) root: Option<Id>,
    /// None for a new deck.
    pub(crate) edit: Option<Edit<Id>>,
    /// None for a new deck and for one rebuilt by more than half: they carry
    /// nothing and begin a line of their own.
    pub(crate) variant: Option<Variant<Id>>,
}

/// Whether at least this many quarters of two lists' compared copies are the
/// same: `shared` of the `copies` in the larger one, without basic lands.
fn shares(shared: i32, copies: i32, quarters: i32) -> bool {
    let size = copies.max(COMPARED_COPIES);
    (size - (copies - shared).max(0)) * 4 >= size * quarters
}

/// Whether two lists are the same deck, so that one can be priced from the other.
pub(crate) fn same_deck(shared: i32, copies: i32) -> bool {
    shares(shared, copies, 1)
}

impl<Id: Copy + Ord> Relative<Id> {
    fn size(&self) -> i32 {
        self.copies.max(COMPARED_COPIES)
    }

    fn changed(&self) -> i32 {
        (self.copies - self.shared).max(0)
    }

    fn shares(&self, quarters: i32) -> bool {
        shares(self.shared, self.copies, quarters)
    }

    /// The Elo an edit starts from: for a reference the lesser of its frozen
    /// and its current rating, for any other version the current one.
    fn price(&self) -> i32 {
        self.anchor
            .map_or(self.deck.elo, |anchor| anchor.min(self.deck.elo))
    }

    /// The closer list first, then the cheaper, then a fixed order.
    fn closer(&self, other: &Self) -> Ordering {
        (self.changed() * other.size())
            .cmp(&(other.changed() * self.size()))
            .then_with(|| self.price().cmp(&other.price()))
            .then_with(|| self.id.cmp(&other.id))
    }

    /// The new list if it is priced from this version. The edit deduction is
    /// the editor's to win back: the opponent goes on counting what this
    /// version is worth, up to what a new deck is. What earlier variants lost
    /// is no deduction but their result, and counts for nobody.
    fn edited(&self) -> Entry<Id> {
        let (price, changed, copies) = (self.price(), self.changed(), self.size());
        let start = deck_start(price, f64::from(changed) / f64::from(copies));
        // What this version lost itself already shows in its price. The new
        // one takes over all of it, and so can win all of it back.
        let own = self.line.behind.min(self.line.lost);
        let variant = self.shares(2).then_some(Variant {
            of: self.line.head,
            start: start + own,
        });
        let elo = if variant.is_some() {
            (start - (self.line.lost - own)).max(DECK_FLOOR)
        } else {
            start
        };
        Entry {
            deck: Deck {
                elo,
                owed: (self.deck.strength() - start).max(0),
                progress: 0,
            },
            root: None,
            edit: Some(Edit {
                from: self.id,
                loss: price - elo,
                changed,
                copies,
            }),
            variant,
        }
    }
}

/// What a line's variants have lost and not won back, after one of them that
/// had started at `start` moved from `before` to `after`. A variant adds what
/// it falls below its start and takes back what it regains of it. What it wins
/// beyond is its own.
pub(crate) fn lost_after(lost: i32, start: i32, before: i32, after: i32) -> i32 {
    let behind = |elo: i32| (start - elo).max(0);
    (lost + behind(after) - behind(before)).max(0)
}

/// The start of a list among the versions its account has played in the format.
///
/// Lists that share at least a quarter are the same deck. The list joins the
/// closest family start or reference it shares that much with, is priced from
/// it and inherits the furthest progress in that family. Without one, a list
/// that still shares a quarter with a later version (a deck changed bit by
/// bit) is priced from that version and starts a family of its own. A list
/// that shares less with everything is a new deck and starts at
/// [`UNRANKED_DECK`].
///
/// A list that shares three quarters with the one played last among such
/// lists is that deck a few cards on, and starts no higher than where it
/// stands. Otherwise swapping a card took back every loss since the last edit.
///
/// A list that shares at least half with the version it is priced from is a
/// variant of it. It starts lower by what the variants before it have lost and
/// not won back ([`lost_after`]). The original keeps its rating.
pub(crate) fn enter<Id: Copy + Ord>(relatives: &[Relative<Id>]) -> Entry<Id> {
    let family = relatives
        .iter()
        .filter(|r| r.shares(1) && (r.anchor.is_some() || r.root.is_none()))
        .min_by(|a, b| (a.anchor.is_none().cmp(&b.anchor.is_none())).then_with(|| a.closer(b)));
    let price = family.or_else(|| {
        relatives
            .iter()
            .filter(|r| r.shares(1))
            .min_by(|a, b| a.closer(b))
    });
    let lately = relatives
        .iter()
        .filter(|r| r.shares(3))
        .max_by_key(|r| (r.played, r.id));
    let root = family.map(|r| r.id);
    let progress = relatives
        .iter()
        .filter(|r| root.is_some() && (Some(r.id) == root || r.root == root))
        .map(|r| r.deck.progress)
        .max()
        .unwrap_or(0);
    let new = Entry {
        deck: Deck {
            elo: UNRANKED_DECK,
            owed: 0,
            progress: 0,
        },
        root: None,
        edit: None,
        variant: None,
    };
    let start = [price, lately]
        .into_iter()
        .flatten()
        .map(Relative::edited)
        .min_by_key(|entry| entry.deck.elo)
        .unwrap_or(new);
    Entry {
        deck: Deck {
            progress,
            ..start.deck
        },
        root,
        ..start
    }
}
