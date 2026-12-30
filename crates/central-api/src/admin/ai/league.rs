//! The administration of league AIs (`docs/play/ai-setup.md` §13): the models,
//! the places in the leagues, what may be spent, and who holds a place.
use super::MIN_HAND_ELO;
use crate::ranked::ai::league::{
    LeaguePlan, Limits, MAX_MODELS, Model, Path, PathState, Provider, upper,
};
use crate::ranked::{Format, Id, League};
use serde::{Deserialize, Serialize};

/// The highest a league AI can be set to: some above Champion's threshold.
pub const MAX_LEAGUE_ELO: i32 = 2_700;
/// An AI's first games since its rating, model or effort was set: until they
/// are played, nobody wins or loses more than ten points against it.
pub const FIRST_GAMES: u32 = 30;
/// How far from a player's rating a league AI may stand to fill a search.
pub const REACH: i32 = 350;

/// An administrator's request about league AIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub enum LeagueAdmin {
    /// All of it. Answered with a [`Board`].
    Board,
    /// Add a model, or change the one with this key.
    SetModel {
        /// The model.
        model: Model,
    },
    /// Remove a model no AI plays with.
    RemoveModel {
        /// Its key.
        key: String,
    },
    /// Say how many AIs a league is to have and how hard they think.
    SetLeague {
        /// The plan.
        plan: LeaguePlan,
    },
    /// Say what a provider may be used for.
    SetLimits {
        /// The limits.
        limits: Limits,
    },
    /// Create the AIs the leagues still miss, switched off and without a
    /// name anybody chose, and deal decks to league AIs without one in a
    /// format.
    Fill,
    /// Give a language model a place in a league, change it or take it away.
    /// The AI is switched off and in no match.
    SetSeat {
        /// The AI.
        account: Id,
        /// Its place, none to take it away.
        seat: Option<SeatPlan>,
    },
}

impl LeagueAdmin {
    /// Whether it changes something, and so needs a fresh administrator.
    #[must_use]
    pub const fn changes(&self) -> bool {
        !matches!(self, Self::Board)
    }

    /// Whether every value is in its bounds; the store refuses others.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Board | Self::Fill | Self::RemoveModel { .. } => true,
            Self::SetModel { model } => model.valid(),
            Self::SetLeague { plan } => plan.valid(),
            Self::SetLimits { limits } => limits.valid(),
            Self::SetSeat { seat, .. } => seat.as_ref().is_none_or(SeatPlan::valid),
        }
    }
}

/// A place in a league, as an administrator gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatPlan {
    /// The league.
    pub league: League,
    /// The key of its model.
    pub model: String,
    /// The rating it starts every season with, in every format.
    pub start_elo: i32,
}

impl SeatPlan {
    /// Whether every value is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        upper(self.league) && (MIN_HAND_ELO..=MAX_LEAGUE_ELO).contains(&self.start_elo)
    }
}

/// Everything about league AIs but the AIs themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    /// The leagues, lowest first.
    pub leagues: Vec<LeagueLine>,
    /// The models, by lowest league and label, at most [`MAX_MODELS`].
    pub models: Vec<Model>,
    /// The providers.
    pub providers: Vec<ProviderLine>,
}

impl Board {
    /// How many AIs the leagues still miss.
    #[must_use]
    pub fn missing(&self) -> u32 {
        self.leagues
            .iter()
            .map(|l| u32::from(l.plan.players).saturating_sub(l.present))
            .sum()
    }

    /// Whether another model fits.
    #[must_use]
    pub fn room(&self) -> bool {
        self.models.len() < MAX_MODELS
    }
}

/// One league.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeagueLine {
    /// What is wanted.
    pub plan: LeaguePlan,
    /// How many AIs hold a place.
    pub present: u32,
    /// Ready decks for it, by format.
    pub decks: Vec<(Format, u32)>,
}

/// One provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderLine {
    /// What it may be used for.
    pub limits: Limits,
    /// What the runners last said about each way to it: the newest word.
    pub paths: Vec<PathLine>,
}

impl ProviderLine {
    /// The provider.
    #[must_use]
    pub const fn provider(&self) -> Provider {
        self.limits.provider
    }
}

/// How a way stood when a runner last said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathLine {
    /// The way.
    pub path: Path,
    /// How it stands.
    pub state: PathState,
    /// From when it is tried again, Unix seconds.
    pub until: Option<i64>,
    /// Matches under it today.
    pub games_today: Option<u32>,
    /// US cents under it this month.
    pub month_cents: Option<u32>,
    /// When the runner said so, Unix seconds.
    pub at: i64,
}

/// A league AI's place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatLine {
    /// Its place.
    pub plan: SeatPlan,
    /// Whether it has a name somebody chose; only then can it be switched on.
    pub named: bool,
    /// Since when it plays with this model at this effort, Unix seconds.
    pub mind_since: Option<i64>,
    /// Its matches that another model took over today (UTC).
    pub others_today: u32,
    /// Its matches that the house took over today (UTC).
    pub house_today: u32,
    /// The ways to its model, as its runner last said.
    pub paths: Vec<PathLine>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ranked::ai::league::Effort;

    #[test]
    fn a_place_keeps_its_bounds() {
        let seat = |league, start_elo| LeagueAdmin::SetSeat {
            account: [1; 16],
            seat: Some(SeatPlan {
                league,
                model: "terra".into(),
                start_elo,
            }),
        };
        assert!(seat(League::Champion, MAX_LEAGUE_ELO).valid());
        assert!(!seat(League::Champion, MAX_LEAGUE_ELO + 1).valid());
        assert!(!seat(League::Gold, 1_700).valid());
        assert!(LeagueAdmin::Fill.changes() && !LeagueAdmin::Board.changes());
    }

    #[test]
    fn a_board_counts_what_is_missing() {
        let line = |league, players, present| LeagueLine {
            plan: LeaguePlan {
                league,
                players,
                effort: Effort::Low,
            },
            present,
            decks: vec![],
        };
        let board = Board {
            leagues: vec![line(League::Platinum, 4, 1), line(League::Diamond, 2, 3)],
            models: vec![],
            providers: vec![],
        };
        assert_eq!(board.missing(), 3);
        assert!(board.room());
    }
}
