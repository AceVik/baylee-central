use super::Place;
use central_api::{Error, Token, wire::Request};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

/// Requests a second without a session, all clients together: discovery,
/// sign-in, registration and the other public operations.
pub(super) const GLOBAL_PER_SECOND: u32 = 32;
/// Such requests a second beside those, for places that asked little in
/// their minute ([`LIGHT_PER_MINUTE`]), all of them together. Drawn on only
/// when the second everyone shares is spent, so a household still signs in
/// while a few addresses keep up their share. Beside the 32 and not out of
/// them: whatever was served without these is served with them.
pub(super) const RESERVE_PER_SECOND: u32 = 8;
/// Requests in its minute below which a place has asked little: six
/// sign-ins of five requests each. So it is also the most one place draws
/// of the spare requests in a minute, and spending them all takes sixteen
/// places that each ask this much and no more. An IPv6 place is counted
/// here by the /48 around it ([`block`]).
pub(super) const LIGHT_PER_MINUTE: u32 = 30;

/// The place whose requests say how little `place` asked: an IPv4 address
/// itself, and for an IPv6 /64 the /48 around it, written as the place of
/// that block's first /64. A subscriber often holds a /56 or a /48, so
/// hundreds of places; counted one by one, a single subscriber would draw
/// all the spare requests there are. The guesses at passwords count the
/// same block (`guesses.rs`).
fn block(place: Place) -> Place {
    match place {
        Place::V4(_) => place,
        Place::V6(mut prefix) => {
            prefix[6] = 0;
            prefix[7] = 0;
            Place::V6(prefix)
        }
    }
}
/// The most requests a second without a session, both together. Every
/// table sized by what such requests can start is sized by this.
pub(super) const PUBLIC_PER_SECOND: u32 = GLOBAL_PER_SECOND + RESERVE_PER_SECOND;
/// How long an unfinished OPAQUE sign-in, password change or deletion waits
/// for its second message.
pub(super) const PENDING_SECONDS: u64 = 60;
/// Unfinished OPAQUE exchanges held at once. More than the public budget can
/// start within their lifetime ([`PUBLIC_PER_SECOND`] × [`PENDING_SECONDS`] =
/// 2,400), so no sequence of public requests fills the table before it spends
/// the budget everyone shares; a password change or deletion besides needs a
/// signed-in account and its eight units a minute. Each entry is an OPAQUE
/// server state and a credential record, about a kilobyte: a few megabytes
/// at most.
pub(super) const PENDING: usize = 4096;
const _: () = assert!(PENDING as u64 > PUBLIC_PER_SECOND as u64 * PENDING_SECONDS);

/// Central tokens verified a second: above the control and data budgets together, so that
/// no honest load meets it. A token Central issued or verified before is not verified again
/// (`verified.rs`), so what reaches this is a session's first request after a restart, and
/// whatever nobody issued.
pub(super) const SIGNATURES_PER_SECOND: u32 = 1024;
/// Such checks a second for one place, of those all share: a quarter, so that one address,
/// or one IPv6 /48 ([`block`]), never spends what the others' first requests need. Four
/// places together still can; the sessions whose token is remembered then go on unchecked.
pub(super) const PLACE_SIGNATURES_PER_SECOND: u32 = SIGNATURES_PER_SECOND / 4;
/// Places one second's signature checks remember. Never full of live seconds: a place is
/// counted only once the shared window took its check, at most 1,024 a second.
const SIGNERS: usize = 4_096;
const _: () = assert!(SIGNERS > 2 * SIGNATURES_PER_SECOND as usize);
const _: () = assert!(PLACE_SIGNATURES_PER_SECOND < SIGNATURES_PER_SECOND / 2);
/// Tokens a minute one place may have remembered once they verified (`verified.rs`): the
/// sessions of a household or an office after a restart, a few a minute each. Only a token
/// whose session is vouched for is remembered at all ([`Limits::may_remember`]), so what
/// turns the table over is sign-ins, and this bounds how fast one place re-enters the
/// tokens of sessions it signed in before.
pub(super) const PLACE_REMEMBERED_PER_MINUTE: u32 = 60;
/// Reads of the key set a second. Each gateway reads it about every five minutes.
pub(super) const JWKS_PER_SECOND: u32 = 256;
/// Legacy sign-ins a minute, all names together: the store holds a handful
/// of accounts, and each sign-in is one Argon2 derivation.
pub(super) const LEGACY_PER_MINUTE: u32 = 30;
/// Legacy sign-ins a minute for one name, as typed and lowercased; the
/// store's lockout counts the failures that pass this.
pub(super) const LEGACY_PER_NAME: u32 = 5;

/// Requests a minute from one place that draw on [`GLOBAL_PER_SECOND`]: a
/// little under a third of that minute's 1,920, so one address alone never
/// spends everyone's sign-ins, and far more than a house or an office
/// needs (a sign-in is three to five such requests).
pub(super) const PLACE_PER_MINUTE: u32 = 600;
/// A client's pairing requests a minute from one place: a pairing polls
/// once a second, so four at once, of the 64 a second all places share.
pub(super) const PLACE_PAIRING_PER_MINUTE: u32 = 240;
/// Places one such budget remembers. Never full of live minutes: fewer
/// requests pass the shared windows between two sweeps and the minute
/// before them (at most 64 a second) than it holds.
pub(super) const PLACES: usize = 8_192;
const _: () = assert!(PLACES > 2 * 60 * 64 && PUBLIC_PER_SECOND <= 64);
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3_600);
/// AI accounts whose runner exchanges in their hour are remembered: as many
/// as the tokens live at once and those made in a day can list, since only
/// an exchange the store answered is counted.
const RUNNERS: usize = 1_024;
const _: () = assert!(
    RUNNERS
        >= (central_api::ai_runner::LIVE_TOKENS + central_api::ai_runner::TOKENS_PER_DAY)
            * central_api::ai_runner::MAX_ACCOUNTS
);

/// Requests a second that come with a bearer no answer has vouched for
/// ([`Proven`]), all of them together: a made-up token, or a session's
/// first request after a restart or a long pause. Their own window, so
/// they spend neither what sessions share nor what everyone signs in with.
pub(super) const UNPROVEN_PER_SECOND: u32 = 64;
const _: () = assert!(PLACES > 2 * 60 * UNPROVEN_PER_SECOND as usize);
/// Such requests a minute from one place: as many as a place may draw of
/// the sign-ins' budget ([`PLACE_PER_MINUTE`]). A session needs one, since
/// its first answer vouches for it.
pub(super) const PLACE_UNPROVEN_PER_MINUTE: u32 = 600;
/// How long an answer vouches for a bearer: a session's 30 minutes between
/// two renewals. Every further answer that vouches starts it again.
pub(super) const PROVEN_SECONDS: u64 = 1_800;
/// Bearers vouched for at once; one more takes the place of the one whose
/// last such answer is the oldest. About a megabyte.
pub(super) const PROVEN: usize = 16_384;
/// Refusals in a row after which a bearer is no longer vouched for: a
/// session that ended, or was replaced, stops counting as one after this
/// many requests.
pub(super) const REFUSALS: u8 = 4;
/// Control and data requests a second all vouched-for bearers share.
const SHARED_CONTROL: u32 = 512;
const SHARED_DATA: u32 = 256;
/// Control and data requests a second for one bearer, of what they share.
const BEARER_CONTROL: u32 = 128;
const BEARER_DATA: u32 = 64;
/// Control and data requests a second for the bearers of one place
/// together, of what all share: half of each window, so one address alone
/// never spends what every session shares, however many bearers it holds.
/// Half and not a quarter: two that are counted apart at one address each
/// keep their whole own budget (two sessions there, or two accounts'
/// gateways; one account's credentials and tokens are counted as one),
/// and a household's clients ask a small part of it.
const PLACE_CONTROL: u32 = SHARED_CONTROL / 2;
const PLACE_DATA: u32 = SHARED_DATA / 2;
const _: () = assert!(PLACE_CONTROL >= 2 * BEARER_CONTROL && PLACE_DATA >= 2 * BEARER_DATA);
/// Visits and recording lookups together get a quarter of a gateway's
/// data requests so the host can still run and settle its matches.
const BEARER_VIEWING: u32 = BEARER_DATA / 4;
const _: () = assert!(PLACE_CONTROL < SHARED_CONTROL && PLACE_DATA < SHARED_DATA);
/// What gateways ask for the browsers signed in there (`web_play.rs`), a second: codes
/// redeemed, play sessions renewed, and ends, among them the made-up ones a gateway sends
/// to learn whether this Central serves the sign-in. Each kind is counted by itself, and
/// apart from what sessions and gateways ask otherwise: a crowd at a gateway's door,
/// posting made-up codes, holds up neither the renewals of the people who play there nor
/// its heartbeat.
///
/// Only an approved gateway's credential draws on these, as the store said when it last
/// looked ([`Limits::plays`]). Everybody else is turned away before: a session's capability
/// at once, whatever nobody vouched for out of the strangers' second.
///
/// The official gateway has its own budget beside what the others share, so nothing they
/// ask holds it up. A player renews every ten minutes, so 64 a second are 38,000 people at
/// one gateway.
#[derive(Clone, Copy)]
struct PlayBudget {
    /// One account's gateways together; the official gateway.
    own: u32,
    /// The gateways at one address together: half of what all share, so two that are
    /// counted apart there each keep their whole own.
    place: u32,
    /// Every registered gateway together.
    shared: u32,
}
const PLAY_REDEEMS: PlayBudget = PlayBudget {
    own: 16,
    place: 32,
    shared: 64,
};
const PLAY_REFRESHES: PlayBudget = PlayBudget {
    own: 64,
    place: 128,
    shared: 256,
};
const PLAY_ENDS: PlayBudget = PLAY_REDEEMS;
/// Windows of those held at once, by gateway and by address: more than can be opened in the
/// two seconds before one is forgotten, since each is opened by a request that was served.
const PLAYS: usize = 1_024;
const _: () = {
    let (a, b, c) = (PLAY_REDEEMS, PLAY_REFRESHES, PLAY_ENDS);
    assert!(PLAYS > 2 * (a.shared + b.shared + c.shared + a.own + b.own + c.own) as usize);
    assert!(a.place >= 2 * a.own && b.place >= 2 * b.own && c.place >= 2 * c.own);
    assert!(a.place < a.shared && b.place < b.shared && c.place < c.shared);
};
/// Bearers' own windows held at once: more than can be opened in the
/// second they live, since each is opened by a request that was served.
const PEERS: usize = 1_024;
/// Places' windows of the shared budgets held at once. Never full: a
/// window is opened by a request that was served and forgotten a second
/// later, and fewer are served in two seconds than this holds.
const SHARING: usize = 2_048;
const _: () = assert!(SHARING > 2 * (SHARED_CONTROL + SHARED_DATA) as usize);

/// What a gateway asks of a browser's sign-in there, each counted by itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Play {
    Redeem,
    Refresh,
    End,
}

impl Play {
    const fn budget(self) -> PlayBudget {
        match self {
            Self::Redeem => PLAY_REDEEMS,
            Self::Refresh => PLAY_REFRESHES,
            Self::End => PLAY_ENDS,
        }
    }
}

/// How a request is counted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A client's pairing: no session, a window of its own.
    Pairing,
    /// A gateway's request for a browser signed in there, in its own windows.
    Play(Play),
    /// Served without a session, whatever token comes along. (On the
    /// native listener a bare credential that comes along is refused before
    /// these budgets, though after the address's own, `Budgets::charge`:
    /// `credential_operation` keeps it to a gateway's own operations, and
    /// none of these is one.)
    Public,
    /// A session's or a gateway credential's: status, renewal, a token
    /// for a gateway and a gateway's catch-up on revocations.
    Control,
    /// A session's or a gateway credential's: everything else.
    Data,
}

fn class(request: &Request) -> Class {
    if matches!(request, Request::Ranked { request } if request.is_public()) {
        return Class::Public;
    }
    // A client's claim, polls and redeem carry no session; their own
    // window keeps a few pairings' polling from spending the sign-ins'. The
    // page's redeem is the same step of the same kind.
    if matches!(
        request,
        Request::PairClaim { .. }
            | Request::PairPoll { .. }
            | Request::PairRedeem { .. }
            | Request::PageRedeem { .. }
    ) {
        return Class::Pairing;
    }
    match request {
        Request::WebPlayRedeem { .. } => return Class::Play(Play::Redeem),
        Request::WebPlayRefresh { .. } => return Class::Play(Play::Refresh),
        Request::WebPlayEnd { .. } => return Class::Play(Play::End),
        _ => {}
    }
    if matches!(
        request,
        Request::Discover { .. }
            | Request::LoginStart { .. }
            | Request::LoginFinish { .. }
            // A device's sign-in is one, and the table of its nonces is sized
            // by this budget (`device::NONCES`).
            | Request::DeviceChallenge { .. }
            | Request::DeviceLogin { .. }
            // A runner's exchange comes without a bearer, as a sign-in;
            // its account's own budget is `runner_fits`.
            | Request::AiRunnerSession { .. }
            // Named, not left to the rule for requests without a
            // session: the table of challenges is sized by this budget
            // (`challenge::HELD`), whatever token comes with the request.
            | Request::RegisterChallenge
            | Request::RegisterChallengeFor { .. }
            | Request::RegisterInviteChallenge { .. }
            | Request::Register { .. } | Request::RegisterAbout { .. } | Request::AboutOffered {} | Request::Announcements {}
            | Request::FriendInviteInfo { .. }
            | Request::EnrollmentStart { .. }
            | Request::EnrollmentFinish { .. }
            | Request::GatewayDirectory { .. }
            | Request::PublicFigures { .. }
            | Request::PublicPopulation {}
            | Request::PublicFunding {}
            | Request::PublicProfile { .. }
            | Request::PlayerAwards { .. }
            | Request::PlayerGames { .. }
            | Request::PlayerSeasons { .. }
            | Request::PlayerDecks { .. }
            | Request::WebPlayServed {}
            | Request::PageServed {}
            | Request::Challenges {
                request: central_api::challenges::Request::Catalogue { .. }
                    | central_api::challenges::Request::Detail { .. }
                    | central_api::challenges::Request::Tower { request: central_api::tower::Request::Read { .. } }
            }
            | Request::Terms
            | Request::GatewayTerms { .. }
            | Request::ResetStart { .. }
            | Request::ResetFinish { .. }
            | Request::ResetMail { .. }
            | Request::LegacyLogin { .. }
    ) {
        return Class::Public;
    }
    // Separate bounded budgets keep a ciphertext transfer from exhausting
    // login or revocation checks.
    if matches!(
        request,
        Request::SessionStatus
            | Request::TowerToken {}
            | Request::TowerIdentity {}
            | Request::PageHalf {}
            | Request::SocketTicket { .. }
            | Request::TowerSocket {}
            | Request::RenewSession
            | Request::RefreshSession
            | Request::GatewayToken { .. }
            | Request::GatewayActToken { .. }
            | Request::GatewayOrderToken { .. }
            | Request::RankedToken { .. }
            | Request::GatewayRevocations { .. }
            | Request::TermsStatus
            | Request::AccountSummary
            | Request::Logout
            | Request::SetGatewayAdmins { .. }
    ) {
        Class::Control
    } else {
        Class::Data
    }
}

