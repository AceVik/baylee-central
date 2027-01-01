//! Shared competitive ladder protocol. Only Central assigns matches and publishes scores.
use serde::{Deserialize, Serialize};

pub mod ai;
pub mod bar;
pub mod export;
mod pictures;
mod played;
mod proof;
pub mod replica;
mod watch;
pub use pictures::{BOARD_PICTURES, BoardPicture};
pub use played::{
    PLAYED_PAGE, PlayedMatch, PlayedOpponent, PublicPlayedMatch, PublicPlayedOpponent,
};
pub use proof::SeatProof;
pub use watch::{WatchRequest, WatchResponse};

/// Wire representation of a UUID.
pub type Id = [u8; 16];

/// Independent one-on-one ladders.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Format {
    /// Standard constructed.
    Standard,
    /// European Highlander.
    Highlander,
    /// Two-seat Commander.
    Commander,
}

impl Format {
    /// Formats in their lobby display order.
    pub const ALL: [Self; 3] = [Self::Standard, Self::Highlander, Self::Commander];

    /// Stable protocol, catalogue and storage key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Highlander => "highlander",
            Self::Commander => "commander",
        }
    }
}

impl std::str::FromStr for Format {
    type Err = crate::Error;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|format| format.as_str() == value)
            .ok_or(crate::Error::Rejected)
    }
}

/// Subject rated by a ladder.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Track {
    /// Player skill.
    Player,
    /// One player's deck version.
    Deck,
}

impl Track {
    /// Stable protocol and storage key.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::Deck => "deck",
        }
    }
}

/// Leagues in ascending order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum League {
    /// Still completing the ten placement games for this format and track.
    Unranked,
    /// Paper league.
    Paper,
    /// Wood league.
    Wood,
    /// Iron league.
    Iron,
    /// Bronze league.
    Bronze,
    /// Silver league.
    Silver,
    /// Gold league.
    Gold,
    /// Platinum league.
    Platinum,
    /// Diamond league.
    Diamond,
    /// Master league.
    Master,
    /// Grandmaster league.
    Grandmaster,
    /// Champion league.
    Champion,
}

impl League {
    /// Stable ladder order for placed ranks and their public storage indexes.
    pub const PLACED: [Self; 11] = [
        Self::Paper,
        Self::Wood,
        Self::Iron,
        Self::Bronze,
        Self::Silver,
        Self::Gold,
        Self::Platinum,
        Self::Diamond,
        Self::Master,
        Self::Grandmaster,
        Self::Champion,
    ];
}

/// Engine-confirmed result in assignment seat order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Outcome {
    /// Seat zero won.
    FirstWins,
    /// Seat one won.
    SecondWins,
    /// Neither seat won.
    Draw,
}

/// Season metadata.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Season {
    /// Season ID.
    pub id: Id,
    /// Public season name.
    pub name: String,
    /// Inclusive start, Unix seconds.
    pub starts: i64,
    /// Exclusive end, Unix seconds, when scheduled.
    pub ends: Option<i64>,
}

/// Published league, division and optional podium place.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rank {
    /// League title.
    pub league: League,
    /// Roman division, I = 1.
    pub division: Option<u8>,
    /// Published Champion place from 1 to 100.
    pub champion_place: Option<u8>,
}

/// Aggregate confirmed results across seasons.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// Completed games, including draws.
    pub games: u32,
    /// Victories.
    pub wins: u32,
    /// Defeats.
    pub losses: u32,
    /// Drawn games.
    pub draws: u32,
}

