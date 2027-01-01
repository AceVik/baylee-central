//! A closed native administration protocol. Requests are independent of browser
//! administration. Replies name their operation and expose only its own fields.
//! A change takes two requests. [`Ask::Permit`] names it exactly and is answered with a
//! permit; [`Ask::Carry`] brings the permit and the same change, once, within
//! [`PERMIT_SECONDS`]. The administrator's right is read again by the statement or the
//! transaction that acts.
//!
//! The client reads the answers leniently, as plain JSON ([`crate::wire::Response::AdminClient`]),
//! so a field added here breaks no client that is out. A question that is new is a new
//! variant; a Central from before it answers `Rejected`.
use super::calendar::Calendar;
use super::countries::CountryCount;
use super::games::{AdminGame, GameFilter, MAX_SEATED, SeatedGame};
use super::stats::Statistics;
use super::sums::{AiResult, Challenges, ChatHealth, Ladder};
use super::{AccountQuery, AccountState, AiSettings, OwnedGateway};
use crate::Token;
use crate::gateway::GatewayState;
use crate::ranked::Format;
use crate::ranked::ai::AiKind;
use crate::ranked::bar::{Bar, MAX_BAR_DAYS, valid_reason};
use crate::reports::{
    Channel, MAX_NOTE, MAX_PAGE, Priority, ReportFilter, ReportKind, ReportSort, ReportStatus,
};
use crate::wire::AccountSource;
use serde::{Deserialize, Serialize};

/// An answer as the client gets it: plain JSON that names its `answer`.
pub type Json = serde_json::Value;

/// The permit in the answer to [`Ask::Permit`]; none in any other.
#[must_use]
pub fn permit(answer: &Json) -> Option<Token> {
    #[derive(Deserialize)]
    struct Given {
        answer: String,
        permit: Token,
    }
    Given::deserialize(answer)
        .ok()
        .filter(|given| given.answer == "permit")
        .map(|given| given.permit)
}

/// Whether the answer says that the change needs a new password sign-in first.
#[must_use]
pub fn prove_again(answer: &Json) -> bool {
    answer.get("answer").and_then(Json::as_str) == Some("prove_again")
}

/// A permit's life in seconds.
pub const PERMIT_SECONDS: u64 = 30;
/// Permits one session is given in a minute: enough to go through a list of reports by
/// hand, and no more.
pub const PERMITS_PER_MINUTE: u32 = 20;

/// The periods of the sums, in days. A closed list, because each is counted over the
/// whole of its days and its answer is kept for the next who asks.
pub const PERIODS: [u16; 4] = [7, 30, 90, 365];

/// Twice each of [`PERIODS`] that still fits a year.
const TWICE: [u16; 3] = [14, 60, 180];

/// An administrator's request from the game client.
#[derive(Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    /// How many accounts and gateways there are. Answered with [`Answer::Overview`].
    Overview {},
    /// The website's statistics. Answered with [`Answer::Statistics`].
    Statistics {
        /// Days back from today, one of [`PERIODS`] or twice one: the period before is
        /// not answered beside these, so a client asks for both together.
        days: u16,
    },
    /// Registrations and sign-ins by country and month. Answered with
    /// [`Answer::Countries`].
    Countries {},
    /// How the ladder's ratings stand and move and how long people wait. Answered with
    /// [`Answer::Ladder`].
    Ladder {
        /// Days back from today, one of [`PERIODS`]; the same before them is answered
        /// beside them.
        days: u16,
    },
    /// How each AI player does. Answered with [`Answer::AiResults`].
    AiResults {
        /// As for [`Self::Ladder`].
        days: u16,
    },
    /// The Daily and Weekly tasks and the Tower. Answered with [`Answer::Challenges`].
    Challenges {
        /// As for [`Self::Ladder`].
        days: u16,
    },
    /// Whether the chat works, in counts. Answered with [`Answer::ChatHealth`].
    ChatHealth {
        /// As for [`Self::Ladder`].
        days: u16,
    },
    /// The ladder's seasons, the tasks' calendar and how far ahead it is filled.
    /// Answered with [`Answer::Seasons`].
    Seasons {},
    /// Finished ranked games, newest first. Answered with [`Answer::Games`].
    Games {
        /// Which games.
        filter: GameFilter,
        /// The `next` of the page before.
        before: Option<[u8; 16]>,
    },
    /// Who sits in these ranked games, running or over: their host has no name for its
    /// players. Answered with [`Answer::Seated`].
    Seated {
        /// The games by the ids their host gave them, 1 to [`MAX_SEATED`].
        games: Vec<[u8; 16]>,
    },
    /// Accounts, newest first. Answered with [`Answer::Accounts`].
    Accounts {
        /// Part of a display name, or `#` and a tag. Never a sign-in name.
        query: Option<String>,
        /// The last account of the page before.
        before: Option<[u8; 16]>,
    },
    /// One account. Answered with [`Answer::Account`].
    Account {
        /// The account.
        account: [u8; 16],
    },
    /// One account's finished ranked games. Answered with [`Answer::Games`].
    AccountGames {
        /// The account.
        account: [u8; 16],
        /// The `next` of the page before.
        before: Option<[u8; 16]>,
    },
    /// The AI players. Answered with [`Answer::AiPlayers`].
    AiPlayers {},
    /// The settings for all of them. Answered with [`Answer::AiSettings`].
    AiSettings {},
    /// Bug reports. Answered with [`Answer::Reports`].
    Reports {
        /// Which reports.
        filter: Box<ReportFilter>,
        /// By what they are sorted.
        sort: ReportSort,
        /// Whether the largest comes first.
        descending: bool,
        /// How many to skip.
        offset: u32,
        /// How many to answer, 1 to [`MAX_PAGE`].
        limit: u32,
    },
    /// One bug report. Answered with [`Answer::Report`].
    Report {
        /// The report.
        report: [u8; 16],
    },
    /// Registered gateways, newest first. Answered with [`Answer::Gateways`].
    Gateways {
        /// Only those in this state.
        state: Option<GatewayState>,
        /// The last gateway of the page before.
        before: Option<[u8; 16]>,
    },
    /// The audit trail, newest first. Answered with [`Answer::Audit`].
    Audit {
        /// Only what concerns this account.
        account: Option<[u8; 16]>,
        /// The last event of the page before.
        before: Option<[u8; 16]>,
    },
    /// Ask to make one change. Answered with [`Answer::Permit`], or [`Answer::ProveAgain`]
    /// for a change that needs a password sign-in less than 30 minutes old.
    Permit {
        /// The change, whole.
        change: Change,
    },
    /// Make it. Answered with [`Answer::Done`].
    Carry {
        /// The permit.
        permit: Token,
        /// The change the permit was asked for.
        change: Change,
    },
    /// Registration and sign-in context of one account.
    About {
        /// Account.
        account: [u8; 16],
    },
    /// Filtered and sorted accounts.
    People {
        /// Filter.
        filter: Box<crate::about::Filter>,
    },
    /// Registrations and retention.
    Registrations {
        /// Days.
        days: u16,
    },
    /// One gateway and its token metadata.
    Gateway {
        /// Gateway.
        gateway: [u8; 16],
    },
    /// Registration policy.
    Registration {},
    /// AI runner token metadata.
    AiRunnerTokens {},
    /// Report token metadata.
    ReportTokens {},
    /// The assistant configuration and use.
    AssistantSettings {},
    /// This administrator's notification settings.
    Telegram {},
    /// Read an AI setup, decks, history or available choices.
    Ai {
        /// Request.
        request: Box<super::ai::AiAdmin>,
    },
    /// Ask for drafts without applying them.
    AiDrafts {
        /// Request.
        request: super::ai::draft::Request,
    },
    /// Read picture cases or reported pictures.
    Picture {
        /// Request.
        request: crate::picture::PictureAdmin,
    },
    /// A filtered page including trash and marks.
    ReportList {
        /// Filter.
        filter: Box<ReportFilter>,
        /// Sort.
        sort: ReportSort,
        /// Descending.
        descending: bool,
        /// Offset.
        offset: u32,
        /// Limit.
        limit: u32,
    },
    /// One report with attachment metadata and audit.
    ReportDetails {
        /// Report.
        report: [u8; 16],
    },
    /// Facets of a report search.
    ReportFacets {
        /// Filter.
        filter: Box<ReportFilter>,
    },
    /// Adjacent reports in a search.
    ReportNeighbours {
        /// Report.
        report: [u8; 16],
        /// Filter.
        filter: Box<ReportFilter>,
        /// Sort.
        sort: ReportSort,
        /// Descending.
        descending: bool,
    },
    /// Crash counts.
    CrashGroups {
        /// Filter.
        filter: Box<ReportFilter>,
    },
    /// Report counts by day.
    ReportStats {},
    /// Possible assignees.
    ReportAdmins {},
    /// Saved searches.
    ReportViews {},
    /// Access records and sign-in name for one account.
    AccountAccess {
        /// Account.
        account: [u8; 16],
    },
    /// One day of gateway heartbeats, newest first.
    Heartbeats {
        /// Gateway.
        gateway: [u8; 16],
        /// Before.
        before: Option<i64>,
    },
    /// One chunk of a report attachment.
    Attachment {
        /// Report.
        report: [u8; 16],
        /// Part.
        part: crate::reports::Part,
        /// Offset.
        offset: u32,
    },
    /// Current and scheduled notices.
    Announcements {},
    /// Operational counters.
    Service {},
    /// Legacy transfer progress where a store is configured.
    LegacyAccounts {},
    /// Live totals and counts by day and kind.
    ChatMedia {},
}