/// What the answer to a request says about the bearer it came with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tells {
    /// Answered, it vouches for the bearer: the store refuses each of
    /// these for a token that is no live session or credential, whatever
    /// else was asked, and so does the bridge's comparison.
    Proves,
    /// Answered, the bearer is no session any more, or the answer is the
    /// same for a token nobody issued.
    Ends,
    /// Nothing either way.
    Nothing,
}

/// A short list, and a request that is not on it vouches for nothing:
/// what clients, the website and gateways ask on their own, each read in
/// `central-postgres` to refuse a token it does not know.
fn tells(request: &Request) -> Tells {
    match request {
        Request::Ranked { request } if !request.is_public() => Tells::Proves,
        Request::Challenges { request }
            if !matches!(
                request,
                central_api::challenges::Request::Catalogue { .. }
                    | central_api::challenges::Request::Detail { .. }
                    | central_api::challenges::Request::Tower {
                        request: central_api::tower::Request::Read { .. }
                    }
            ) =>
        {
            Tells::Proves
        }
        Request::Advent { .. }
        | Request::Assistant { .. }
        | Request::TowerToken {}
        | Request::TowerIdentity {}
        | Request::TowerAward { .. }
        | Request::TowerProgress {}
        | Request::TowerAwardExport { .. }
        | Request::ChallengeHost { .. }
        | Request::RankedHost { .. }
        | Request::RankedWatch(_)
        | Request::AdventHost { .. }
        | Request::SessionStatus
        | Request::RenewSession
        | Request::AccountSummary
        | Request::ProfileDetails
        | Request::SetProfileDetails { .. }
        | Request::ExportProfileDetails
        | Request::OwnBadges
        | Request::OwnAwards {}
        | Request::OwnGames { .. }
        | Request::AboutYou {}
        | Request::DownloadAbout {}
        | Request::SaveAbout { .. }
        | Request::ClientInfo { .. }
        | Request::OwnDeckCovers {}
        | Request::PutDeckCovers { .. }
        | Request::SendRecoveryBackupMail { .. }
        | Request::TermsStatus
        | Request::ChatMedia { .. }
        | Request::Call { .. }
        | Request::Social { .. }
        | Request::Notifications { .. }
        | Request::CreateObject
        | Request::ReadObject { .. }
        | Request::ListObjects { .. }
        | Request::WriteObject { .. }
        | Request::DeleteObject { .. }
        | Request::ReadDocument
        | Request::WriteDocument { .. }
        | Request::GatewayToken { .. }
        | Request::GatewayActToken { .. }
        | Request::GatewayOrderToken { .. }
        | Request::RankedToken { .. }
        | Request::RegisterInvalidate { .. }
        | Request::GatewayRevocations { .. }
        | Request::GatewayHeartbeat { .. }
        | Request::GatewayPulse { .. }
        | Request::GatewayStatus
        | Request::GatewayPlayers { .. }
        | Request::GatewayAdministrator { .. }
        | Request::WebPlayTarget { .. }
        | Request::PageHalf {}
        | Request::SocketTicket { .. } => Tells::Proves,
        // The first three are answered alike whoever asks; after the next
        // three the session that asked is gone, and after the last its ticket.
        Request::Logout
        | Request::PairCancel { .. }
        | Request::PageCancel { .. }
        | Request::ChangePasswordFinish { .. }
        | Request::DeleteAccountFinish { .. }
        | Request::PageApprove { sign_out: true, .. }
        | Request::TowerSocket {} => Tells::Ends,
        _ => Tells::Nothing,
    }
}

/// A request that is counted by the bearer it came with, kept from before
/// it is served until it is answered ([`Limits::answered`]).
///
/// Every `Rejected` answer counts against the bearer: no request counted here
/// carries a second secret that is someone else's. A gateway checks a player's
/// token by itself (`docs/gateways/gateway-registry.md` §"Session tokens") and asks
/// Central nothing about one, so a player's made-up token never reaches
/// the gateway's credential here. A gateway's requests for its browsers do carry
/// one, a code from a page: for those the service says itself what the store made
/// of the credential, whatever became of the code ([`Limits::plays`],
/// [`Limits::no_gateway`]).
pub(super) struct Told {
    bearer: [u8; 32],
    tells: Tells,
}

/// What `request`'s answer will say about `bearer`; nothing for a request
/// that is not counted by its bearer (a public one, a pairing's, one
/// without a bearer) and for a gateway's for its browsers.
pub(super) fn told(request: &Request, bearer: Option<&Token>) -> Option<Told> {
    let bearer = bearer?;
    matches!(class(request), Class::Control | Class::Data).then(|| Told {
        bearer: bearer.digest(),
        tells: tells(request),
    })
}

/// The bearers an answer vouched for, by their digests, in memory only: a
/// session a sign-in just issued, or a token that one of the requests in
/// [`tells`] was answered with. Supplying a token vouches for nothing; a
/// bearer that is not here is counted apart ([`UNPROVEN_PER_SECOND`]) and
/// served like any other, and what it may do is the store's to decide
/// either way.
#[derive(Default)]
struct Proven {
    known: BTreeMap<[u8; 32], Vouched>,
    swept: Option<Instant>,
    /// The official gateway's bridge: configured, so never forgotten.
    kept: Option<[u8; 32]>,
}

/// A bearer an answer vouched for.
struct Vouched {
    /// When it was last vouched for.
    at: Instant,
    /// The refusals in a row since.
    refusals: u8,
    /// The account whose gateways it is a credential or a token of, as
    /// the store said when it was first vouched for; none for a session.
    owner: Option<[u8; 16]>,
    /// The store knew it, when it last looked, as the credential of a gateway an
    /// administrator approved, which may sign browsers in ([`Limits::plays`]). A
    /// gateway that waits for its approval has an owner and not this.
    plays: bool,
}

impl Vouched {
    fn live(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < Duration::from_secs(PROVEN_SECONDS)
    }
}

/// Whose budget a vouched-for bearer's requests are counted in
/// ([`BEARER_CONTROL`], [`BEARER_DATA`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    /// Its own: a session's, or the bridge's.
    Bearer([u8; 32]),
    /// One account's gateways': every credential and token of every
    /// gateway the account owns, together. An account holds up to eight
    /// gateways and eight tokens for each; counted one by one, they
    /// alone would spend what all sessions share.
    Owner([u8; 16]),
}

/// Who asks for a gateway's browsers.
enum Asks {
    /// The official gateway's bridge.
    Official,
    /// An approved gateway of this account's.
    Gateway([u8; 16]),
    /// A session, or a credential that is no gateway's: the store would say so too.
    NoGateway,
    /// Nobody vouched for it as a gateway's: the store is to say.
    Stranger,
}

impl Proven {
    fn asks(&self, bearer: &[u8; 32], now: Instant) -> Asks {
        if self.kept(bearer) {
            return Asks::Official;
        }
        match self.known.get(bearer).filter(|known| known.live(now)) {
            Some(Vouched { owner: None, .. }) => Asks::NoGateway,
            Some(Vouched {
                owner: Some(owner),
                plays: true,
                ..
            }) => Asks::Gateway(*owner),
            // Also a gateway's that waits for its approval, or was never asked about.
            Some(_) | None => Asks::Stranger,
        }
    }

    fn kept(&self, bearer: &[u8; 32]) -> bool {
        self.kept.is_some_and(|kept| bool::from(kept.ct_eq(bearer)))
    }

    fn holds(&self, bearer: &[u8; 32], now: Instant) -> bool {
        self.unit(bearer, now).is_some()
    }

    /// Whose budget `bearer` is counted in; none for one that is not
    /// vouched for.
    fn unit(&self, bearer: &[u8; 32], now: Instant) -> Option<Unit> {
        if self.kept(bearer) {
            return Some(Unit::Bearer(*bearer));
        }
        let known = self.known.get(bearer).filter(|known| known.live(now))?;
        Some(known.owner.map_or(Unit::Bearer(*bearer), Unit::Owner))
    }

    /// Vouch for `bearer` from `now` on. `owner` is whose gateways it
    /// belongs to; a bearer vouched for again stays whose it was.
    fn mark(&mut self, bearer: [u8; 32], owner: Option<[u8; 16]>, now: Instant) {
        let due = self
            .swept
            .is_none_or(|swept| now.saturating_duration_since(swept) >= MINUTE);
        if due {
            self.known.retain(|_, known| known.live(now));
            self.swept = Some(now);
        }
        if self.known.len() >= PROVEN && !self.known.contains_key(&bearer) {
            let oldest = self
                .known
                .iter()
                .min_by_key(|(_, known)| known.at)
                .map(|(bearer, _)| *bearer);
            if let Some(oldest) = oldest {
                self.known.remove(&oldest);
            }
        }
        let before = self.known.get(&bearer);
        let vouched = Vouched {
            at: now,
            refusals: 0,
            owner: owner.or_else(|| before.and_then(|known| known.owner)),
            plays: before.is_some_and(|known| known.plays),
        };
        self.known.insert(bearer, vouched);
    }

    fn refused(&mut self, bearer: &[u8; 32]) {
        let Some(known) = self.known.get_mut(bearer) else {
            return;
        };
        known.refusals = known.refusals.saturating_add(1);
        if known.refusals >= REFUSALS {
            self.known.remove(bearer);
        }
    }
}

/// What each place drew of one shared budget in its current minute, in
/// memory only; a place is forgotten at most a minute after its minute.
#[derive(Default)]
struct Places {
    windows: BTreeMap<Place, (Instant, u32)>,
    swept: Option<Instant>,
}

impl Places {
    /// Whether `place` may draw once more of `limit` a minute. A request
    /// the listener knows no place of meets the shared budget alone.
    fn fits(&self, place: Option<Place>, now: Instant, limit: u32) -> bool {
        place
            .and_then(|place| self.windows.get(&place))
            .is_none_or(|(start, used)| {
                now.saturating_duration_since(*start) >= MINUTE || *used < limit
            })
    }

    /// Count one request that passed the shared budget.
    fn spend(&mut self, place: Option<Place>, now: Instant) {
        let Some(place) = place else {
            return;
        };
        let due = self
            .swept
            .is_none_or(|swept| now.saturating_duration_since(swept) >= MINUTE);
        if due {
            self.windows
                .retain(|_, (start, _)| now.saturating_duration_since(*start) < MINUTE);
            self.swept = Some(now);
        }
        if self.windows.len() >= PLACES && !self.windows.contains_key(&place) {
            let oldest = self
                .windows
                .iter()
                .min_by_key(|(_, (start, _))| *start)
                .map(|(place, _)| *place);
            if let Some(oldest) = oldest {
                self.windows.remove(&oldest);
            }
        }
        let window = self.windows.entry(place).or_insert((now, 0));
        if now.saturating_duration_since(window.0) >= MINUTE {
            *window = (now, 0);
        }
        window.1 = window.1.saturating_add(1);
    }
}

#[derive(Default)]
pub(super) struct Limits {
    global: Option<(Instant, u32)>,
    /// What places that asked little drew beside it ([`RESERVE_PER_SECOND`]).
    spare: Window,
    /// What each block was served of both in its minute ([`block`],
    /// [`LIGHT_PER_MINUTE`]).
    light: Places,
    /// Each place's share of [`GLOBAL_PER_SECOND`] ([`PLACE_PER_MINUTE`]).
    public: Places,
    /// Each place's share of the pairing window ([`PLACE_PAIRING_PER_MINUTE`]).
    paired: Places,
    /// Guesses at passwords: sign-ins, password changes and deletions
    /// (`guesses.rs`).
    pub(super) guesses: super::guesses::Guesses,
    legacy: Option<(Instant, u32)>,
    legacy_names: BTreeMap<String, (Instant, u32)>,
    data: Window,
    control: Window,
    pairing: Window,
    /// What each unit drew of its own budget in the current second.
    peers: BTreeMap<(Unit, bool), Window>,
    /// What each unit drew of [`BEARER_VIEWING`] in the current second.
    viewing: BTreeMap<Unit, Window>,
    /// What each place's bearers drew together of `control` (`true`) and
    /// of `data` in the current second ([`PLACE_CONTROL`], [`PLACE_DATA`]).
    sharing: BTreeMap<(Place, bool), Window>,
    /// What each gateway drew for its browsers in the current second, what the
    /// gateways at each address drew, and what all the registered ones drew together
    /// ([`PlayBudget`]). Only approved gateways draw on them.
    plays: BTreeMap<(Play, Unit), Window>,
    play_places: BTreeMap<(Play, Place), Window>,
    played: BTreeMap<Play, Window>,
    /// The bearers an answer vouched for; only they draw on `control`,
    /// `data`, `peers` and `sharing`.
    proven: Proven,
    /// Every other bearer's requests ([`UNPROVEN_PER_SECOND`]) and each
    /// place's share of them ([`PLACE_UNPROVEN_PER_MINUTE`]).
    unproven: Window,
    strangers: Places,
    /// Reports each gateway or report token filed in the current hour.
    reports: BTreeMap<[u8; 16], (Instant, u32)>,
    /// Each report token's other requests in its hour, and its downloads
    /// among them.
    report_tokens: BTreeMap<[u8; 16], (Instant, u32, u32)>,
    /// Each AI account's successful runner exchanges in its hour
    /// ([`central_api::ai_runner::EXCHANGES_PER_HOUR`]).
    runners: BTreeMap<[u8; 16], (Instant, u32)>,
    /// Each AI account's runner exchanges the store is answering now: they
    /// count against its hour until they end, so exchanges sent at once
    /// cannot pass the budget together.
    runners_in_flight: BTreeMap<[u8; 16], u32>,
    /// Signature checks of presented Central tokens.
    signatures: Window,
    /// Each place's share of them, by its block ([`PLACE_SIGNATURES_PER_SECOND`]).
    signers: BTreeMap<Place, Window>,
    /// What each place's block had remembered in its minute ([`PLACE_REMEMBERED_PER_MINUTE`]).
    remembered: Places,
    /// The Central tokens issued or verified here, which need no check (`verified.rs`).
    pub(super) verified: super::verified::Verified,
    /// Reads of the key set.
    jwks: Window,
}