/// One format and track in a season.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Standing {
    /// Career total as of this season.
    pub career: Record,
    /// Placement progress, including inherited credit for decks and without
    /// their games that counted nothing, capped at ten.
    pub placement_games: u8,
    /// Competitive format.
    pub format: Format,
    /// Player or deck ladder.
    pub track: Track,
    /// Opaque public deck-version ID on the deck ladder.
    pub deck: Option<[u8; 32]>,
    /// Rating in Elo points.
    pub elo: i32,
    /// Number of games in the season.
    pub games: u32,
    /// Number of wins in the season.
    pub wins: u32,
    /// Number of losses in the season.
    pub losses: u32,
    /// Number of draws in the season.
    pub draws: u32,
    /// Published competitive rank.
    pub rank: Rank,
}

/// Public ladder entry.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Public account ID.
    pub account: Id,
    /// Public display name if set.
    pub name: Option<String>,
    /// Public discriminator if set.
    pub tag: Option<u32>,
    /// Standing within the selected ladder.
    pub standing: Standing,
    /// The AI badge of an AI account; protocol 3 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<ai::AiBadge>,
}

/// Exclusive keyset cursor, stable for ties in score.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    /// Rating in Elo points.
    pub elo: i32,
    /// Public account ID.
    pub account: Id,
    /// Opaque public deck-version ID on the deck ladder.
    pub deck: Option<[u8; 32]>,
}

/// Competitive distinction.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AwardKind {
    /// Highest league reached.
    Peak,
    /// Final standing of a completed season.
    SeasonFinish,
}

/// A distinction earned on a published ladder.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Award {
    /// Reason for the distinction.
    pub kind: AwardKind,
    /// Competitive format.
    pub format: Format,
    /// Player or deck ladder.
    pub track: Track,
    /// Season in which the rank was achieved.
    pub season: Id,
    /// Published competitive rank.
    pub rank: Rank,
}

/// Public identity used for profile lookup.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ProfileTarget {
    /// Stable public account ID.
    Account(Id),
    /// Full public handle including discriminator.
    Handle(String),
}

/// One distinct card in the combined deck and sideboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolEntry {
    /// Domain-separated card identity digest.
    pub card: [u8; 32],
    /// Combined number of copies.
    pub copies: u16,
}

/// Check the bounded canonical multiset shared by engine attestations and owner previews.
#[must_use]
pub fn valid_pool(entries: &[PoolEntry]) -> bool {
    !entries.is_empty()
        && entries.len() <= 250
        && entries.windows(2).all(|pair| pair[0].card < pair[1].card)
        && entries.iter().all(|row| row.copies > 0)
        && entries.iter().map(|row| u32::from(row.copies)).sum::<u32>() <= 250
}

/// Whether a deck projection restores play history or inherits a starting score.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PreviewSource {
    /// A deck of its own: this account has played nothing it could be an edit
    /// of in the selected format.
    New,
    /// This exact composition has never played; it is an edit of one that has.
    Inherited,
    /// Resume the exact composition's confirmed Elo and placement games.
    Recorded,
}

/// Private, read-only estimate for the selected pool as of one database snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckPreview {
    /// Competitive format.
    pub format: Format,
    /// Origin of this version's rating.
    pub source: PreviewSource,
    /// Current or inherited deck rating before any further result.
    pub elo: i32,
    /// Points deducted from the selected reference: for these edits, and for
    /// what earlier variants of the deck have lost and not won back.
    pub edit_loss: i32,
    /// Current published rank of this composition.
    pub rank: Rank,
    /// Confirmed placement progress, capped at ten.
    pub placement_games: u8,
    /// Unmatched copies between the proposed composition and the closest reference.
    pub changed_copies: u16,
    /// Number of copies in the larger pool for that comparison.
    pub compared_copies: u16,
}

/// One account's private seat assignment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    /// Central's match ID.
    pub match_id: Id,
    /// Verified destination gateway.
    pub host_id: Id,
    /// Canonical origin for the game connection.
    pub origin: String,
    /// Competitive format.
    pub format: Format,
    /// Public account ID.
    pub account: Id,
    /// Zero-based seat index.
    pub seat: u8,
    /// Commitment to the frozen playable deck.
    pub deck: [u8; 32],
    /// Bound game session after both seats have claimed.
    pub game: Option<Id>,
    /// The opponent's AI badge when the opponent is an AI; protocol 3 only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_ai: Option<ai::AiBadge>,
}