/// What an administrator may change from the game client.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    /// Switch one AI player on or off.
    SetAiEnabled {
        /// Its account.
        account: [u8; 16],
        /// On.
        enabled: bool,
    },
    /// Replace the settings for all AI players.
    SetAiSettings {
        /// All of them.
        settings: AiSettings,
    },
    /// Give no AI player another match; running ones end normally.
    StopAllAi {},
    /// Set the state of a bug report.
    SetReportStatus {
        /// The report.
        report: [u8; 16],
        /// The new state.
        status: ReportStatus,
        /// The revision the client saw: `Conflict` when another is in force.
        expected_revision: Option<u32>,
    },
    /// Add a note to a bug report.
    AddReportNote {
        /// The report.
        report: [u8; 16],
        /// Plain text, at most [`MAX_NOTE`] characters.
        text: String,
    },
    /// Approve a registered gateway, or disable it.
    SetGatewayApproval {
        /// The gateway.
        gateway: [u8; 16],
        /// Approved.
        enabled: bool,
    },
    /// End every session of an account, at Central, on the website and at gateways.
    SignOut {
        /// The account.
        account: [u8; 16],
    },
    /// Keep a person's account out of new ranked matches, in place of what stood. The
    /// account is told until when and why.
    BarRanked {
        /// The account.
        account: [u8; 16],
        /// For how many days from now, 1 to [`MAX_BAR_DAYS`].
        days: u16,
        /// Why: a line the player reads.
        reason: String,
    },
    /// Let it into ranked matches again.
    LiftRankedBar {
        /// The account.
        account: [u8; 16],
    },
    /// Set how many games an AI player may play in a day.
    SetAiDailyGames {
        /// Its account.
        account: [u8; 16],
        /// None for no bound.
        games: Option<u32>,
    },
    /// Take ranked hosting from a gateway. Giving it stays on the website.
    StopRankedHosting {
        /// The gateway.
        gateway: [u8; 16],
    },
    /// Grant or revoke the administrator role.
    SetAdmin {
        /// Account.
        account: [u8; 16],
        /// Admin.
        admin: bool,
    },
    /// Issue one reset code.
    ResetLogin {
        /// Account.
        account: [u8; 16],
    },
    /// Give an account another tag.
    SetTag {
        /// Account.
        account: [u8; 16],
        /// Tag.
        tag: u32,
    },
    /// Allow or stop ranked hosting.
    SetRankedVerification {
        /// Gateway.
        gateway: [u8; 16],
        /// Verified.
        verified: bool,
    },
    /// Revoke a gateway token.
    RevokeGatewayToken {
        /// Token.
        token: [u8; 16],
    },
    /// Set open registration.
    SetRegistration {
        /// Open.
        open: bool,
    },
    /// Create an AI account.
    CreateAiPlayer {
        /// Settings.
        settings: super::AiPlayerSettings,
        /// Tag.
        tag: Option<u32>,
    },
    /// Update an AI account.
    SetAiPlayer {
        /// Account.
        account: [u8; 16],
        /// Settings.
        settings: super::AiPlayerSettings,
    },
    /// Remove an AI account.
    RemoveAiPlayer {
        /// Account.
        account: [u8; 16],
    },
    /// Apply a validated setup or deck change.
    Ai {
        /// Request.
        request: Box<super::ai::AiAdmin>,
    },
    /// Issue a runner token.
    CreateAiRunnerToken {
        /// Name.
        name: String,
        /// Accounts.
        accounts: Vec<[u8; 16]>,
        /// Days.
        days: u16,
    },
    /// Revoke a runner token and its sessions.
    RevokeAiRunnerToken {
        /// Token.
        token: [u8; 16],
    },
    /// Update the assistant and optionally replace the key.
    SetAssistantSettings {
        /// Settings.
        settings: Box<super::AssistantSetup>,
        /// Key.
        key: super::KeyChange,
    },
    /// Change this administrator's notifications.
    Telegram {
        /// Settings.
        settings: super::telegram::Settings,
    },
    /// Resolve a case or lift an upload block.
    Picture {
        /// Request.
        request: crate::picture::PictureAdmin,
    },
    /// Edit one report.
    SetReport {
        /// Report.
        report: [u8; 16],
        /// Patch.
        patch: Box<super::ReportChange>,
        /// Expected revision.
        expected_revision: Option<u32>,
    },
    /// Change a selection.
    ReportsBulk {
        /// Reports.
        reports: Vec<[u8; 16]>,
        /// Bulk.
        bulk: Box<super::BulkAction>,
    },
    /// Move a report to the trash.
    TrashReport {
        /// Report.
        report: [u8; 16],
    },
    /// Restore a report.
    RestoreReport {
        /// Report.
        report: [u8; 16],
    },
    /// Erase a trashed report.
    PurgeReport {
        /// Report.
        report: [u8; 16],
    },
    /// Remove a report note.
    RemoveReportNote {
        /// Report.
        report: [u8; 16],
        /// Note.
        note: [u8; 16],
    },
    /// Save a search.
    SaveReportView {
        /// Name.
        name: String,
        /// Query.
        query: String,
    },
    /// Remove a search.
    DeleteReportView {
        /// View.
        view: [u8; 16],
    },
    /// Mark a selection.
    SetReportsSeen {
        /// Reports.
        reports: Vec<[u8; 16]>,
        /// Seen.
        seen: bool,
    },
    /// Issue a report token.
    CreateReportToken {
        /// Name.
        name: String,
        /// Scopes.
        scopes: super::ReportScopes,
        /// Days.
        days: u16,
    },
    /// Revoke a report token.
    RevokeReportToken {
        /// Token.
        token: [u8; 16],
    },
    /// Replace a player's display name.
    Rename {
        /// Account.
        account: [u8; 16],
        /// Name.
        name: String,
    },
    /// Suspend a player until the given UTC day or indefinitely.
    Suspend {
        /// Account.
        account: [u8; 16],
        /// Until.
        until: Option<String>,
        /// Reason.
        reason: String,
    },
    /// Lift a suspension.
    Reinstate {
        /// Account.
        account: [u8; 16],
    },
    /// Erase after typing the exact sign-in name.
    Erase {
        /// Account.
        account: [u8; 16],
        /// Confirmation.
        confirmation: String,
    },
    /// Publish a time-limited notice.
    Announce {
        /// Begins at.
        begins_at: i64,
        /// Ends at.
        ends_at: i64,
        /// Languages.
        languages: Vec<String>,
        /// Important.
        important: bool,
        /// Text.
        text: String,
    },
    /// Withdraw a notice.
    Recall {
        /// Announcement.
        announcement: [u8; 16],
    },
    /// Open a ranked season.
    BeginSeason {
        /// Name.
        name: String,
    },
    /// Close the named ranked season.
    EndSeason {
        /// Season.
        season: [u8; 16],
    },
    /// Withdraw a published challenge.
    WithdrawTask {
        /// Task.
        task: [u8; 16],
    },
}