#[derive(Default)]
struct Window(Option<(Instant, u32)>);
impl Window {
    fn charge(&mut self, now: Instant, maximum: u32) -> Result<(), Error> {
        let (start, used) = self.0.get_or_insert((now, 0));
        if now.duration_since(*start) >= Duration::from_secs(1) {
            *start = now;
            *used = 0;
        }
        if *used >= maximum {
            return Err(Error::Busy);
        }
        *used += 1;
        Ok(())
    }

    /// Whether one more of `maximum` a second fits; nothing is spent.
    fn fits(&self, now: Instant, maximum: u32) -> bool {
        self.0.is_none_or(|(start, used)| {
            now.duration_since(start) >= Duration::from_secs(1) || used < maximum
        })
    }

    /// Whether its second is still running: one that is over, or never
    /// began, holds nothing worth keeping.
    fn live(&self, now: Instant) -> bool {
        self.0
            .is_some_and(|(start, _)| now.duration_since(start) < Duration::from_secs(1))
    }
}
impl Limits {
    /// Count a request against what all clients share, before anything
    /// else is looked at. `place` is where it came from: a request that
    /// needs no session draws on its place's share first
    /// ([`PLACE_PER_MINUTE`], [`PLACE_PAIRING_PER_MINUTE`]), so one address
    /// cannot spend what everyone signs in with. A request that comes
    /// with a bearer is counted by it only once an answer has vouched for
    /// that bearer ([`Proven`]); until then it shares the strangers'
    /// second ([`UNPROVEN_PER_SECOND`]). A vouched-for bearer has its own
    /// budget, its place's bearers have half a shared window between them
    /// ([`PLACE_CONTROL`], [`PLACE_DATA`]), and all have the shared window.
    /// Nothing is spent when a budget is used up.
    pub(super) fn request(
        &mut self,
        request: &Request,
        bearer: Option<&Token>,
        place: Option<Place>,
        now: Instant,
    ) -> Result<(), Error> {
        let control = match class(request) {
            Class::Pairing => {
                if !self.paired.fits(place, now, PLACE_PAIRING_PER_MINUTE) {
                    return Err(Error::Busy);
                }
                self.pairing.charge(now, 64)?;
                self.paired.spend(place, now);
                return Ok(());
            }
            Class::Public => return self.global(place, now),
            Class::Play(play) => {
                let bearer = bearer.ok_or(Error::Rejected)?;
                return self.play(play, &bearer.digest(), place, now);
            }
            Class::Control => true,
            Class::Data => false,
        };
        let Some(bearer) = bearer else {
            return self.global(place, now);
        };
        let digest = bearer.digest();
        // A bearer no answer has vouched for may be anybody's invention.
        // It is served, and dispatch decides what it may do, but out of a
        // window of its own and its place's share of that: it spends
        // nothing of what sessions share, takes no room among their
        // bearers, and nothing of the sign-ins' budget either.
        let Some(unit) = self.proven.unit(&digest, now) else {
            return self.stranger(place, now);
        };
        self.peers.retain(|_, window| window.live(now));
        self.sharing.retain(|_, window| window.live(now));
        self.viewing.retain(|_, window| window.live(now));
        // A gateway's bearer is counted with every other credential and
        // token of its owner's gateways ([`Unit`]).
        let key = (unit, control);
        let (own, share, shared) = if control {
            (BEARER_CONTROL, PLACE_CONTROL, SHARED_CONTROL)
        } else {
            (BEARER_DATA, PLACE_DATA, SHARED_DATA)
        };
        // The bearer's own budget is looked at before the shared one is
        // drawn on: a bearer asking faster than its own allows is refused
        // here and spends nothing of what every session shares.
        let room = match self.peers.get(&key) {
            Some(window) => window.fits(now, own),
            None => self.peers.len() < PEERS,
        };
        if !room {
            return Err(Error::Busy);
        }
        // Then its place's share, for the same reason: however many
        // bearers one address holds, they draw half a shared window
        // between them and are refused here past it. A request the
        // listener knows no place of (a process on Central's own host)
        // has no share to draw on and meets the other two budgets.
        let spot = place.map(|place| (place, control));
        let room = match spot.and_then(|spot| self.sharing.get(&spot)) {
            Some(window) => window.fits(now, share),
            None => spot.is_none() || self.sharing.len() < SHARING,
        };
        if !room {
            return Err(Error::Busy);
        }
        let viewing = matches!(
            request,
            Request::RankedHost {
                request: central_api::ranked::HostRequest::Played { .. }
                    | central_api::ranked::HostRequest::PublicPlayed { .. }
            } | Request::GatewayPlayers { .. }
                | Request::RankedWatch(_)
        );
        if viewing
            && self
                .viewing
                .get(&unit)
                .is_some_and(|window| !window.fits(now, BEARER_VIEWING))
        {
            return Err(Error::Busy);
        }
        if control {
            self.control.charge(now, shared)?;
        } else {
            self.data.charge(now, shared)?;
        }
        if let Some(spot) = spot {
            self.sharing.entry(spot).or_default().charge(now, share)?;
        }
        if viewing {
            self.viewing
                .entry(unit)
                .or_default()
                .charge(now, BEARER_VIEWING)?;
        }
        self.peers.entry(key).or_default().charge(now, own)
    }

    /// [`Self::stranger`] for a socket ticket, which is looked up before
    /// anything is known of it.
    pub(super) fn unproven(&mut self, place: Option<Place>, now: Instant) -> Result<(), Error> {
        self.stranger(place, now)
    }

    /// Spend one of the requests a second of bearers nobody vouched for
    /// ([`UNPROVEN_PER_SECOND`]), and one of its place's share of them.
    fn stranger(&mut self, place: Option<Place>, now: Instant) -> Result<(), Error> {
        if !self.strangers.fits(place, now, PLACE_UNPROVEN_PER_MINUTE) {
            return Err(Error::Busy);
        }
        self.unproven.charge(now, UNPROVEN_PER_SECOND)?;
        self.strangers.spend(place, now);
        Ok(())
    }

    /// Spend one of a gateway's requests for its browsers ([`PlayBudget`]): of its own,
    /// its place's and what all share, or of its own alone for the official gateway.
    /// Nothing is spent when one of them is used up, and nothing of any other budget.
    ///
    /// # Errors
    /// `Rejected`, and nothing is spent or asked, for a bearer known as a session's or as
    /// no gateway's; `Busy` past a budget.
    fn play(
        &mut self,
        play: Play,
        bearer: &[u8; 32],
        place: Option<Place>,
        now: Instant,
    ) -> Result<(), Error> {
        let budget = play.budget();
        self.plays.retain(|_, window| window.live(now));
        self.play_places.retain(|_, window| window.live(now));
        let owner = match self.proven.asks(bearer, now) {
            Asks::Official => {
                return self
                    .plays
                    .entry((play, Unit::Bearer(*bearer)))
                    .or_default()
                    .charge(now, budget.own);
            }
            Asks::Gateway(owner) => owner,
            Asks::NoGateway => return Err(Error::Rejected),
            Asks::Stranger => return self.stranger(place, now),
        };
        let own = (play, Unit::Owner(owner));
        let spot = place.map(|place| (play, place));
        let room = match self.plays.get(&own) {
            Some(window) => window.fits(now, budget.own),
            None => self.plays.len() < PLAYS,
        } && match spot.and_then(|spot| self.play_places.get(&spot)) {
            Some(window) => window.fits(now, budget.place),
            None => spot.is_none() || self.play_places.len() < PLAYS,
        };
        if !room {
            return Err(Error::Busy);
        }
        self.played
            .entry(play)
            .or_default()
            .charge(now, budget.shared)?;
        if let Some(spot) = spot {
            self.play_places
                .entry(spot)
                .or_default()
                .charge(now, budget.place)?;
        }
        self.plays.entry(own).or_default().charge(now, budget.own)
    }

    /// The store just knew `bearer` as the credential of a gateway of `owner`'s that an
    /// administrator approved and that may sign browsers in: it is vouched for, and what it
    /// asks for its browsers is counted as a gateway's from now on. A code it brought may
    /// still be refused; that says nothing about it.
    pub(super) fn plays(&mut self, bearer: &Token, owner: [u8; 16], now: Instant) {
        let digest = bearer.digest();
        self.proven.mark(digest, Some(owner), now);
        if let Some(known) = self.proven.known.get_mut(&digest) {
            known.plays = true;
        }
    }

    /// The store just refused `bearer` as such a credential: it draws on no gateway's
    /// budget any more, and the refusal counts against it like any other.
    pub(super) fn no_gateway(&mut self, bearer: &Token) {
        let digest = bearer.digest();
        if let Some(known) = self.proven.known.get_mut(&digest) {
            known.plays = false;
        }
        self.proven.refused(&digest);
    }

    /// Limits that count `bridge`, the official gateway's configured
    /// credential, as vouched for from the start and for good.
    pub(super) fn keeping(bridge: [u8; 32]) -> Self {
        let mut limits = Self::default();
        limits.proven.kept = Some(bridge);
        limits
    }

    /// A request counted by its bearer was answered: `refused` is the
    /// error, if it was one. An answer to one of the requests in [`tells`]
    /// vouches for the bearer from now on; [`REFUSALS`] rejections in a
    /// row, or the session's end, take that back.
    ///
    /// `true` when the answer vouches for a bearer that was not vouched
    /// for before: it is not yet, and the caller asks the store whose it
    /// is and says so ([`Self::vouch`]). Which request was answered does
    /// not decide that: the store does, for every such bearer alike, so
    /// no list of a gateway's requests can fall behind the wire.
    #[must_use]
    pub(super) fn answered(&mut self, told: &Told, refused: Option<&Error>, now: Instant) -> bool {
        match (refused, told.tells) {
            // The bridge is configured and counted by itself.
            (None, Tells::Proves) if self.proven.kept(&told.bearer) => {}
            (None, Tells::Proves) if self.proven.holds(&told.bearer, now) => {
                self.proven.mark(told.bearer, None, now);
            }
            (None, Tells::Proves) => return true,
            (None, Tells::Ends) => {
                self.proven.known.remove(&told.bearer);
            }
            (Some(Error::Rejected), _) => self.proven.refused(&told.bearer),
            _ => {}
        }
        false
    }

    /// Vouch for the bearer [`Self::answered`] asked about. `owner` is
    /// the account whose gateways it is a credential or a token of, as the
    /// store has it: its requests are then counted with all of that
    /// account's gateways' ([`Unit::Owner`]). None for a session, which is
    /// counted by itself.
    pub(super) fn vouch(&mut self, told: &Told, owner: Option<[u8; 16]>, now: Instant) {
        self.proven.mark(told.bearer, owner, now);
    }

    /// A sign-in, a password change or a pairing just issued `session`: it
    /// is vouched for before its first request.
    pub(super) fn issued(&mut self, session: &Token, now: Instant) {
        self.proven.mark(session.digest(), None, now);
    }

    /// Spend one of the [`GLOBAL_PER_SECOND`] requests everyone shares,
    /// and one of the [`PLACE_PER_MINUTE`] its place may draw of them.
    /// When everyone's second is spent, a place that asked little in its
    /// minute ([`LIGHT_PER_MINUTE`]) draws on the few kept for such places
    /// ([`RESERVE_PER_SECOND`]); a request the listener knows no place of
    /// never does. Nothing is spent when a budget is used up.
    pub(super) fn global(&mut self, place: Option<Place>, now: Instant) -> Result<(), Error> {
        if !self.public.fits(place, now, PLACE_PER_MINUTE) {
            return Err(Error::Busy);
        }
        // How little a place asked is counted by its block ([`block`]):
        // everything the block was served in the minute, so what it
        // draws of the spare requests ends its drawing of them.
        let around = place.map(block);
        if self.everyone(now).is_err() {
            if around.is_none() || !self.light.fits(around, now, LIGHT_PER_MINUTE) {
                return Err(Error::Busy);
            }
            self.spare.charge(now, RESERVE_PER_SECOND)?;
        }
        self.public.spend(place, now);
        self.light.spend(around, now);
        Ok(())
    }

    /// Spend one signature check, before the work: a made-up token costs what any other
    /// request costs, and past this budget nothing is verified until the second is over.
    /// `place`'s block draws its share first ([`PLACE_SIGNATURES_PER_SECOND`]); a request
    /// the listener knows no place of meets the shared budget alone. Nothing is spent when a
    /// budget is used up.
    pub(super) fn signature(&mut self, place: Option<Place>, now: Instant) -> Result<(), Error> {
        let around = place.map(block);
        if self.signers.len() >= SIGNERS {
            self.signers.retain(|_, window| window.live(now));
        }
        let room = match around.and_then(|around| self.signers.get(&around)) {
            Some(window) => window.fits(now, PLACE_SIGNATURES_PER_SECOND),
            None => around.is_none() || self.signers.len() < SIGNERS,
        };
        if !room {
            return Err(Error::Busy);
        }
        self.signatures.charge(now, SIGNATURES_PER_SECOND)?;
        if let Some(around) = around {
            self.signers
                .entry(around)
                .or_default()
                .charge(now, PLACE_SIGNATURES_PER_SECOND)?;
        }
        Ok(())
    }
    /// Whether a token that just verified may be remembered (`verified.rs`): only while its
    /// session's bearer is vouched for (an answer of the store, or its issue, within the
    /// half hour, and not ended or refused since, [`Proven`]), and while `place`'s block has
    /// remembered fewer than [`PLACE_REMEMBERED_PER_MINUTE`] in its minute. A token that may
    /// not is verified again next time; nothing is refused here.
    pub(super) fn may_remember(
        &mut self,
        bearer: &[u8; 32],
        place: Option<Place>,
        now: Instant,
    ) -> bool {
        if self.proven.unit(bearer, now).is_none() {
            return false;
        }
        let around = place.map(block);
        if !self
            .remembered
            .fits(around, now, PLACE_REMEMBERED_PER_MINUTE)
        {
            return false;
        }
        self.remembered.spend(around, now);
        true
    }

