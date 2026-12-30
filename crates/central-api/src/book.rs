//! Public season records and the covers chosen for a player's profile.
//! A private deck key has no representation in either public answer.
use crate::{
    profile,
    ranked::{Format, Id, League, Rank, Season, Standing, Track, replica::valid_table_title},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A complete replacement fits in a browser request even with quoted titles.
pub const MAX_COVERS: usize = 100;
/// Newest played seasons carried by one answer.
pub const MAX_SEASONS: usize = 12;
/// The best ten rated versions per season and format.
pub const MAX_DECKS: usize = 10;
/// Serialized season data, inside the transport limit.
pub const SEASON_BYTES: usize = 512 * 1024;

/// Metadata a player chose to show. Printing ids are canonical Scryfall UUIDs.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cover {
    /// As shown to a ranked opponent.
    pub name: String,
    /// The client's format key, including formats without a ladder.
    pub format: String,
    /// W, U, B, R and G in bits 0 through 4 respectively.
    pub colours: u8,
    /// Up to two different commander printing ids.
    pub commanders: Vec<String>,
    /// Cover printing, if chosen.
    pub printing: Option<String>,
    /// UTC days since 1970, absent for a deck never played.
    pub last_played: Option<u32>,
}

/// One owner's entry. Neither the local id nor the fingerprint is published.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCover {
    /// Client-generated `UUIDv7`, scoped to this account.
    pub id: String,
    /// Lowercase hex of the ranked deck version, if supplied.
    pub fingerprint: Option<String>,
    /// Public part.
    pub cover: Cover,
}

/// An account's own list, also included in its download.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCovers {
    /// Zero before the first change.
    pub revision: u64,
    /// In the owner's order.
    pub covers: Vec<DeckCover>,
}

/// One public entry.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedCover {
    /// The board's independent identifier, absent without a ranked version.
    pub deck: Option<[u8; 32]>,
    /// Public metadata.
    pub cover: Cover,
}

/// A profile's published covers.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerDecks {
    /// Public name.
    pub display_name: String,
    /// Public discriminator.
    pub tag: u32,
    /// The owner's selection.
    pub covers: Vec<PublishedCover>,
}

/// A rated deck and its currently published cover, if any.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonDeck {
    /// The same public record as on the deck board.
    pub standing: Standing,
    /// Present only on an exact match.
    pub cover: Option<Cover>,
}

/// One played format.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonFormat {
    /// Player's published rank, rating and results.
    pub player: Standing,
    /// Position on the current board, where numbered.
    pub place: Option<u32>,
    /// Size of that board.
    pub players: Option<u32>,
    /// Best player badge earned in this format and season, if recorded.
    pub best: Option<Rank>,
    /// Strongest first.
    pub decks: Vec<SeasonDeck>,
}

/// A season with play.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayedSeason {
    /// The board's season metadata.
    pub season: Season,
    /// Played formats, once each.
    pub formats: Vec<SeasonFormat>,
}

/// Public season history.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerSeasons {
    /// Public name.
    pub display_name: String,
    /// Public discriminator.
    pub tag: u32,
    /// Newest first.
    pub seasons: Vec<PlayedSeason>,
}

/// A public player the gateway already knows at its table.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayPlayer {
    /// An id the gateway supplied.
    pub account: Id,
    /// Full public handle.
    pub handle: String,
}

fn lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}

fn uuid(text: &str, version: u8) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes[14] == version
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
        && text.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => lower_hex(b),
        })
}

impl Cover {
    fn valid(&self) -> bool {
        valid_table_title(&self.name)
            && (1..=24).contains(&self.format.len())
            && self
                .format
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && self.colours < 32
            && self.commanders.len() <= 2
            && self.commanders.windows(2).all(|pair| pair[0] != pair[1])
            && self.commanders.iter().all(|id| uuid(id, b'4'))
            && self.printing.as_ref().is_none_or(|id| uuid(id, b'4'))
            && self.last_played.is_none_or(|day| day <= 2_932_896)
    }
}

/// Validate the complete replacement before writing or sending it.
#[must_use]
pub fn valid_covers(covers: &[DeckCover]) -> bool {
    let mut ids = BTreeSet::new();
    covers.len() <= MAX_COVERS
        && covers.iter().all(|entry| {
            uuid(&entry.id, b'7')
                && ids.insert(&entry.id)
                && entry.cover.valid()
                && entry.fingerprint.as_ref().is_none_or(|key| {
                    entry.cover.format.parse::<Format>().is_ok()
                        && key.len() == 64
                        && key.bytes().all(lower_hex)
                        && key.bytes().any(|b| b != b'0')
                })
        })
}