/// How old the password sign-in of whoever makes a [`Change`] may be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignIn {
    /// As old as the session.
    Any,
    /// Less than 30 minutes.
    Young,
    /// Less than 30 minutes where this account is another administrator's, else [`Self::Any`].
    YoungAgainstAdministrator([u8; 16]),
}

fn line(text: &str, max: usize) -> bool {
    !text.is_empty() && text.trim() == text && crate::reports::shown(text, max, false)
}

impl Change {
    /// The sign-in it needs, as the same change does on the website
    /// ([`super::AdminRequest::fresh`]). What only stops something asks for nothing, unless
    /// it is done to another administrator. The permit and the store both ask here.
    #[must_use]
    pub const fn sign_in(&self) -> SignIn {
        match self {
            Self::ReportsBulk { bulk, .. } if matches!(**bulk, super::BulkAction::Purge) => {
                SignIn::Young
            }
            Self::Rename { .. }
            | Self::Suspend { .. }
            | Self::Reinstate { .. }
            | Self::Erase { .. }
            | Self::Announce { .. }
            | Self::Recall { .. }
            | Self::BeginSeason { .. }
            | Self::EndSeason { .. }
            | Self::WithdrawTask { .. }
            | Self::SetAdmin { .. }
            | Self::ResetLogin { .. }
            | Self::SetTag { .. }
            | Self::SetRankedVerification { .. }
            | Self::RevokeGatewayToken { .. }
            | Self::SetRegistration { .. }
            | Self::CreateAiPlayer { .. }
            | Self::SetAiPlayer { .. }
            | Self::RemoveAiPlayer { .. }
            | Self::Ai { .. }
            | Self::CreateAiRunnerToken { .. }
            | Self::SetAssistantSettings { .. }
            | Self::Telegram { .. }
            | Self::Picture { .. }
            | Self::PurgeReport { .. }
            | Self::CreateReportToken { .. }
            | Self::RevokeReportToken { .. }
            | Self::SetAiEnabled { enabled: true, .. }
            | Self::SetAiSettings { .. }
            | Self::SetGatewayApproval { .. }
            | Self::SetAiDailyGames { .. }
            | Self::LiftRankedBar { .. }
            | Self::StopRankedHosting { .. } => SignIn::Young,
            Self::SignOut { account } | Self::BarRanked { account, .. } => {
                SignIn::YoungAgainstAdministrator(*account)
            }
            Self::RevokeAiRunnerToken { .. }
            | Self::SetReport { .. }
            | Self::ReportsBulk { .. }
            | Self::TrashReport { .. }
            | Self::RestoreReport { .. }
            | Self::RemoveReportNote { .. }
            | Self::SaveReportView { .. }
            | Self::DeleteReportView { .. }
            | Self::SetReportsSeen { .. }
            | Self::SetAiEnabled { enabled: false, .. }
            | Self::StopAllAi {}
            | Self::SetReportStatus { .. }
            | Self::AddReportNote { .. } => SignIn::Any,
        }
    }

    /// Whether every value is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Rename { name, .. } => crate::profile::choosable(name),
            Self::Suspend { until, reason, .. } => {
                line(reason, 240)
                    && until.as_deref().is_none_or(|day| {
                        day == day.trim() && crate::profile::parse_iso_date(day).is_ok()
                    })
            }
            Self::Erase { confirmation, .. } => line(confirmation, 24),
            Self::Announce {
                begins_at,
                ends_at,
                languages,
                text,
                ..
            } => {
                *begins_at > 0
                    && ends_at > begins_at
                    && *ends_at <= 253_402_300_799
                    && (1..=11).contains(&languages.len())
                    && languages.iter().all(|l| crate::about::language(l))
                    && line(text, 500)
            }
            Self::BeginSeason { name } => line(name, 96) && name.len() <= 96,
            Self::SetTag { tag, .. } => crate::profile::valid_tag(*tag),
            Self::CreateAiPlayer { settings, tag } => {
                settings.valid() && tag.is_none_or(crate::profile::valid_tag)
            }
            Self::SetAiPlayer { settings, .. } => settings.valid(),
            Self::Ai { request } => request.changes() && request.valid(),
            Self::CreateAiRunnerToken {
                name,
                accounts,
                days,
            } => crate::ai_runner::validate_new(name, accounts, *days).is_ok(),
            Self::CreateReportToken { name, scopes, days } => {
                crate::report_tokens::validate_new(name, *scopes, *days).is_ok()
            }
            Self::SetAssistantSettings { settings, .. } => settings.check().is_ok(),
            Self::Telegram { settings } => !matches!(settings, super::telegram::Settings::Read),
            Self::Picture { request } => request.changes(),
            Self::SetReport { patch, .. } => patch.validate(false).is_ok(),
            Self::ReportsBulk { reports, bulk } => {
                (1..=crate::reports::MAX_BULK).contains(&reports.len())
                    && !matches!(&**bulk,super::BulkAction::Change{change} if change.validate(true).is_err())
            }
            Self::SetReportsSeen { reports, .. } => {
                (1..=crate::reports::MAX_BULK).contains(&reports.len())
            }
            Self::SaveReportView { name, query } => crate::reports::valid_view(name, query),