    /// Spend one read of the key set.
    pub(super) fn jwks(&mut self, now: Instant) -> Result<(), Error> {
        self.jwks.charge(now, JWKS_PER_SECOND)
    }

    fn everyone(&mut self, now: Instant) -> Result<(), Error> {
        let (start, used) = self.global.get_or_insert((now, 0));
        if now.duration_since(*start) >= Duration::from_secs(1) {
            *start = now;
            *used = 0;
        }
        if *used >= GLOBAL_PER_SECOND {
            return Err(Error::Busy);
        }
        *used += 1;
        Ok(())
    }
    /// Spend one legacy sign-in: of [`LEGACY_PER_MINUTE`] for all names and
    /// [`LEGACY_PER_NAME`] for this one (as typed, lowercased, at most 64
    /// bytes of it). Nothing is spent when either is used up. A name that is
    /// nobody's is counted like one that is somebody's.
    pub(super) fn legacy(&mut self, typed: &str, now: Instant) -> Result<(), Error> {
        let minute = Duration::from_secs(60);
        let name: String = typed.chars().take(64).collect::<String>().to_lowercase();
        self.legacy_names
            .retain(|_, (start, _)| now.duration_since(*start) < minute);
        let (start, used) = self.legacy.get_or_insert((now, 0));
        if now.duration_since(*start) >= minute {
            *start = now;
            *used = 0;
        }
        let per_name = self.legacy_names.get(&name).map_or(0, |(_, used)| *used);
        if *used >= LEGACY_PER_MINUTE
            || per_name >= LEGACY_PER_NAME
            || (per_name == 0 && self.legacy_names.len() >= 1024)
        {
            return Err(Error::Busy);
        }
        *used += 1;
        self.legacy_names.entry(name).or_insert((now, 0)).1 += 1;
        Ok(())
    }

    /// A legacy sign-in from `place`: one of the names' budgets
    /// ([`Self::legacy`]) and one guess of the place's, which a proof
    /// gives back (`guesses.rs`). Nothing is spent when either is used up.
    pub(super) fn legacy_from(
        &mut self,
        typed: &str,
        place: Option<Place>,
        now: Instant,
    ) -> Result<super::guesses::Guess, Error> {
        self.guesses.legacy_fits(place, now)?;
        self.legacy(typed, now)?;
        self.guesses.legacy(place, now)
    }

    /// Spend one of the gateway's [`central_api::reports::PER_GATEWAY_HOUR`]
    /// reports an hour. Nothing is spent when it is used up.
    pub(super) fn report(&mut self, gateway: [u8; 16], now: Instant) -> Result<(), Error> {
        let hour = Duration::from_secs(3_600);
        self.reports
            .retain(|_, (start, _)| now.duration_since(*start) < hour);
        if !self.reports.contains_key(&gateway) && self.reports.len() >= 1024 {
            return Err(Error::Busy);
        }
        let (_, used) = self.reports.entry(gateway).or_insert((now, 0));
        if *used >= central_api::reports::PER_GATEWAY_HOUR {
            return Err(Error::Busy);
        }
        *used += 1;
        Ok(())
    }

    /// Begin a runner exchange for `account`: refused when its successful
    /// exchanges this hour and those in flight reach
    /// [`central_api::ai_runner::EXCHANGES_PER_HOUR`], or when the table of
    /// exchanges in flight is full. An exchange begun is counted until
    /// [`Self::runner_end`], so exchanges sent at once cannot pass the budget
    /// together; one the store refuses spends nothing once it ends, so a
    /// stranger's made-up tokens do not use up an AI's hour.
    pub(super) fn runner_begin(&mut self, account: [u8; 16], now: Instant) -> Result<(), Error> {
        let used = self
            .runners
            .get(&account)
            .filter(|(start, _)| now.duration_since(*start) < HOUR)
            .map_or(0, |(_, used)| *used);
        let flying = self.runners_in_flight.get(&account).copied().unwrap_or(0);
        if used.saturating_add(flying) >= central_api::ai_runner::EXCHANGES_PER_HOUR
            || (flying == 0 && self.runners_in_flight.len() >= RUNNERS)
        {
            return Err(Error::Busy);
        }
        *self.runners_in_flight.entry(account).or_insert(0) += 1;
        Ok(())
    }

    /// End an exchange [`Self::runner_begin`] began; `minted` counts it
    /// against the hour.
    pub(super) fn runner_end(&mut self, account: [u8; 16], now: Instant, minted: bool) {
        if let Some(flying) = self.runners_in_flight.get_mut(&account) {
            *flying = flying.saturating_sub(1);
            if *flying == 0 {
                self.runners_in_flight.remove(&account);
            }
        }
        if minted {
            self.runner_exchanged(account, now);
        }
    }

    /// Count a runner session the store gave `account`. The table holds the
    /// accounts that got one in the hour: AI accounts that a live token
    /// lists, of which there are at most [`RUNNERS`].
    fn runner_exchanged(&mut self, account: [u8; 16], now: Instant) {
        self.runners
            .retain(|_, (start, _)| now.duration_since(*start) < HOUR);
        if !self.runners.contains_key(&account) && self.runners.len() >= RUNNERS {
            return;
        }
        let (_, used) = self.runners.entry(account).or_insert((now, 0));
        *used = used.saturating_add(1);
    }

    /// Spend `requests` of a report token's
    /// [`central_api::report_tokens::REQUESTS_PER_HOUR`] an hour besides
    /// filing, and `downloads` of its
    /// [`central_api::report_tokens::DOWNLOADS_PER_HOUR`] with them. Nothing
    /// is spent when they do not fit. The table holds tokens that
    /// authenticated in the hour, of which few are live at once
    /// ([`central_api::report_tokens::LIVE_TOKENS`]).
    pub(super) fn report_token(
        &mut self,
        token: [u8; 16],
        requests: u32,
        downloads: u32,
        now: Instant,
    ) -> Result<(), Error> {
        use central_api::report_tokens::{DOWNLOADS_PER_HOUR, REQUESTS_PER_HOUR};
        let hour = Duration::from_secs(3_600);
        self.report_tokens
            .retain(|_, (start, ..)| now.duration_since(*start) < hour);
        if !self.report_tokens.contains_key(&token) && self.report_tokens.len() >= 1024 {
            return Err(Error::Busy);
        }
        let (_, asked, loaded) = self.report_tokens.entry(token).or_insert((now, 0, 0));
        let (asking, loading) = (
            asked.saturating_add(requests),
            loaded.saturating_add(downloads),
        );
        if asking > REQUESTS_PER_HOUR || loading > DOWNLOADS_PER_HOUR {
            return Err(Error::Busy);
        }
        (*asked, *loaded) = (asking, loading);
        Ok(())
    }

    /// Spend `units` of the account's eight OPAQUE evaluations a minute
    /// and nothing of its longer windows: a reset's start, which only a
    /// valid reset code reaches, so that guessers who spent the account's
    /// hour or day do not keep its holder from a reset (`reset.rs`). The
    /// starts that test a guessed password (a sign-in's, a password
    /// change's, a deletion's) are counted by [`Self::guesses`]. Nothing
    /// is spent when the units do not fit.
    pub(super) fn account(
        &mut self,
        account: [u8; 16],
        now: Instant,
        units: u32,
    ) -> Result<(), Error> {
        self.guesses.evaluate(account, now, units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uploads_cannot_starve_authentication_or_revocation_checks() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        limits.issued(&token, now);
        for _ in 0..64 {
            limits
                .request(&Request::CreateObject, Some(&token), None, now)
                .unwrap();
        }
        assert_eq!(
            limits.request(&Request::CreateObject, Some(&token), None, now),
            Err(Error::Busy)
        );
        limits
            .request(
                &Request::Discover {
                    username: "synthetic".into(),
                },
                None,
                None,
                now,
            )
            .unwrap();
        limits
            .request(&Request::SessionStatus, Some(&token), None, now)
            .unwrap();
        limits
            .request(&Request::Logout, Some(&token), None, now)
            .unwrap();
        limits
            .request(
                &Request::CreateObject,
                Some(&token),
                None,
                now + Duration::from_secs(1),
            )
            .unwrap();
    }

    /// An act draws on the same control requests as a session's other tokens, and leaves
    /// the data requests alone.
    #[test]
    fn an_administrator_s_acts_spend_the_control_budget() {
        let act = Request::GatewayActToken {
            gateway: "https://gateway.example".into(),
            act: central_api::wire::GatewayAct::Watch,
            game: [0; 16],
        };
        assert!(matches!(class(&act), Class::Control));
        // A device's sign-in spends what a password's does, whatever bearer comes
        // with it, and adding one spends a session's own.
        for request in [
            Request::DeviceChallenge { device: [1; 16] },
            Request::DeviceLogin {
                device: [1; 16],
                nonce: vec![],
                signature: vec![],
            },
        ] {
            assert!(matches!(class(&request), Class::Public));
            assert!(matches!(tells(&request), Tells::Nothing));
        }
        assert!(matches!(
            class(&Request::DeviceEnroll {
                public_key: vec![],
                label: "A phone".into(),
                platform: central_api::device::DevicePlatform::Android,
            }),
            Class::Data
        ));
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        limits.issued(&token, now);
        assert_eq!(
            drawn_by(&mut limits, &act, &token, None, BEARER_CONTROL + 1, now),
            (BEARER_CONTROL, Some(Error::Busy))
        );
        let admin = Request::GatewayToken {
            gateway: "https://gateway.example".into(),
            purpose: central_api::wire::GatewayPurpose::Admin,
        };
        for control in [admin, Request::SessionStatus] {
            assert_eq!(
                limits.request(&control, Some(&token), None, now),
                Err(Error::Busy)
            );
        }
        limits
            .request(&Request::ReadDocument, Some(&token), None, now)
            .unwrap();
    }

    fn plays() -> [(Request, PlayBudget); 3] {
        [
            (
                Request::WebPlayRedeem {
                    code: Token::generate().unwrap(),
                    verifier: vec![0; 32],
                },
                PLAY_REDEEMS,
            ),
            (
                Request::WebPlayRefresh {
                    sid: "ab".repeat(16),
                },
                PLAY_REFRESHES,
            ),
            (
                Request::WebPlayEnd {
                    sid: "ab".repeat(16),
                },
                PLAY_ENDS,
            ),
        ]
    }

    /// An approved gateway's credential, of an account of its own, as the store knew it.
    fn approved(limits: &mut Limits, owner: u8, now: Instant) -> Token {
        let gateway = Token::generate().unwrap();
        limits.plays(&gateway, [owner; 16], now);
        gateway
    }

    /// How often `bearer` is served `request` from `place` at `now`, and what it hears when
    /// it is not.
    fn drawn_by(
        limits: &mut Limits,
        request: &Request,
        bearer: &Token,
        place: Option<Place>,
        times: u32,
        now: Instant,
    ) -> (u32, Option<Error>) {
        let mut served = 0;
        let mut refused = None;
        for _ in 0..times {
            match limits.request(request, Some(bearer), place, now) {
                Ok(()) => served += 1,
                Err(error) => refused = Some(error),
            }
        }
        (served, refused)
    }

    /// Each of a gateway's requests for its browsers has a window of its own:
    /// a flood of codes, or of made-up ends, costs no renewal, no other
    /// gateway's and nothing a session or a heartbeat asks.
    #[test]
    fn a_gateway_s_browsers_have_budgets_of_their_own() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let gateway = approved(&mut limits, 1, now);
        let other = approved(&mut limits, 2, now);
        for (request, budget) in plays() {
            assert_eq!(
                drawn_by(
                    &mut limits,
                    &request,
                    &gateway,
                    Some(place(1)),
                    budget.own + 1,
                    now
                ),
                (budget.own, Some(Error::Busy))
            );
            // Another gateway's, behind the same address too.
            limits
                .request(&request, Some(&other), Some(place(1)), now)
                .expect("another gateway's");
        }
        // All of them spent, the gateway's other requests are as they were.
        for _ in 0..BEARER_CONTROL {
            limits
                .request(&check(), Some(&gateway), None, now)
                .expect("catch-up on revocations");
        }
        for _ in 0..BEARER_DATA {
            limits
                .request(&Request::GatewayStatus, Some(&gateway), None, now)
                .expect("a gateway's own");
        }
        // A second later they start again.
        let later = now + Duration::from_secs(1);
        for (request, _) in plays() {
            limits
                .request(&request, Some(&gateway), None, later)
                .expect("the next second");
        }
    }

    /// One account's gateways are counted as one, and the gateways at one address have half
    /// of what all share.
    #[test]
    fn neither_an_account_nor_an_address_spends_what_all_gateways_share() {
        let now = Instant::now();
        for (request, budget) in plays() {
            let mut limits = Limits::default();
            let first = approved(&mut limits, 1, now);
            let second = approved(&mut limits, 1, now);
            let all = budget.shared * 2;
            assert_eq!(
                drawn_by(&mut limits, &request, &first, None, all, now).0,
                budget.own
            );
            assert_eq!(
                drawn_by(&mut limits, &request, &second, None, all, now).0,
                0,
                "another gateway of the same account"
            );
            // Every other account's, from one address.
            let mut limits = Limits::default();
            let mut crowd = 0;
            for owner in 1..=20 {
                let gateway = approved(&mut limits, owner, now);
                crowd += drawn_by(&mut limits, &request, &gateway, Some(place(1)), all, now).0;
            }
            assert_eq!(crowd, budget.place);
            let elsewhere = approved(&mut limits, 99, now);
            assert_eq!(
                drawn_by(
                    &mut limits,
                    &request,
                    &elsewhere,
                    Some(place(2)),
                    budget.own,
                    now
                ),
                (budget.own, None),
                "another address has its whole own"
            );
        }
    }