/// Private reservation available only to the selected game host.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostAssignment {
    /// Central's match ID.
    pub match_id: Id,
    /// Competitive format.
    pub format: Format,
    /// Distinct aliases for this host and match, in seat order.
    pub accounts: [Id; 2],
    /// Deck commitments in seat order.
    pub decks: [[u8; 32]; 2],
    /// Bound game session after both seats have claimed.
    pub game: Option<Id>,
}

/// Settlement of the played deck version, delivered with its owner's result.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckResult {
    /// Rank of this exact composition before play.
    pub before: Rank,
    /// Rank of this exact composition after play.
    pub after: Rank,
    /// New deck rating.
    pub elo: i32,
    /// Change due to this game.
    pub delta: i32,
    /// Deck placement progress including inherited credit, capped at ten.
    pub placement_games: u8,
}

/// Status of this account's most recent queue request.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum QueueState {
    /// No live entry.
    Idle,
    /// Awaiting an eligible opponent and available host.
    Waiting {
        /// Stable queue request ID, reused on retries.
        key: Id,
        /// Competitive format.
        format: Format,
        /// Admission time, Unix seconds.
        queued_at: i64,
        /// The earliest Unix second an AI opponent may be seated, while the
        /// search accepts one and one is available; protocol 3 only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ai_fill_in_at: Option<i64>,
    },
    /// A verified host reserved both seats.
    Assigned {
        /// Stable queue request ID, reused on retries.
        key: Id,
        /// Only this account's seat.
        assignment: Assignment,
    },
    /// Terminal player receipt for the completed match.
    Finished {
        /// Settlement for this account's deck in the same transaction.
        deck: DeckResult,
        /// Stable queue request ID, reused on retries.
        key: Id,
        /// Central's match ID.
        match_id: Id,
        /// Competitive format.
        format: Format,
        /// Engine result.
        outcome: Outcome,
        /// This player's seat.
        seat: u8,
        /// Rating in Elo points.
        elo: i32,
        /// Change in player Elo.
        delta: i32,
        /// Rank before this result.
        before: Rank,
        /// Rank after this result.
        after: Rank,
        /// The opponent's AI badge when the opponent was an AI; protocol 3 only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opponent_ai: Option<ai::AiBadge>,
    },
}