            Self::SetAiSettings { settings } => settings.valid(),
            Self::AddReportNote { text, .. } => {
                !text.trim().is_empty() && crate::reports::shown(text, MAX_NOTE, true)
            }
            Self::BarRanked { days, reason, .. } => {
                (1..=MAX_BAR_DAYS).contains(days) && valid_reason(reason)
            }
            Self::SetAiDailyGames { games, .. } => {
                games.is_none_or(|games| games <= super::MAX_DAILY_GAMES)
            }
            Self::Reinstate { .. }
            | Self::Recall { .. }
            | Self::EndSeason { .. }
            | Self::WithdrawTask { .. }
            | Self::SetAdmin { .. }
            | Self::ResetLogin { .. }
            | Self::SetRankedVerification { .. }
            | Self::RevokeGatewayToken { .. }
            | Self::SetRegistration { .. }
            | Self::RemoveAiPlayer { .. }
            | Self::RevokeAiRunnerToken { .. }
            | Self::TrashReport { .. }
            | Self::RestoreReport { .. }
            | Self::PurgeReport { .. }
            | Self::RemoveReportNote { .. }
            | Self::DeleteReportView { .. }
            | Self::RevokeReportToken { .. }
            | Self::SetAiEnabled { .. }
            | Self::StopAllAi {}
            | Self::SetReportStatus { .. }
            | Self::SetGatewayApproval { .. }
            | Self::SignOut { .. }
            | Self::LiftRankedBar { .. }
            | Self::StopRankedHosting { .. } => true,
        }
    }
}

impl Ask {
    /// Whether every value is in its bounds. What the store checks as well it still checks.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Ai { request } => !request.changes() && request.valid(),
            Self::AiDrafts { request } => request.valid(),
            Self::Picture { request } => !request.changes(),
            Self::ReportList {
                filter,
                offset,
                limit,
                ..
            } => {
                filter.validate().is_ok() && *offset <= MAX_OFFSET && (1..=MAX_PAGE).contains(limit)
            }
            Self::ReportFacets { filter }
            | Self::CrashGroups { filter }
            | Self::ReportNeighbours { filter, .. } => filter.validate().is_ok(),

            Self::Statistics { days } => PERIODS.contains(days) || TWICE.contains(days),
            Self::Registrations { days }
            | Self::Ladder { days }
            | Self::AiResults { days }
            | Self::Challenges { days }
            | Self::ChatHealth { days } => PERIODS.contains(days),
            Self::Games { filter, .. } => filter.valid(),
            Self::Seated { games } => (1..=MAX_SEATED).contains(&games.len()),
            Self::Accounts { query, .. } => query
                .as_deref()
                .is_none_or(|query| AccountQuery::parse_shown(query).is_ok()),
            Self::Reports {
                filter,
                limit,
                offset,
                ..
            } => {
                filter.validate().is_ok()
                    // The trash, an administrator's own marks, report tokens and who
                    // sent a report are the website's.
                    && !filter.trash
                    && !filter.unseen
                    && filter.token.is_none()
                    && filter.reporter.is_none()
                    && (1..=MAX_PAGE).contains(limit)
                    && *offset <= MAX_OFFSET
            }
            Self::Permit { change } | Self::Carry { change, .. } => change.valid(),
            Self::AccountAccess { .. }
            | Self::Heartbeats { .. }
            | Self::Attachment { .. }
            | Self::Announcements {}
            | Self::Service {}
            | Self::LegacyAccounts {}
            | Self::About { .. }
            | Self::People { .. }
            | Self::Gateway { .. }
            | Self::Registration {}
            | Self::AiRunnerTokens {}
            | Self::ReportTokens {}
            | Self::AssistantSettings {}
            | Self::Telegram {}
            | Self::ReportDetails { .. }
            | Self::ChatMedia {}
            | Self::ReportStats {}
            | Self::ReportAdmins {}
            | Self::ReportViews {}
            | Self::Overview {}
            | Self::Countries {}
            | Self::Seasons {}
            | Self::Account { .. }
            | Self::AccountGames { .. }
            | Self::AiPlayers {}
            | Self::AiSettings {}
            | Self::Report { .. }
            | Self::Gateways { .. }
            | Self::Audit { .. } => true,
        }
    }
}

/// How far down a list of reports a client looks.
pub const MAX_OFFSET: u32 = 100_000;