impl DeckCovers {
    /// Validate an owner read, including the initial revision.
    #[must_use]
    pub fn valid(&self) -> bool {
        (self.revision > 0 || self.covers.is_empty())
            && i64::try_from(self.revision).is_ok()
            && valid_covers(&self.covers)
    }
}

impl PlayerDecks {
    /// Accept only a bounded answer about the requested handle.
    #[must_use]
    pub fn valid_for(&self, handle: &str) -> bool {
        profile::parse_handle(handle) == Ok((self.display_name.as_str(), self.tag))
            && self.covers.len() <= MAX_COVERS
            && self.covers.iter().all(|entry| {
                entry.cover.valid()
                    && (entry.deck.is_none() || entry.cover.format.parse::<Format>().is_ok())
            })
    }
}

fn rank_valid(rank: Rank) -> bool {
    let division = match rank.league {
        League::Wood | League::Iron | League::Bronze | League::Silver => {
            matches!(rank.division, Some(1..=3))
        }
        League::Gold | League::Platinum | League::Diamond => matches!(rank.division, Some(1..=4)),
        _ => rank.division.is_none(),
    };
    division
        && rank
            .champion_place
            .is_none_or(|n| rank.league == League::Champion && (1..=100).contains(&n))
}

fn standing_valid(row: &Standing, track: Track) -> bool {
    let career = row.career;
    let total = |w: u32, l: u32, d: u32| w.checked_add(l)?.checked_add(d);
    row.games > 0
        && row.track == track
        && row.deck.is_some() == (track == Track::Deck)
        && row.placement_games <= 10
        && rank_valid(row.rank)
        && total(row.wins, row.losses, row.draws) == Some(row.games)
        && total(career.wins, career.losses, career.draws) == Some(career.games)
        && row.wins <= career.wins
        && row.losses <= career.losses
        && row.draws <= career.draws
}

impl SeasonFormat {
    fn valid(&self) -> bool {
        let mut seen = BTreeSet::new();
        standing_valid(&self.player, Track::Player)
            && match (self.place, self.players) {
                (Some(place), Some(players)) => place > 0 && place <= players,
                (None, None) => true,
                _ => false,
            }
            && self.best.is_none_or(rank_valid)
            && self.decks.len() <= MAX_DECKS
            && self.decks.iter().all(|d| {
                standing_valid(&d.standing, Track::Deck)
                    && seen.insert(d.standing.deck)
                    && d.standing.format == self.player.format
                    && d.cover
                        .as_ref()
                        .is_none_or(|c| c.valid() && c.format == self.player.format.as_str())
            })
    }
}

impl PlayerSeasons {
    /// Check identity, order, record totals and the row and byte bounds.
    #[must_use]
    pub fn valid_for(&self, handle: &str) -> bool {
        let mut ids = BTreeSet::new();
        profile::parse_handle(handle) == Ok((self.display_name.as_str(), self.tag))
            && self.seasons.len() <= MAX_SEASONS
            && self
                .seasons
                .windows(2)
                .all(|p| p[0].season.starts >= p[1].season.starts)
            && self.seasons.iter().all(|played| {
                let s = &played.season;
                let mut formats = BTreeSet::new();
                ids.insert(s.id)
                    && s.id[6] >> 4 == 7
                    && s.id[8] >> 6 == 2
                    && (1..=96).contains(&s.name.len())
                    && s.name.chars().all(crate::gateway::shown_char)
                    && s.ends.is_none_or(|end| end >= s.starts)
                    && (1..=Format::ALL.len()).contains(&played.formats.len())
                    && played
                        .formats
                        .iter()
                        .all(|f| formats.insert(f.player.format) && f.valid())
            })
            && crate::encode(self).is_ok_and(|bytes| bytes.len() <= SEASON_BYTES)
    }
}

/// One table's distinct account UUIDs.
#[must_use]
pub fn valid_accounts(accounts: &[Id]) -> bool {
    (1..=8).contains(&accounts.len())
        && accounts
            .iter()
            .enumerate()
            .all(|(i, id)| id[6] >> 4 == 7 && id[8] >> 6 == 2 && !accounts[..i].contains(id))
}

#[cfg(test)]
mod tests;
