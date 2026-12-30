//! Everything a player has earned, in the one order the website and the game
//! client show it in ([`Awards`]; `docs/accounts/browser.md` §"Awards").
//!
//! These answers belong to two questions of their own
//! ([`crate::wire::Request::OwnAwards`], [`crate::wire::Request::PlayerAwards`]).
//! `PublicBadges` stays as it was: released clients and website modules kept
//! by a browser refuse a field or a badge they do not know, so an award added
//! later never goes into it.
use crate::challenges::{BadgeKind as TaskKind, Tier};
use crate::profile::{PublicBadges, PublicPicture};
use crate::ranked::{self, League, Rank, Season, Standing, Track};
use crate::social::SocialBadgeKind;
use crate::tower::BadgeKind as TowerKind;
use crate::tower_awards::BadgeKind as EchoesKind;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{
        IntoDeserializer,
        value::{self, StrDeserializer},
    },
};
use std::cmp::Reverse;

/// Complete Advent years for each metal, Bronze to Obsidian.
pub const ADVENT_YEARS: [u32; 5] = [1, 2, 3, 5, 10];

/// The sections of the view, in display order. Ranked holds the standings and
/// distinctions of [`Awards`]; the others hold medals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Standings and distinctions of the ladders.
    Ranked,
    /// Daily and weekly tasks.
    Challenges,
    /// Tower Echoes and the five-floor Tower before it.
    Tower,
    /// Complete Advent calendars.
    Advent,
    /// Bug reports, then friends brought along.
    Community,
}

/// A permanent medal's track. The order here decides between equal medals of
/// a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MedalKind {
    /// Distinct daily tasks won.
    Daily,
    /// Distinct weekly tasks won.
    Weekly,
    /// Tasks won within the turn target.
    Tactician,
    /// Live tasks won at the first attempt without a hint.
    FirstTry,
    /// Weeks with a weekly or three daily tasks won live.
    Regular,
    /// Tower Echoes duels won.
    EchoesVictories,
    /// Tower Echoes expeditions with eight wins.
    EchoesAscents,
    /// Such expeditions without a defeat.
    EchoesUnbroken,
    /// Floors won in distinct seasons of the five-floor Tower.
    TowerPathfinder,
    /// Seasons of the five-floor Tower whose summit was reached.
    TowerSummit,
    /// Such seasons without a life spent.
    TowerUnbroken,
    /// Advent years with all 24 doors opened.
    Advent,
    /// Bug reports attributed to the account; it has no metal and no next step.
    BugHunter,
    /// Friends who joined by a personal invitation.
    Recruiter,
}

impl MedalKind {
    /// The section this track is shown in.
    #[must_use]
    pub const fn group(self) -> Group {
        match self {
            Self::Daily | Self::Weekly | Self::Tactician | Self::FirstTry | Self::Regular => {
                Group::Challenges
            }
            Self::EchoesVictories
            | Self::EchoesAscents
            | Self::EchoesUnbroken
            | Self::TowerPathfinder
            | Self::TowerSummit
            | Self::TowerUnbroken => Group::Tower,
            Self::Advent => Group::Advent,
            Self::BugHunter | Self::Recruiter => Group::Community,
        }
    }
}

/// An account's standing on one permanent track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Medal {
    /// Track, with its own symbol, name and way to earn it.
    pub kind: MedalKind,
    /// What counts towards it; never a streak that resets.
    pub count: u64,
    /// The metal earned. A bug hunter's medal has none ([`Medal::earned`]).
    pub tier: Option<Tier>,
    /// The count that earns the next metal, or none after the last.
    pub next: Option<u64>,
}

impl Medal {
    /// The medal for `years` complete Advent calendars.
    #[must_use]
    pub fn advent(years: u32) -> Self {
        let (tier, next) = Tier::reached(years, &ADVENT_YEARS);
        Self {
            kind: MedalKind::Advent,
            count: u64::from(years),
            tier,
            next: next.map(u64::from),
        }
    }