/// What Central answers an [`Ask`] with.
#[derive(Serialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    /// Counts.
    Overview {
        /// The counts.
        overview: Overview,
    },
    /// Statistics.
    Statistics {
        /// All of them; no account is in it.
        statistics: Box<Statistics>,
    },
    /// Countries, by month. A client shows [`super::countries::ATTRIBUTION`] beside them.
    Countries {
        /// The counts; one below [`super::countries::SHOWN_FROM`] is `null`.
        counts: Vec<CountryCount>,
    },
    /// The ladder.
    Ladder {
        /// Its sums; no account is in them.
        ladder: Box<Ladder>,
    },
    /// The AI players' results.
    AiResults {
        /// Each AI player, those with the most games first.
        players: Vec<AiResult>,
    },
    /// The tasks and the Tower.
    Challenges {
        /// Their sums; no account is in them.
        challenges: Box<Challenges>,
    },
    /// The chat's health.
    ChatHealth {
        /// Its sums; no account and no message is in them.
        chat: ChatHealth,
    },
    /// The seasons and the calendar.
    Seasons {
        /// Both.
        calendar: Box<Calendar>,
    },
    /// A page of ranked games.
    Games {
        /// Newest first.
        games: Vec<AdminGame>,
        /// Where the next page begins, none at the end.
        next: Option<[u8; 16]>,
    },
    /// Who sits in the games that were asked about.
    Seated {
        /// The latest first; one Central knows nothing of is not among them.
        games: Vec<SeatedGame>,
        /// Whether Central's operator lets no administrator see this: then there is
        /// none.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        switched_off: bool,
    },
    /// A page of accounts.
    Accounts {
        /// Newest first.
        accounts: Vec<Account>,
        /// Whether there are more.
        more: bool,
    },
    /// One account.
    Account {
        /// The account.
        account: Account,
        /// The gateways it registered.
        gateways: Vec<OwnedGateway>,
        /// Until when and why it is kept out of ranked matches; none when it is not.
        bar: Option<Bar>,
    },
    /// The AI players, oldest first.
    AiPlayers {
        /// The players.
        players: Vec<AiPlayer>,
        /// The most games a day one may be allowed.
        most_daily_games: u32,
    },
    /// The settings for all of them.
    AiSettings {
        /// The settings.
        settings: AiSettings,
        /// When they last changed, Unix seconds.
        changed_at: Option<i64>,
    },
    /// A page of bug reports.
    Reports {
        /// In the order asked for.
        reports: Vec<Report>,
        /// How many the filter finds.
        total: u64,
    },
    /// One bug report.
    Report {
        /// The report.
        report: Box<ReportPage>,
    },
    /// A page of gateways.
    Gateways {
        /// Newest first.
        gateways: Vec<Gateway>,
        /// Whether there are more.
        more: bool,
    },
    /// A page of the audit trail.
    Audit {
        /// Newest first.
        events: Vec<Event>,
        /// Whether there are more.
        more: bool,
    },
    /// The change may be made once with this.
    Permit {
        /// The permit.
        permit: Token,
        /// Seconds it lasts.
        seconds: u64,
    },
    /// The change needs a new password sign-in first; nothing was done.
    ProveAgain {},
    /// Done.
    Done {},
    /// Details of one account.
    About {
        /// Details.
        details: Box<crate::about::Details>,
    },
    /// Filtered accounts.
    People {
        /// People.
        people: Vec<crate::about::Person>,
        /// More.
        more: bool,
    },
    /// Counts below five have no number.
    Registrations {
        /// Groups.
        groups: Vec<crate::about::Group>,
    },
    /// One gateway.
    Gateway {
        /// Gateway.
        gateway: Box<Gateway>,
        /// Public site supplied by the gateway.
        website: String,
        /// Registered owner, absent on the official gateway.
        owner: Option<[u8; 16]>,
        /// Tokens that can still be used.
        live_tokens: u32,
        /// Whether the original credential pair is still active.
        credential_pair: bool,
        /// Tokens.
        tokens: Vec<super::TokenInfo>,
    },
    /// Open registration.
    Registration {
        /// Open.
        open: bool,
        /// Changed at.
        changed_at: Option<i64>,
    },
    /// One reset code.
    ResetCode {
        /// Code.
        code: super::ResetCode,
        /// Expires at.
        expires_at: i64,
    },
    /// Runner credentials without secrets.
    AiRunnerTokens {
        /// Tokens.
        tokens: Vec<super::AiRunnerTokenInfo>,
    },
    /// Report credentials without secrets.
    ReportTokens {
        /// Tokens.
        tokens: Vec<super::ReportTokenInfo>,
    },
    /// New report or runner credential, returned once.
    TokenCreated {
        /// Id.
        id: [u8; 16],
        /// Token.
        token: Token,
        /// Expires at.
        expires_at: i64,
    },
    /// Assistant configuration.
    AssistantSettings {
        /// Settings.
        settings: Box<super::AssistantSetup>,
        /// Key set.
        key_set: bool,
        /// Changed at.
        changed_at: Option<i64>,
        /// Usage.
        usage: Option<super::AssistantUsage>,
    },
    /// Personal notification settings.
    Telegram {
        /// State.
        state: Option<super::telegram::State>,
    },
    /// AI account created.
    AiPlayerCreated {
        /// Account.
        account: [u8; 16],
        /// Tag.
        tag: u32,
    },
    /// AI setup answer.
    Ai {
        /// Reply.
        reply: Box<super::ai::AiAdminAnswer>,
    },
    /// Drafts for review.
    AiDrafts {
        /// Reply.
        reply: Box<super::ai::draft::Reply>,
    },
    /// Reported profile pictures.
    PictureReports {
        /// Reports.
        reports: Vec<crate::picture::AdminPictureReport>,
        /// More.
        more: bool,
    },
    /// One picture and decisions.
    PictureCase {
        /// Account.
        account: crate::picture::Named,
        /// Picture.
        picture: Option<crate::picture::Picture>,
        /// Reports.
        reports: Vec<crate::picture::AdminPictureReport>,
        /// Notice.
        notice: Option<crate::picture::PictureNotice>,
        /// Block.
        block: Option<crate::picture::UploadBlock>,
    },
    /// Full report list.
    ReportList {
        /// Reports.
        reports: Vec<super::ReportSummary>,
        /// Total.
        total: u64,
    },
    /// Review one report.
    ReportDetails {
        /// Report.
        report: Box<super::ReportDetail>,
    },
    /// Facet counts.
    ReportFacets {
        /// Facets.
        facets: Box<super::ReportFacets>,
    },
    /// Neighbouring reports.
    Neighbours {
        /// Neighbours.
        neighbours: super::Neighbours,
    },
    /// Groups by crash.
    CrashGroups {
        /// Groups.
        groups: Vec<super::CrashGroup>,
    },
    /// Daily totals.
    ReportStats {
        /// Days.
        days: Vec<super::DayCount>,
    },
    /// Report assignees.
    ReportAdmins {
        /// Admins.
        admins: Vec<super::ReportAdmin>,
    },
    /// Personal searches.
    ReportViews {
        /// Views.
        views: Vec<super::SavedView>,
    },
    /// How many reports changed.
    Changed {
        /// Changed.
        changed: u32,
    },
    /// One account's access history.
    AccountAccess {
        /// Access.
        access: Box<Access>,
    },
    /// A page of heartbeat samples.
    Heartbeats {
        /// Samples.
        samples: Vec<Beat>,
        /// More.
        more: bool,
    },
    /// A bounded slice of the original compressed attachment.
    Attachment {
        /// Bytes.
        bytes: Vec<u8>,
        /// Total.
        total: u32,
    },
    /// Service announcements.
    Announcements {
        /// Items.
        items: Vec<Notice>,
    },
    /// Created notice or season.
    Created {
        /// Id.
        id: [u8; 16],
    },
    /// Version and operational counters.
    Service {
        /// Status.
        status: Box<Status>,
    },
    /// Transfer progress without snapshots or proofs.
    LegacyAccounts {
        /// When the store closes.
        deadline: Option<i64>,
        /// The remaining transfers.
        accounts: Vec<crate::legacy::LegacyAccount>,
    },
    /// Private file store counts.
    ChatMedia {
        /// No file or owner identifiers.
        totals: crate::chat_media::Totals,
    },
}

impl Answer {
    /// The response that carries it.
    ///
    /// # Errors
    /// `Unavailable` should it not be written as JSON.
    pub fn response(&self) -> Result<crate::wire::Response, crate::Error> {
        serde_json::to_value(self)
            .map(|answer| crate::wire::Response::AdminClient { answer })
            .map_err(|_| crate::Error::Unavailable)
    }
}

