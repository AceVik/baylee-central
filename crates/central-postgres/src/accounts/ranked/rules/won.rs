//! What a win counts for a person and their deck at least, and what winning
//! in a row against lower rated opponents adds (owner, 27.12.2026). AI
//! players win what the other rules give them, and no loss is touched.
//!
//! As the limits on a loss ([`super::spared`]) this comes last, on what
//! [`super::settle`] and [`super::deck_after_repeat`] have made of the game,
//! and the points are new ones: neither player's allowance knows of them.
//! They are kept small for that reason. What makes a long climb stop is that
//! a loss costs several times what such a win brings.

use super::ladder::ease;
use super::{Deck, Player, rounded};
use sea_orm::prelude::Uuid;

/// The least a win counts, after everything that divides or limits it.
const LEAST: i32 = 1;

/// What the winner of a game between equals gains. No bonus lifts a win over
/// a lower rated opponent past it.
pub(super) const EVEN: f64 = 12.0;

/// How many wins over lower rated opponents in a row the last of these games
/// makes, or none if it does not count for the row itself. The games are given
/// as for [`super::level`], the oldest first.
///
/// Any loss ends a row. A draw and a win over an equal or a higher rated
/// opponent leave it alone. The same person counts once in a row, or two
/// friends could keep one up between them; an AI player counts every time,
/// because nobody can choose which one they meet.
pub(crate) fn row(games: impl IntoIterator<Item = (i32, i16, Option<Uuid>)>) -> u8 {
    let mut row = 0_u8;
    let mut beaten = Vec::new();
    let mut counts = false;
    for (gap, result, person) in games {
        counts = gap > 0 && result > 0 && !person.is_some_and(|person| beaten.contains(&person));
        if counts {
            row = row.saturating_add(1);
            beaten.extend(person);
        } else if result < 0 {
            row = 0;
            beaten.clear();
        }
    }
    if counts { row } else { 0 }
}

/// The points a win adds that makes a [`row`] this long.
pub(super) const fn bonus(row: u8) -> i32 {
    match row {
        0 | 1 => 0,
        2 | 3 => 1,
        _ => 2,
    }
}

/// `after` for the winner of a game that makes a [`row`] this long: with the
/// [`bonus`], full below Diamond and none from Master on, and at least
/// [`LEAST`] above `before`. A whole point, so that it shows whatever
/// fraction the score carries.
pub(crate) fn won(before: Player, after: Player, row: u8) -> Player {
    let more = f64::from(bonus(row)) * ease(rounded(before.score));
    let room = EVEN - (after.score - before.score);
    let score = after.score + room.clamp(0.0, more);
    Player {
        score: score.max(before.score + f64::from(LEAST)),
        ..after
    }
}

/// `after` for the winner's deck: at least [`LEAST`] above `before`. Its
/// rating without the edit deduction too, so a win never makes the deduction
/// larger. Its placement progress stays what the game counted.
pub(crate) fn deck_won(before: Deck, after: Deck) -> Deck {
    let elo = after.elo.max(before.elo.saturating_add(LEAST));
    let strength = after
        .strength()
        .max(before.strength().saturating_add(LEAST));
    Deck {
        elo,
        owed: strength.saturating_sub(elo).max(0),
        ..after
    }
}
