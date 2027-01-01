//! Bug and crash reports (`docs/operations/reports.md`): what a gateway files and what
//! an administrator reads and decides. What is heavy (the client's details
//! with the window's picture, a game's record) travels and rests as gzip
//! that Central never unpacks; it checks the announced length and SHA-256.
//! What a list filters and searches by is plain, bounded metadata here.
use crate::Error;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

/// The metadata a gateway files, at most.
pub const MAX_INTAKE_BYTES: usize = 65_536;
/// A report's text, in characters.
pub const MAX_TEXT: usize = 20_000;
/// The list's excerpt of the text, in characters.
pub const EXCERPT: usize = 300;
/// A game id, in characters.
pub const MAX_GAME_ID: usize = 128;
/// A reporter pseudonym, in hex digits.
pub const MAX_REPORTER: usize = 128;
/// What a gateway says of itself and a build, each in bytes.
pub const MAX_SAID: usize = 256;
/// A crash's message and place, in characters.
pub const MAX_CRASH_MESSAGE: usize = 2_000;
/// A crash's place, in characters.
pub const MAX_CRASH_LOCATION: usize = 512;
/// The client's details as gzip.
pub const MAX_CLIENT_GZIP: u32 = 2 * 1024 * 1024;
/// A record a gateway kept, as gzip.
pub const MAX_RECORD_GZIP: u32 = 64 * 1024 * 1024;
/// A record a client wrote itself, as gzip.
pub const MAX_CLIENT_RECORD_GZIP: u32 = 4 * 1024 * 1024;
/// A part may follow its report this long, in seconds.
pub const PART_SECONDS: i64 = 3_600;
/// Reports one gateway files in an hour.
pub const PER_GATEWAY_HOUR: u32 = 120;
/// A list's page, and the most one asks for.
pub const PAGE: u32 = 50;
/// The largest page.
pub const MAX_PAGE: u32 = 200;
/// A search, in characters.
pub const MAX_QUERY: usize = 200;
/// A note, in characters.
pub const MAX_NOTE: usize = 4_000;
/// A report's notes together, in bytes, each weighed with [`NOTE_BYTES`]:
/// what one report's page can still be answered with on the wire beside its
/// text and history. 46 notes of the longest in plain letters, and no more
/// than 765 of one letter.
pub const MAX_NOTES_BYTES: usize = 192 * 1024;
/// What a note weighs besides its text: its ids, its time, who wrote it and
/// what the wire writes around them.
pub const NOTE_BYTES: usize = 256;
/// The newest lines of a report's history that are shown with it.
pub const HISTORY: usize = 200;
/// Labels on one report, and one label's length.
pub const MAX_LABELS: usize = 16;
/// One label's length.
pub const MAX_LABEL: usize = 32;
/// Saved views per administrator.
pub const MAX_VIEWS: usize = 50;
/// A saved view's name, in characters.
pub const MAX_VIEW_NAME: usize = 64;
/// A saved view's query, in bytes.
pub const MAX_VIEW_QUERY: usize = 2_048;
/// Reports changed in one request.
pub const MAX_BULK: usize = 200;
/// Duplicates the reports of one report token's request hand on to another
/// original, all together. Each is written and gets a line of history, for
/// which the request does not pay; a token that has more of them moves them
/// itself, by a selection, first.
pub const MAX_HANDED_ON: usize = 50;
/// Reports marked opened in one request.
pub const MAX_SEEN: usize = 500;
/// The busiest reporters a facet lists.
pub const FACET_REPORTERS: usize = 50;
/// The most used labels a facet lists.
pub const FACET_LABELS: usize = 200;
/// Crash groups a list shows.
pub const MAX_CRASH_GROUPS: usize = 100;
/// Days in the trash before the sweep purges a report.
pub const TRASH_DAYS: u32 = 30;
/// Days after a report was done before the sweep deletes it.
pub const DONE_DAYS: u32 = 90;
/// Days after which the sweep deletes any report.
pub const KEEP_DAYS: u32 = 1_095;
/// Days the statistics cover.
pub const STATS_DAYS: u32 = 30;

macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($(#[$v:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$v])* #[doc = concat!("`", $text, "`")] $variant),+ }
        impl $name {
            /// Every value, in order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            /// The stored word.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
            /// The value a stored word names.
            ///
            /// # Errors
            /// `Unavailable` for a word no value has: the store holds only these.
            pub fn from_stored(word: &str) -> Result<Self, Error> {
                match word { $($text => Ok(Self::$variant),)+ _ => Err(Error::Unavailable) }
            }
        }
    };
}

words!(
    /// What a report is about. A reported chat message is the gateway's
    /// moderation and never filed here.
    ReportKind { Bug = "bug", Improvement = "improvement", Feedback = "feedback", Crash = "crash", Other = "other" }
);
words!(
    /// Where a report stands.
    ReportStatus { New = "new", Triaged = "triaged", InProgress = "in_progress", Resolved = "resolved", WontFix = "wont_fix", Duplicate = "duplicate" }
);
words!(
    /// How urgent an administrator finds it.
    Priority { Critical = "critical", High = "high", Normal = "normal", Low = "low" }
);
words!(
    /// How it came: through a gateway's player, from a client signed in
    /// nowhere through the official gateway, or from a report token
    /// (`report_tokens`), which is no gateway.
    Channel { Gateway = "gateway", Direct = "direct", Token = "token" }
);
words!(
    /// Who wrote the record: the gateway, or the client (unverified).
    RecordOrigin { Gateway = "gateway", Client = "client" }
);
words!(
    /// A part that follows the metadata as gzip.
    Part { Client = "client", Record = "record" }
);
words!(
    /// A list's order.
    ReportSort { Received = "received", Changed = "changed", Priority = "priority", Status = "status", Kind = "kind", Reporter = "reporter", Gateway = "gateway" }
);

