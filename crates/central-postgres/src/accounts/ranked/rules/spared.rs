//! What a loss costs a person and their deck at most (owner, 25.12.2026).
//! AI players lose in full, and no win is touched.
//!
//! These limits come last, on what [`super::settle`] and
//! [`super::deck_after_repeat`] have made of the game. In front of the balance
//! the unequal points would use up both players' allowances and then shrink
//! the winner's gain. The spared points are given away, not lent: the
//! allowance stays as the balance left it, or the next games would take them
//! back, a point a game.

use super::{Deck, Player};

/// From this level on a loss to a lower rated opponent costs its full points.
const FULL: u8 = 3;

/// How far repeated losses to lower rated opponents have brought a person, by
/// their gap (above zero for a lower rated opponent) and result (1, 0 or -1)
/// in their recent games of the format, the oldest first.
///
/// A win takes back one step and not all of them: somebody rated too high
/// wins now and then too. Draws and other opponents say nothing here.
pub(crate) fn level(games: impl IntoIterator<Item = (i32, i16)>) -> u8 {
    let lower = games.into_iter().filter(|(gap, _)| *gap > 0);
    lower.fold(0, |level: u8, (_, result)| match result.signum() {
        -1 => (level + 1).min(FULL),
        1 => level.saturating_sub(1),
        _ => level,
    })
}

/// The most points a loss takes from a person `gap` above their opponent, at
/// this [`level`] before the game. None is no limit.
pub(crate) fn most_lost(gap: i32, level: u8) -> Option<i32> {
    match level {
        1 if gap > 0 => Some(10),
        2 if gap > 0 => Some(15),
        FULL.. if gap > 0 => None,
        _ => Some(5),
    }
}

/// `after` with no more than `most` points lost since `before`.
pub(crate) fn spared(before: Player, after: Player, most: i32) -> Player {
    Player {
        score: after.score.max(before.score - f64::from(most)),
        ..after
    }
}

/// [`spared`] for a deck. Its rating without the edit deduction has the same
/// limit, so a loss never makes the deduction larger.
pub(crate) fn deck_spared(before: Deck, after: Deck, most: i32) -> Deck {
    let elo = after.elo.max(before.elo.saturating_sub(most));
    let strength = after.strength().max(before.strength().saturating_sub(most));
    Deck {
        elo,
        owed: (strength - elo).max(0),
        ..after
    }
}