    /// Whether the account holds it; otherwise it is shown as still ahead.
    #[must_use]
    pub const fn earned(&self) -> bool {
        self.tier.is_some() || (matches!(self.kind, MedalKind::BugHunter) && self.count > 0)
    }

    /// Group by group, in each the highest metal first and what is still
    /// ahead last. The medal without a metal leads its group once earned.
    fn place(&self) -> impl Ord + use<> {
        (
            self.kind.group(),
            !self.earned(),
            !matches!(self.kind, MedalKind::BugHunter),
            Reverse(self.tier),
            self.kind,
        )
    }
}

/// A player's ranked standings, distinctions and medals, sorted for display.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Awards {
    /// The running ranked season, if any.
    pub season: Option<Season>,
    /// Best placed player rank of the running season.
    pub best_rank: Option<Rank>,
    /// Standings of the running season: the highest rank first, the player's
    /// before a deck's of the same rank, and one still unranked last.
    pub standings: Vec<Standing>,
    /// Season peaks and finishes, in the same order; of the same rank the
    /// latest season's first.
    pub distinctions: Vec<ranked::Award>,
    /// Permanent medals, those still ahead included. A track this build does
    /// not know is left out while reading, so Central can add one without
    /// breaking a released client.
    #[serde(deserialize_with = "known_medals")]
    pub medals: Vec<Medal>,
}

/// The highest rank first, then the player's before a deck's.
fn ladder_place(track: Track, rank: Rank) -> impl Ord {
    (
        Reverse(rank.league),
        rank.champion_place.unwrap_or(u8::MAX),
        rank.division.unwrap_or(u8::MAX),
        track != Track::Player,
    )
}

impl Awards {
    /// Put what Central counted into the order of the view. `advent_years`
    /// is the number of Advent years with all 24 doors opened.
    #[must_use]
    pub fn new(badges: PublicBadges, advent_years: u32) -> Self {
        let PublicBadges {
            ranked_season,
            mut ranked_standings,
            mut ranked_awards,
            best_rank,
            challenge_badges,
            tower_badges,
            echoes_badges,
            social_badges,
        } = badges;
        ranked_standings.sort_by_key(|s| (ladder_place(s.track, s.rank), Reverse(s.elo), s.format));
        // a season's id is a UUIDv7, so the later season has the higher one
        ranked_awards.sort_by_key(|a| {
            let place = ladder_place(a.track, a.rank);
            (place, Reverse(a.season), a.kind, a.format)
        });
        let tasks = challenge_badges.into_iter().map(|b| Medal {
            kind: match b.kind {
                TaskKind::Daily => MedalKind::Daily,
                TaskKind::Weekly => MedalKind::Weekly,
                TaskKind::Tactician => MedalKind::Tactician,
                TaskKind::FirstTry => MedalKind::FirstTry,
                TaskKind::Regular => MedalKind::Regular,
            },
            count: u64::from(b.count),
            tier: b.tier,
            next: b.next.map(u64::from),
        });
        let echoes = echoes_badges.into_iter().map(|b| Medal {
            kind: match b.kind {
                EchoesKind::Victories => MedalKind::EchoesVictories,
                EchoesKind::Ascents => MedalKind::EchoesAscents,
                EchoesKind::Unbroken => MedalKind::EchoesUnbroken,
            },
            count: b.count,
            tier: b.tier,
            next: b.next,
        });
        let tower = tower_badges.into_iter().map(|b| Medal {
            kind: match b.kind {
                TowerKind::Pathfinder => MedalKind::TowerPathfinder,
                TowerKind::Summit => MedalKind::TowerSummit,
                TowerKind::Unbroken => MedalKind::TowerUnbroken,
            },
            count: u64::from(b.count),
            tier: b.tier,
            next: b.next.map(u64::from),
        });
        let social = social_badges.into_iter().filter_map(|b| match b.kind {
            SocialBadgeKind::Recruiter => Some(Medal {
                kind: MedalKind::Recruiter,
                count: u64::from(b.count),
                tier: b.tier,
                next: b.next.map(u64::from),
            }),
            // Shown from the first report on, and its tier there says only
            // "earned" (`docs/play/bughunter.md`).
            SocialBadgeKind::BugHunter => (b.count > 0 && b.tier.is_some()).then(|| Medal {
                kind: MedalKind::BugHunter,
                count: u64::from(b.count),
                tier: None,
                next: None,
            }),
        });
        let mut medals: Vec<Medal> = tasks
            .chain(echoes)
            .chain(tower)
            .chain([Medal::advent(advent_years)])
            .chain(social)
            .collect();
        medals.sort_by_key(Medal::place);
        Self {
            season: ranked_season,
            best_rank,
            standings: ranked_standings,
            distinctions: ranked_awards,
            medals,
        }
    }