impl ReportStatus {
    /// Done: resolved, won't fix, or a duplicate.
    #[must_use]
    pub const fn done(self) -> bool {
        matches!(self, Self::Resolved | Self::WontFix | Self::Duplicate)
    }
}

/// A part announced with the report: its gzip's length and SHA-256.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Announced {
    /// Bytes of gzip.
    pub bytes: u32,
    /// Their SHA-256.
    pub sha256: [u8; 32],
}

/// The record announced with a report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnnouncedRecord {
    /// The game's end is in it.
    pub complete: bool,
    /// Who wrote it.
    pub origin: RecordOrigin,
    /// Bytes of gzip.
    pub bytes: u32,
    /// Their SHA-256.
    pub sha256: [u8; 32],
}

/// What a gateway says of itself; stored beside the authenticated gateway, never instead of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewaySays {
    /// Its name.
    pub name: Option<String>,
    /// Its address.
    pub url: Option<String>,
    /// Its build.
    pub version: Option<String>,
}

/// The client's build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    /// Its version.
    pub version: String,
    /// Its commit.
    pub commit: Option<String>,
}

/// A crash's message and place, for grouping and search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crash {
    /// The panic's message.
    pub message: String,
    /// Its file, line and column.
    pub location: String,
}

/// Transient proof of an official gateway login and a stable submission key.
/// Central resolves the account itself. Neither value appears in report views.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BugHunterAttribution {
    /// Opaque Central session identifier scoped to this gateway and purpose.
    pub sid: [u8; 16],
    /// Independent, nonzero submission identifier retained across retries.
    pub request_id: [u8; 16],
}

impl std::fmt::Debug for BugHunterAttribution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BugHunterAttribution([redacted])")
    }
}

/// A report as a gateway files it (`POST /v1/reports`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportIntake {
    /// Optional human seat proof for notifications, verified by Central just
    /// like a bug credit but never credited or persisted. Official bridge only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human: Option<BugHunterAttribution>,
    /// Optional attribution of a signed-in player's bug report. Accepted
    /// exclusively from the official gateway over its authenticated bridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bughunter: Option<BugHunterAttribution>,
    /// What the gateway says of itself; a report token is none and says
    /// nothing here.
    pub gateway: GatewaySays,
    /// How it came; `direct` only from the official gateway, `token` from a
    /// report token and from nothing else.
    pub channel: Channel,
    /// The gateway's pseudonym for its player, or a device's: hex.
    pub reporter: String,
    /// What it is about.
    pub kind: ReportKind,
    /// The player's words.
    pub text: String,
    /// The game it is about.
    pub game_id: Option<String>,
    /// The client's build.
    pub build: Option<Build>,
    /// A crash's message and place.
    pub crash: Option<Crash>,
    /// The client's details, to follow as gzip.
    pub client: Option<Announced>,
    /// The record, to follow as gzip.
    pub record: Option<AnnouncedRecord>,
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

/// The invisible characters that change how text around them reads
/// (direction marks, embeddings, overrides, isolates, invisible separators
/// and spaces, the byte order mark); the zero-width joiners stay.
pub(crate) const fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Text another person reads: within `max` characters, no control
/// character (a tab and a newline aside where `lines`), and none of the
/// [`invisible`] ones.
pub(crate) fn shown(text: &str, max: usize, lines: bool) -> bool {
    chars(text) <= max
        && text
            .chars()
            .all(|c| (lines && (c == '\n' || c == '\t')) || (!c.is_control() && !invisible(c)))
}

fn said(text: Option<&str>) -> bool {
    text.is_none_or(|t| !t.is_empty() && t.len() <= MAX_SAID && shown(t, MAX_SAID, false))
}

impl ReportIntake {
    /// Check every bound before anything is stored.
    ///
    /// # Errors
    /// `Rejected` for a field out of its bounds or shape.
    pub fn validate(&self) -> Result<(), Error> {
        if self.human.is_some_and(|seat| {
            self.channel != Channel::Gateway
                || self.bughunter.is_some()
                || seat.sid == [0; 16]
                || seat.request_id == [0; 16]
        }) {
            return Err(Error::Rejected);
        }
        if self.bughunter.is_some_and(|credit| {
            self.channel != Channel::Gateway
                || self.kind != ReportKind::Bug
                || credit.sid == [0; 16]
                || credit.request_id == [0; 16]
        }) {
            return Err(Error::Rejected);
        }
        let reporter = !self.reporter.is_empty()
            && self.reporter.len() <= MAX_REPORTER
            && self.reporter.bytes().all(|b| b.is_ascii_hexdigit());
        let text = !self.text.trim().is_empty() && shown(&self.text, MAX_TEXT, true);
        let game = self.game_id.as_deref().is_none_or(|g| {
            !g.is_empty() && chars(g) <= MAX_GAME_ID && g.chars().all(|c| c.is_ascii_graphic())
        });
        let build = self.build.as_ref().is_none_or(|b| {
            !b.version.is_empty()
                && b.version.len() <= MAX_SAID
                && shown(&b.version, MAX_SAID, false)
                && b.commit.as_deref().is_none_or(|c| {
                    !c.is_empty() && c.len() <= 64 && c.bytes().all(|b| b.is_ascii_hexdigit())
                })
        });
        let crash = self.crash.as_ref().is_none_or(|c| {
            shown(&c.message, MAX_CRASH_MESSAGE, true)
                && shown(&c.location, MAX_CRASH_LOCATION, false)
        });
        let client = self
            .client
            .as_ref()
            .is_none_or(|p| p.bytes > 0 && p.bytes <= MAX_CLIENT_GZIP);
        let record = self.record.as_ref().is_none_or(|r| {
            r.bytes > 0
                && r.bytes
                    <= match r.origin {
                        RecordOrigin::Gateway => MAX_RECORD_GZIP,
                        RecordOrigin::Client => MAX_CLIENT_RECORD_GZIP,
                    }
        });
        // a direct report carries no game of a gateway's, a crash names its
        // place only for a crash, and a token speaks for no gateway: it has
        // nothing to say of itself as one, and no record a gateway kept
        let consistent = (self.channel != Channel::Direct || self.game_id.is_none())
            && (self.crash.is_none() || self.kind == ReportKind::Crash)
            && (self.channel != Channel::Token
                || self.gateway == GatewaySays::default()
                    && self
                        .record
                        .as_ref()
                        .is_none_or(|r| r.origin == RecordOrigin::Client));
        if reporter
            && text
            && game
            && build
            && crash
            && client
            && record
            && consistent
            && said(self.gateway.name.as_deref())
            && said(self.gateway.url.as_deref())
            && said(self.gateway.version.as_deref())
        {
            Ok(())
        } else {
            Err(Error::Rejected)
        }
    }

