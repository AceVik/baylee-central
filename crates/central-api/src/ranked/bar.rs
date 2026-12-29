//! What an account that an administrator keeps out of ranked play is told
//! (`docs/administration.md` §"From the game client (25 December 2026)").
use serde::{Deserialize, Serialize};

/// The most characters of its reason.
pub const MAX_BAR_REASON: usize = 200;
/// The most days it lasts: a year and a leap day.
pub const MAX_BAR_DAYS: u16 = 366;

/// It takes part in no new ranked match until then. One that runs goes on and
/// counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    /// Since when, Unix seconds.
    pub since: i64,
    /// Until when, Unix seconds.
    pub until: i64,
    /// Why, as the administrator typed it.
    pub reason: String,
}

/// Whether `reason` can be one: a line that says something.
#[must_use]
pub fn valid_reason(reason: &str) -> bool {
    !reason.trim().is_empty() && crate::reports::shown(reason, MAX_BAR_REASON, false)
}