/// How many accounts and gateways there are.
#[derive(Debug, Serialize)]
pub struct Overview {
    /// Enrolled accounts.
    pub accounts: u64,
    /// Those of the last seven days.
    pub accounts_week: u64,
    /// Those that moved here from the first gateway.
    pub moved: u64,
    /// Gateways that wait for approval.
    pub gateways_pending: u64,
    /// Approved ones.
    pub gateways_approved: u64,
    /// Disabled ones.
    pub gateways_disabled: u64,
    /// Gateways seen in the last 90 seconds.
    pub gateways_online: u64,
}

/// One account.
#[derive(Debug, Serialize)]
pub struct Account {
    /// Its id.
    pub id: [u8; 16],
    /// Its display name; none before it chose one.
    pub display_name: Option<String>,
    /// Its tag.
    pub tag: Option<u32>,
    /// Whether it registered here or moved.
    pub source: AccountSource,
    /// How far its registration is.
    pub state: AccountState,
    /// Since when, Unix seconds.
    pub created_at: i64,
    /// Its last sign-in, Unix seconds.
    pub last_sign_in_at: Option<i64>,
    /// Until when it is kept out of ranked matches, Unix seconds; none when it is not.
    pub barred_until: Option<i64>,
}

/// One AI player.
#[derive(Debug, Serialize)]
pub struct AiPlayer {
    /// When it was created, in Unix seconds.
    pub set_at: i64,
    /// Its account.
    pub account: [u8; 16],
    /// Its name.
    pub display_name: Option<String>,
    /// Its tag.
    pub tag: Option<u32>,
    /// What plays it.
    pub kind: AiKind,
    /// The mind's key.
    pub profile: String,
    /// The mind as players read it.
    pub label: String,
    /// Whether it is switched on.
    pub enabled: bool,
    /// Games at once.
    pub max_games: u8,
    /// Games a day, none without a limit.
    pub daily_games: Option<u32>,
    /// Matches it plays now.
    pub live_matches: u32,
    /// Matches begun today.
    pub games_today: u32,
    /// Its ratings, by format.
    pub ratings: Vec<AiRating>,
    /// What is known about its runner.
    pub runner: Runner,
}

/// An AI player's rating in one format.
#[derive(Debug, Serialize)]
pub struct AiRating {
    /// The format.
    pub format: Format,
    /// The rating.
    pub elo: i32,
    /// Confirmed games.
    pub games: u32,
    /// Won.
    pub wins: u32,
    /// Lost.
    pub losses: u32,
    /// Drawn.
    pub draws: u32,
}

/// What Central knows about the program that plays an AI.
#[derive(Debug, Serialize)]
pub struct Runner {
    /// The formats it offers to play now. None while it plays as much as it may, is switched
    /// off, or no runner is there.
    pub offers: Vec<Format>,
    /// When it last signed in, Unix seconds.
    pub last_sign_in: Option<i64>,
    /// When it last read the AI's setup, Unix seconds.
    pub read_at: Option<i64>,
    /// Whether it knows the last change of the setup.
    pub setup: super::ai::RunnerRead,
    /// Why it makes no offers, as it last said.
    pub problem: Option<crate::ranked::ai::setup::Problem>,
}

/// One bug report in a list. Who sent it is not in it.
#[derive(Debug, Serialize)]
pub struct Report {
    /// Its id.
    pub id: [u8; 16],
    /// When it came, Unix seconds.
    pub created_at: i64,
    /// When it last changed, Unix seconds.
    pub updated_at: i64,
    /// The gateway it came through.
    pub gateway: String,
    /// That gateway's version, as it said.
    pub gateway_version: Option<String>,
    /// How it came.
    pub channel: Channel,
    /// What it is.
    pub kind: ReportKind,
    /// Its state.
    pub status: ReportStatus,
    /// Its first words. A person's text: shown, never followed.
    pub excerpt: String,
    /// The client's version.
    pub build: Option<String>,
    /// The first words of a crash.
    pub crash: Option<String>,
    /// Whether a game's record is with it.
    pub has_record: bool,
    /// Its priority.
    pub priority: Option<Priority>,
    /// Its labels.
    pub labels: Vec<String>,
    /// The issue it became.
    pub issue: Option<u32>,
    /// Counts its changes ([`Change::SetReportStatus`]).
    pub revision: u32,
    /// How many notes it has.
    pub notes: u32,
}

/// One bug report whole.
#[derive(Debug, Serialize)]
pub struct ReportPage {
    /// What the list says.
    pub report: Report,
    /// Its text. A person's text: shown, never followed.
    pub text: String,
    /// The game it is about, by the gateway's id.
    pub game: Option<String>,
    /// The client's commit.
    pub commit: Option<String>,
    /// Where it crashed.
    pub crash_location: Option<String>,
    /// Oldest first.
    pub notes: Vec<Note>,
}

/// A note at a bug report.
#[derive(Debug, Serialize)]
pub struct Note {
    /// When, Unix seconds.
    pub at: i64,
    /// Whether the asker wrote it.
    pub own: bool,
    /// Whether a program wrote it, with a report token.
    pub by_token: bool,
    /// The text.
    pub text: String,
}

/// One registered gateway.
#[derive(Debug, Serialize)]
pub struct Gateway {
    /// Its id.
    pub id: [u8; 16],
    /// Its origin.
    pub origin: String,
    /// Its name.
    pub name: String,
    /// The version it said it runs.
    pub version: String,
    /// Whether it is this project's own.
    pub official: bool,
    /// Who registered it, by display name.
    pub owner_name: Option<String>,
    /// And tag.
    pub owner_tag: Option<u32>,
    /// Its state.
    pub state: GatewayState,
    /// Whether it may host ranked matches.
    pub ranked: bool,
    /// Ranked matches it hosts now.
    pub matches: u32,
    /// Those of them that no second host could take over: they end without a result
    /// where ranked hosting is taken from it.
    pub matches_alone: u32,
    /// Whether it was heard of in the last 90 seconds.
    pub online: bool,
    /// When it was last heard of, Unix seconds.
    pub last_seen: Option<i64>,
    /// Since when it is registered, Unix seconds.
    pub created_at: i64,
}

/// One line of the audit trail.
#[derive(Debug, Serialize)]
pub struct Event {
    /// Its id.
    pub id: [u8; 16],
    /// When, Unix seconds.
    pub at: i64,
    /// What was done, a key such as `ai.enabled`.
    pub action: String,
    /// Who did it; none for the operator, a program, and an account that is gone.
    pub actor: Option<Who>,
    /// The account it concerns.
    pub account: Option<Who>,
    /// The name of the gateway it concerns.
    pub gateway: Option<String>,
}

/// An account in a line of the audit trail.
#[derive(Clone, Debug, Serialize)]
pub struct Who {
    /// Its id.
    pub id: [u8; 16],
    /// Its display name.
    pub display_name: Option<String>,
    /// Its tag.
    pub tag: Option<u32>,
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ask(..)")
    }
}