    /// All registered gateways together are bounded, and not one of their requests is the
    /// official gateway's: it has its own whatever they ask.
    #[test]
    fn the_official_gateway_is_held_up_by_no_other() {
        let now = Instant::now();
        let bridge = Token::generate().unwrap();
        for (request, budget) in plays() {
            let mut limits = Limits::keeping(bridge.digest());
            let mut crowd = 0;
            for owner in 1..=40 {
                let gateway = approved(&mut limits, owner, now);
                let from = Some(place(owner.into()));
                crowd += drawn_by(&mut limits, &request, &gateway, from, budget.own, now).0;
            }
            assert_eq!(crowd, budget.shared, "all of them, from everywhere");
            // From one of their addresses, too.
            assert_eq!(
                drawn_by(
                    &mut limits,
                    &request,
                    &bridge,
                    Some(place(1)),
                    budget.own + 1,
                    now
                ),
                (budget.own, Some(Error::Busy))
            );
        }
    }

    /// The `sid` in a desktop token is a session's capability. Sent bare it is turned away
    /// before anything is spent, however often and from however many sessions: every
    /// gateway's budget is whole afterwards, and so is the strangers' second.
    #[test]
    fn a_session_s_bare_capability_spends_nothing() {
        let now = Instant::now();
        let bridge = Token::generate().unwrap();
        let mut limits = Limits::keeping(bridge.digest());
        let gateway = approved(&mut limits, 1, now);
        for (request, budget) in plays() {
            for _ in 0..8 {
                let session = Token::generate().unwrap();
                limits.issued(&session, now);
                assert_eq!(
                    drawn_by(&mut limits, &request, &session, Some(place(1)), 1_000, now),
                    (0, Some(Error::Rejected))
                );
                // Its owner's other requests go on.
                limits
                    .request(&Request::SessionStatus, Some(&session), None, now)
                    .expect("a session still");
            }
            for bearer in [&bridge, &gateway] {
                assert_eq!(
                    drawn_by(
                        &mut limits,
                        &request,
                        bearer,
                        Some(place(1)),
                        budget.own,
                        now
                    ),
                    (budget.own, None)
                );
            }
        }
        for _ in 0..UNPROVEN_PER_SECOND {
            let stranger = Token::generate().unwrap();
            limits
                .request(&check(), Some(&stranger), None, now)
                .expect("the strangers' second is whole");
        }
    }

    /// A made-up bearer, and a gateway's that nobody approved yet, are the store's to
    /// refuse, out of the strangers' second and its address's share of that minute: no
    /// gateway's budget hears of them.
    #[test]
    fn who_is_no_approved_gateway_draws_on_the_strangers_second() {
        let now = Instant::now();
        for (request, budget) in plays() {
            let mut limits = Limits::default();
            let gateway = approved(&mut limits, 1, now);
            // Its heartbeat was answered: it is a gateway's credential, and waits.
            let pending = Token::generate().unwrap();
            let told = told(&check(), Some(&pending)).unwrap();
            limits.vouch(&told, Some([2; 16]), now);
            let invented = Token::generate().unwrap();
            let half = UNPROVEN_PER_SECOND / 2;
            for stranger in [&pending, &invented] {
                assert_eq!(
                    drawn_by(&mut limits, &request, stranger, Some(place(1)), half, now),
                    (half, None)
                );
            }
            assert_eq!(
                limits.request(&request, Some(&invented), Some(place(2)), now),
                Err(Error::Busy)
            );
            assert_eq!(
                drawn_by(
                    &mut limits,
                    &request,
                    &gateway,
                    Some(place(1)),
                    budget.own,
                    now
                ),
                (budget.own, None)
            );
            // One address has its share of them in a minute.
            let mut limits = Limits::default();
            let mut drawn = 0;
            for second in 0..30 {
                let at = now + Duration::from_secs(second);
                drawn += drawn_by(
                    &mut limits,
                    &request,
                    &invented,
                    Some(place(1)),
                    UNPROVEN_PER_SECOND,
                    at,
                )
                .0;
            }
            assert_eq!(drawn, PLACE_UNPROVEN_PER_MINUTE);
        }
    }