    /// The crash group this report falls into, if it is a crash with a place.
    #[must_use]
    pub fn signature(&self) -> Option<String> {
        self.crash
            .as_ref()
            .map(|c| crash_signature(&c.message, &c.location))
    }
}

/// A crash's group: its message with the numbers taken out and its file
/// without line and column, hashed. A grouping key, nothing secret: the
/// first 16 bytes of SHA-256, in hex.
#[must_use]
pub fn crash_signature(message: &str, location: &str) -> String {
    let message: String = message.chars().filter(|c| !c.is_ascii_digit()).collect();
    let file = location.split(':').next().unwrap_or_default();
    let digest = Sha256::digest(format!("{message}\0{file}").as_bytes());
    hex(&digest[..16])
}

/// Lowercase hex of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// A label: lowercase letters, digits and dashes, 1 to [`MAX_LABEL`].
#[must_use]
pub fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_LABEL
        && label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn day(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && (1..=12).contains(&text[5..7].parse::<u8>().unwrap_or(0))
        && (1..=31).contains(&text[8..10].parse::<u8>().unwrap_or(0))
}

/// Which reports a list holds (`docs/operations/reports.md` §"Triage"). Every part is
/// optional; several values of one dimension are alternatives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ReportFilter {
    /// Any of these statuses.
    pub statuses: Vec<ReportStatus>,
    /// Any of these kinds.
    pub kinds: Vec<ReportKind>,
    /// Any of these priorities; `None` is no priority.
    pub priorities: Vec<Option<Priority>>,
    /// Words of the text or of a crash's message, or a piece of either or of the id.
    pub q: Option<String>,
    /// From this UTC day, `YYYY-MM-DD`, inclusive.
    pub from: Option<String>,
    /// To this UTC day, inclusive.
    pub to: Option<String>,
    /// With a record, or without.
    pub has_record: Option<bool>,
    /// Through a gateway, direct, or from a report token.
    pub channel: Option<Channel>,
    /// Filed by the gateway of this name.
    pub gateway: Option<String>,
    /// Filed by this report token.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<[u8; 16]>,
    /// Looked after by this administrator.
    pub assignee: Option<[u8; 16]>,
    /// Looked after by nobody.
    pub unassigned: bool,
    /// With this label.
    pub label: Option<String>,
    /// From this reporter.
    pub reporter: Option<String>,
    /// In this crash group.
    pub signature: Option<String>,
    /// Duplicates of this report.
    pub duplicate_of: Option<[u8; 16]>,
    /// In the trash (only there), or out of it.
    pub trash: bool,
    /// Not opened by the reading administrator.
    pub unseen: bool,
}

impl ReportFilter {
    /// Check every part's bounds.
    ///
    /// # Errors
    /// `Rejected` for a part out of its bounds.
    pub fn validate(&self) -> Result<(), Error> {
        let small = self.statuses.len() <= ReportStatus::ALL.len()
            && self.kinds.len() <= ReportKind::ALL.len()
            && self.priorities.len() <= Priority::ALL.len() + 1;
        let q = self
            .q
            .as_deref()
            .is_none_or(|q| !q.trim().is_empty() && shown(q, MAX_QUERY, false));
        let days = self.from.as_deref().is_none_or(day) && self.to.as_deref().is_none_or(day);
        let gateway = self
            .gateway
            .as_deref()
            .is_none_or(|g| !g.is_empty() && g.len() <= MAX_SAID && shown(g, MAX_SAID, false));
        let label = self.label.as_deref().is_none_or(valid_label);
        let reporter = self.reporter.as_deref().is_none_or(|r| {
            !r.is_empty() && r.len() <= MAX_REPORTER && r.bytes().all(|b| b.is_ascii_hexdigit())
        });
        let signature = self.signature.as_deref().is_none_or(|s| {
            s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if small
            && q
            && days
            && gateway
            && label
            && reporter
            && signature
            && !(self.unassigned && self.assignee.is_some())
        {
            Ok(())
        } else {
            Err(Error::Rejected)
        }
    }
}

/// Reads a present field, `null` included, as `Some`: absent stays `None`
/// (the field's `default`), so a change tells "leave it" from "clear it".
pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// A change to a report's triage: a part left out stays, `null` clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportChange {
    /// Its status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<ReportStatus>,
    /// The GitHub issue of Baylee it is linked to.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub issue: Option<Option<u32>>,
    /// The administrator who looks after it.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub assignee: Option<Option<[u8; 16]>>,
    /// Its priority.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub priority: Option<Option<Priority>>,
    /// Its labels, the whole set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    /// Labels added (a selection's change only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels_add: Vec<String>,
    /// Labels taken off (a selection's change only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels_remove: Vec<String>,
    /// The report it duplicates.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub duplicate_of: Option<Option<[u8; 16]>>,
}

impl ReportChange {
    /// Check its parts; `bulk` allows the label additions and removals,
    /// and one report's change the whole set.
    ///
    /// # Errors
    /// `Rejected` for a part out of its bounds, or a change that changes nothing.
    pub fn validate(&self, bulk: bool) -> Result<(), Error> {
        let labels = |set: &[String]| set.len() <= MAX_LABELS && set.iter().all(|l| valid_label(l));
        let shape = if bulk {
            self.labels.is_none() && labels(&self.labels_add) && labels(&self.labels_remove)
        } else {
            self.labels_add.is_empty()
                && self.labels_remove.is_empty()
                && self.labels.as_deref().is_none_or(labels)
        };
        let issue = self
            .issue
            .is_none_or(|i| i.is_none_or(|n| (1..=10_000_000).contains(&n)));
        let something = self.status.is_some()
            || self.issue.is_some()
            || self.assignee.is_some()
            || self.priority.is_some()
            || self.labels.is_some()
            || !self.labels_add.is_empty()
            || !self.labels_remove.is_empty()
            || self.duplicate_of.is_some();
        if shape && issue && something {
            Ok(())
        } else {
            Err(Error::Rejected)
        }
    }
}

/// What a selection's request does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum BulkAction {
    /// A change to each, as one report's (no revision).
    Change {
        /// The change.
        change: ReportChange,
    },
    /// Into the trash.
    Trash,
    /// Out of the trash.
    Restore,
    /// Deleted for good from the trash.
    Purge,
}