/// Public directory reads and authenticated queue operations.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Authenticated, negotiated seat operations for independently verified play.
    Replicate {
        /// Session-owned operation.
        request: replica::SeatRequest,
    },
    /// Read the authenticated account's own standings, including zero-game placements.
    OwnProfile {
        /// Selected season. None selects the current season.
        season: Option<Id>,
    },
    /// Estimate the owner's explicitly selected competitive deck without registering it.
    PreviewDeck {
        /// Competitive format the list is intended for.
        format: Format,
        /// Sorted combined rules-identity commitments and copy counts.
        pool: Vec<PoolEntry>,
    },
    /// Enter one global format queue.
    Join {
        /// Stable queue request ID, reused on retries.
        key: Id,
        /// Competitive format.
        format: Format,
        /// Commitment to the frozen playable deck.
        deck: [u8; 32],
    },
    /// Cancel the identified queue request.
    Cancel {
        /// Stable queue request ID, reused on retries.
        key: Id,
    },
    /// Poll this account's queue and result.
    Status,
    /// Whether an administrator keeps this account out of ranked play, on its own
    /// session: what a refused [`Request::Join`] is followed by. A Central from
    /// before it answers `Rejected`.
    Barred,
    /// Read one division of the public ladder.
    Board {
        /// Selected season. None selects the current season.
        season: Option<Id>,
        /// Competitive format.
        format: Format,
        /// Player or deck ladder.
        track: Track,
        /// Selected league.
        league: League,
        /// Selected division or the entire league.
        division: Option<u8>,
        /// Exclusive continuation.
        after: Option<Cursor>,
        /// People, AI players or both; protocol 3, absent is everyone.
        #[serde(default, skip_serializing_if = "ai::BoardPlayers::is_everyone")]
        players: ai::BoardPlayers,
    },
    /// Read a public competitive profile.
    Profile {
        /// Public identity.
        target: ProfileTarget,
        /// Selected season. None selects the current season.
        season: Option<Id>,
    },
    /// List seasons newest first.
    Seasons {
        /// Exclusive continuation.
        before: Option<Id>,
    },
    /// The profile pictures of the players on one page of a board, asked
    /// once for the whole page. Its own request rather than a field of
    /// [`Row`]: a client built before it never meets it.
    BoardPictures {
        /// The rows' [`Row::account`], at most [`BOARD_PICTURES`].
        accounts: Vec<Id>,
    },
    /// Page through the authenticated account's own ranked data, for its
    /// download; on either listener, without the terms.
    Export {
        /// Dataset.
        table: export::Table,
        /// Exclusive key returned by the previous page.
        after: Option<export::Key>,
    },
    /// An AI runner's operations, on the native session of an AI account.
    Ai {
        /// The operation.
        request: ai::Request,
    },
    /// Whether another client of this account has its one place in the queue
    /// or the match (`docs/gateways/ranked.md` §"One place, two clients"). Asked after a
    /// `Conflict` on [`Request::Join`]. A question of its own: a client built
    /// before it sees [`QueueState::Idle`] and the `Conflict` as before.
    Elsewhere,
}

/// A client a person plays ranked with.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Client {
    /// The installed one.
    Installed,
    /// Baylee's own page in a browser.
    Page,
}

/// The account's place, held by its other client.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elsewhere {
    /// The client that queued first.
    pub client: Client,
    /// What it queued for.
    pub format: Format,
    /// Whether it has a match already.
    pub assigned: bool,
}

/// Ranked reply. Public views never contain queue or game credentials.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    /// Private seat routing and durable input receipts.
    Replica {
        /// Contains only data available to this participant.
        response: replica::SeatResponse,
    },
    /// Private valuation of the selected deck.
    DeckPreview {
        /// The result of the owner's read-only comparison.
        preview: DeckPreview,
    },
    /// Private queue or receipt.
    Queue {
        /// Current status.
        state: QueueState,
    },
    /// Whether this account is kept out ([`Request::Barred`]).
    Barred {
        /// Until when and why; none when it is not.
        bar: Option<bar::Bar>,
    },
    /// One bounded page.
    Board {
        /// Resolved season.
        season: Season,
        /// Ladder rows.
        entries: Vec<Row>,
        /// Exclusive continuation.
        next: Option<Cursor>,
    },
    /// Public seasonal profile.
    Profile {
        /// Resolved season.
        season: Season,
        /// Public account ID.
        account: Id,
        /// Public display name if set.
        name: Option<String>,
        /// Public discriminator if set.
        tag: Option<u32>,
        /// Competitive standings.
        formats: Vec<Standing>,
        /// Earned distinctions.
        awards: Vec<Award>,
        /// The AI badge of an AI account; protocol 3 only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ai: Option<ai::AiBadge>,
    },
    /// Page of season metadata.
    Seasons {
        /// Seasons newest first.
        items: Vec<Season>,
        /// Exclusive continuation.
        next: Option<Id>,
    },
    /// The pictures of a page ([`Request::BoardPictures`]).
    BoardPictures {
        /// In the order asked, each account at most once. An account that
        /// is unknown, on no board, without a public profile or without a
        /// picture is absent alike.
        pictures: Vec<BoardPicture>,
    },
    /// At most [`export::Table::page_size`] of the account's own rows.
    Export {
        /// Ascending by key.
        entries: Vec<export::Entry>,
        /// Next exclusive key; none after the last page.
        after: Option<export::Key>,
    },
    /// An AI runner's answer.
    Ai {
        /// The answer.
        response: ai::Response,
    },
    /// Who else has this account's place ([`Request::Elsewhere`]).
    Elsewhere {
        /// None when no other client has it: this one may join.
        held: Option<Elsewhere>,
    },
}