    /// The store's word on the credential counts, not what became of a code: a crowd's
    /// made-up codes never cost a gateway its standing, and a credential the store no
    /// longer knows, or whose gateway lost its approval, loses it as every other does.
    #[test]
    fn a_gateway_stands_by_its_credential_and_not_by_the_codes_it_brings() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let gateway = approved(&mut limits, 1, now);
        for (request, _) in plays() {
            assert!(
                told(&request, Some(&gateway)).is_none(),
                "its answer says nothing about the bearer"
            );
        }
        let (request, budget) = &plays()[0];
        for _ in 0..4 * REFUSALS {
            limits.plays(&gateway, [1; 16], now);
        }
        // The approval withdrawn: at once it draws on no gateway's budget.
        limits.no_gateway(&gateway);
        let fresh = approved(&mut limits, 1, now);
        assert_eq!(
            drawn_by(&mut limits, request, &gateway, None, budget.own, now),
            (budget.own, None),
            "out of the strangers' second"
        );
        assert_eq!(
            drawn_by(&mut limits, request, &fresh, None, budget.own, now),
            (budget.own, None),
            "the account's own budget is whole"
        );
        assert!(limits.proven.holds(&gateway.digest(), now));
        for _ in 1..REFUSALS {
            limits.no_gateway(&gateway);
        }
        assert!(!limits.proven.holds(&gateway.digest(), now));
        // The bridge is configured: nothing takes it back.
        let bridge = Token::generate().unwrap();
        let mut limits = Limits::keeping(bridge.digest());
        for _ in 0..4 * REFUSALS {
            limits.no_gateway(&bridge);
        }
        assert_eq!(
            drawn_by(&mut limits, request, &bridge, None, budget.own, now).0,
            budget.own
        );
    }

    /// No bearer, nothing to look at.
    #[test]
    fn a_gateway_s_request_without_a_bearer_is_refused_for_free() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for (request, _) in plays() {
            for _ in 0..1_000 {
                assert_eq!(
                    limits.request(&request, None, Some(place(1)), now),
                    Err(Error::Rejected)
                );
            }
        }
        for _ in 0..GLOBAL_PER_SECOND {
            limits
                .global(Some(place(2)), now)
                .expect("everyone's is whole");
        }
    }

    /// A bearer that asks faster than its own budget allows is refused out
    /// of that budget alone: what its refused requests would have drawn of
    /// the window every session shares stays there for the others.
    #[test]
    fn one_bearer_past_its_own_budget_spends_no_one_else_s() {
        let now = Instant::now();
        for (request, own, shared) in [
            (Request::SessionStatus, 128_u32, 512_u32),
            (Request::CreateObject, 64, 256),
        ] {
            let mut limits = Limits::default();
            let greedy = Token::generate().unwrap();
            limits.issued(&greedy, now);
            // Everything the shared window holds, from one bearer.
            let mut served = 0;
            for _ in 0..shared {
                if limits.request(&request, Some(&greedy), None, now).is_ok() {
                    served += 1;
                }
            }
            assert_eq!(served, own);
            // The rest of the second is still everyone else's: three more
            // bearers are served their whole budgets beside it.
            for _ in 0..3 {
                let other = Token::generate().unwrap();
                limits.issued(&other, now);
                for _ in 0..own {
                    limits
                        .request(&request, Some(&other), None, now)
                        .expect("another session is served");
                }
            }
            // Then the shared window is spent, by requests that were served.
            let last = Token::generate().unwrap();
            limits.issued(&last, now);
            assert_eq!(
                limits.request(&request, Some(&last), None, now),
                Err(Error::Busy)
            );
        }
    }

    /// Four bearers at one address filled a shared window between them
    /// (4 x 128, 4 x 64): two accounts' sessions, or one account's and
    /// its gateways' tokens. One place now draws half a window at most,
    /// however many bearers it holds, what it is refused spends nothing,
    /// and sessions elsewhere are served their whole budgets beside it.
    #[test]
    fn four_bearers_at_one_address_no_longer_fill_what_sessions_share() {
        let now = Instant::now();
        for (request, own, shared) in [
            (Request::SessionStatus, BEARER_CONTROL, SHARED_CONTROL),
            (Request::CreateObject, BEARER_DATA, SHARED_DATA),
        ] {
            let mut limits = Limits::default();
            let mut served = 0;
            for _ in 0..4 {
                let bearer = Token::generate().unwrap();
                limits.issued(&bearer, now);
                for _ in 0..own {
                    if limits
                        .request(&request, Some(&bearer), Some(place(1)), now)
                        .is_ok()
                    {
                        served += 1;
                    }
                }
            }
            assert_eq!(served, shared / 2);
            // The other half is still there, for two sessions at two
            // other addresses and all they may ask.
            for elsewhere in 2..4 {
                let session = Token::generate().unwrap();
                limits.issued(&session, now);
                for _ in 0..own {
                    limits
                        .request(&request, Some(&session), Some(place(elsewhere)), now)
                        .expect("a session elsewhere is served");
                }
            }
            // Then the window is spent, and by served requests only.
            let last = Token::generate().unwrap();
            limits.issued(&last, now);
            assert_eq!(
                limits.request(&request, Some(&last), Some(place(9)), now),
                Err(Error::Busy)
            );
            // A second later the place has its half again.
            let later = now + Duration::from_secs(1);
            let again = Token::generate().unwrap();
            limits.issued(&again, later);
            limits
                .request(&request, Some(&again), Some(place(1)), later)
                .expect("the place's next second");
        }
    }

    /// The share keeps out nobody it should not: a gateway alone at its
    /// address asks all its own budget allows, second after second, and so
    /// do two gateways behind one address, which is why the share is half
    /// a window and not a quarter.
    #[test]
    fn a_gateway_alone_and_two_behind_one_address_keep_their_whole_budgets() {
        let start = Instant::now();
        for gateways in [1, 2] {
            let mut limits = Limits::default();
            let credentials: Vec<Token> =
                (0..gateways).map(|_| Token::generate().unwrap()).collect();
            for second in 0..5 {
                let now = start + Duration::from_secs(second);
                for credential in &credentials {
                    limits.issued(credential, now);
                    for _ in 0..BEARER_CONTROL {
                        limits
                            .request(&check(), Some(credential), Some(place(7)), now)
                            .expect("a gateway's catch-up");
                    }
                    for _ in 0..BEARER_DATA {
                        let asked = Request::GatewayStatus;
                        limits
                            .request(&asked, Some(credential), Some(place(7)), now)
                            .expect("a gateway's own request");
                    }
                }
            }
        }
    }

    /// Reading finished matches spends a quarter of a gateway's data
    /// requests at most; what its running matches need is still there.
    #[test]
    fn lists_of_finished_matches_leave_the_running_ones_their_requests() {
        use central_api::ranked::{HostRequest, SeatProof};
        let now = Instant::now();
        let mut limits = Limits::default();
        let gateway = Token::generate().unwrap();
        limits.issued(&gateway, now);
        let host = |request| Request::RankedHost { request };
        let list = host(HostRequest::Played {
            proof: SeatProof::from_bytes([1; 16]),
            before: None,
        });
        let public = host(HostRequest::PublicPlayed {
            handle: "Synthetic#0007".into(),
            before: None,
        });
        let running = host(HostRequest::AiSeats { match_id: [1; 16] });
        let mut ask = |request: &Request, now| {
            (0..BEARER_DATA)
                .filter(|_| {
                    limits
                        .request(request, Some(&gateway), Some(place(1)), now)
                        .is_ok()
                })
                .count()
        };
        let names = Request::GatewayPlayers {
            accounts: vec![[1; 16]],
        };
        assert_eq!(ask(&list, now), BEARER_VIEWING as usize);
        assert_eq!(ask(&public, now), 0);
        assert_eq!(ask(&names, now), 0);
        assert_eq!(ask(&running, now), (BEARER_DATA - BEARER_VIEWING) as usize);
        let later = now + Duration::from_secs(1);
        assert_eq!(ask(&names, later), BEARER_VIEWING as usize);
        assert_eq!(ask(&list, later), 0);
        let next = later + Duration::from_secs(1);
        assert_eq!(ask(&public, next), BEARER_VIEWING as usize);
        assert_eq!(ask(&list, next), 0);
        assert_eq!(ask(&names, next), 0);
    }

    #[test]
    fn ranked_visits_share_the_recording_budget_and_leave_room_to_settle() {
        use central_api::ranked::{HostRequest, Outcome, SeatProof, WatchRequest};
        let now = Instant::now();
        let mut limits = Limits::default();
        let watch = |viewer| {
            Request::RankedWatch(WatchRequest {
                match_id: [1; 16],
                game: [2; 16],
                player: SeatProof::from_bytes([3; 16]),
                viewer,
            })
        };
        let offer = watch(None);
        let visit = watch(Some(SeatProof::from_bytes([4; 16])));
        let first = Token::generate().unwrap();
        let second = Token::generate().unwrap();
        for token in [&first, &second] {
            answer_of(&mut limits, &offer, token, None, Some([5; 16]));
        }
        let mut ask = |request, token, count| {
            drawn_by(&mut limits, request, token, Some(place(1)), count, now)
        };
        assert_eq!(ask(&offer, &first, 1), (1, None));
        assert_eq!(
            ask(&visit, &second, BEARER_VIEWING),
            (BEARER_VIEWING - 1, Some(Error::Busy))
        );
        let names = Request::GatewayPlayers {
            accounts: vec![[1; 16]],
        };
        assert_eq!(ask(&names, &first, 1), (0, Some(Error::Busy)));
        let finish = Request::RankedHost {
            request: HostRequest::Finish {
                match_id: [1; 16],
                game: [2; 16],
                outcome: Outcome::Draw,
            },
        };
        assert_eq!(
            ask(&finish, &first, BEARER_DATA),
            (BEARER_DATA - BEARER_VIEWING, Some(Error::Busy))
        );
    }

    /// A household: six signed-in clients behind one address, each asking
    /// eight control and eight data requests every second, far more than a
    /// client's polling. None is refused, in any second.
    #[test]
    fn a_household_s_clients_are_served_within_their_address_s_share() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let home = Some(place(3));
        let sessions: Vec<Token> = (0..6).map(|_| Token::generate().unwrap()).collect();
        for session in &sessions {
            limits.issued(session, start);
        }
        for second in 0..10 {
            let now = start + Duration::from_secs(second);
            for _ in 0..8 {
                for session in &sessions {
                    limits
                        .request(&Request::SessionStatus, Some(session), home, now)
                        .expect("a client's status");
                    limits
                        .request(&Request::ReadDocument, Some(session), home, now)
                        .expect("a client's read");
                }
            }
        }
    }

    /// The official gateway runs on Central's host. Its bridge asks its
    /// whole budget whether its requests come with the host's own address
    /// or with none, and also while another address spends its half of
    /// the window: a request the listener knows no place of has no share
    /// to draw on, and the bridge's address holds nobody else.
    #[test]
    fn the_official_gateway_on_central_s_host_is_served_beside_a_full_address() {
        let now = Instant::now();
        for host in [None, Some(Place::V4([127, 0, 0, 1]))] {
            let bridge = Token::generate().unwrap();
            let mut limits = Limits::keeping(bridge.digest());
            for _ in 0..2 {
                let bearer = Token::generate().unwrap();
                limits.issued(&bearer, now);
                for _ in 0..BEARER_CONTROL {
                    limits
                        .request(&Request::SessionStatus, Some(&bearer), Some(place(1)), now)
                        .expect("within the address's half");
                }
            }
            let third = Token::generate().unwrap();
            limits.issued(&third, now);
            assert_eq!(
                limits.request(&Request::SessionStatus, Some(&third), Some(place(1)), now),
                Err(Error::Busy)
            );
            for _ in 0..BEARER_CONTROL {
                limits
                    .request(&check(), Some(&bridge), host, now)
                    .expect("the bridge's catch-up");
            }
        }
    }

    /// A gateway's control request: the sessions that ended since its
    /// last number.
    fn check() -> Request {
        Request::GatewayRevocations { after: 0 }
    }

    /// The places' windows of the shared budgets live a second and are
    /// bounded: a served request opens one, the next second forgets it.
    #[test]
    fn a_place_s_share_of_the_shared_windows_is_forgotten_after_its_second() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let session = Token::generate().unwrap();
        limits.issued(&session, start);
        let mut refused = 0;
        for n in 0..SHARED_DATA {
            let from = Some(place(n));
            if limits
                .request(&Request::ReadDocument, Some(&session), from, start)
                .is_err()
            {
                refused += 1;
            }
        }
        // One bearer's own budget was served, each request from another
        // address; a refused request opened no window.
        assert_eq!(refused, SHARED_DATA - BEARER_DATA);
        assert_eq!(limits.sharing.len(), BEARER_DATA as usize);
        limits
            .request(
                &Request::ReadDocument,
                Some(&session),
                Some(place(0)),
                start + Duration::from_secs(1),
            )
            .unwrap();
        assert_eq!(limits.sharing.len(), 1);
        // An IPv6 subscriber's /64 is a place like any other.
        let later = start + Duration::from_secs(2);
        let subscriber = Some(Place::V6([0x20, 0x01, 0x0d, 0xb8, 0, 1, 0, 2]));
        let mut served = 0;
        for _ in 0..4 {
            let bearer = Token::generate().unwrap();
            limits.issued(&bearer, later);
            for _ in 0..BEARER_DATA {
                if limits
                    .request(&Request::ReadDocument, Some(&bearer), subscriber, later)
                    .is_ok()
                {
                    served += 1;
                }
            }
        }
        assert_eq!(served, PLACE_DATA);
    }

    /// Supplying a token is not being signed in. Requests with bearers
    /// nobody issued have a second of their own, however many addresses
    /// they come from: the budgets sessions share, the room among their
    /// bearers and the sign-ins' budget stay whole.
    #[test]
    fn bearers_nobody_issued_spend_nothing_of_what_sessions_share() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let session = Token::generate().unwrap();
        limits.issued(&session, now);
        // One address, 2,000 made-up bearers in one second.
        let mut passed = 0;
        for index in 0..2_000 {
            let request = if index % 2 == 0 {
                Request::SessionStatus
            } else {
                Request::CreateObject
            };
            let invented = Token::generate().unwrap();
            if limits
                .request(&request, Some(&invented), Some(place(1)), now)
                .is_ok()
            {
                passed += 1;
            }
        }
        assert_eq!(passed, UNPROVEN_PER_SECOND);
        // Nothing more this second from other addresses, or from none.
        for from in (2..200).map(|n| Some(place(n))).chain([None]) {
            let invented = Token::generate().unwrap();
            assert_eq!(
                limits.request(&Request::SessionStatus, Some(&invented), from, now),
                Err(Error::Busy)
            );
        }
        // The session beside them is served its whole budget of each kind,
        // from the flood's own address too.
        for _ in 0..BEARER_CONTROL {
            limits
                .request(&Request::SessionStatus, Some(&session), Some(place(1)), now)
                .unwrap();
        }
        for _ in 0..BEARER_DATA {
            limits
                .request(&Request::CreateObject, Some(&session), Some(place(1)), now)
                .unwrap();
        }
        // No made-up bearer took room among the sessions' bearers.
        assert_eq!(limits.peers.len(), 2);
        // And those who are signing in have their whole second.
        let discover = Request::Discover {
            username: "synthetic".into(),
        };
        assert_eq!(
            served(&mut limits, &discover, Some(place(1)), now, 40, 0),
            GLOBAL_PER_SECOND
        );
        // A refusal spent nothing: the next second is whole again.
        let next = now + Duration::from_secs(1);
        let invented = Token::generate().unwrap();
        limits
            .request(
                &Request::SessionStatus,
                Some(&invented),
                Some(place(1)),
                next,
            )
            .unwrap();
    }

    /// One address has its share of the strangers' requests in a minute
    /// and no more; another address, and a request the listener knows no
    /// place of, are served meanwhile.
    #[test]
    fn one_place_has_its_share_of_the_strangers_requests() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let mut passed = 0;
        // 25 a second, well within the second all strangers share.
        for index in 0..700_u64 {
            let now = start + Duration::from_millis(index * 40);
            let invented = Token::generate().unwrap();
            if limits
                .request(
                    &Request::SessionStatus,
                    Some(&invented),
                    Some(place(1)),
                    now,
                )
                .is_ok()
            {
                passed += 1;
            }
        }
        assert_eq!(passed, PLACE_UNPROVEN_PER_MINUTE);
        let later = start + Duration::from_secs(30);
        let invented = Token::generate().unwrap();
        assert_eq!(
            limits.request(
                &Request::ReadDocument,
                Some(&invented),
                Some(place(1)),
                later
            ),
            Err(Error::Busy)
        );
        for from in [Some(place(2)), None] {
            limits
                .request(&Request::ReadDocument, Some(&invented), from, later)
                .unwrap();
        }
        // The share is the strangers' alone: the place signs in meanwhile,
        // and a session there is served.
        limits
            .request(&Request::Terms, None, Some(place(1)), later)
            .unwrap();
        let session = Token::generate().unwrap();
        limits.issued(&session, later);
        limits
            .request(
                &Request::SessionStatus,
                Some(&session),
                Some(place(1)),
                later,
            )
            .unwrap();
        // Its minute over, the place is served again.
        limits
            .request(
                &Request::ReadDocument,
                Some(&invented),
                Some(place(1)),
                start + Duration::from_secs(60),
            )
            .unwrap();
    }

    /// Whether `token` counts as a session's: its control requests then
    /// have the bearer's own budget, a stranger's the strangers' second.
    fn vouched(limits: &Limits, token: &Token, now: Instant) -> bool {
        limits.proven.holds(&token.digest(), now)
    }

    /// An answer, and the store saying the bearer is nobody's gateway's.
    fn answer(limits: &mut Limits, request: &Request, token: &Token, refused: Option<Error>) {
        answer_of(limits, request, token, refused, None);
    }

    /// An answer, and the store saying whose gateways the bearer is of.
    fn answer_of(
        limits: &mut Limits,
        request: &Request,
        token: &Token,
        refused: Option<Error>,
        owner: Option<[u8; 16]>,
    ) {
        let told = told(request, Some(token)).expect("counted by its bearer");
        let now = Instant::now();
        if limits.answered(&told, refused.as_ref(), now) {
            limits.vouch(&told, owner, now);
        }
    }

    /// One account holds eight gateways and eight tokens for each, and its
    /// own two sessions. Counted one by one, four of the tokens filled
    /// what all sessions share. Counted together they have one bearer's
    /// budget, from however many addresses, and with the account's two
    /// sessions that is three budgets of the four a window holds.
    #[test]
    fn one_account_s_gateway_bearers_are_counted_together() {
        let now = Instant::now();
        for (request, own, shared) in [
            (check(), BEARER_CONTROL, SHARED_CONTROL),
            (Request::GatewayStatus, BEARER_DATA, SHARED_DATA),
        ] {
            let mut limits = Limits::default();
            let owner = [7; 16];
            let mut served = 0;
            for gateway in 0..8 {
                let token = Token::generate().unwrap();
                answer_of(
                    &mut limits,
                    &Request::GatewayStatus,
                    &token,
                    None,
                    Some(owner),
                );
                assert!(vouched(&limits, &token, now));
                for _ in 0..own {
                    if limits
                        .request(&request, Some(&token), Some(place(gateway)), now)
                        .is_ok()
                    {
                        served += 1;
                    }
                }
            }
            assert_eq!(served, own);
            // The owner's two sessions beside them, at two more addresses.
            for session in 0..2 {
                let token = Token::generate().unwrap();
                limits.issued(&token, now);
                assert_eq!(
                    served_with(&mut limits, &request, &token, place(20 + session), now, own),
                    own
                );
            }
            // A quarter of the window is left for someone else's session.
            let other = Token::generate().unwrap();
            limits.issued(&other, now);
            assert_eq!(
                served_with(&mut limits, &request, &other, place(30), now, shared),
                own
            );
            // Another account's gateway has a budget of its own.
            let later = now + Duration::from_secs(1);
            let theirs = Token::generate().unwrap();
            answer_of(
                &mut limits,
                &Request::GatewayStatus,
                &theirs,
                None,
                Some([8; 16]),
            );
            let mine = Token::generate().unwrap();
            answer_of(
                &mut limits,
                &Request::GatewayStatus,
                &mine,
                None,
                Some(owner),
            );
            assert_eq!(
                served_with(&mut limits, &request, &mine, place(1), later, own),
                own
            );
            assert_eq!(
                served_with(&mut limits, &request, &theirs, place(2), later, own),
                own
            );
        }
    }

    /// `count` requests with `bearer` at one instant; how many were served.
    fn served_with(
        limits: &mut Limits,
        request: &Request,
        bearer: &Token,
        from: Place,
        now: Instant,
        count: u32,
    ) -> u32 {
        let mut served = 0;
        for _ in 0..count {
            if limits
                .request(request, Some(bearer), Some(from), now)
                .is_ok()
            {
                served += 1;
            }
        }
        served
    }

    /// An answer vouches for a bearer only once the store has said whose
    /// it is. Until then, and when the store could not be asked, the
    /// bearer waits with the strangers; one that is vouched for is never
    /// asked about again, and keeps its owner when it is vouched for anew.
    #[test]
    fn a_bearer_is_vouched_for_once_the_store_said_whose_it_is() {
        let now = Instant::now();
        let bridge = Token::generate().unwrap();
        let mut limits = Limits::keeping(bridge.digest());
        let token = Token::generate().unwrap();
        let status = told(&Request::GatewayStatus, Some(&token)).unwrap();
        assert!(limits.answered(&status, None, now), "nobody knows whose");
        assert!(!vouched(&limits, &token, now), "and nobody was asked yet");
        // The store did not answer: asked again with the next answer.
        assert!(limits.answered(&status, None, now));
        limits.vouch(&status, Some([7; 16]), now);
        assert!(vouched(&limits, &token, now));
        assert!(!limits.answered(&status, None, now), "known from here on");
        assert!(limits.proven.unit(&token.digest(), now) == Some(Unit::Owner([7; 16])));
        // A refusal, or an answer that tells nothing, asks nobody.
        let stranger = Token::generate().unwrap();
        let refused = told(&Request::GatewayStatus, Some(&stranger)).unwrap();
        assert!(!limits.answered(&refused, Some(&Error::Rejected), now));
        let silent = told(&Request::KeyCheckStatus, Some(&stranger));
        assert!(silent.is_none_or(|silent| !limits.answered(&silent, None, now)));
        // The bridge is configured: nobody is asked whose it is.
        let beat = told(&Request::GatewayStatus, Some(&bridge)).unwrap();
        assert!(!limits.answered(&beat, None, now));
        assert!(limits.proven.unit(&bridge.digest(), now) == Some(Unit::Bearer(bridge.digest())));
        // Four refusals take the vouching back, and the owner with it:
        // the next answer asks the store again.
        for _ in 0..REFUSALS {
            assert!(!limits.answered(&status, Some(&Error::Rejected), now));
        }
        assert!(!vouched(&limits, &token, now));
        assert!(limits.answered(&status, None, now));
    }

    /// No request carries a player's secret any more: a gateway checks a
    /// player's token by itself (`docs/gateways/gateway-registry.md` §"Session
    /// tokens"). So each of a gateway's own requests, refused [`REFUSALS`]
    /// times in a row, says its credential ended, and one fewer does not.
    #[test]
    fn a_gateway_s_own_requests_refused_in_a_row_end_its_credential() {
        let now = Instant::now();
        for asked in [
            Request::GatewayStatus,
            Request::GatewayRevocations { after: 0 },
            Request::RegisterInvalidate {
                path: "/auth/central/invalidate".into(),
            },
        ] {
            let mut limits = Limits::default();
            let gateway = Token::generate().unwrap();
            answer(&mut limits, &Request::GatewayStatus, &gateway, None);
            assert!(vouched(&limits, &gateway, now));
            for _ in 0..REFUSALS - 1 {
                answer(&mut limits, &asked, &gateway, Some(Error::Rejected));
            }
            assert!(vouched(&limits, &gateway, now));
            answer(&mut limits, &asked, &gateway, Some(Error::Rejected));
            assert!(!vouched(&limits, &gateway, now));
        }
    }

    #[test]
    fn an_answer_vouches_for_a_bearer_and_refusals_take_it_back() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        // Asking vouches for nothing, and neither does an answer to a
        // request that is not on the list, nor one that anyone is given.
        limits
            .request(&Request::SessionStatus, Some(&token), None, now)
            .unwrap();
        answer(&mut limits, &Request::AccountExport, &token, None);
        answer(&mut limits, &Request::Logout, &token, None);
        assert!(!vouched(&limits, &token, now));
        // A refusal vouches for nothing either.
        answer(
            &mut limits,
            &Request::SessionStatus,
            &token,
            Some(Error::Rejected),
        );
        assert!(!vouched(&limits, &token, now));
        // A session's status, answered, does.
        answer(&mut limits, &Request::SessionStatus, &token, None);
        assert!(vouched(&limits, &token, now));
        // Three refusals in a row leave it, whatever else was not served.
        for refused in [
            Error::Rejected,
            Error::Busy,
            Error::Rejected,
            Error::Unavailable,
            Error::Conflict,
            Error::TermsRequired,
            Error::Rejected,
        ] {
            answer(&mut limits, &Request::ReadDocument, &token, Some(refused));
        }
        assert!(vouched(&limits, &token, now));
        // An answer that vouches starts the count again.
        answer(&mut limits, &Request::ReadDocument, &token, None);
        for _ in 0..REFUSALS - 1 {
            answer(
                &mut limits,
                &Request::SetDisplayName {
                    display_name: "Synthetic".into(),
                },
                &token,
                Some(Error::Rejected),
            );
        }
        assert!(vouched(&limits, &token, now));
        // The fourth in a row takes it back.
        answer(
            &mut limits,
            &Request::SessionStatus,
            &token,
            Some(Error::Rejected),
        );
        assert!(!vouched(&limits, &token, now));
        // So does the session's end, at once: its logout, a pairing's
        // cancelling (answered alike for any token), a password change's
        // finish and a deletion's.
        for ending in [
            Request::Logout,
            Request::PairCancel {
                handle: Token::generate().unwrap(),
            },
            Request::ChangePasswordFinish {
                attempt: Token::generate().unwrap(),
                proof: Vec::new(),
                record: Vec::new(),
                wrapped_master: Vec::new(),
            },
            Request::DeleteAccountFinish {
                attempt: Token::generate().unwrap(),
                proof: Vec::new(),
            },
        ] {
            limits.issued(&token, now);
            assert!(vouched(&limits, &token, now));
            answer(&mut limits, &ending, &token, None);
            assert!(!vouched(&limits, &token, now));
        }
        // A request that is not counted by its bearer says nothing of it.
        for request in [
            Request::Terms,
            Request::Discover {
                username: "synthetic".into(),
            },
            Request::PairPoll {
                handle: Token::generate().unwrap(),
            },
        ] {
            assert!(told(&request, Some(&token)).is_none());
        }
        assert!(told(&Request::SessionStatus, None).is_none());
    }

    #[test]
    fn a_bearer_is_vouched_for_for_half_an_hour_after_its_last_answer() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        limits.issued(&token, start);
        assert!(vouched(&limits, &token, at(PROVEN_SECONDS - 1)));
        assert!(!vouched(&limits, &token, at(PROVEN_SECONDS)));
        // Every answer that vouches starts the half hour again.
        let told = told(&Request::RenewSession, Some(&token)).unwrap();
        assert!(
            !limits.answered(&told, None, at(600)),
            "held: nobody is asked"
        );
        assert!(vouched(&limits, &token, at(600 + PROVEN_SECONDS - 1)));
        assert!(!vouched(&limits, &token, at(600 + PROVEN_SECONDS)));
        // After it the session's next request is a stranger's, is served
        // as one, and its answer vouches for it again.
        let later = at(600 + PROVEN_SECONDS);
        limits
            .request(&Request::RenewSession, Some(&token), Some(place(1)), later)
            .unwrap();
        assert!(limits.peers.is_empty());
        assert!(limits.answered(&told, None, later), "whose it is, is asked");
        limits.vouch(&told, None, later);
        limits
            .request(&Request::RenewSession, Some(&token), Some(place(1)), later)
            .unwrap();
        assert_eq!(limits.peers.len(), 1);
    }

    #[test]
    fn the_bridge_is_vouched_for_from_the_start_and_for_good() {
        let now = Instant::now();
        let bridge = Token::generate().unwrap();
        let mut limits = Limits::keeping(bridge.digest());
        assert!(vouched(&limits, &bridge, now));
        for _ in 0..2 * REFUSALS {
            answer(
                &mut limits,
                &Request::GatewayRevocations { after: 0 },
                &bridge,
                Some(Error::Rejected),
            );
        }
        answer(&mut limits, &Request::Logout, &bridge, None);
        let later = now + Duration::from_secs(10 * PROVEN_SECONDS);
        assert!(vouched(&limits, &bridge, later));
        // No other token is.
        assert!(!vouched(&limits, &Token::generate().unwrap(), now));
    }

    #[test]
    fn the_vouched_for_bearers_are_bounded_and_forgotten() {
        let start = Instant::now();
        let digest = |n: usize| {
            let mut digest = [0; 32];
            digest[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
            digest
        };
        let mut proven = Proven::default();
        for n in 0..PROVEN {
            // The first is the oldest; the rest came a second later.
            proven.mark(
                digest(n),
                None,
                start + Duration::from_secs(u64::from(n > 0)),
            );
        }
        assert_eq!(proven.known.len(), PROVEN);
        let soon = start + Duration::from_secs(2);
        // Vouched for again, a bearer needs no new room.
        proven.mark(digest(1), None, soon);
        assert_eq!(proven.known.len(), PROVEN);
        assert!(proven.holds(&digest(0), soon));
        // One more takes the place of the one last vouched for longest ago.
        proven.mark(digest(PROVEN), None, soon);
        assert_eq!(proven.known.len(), PROVEN);
        assert!(!proven.holds(&digest(0), soon));
        assert!(proven.holds(&digest(1), soon) && proven.holds(&digest(PROVEN), soon));
        // Half an hour on, the next one sweeps everything that passed.
        let later = start + Duration::from_secs(PROVEN_SECONDS + 60);
        proven.mark(digest(7), None, later);
        assert_eq!(proven.known.len(), 1);
    }

    fn place(n: u32) -> Place {
        Place::V4(n.to_be_bytes())
    }

    /// `count` requests of `place`, one every `step` milliseconds from
    /// `from` on; how many were served.
    fn served(
        limits: &mut Limits,
        request: &Request,
        from: Option<Place>,
        start: Instant,
        count: u32,
        step: u64,
    ) -> u32 {
        let mut served = 0;
        for index in 0..u64::from(count) {
            let now = start + Duration::from_millis(index * step);
            if limits.request(request, None, from, now).is_ok() {
                served += 1;
            }
        }
        served
    }

    #[test]
    fn one_place_draws_its_share_of_what_everyone_signs_in_with_and_no_more() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let discover = Request::Discover {
            username: "synthetic".into(),
        };
        // As fast as the shared budget lets one address go (32 a second):
        // 600 in the minute, whatever it asks, and nothing after.
        assert_eq!(
            served(&mut limits, &discover, Some(place(1)), start, 700, 40),
            PLACE_PER_MINUTE
        );
        let later = start + Duration::from_secs(30);
        for request in [
            &discover,
            &Request::Terms,
            &Request::SessionStatus,
            &Request::LoginFinish {
                attempt: Token::generate().unwrap(),
                message: Vec::new(),
            },
        ] {
            assert_eq!(
                limits.request(request, None, Some(place(1)), later),
                Err(Error::Busy)
            );
            // Everyone else is served meanwhile, and so is a request the
            // listener knows no place of.
            limits
                .request(request, None, Some(place(2)), later)
                .unwrap();
            limits.request(request, None, None, later).unwrap();
        }
        // A request with a session draws on its session's budgets instead.
        let token = Token::generate().unwrap();
        limits.issued(&token, later);
        limits
            .request(&Request::SessionStatus, Some(&token), Some(place(1)), later)
            .unwrap();
        // Its minute over, the place is served again.
        let next = start + Duration::from_secs(60);
        limits
            .request(&discover, None, Some(place(1)), next)
            .unwrap();
        // Refusals spent nothing of anyone's: the second is still whole.
        assert_eq!(
            served(&mut limits, &discover, Some(place(3)), next, 40, 0),
            31
        );
    }

    #[test]
    fn a_report_s_routes_draw_on_the_same_share() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let mut passed = 0;
        for index in 0..700_u64 {
            let now = start + Duration::from_millis(index * 40);
            if limits.global(Some(place(1)), now).is_ok() {
                passed += 1;
            }
        }
        assert_eq!(passed, PLACE_PER_MINUTE);
        let later = start + Duration::from_secs(30);
        assert_eq!(limits.global(Some(place(1)), later), Err(Error::Busy));
        assert_eq!(
            limits.request(&Request::Terms, None, Some(place(1)), later),
            Err(Error::Busy)
        );
        limits.global(Some(place(2)), later).unwrap();
    }

    /// Four addresses that keep up their share spend the second everyone
    /// signs in with. A place that asked little in its minute still has a
    /// few requests a second beside them: a household signs in meanwhile.
    /// The four get nothing of it, nor does a request without a place.
    #[test]
    fn a_place_that_asked_little_still_signs_in_while_four_spend_the_second() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let discover = Request::Discover {
            username: "synthetic".into(),
        };
        // Six seconds of eight a second each: 32 a second between them,
        // and each of them past what counts as little.
        for second in 0..=5 {
            let now = start + Duration::from_secs(second);
            for flooding in 1..=4 {
                assert_eq!(
                    served(&mut limits, &discover, Some(place(flooding)), now, 8, 0),
                    8
                );
            }
        }
        let now = start + Duration::from_secs(5);
        // The second is spent: nothing for the four, nothing without a place.
        assert_eq!(
            limits.request(&discover, None, Some(place(1)), now),
            Err(Error::Busy)
        );
        assert_eq!(limits.request(&discover, None, None, now), Err(Error::Busy));
        // A sign-in from somewhere else is three to five such requests.
        for _ in 0..5 {
            limits
                .request(&discover, None, Some(place(20)), now)
                .expect("a place that asked little is served");
        }
        // The spare requests are a few a second, for all such places.
        assert_eq!(
            served(&mut limits, &discover, Some(place(21)), now, 9, 0),
            RESERVE_PER_SECOND - 5
        );
        assert_eq!(
            limits.request(&discover, None, Some(place(22)), now),
            Err(Error::Busy)
        );
    }

    /// The spare requests are for a place only while it has asked little:
    /// past [`LIGHT_PER_MINUTE`] in its minute it shares the second with
    /// everyone again, so no address draws more of them than that.
    #[test]
    fn a_place_draws_the_spare_requests_only_while_it_asked_little() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let mut through = 0;
        for tenth in 0..100_u64 {
            let now = start + Duration::from_millis(tenth * 100);
            // Everyone's second is spent at once, by requests without a place.
            while limits.global(None, now).is_ok() {}
            if limits.global(Some(place(5)), now).is_ok() {
                through += 1;
            }
        }
        assert_eq!(through, LIGHT_PER_MINUTE);
        // Its minute over, it counts as a place that asked little again.
        let next = start + MINUTE;
        while limits.global(None, next).is_ok() {}
        limits.global(Some(place(5)), next).unwrap();
    }

    /// An IPv6 subscriber often holds a /56 or a /48: hundreds or
    /// thousands of /64s, each a place of its own. For the spare requests
    /// they are one: how little a place asked is counted by the /48
    /// around it, so one block draws what one address does.
    #[test]
    fn an_ipv6_block_draws_the_spare_requests_as_one_place() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let subscriber =
            |block: u8, part: u8| Some(Place::V6([0x20, 0x01, 0x0d, 0xb8, 0, block, 0, part]));
        let mut through = 0;
        for tenth in 0..100_u8 {
            let now = start + Duration::from_millis(u64::from(tenth) * 100);
            while limits.global(None, now).is_ok() {}
            // Another /64 of the same /48 each time.
            if limits.global(subscriber(1, tenth), now).is_ok() {
                through += 1;
            }
        }
        assert_eq!(through, LIGHT_PER_MINUTE);
        // Another block, and an IPv4 address, have asked nothing yet.
        let now = start + Duration::from_secs(10);
        while limits.global(None, now).is_ok() {}
        limits.global(subscriber(2, 0), now).unwrap();
        limits.global(Some(place(6)), now).unwrap();
    }

    #[test]
    fn one_place_polls_four_pairings_and_spends_no_sign_in() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let poll = Request::PairPoll {
            handle: Token::generate().unwrap(),
        };
        assert_eq!(
            served(&mut limits, &poll, Some(place(1)), start, 300, 20),
            PLACE_PAIRING_PER_MINUTE
        );
        let later = start + Duration::from_secs(30);
        assert_eq!(
            limits.request(&poll, None, Some(place(1)), later),
            Err(Error::Busy)
        );
        limits.request(&poll, None, Some(place(2)), later).unwrap();
        // The polls spent nothing of the place's other requests.
        limits
            .request(&Request::Terms, None, Some(place(1)), later)
            .unwrap();
    }

    #[test]
    fn places_are_forgotten_after_their_minute_and_none_is_refused_for_room() {
        let start = Instant::now();
        let mut places = Places::default();
        for n in 0..u32::try_from(PLACES).unwrap() {
            places.spend(Some(place(n)), start);
        }
        assert_eq!(places.windows.len(), PLACES);
        // Full of live minutes (more than the shared budget lets in): a
        // newcomer takes the oldest one's room.
        let soon = start + Duration::from_secs(1);
        places.spend(Some(place(u32::MAX)), soon);
        assert_eq!(places.windows.len(), PLACES);
        assert!(!places.fits(Some(place(u32::MAX)), soon, 1));
        // A minute on, the next request sweeps everything that passed.
        let later = start + Duration::from_secs(61);
        places.spend(Some(place(7)), later);
        assert_eq!(places.windows.len(), 1);
        // No place: nothing is kept, and nothing refuses.
        places.spend(None, later);
        assert!(places.fits(None, later, 0));
        assert_eq!(places.windows.len(), 1);
    }
    #[test]
    fn supplying_a_bearer_never_bypasses_the_authentication_budget() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        let request = Request::Discover {
            username: "synthetic".into(),
        };
        for _ in 0..32 {
            limits.request(&request, Some(&token), None, now).unwrap();
        }
        assert_eq!(limits.request(&request, None, None, now), Err(Error::Busy));
        assert_eq!(
            limits.request(&request, Some(&Token::generate().unwrap()), None, now),
            Err(Error::Busy)
        );
    }
    /// A registration challenge spends the budget all callers share,
    /// whichever way it is asked and whatever token comes with it: the
    /// table of challenges is sized by that budget.
    #[test]
    fn a_registration_challenge_spends_the_global_budget_with_or_without_a_token() {
        let now = Instant::now();
        for request in [
            Request::RegisterChallenge,
            Request::RegisterChallengeFor { signals: 0 },
            Request::RegisterInviteChallenge {
                signals: 0,
                invite_code: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            },
        ] {
            let mut limits = Limits::default();
            for _ in 0..GLOBAL_PER_SECOND / 2 {
                limits.request(&request, None, None, now).unwrap();
                limits
                    .request(&request, Some(&Token::generate().unwrap()), None, now)
                    .unwrap();
            }
            assert_eq!(limits.request(&request, None, None, now), Err(Error::Busy));
            assert_eq!(
                limits.request(&request, Some(&Token::generate().unwrap()), None, now),
                Err(Error::Busy)
            );
            limits
                .request(&request, None, None, now + Duration::from_secs(1))
                .unwrap();
        }
    }

    #[test]
    fn both_book_reads_share_the_profile_budget_even_with_a_bearer() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        limits.issued(&token, now);
        let handle = "Synthetic#0007".to_owned();
        let profile = Request::PublicProfile {
            handle: handle.clone(),
        };
        for _ in 0..GLOBAL_PER_SECOND {
            limits.request(&profile, None, None, now).unwrap();
        }
        for request in [
            Request::PlayerSeasons {
                handle: handle.clone(),
            },
            Request::PlayerDecks { handle },
        ] {
            assert_eq!(limits.request(&request, None, None, now), Err(Error::Busy));
            assert_eq!(
                limits.request(&request, Some(&token), None, now),
                Err(Error::Busy)
            );
        }
    }

    #[test]
    fn the_figures_spend_the_public_budget_and_a_pulse_a_heartbeat_s() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let token = Token::generate().unwrap();
        let figures = Request::PublicFigures { after: None };
        // Public: a bearer sent along buys no budget of its own.
        for _ in 0..GLOBAL_PER_SECOND {
            limits.request(&figures, Some(&token), None, now).unwrap();
        }
        for request in [&figures, &Request::GatewayDirectory { after: None }] {
            assert_eq!(limits.request(request, None, None, now), Err(Error::Busy));
            assert_eq!(
                limits.request(request, Some(&token), None, now),
                Err(Error::Busy)
            );
        }
        // A pulse and a heartbeat are one credential's same 64 a second.
        limits.issued(&token, now);
        let metadata = || central_api::gateway::GatewayMetadata {
            name: "Synthetic".into(),
            version: "1".into(),
            website: "https://gateway.invalid/".into(),
        };
        let pulse = Request::GatewayPulse {
            metadata: metadata(),
            activity: central_api::gateway::GatewayActivity {
                players: 1,
                playing: 1,
                tables: 1,
                games: 1,
            },
        };
        let heartbeat = Request::GatewayHeartbeat {
            metadata: metadata(),
        };
        for sent in 0..64 {
            let request = if sent % 2 == 0 { &pulse } else { &heartbeat };
            limits.request(request, Some(&token), None, now).unwrap();
        }
        for request in [&pulse, &heartbeat] {
            assert_eq!(
                limits.request(request, Some(&token), None, now),
                Err(Error::Busy)
            );
        }
        // Without a credential a pulse is one more public request, refused
        // here with the budget and by dispatch otherwise.
        assert_eq!(limits.request(&pulse, None, None, now), Err(Error::Busy));
        // Neither took anything from a session's checks.
        limits
            .request(&Request::SessionStatus, Some(&token), None, now)
            .unwrap();
        limits
            .request(&figures, None, None, now + Duration::from_secs(1))
            .unwrap();
    }

    /// A report token has its hour's requests and, among them, its downloads;
    /// another token's are its own, and filing is counted apart.
    #[test]
    fn a_report_token_has_its_requests_and_among_them_its_downloads() {
        use central_api::report_tokens::{DOWNLOADS_PER_HOUR, REQUESTS_PER_HOUR};
        let start = Instant::now();
        let hour = Duration::from_secs(3_600);
        let (one, two) = ([1; 16], [2; 16]);
        let mut limits = Limits::default();
        for _ in 0..DOWNLOADS_PER_HOUR {
            limits.report_token(one, 1, 1, start).unwrap();
        }
        assert_eq!(limits.report_token(one, 1, 1, start), Err(Error::Busy));
        // a refused download spent nothing: the other requests are whole,
        // and a selection's twenty fit while they are there
        for _ in DOWNLOADS_PER_HOUR..REQUESTS_PER_HOUR - 20 {
            limits.report_token(one, 1, 0, start).unwrap();
        }
        limits.report_token(one, 1, 0, start).unwrap();
        assert_eq!(limits.report_token(one, 20, 0, start), Err(Error::Busy));
        limits.report_token(one, 19, 0, start).unwrap();
        let late = start + hour.saturating_sub(Duration::from_secs(1));
        assert_eq!(limits.report_token(one, 1, 0, late), Err(Error::Busy));
        assert_eq!(
            limits.report_token(one, u32::MAX, 0, late),
            Err(Error::Busy)
        );
        limits.report_token(two, 1, 1, late).unwrap();
        // what it files is counted apart from what it asks
        limits.report(one, late).unwrap();
        limits.report_token(one, 1, 1, start + hour).unwrap();
        // nothing is kept of a token whose hour is over
        limits.report_token(one, 1, 0, start + 3 * hour).unwrap();
        assert_eq!(limits.report_tokens.len(), 1);
    }

    /// An AI account gets twelve runner sessions an hour. An exchange
    /// counts while the store answers it, so twelve at once fill the hour
    /// and a thirteenth is refused; one the store refused spends nothing
    /// once it ends.
    #[test]
    fn an_ai_account_has_its_exchanges_and_a_refused_one_spends_none() {
        use central_api::ai_runner::EXCHANGES_PER_HOUR;
        let start = Instant::now();
        let (one, two) = ([1; 16], [2; 16]);
        let mut limits = Limits::default();
        // refused ones, however many, spend nothing and remember nothing
        for _ in 0..1_000 {
            limits.runner_begin(one, start).unwrap();
            limits.runner_end(one, start, false);
        }
        assert!(limits.runners.is_empty());
        assert!(limits.runners_in_flight.is_empty());
        // twelve at once fill the hour before any has ended
        for _ in 0..EXCHANGES_PER_HOUR {
            limits.runner_begin(one, start).unwrap();
        }
        assert_eq!(limits.runner_begin(one, start), Err(Error::Busy));
        for _ in 0..EXCHANGES_PER_HOUR {
            limits.runner_end(one, start, true);
        }
        assert!(limits.runners_in_flight.is_empty());
        assert_eq!(limits.runner_begin(one, start), Err(Error::Busy));
        let late = start + HOUR.saturating_sub(Duration::from_secs(1));
        assert_eq!(limits.runner_begin(one, late), Err(Error::Busy));
        // another account's are its own
        limits.runner_begin(two, late).unwrap();
        limits.runner_end(two, late, false);
        // the hour over, it starts again, and the old window is forgotten
        limits.runner_begin(one, start + HOUR).unwrap();
        limits.runner_end(one, start + HOUR, false);
        limits.runner_exchanged(two, start + HOUR);
        assert_eq!(limits.runners.len(), 1);
        // a full table counts no newcomer and refuses nobody for it
        let mut full = Limits::default();
        for n in 0..RUNNERS {
            let mut account = [0; 16];
            account[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
            full.runner_exchanged(account, start);
        }
        full.runner_exchanged([0xff; 16], start);
        assert_eq!(full.runners.len(), RUNNERS);
        full.runner_begin([0xff; 16], start).unwrap();
    }

    #[test]
    fn rate_limits_expire_and_have_bounded_cardinality() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for _ in 0..32 {
            limits.global(None, now).unwrap();
        }
        assert_eq!(limits.global(None, now), Err(Error::Busy));
        limits.global(None, now + Duration::from_secs(1)).unwrap();
        for _ in 0..8 {
            limits.account([0; 16], now, 1).unwrap();
        }
        assert_eq!(limits.account([0; 16], now, 1), Err(Error::Busy));
        // However many accounts there are, none keeps another out
        // (`guesses.rs` bounds the table and what a full one forgets).
        for i in 1_u128..2048 {
            limits.account(i.to_be_bytes(), now, 1).unwrap();
        }
        assert_eq!(limits.account([0; 16], now, 1), Err(Error::Busy));
        limits
            .account([0; 16], now + Duration::from_secs(60), 1)
            .unwrap();
    }
    #[test]
    fn legacy_sign_ins_are_bounded_per_name_and_altogether() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for _ in 0..LEGACY_PER_NAME {
            limits.legacy("Synthetic", now).unwrap();
        }
        // The same name in another case is the same name.
        assert_eq!(limits.legacy("SYNTHETIC", now), Err(Error::Busy));
        for i in 1..(LEGACY_PER_MINUTE / LEGACY_PER_NAME) {
            for _ in 0..LEGACY_PER_NAME {
                limits.legacy(&format!("name{i}"), now).unwrap();
            }
        }
        assert_eq!(
            limits.legacy("fresh", now),
            Err(Error::Busy),
            "all names together are bounded too"
        );
        let later = now + Duration::from_secs(60);
        limits.legacy("synthetic", later).unwrap();
        assert_eq!(limits.legacy_names.len(), 1, "a passed minute is forgotten");
    }

    #[test]
    fn a_password_change_costs_two_sign_ins_and_nothing_when_refused() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for _ in 0..3 {
            limits.account([1; 16], now, 2).unwrap();
        }
        limits.account([1; 16], now, 1).unwrap();
        // Seven spent: a change's two do not fit, and spend nothing.
        assert_eq!(limits.account([1; 16], now, 2), Err(Error::Busy));
        limits.account([1; 16], now, 1).unwrap();
        assert_eq!(limits.account([1; 16], now, 1), Err(Error::Busy));
        limits
            .account([1; 16], now + Duration::from_secs(60), 2)
            .unwrap();
    }

    const fn v4(last: u8) -> Place {
        Place::V4([198, 51, 100, last])
    }

    #[test]
    fn one_place_draws_a_quarter_of_the_signature_checks() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for _ in 0..PLACE_SIGNATURES_PER_SECOND {
            limits.signature(Some(v4(1)), now).unwrap();
        }
        assert_eq!(limits.signature(Some(v4(1)), now), Err(Error::Busy));
        // another place, and a request with no place, are still checked
        limits.signature(Some(v4(2)), now).unwrap();
        limits.signature(None, now).unwrap();
        // and the place itself the next second
        limits
            .signature(Some(v4(1)), now + Duration::from_secs(1))
            .unwrap();
    }

    #[test]
    fn four_places_spend_the_second_and_nothing_is_checked_past_it() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for last in 1..=4 {
            for _ in 0..PLACE_SIGNATURES_PER_SECOND {
                limits.signature(Some(v4(last)), now).unwrap();
            }
        }
        assert_eq!(limits.signature(Some(v4(5)), now), Err(Error::Busy));
        assert_eq!(limits.signature(None, now), Err(Error::Busy));
        limits
            .signature(None, now + Duration::from_secs(1))
            .unwrap();
    }

    #[test]
    fn a_place_past_its_share_spends_nothing_of_what_all_share() {
        let now = Instant::now();
        let mut limits = Limits::default();
        for _ in 0..3 * PLACE_SIGNATURES_PER_SECOND {
            let _ = limits.signature(Some(v4(1)), now);
        }
        // three more places take the rest of the second, and exactly that
        for last in 2..=4 {
            for _ in 0..PLACE_SIGNATURES_PER_SECOND {
                limits.signature(Some(v4(last)), now).unwrap();
            }
        }
        assert_eq!(limits.signature(Some(v4(5)), now), Err(Error::Busy));
    }

    #[test]
    fn the_64s_of_one_ipv6_48_share_one_share_of_the_signature_checks() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let at = |fifth: u8, sixth: u8, seventh: u8| {
            Some(Place::V6([
                0x20, 0x01, 0x0d, 0xb8, 0, fifth, sixth, seventh,
            ]))
        };
        for seventh in 0..=u8::MAX {
            limits.signature(at(1, 0, seventh), now).unwrap();
        }
        assert_eq!(limits.signature(at(1, 1, 0), now), Err(Error::Busy));
        limits.signature(at(2, 0, 0), now).unwrap();
    }

    #[test]
    fn only_a_vouched_session_s_token_is_remembered_and_a_place_only_so_often() {
        let now = Instant::now();
        let mut limits = Limits::default();
        let stranger = Token::generate().unwrap();
        // verified, but no answer vouched for its session: not remembered
        assert!(!limits.may_remember(&stranger.digest(), Some(v4(1)), now));
        let mut sessions = Vec::new();
        for _ in 0..=PLACE_REMEMBERED_PER_MINUTE {
            let session = Token::generate().unwrap();
            limits.issued(&session, now);
            sessions.push(session);
        }
        let (last, first) = sessions.split_last().unwrap();
        for session in first {
            assert!(limits.may_remember(&session.digest(), Some(v4(1)), now));
        }
        // the place's minute is spent; another place, or none, may go on
        assert!(!limits.may_remember(&last.digest(), Some(v4(1)), now));
        assert!(limits.may_remember(&last.digest(), Some(v4(2)), now));
        assert!(limits.may_remember(&last.digest(), None, now));
        assert!(limits.may_remember(&last.digest(), Some(v4(1)), now + MINUTE));
        // a session that ended is no longer vouched for
        let told = told(&Request::Logout, Some(last)).unwrap();
        assert!(!limits.answered(&told, None, now));
        assert!(!limits.may_remember(&last.digest(), Some(v4(3)), now));
    }

    #[test]
    fn the_places_of_the_signature_checks_stay_bounded_and_a_new_one_is_still_counted() {
        let start = Instant::now();
        let mut limits = Limits::default();
        let mut next = 0_u32;
        for second in 0..8_u64 {
            let now = start + Duration::from_secs(second);
            for _ in 0..SIGNATURES_PER_SECOND {
                next += 1;
                let [_, a, b, c] = next.to_be_bytes();
                limits
                    .signature(Some(Place::V4([10, a, b, c])), now)
                    .unwrap();
                assert!(limits.signers.len() <= SIGNERS);
            }
        }
    }
}