/// One report as a list shows it: metadata and an excerpt, never `client` or a record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportSummary {
    /// Its id, ordered by arrival.
    pub id: [u8; 16],
    /// When it came, in Unix seconds.
    pub created_at: i64,
    /// When its triage last changed.
    pub updated_at: i64,
    /// The authenticated gateway's name in Central (the official one, or a
    /// registered one's), or the report token's, as it was then.
    pub gateway: String,
    /// The report token that filed it; none for a gateway's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<[u8; 16]>,
    /// What the gateway called itself.
    pub gateway_says: Option<String>,
    /// The gateway's build as it said.
    pub gateway_version: Option<String>,
    /// How it came.
    pub channel: Channel,
    /// The reporter's pseudonym.
    pub reporter: String,
    /// What it is about.
    pub kind: ReportKind,
    /// Where it stands.
    pub status: ReportStatus,
    /// The first [`EXCERPT`] characters of its text.
    pub excerpt: String,
    /// The client's build.
    pub build: Option<String>,
    /// A crash's message.
    pub crash: Option<String>,
    /// It carries a record.
    pub has_record: bool,
    /// The record's game ended in it.
    pub record_complete: bool,
    /// Who wrote the record.
    pub record_origin: Option<RecordOrigin>,
    /// The record's gzip, in bytes.
    pub record_bytes: Option<u32>,
    /// Its GitHub issue.
    pub issue: Option<u32>,
    /// Who looks after it.
    pub assignee: Option<[u8; 16]>,
    /// How urgent.
    pub priority: Option<Priority>,
    /// Its labels, sorted.
    pub labels: Vec<String>,
    /// The report it duplicates.
    pub duplicate_of: Option<[u8; 16]>,
    /// Its crash group.
    pub signature: Option<String>,
    /// Moves on with every change.
    pub revision: u32,
    /// When it was done.
    pub done_at: Option<i64>,
    /// When it went into the trash.
    pub deleted_at: Option<i64>,
    /// The reading administrator opened it.
    pub seen: bool,
    /// Its notes.
    pub notes: u32,
    /// How often AI players noticed this fault; 0 for a report nobody but
    /// its reporter made.
    #[serde(default, skip_serializing_if = "none")]
    pub times: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
pub(crate) const fn none(times: &u32) -> bool {
    *times == 0
}

/// One time an AI player noticed the fault (`docs/play/ai-setup.md` §14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportSighting {
    /// When.
    pub at: i64,
    /// The match.
    pub match_id: [u8; 16],
    /// The AI's name.
    pub player: String,
    /// The model that wrote it.
    pub model: String,
    /// The version it played.
    pub version: String,
    /// The turn.
    pub turn: u32,
    /// What it wrote, of the first few.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Most sightings a report shows, the newest.
pub const SIGHTINGS: usize = 50;

/// A note on a report: an administrator's or a report token's, internal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportNote {
    /// Its id.
    pub id: [u8; 16],
    /// When.
    pub at: i64,
    /// Its author: an administrator's account, or a report token.
    pub author: [u8; 16],
    /// A report token wrote it: its name then, and `author` is its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Its words.
    pub text: String,
}

/// A line of a report's history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportAuditRow {
    /// When.
    pub at: i64,
    /// The administrator or the report token; none for the gateway that
    /// filed it or the sweep.
    pub actor: Option<[u8; 16]>,
    /// A report token did it: its name then, and `actor` is its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// What, such as `report.status`.
    pub action: String,
    /// The change in short, never the report's words.
    pub detail: String,
}

/// A part's state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartState {
    /// Its gzip, in bytes, as announced.
    pub bytes: u32,
    /// It has arrived.
    pub received: bool,
}

/// One report with all but its parts' bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportDetail {
    /// What a list shows.
    pub summary: ReportSummary,
    /// The whole text.
    pub text: String,
    /// The game it is about.
    pub game_id: Option<String>,
    /// The gateway's address as it said.
    pub gateway_url: Option<String>,
    /// The client's commit.
    pub commit: Option<String>,
    /// A crash's place.
    pub crash_location: Option<String>,
    /// The client's details.
    pub client: Option<PartState>,
    /// The record.
    pub record: Option<PartState>,
    /// Its notes, oldest first.
    pub notes: Vec<ReportNote>,
    /// Its history, oldest first: the newest [`HISTORY`] lines.
    pub audit: Vec<ReportAuditRow>,
    /// Its history has older lines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
    /// When AI players noticed the fault, newest first, at most
    /// [`SIGHTINGS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sightings: Vec<ReportSighting>,
}