impl std::fmt::Debug for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Change(..)")
    }
}

impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Answer(..)")
    }
}

/// One account's access records.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    /// Username.
    pub username: String,
    /// Admin.
    pub admin: bool,
    /// Reset until.
    pub reset_until: Option<i64>,
    /// Recovery.
    pub recovery: bool,
    /// Devices.
    pub devices: Vec<Device>,
    /// Sessions.
    pub sessions: Vec<Login>,
    /// Chat devices.
    pub chat_devices: Vec<Device>,
    /// Terms.
    pub terms: Vec<Acceptance>,
    /// Suspension.
    pub suspension: Option<Suspension>,
}

/// A sign-in or chat device without key material.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    /// Chat device label.
    pub label: Option<String>,
    /// Id.
    pub id: [u8; 16],
    /// Platform.
    pub platform: Option<String>,
    /// Created at.
    pub created_at: i64,
    /// Last used at.
    pub last_used_at: Option<i64>,
}

/// One session, without a bearer or digest.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    /// Kind.
    pub kind: String,
    /// Created at.
    pub created_at: i64,
    /// Expires at.
    pub expires_at: i64,
    /// Proven at.
    pub proven_at: Option<i64>,
}

/// One terms version.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    /// Subject.
    pub subject: String,
    /// Version.
    pub version: String,
    /// Accepted at.
    pub accepted_at: i64,
}

/// A suspension visible after proving the password.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suspension {
    /// Reason.
    pub reason: String,
    /// Until.
    pub until: Option<String>,
}

/// A time-limited plain text announcement.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    /// Id.
    pub id: [u8; 16],
    /// Begins at.
    pub begins_at: i64,
    /// Ends at.
    pub ends_at: i64,
    /// Languages.
    pub languages: Vec<String>,
    /// Important.
    pub important: bool,
    /// Text.
    pub text: String,
}

/// One gateway heartbeat, time in microseconds for paging.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    /// At.
    pub at: i64,
    /// Version.
    pub version: String,
    /// Players.
    pub players: Option<i32>,
    /// Games.
    pub games: Option<i32>,
}

