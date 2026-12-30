//! The administration's statistics (`docs/administration.md` §"Statistics
//! (18 December 2026)"): counts from what Central keeps already, read by an
//! administrator on the browser listener. Every figure is a count, a share's
//! parts or a time in seconds; no type here has a field that could name an
//! account, and the only words are a host's origin and a format.
//!
//! Days are UTC days, written as days since 1970-01-01; a week is the one
//! that begins on its Monday.
use crate::ranked::{Format, League};
use serde::{Deserialize, Serialize};

/// The longest period the statistics cover, in days.
pub const MAX_DAYS: u16 = 366;

/// The cohorts the retention table shows: the account weeks before this
/// one, this one among them.
pub const RETENTION_WEEKS: u8 = 12;

/// The most hosts listed, those with the most games first.
pub const HOSTS: usize = 20;

/// Whether `days` is a period the statistics take: 1 to [`MAX_DAYS`].
#[must_use]
pub const fn valid_days(days: u16) -> bool {
    days >= 1 && days <= MAX_DAYS
}

/// How many accounts there are now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accounts {
    /// People's enrolled accounts.
    pub people: u64,
    /// AI players' accounts.
    pub ai: u64,
}

/// A count on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayCount {
    /// The day, days since 1970-01-01.
    pub day: i64,
    /// How many.
    pub count: u64,
}

/// The ranked matches made on one day in one format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameDay {
    /// The day the matches were made, days since 1970-01-01.
    pub day: i64,
    /// Their format.
    pub format: Format,
    /// Finished with a result.
    pub finished: u64,
    /// Ended without one (void).
    pub void: u64,
    /// Of the finished, a person's search an AI filled.
    pub fill_in: u64,
    /// Of the finished, two AI players paired by the carousel.
    pub carousel: u64,
}

/// How games ended, from one side's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcomes {
    /// Won.
    pub wins: u64,
    /// Lost.
    pub losses: u64,
    /// Drawn.
    pub draws: u64,
}

/// How many players of one format stand in one league of the running
/// season.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeagueCount {
    /// The format.
    pub format: Format,
    /// The league: `Unranked` while a player's ten placement games in the
    /// format are not played, as the ladder shows them.
    pub league: League,
    /// People in it.
    pub people: u64,
    /// AI players in it.
    pub ai: u64,
}

/// The finished games one host held in the period.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostCount {
    /// The host's origin.
    pub origin: String,
    /// Its finished games.
    pub games: u64,
}

/// How long the finished games of one format took in the period, from the
/// table's reservation to the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Durations {
    /// The format.
    pub format: Format,
    /// Its finished games.
    pub games: u64,
    /// The median, in seconds.
    pub median: u32,
    /// Nine in ten took at most this long, in seconds.
    pub p90: u32,
}

/// The people active by the sweep of one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityDay {
    /// The day the sweep ran, days since 1970-01-01.
    pub day: i64,
    /// People with a password sign-in in the 24 hours before it.
    pub daily: u64,
    /// People with one in the 7 days before it.
    pub weekly: u64,
}

/// Of the people whose accounts were made in one week, how many signed in
/// with their password during another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionCell {
    /// The Monday of the week the accounts were made, days since 1970.
    pub cohort: i64,
    /// The Monday of the week they signed in, days since 1970.
    pub week: i64,
    /// How many of them.
    pub accounts: u64,
}

/// The administration's statistics for the last `days` UTC days, today
/// among them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statistics {
    /// The first day counted, days since 1970-01-01; today is the last.
    pub first_day: i64,
    /// How many accounts there are now.
    pub accounts: Accounts,
    /// People's accounts made on each day of the period that made any.
    pub new_accounts: Vec<DayCount>,
    /// The ranked matches made on each day and format of the period that
    /// made any.
    pub games: Vec<GameDay>,
    /// The finished games between a person and an AI player in the period,
    /// as they ended for the person.
    pub people_against_ai: Outcomes,
    /// The running season's players by format and league; none between
    /// seasons.
    pub leagues: Vec<LeagueCount>,
    /// The hosts with the most finished games in the period, at most
    /// [`HOSTS`].
    pub hosts: Vec<HostCount>,
    /// How long the period's finished games took, by format.
    pub durations: Vec<Durations>,
    /// The sweep's counts of active people on each day of the period it
    /// ran.
    pub activity: Vec<ActivityDay>,
    /// The retention of the last [`RETENTION_WEEKS`] weeks' accounts, as
    /// far as the sweep counted it.
    pub retention: Vec<RetentionCell>,
    /// How many people's accounts each of those weeks made, as many as
    /// are left today.
    pub cohorts: Vec<DayCount>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_is_one_to_366_days() {
        assert!(valid_days(1) && valid_days(30) && valid_days(MAX_DAYS));
        assert!(!valid_days(0) && !valid_days(MAX_DAYS + 1) && !valid_days(u16::MAX));
    }
}