impl QueueState {
    /// Leave out what a client of protocol 2 cannot read.
    pub fn omit_ai(&mut self) {
        match self {
            Self::Idle => {}
            Self::Waiting { ai_fill_in_at, .. } => *ai_fill_in_at = None,
            Self::Assigned { assignment, .. } => assignment.opponent_ai = None,
            Self::Finished { opponent_ai, .. } => *opponent_ai = None,
        }
    }
}

impl Response {
    /// Leave out what a client of protocol 2 cannot read. Every answer is
    /// named, so a new one does not compile until it is decided here.
    pub fn omit_ai(&mut self) {
        match self {
            Self::Replica { response } => response.omit_ai(),
            Self::Queue { state } => state.omit_ai(),
            Self::Board { entries, .. } => entries.iter_mut().for_each(|row| row.ai = None),
            Self::Profile { ai, .. } => *ai = None,
            // Nothing protocol 3 added is in the first five. The runner's
            // answers came with protocol 3 (its work and the carousel's seat
            // carry the opponent's badge): only a runner asks for them, and
            // it reads them whole.
            Self::DeckPreview { .. }
            | Self::Barred { .. }
            | Self::Seasons { .. }
            | Self::BoardPictures { .. }
            | Self::Export { .. }
            | Self::Elsewhere { .. }
            | Self::Ai { .. } => {}
        }
    }
}

/// Restricted operations for a verified host credential.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HostRequest {
    /// Fenced service operations from a verified compatible gateway.
    Replicate {
        /// Operation on this host's own assignment.
        request: replica::HostRequest,
    },
    /// Renew short-lived availability.
    Ready {
        /// Total ranked game slots, including occupied ones.
        capacity: u8,
    },
    /// Confirm a locally authenticated seat and its deck.
    Claim {
        /// Central's match ID.
        match_id: Id,
        /// This match host's seat alias from the player's signed ranked admission.
        account: Id,
        /// The scoped SID actually presented to this gateway, checked online.
        proof: SeatProof,
        /// Commitment to the frozen playable deck.
        deck: [u8; 32],
    },
    /// Bind both legal decks and one engine session.
    Start {
        /// Central's match ID.
        match_id: Id,
        /// UUID of the host's engine session.
        game: Id,
        /// Sorted combined pools in seat order.
        pools: [Vec<PoolEntry>; 2],
    },
    /// Deliver one authoritative terminal result.
    Finish {
        /// Central's match ID.
        match_id: Id,
        /// UUID of the host's engine session.
        game: Id,
        /// Engine result.
        outcome: Outcome,
    },
    /// Release an unplayable reservation.
    Void {
        /// Central's match ID.
        match_id: Id,
    },
    /// Ask which seats of a live, consented match AI accounts hold, so a
    /// person facing one plays without a decision clock (owner,
    /// 2026-12-02). Its own request rather than a field of the
    /// assignment: a host built before it never asks and never meets it,
    /// and a Central built before it refuses it, which the host reads as no
    /// AI seat. Read-only; an AI's badge is public, so it tells the host
    /// nothing a player would not see.
    AiSeats {
        /// Central's match ID.
        match_id: Id,
    },
    /// Ask which finished matches of this host the person of a presented
    /// session played, so they find them in the host's replay list. Only
    /// the official gateway is answered. A session that ended, or that is
    /// no home session at this gateway, has played nothing here. Its own
    /// request, as [`Self::AiSeats`] is, for the same reason. Read-only.
    Played {
        /// The home session the person presented to this gateway, which
        /// Central looks up itself: the host names no account.
        proof: SeatProof,
        /// Only games older than this one; absent for the newest.
        before: Option<Id>,
    },
    /// Finished games this official gateway ran for a public profile.
    /// Private, unknown and unplayed handles all have an empty page.
    PublicPlayed {
        /// Canonical public `Name#tag`.
        handle: String,
        /// Only games older than this one, absent for the newest.
        before: Option<Id>,
    },
}

