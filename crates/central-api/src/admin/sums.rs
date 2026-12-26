//! More sums for an administrator's game client ([`super::client::Ask`]): the
//! ladder's Elo and waiting times, how each AI player does, the Daily and Weekly
//! tasks and the Tower, and the chat's health. Every number stands beside the
//! same one of the period before, which is as long and ends where the period
//! begins. No account is in them but an AI player's.

use crate::ranked::Format;
use crate::ranked::ai::AiKind;
use serde::Serialize;

/// The longest period, in days: the period before it is read as well.
pub const MAX_DAYS: u16 = 366;

/// How the ratings stand and move.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Ladder {
    /// Each format with a rating in the running season.
    pub formats: Vec<LadderFormat>,
    /// Each day (since 1970, UTC) and format with a settled match, oldest first.
    pub days: Vec<LadderDay>,
    /// The period.
    pub now: LadderSums,
    /// The one before it.
    pub before: LadderSums,
}

/// One format's ratings in the running season.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LadderFormat {
    /// The format.
    pub format: Format,
    /// Of people.
    pub people: Spread,
    /// Of AI players.
    pub ais: Spread,
}

/// How ratings are spread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Spread {
    /// Accounts with a rating.
    pub accounts: u64,
    /// Their median.
    pub median: Option<i32>,
    /// Their mean.
    pub mean: Option<i32>,
    /// Accounts in each step of [`STEP`] points, lowest first, empty ones left out.
    pub steps: Vec<EloStep>,
}

/// The width of an [`EloStep`].
pub const STEP: i32 = 100;

/// The accounts rated `from` to `from + 99`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct EloStep {
    /// The lowest rating of the step.
    pub from: i32,
    /// How many accounts.
    pub accounts: u64,
}

/// One format's settled matches on one day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LadderDay {
    /// The day, since 1970 (UTC).
    pub day: i64,
    /// The format.
    pub format: Format,
    /// People's results.
    pub people: Movement,
    /// AI players' results.
    pub ais: Movement,
    /// People that rose to a higher league or division.
    pub up: u64,
    /// People that fell to a lower one.
    pub down: u64,
}

/// How ratings moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Movement {
    /// Results: a match has two.
    pub results: u64,
    /// The points gained less those lost.
    pub gained: i64,
    /// The mean rating after each account's last result.
    pub mean: Option<i32>,
}

/// A period of the ladder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct LadderSums {
    /// Matches made with a person in them.
    pub matches: u64,
    /// Those an AI player filled in.
    pub filled: u64,
    /// People in them whose wait is kept: of every match since migration 000082.
    pub waits: u64,
    /// The median of their wait.
    pub median_wait_secs: Option<u32>,
    /// Nine of ten waited at most this long.
    pub p90_wait_secs: Option<u32>,
    /// People's results in every format.
    pub people: Movement,
    /// AI players' results.
    pub ais: Movement,
    /// People that rose.
    pub up: u64,
    /// People that fell.
    pub down: u64,
}

/// One AI player's finished ranked games.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AiResult {
    /// Its account.
    pub account: [u8; 16],
    /// Its name.
    pub display_name: Option<String>,
    /// Its tag.
    pub tag: Option<u32>,
    /// What it is.
    pub kind: AiKind,
    /// What people read beside its name.
    pub label: String,
    /// The period.
    pub now: AiRecord,
    /// The one before it.
    pub before: AiRecord,
}

/// A period of an AI player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct AiRecord {
    /// Against people.
    pub people: Tally,
    /// Against AI players.
    pub ais: Tally,
    /// The median length of both.
    pub median_secs: Option<u32>,
}

/// Finished games of one side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    /// All of them.
    pub games: u64,
    /// Won.
    pub won: u64,
    /// Drawn.
    pub drawn: u64,
}

/// The tasks and the Tower.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Challenges {
    /// The Daily and the Weekly.
    pub kinds: Vec<ChallengeKind>,
    /// The tasks tried in the period, newest first, at most [`MAX_TASKS`].
    pub tasks: Vec<Task>,
    /// The Tower's expeditions.
    pub tower: Tower,
}

/// The most tasks an answer names.
pub const MAX_TASKS: u32 = 100;

/// All tries of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChallengeKind {
    /// `daily` or `weekly`.
    pub kind: String,
    /// The period.
    pub now: Tries,
    /// The one before it.
    pub before: Tries,
}

/// One task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Task {
    /// Its id.
    pub id: [u8; 16],
    /// `daily` or `weekly`.
    pub kind: String,
    /// Its day's or week's begin, Unix seconds.
    pub starts_at: i64,
    /// Its tries in the period.
    #[serde(flatten)]
    pub tries: Tries,
}

/// Tries that began; one that still runs is in `begun` alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tries {
    /// Begun.
    pub begun: u64,
    /// Different accounts.
    pub players: u64,
    /// Won.
    pub won: u64,
    /// Lost.
    pub lost: u64,
    /// Given up.
    pub given_up: u64,
    /// Without a result.
    pub void: u64,
    /// The median turn a won one was won on.
    pub median_turn: Option<u32>,
}

/// The Tower.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tower {
    /// The expeditions begun in the period.
    pub now: Runs,
    /// Those begun in the one before it.
    pub before: Runs,
    /// The period's duels on each floor, from the first.
    pub floors: Vec<Floor>,
}

/// Expeditions as they stand now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Runs {
    /// Begun.
    pub begun: u64,
    /// Different accounts.
    pub players: u64,
    /// All floors cleared.
    pub conquered: u64,
    /// Every life lost.
    pub exhausted: u64,
    /// Given up.
    pub given_up: u64,
    /// Under way.
    pub open: u64,
    /// How many cleared no floor, one, two and so on.
    pub cleared: Vec<u64>,
}

/// One floor's duels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Floor {
    /// From 1.
    pub floor: u8,
    /// Its duels.
    #[serde(flatten)]
    pub tries: Tries,
}

/// Whether the chat works. Neither a message nor a pair of people is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ChatHealth {
    /// Accounts with a chat device.
    pub accounts: u64,
    /// Chat devices.
    pub devices: u64,
    /// Since when messages are counted, Unix seconds.
    pub since: Option<i64>,
    /// The period.
    pub now: ChatSums,
    /// The one before it.
    pub before: ChatSums,
    /// Each day (since 1970, UTC) with a message, oldest first.
    pub days: Vec<ChatDay>,
}

/// A period's messages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ChatSums {
    /// Taken.
    pub accepted: u64,
    /// Refused, the most frequent reason first.
    pub refused: Vec<Refused>,
}

/// Messages refused for one reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Refused {
    /// The error the sender was answered, in small letters.
    pub reason: String,
    /// How many.
    pub count: u64,
}

/// One day's messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ChatDay {
    /// The day, since 1970 (UTC).
    pub day: i64,
    /// Taken.
    pub accepted: u64,
    /// Refused.
    pub refused: u64,
}