/// Service status with no credentials or paths.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    /// Last completed sweep, if recorded.
    pub last_sweep: Option<i64>,
    /// Backup completion is reported only when known.
    pub last_backup: Option<i64>,
    /// Mail handed to the mailer by UTC day and kind, accepted and refused.
    pub mail: Vec<(String, String, u64, u64)>,
    /// Daily assistant requests and accounts since service start.
    pub assistant: Vec<(String, u32, u32)>,
    /// Currently connected push sockets.
    pub push_connections: usize,
    /// Version.
    pub version: String,
    /// Started at.
    pub started_at: i64,
    /// Database bytes.
    pub database_bytes: i64,
    /// Largest.
    pub largest: Vec<(String, i64)>,
    /// Pool size.
    pub pool_size: u32,
    /// Pool idle.
    pub pool_idle: usize,
    /// Settings.
    pub settings: std::collections::BTreeMap<String, String>,
    /// Events.
    pub events: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [u8; 16] = [7; 16];

    fn round<T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) {
        let text = serde_json::to_string(value).unwrap();
        assert_eq!(&serde_json::from_str::<T>(&text).unwrap(), value, "{text}");
    }

    fn settings() -> AiSettings {
        AiSettings {
            fill_in: true,
            fill_in_after: 30,
            drain_minutes: 90,
            global_seats: 4,
            host_reserve: 2,
            carousel_games: 1,
            carousel_daily: 20,
        }
    }

    fn changes() -> Vec<Change> {
        vec![
            Change::SetAiEnabled {
                account: ID,
                enabled: true,
            },
            Change::SetAiEnabled {
                account: ID,
                enabled: false,
            },
            Change::SetAiSettings {
                settings: settings(),
            },
            Change::StopAllAi {},
            Change::SetReportStatus {
                report: ID,
                status: ReportStatus::Triaged,
                expected_revision: Some(3),
            },
            Change::AddReportNote {
                report: ID,
                text: "Seen twice.\nFixed in the next one.".into(),
            },
            Change::SetGatewayApproval {
                gateway: ID,
                enabled: false,
            },
            Change::SetAiDailyGames {
                account: ID,
                games: Some(12),
            },
            Change::StopRankedHosting { gateway: ID },
            Change::SignOut { account: ID },
            Change::BarRanked {
                account: ID,
                days: 7,
                reason: "Left four matches on purpose.".into(),
            },
            Change::LiftRankedBar { account: ID },
        ]
    }

    #[test]
    fn one_question_names_a_page_of_games_and_no_more() {
        for (games, valid) in [(0, false), (1, true), (MAX_SEATED, true)] {
            let games = vec![ID; games];
            assert_eq!(Ask::Seated { games }.valid(), valid);
        }
        let games = vec![ID; MAX_SEATED + 1];
        assert!(!Ask::Seated { games }.valid());
    }

    #[test]
    fn every_change_is_read_as_it_was_written_and_asks_as_the_website_does() {
        for change in changes() {
            assert!(change.valid(), "{change:?}");
            round(&change);
            let asked = serde_json::to_string(&Ask::Permit {
                change: change.clone(),
            })
            .unwrap();
            assert!(matches!(
                serde_json::from_str::<Ask>(&asked).unwrap(),
                Ask::Permit { change: read } if read == change
            ));
            // Three the website has no word for: ending and keeping out asks for a
            // password against an administrator alone, letting in again always.
            if let Some(needs) = match &change {
                Change::SignOut { .. } | Change::BarRanked { .. } => {
                    Some(SignIn::YoungAgainstAdministrator(ID))
                }
                Change::LiftRankedBar { .. } => Some(SignIn::Young),
                _ => None,
            } {
                assert_eq!(change.sign_in(), needs, "{change:?}");
                continue;
            }
            let website = match &change {
                Change::SetAiEnabled { account, enabled } => {
                    super::super::AdminRequest::SetAiEnabled {
                        account: *account,
                        enabled: *enabled,
                    }
                }
                Change::SetAiSettings { settings } => super::super::AdminRequest::SetAiSettings {
                    settings: *settings,
                },
                Change::StopAllAi {} => super::super::AdminRequest::StopAllAi,
                Change::SetReportStatus { report, status, .. } => {
                    super::super::AdminRequest::SetReport {
                        report: *report,
                        change: crate::reports::ReportChange {
                            status: Some(*status),
                            ..Default::default()
                        },
                        expected_revision: None,
                    }
                }
                Change::AddReportNote { report, text } => {
                    super::super::AdminRequest::AddReportNote {
                        report: *report,
                        text: text.clone(),
                    }
                }
                Change::SetGatewayApproval { gateway, enabled } => {
                    super::super::AdminRequest::SetGatewayApproval {
                        gateway: *gateway,
                        enabled: *enabled,
                    }
                }
                Change::StopRankedHosting { gateway } => {
                    super::super::AdminRequest::SetRankedVerification {
                        gateway: *gateway,
                        verified: false,
                    }
                }
                Change::SetAiDailyGames { account, games } => {
                    super::super::AdminRequest::SetAiPlayer {
                        account: *account,
                        settings: super::super::AiPlayerSettings {
                            display_name: "Quill".into(),
                            label: "Quill".into(),
                            kind: AiKind::House,
                            profile: "fair".into(),
                            max_games: 1,
                            daily_games: *games,
                        },
                    }
                }
                Change::SignOut { .. }
                | Change::BarRanked { .. }
                | Change::LiftRankedBar { .. } => unreachable!("no word on the website"),
                _ => panic!("unexpected fixture"),
            };
            assert!(website.changes());
            let needs = if website.fresh() {
                SignIn::Young
            } else {
                SignIn::Any
            };
            assert_eq!(change.sign_in(), needs, "{change:?}");
        }
    }

    #[test]
    fn a_change_out_of_bounds_is_none() {
        for text in ["", "  \n", "a\u{202e}b", &"x".repeat(MAX_NOTE + 1)] {
            let change = Change::AddReportNote {
                report: ID,
                text: text.into(),
            };
            assert!(!change.valid());
            assert!(!Ask::Permit { change }.valid());
        }
        let mut settings = settings();
        settings.fill_in_after = 601;
        assert!(!Change::SetAiSettings { settings }.valid());
        let bar = |days, reason: &str| {
            Change::BarRanked {
                account: ID,
                days,
                reason: reason.into(),
            }
            .valid()
        };
        assert!(bar(1, "Why") && bar(MAX_BAR_DAYS, "Why"));
        assert!(!bar(0, "Why") && !bar(MAX_BAR_DAYS + 1, "Why"));
        let long = "x".repeat(crate::ranked::bar::MAX_BAR_REASON + 1);
        for reason in ["", "  ", "two\nlines", "a\u{202e}b", &long] {
            assert!(!bar(7, reason), "{reason:?}");
        }
        let suspended = |reason: &str| {
            Change::Suspend {
                account: ID,
                until: None,
                reason: reason.into(),
            }
            .valid()
        };
        let announced = |text: &str| {
            Change::Announce {
                begins_at: 1,
                ends_at: 2,
                languages: vec!["de".into()],
                important: false,
                text: text.into(),
            }
            .valid()
        };
        let named = |name: &str| Change::BeginSeason { name: name.into() }.valid();
        assert!(suspended("Why") && announced("Why") && named("Why"));
        for text in ["", " a", "a\nb", "a\u{202e}b", "\u{2066}a", "a\u{2028}b"] {
            assert!(
                !suspended(text) && !announced(text) && !named(text),
                "{text:?}"
            );
        }
        let games = |games| Change::SetAiDailyGames { account: ID, games }.valid();
        assert!(games(None) && games(Some(0)) && games(Some(10_000)) && !games(Some(10_001)));
    }

    /// An administrator can request only the explicitly named operations.
    #[test]
    fn no_arbitrary_dispatch_or_unlisted_fields() {
        for word in ["admin", "forward", "sql", "secret", "admin_request"] {
            let ask = format!(r#"{{"ask":"{word}"}}"#);
            assert!(
                serde_json::from_str::<Ask>(&ask)
                    .unwrap_err()
                    .to_string()
                    .contains("unknown variant"),
                "{word}"
            );
            let change = format!(r#"{{"change":"{word}"}}"#);
            assert!(
                serde_json::from_str::<Change>(&change)
                    .unwrap_err()
                    .to_string()
                    .contains("unknown variant"),
                "{word}"
            );
        }
        // Nor for one more field of what there is.
        assert!(serde_json::from_str::<Ask>(r#"{"ask":"overview","admins":true}"#).is_err());
        assert!(serde_json::from_str::<Change>(r#"{"change":"stop_all_ai","for":1}"#).is_err());
    }

    #[test]
    fn a_client_reads_the_permit_and_nothing_else_as_one() {
        let json = |answer: Answer| {
            let crate::wire::Response::AdminClient { answer } = answer.response().unwrap() else {
                panic!("an administrator's answer");
            };
            answer
        };
        let token = Token::generate().unwrap();
        let digest = token.digest();
        let given = json(Answer::Permit {
            permit: token,
            seconds: PERMIT_SECONDS,
        });
        assert_eq!(permit(&given).unwrap().digest(), digest);
        assert!(!prove_again(&given));
        let again = json(Answer::ProveAgain {});
        assert!(permit(&again).is_none() && prove_again(&again));
        let done = json(Answer::Done {});
        assert!(permit(&done).is_none() && !prove_again(&done));
        assert_eq!(done, serde_json::json!({ "answer": "done" }));
    }

    #[test]
    fn a_question_stays_in_its_bounds() {
        let accounts = |query: &str| {
            Ask::Accounts {
                query: Some(query.into()),
                before: None,
            }
            .valid()
        };
        assert!(accounts("ace"));
        assert!(accounts("#00000A"));
        assert!(!accounts(""));
        assert!(!accounts("#0"));
        assert!(!accounts(&"a".repeat(super::super::MAX_QUERY + 1)));
        let taken = |ask: fn(u16) -> Ask| {
            (0..=u16::MAX)
                .filter(|days| ask(*days).valid())
                .collect::<Vec<_>>()
        };
        assert_eq!(taken(|days| Ask::Ladder { days }), PERIODS);
        assert_eq!(taken(|days| Ask::AiResults { days }), PERIODS);
        assert_eq!(taken(|days| Ask::Challenges { days }), PERIODS);
        assert_eq!(taken(|days| Ask::ChatHealth { days }), PERIODS);
        let doubled = [7, 14, 30, 60, 90, 180, 365];
        assert_eq!(taken(|days| Ask::Statistics { days }), doubled);
        for days in doubled {
            assert!(super::super::stats::valid_days(days), "the store takes it");
        }
        let reports = |filter: ReportFilter, offset, limit| {
            Ask::Reports {
                filter: Box::new(filter),
                sort: ReportSort::Received,
                descending: true,
                offset,
                limit,
            }
            .valid()
        };
        assert!(reports(ReportFilter::default(), 0, 50));
        assert!(!reports(ReportFilter::default(), 0, 0));
        assert!(!reports(ReportFilter::default(), 0, MAX_PAGE + 1));
        assert!(!reports(ReportFilter::default(), MAX_OFFSET + 1, 50));
        assert!(!reports(
            ReportFilter {
                unseen: true,
                ..Default::default()
            },
            0,
            50
        ));
        for filter in [
            ReportFilter {
                token: Some(ID),
                ..Default::default()
            },
            ReportFilter {
                reporter: Some("ab".into()),
                ..Default::default()
            },
            ReportFilter {
                trash: true,
                ..Default::default()
            },
        ] {
            assert!(!reports(filter, 0, 50));
        }
    }
}