/// Private host acknowledgement.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HostResponse {
    /// Host-only journal or service acknowledgement.
    Replica {
        /// Only available on the service-authenticated exchange.
        response: replica::HostResponse,
    },
    /// Availability renewed.
    Ready,
    /// Authorized reservation.
    Assignment {
        /// Both authenticated seats on this host.
        assignment: HostAssignment,
    },
    /// Operation completed, including an identical retry.
    Done,
    /// The seats an AI account holds ([`HostRequest::AiSeats`]).
    AiSeats {
        /// One bit per seat, bit 0 for seat 0, as `ai_matches.ai_seats`
        /// counts them; zero between two people.
        seats: u8,
    },
    /// The person's finished matches here ([`HostRequest::Played`]).
    Played {
        /// At most [`PLAYED_PAGE`], the newest game first.
        matches: Vec<PlayedMatch>,
        /// Whether older ones follow; they are asked for with the last
        /// game of this answer.
        more: bool,
    },
    /// A public player's games here ([`HostRequest::PublicPlayed`]).
    PublicPlayed {
        /// At most [`PLAYED_PAGE`], newest game first.
        matches: Vec<PublicPlayedMatch>,
        /// Ask again with the last game for the older matches.
        more: bool,
    },
}

impl Request {
    /// Whether the request may be answered without an account session.
    #[must_use]
    pub const fn is_public(&self) -> bool {
        matches!(
            self,
            Self::Board { .. }
                | Self::Profile { .. }
                | Self::Seasons { .. }
                | Self::BoardPictures { .. }
        )
    }
}

/// Ordering key for comparing two competitive ranks (higher key is better).
#[must_use]
pub const fn rank_key(
    rank: Rank,
) -> (
    League,
    std::cmp::Reverse<Option<u8>>,
    bool,
    std::cmp::Reverse<Option<u8>>,
) {
    (
        rank.league,
        std::cmp::Reverse(rank.division),
        rank.champion_place.is_some(),
        std::cmp::Reverse(rank.champion_place),
    )
}

/// Highest current-season `Track::Player` standing with played games, matching
/// the Baylee client's portrait frame ranking (`ranked_profile/model.rs`).
#[must_use]
pub fn best_player_rank(standings: &[Standing]) -> Option<Rank> {
    standings
        .iter()
        .filter(|standing| standing.track == Track::Player && standing.career.games > 0)
        .max_by_key(|standing| (rank_key(standing.rank), standing.elo))
        .map(|standing| standing.rank)
}

#[cfg(test)]
mod ai_seat_tests {
    use super::{HostRequest, HostResponse};

    /// The question and its answer are variants of their own, so no
    /// assignment and no older request changes its bytes.
    #[test]
    fn the_ai_seats_question_and_answer_round_trip() {
        let ask = HostRequest::AiSeats { match_id: [1; 16] };
        let bytes = crate::encode(&ask).unwrap();
        assert!(bytes.starts_with(b"{\"ai_seats\":{\"match_id\":"));
        assert_eq!(crate::decode::<HostRequest>(&bytes).unwrap(), ask);
        let answer = HostResponse::AiSeats { seats: 2 };
        let bytes = crate::encode(&answer).unwrap();
        assert_eq!(bytes, b"{\"ai_seats\":{\"seats\":2}}");
        assert_eq!(crate::decode::<HostResponse>(&bytes).unwrap(), answer);
    }
}
