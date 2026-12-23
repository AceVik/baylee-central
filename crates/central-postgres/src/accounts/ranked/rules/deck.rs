use super::player::GUESSED;
use super::{Outcome, PLACED_AFTER, rounded};

/// Minimum inherited rating after edits against an established reference,
/// also the minimum deck score and the residue after a complete replacement.
pub(crate) const DECK_FLOOR: i32 = 150;

/// What an Unranked deck counts to its opponent, and where a deck unlike
/// every other its account has played starts itself (owner, 22.12.2026).
pub(crate) const UNRANKED_DECK: i32 = 1750;

/// The most points a placed deck gives up to an Unranked one. The players'
/// rule caps a favourite's loss to a newcomer at the same ten.
const UNRANKED_LOSS: f64 = 10.0;

/// How many games between the same two accounts in a week count in full for
/// their decks. As many again count half and the next as many a quarter.
const FULL_GAMES: i32 = 10;

/// From this many on, a further game of that week moves neither deck and
/// counts for the placement of neither.
pub(crate) const REPEATS_COUNTED: i32 = 3 * FULL_GAMES;

/// When the week of this moment began: Monday midnight UTC. Both in seconds
/// since 1970.
pub(crate) const fn week_start(now: i64) -> i64 {
    const DAY: i64 = 86_400;
    // 1970 began on a Thursday; its first Monday was the fifth of January.
    now - (now - 4 * DAY).rem_euclid(7 * DAY)
}

/// What a game counts after this many between the same two accounts.
const fn repeat_weight(earlier: i32) -> f64 {
    if earlier < FULL_GAMES {
        1.0
    } else if earlier < 2 * FULL_GAMES {
        0.5
    } else if earlier < REPEATS_COUNTED {
        0.25
    } else {
        0.0
    }
}

/// What a game after this many between the same two accounts adds to a deck's
/// placement progress: nothing if it counts nothing.
pub(crate) fn placement_step(earlier: i32) -> i32 {
    i32::from(repeat_weight(earlier) > 0.0)
}

/// A deck version's rating.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Deck {
    /// Its own Elo.
    pub(crate) elo: i32,
    /// The edit deduction it has not won back yet. Its opponent counts the
    /// deck without it, up to [`UNRANKED_DECK`].
    pub(crate) owed: i32,
    /// Confirmed results including inherited placement progress.
    pub(crate) progress: i32,
}

impl Deck {
    const fn placed(self) -> bool {
        self.progress >= PLACED_AFTER
    }

    /// Its rating without the edit deduction.
    pub(super) const fn strength(self) -> i32 {
        self.elo.saturating_add(self.owed)
    }

    /// What it counts to its opponent. The Elo a rebuild gave up counts no
    /// further than a new deck does.
    fn counts(self) -> i32 {
        if self.placed() {
            self.elo.max(self.strength().min(UNRANKED_DECK))
        } else {
            UNRANKED_DECK
        }
    }
}

/// Inherited Elo for a list `edited_share` away from a version at `rating`:
/// one minus the multiset overlap divided by the larger list.
pub(crate) fn deck_start(rating: i32, edited_share: f64) -> i32 {
    let fraction = edited_share.clamp(0.0, 1.0);
    let loss = fraction * (0.2 + 0.8 * fraction);
    let anchor = rating.max(DECK_FLOOR);
    let minimum = i32::from(fraction > 0.0 && anchor > DECK_FLOOR);
    anchor - rounded(f64::from(anchor - DECK_FLOOR) * loss).max(minimum)
}

/// The first seat's deck after a match with its opponent's deck, both as they
/// stood before it. The pilots' pre-match Elo difference adjusts the deck's
/// expected performance.
///
/// An Unranked opponent counts as [`UNRANKED_DECK`] until its tenth result,
/// wherever its own Elo stands, and a placed deck loses at most
/// [`UNRANKED_LOSS`] points to it. A changed deck counts to its opponent
/// without its edit deduction, but no more than an Unranked one unless its own
/// Elo is higher. Its rating without the deduction moves by the same result,
/// so the two meet as it wins the points back.
///
/// This is a match that counts in full; see [`deck_after_repeat`].
pub(crate) fn deck_after_match(
    deck: Deck,
    against: Deck,
    pilot_gap: i32,
    outcome: Outcome,
) -> Deck {
    deck_after_repeat(deck, against, pilot_gap, outcome, 0)
}

/// [`deck_after_match`] for two accounts that have played `earlier` games
/// against each other this week. Winner and loser move by the same share.
pub(crate) fn deck_after_repeat(
    deck: Deck,
    against: Deck,
    pilot_gap: i32,
    outcome: Outcome,
    earlier: i32,
) -> Deck {
    moved(deck, against, pilot_gap, outcome, earlier, f64::INFINITY)
}

/// [`deck_after_repeat`] for a person's deck against a rating that is still
/// a guess: it moves by [`GUESSED`] points at most, won or lost.
pub(crate) fn deck_capped(
    deck: Deck,
    against: Deck,
    pilot_gap: i32,
    outcome: Outcome,
    earlier: i32,
) -> Deck {
    moved(deck, against, pilot_gap, outcome, earlier, GUESSED)
}

fn moved(
    deck: Deck,
    against: Deck,
    pilot_gap: i32,
    outcome: Outcome,
    earlier: i32,
    most: f64,
) -> Deck {
    let k = if deck.placed() { 24.0 } else { 40.0 };
    let weight = repeat_weight(earlier);
    let capped = deck.placed() && !against.placed();
    let after = |elo: i32| {
        let gap = f64::from(against.counts()) - f64::from(elo) - f64::from(pilot_gap);
        let expected = 1.0 / (1.0 + 10_f64.powf(gap / 400.0));
        let change = k * (outcome.first_score() - expected);
        let change = if capped {
            change.max(-UNRANKED_LOSS)
        } else {
            change
        };
        let change = change.clamp(-most, most);
        elo.saturating_add(rounded(weight * change)).max(DECK_FLOOR)
    };
    let elo = after(deck.elo);
    Deck {
        elo,
        owed: (after(deck.strength()) - elo).max(0),
        progress: deck.progress + placement_step(earlier),
    }
}