    /// The medals section by section, in display order.
    pub fn groups(&self) -> impl Iterator<Item = (Group, &[Medal])> {
        self.medals
            .chunk_by(|a, b| a.kind.group() == b.kind.group())
            .filter_map(|medals| medals.first().map(|first| (first.kind.group(), medals)))
    }

    /// The standings that have a rank; a ladder lists every format.
    pub fn placed(&self) -> impl Iterator<Item = &Standing> {
        self.standings
            .iter()
            .filter(|standing| standing.rank.league != League::Unranked)
    }

    /// The highest rank the player ever held: now, at a season's peak or at
    /// its end. As in [`Self::career`], a deck's own ladder does not count.
    /// [`Self::best_rank`] is the running season's.
    #[must_use]
    pub fn highest_rank(&self) -> Option<Rank> {
        let now = self
            .placed()
            .map(|standing| (standing.track, standing.rank));
        let before = self.distinctions.iter().map(|a| (a.track, a.rank));
        now.chain(before)
            .filter(|(track, _)| *track == Track::Player)
            .min_by_key(|(track, rank)| ladder_place(*track, *rank))
            .map(|(_, rank)| rank)
    }

    /// Games and wins of the player's whole career, over all formats.
    #[must_use]
    pub fn career(&self) -> (u32, u32) {
        self.standings
            .iter()
            .filter(|standing| standing.track == Track::Player)
            .fold((0, 0), |(games, wins), standing| {
                (
                    games.saturating_add(standing.career.games),
                    wins.saturating_add(standing.career.wins),
                )
            })
    }

    /// How many ranks, distinctions and medals the player holds.
    #[must_use]
    pub fn earned(&self) -> usize {
        self.placed().count()
            + self.distinctions.len()
            + self.medals.iter().filter(|medal| medal.earned()).count()
    }
}

/// Reads the medals of known tracks and skips the others. Everything else
/// about an entry is as strict as elsewhere on the wire.
fn known_medals<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Medal>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Listed {
        kind: String,
        count: u64,
        tier: Option<Tier>,
        next: Option<u64>,
    }
    let known = |entry: Listed| {
        let name: StrDeserializer<'_, value::Error> = entry.kind.as_str().into_deserializer();
        MedalKind::deserialize(name).ok().map(|kind| Medal {
            kind,
            count: entry.count,
            tier: entry.tier,
            next: entry.next,
        })
    };
    Ok(Vec::<Listed>::deserialize(deserializer)?
        .into_iter()
        .filter_map(known)
        .collect())
}

/// A player as others see them: what [`crate::profile::PublicProfile`] shows,
/// with the awards in their order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerAwards {
    /// Public display name.
    pub display_name: String,
    /// Immutable positive discriminator.
    pub tag: u32,
    /// Uploaded profile picture metadata, if any.
    pub picture: Option<PublicPicture>,
    /// The AI badge of an AI account.
    pub ai: Option<ranked::ai::AiBadge>,
    /// Everything earned.
    pub awards: Awards,
}

#[cfg(test)]
mod tests;
