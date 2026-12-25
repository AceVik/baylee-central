//! What a loss costs a person and their deck at most (owner, 25.12.2026).
//! AI players lose in full, and no win is touched.
//!
//! The relief is full below Diamond, fades evenly over Diamond and is gone
//! from Master on. The spared points are new ones, and with them everywhere
//! every even game would carry both players a little further up.
//!
//! These limits come last, on what [`super::settle`] and
//! [`super::deck_after_repeat`] have made of the game. In front of the balance
//! the unequal points would use up both players' allowances and then shrink
//! the winner's gain. The spared points are given away, not lent: the
//! allowance stays as the balance left it, or the next games would take them
//! back, a point a game.

use super::ladder::{DIAMOND_ELO, MASTER_ELO};
use super::{Deck, Player, rounded};
use sea_orm::prelude::Uuid;

/// From this level on a loss to a lower rated opponent costs its full points.
const FULL: u8 = 3;

/// How far repeated losses to lower rated opponents have brought a person, by
/// their gap (above zero for a lower rated opponent) and result (1, 0 or -1)
/// in their recent games of the format, the oldest first, and who the opponent
/// was if a person.
///
/// A win takes back one step and not all of them: somebody rated too high
/// wins now and then too. The same person takes back one step only, or a
/// friend or a second account could hold the level at none. An AI player does
/// every time, because nobody can choose which one they meet. Draws and other
/// opponents say nothing here.
pub(crate) fn level(games: impl IntoIterator<Item = (i32, i16, Option<Uuid>)>) -> u8 {
    let mut level = 0;
    let mut beaten = Vec::new();
    for (_, result, person) in games.into_iter().filter(|(gap, ..)| *gap > 0) {
        match result.signum() {
            -1 => level = FULL.min(level + 1),
            1 if level > 0 && !person.is_some_and(|person| beaten.contains(&person)) => {
                level -= 1;
                beaten.extend(person);
            }
            _ => {}
        }
    }
    level
}

/// The most points a loss takes below Diamond from a person `gap` above their
/// opponent, at this [`level`] before the game. None is no limit.
pub(crate) fn most_lost(gap: i32, level: u8) -> Option<i32> {
    match level {
        1 if gap > 0 => Some(10),
        2 if gap > 0 => Some(15),
        FULL.. if gap > 0 => None,
        _ => Some(5),
    }
}

/// How many of `full` lost points are given back to somebody at this Elo
/// before the game, if below Diamond a loss costs `most` at most.
fn relief(elo: i32, full: f64, most: i32) -> f64 {
    let left = f64::from(MASTER_ELO - elo) / f64::from(MASTER_ELO - DIAMOND_ELO);
    (full - f64::from(most)).max(0.0) * left.clamp(0.0, 1.0)
}

/// `after` with the [`relief`] for what was lost since `before`.
pub(crate) fn spared(before: Player, after: Player, most: i32) -> Player {
    let full = before.score - after.score;
    Player {
        score: after.score + relief(rounded(before.score), full, most),
        ..after
    }
}

/// [`spared`] for a deck, by its own Elo. Its rating without the edit deduction
/// has the same relief by where it stands itself, so a loss never makes the
/// deduction larger.
pub(crate) fn deck_spared(before: Deck, after: Deck, most: i32) -> Deck {
    let left = |before: i32, after: i32| {
        let full = f64::from(before.saturating_sub(after));
        before - rounded(full - relief(before, full, most))
    };
    let elo = left(before.elo, after.elo);
    let strength = left(before.strength(), after.strength());
    Deck {
        elo,
        owed: (strength - elo).max(0),
        ..after
    }
}