/// How many reports have one value of a dimension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Count<T> {
    /// The value; `None` for none (no priority, nobody assigned).
    pub value: T,
    /// How many.
    pub count: u64,
}

/// A report token a report names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedToken {
    /// Its id.
    pub id: [u8; 16],
    /// Its name.
    pub name: String,
}

/// Counts per dimension, each under the filter but its own dimension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportFacets {
    /// By status.
    pub statuses: Vec<Count<ReportStatus>>,
    /// By kind.
    pub kinds: Vec<Count<ReportKind>>,
    /// By priority.
    pub priorities: Vec<Count<Option<Priority>>>,
    /// By assignee.
    pub assignees: Vec<Count<Option<[u8; 16]>>>,
    /// By label, the most used, at most [`FACET_LABELS`].
    pub labels: Vec<Count<String>>,
    /// By gateway.
    pub gateways: Vec<Count<String>>,
    /// By report token.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<Count<NamedToken>>,
    /// By channel.
    pub channels: Vec<Count<Channel>>,
    /// The busiest reporters, at most [`FACET_REPORTERS`].
    pub reporters: Vec<Count<String>>,
    /// All the filter matches.
    pub total: u64,
}

/// The crashes of one group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrashGroup {
    /// The group.
    pub signature: String,
    /// Its reports.
    pub count: u64,
    /// Of them, not done.
    pub open: u64,
    /// The first came then.
    pub first: i64,
    /// The last came then.
    pub last: i64,
    /// The newest report.
    pub latest: [u8; 16],
    /// Its message.
    pub message: String,
    /// Its place.
    pub location: String,
}

/// Reports of one kind on one UTC day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayCount {
    /// The day, `YYYY-MM-DD`.
    pub day: String,
    /// The kind.
    pub kind: ReportKind,
    /// How many.
    pub count: u64,
}

/// An administrator's saved list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedView {
    /// Its id.
    pub id: [u8; 16],
    /// Its name.
    pub name: String,
    /// The list's query string, as the website reads it.
    pub query: String,
}

/// A saved view's name and query: within their bounds, the query a query string.
#[must_use]
pub fn valid_view(name: &str, query: &str) -> bool {
    !name.trim().is_empty()
        && shown(name, MAX_VIEW_NAME, false)
        && query.len() <= MAX_VIEW_QUERY
        && query.bytes().all(|b| b.is_ascii_graphic())
}

/// An administrator, for assigning a report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportAdmin {
    /// The account.
    pub id: [u8; 16],
    /// Its display name, if it has one.
    pub display_name: Option<String>,
    /// Its tag, if it has one.
    pub tag: Option<u32>,
}

