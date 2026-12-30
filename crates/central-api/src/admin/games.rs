//! Ranked games in the administration (`docs/administration.md` §"Ranked
//! games (18 December 2026)"): Central's own record of finished ranked
//! matches, which an administrator reads on the browser listener, for one
//! account or for every account in a period. A game names its two players by
//! display name and tag (and an AI player's public badge), its format, when
//! it ended, about how long it took, its host's origin, each player's result
//! and Elo change, and how a match with an AI player was made.
//!
//! No type here has a field that could carry a deck or deck list, a
//! commitment, a start fingerprint or version hash, a replica's setup, seed
//! or pools, a command, a login name, an address, a real name, a birth date,
//! a key or pseudonym, a seat token, a delegation, a runner token or an AI's
//! profile; and only finished games are listed.
use crate::ranked::ai::AiBadge;
use crate::ranked::{Format, Rank};
use serde::{Deserialize, Serialize};

/// Seconds in a day.
const DAY: i64 = 86_400;

/// The longest period the list of every game covers, in days.
pub const MAX_PERIOD_DAYS: i64 = 366;

/// The most matches one request for the list of every game reads, newest
/// first below its cursor, before it answers: a filter that finds few games
/// among many matches answers a short page, or an empty one, with a next,
/// so no request holds a connection of the store for long however large the
/// period (10 to 15 milliseconds on PostgreSQL 18, `docs/administration.md`).
pub const SCAN: usize = 10_000;

/// The latest moment a period may name, in Unix seconds (the end of the
/// year 9999): far inside the 48 bits of milliseconds a version 7 UUID carries.
pub const LATEST: i64 = 253_402_300_799;

/// Who sat at the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSeats {
    /// Every game.
    #[default]
    Everyone,
    /// Two people.
    People,
    /// A person and an AI player: a search an AI filled.
    Mixed,
    /// Two AI players: the carousel.
    Ai,
}

impl GameSeats {
    /// How many of the two seats an AI player holds; none for every game.
    #[must_use]
    pub const fn ai_seats(self) -> Option<u8> {
        match self {
            Self::Everyone => None,
            Self::People => Some(0),
            Self::Mixed => Some(1),
            Self::Ai => Some(2),
        }
    }
}

/// Which games the list of every game shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameFilter {
    /// Only games of this format; none for every format.
    pub format: Option<Format>,
    /// Only games with these seats.
    pub seats: GameSeats,
    /// Games begun at or after this moment, Unix seconds.
    pub from: i64,
    /// Games begun before this moment, Unix seconds: at most
    /// [`MAX_PERIOD_DAYS`] after `from`.
    pub until: i64,
}

impl GameFilter {
    /// Whether the period is a real one of at most [`MAX_PERIOD_DAYS`] days,
    /// between 1970 and [`LATEST`].
    #[must_use]
    pub const fn valid(&self) -> bool {
        self.from >= 0
            && self.until <= LATEST
            && self.until > self.from
            && self.until - self.from <= MAX_PERIOD_DAYS * DAY
    }
}

/// How a match with an AI player was made (`docs/play/ai-players.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameArranged {
    /// A person's search, filled by an AI player after its wait.
    FillIn,
    /// Two AI players, paired by the carousel.
    Carousel,
}

/// How a game ended for one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameResult {
    /// It won.
    Win,
    /// It lost.
    Loss,
    /// Neither won.
    Draw,
}

/// One player of a finished game: who, as others see the account, and how
/// it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamePlayer {
    /// The account's id, for its page in the administration.
    pub account: [u8; 16],
    /// Its display name today, if it has one.
    pub display_name: Option<String>,
    /// Its tag today, if it has one.
    pub tag: Option<u32>,
    /// The badge of an AI player (its kind and public label); none for a
    /// person.
    pub ai: Option<AiBadge>,
    /// How the game ended for it.
    pub result: GameResult,
    /// Its Elo change, from the receipt the game left; none without one.
    pub delta: Option<i32>,
}

/// One finished ranked game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminGame {
    /// The match's id: a version 7 UUID, ordered by when the match was made.
    pub id: [u8; 16],
    /// Its format.
    pub format: Format,
    /// When its result arrived, Unix seconds.
    pub finished_at: i64,
    /// About how long it took, in seconds: from the table's reservation to
    /// the result, so the wait for both players to sit down counts too.
    pub seconds: u32,
    /// The hosting gateway's origin.
    pub origin: String,
    /// How a match with an AI player was made; none for two people.
    pub arranged: Option<GameArranged>,
    /// The two players, in their seats' order.
    pub players: [GamePlayer; 2],
}

/// The most games one [`super::client::Ask::Seated`] names.
pub const MAX_SEATED: usize = 50;

/// A rating and the rank it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rated {
    /// In Elo points.
    pub elo: i32,
    /// The published rank.
    pub rank: Rank,
}

/// The deck a player sat down with, as the other player is shown it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SeatedDeck {
    /// What its player calls it, while the game runs.
    pub title: Option<String>,
    /// Its own rating on the deck ladder; none before its first game.
    pub rating: Option<Rated>,
}

/// Who sits in one chair of a ranked game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SeatedPlayer {
    /// The account's id, for its page in the administration.
    pub account: [u8; 16],
    /// Its display name today, if it has one.
    pub display_name: Option<String>,
    /// Its tag today, if it has one.
    pub tag: Option<u32>,
    /// The badge of an AI player; none for a person.
    pub ai: Option<AiBadge>,
    /// Its rating in the game's format as the game began; none for a game that
    /// ended without a result.
    pub rating: Option<Rated>,
    /// Its deck; none once the game is over.
    pub deck: Option<SeatedDeck>,
}

/// A ranked game that runs or is over, by the id its host knows it by. The host
/// has a pseudonym for each player and no name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SeatedGame {
    /// Its id at its host.
    pub game: [u8; 16],
    /// The match's id here.
    pub id: [u8; 16],
    /// Its format.
    pub format: Format,
    /// The two players, in their seats' order.
    pub players: [SeatedPlayer; 2],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(from: i64, until: i64) -> GameFilter {
        GameFilter {
            format: None,
            seats: GameSeats::Everyone,
            from,
            until,
        }
    }

    #[test]
    fn a_period_is_real_and_at_most_366_days() {
        let start = 1_800_000_000;
        assert!(filter(start, start + 1).valid());
        assert!(filter(start, start + MAX_PERIOD_DAYS * DAY).valid());
        assert!(filter(0, DAY).valid());
        assert!(filter(LATEST - DAY, LATEST).valid());
        for (from, until) in [
            (start, start),
            (start, start - 1),
            (start, start + MAX_PERIOD_DAYS * DAY + 1),
            (-1, DAY),
            (LATEST, LATEST + 1),
            (i64::MIN, i64::MAX),
            (i64::MAX - 1, i64::MAX),
        ] {
            assert!(!filter(from, until).valid(), "{from}..{until}");
        }
    }

    #[test]
    fn the_seats_name_how_many_ai_players_sat() {
        assert_eq!(GameSeats::Everyone.ai_seats(), None);
        assert_eq!(GameSeats::People.ai_seats(), Some(0));
        assert_eq!(GameSeats::Mixed.ai_seats(), Some(1));
        assert_eq!(GameSeats::Ai.ai_seats(), Some(2));
    }
}
