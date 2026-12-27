//! Ranked policy used by Central for confirmed 1v1 results.

mod deck;
mod family;
mod ladder;
mod player;
mod spared;
mod won;

pub(crate) use deck::{
    DECK_FLOOR, Deck, REPEATS_COUNTED, UNRANKED_DECK, deck_after_match, deck_after_repeat,
    deck_capped, placement_step, week_start,
};
pub(crate) use family::{Line, Relative, enter, lost_after, same_deck};
pub(crate) use ladder::{
    CHAMPION_ELO, CHAMPION_LIMIT, ELITE_AGE_DAYS, ELITE_IDLE_DAYS, PLACED_AFTER, Rank, placed_rank,
    rank,
};
pub(crate) use player::{EVIDENCE_GAP, PLACEMENT_GAMES, Player, capped, queue_elo, settle};
pub(crate) use spared::{deck_spared, level, most_lost, spared};
pub(crate) use won::{deck_won, row, won};
#[cfg(test)]
use {
    deck::deck_start,
    family::{Edit, Entry, Variant},
    ladder::champion_eligible,
};

/// The authoritative result, relative to the first seat of the supplied pair.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    /// The first seat won.
    FirstWin,
    /// The second seat won.
    SecondWin,
    /// The game ended in a draw.
    Draw,
}

impl Outcome {
    fn first_score(self) -> f64 {
        match self {
            Self::FirstWin => 1.0,
            Self::SecondWin => 0.0,
            Self::Draw => 0.5,
        }
    }
}

/// Round only at a public Elo boundary. Internal player balances retain fractions.
pub(crate) fn rounded(value: f64) -> i32 {
    use num_traits::ToPrimitive;
    value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX))
        .to_i32()
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests;
