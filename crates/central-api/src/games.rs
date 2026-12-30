//! A player's finished ranked games, newest first, as the game client's
//! profile book and the website's player page tell them
//! (`docs/accounts/browser.md` §"Ranked games of a player").
//!
//! The list is public where its player's profile is, so no type here has a
//! field for a time of day, a match, an account ID, a gateway, a deck, its
//! fingerprint or rating, or a replay. An opponent whose own profile is not
//! public is [`Opponent::Unnamed`], which has no field to name them in.
use crate::ranked::{Format, ai::AiBadge, export::Verdict};
use serde::{Deserialize, Serialize};

/// The most games in one answer. No question can ask for more.
pub const GAMES_PAGE: usize = 25;

/// Who sat opposite.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Opponent {
    /// A person the reader is not told the name of: "a player".
    Unnamed,
    /// A person whose own profile is public now or, in a player's own list,
    /// every person who has a display name.
    Person {
        /// Public display name.
        name: String,
        /// Public discriminator.
        tag: u32,
    },
    /// An AI player, named to everyone, as on the boards.
    Ai {
        /// Public display name.
        name: String,
        /// Public discriminator.
        tag: u32,
        /// What played the seat at the end of the game.
        badge: AiBadge,
    },
}

/// One finished ranked game, from its player's side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    /// The UTC day it ended, in days since 1 January 1970. A reader shows it
    /// as that calendar day and does not move it into a time zone.
    pub day: i64,
    /// Competitive format.
    pub format: Format,
    /// Public name of the season it began in.
    pub season: String,
    /// Won, lost or drawn.
    pub result: Verdict,
    /// What it changed in the player's Elo of this format.
    pub delta: i32,
    /// The player's Elo of this format after it.
    pub elo: i32,
    /// Who sat opposite.
    pub opponent: Opponent,
}

/// Where the next page begins: a reader hands it back as it came. It says
/// no more than the page it came with, a day and a place in that day, and
/// belongs to no player: another player's list read from it is that player's
/// own older games.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameCursor {
    /// UTC day, as [`Game::day`]. Every game before it is still to come.
    pub day: i64,
    /// How many games of `day` itself, its earliest, are still to come; at
    /// most [`Self::MOST_LEFT`].
    pub left: u32,
}

impl GameCursor {
    /// The last day a cursor may name, in the year 2243.
    pub const LAST_DAY: i64 = 100_000;
    /// The most games of one day a cursor may leave to come. The queue takes
    /// a person at most 576 times a day, so no list of a person reaches it.
    pub const MOST_LEFT: u32 = 5_000;

    /// Whether the store takes it; any other is refused.
    #[must_use]
    pub const fn valid(&self) -> bool {
        self.day >= 0 && self.day <= Self::LAST_DAY && self.left <= Self::MOST_LEFT
    }
}

/// At most [`GAMES_PAGE`] games, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamePage {
    /// Newest first.
    pub games: Vec<Game>,
    /// Where the older ones begin; none after the last page.
    pub next: Option<GameCursor>,
}

impl GamePage {
    /// Whether an answer keeps the bounds a reader relies on: its length,
    /// its order by day, and a cursor only behind a game and not after it.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.games.len() <= GAMES_PAGE
            && self.games.windows(2).all(|pair| pair[0].day >= pair[1].day)
            && self.next.is_none_or(|next| {
                next.valid() && self.games.last().is_some_and(|last| next.day == last.day)
            })
    }
}

/// A page of a player whose profile is public.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerGames {
    /// Public display name.
    pub display_name: String,
    /// Public discriminator.
    pub tag: u32,
    /// Their games.
    pub page: GamePage,
}

#[cfg(test)]
mod tests;
