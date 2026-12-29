//! The ladder's seasons and the tasks' calendar, as an administrator reads them
//! from the game client. Nothing changes any of it from there: a season is begun
//! and ended by the operator, a task is published by the official bridge.
use serde::Serialize;

/// The most seasons an answer names, the newest first.
pub const MAX_SEASONS: usize = 12;
/// How many days back the calendar reaches.
pub const CALENDAR_BACK: i64 = 14;
/// How many days ahead it reaches; the stock is counted to its end.
pub const CALENDAR_AHEAD: i64 = 35;
/// The most entries an answer names.
pub const MAX_ENTRIES: usize = 100;

/// All of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Calendar {
    /// The ladder's seasons, the newest first, at most [`MAX_SEASONS`].
    pub ladder: Vec<LadderSeason>,
    /// How far the Daily and the Weekly are ready.
    pub stock: Vec<Stock>,
    /// The Daily and Weekly tasks and the Tower's weeks from [`CALENDAR_BACK`] to
    /// [`CALENDAR_AHEAD`], the latest first. No name and nothing else of what a task is
    /// about: whoever administers also plays.
    pub entries: Vec<Entry>,
}

/// A season of the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct LadderSeason {
    /// Its id.
    pub id: [u8; 16],
    /// Its begin, Unix seconds.
    pub starts_at: i64,
    /// Its end, where one is set.
    pub ends_at: Option<i64>,
    /// Accounts that played in it.
    pub players: u64,
    /// Matches with a result.
    pub matches: u64,
}

/// How far one kind of task is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Stock {
    /// `daily` or `weekly`.
    pub kind: &'static str,
    /// Until when there is one without a gap, Unix seconds; none when there is
    /// none now.
    pub until: Option<i64>,
    /// Whole days from now until then.
    pub days: u32,
    /// Tasks published for later, those behind a gap too.
    pub ahead: u32,
}

/// One day's or week's task, or a week of the Tower.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its id.
    pub id: [u8; 16],
    /// `daily`, `weekly` or `tower`.
    pub kind: String,
    /// Its begin, Unix seconds.
    pub starts_at: i64,
    /// Its end.
    pub ends_at: i64,
    /// How it stands: `published`, `withdrawn`, or `prepared` for a week of the
    /// Tower nobody sees yet.
    pub standing: Standing,
}

/// How an [`Entry`] stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// It is played on its day.
    Published,
    /// It was taken back.
    Withdrawn,
    /// Not published yet.
    Prepared,
}

/// How far a kind that lasts `step` seconds is ready at `now`, from the begins
/// of its published ones, in any order.
#[must_use]
pub fn stock(kind: &'static str, step: i64, now: i64, begins: &[i64]) -> Stock {
    let mut until = None;
    let mut next = begins
        .iter()
        .copied()
        .find(|begin| (*begin..begin.saturating_add(step)).contains(&now));
    while let Some(begin) = next {
        let end = begin.saturating_add(step);
        until = Some(end);
        next = begins.iter().copied().find(|begin| *begin == end);
    }
    Stock {
        kind,
        until,
        days: until
            .and_then(|until| u32::try_from((until - now) / 86_400).ok())
            .unwrap_or(0),
        ahead: u32::try_from(begins.iter().filter(|begin| **begin > now).count())
            .unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    #[test]
    fn the_stock_ends_at_the_first_gap() {
        let noon = 20_000 * DAY + DAY / 2;
        let begins = [20_002, 20_000, 20_001, 20_004].map(|day| day * DAY);
        let stock = |begins: &[i64]| super::stock("daily", DAY, noon, begins);
        assert_eq!(
            stock(&begins),
            Stock {
                kind: "daily",
                until: Some(20_003 * DAY),
                days: 2,
                ahead: 3,
            }
        );
        // Without one now there is no stock, whatever lies ahead.
        assert_eq!(stock(&begins[1..]).until, Some(20_002 * DAY));
        assert_eq!(stock(&[20_001 * DAY]).until, None);
        assert_eq!(stock(&[20_001 * DAY]).ahead, 1);
        assert_eq!(stock(&[]).days, 0);
    }
}