/// A report's place in a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Neighbours {
    /// The one before it.
    pub previous: Option<[u8; 16]>,
    /// The one after it.
    pub next: Option<[u8; 16]>,
    /// Its place, from 1; none when the list does not hold it.
    pub position: Option<u64>,
    /// The list's length.
    pub total: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intake() -> ReportIntake {
        ReportIntake {
            human: None,
            bughunter: None,
            gateway: GatewaySays {
                name: Some("Synthetic".into()),
                url: Some("https://gateway.invalid".into()),
                version: Some("0.1.1-beta.9b".into()),
            },
            channel: Channel::Gateway,
            reporter: "5bdc".into(),
            kind: ReportKind::Bug,
            text: "The stack\nwent wrong".into(),
            game_id: Some("0192d0c5-7b3e-7a1f".into()),
            build: Some(Build {
                version: "0.1.1-beta.9b".into(),
                commit: Some("3f9a1c7e21".into()),
            }),
            crash: None,
            client: Some(Announced {
                bytes: 2_000,
                sha256: [1; 32],
            }),
            record: Some(AnnouncedRecord {
                complete: false,
                origin: RecordOrigin::Gateway,
                bytes: MAX_RECORD_GZIP,
                sha256: [2; 32],
            }),
        }
    }

    #[test]
    fn a_report_keeps_to_its_bounds() {
        intake().validate().unwrap();
        let refused: [fn(&mut ReportIntake); 12] = [
            |r| r.reporter = "not hex".into(),
            |r| r.reporter = "a".repeat(MAX_REPORTER + 1),
            |r| r.text = "  ".into(),
            |r| r.text = "x".repeat(MAX_TEXT + 1),
            |r| r.text = "overrides \u{202E}".into(),
            |r| r.game_id = Some("with space".into()),
            |r| {
                r.crash = Some(Crash {
                    message: "m".into(),
                    location: "f".into(),
                });
            },
            |r| {
                r.client = Some(Announced {
                    bytes: MAX_CLIENT_GZIP + 1,
                    sha256: [0; 32],
                });
            },
            |r| {
                r.record = Some(AnnouncedRecord {
                    complete: true,
                    origin: RecordOrigin::Client,
                    bytes: MAX_CLIENT_RECORD_GZIP + 1,
                    sha256: [0; 32],
                });
            },
            |r| r.channel = Channel::Direct,
            |r| r.gateway.name = Some(String::new()),
            |r| {
                r.build = Some(Build {
                    version: "1".into(),
                    commit: Some("xyz".into()),
                });
            },
        ];
        for refuse in refused {
            let mut report = intake();
            refuse(&mut report);
            assert_eq!(report.validate(), Err(Error::Rejected), "{report:?}");
        }
        // a chat message is the gateway's moderation, and an unknown field is no report
        let mut text = serde_json::to_value(intake()).unwrap();
        text["kind"] = "chat".into();
        assert!(serde_json::from_value::<ReportIntake>(text.clone()).is_err());
        text["kind"] = "bug".into();
        text["sender"] = "x".into();
        assert!(serde_json::from_value::<ReportIntake>(text).is_err());
    }

    /// A token's report says so, may name a game, and claims neither a
    /// gateway's name, address or build nor a record a gateway kept.
    #[test]
    fn a_token_s_report_is_no_gateway_s() {
        let mut report = intake();
        report.channel = Channel::Token;
        assert_eq!(
            report.validate(),
            Err(Error::Rejected),
            "a gateway's record"
        );
        let record = report.record.as_mut().unwrap();
        record.origin = RecordOrigin::Client;
        record.bytes = MAX_CLIENT_RECORD_GZIP;
        let claims: [fn(&mut GatewaySays); 3] = [
            |says| says.name = Some("Synthetic".into()),
            |says| says.url = Some("https://gateway.invalid".into()),
            |says| says.version = Some("0.1.1-beta.9b".into()),
        ];
        for claim in claims {
            report.gateway = GatewaySays::default();
            claim(&mut report.gateway);
            assert_eq!(report.validate(), Err(Error::Rejected), "{report:?}");
        }
        // as a script writes it (docs/operations.md)
        report.gateway = serde_json::from_str("{}").unwrap();
        assert_eq!(report.gateway, GatewaySays::default());
        report.validate().unwrap();
        report.record.as_mut().unwrap().bytes += 1;
        assert_eq!(report.validate(), Err(Error::Rejected));
        report.record = None;
        report.validate().unwrap();
        assert!(report.game_id.is_some());
        assert_eq!(serde_json::to_value(Channel::Token).unwrap(), "token");
        assert_eq!(Channel::from_stored("token"), Ok(Channel::Token));
    }

    /// What older administration pages read stays as it was while no token
    /// is in it.
    #[test]
    fn a_report_without_a_token_reads_as_before() {
        let note = ReportNote {
            id: [1; 16],
            at: 1,
            author: [2; 16],
            token: None,
            text: "n".into(),
        };
        let row = ReportAuditRow {
            at: 1,
            actor: None,
            token: None,
            action: "report.filed".into(),
            detail: String::new(),
        };
        for text in [
            serde_json::to_string(&note).unwrap(),
            serde_json::to_string(&row).unwrap(),
            serde_json::to_string(&ReportFilter::default()).unwrap(),
        ] {
            assert!(!text.contains("token"), "{text}");
        }
        let old = r#"{"id":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"at":1,"author":[2,2,2,2,2,2,2,2,2,2,2,2,2,2,2,2],"text":"n"}"#;
        assert_eq!(serde_json::from_str::<ReportNote>(old).unwrap(), note);
    }

    #[test]
    fn crashes_group_by_message_without_numbers_and_file_without_line() {
        let a = crash_signature(
            "index 7 out of range for 3",
            "crates/engine/src/stack.rs:120:9",
        );
        let b = crash_signature(
            "index 12 out of range for 40",
            "crates/engine/src/stack.rs:131:5",
        );
        let c = crash_signature(
            "index 7 out of range for 3",
            "crates/engine/src/zone.rs:120:9",
        );
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 32);
    }

    #[test]
    fn a_change_tells_leave_from_clear() {
        let change: ReportChange =
            serde_json::from_str(r#"{"assignee":null,"status":"triaged"}"#).unwrap();
        assert_eq!(change.assignee, Some(None));
        assert_eq!(change.priority, None);
        change.validate(false).unwrap();
        assert_eq!(
            ReportChange::default().validate(false),
            Err(Error::Rejected),
            "nothing to change"
        );
        let bulk = ReportChange {
            labels_add: vec!["ui".into()],
            ..ReportChange::default()
        };
        bulk.validate(true).unwrap();
        assert_eq!(bulk.validate(false), Err(Error::Rejected));
        let bad = ReportChange {
            labels: Some(vec!["Not Ok".into()]),
            ..ReportChange::default()
        };
        assert_eq!(bad.validate(false), Err(Error::Rejected));
        // round trip: a cleared part stays cleared
        let text = serde_json::to_string(&change).unwrap();
        assert_eq!(serde_json::from_str::<ReportChange>(&text).unwrap(), change);
    }

    #[test]
    fn a_filter_is_typed_and_bounded() {
        let filter: ReportFilter = serde_json::from_str(
            r#"{"statuses":["new","triaged"],"priorities":[null,"high"],"from":"2026-10-01","q":"stack"}"#,
        )
        .unwrap();
        filter.validate().unwrap();
        for bad in [
            r#"{"from":"2026-13-01"}"#,
            r#"{"signature":"ABC"}"#,
            r#"{"label":"Bad Label"}"#,
            r#"{"q":"   "}"#,
            r#"{"unassigned":true,"assignee":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1]}"#,
        ] {
            let filter: ReportFilter = serde_json::from_str(bad).unwrap();
            assert_eq!(filter.validate(), Err(Error::Rejected), "{bad}");
        }
        assert!(serde_json::from_str::<ReportFilter>(r#"{"sql":"1=1"}"#).is_err());
    }

    #[test]
    fn stored_words_read_back_and_nothing_else() {
        for status in ReportStatus::ALL {
            assert_eq!(ReportStatus::from_stored(status.as_str()), Ok(*status));
        }
        assert_eq!(ReportKind::from_stored("chat"), Err(Error::Unavailable));
        assert!(ReportStatus::Duplicate.done() && !ReportStatus::InProgress.done());
    }

    /// A report as Baylee's gateway writes it (its `baylee_account::reports`
    /// mirrors this type, which its pinned central-api predates): this must
    /// keep decoding, or every report from a gateway is refused.
    #[test]
    fn a_report_as_baylees_gateway_writes_it() {
        let sha = |b: u8| serde_json::Value::from(vec![b; 32]);
        let json = serde_json::json!({
            "gateway": {"name": "Synthetic gateway", "url": "https://gateway.example", "version": "0.1.1-beta.9b"},
            "channel": "gateway",
            "reporter": "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            "kind": "crash",
            "text": "It crashed\nwhile I was choosing attackers",
            "game_id": "0192d0c5-7b50-7a1f-8c2d-3e4f5a6b7c01",
            "build": {"version": "0.1.1-beta.9b", "commit": "3f9a1c7e21"},
            "crash": {"message": "index out of bounds", "location": "crates/baylee-client/src/table.rs:812:17"},
            "client": {"bytes": 182, "sha256": sha(7)},
            "record": {"complete": false, "origin": "gateway", "bytes": 4_000, "sha256": sha(9)},
        });
        let report: ReportIntake = serde_json::from_value(json).unwrap();
        report.validate().unwrap();
        let bare = serde_json::json!({
            "gateway": {"name": null, "url": null, "version": "0.1.1"},
            "channel": "gateway", "reporter": "ab", "kind": "bug", "text": "t", "game_id": null,
            "build": null, "crash": null, "client": null, "record": null,
        });
        serde_json::from_value::<ReportIntake>(bare)
            .unwrap()
            .validate()
            .unwrap();
    }

    type Change = fn(&mut ReportIntake);

    #[test]
    fn a_report_is_accepted_to_each_bound_and_not_one_past_it() {
        let valid = |change: Change| {
            let mut report = intake();
            change(&mut report);
            report.validate().is_ok()
        };
        let cases: [(&str, Change, Change); 9] = [
            (
                "reporter",
                |r| r.reporter = "0aF".repeat(MAX_REPORTER).split_off(2 * MAX_REPORTER),
                |r| r.reporter = String::new(),
            ),
            // Bounds count characters, not octets.
            (
                "text",
                |r| r.text = "ä".repeat(MAX_TEXT),
                |r| r.text = "ä".repeat(MAX_TEXT + 1),
            ),
            (
                "game",
                |r| r.game_id = Some("g".repeat(MAX_GAME_ID)),
                |r| r.game_id = Some("g".repeat(MAX_GAME_ID + 1)),
            ),
            (
                "gateway",
                |r| r.gateway.name = Some("g".repeat(MAX_SAID)),
                |r| r.gateway.name = Some("g".repeat(MAX_SAID + 1)),
            ),
            (
                "commit",
                |r| r.build.as_mut().unwrap().commit = Some("a".repeat(64)),
                |r| r.build.as_mut().unwrap().commit = Some("a".repeat(65)),
            ),
            (
                "version",
                |r| r.build.as_mut().unwrap().version = "1".repeat(MAX_SAID),
                |r| r.build.as_mut().unwrap().version = String::new(),
            ),
            (
                "client file",
                |r| r.client.as_mut().unwrap().bytes = MAX_CLIENT_GZIP,
                |r| r.client.as_mut().unwrap().bytes = 0,
            ),
            (
                "gateway's record",
                |r| r.record.as_mut().unwrap().bytes = MAX_RECORD_GZIP,
                |r| r.record.as_mut().unwrap().bytes = MAX_RECORD_GZIP + 1,
            ),
            (
                "client's record",
                |r| {
                    let record = r.record.as_mut().unwrap();
                    record.origin = RecordOrigin::Client;
                    record.bytes = MAX_CLIENT_RECORD_GZIP;
                },
                |r| r.record.as_mut().unwrap().bytes = 0,
            ),
        ];
        for (what, inside, outside) in cases {
            assert!(valid(inside), "{what}");
            assert!(!valid(outside), "{what}");
        }
        // Lines and tabs belong to the text alone; no field takes another control sign.
        assert!(valid(|r| r.text = "a\n\tb".into()));
        let refused: [(&str, Change); 9] = [
            ("escape", |r| r.text = "\u{1b}[2J".into()),
            ("return", |r| r.text = "a\rb".into()),
            ("zero", |r| r.text = "a\0b".into()),
            ("blank lines", |r| r.text = "\n\t\n".into()),
            ("named in two lines", |r| {
                r.gateway.name = Some("a\nb".into());
            }),
            ("address with a tab", |r| {
                r.gateway.url = Some("a\tb".into());
            }),
            ("version with a mark", |r| {
                r.gateway.version = Some("1\u{200b}".into());
            }),
            ("game with a line", |r| r.game_id = Some("a\nb".into())),
            ("no game's name", |r| r.game_id = Some(String::new())),
        ];
        for (what, change) in refused {
            assert!(!valid(change), "{what}");
        }
    }

    #[test]
    fn a_crash_is_told_by_a_crash_report_and_a_game_by_its_gateway() {
        let crash = |message: usize, location: usize| {
            Some(Crash {
                message: "m".repeat(message),
                location: "f".repeat(location),
            })
        };
        let report = |kind, crash| ReportIntake {
            kind,
            crash,
            ..intake()
        };
        let most = || crash(MAX_CRASH_MESSAGE, MAX_CRASH_LOCATION);
        assert!(report(ReportKind::Crash, most()).validate().is_ok());
        assert!(report(ReportKind::Crash, None).validate().is_ok());
        assert!(report(ReportKind::Bug, most()).validate().is_err());
        for crash in [
            crash(MAX_CRASH_MESSAGE + 1, 1),
            crash(1, MAX_CRASH_LOCATION + 1),
        ] {
            assert!(report(ReportKind::Crash, crash).validate().is_err());
        }
        let direct = ReportIntake {
            channel: Channel::Direct,
            game_id: None,
            ..intake()
        };
        assert!(direct.validate().is_ok());
    }

    #[test]
    fn bughunter_is_optional_scoped_to_gateway_bugs_and_redacted() {
        let mut report = intake();
        let old = crate::encode(&report).unwrap();
        assert!(!String::from_utf8_lossy(&old).contains("bughunter"));
        assert_eq!(crate::decode::<ReportIntake>(&old), Ok(report.clone()));
        let credit = BugHunterAttribution {
            sid: [17; 16],
            request_id: [42; 16],
        };
        assert_eq!(format!("{credit:?}"), "BugHunterAttribution([redacted])");
        report.bughunter = Some(credit);
        assert!(report.validate().is_ok());
        assert_eq!(
            crate::decode::<ReportIntake>(&crate::encode(&report).unwrap()),
            Ok(report.clone())
        );
        for bad in [
            BugHunterAttribution {
                sid: [0; 16],
                ..credit
            },
            BugHunterAttribution {
                request_id: [0; 16],
                ..credit
            },
        ] {
            report.bughunter = Some(bad);
            assert_eq!(report.validate(), Err(Error::Rejected));
        }
        report.bughunter = Some(credit);
        report.game_id = None;
        report.channel = Channel::Direct;
        assert_eq!(report.validate(), Err(Error::Rejected));
        report.channel = Channel::Gateway;
        report.kind = ReportKind::Other;
        assert_eq!(report.validate(), Err(Error::Rejected));
    }

    #[test]
    fn a_change_is_one_change_of_its_own_shape() {
        let valid = |change: &ReportChange, bulk| change.validate(bulk).is_ok();
        let label = |n: usize| format!("label-{n}");
        let labels = |count: usize| (0..count).map(label).collect::<Vec<_>>();
        for (issue, accepted) in [
            (Some(1), true),
            (Some(10_000_000), true),
            (None, true),
            (Some(0), false),
            (Some(10_000_001), false),
        ] {
            let change = ReportChange {
                issue: Some(issue),
                ..ReportChange::default()
            };
            for bulk in [false, true] {
                assert_eq!(valid(&change, bulk), accepted, "{issue:?}");
            }
        }
        for (count, accepted) in [(0, true), (MAX_LABELS, true), (MAX_LABELS + 1, false)] {
            let set = ReportChange {
                labels: Some(labels(count)),
                ..ReportChange::default()
            };
            assert_eq!(valid(&set, false), accepted, "{count}");
            // A whole set is one report's; many reports gain and lose labels.
            assert!(!valid(&set, true));
            for (add, remove) in [(labels(count), vec![]), (vec![], labels(count))] {
                let change = ReportChange {
                    labels_add: add,
                    labels_remove: remove,
                    ..ReportChange::default()
                };
                assert_eq!(valid(&change, true), accepted && count > 0, "{count}");
                assert!(!valid(&change, false), "{count}");
            }
        }
        // One bad label among good ones is enough, on either side.
        for (add, remove) in [(vec!["ok", "Bad"], vec![]), (vec!["ok"], vec!["bad label"])] {
            let change = ReportChange {
                labels_add: add.into_iter().map(Into::into).collect(),
                labels_remove: remove.into_iter().map(Into::into).collect(),
                ..ReportChange::default()
            };
            assert!(!valid(&change, true));
        }
    }

    #[test]
    fn a_label_a_view_and_a_filter_keep_to_their_letters_and_lengths() {
        assert!(valid_label(&"a".repeat(MAX_LABEL)));
        assert!(valid_label("ui-2"));
        for label in [
            "",
            "UI",
            "a b",
            "a_b",
            "ä",
            "a\n",
            &"a".repeat(MAX_LABEL + 1),
        ] {
            assert!(!valid_label(label), "{label:?}");
        }
        assert!(valid_view("Open bugs", "status=new&kind=bug"));
        assert!(valid_view(&"ä".repeat(MAX_VIEW_NAME), ""));
        assert!(valid_view("a", &"q".repeat(MAX_VIEW_QUERY)));
        for (name, query) in [
            (String::new(), "a=b".to_owned()),
            ("  ".into(), "a=b".into()),
            ("two\nlines".into(), "a=b".into()),
            ("over\u{202e}ride".into(), "a=b".into()),
            ("ä".repeat(MAX_VIEW_NAME + 1), "a=b".into()),
            ("a".into(), "a b".into()),
            ("a".into(), "a=b\r\nSet-Cookie:x".into()),
            ("a".into(), "a=ä".into()),
            ("a".into(), "q".repeat(MAX_VIEW_QUERY + 1)),
        ] {
            assert!(!valid_view(&name, &query), "{name:?} {query:?}");
        }
        let filter = |text: &str| {
            serde_json::from_str::<ReportFilter>(text)
                .unwrap()
                .validate()
                .is_ok()
        };
        for accepted in [
            r#"{"from":"2026-01-01","to":"2026-12-31"}"#,
            r#"{"signature":"0123456789abcdef0123456789abcdef"}"#,
            r#"{"unassigned":true}"#,
            r#"{"reporter":"5bdc"}"#,
        ] {
            assert!(filter(accepted), "{accepted}");
        }
        for refused in [
            r#"{"from":"2026-00-01"}"#,
            r#"{"to":"2026-01-00"}"#,
            r#"{"to":"2026-01-32"}"#,
            r#"{"from":"2026/01/01"}"#,
            r#"{"from":"2026-1-1"}"#,
            r#"{"from":"2026-01-01T00:00"}"#,
            r#"{"from":"+026-01-01"}"#,
            r#"{"from":"202ä-01-1"}"#,
            r#"{"from":""}"#,
            r#"{"signature":"0123456789abcdef0123456789abcdeg"}"#,
            r#"{"signature":"0123456789ABCDEF0123456789abcdef"}"#,
            r#"{"signature":"0123456789abcdef0123456789abcde"}"#,
            r#"{"reporter":""}"#,
            r#"{"reporter":"%"}"#,
            r#"{"gateway":""}"#,
            r#"{"gateway":"a\nb"}"#,
            r#"{"q":"a\u0000b"}"#,
            r#"{"label":""}"#,
        ] {
            assert!(!filter(refused), "{refused}");
        }
    }
}
