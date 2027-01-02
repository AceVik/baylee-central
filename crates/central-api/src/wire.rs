//! Closed version-one request/response vocabulary. No secret-bearing type implements Debug.
pub use crate::gateway_order::{GatewayOrder, OrderName, SignInMode};
use crate::page::PageSocket;
use crate::terms::{TermsDocument, TermsSubject, TermsText, TermsVersion};
use crate::{SignedToken, Token};
use serde::{Deserialize, Serialize};

/// What a gateway token admits to; it never grants a general account session.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GatewayPurpose {
    /// Play at this gateway.
    Admit,
    /// Administer this gateway; current membership is mandatory at issue.
    Admin,
    /// Join or resume only the ranked game Central assigned to this native account.
    Ranked,
}

impl GatewayPurpose {
    /// Stable database representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admit => "admit",
            Self::Admin => "admin",
            Self::Ranked => "ranked",
        }
    }
}

/// What an administrator does to one running game at a gateway
/// ([`Request::GatewayActToken`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GatewayAct {
    /// End the game.
    Close,
    /// Follow the game unseen.
    Watch,
}

/// Immutable identity metadata authenticated by the configured central HTTPS endpoint.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    /// Database-generated `UUIDv7`.
    pub account: [u8; 16],
    /// Vault epoch; authentication resets never silently initialize another vault.
    pub epoch: u64,
}

/// Native client request, serialized as a tagged object. Bearer credentials belong in headers.
#[derive(Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Registered host operations for a participant's ordinary table cosmetics.
    AdventHost {
        /// Exact game and private table grant.
        request: crate::advent::table::HostRequest,
    },
    /// Session-bound seasonal puzzles and private cosmetics.
    Advent {
        /// Operation for this native account.
        request: crate::advent::Request,
    },
    /// The assistant (`docs/website/assistant.md`), for a native session of a
    /// person's account that accepted the terms.
    Assistant {
        /// A closed assistant operation; the account comes only from the session.
        request: crate::assistant::Request,
    },
    /// Issue short-lived identity access to the configured separate Tower authority.
    TowerToken {},
    /// Introspect only a Tower credential from the Authorization header.
    TowerIdentity {},
    /// Accept one verified permanent fact under a dedicated Tower issuer credential.
    TowerAward {
        /// Never accepted under a player, gateway or Tower identity credential.
        delivery: crate::tower_awards::Delivery,
    },
    /// Read this live session owner's permanent v2 Tower totals.
    TowerProgress {},
    /// Export only this live session owner's permanent receipt history.
    TowerAwardExport {
        /// Exclusive database receipt cursor; at most 128 rows per response.
        after: Option<[u8; 16]>,
    },
    /// Competitive ladders and account-owned matchmaking.
    Ranked {
        /// Public ladder read or session-owned queue command.
        request: crate::ranked::Request,
    },
    /// Ranked execution on an administrator-verified host.
    RankedHost {
        /// The authenticated host identity is resolved by Central.
        request: crate::ranked::HostRequest,
    },
    /// Ask about one live seat or one friend's visit as the verified host.
    RankedWatch(crate::ranked::WatchRequest),
    /// Global Daily/Weekly catalogue, rankings and account-owned participation.
    Challenges {
        /// Closed public or account operation; ownership comes from the session.
        request: crate::challenges::Request,
    },
    /// Restricted challenge publication and execution, for the official bridge only.
    ChallengeHost {
        /// Never accepted with an ordinary gateway credential or player session.
        request: crate::challenges::HostRequest,
    },
    /// Contacts and encrypted chat shared by native and browser sessions.
    /// Browser notification preferences and subscriptions.
    Notifications {
        /// Closed notification operation.
        request: crate::notifications::NotificationRequest,
    },
    /// Account contacts and encrypted conversations.
    Social {
        /// A closed social operation; account ownership comes only from the session.
        request: crate::social::SocialRequest,
    },
    /// Check a live session without downloading personal ciphertext or extending its lifetime.
    SessionStatus,
    /// Renew a live session: it expires 30 minutes from now, never later than
    /// 12 hours after the password sign-in that issued it, and its gateway
    /// leases follow. Answered with [`Response::Renewed`].
    RenewSession,
    /// Refresh a live browser session using the `__Host-central-refresh` cookie,
    /// issuing a fresh short-lived access cookie and rotating the 3-day sliding
    /// refresh cookie (capped at 30 days). Answered with [`Response::Renewed`].
    RefreshSession,
    /// Reserve an opaque object ID generated by PostgreSQL.
    CreateObject,
    /// Read one account-owned encrypted object.
    ReadObject {
        /// Opaque `UUIDv7` from this account's encrypted manifest.
        id: [u8; 16],
    },
    /// Paginated owned object identities for interrupted-upload reconciliation.
    ListObjects {
        /// Last ID from the preceding page; at most 100 results are returned.
        after: Option<[u8; 16]>,
    },
    /// Compare-and-swap encrypted object content.
    WriteObject {
        /// Account-owned object ID.
        id: [u8; 16],
        /// Previously authenticated revision, or zero for an unwritten reservation.
        expected_revision: u64,
        /// Client ciphertext authenticated under the next revision and object identity.
        document: Vec<u8>,
    },
    /// Tombstone an owned object without permitting recreation under the same identity.
    DeleteObject {
        /// Account-owned object ID.
        id: [u8; 16],
        /// Current object revision.
        expected_revision: u64,
    },
    /// Official bridge invalidates unfinished enrollment before a legacy password change.
    LegacyInvalidate {
        /// Original gateway account identifier; finalized accounts cannot be invalidated.
        legacy_id: String,
    },
    /// Permanently retire the bridge's enrollment reset authority after source validation.
    LegacyClose {
        /// Original gateway account identifier.
        legacy_id: String,
        /// Exact account/epoch whose decrypted source copy was restored.
        identity: Identity,
    },
    /// Request operator review of a gateway origin; registration does not approve it.
    RegisterGateway {
        /// Canonical HTTPS origin, or explicit numeric loopback in development.
        origin: String,
        /// Bounded public metadata.
        metadata: crate::gateway::GatewayMetadata,
    },
    /// Read at most 100 approved entries, ordered by immutable gateway ID.
    GatewayDirectory {
        /// Exclusive pagination cursor, or None for the first page.
        after: Option<[u8; 16]>,
    },
    /// Update only public metadata/presence using the separate heartbeat credential.
    GatewayHeartbeat {
        /// Metadata must stay on the approved origin.
        metadata: crate::gateway::GatewayMetadata,
    },
    /// A heartbeat that also reports activity: the same credential, checks,
    /// limit and answer as [`Request::GatewayHeartbeat`], and the four
    /// counts kept with the time. A plain heartbeat afterwards clears them:
    /// the gateway stopped reporting. Sending this is the operator's choice
    /// (`docs/gateways/gateway-registry.md` §"Activity and the public figures").
    GatewayPulse {
        /// Metadata must stay on the approved origin.
        metadata: crate::gateway::GatewayMetadata,
        /// The gateway's own counts, each at most
        /// [`crate::gateway::GatewayActivity::MOST`], and no more players in
        /// a game than connected.
        activity: crate::gateway::GatewayActivity,
    },
    /// Public, no credential: the number of accounts, and one page of what
    /// online gateways last reported. Answered with
    /// [`Response::PublicFigures`]; served like [`Request::GatewayDirectory`],
    /// under its budgets.
    PublicFigures {
        /// Exclusive pagination cursor, or None for the first page.
        after: Option<[u8; 16]>,
    },
    /// Public, no credential: separate human and AI totals and AI availability.
    PublicPopulation {},
    /// Public, no credential: the donation figures, sums and counts only
    /// ([`crate::funding`]). Answered with [`Response::PublicFunding`]; served
    /// like [`Request::PublicFigures`], under the same budgets. A sibling of it
    /// rather than a field, so that no reader of the figures meets a field it
    /// does not know.
    PublicFunding {},
    /// Owner-authorized, revision-checked replacement of this gateway's administrator list.
    SetGatewayAdmins {
        /// Owned gateway ID.
        gateway: [u8; 16],
        /// Expected administrator-list revision, initially 1.
        expected_revision: u64,
        /// At most 32 distinct central account IDs; the owner remains an administrator.
        accounts: Vec<[u8; 16]>,
    },
    /// Resolve a private login name. Unknown names receive the same legacy eligibility result.
    Discover {
        /// Username as entered, canonicalized by the service's versioned name policy.
        username: String,
    },
    /// First OPAQUE login message.
    LoginStart {
        /// Account mapping from discovery, checked again by the server.
        identity: Identity,
        /// KE1; exact suite length is enforced before expensive processing.
        message: Vec<u8>,
    },
    /// Final OPAQUE proof. A pending attempt is consumed on success and failure.
    LoginFinish {
        /// Random short-lived attempt capability.
        attempt: Token,
        /// KE3, not a password.
        message: Vec<u8>,
    },
    /// An AI runner trades its runner token for a native session of one AI
    /// account the token lists (`docs/play/ai-players.md` §2), on the native
    /// listener only and without an `Authorization` header. Answered with
    /// [`Response::AiRunnerSession`]; every refusal is the same `Rejected`.
    AiRunnerSession {
        /// The runner token ([`crate::ai_runner::parse_token_text`]).
        token: Token,
        /// The AI account to play.
        account: [u8; 16],
    },
    /// Authenticated legacy gateway reserves an identity after fresh password verification.
    LegacyReserve {
        /// Immutable ID at the sole configured legacy gateway; never an email match.
        legacy_id: String,
        /// Canonical username vouched for by the authenticated migration bridge.
        username: String,
        /// The legacy account's display name, kept as it is when it keeps
        /// [`crate::profile::valid_display_name`]; the bridge sends none for
        /// a name that does not, and the account chooses one on the website.
        /// Absent on the wire when `None`, so bridges built before it still
        /// decode and are still decoded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display_name: Option<String>,
        /// The legacy account's tag, kept unless another account holds it
        /// already, when it draws a new one. Absent on the wire when `None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tag: Option<u32>,
    },
    /// A legacy account's sign-in from Central's legacy store
    /// (`docs/accounts/native-login.md` §"Legacy login"), on the native listener only
    /// and only before the store's deadline: the username and the old
    /// password, which Central verifies against the gateway's hash and
    /// forgets. With the password proven and no forced change or ban in
    /// force, Central reserves the account's identity under its name and tag
    /// and answers [`Response::LegacyEnrollment`]; `Conflict` once it is
    /// enrolled. Every refusal before the proof (an unknown, closed, locked
    /// or registered name, a wrong password) is the same `Rejected`.
    LegacyLogin {
        /// Username as entered, canonicalized by the service's name policy.
        username: String,
        /// The old password; sent once, never stored or logged.
        password: crate::legacy::LegacyPassword,
    },
    /// The session's account's source snapshot again, while its move is
    /// open, with Central's terms accepted: for a client whose restored
    /// document names another digest. Answered with
    /// [`Response::LegacySnapshot`].
    LegacyExport,
    /// Read a bounded page of this restored native account's staged source.
    LegacySourcePage {
        /// Generation published at enrollment.
        generation: [u8; 32],
        /// Zero-based page index.
        page: u16,
    },
    /// Close an oversized move after publishing and reading back its encrypted library.
    LegacyFinishArchive {
        /// Generation published at enrollment.
        generation: [u8; 32],
        /// SHA-256 of the entire original account export.
        digest: [u8; 32],
        /// Monotone revision of the verified encrypted root document.
        revision: u64,
        /// Ordered live encrypted object identities and revisions.
        inventory: [u8; 32],
    },
    /// Close the session's account's move once its document is restored,
    /// with Central's terms accepted: `digest` must be the stored
    /// snapshot's. The account's row leaves the legacy store; the official
    /// gateway learns the link at the account's next admission there. Again
    /// after the close is `Done`; a wrong digest is `Conflict`.
    LegacyLink {
        /// The source digest the restored document holds.
        digest: [u8; 32],
    },
    /// Carry a legacy account's display name and tag once, for an account
    /// reserved before Central kept them (bridge only): `Done` when they were
    /// set, `Conflict` when the account has its tag already (and with it any
    /// name), so a bridge may send it at every sign-in.
    LegacyProfile {
        /// Original gateway account identifier.
        legacy_id: String,
        /// Its display name, or none when it does not keep the rule.
        display_name: Option<String>,
        /// Its tag at the official gateway.
        tag: u32,
    },
    /// The request for the older, SHA-256 proof of work
    /// ([`Response::RegisterChallenge`]), on the browser listener only. A
    /// Central of this build issues no such challenge: it answers
    /// [`Response::RegistrationClosed`] whether registration is open or
    /// not, and the registering side asks with
    /// [`Request::RegisterChallengeFor`]
    /// (`docs/accounts/registration-abuse.md` §"A proof that costs memory").
    RegisterChallenge,
    /// A proof-of-work challenge for one registration, on the browser
    /// listener only, asked by a page that says what it saw of its own
    /// browser (`docs/accounts/registration-abuse.md` §"Hardened"): the answer is
    /// [`Response::RegisterWork`], or [`Response::RegistrationClosed`]
    /// while an administrator closed registration, and a browser that
    /// looks driven by a program gets a harder challenge, never a refusal.
    RegisterChallengeFor {
        /// [`crate::register::SIGNALS`]; bits Central does not know are
        /// ignored.
        signals: u8,
    },
    /// A proof-of-work challenge for registering with a single-use friend
    /// invite code, on the browser listener only: issues
    /// [`Response::RegisterWork`] while either public registration is open or
    /// the friend invite is active and unexpired, and
    /// [`Response::RegistrationClosed`] otherwise.
    RegisterInviteChallenge {
        /// [`crate::register::SIGNALS`]; bits Central does not know are
        /// ignored.
        signals: u8,
        /// Single-use friend invite code authorizing registration while closed.
        invite_code: String,
    },
    /// Reserve a new registered account, on the browser listener only
    /// (`docs/accounts/web-accounts.md`), while registration is open (or while closed
    /// when a valid active `invite_code` is supplied; otherwise `Rejected`).
    /// The challenge's solution is checked and spent first: a bad one is
    /// `Rejected` before the name or invite is looked at; only then is a
    /// taken name `Conflict`.
    Register {
        /// Wanted username, canonicalized by the service's versioned name policy.
        username: String,
        /// The challenge's nonce ([`Response::RegisterWork`]).
        nonce: String,
        /// One counter per part ([`crate::register`]). The price they are
        /// checked against is the one Central kept with the nonce.
        counters: Vec<u64>,
        /// The display name other players see, chosen now; a malformed or
        /// reserved one is `Rejected`, after the proof is spent. `None` chooses it
        /// later on the account page. The tag is drawn with the reservation.
        /// Absent on the wire when `None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display_name: Option<String>,
        /// Optional single-use friend invite code, redeeming an invite on
        /// enrollment completion and permitting registration in invite-only mode.
        /// Absent on the wire when `None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        invite_code: Option<String>,
    },
    /// An enrollment capability authorizes a response, not replacement of an existing record.
    EnrollmentStart {
        /// Short-lived capability returned through the authenticated legacy login.
        ticket: Token,
        /// OPAQUE registration request.
        message: Vec<u8>,
    },
    /// Atomic first enrollment: credential, key wrapper and initial encrypted manifest.
    EnrollmentFinish {
        /// Same operation capability; consumed only by the atomic successful commit.
        ticket: Token,
        /// OPAQUE registration upload.
        record: Vec<u8>,
        /// Client-encrypted random master key, exactly 73 bytes.
        wrapped_master: Vec<u8>,
        /// Initial encrypted account document. Central never receives its plaintext.
        document: Vec<u8>,
        /// The same master key wrapped under the recovery code, exactly 73 bytes:
        /// required for a registered account, refused for a legacy one. Absent on
        /// the wire when `None`, so clients built before it still decode and are
        /// still decoded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recovery: Option<Vec<u8>>,
    },
    /// Restore the account document after final OPAQUE authentication.
    ReadDocument,
    /// Compare-and-swap an encrypted account document, never unconditional overwrite.
    WriteDocument {
        /// Last authenticated revision read by this client.
        expected_revision: u64,
        /// Ciphertext authenticated under `expected_revision` + 1.
        document: Vec<u8>,
    },
    /// Client has restored and authenticated its first central copy.
    ConfirmRestore {
        /// Revision whose ciphertext the client successfully authenticated and restored.
        revision: u64,
    },
    /// Migration bridge queries durable cutover state; no client assertion is accepted.
    LegacyStatus {
        /// Original gateway account identifier.
        legacy_id: String,
    },
    /// Obtain a pseudonymous seat credential bound to the exact verified match authority.
    RankedToken {
        /// Canonical origin selected by Central.
        gateway: String,
        /// Exact assignment approved by both participants.
        fence: crate::ranked::replica::Fence,
    },
    /// Issue or refresh a token for one gateway. The same session, gateway and purpose keep
    /// their `sid`. Never forward a Central token. Answered with [`Response::GatewayToken`].
    GatewayToken {
        /// Exact canonical gateway origin; it becomes the token's `aud`.
        gateway: String,
        /// What the token admits to.
        purpose: GatewayPurpose,
    },
    /// Issue a token for one act of an administrator on one game at one gateway. It opens
    /// and renews no session there, and lives a minute at most. It names the session the
    /// administrator already has at that gateway, so a token of purpose `admin`
    /// ([`Request::GatewayToken`]) comes first. Refused with `Conflict` when the asker is a
    /// player of the ranked match that game is. Answered with [`Response::GatewayToken`].
    GatewayActToken {
        /// Exact canonical gateway origin; it becomes the token's `aud`.
        gateway: String,
        /// What is done.
        act: GatewayAct,
        /// The game's `UUIDv7` at that gateway.
        game: [u8; 16],
    },
    /// Issue a token for one order of an administrator at one gateway, on the terms of
    /// [`Request::GatewayActToken`]: under the session that administers there already, for a
    /// minute at most, for the one thing it names. A Central from before it, or from before
    /// this order, answers `Rejected`. Answered with [`Response::GatewayToken`], or with
    /// [`Response::ProveAgain`] where [`GatewayOrder::fresh`] asks for more.
    GatewayOrderToken {
        /// Exact canonical gateway origin; it becomes the token's `aud`.
        gateway: String,
        /// What is ordered.
        order: GatewayOrder,
    },
    /// Name the path of this gateway's invalidate endpoint, under its SSO credential or
    /// the bridge. A path and never a URL: scheme, host and port come from the approved
    /// origin ([`crate::gateway::valid_invalidate_path`]).
    RegisterInvalidate {
        /// Absolute path on the gateway's own origin.
        path: String,
    },
    /// Fetch the revocations after a number, under the SSO credential or the bridge.
    /// Answered with [`Response::GatewayRevocations`].
    GatewayRevocations {
        /// The last number this gateway applied; 0 after a start.
        after: u64,
    },
    /// Revoke the presented central session immediately.
    Logout,
    /// Central's terms in force, or none. Needs no credential.
    Terms,
    /// A gateway's current terms, or none. Needs no credential.
    GatewayTerms {
        /// The gateway's canonical origin.
        origin: String,
    },
    /// Central's current terms version and whether this session's account accepted it.
    TermsStatus,
    /// Record that this session's account accepted exactly this version; only
    /// the subject's current version and digest are accepted.
    AcceptTerms {
        /// Central or a gateway origin.
        subject: TermsSubject,
        /// The version shown.
        version: String,
        /// Digest of the texts shown.
        digest: [u8; 32],
    },
    /// The authenticated gateway publishes a version of its own terms; a
    /// published version never changes.
    PublishGatewayTerms {
        /// New version; never `draft`.
        version: String,
        /// Its languages in ascending tag order.
        texts: Vec<TermsText>,
    },
    /// The browser session's account, for the account page: who, where it
    /// came from, whether it has a recovery code, and when the session's
    /// password sign-in was. Browser listener only; needs no accepted terms.
    /// Answered with [`Response::AccountSummary`].
    AccountSummary,
    /// Store the master key wrapped under a recovery code made after a
    /// sign-in, for an account that has none (one moved from the official
    /// gateway): browser listener only, with accepted terms, within 10
    /// minutes of the browser session's password sign-in. The same bytes
    /// again are `Done` at any time; other bytes while a wrapper exists are
    /// `Conflict` (`docs/accounts/web-accounts.md`).
    SetRecovery {
        /// The master key under the recovery code, exactly 73 bytes.
        recovery: Vec<u8>,
    },
    /// Choose the display name of the browser session's account, which has
    /// none yet (renaming comes later): browser listener only, with accepted
    /// terms. The same name again is `Done`; another while one is set is
    /// `Conflict`; a malformed or reserved name, or an account moved from the
    /// official gateway whose name and tag the bridge has not carried yet, is
    /// `Rejected` (`docs/accounts/web-accounts.md`).
    SetDisplayName {
        /// The name, kept as typed: [`crate::profile::choosable`].
        display_name: String,
    },
    /// Begin changing the password of the session's account, on either
    /// listener, with Central's terms accepted: a fresh OPAQUE login with the
    /// current password and an OPAQUE registration of the new one, for the
    /// session's own account and epoch. The account must have finished
    /// moving. Answered with [`Response::PasswordChallenge`]; it shares the
    /// per-account login budget (`docs/accounts/native-login.md` §"Password change").
    ChangePasswordStart {
        /// KE1 under the current password.
        login: Vec<u8>,
        /// OPAQUE registration request for the new password.
        registration: Vec<u8>,
    },
    /// Finish a password change with the session that started it: the proof
    /// of the current password, the new record and the same master key
    /// wrapped under the new password. Every session of the account ends and
    /// one new session of the calling listener's kind is answered, as
    /// `LoginFinish` answers it; the vault epoch, documents, objects and
    /// recovery wrapper stay as they are.
    ChangePasswordFinish {
        /// The attempt of [`Response::PasswordChallenge`], consumed on
        /// success and failure.
        attempt: Token,
        /// KE3 under the current password, not a password.
        proof: Vec<u8>,
        /// OPAQUE registration upload for the new password.
        record: Vec<u8>,
        /// The account's master key wrapped under the new password, exactly
        /// 73 bytes.
        wrapped_master: Vec<u8>,
    },
    /// Begin setting a new password with a reset code an administrator made
    /// (`docs/accounts/account-reset.md`), on either listener without a session: an
    /// OPAQUE registration request for the new password. A valid, unexpired
    /// code for this username spends one unit of the account's login budget
    /// and is answered with [`Response::ResetChallenge`]; anything else is
    /// `Rejected`, spending nothing of the account's.
    ResetStart {
        /// The account's username, as typed.
        username: String,
        /// The code, as typed; it must carry its `RESET` prefix.
        code: crate::reset_code::ResetCode,
        /// OPAQUE registration request for the new password.
        registration: Vec<u8>,
    },
    /// Finish a reset: the new record and the master key wrapped under the new
    /// password, keeping the vault or making a new one. Spends the code, ends
    /// every session; `Done`. A lost answer cannot be retried: sign in with the
    /// new password to learn whether it took.
    ResetFinish {
        /// The attempt of [`Response::ResetChallenge`], consumed on success and
        /// failure.
        attempt: Token,
        /// OPAQUE registration upload for the new password.
        record: Vec<u8>,
        /// The (kept or new) master key under the new password, 73 bytes.
        wrapped_master: Vec<u8>,
        /// What happens to the encrypted data.
        vault: ResetVault,
    },
    /// The session's account and its optional e-mail address
    /// (`docs/accounts/email.md`), on either listener. Naming, mailing and
    /// confirming an address need Central's terms accepted; reading,
    /// withdrawing and removing do not. Naming one also needs a password
    /// sign-in less than five minutes old. Answered with
    /// [`Response::Email`].
    Email {
        /// The action.
        request: crate::email::EmailRequest,
    },
    /// Ask for a reset code by mail, without a session (`docs/accounts/email.md`
    /// §"`ResetMail { username, lang }`"). Central answers `Done` whatever the name:
    /// a code goes to the account's confirmed address if the name is an
    /// account that has one and may be reset; nobody else learns which.
    /// `Busy` when the asking address or Central as a whole asked too
    /// often, `Rejected` for every name where Central sends no mail. The
    /// code is redeemed as an administrator's is ([`Request::ResetStart`]).
    ResetMail {
        /// The account's sign-in name, as [`Request::Discover`] takes it.
        username: String,
        /// The language of the mail ([`crate::email::language`]).
        lang: String,
    },
    /// An account's request about its own sessions and gateways
    /// (`docs/accounts/browser.md` §"The account area"): browser listener only,
    /// the cookie's session, Central's terms accepted; minting a token also
    /// needs a password sign-in less than 30 minutes old. Answered with
    /// [`Response::Owner`], or `Done` for a change that creates nothing.
    Owner {
        /// The action.
        request: crate::owner::OwnerRequest,
    },
    /// What Central knows about the gateway whose token authenticates this
    /// request (`docs/gateways/gateway-registry.md` §"Gateway tokens"): its origin,
    /// metadata and approval, and the token's scopes and expiry. Answered
    /// for a live token whatever the approval, so a new gateway's console
    /// can say it waits for one; anything else is `Rejected`.
    GatewayStatus,
    /// Whether an account administers the gateway that asks, under its SSO credential
    /// or the bridge (`docs/gateways/gateway-registry.md` §"Discovery, heartbeats and
    /// administrators"): a gateway lets no administrator ban another. Answered with
    /// [`Response::GatewayAdministrator`].
    GatewayAdministrator {
        /// The account's id at Central.
        account: [u8; 16],
    },
    /// An administrator's request (`docs/administration.md`): browser
    /// listener only, a browser session whose account holds the role, and
    /// Central's terms accepted; a change also needs a password sign-in less
    /// than 30 minutes old. Answered with [`Response::Admin`], or `Done` for
    /// a change.
    Admin {
        /// The action.
        request: crate::admin::AdminRequest,
    },
    /// An administrator's request from the game client (`docs/administration.md` §"From the
    /// game client (25 December 2026)"): native listener only, a closed list of its own
    /// that is shorter than the website's, with Central's terms accepted and the role read
    /// again for each. A Central from before it answers `Rejected`. Answered with
    /// [`Response::AdminClient`].
    AdminClient {
        /// The question or the change.
        request: crate::admin::client::Ask,
    },
    /// Everything Central stores about the session's account apart from its
    /// secrets and ciphertext (`docs/accounts/account-deletion.md`), on either
    /// listener. Needs a password sign-in less than 30 minutes old, not
    /// Central's terms. Answered with [`Response::AccountExport`].
    AccountExport,
    /// Begin deleting the session's account, on either listener, without
    /// Central's terms: a fresh OPAQUE login with the password, for the
    /// session's own account and epoch. The account must have finished
    /// moving and hold no administrator role. Answered with
    /// [`Response::DeleteChallenge`]; it spends one unit of the account's
    /// login budget.
    DeleteAccountStart {
        /// KE1 under the password.
        login: Vec<u8>,
    },
    /// Finish a deletion with the session that started it: the account, the
    /// gateways it owns and every row naming it are deleted; `Done`, and on
    /// the browser listener the cookie is cleared. Cannot be undone.
    DeleteAccountFinish {
        /// The attempt of [`Response::DeleteChallenge`], consumed on success
        /// and failure.
        attempt: Token,
        /// KE3 under the password, not a password.
        proof: Vec<u8>,
    },
    /// Whether the session's account has a key check (`docs/accounts/pairing.md`
    /// §"Pairing"), on either listener. Answered with [`Response::KeyCheck`].
    KeyCheckStatus,
    /// Store the account's key check, on either listener: accepted once,
    /// while none is set and within two minutes of the session's password
    /// proof. `Done`; `Conflict` when one is set, `Rejected` when too late.
    SetKeyCheck {
        /// The 32-byte check derived from the master key.
        check: Vec<u8>,
    },
    /// Choose how the session's account is shown to its friends
    /// (`docs/website/push-socket.md` §"Status"), on either listener. Stored with the
    /// account; its sockets and its friends' learn it at once. Answered with
    /// [`Response::Presence`].
    SetPresence {
        /// Online, away, or offline (never shown).
        choice: crate::presence::Choice,
    },
    /// The session's account's stored choice ([`Request::SetPresence`]), on
    /// either listener and without Central's terms, as the account's own data
    /// (the website's export carries it; [`Response::AccountExport`] does
    /// not, since released clients decode it strictly). Answered with
    /// [`Response::Presence`].
    Presence,
    /// What the native client is doing (native listener only, a session with
    /// an open push socket): its activity, whether it has been idle for ten
    /// minutes, and the table it sits at if its player shares it. Kept in
    /// memory while the socket stands; without one it changes nothing and
    /// keeps nothing. Always `Done`.
    ReportPresence {
        /// Playing, at a table, or neither.
        activity: Option<crate::presence::Activity>,
        /// No input for ten minutes.
        idle: bool,
        /// The table, for the friends shown the account
        /// ([`crate::presence::Table`]). Left out when there is none, so such
        /// a report is the bytes it always was. Sent only to a Central whose
        /// push socket said `"tables":true` in its `ready`: an older one
        /// refuses the whole request for the field. A table that does not
        /// decode, fails [`crate::presence::Table::valid`] or comes without
        /// an activity is dropped, and the rest of the report heard.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "crate::presence::Table::lenient"
        )]
        table: Option<crate::presence::Table>,
    },
    /// Start a pairing for the browser session's account (browser listener
    /// only). Answered with [`Response::PairStarted`].
    PairStart,
    /// The pairing's claim, if a client made one (browser listener only, the
    /// session that started it). Answered with [`Response::PairClaimed`] or
    /// [`Response::Pending`].
    PairStatus {
        /// The pairing's handle.
        handle: Token,
    },
    /// Approve a claimed pairing with the sealed master key and the proof
    /// under the key check (browser listener only, the session that started
    /// it). `Done`.
    PairApprove {
        /// The pairing's handle.
        handle: Token,
        /// The master key sealed to the client's key, 80 bytes.
        sealed: Vec<u8>,
        /// HMAC-SHA-256 under the key check over the approval, 32 bytes.
        proof: Vec<u8>,
    },
    /// End a pairing at once (browser listener only). `Done`.
    PairCancel {
        /// The pairing's handle.
        handle: Token,
    },
    /// A client claims a pairing (native listener, no session): once per
    /// handle, within its first two minutes. Answered with
    /// [`Response::PairAccepted`], again for the same claim resent; another
    /// claim is `Conflict`.
    PairClaim {
        /// The pairing's handle, from the link.
        handle: Token,
        /// The client's X25519 public key, 32 bytes.
        public_key: Vec<u8>,
        /// SHA-256 of the client's verifier, 32 bytes.
        challenge: Vec<u8>,
        /// HMAC-SHA-256 under the link's secret over the claim, 32 bytes.
        mac: Vec<u8>,
    },
    /// Whether the claimed pairing was approved (native listener, no
    /// session). Answered with [`Response::Pending`] or [`Response::Approved`].
    PairPoll {
        /// The pairing's handle.
        handle: Token,
    },
    /// Redeem an approved pairing with the verifier, once (native listener,
    /// no session). Answered with [`Response::PairSession`]; the pairing is
    /// gone afterwards, also after a refusal.
    PairRedeem {
        /// The pairing's handle.
        handle: Token,
        /// The verifier whose SHA-256 the claim sent, 32 bytes.
        verifier: Vec<u8>,
    },
    /// Let a device sign in to this session's account with a key of its own from
    /// now on (native listener only; `docs/accounts/device-sign-in.md`). The
    /// session's password must have been proven in the last
    /// [`crate::device::PROOF_MINUTES`] minutes: an older one, and every session a
    /// device made, is answered with [`Response::ProveAgain`] and nothing is
    /// stored. Answered with [`Response::DeviceEnrolled`]; the same key again
    /// replaces the device it named. `Conflict` with
    /// [`crate::device::PER_ACCOUNT`] devices already there.
    DeviceEnroll {
        /// The Ed25519 public key made from the device's secret, 32 bytes.
        public_key: Vec<u8>,
        /// What its holder calls it ([`crate::device::label`]).
        label: String,
        /// Its system.
        platform: crate::device::DevicePlatform,
    },
    /// Ask for something to sign (native listener only, no session). Answered with
    /// [`Response::DeviceChallenge`] for every id, whether a device has it or not:
    /// what comes of it is said by [`Request::DeviceLogin`] alone.
    DeviceChallenge {
        /// The device's id.
        device: [u8; 16],
    },
    /// Sign in with the device's key (native listener only, no session). Answered
    /// with [`Response::DeviceSession`], which takes the place of the account's
    /// native session as a password sign-in's does. `Rejected` for every reason
    /// there is, in the same words; the nonce is spent by the first attempt that
    /// names it.
    DeviceLogin {
        /// The device's id.
        device: [u8; 16],
        /// The nonce of [`Response::DeviceChallenge`], 32 bytes.
        nonce: Vec<u8>,
        /// Ed25519 over `central_crypto::device::login_message`, 64 bytes.
        signature: Vec<u8>,
    },
    /// The page Central signs in as a client, which its operator names
    /// (`docs/accounts/page-sign-in.md`; browser listener only, no session). Answered
    /// with [`Response::PageServed`], and `Rejected` where none is configured.
    PageServed {},
    /// Begin to sign the page in for the website session's account (browser
    /// listener only), whose password was typed in the last ten minutes.
    /// Answered with [`Response::PageStarted`]. `Conflict` for an older
    /// password, `TermsRequired` while Central's terms are open, `Busy` past
    /// the open codes.
    PageStart {
        /// The page's X25519 public key, 32 bytes.
        public_key: Vec<u8>,
        /// SHA-256 of the page's verifier, 32 bytes.
        challenge: Vec<u8>,
    },
    /// Give the page the sealed master key, with the proof under the key check
    /// (browser listener only, the session that began). Answered with
    /// [`Response::PageApproved`].
    PageApprove {
        /// The code of [`Response::PageStarted`].
        code: Token,
        /// The master key sealed to the page's key, 80 bytes.
        sealed: Vec<u8>,
        /// HMAC-SHA-256 under the key check over the approval, 32 bytes.
        proof: Vec<u8>,
        /// End this website session with the approval: nobody was signed in here
        /// before the consent page asked for the password. The code outlives it.
        sign_out: bool,
    },
    /// End a sign-in of the page at once (browser listener only). `Done`.
    PageCancel {
        /// The code of [`Response::PageStarted`].
        code: Token,
    },
    /// The page redeems its code with the verifier, once (the page's listener
    /// only, no session). Answered with [`Response::PageSession`]; the code is
    /// gone afterwards, also after a refusal.
    PageRedeem {
        /// The code the browser came back with.
        code: Token,
        /// The verifier whose SHA-256 [`Request::PageStart`] sent, 32 bytes.
        verifier: Vec<u8>,
    },
    /// Central's half of what opens the master key the page keeps in the browser,
    /// again after a reload (the page's listener only). Answered with
    /// [`Response::PageHalf`], for as long as the page session lives.
    PageHalf {},
    /// A one-use ticket for one socket of the page session, which cannot send
    /// a header with a socket (the page's listener only). Answered with
    /// [`Response::SocketTicket`].
    SocketTicket {
        /// What it opens.
        socket: PageSocket,
    },
    /// The Tower service redeems a page's ticket for its player socket, the
    /// ticket as the bearer (native listener). Answered with
    /// [`Response::TowerSocket`]; the ticket is gone afterwards.
    TowerSocket {},
    /// Whether this Central serves the browser's sign-in at a gateway, which
    /// its operator turns on (browser listener only, no session): `Done`, or
    /// `Rejected` as by one that does not know the request. The consent page
    /// asks it before it asks for a password.
    WebPlayServed {},
    /// The gateway a browser wants to play at, as Central has it, for the
    /// consent page (browser listener only, the website's session;
    /// `docs/accounts/pairing.md` §"Signing in at a gateway from the browser").
    /// Answered with [`Response::WebPlayTarget`], and `Rejected` alike for an
    /// origin that is malformed, unknown, not approved or disabled, or whose
    /// gateway cannot sign players in.
    WebPlayTarget {
        /// The gateway's origin, as the page named it.
        gateway: String,
    },
    /// Let the session's account play at `gateway` in this browser: a code
    /// for that gateway alone, bound to `challenge` and to this website
    /// session (browser listener only). Answered with
    /// [`Response::WebPlayApproved`]. `TermsRequired` while Central's terms or
    /// the gateway's are open, `Conflict` when the password sign-in is too old
    /// to give a play session (12 hours), `Busy` past the open codes.
    WebPlayApprove {
        /// The gateway's origin, as [`Request::WebPlayTarget`] took it.
        gateway: String,
        /// SHA-256 of the page's verifier, 32 bytes.
        challenge: Vec<u8>,
    },
    /// Redeem a browser's code, once (native listener, the gateway's own
    /// credential: the bridge, or one with the `sso` scope). The code is
    /// deleted whatever the redeem finds. Answered with
    /// [`Response::WebPlaySession`]; `Rejected` for a code that is unknown,
    /// used, 60 seconds old or another gateway's, and for a wrong verifier.
    WebPlayRedeem {
        /// The code from the page's address.
        code: Token,
        /// The verifier whose SHA-256 the approval named, 32 bytes.
        verifier: Vec<u8>,
    },
    /// A later token of a play session of the asking gateway, which then
    /// lasts another 30 minutes, never past its 12 hours. Answered with
    /// [`Response::WebPlaySession`], the same `sid`.
    WebPlayRefresh {
        /// The session as its tokens name it: 32 lowercase hex digits.
        sid: String,
    },
    /// End a play session of the asking gateway. `Done`, also when it had
    /// ended or is no session of this gateway, and then nothing is written: a
    /// gateway asks with a made-up `sid` to learn whether this Central serves
    /// browser sign-ins. `Rejected`, as the two above, for a gateway that is
    /// not approved.
    WebPlayEnd {
        /// The session as its tokens name it: 32 lowercase hex digits.
        sid: String,
    },
    /// The session's own profile picture (`docs/accounts/profile-pictures.md`), on
    /// the browser listener; Central's terms need not be accepted. The
    /// picture itself is uploaded on its own route, `PUT /api/v1/picture`.
    Picture {
        /// The action.
        request: crate::picture::PictureRequest,
    },
    /// Read the signed-in account's private personal details and public
    /// profile visibility flag. Answered with [`Response::ProfileDetails`].
    ProfileDetails,
    /// Update the signed-in account's private personal details and public
    /// profile toggle (`Done`). Personal fields remain owner-only.
    SetProfileDetails {
        /// Updated details; blank strings are stored as `None`.
        details: crate::profile::ProfileDetails,
    },
    /// Export the signed-in account's private personal details for GDPR
    /// completeness alongside [`Request::AccountExport`], requiring a password
    /// proof less than 30 minutes old. Answered with [`Response::ProfileDetails`].
    ExportProfileDetails,
    /// Read a player's own ranked standings and permanent badge progress across
    /// Ranked, Challenges, Legacy Tower and Tower Echoes in one round-trip.
    /// Answered with [`Response::OwnBadges`]. The website before
    /// [`Request::OwnAwards`] asks it; its answer stays as it is.
    OwnBadges,
    /// Everything the signed-in player has earned, sorted for display, for
    /// the website and the game client (`docs/accounts/browser.md` §"Awards").
    /// Answered with [`Response::OwnAwards`].
    OwnAwards {},
    /// Another player's name, picture and awards, without authentication
    /// and exactly where [`Request::PublicProfile`] answers. Answered with
    /// [`Response::PlayerAwards`].
    PlayerAwards {
        /// Canonical `Name#tag` handle.
        handle: String,
    },
    /// Read a public player profile at `/{lang}/player/{Name}-{tag}` without
    /// authentication. Returns `Rejected` when disabled or unknown.
    /// Answered with [`Response::PublicProfile`].
    PublicProfile {
        /// Canonical `Name#tag` handle.
        handle: String,
    },
    /// Save `email` directly on the account (pending confirmation when not yet
    /// confirmed to that address) and send the browser-generated recovery code
    /// ZIP attachment (`baylee-recovery-code.zip`) to it.
    SendRecoveryBackupMail {
        /// Recipient address, validated and saved as the account's pending e-mail.
        email: String,
        /// Preferred mail language tag (`en`, `de`, ...).
        lang: String,
        /// Base64-encoded `baylee-recovery-code.zip` generated client-side.
        attachment_base64: String,
        /// Whether the ZIP archive is password-encrypted (`WinZip` AE-2 AES-256).
        encrypted: bool,
    },
    /// Read a capability-scoped public preview for a single-use friend invite
    /// code (`/{lang}/invite/{code}`), without requiring authentication.
    /// Answered with [`Response::FriendInviteInfo`], or `Rejected` when unknown.
    FriendInviteInfo {
        /// Single-use friend invite code.
        code: String,
    },
    /// The signed-in player's own finished ranked games, newest first, for
    /// the website and the game client (`docs/accounts/browser.md` §"Ranked games
    /// of a player"). Answered with [`Response::OwnGames`].
    OwnGames {
        /// The cursor of the page before; none for the newest games.
        after: Option<crate::games::GameCursor>,
    },
    /// Another player's, without authentication and exactly where
    /// [`Request::PublicProfile`] answers. Answered with
    /// [`Response::PlayerGames`].
    PlayerGames {
        /// Canonical `Name#tag` handle.
        handle: String,
        /// The cursor of the page before; none for the newest games.
        after: Option<crate::games::GameCursor>,
    },
    /// Seasons with rated games, for the same handles as [`Request::PublicProfile`].
    PlayerSeasons {
        /// Full display name and tag.
        handle: String,
    },
    /// Published covers, for the same handles as [`Request::PublicProfile`].
    PlayerDecks {
        /// Full display name and tag.
        handle: String,
    },
    /// The session's own covers and their revision.
    OwnDeckCovers {},
    /// Replace the session's whole list if its revision still matches.
    PutDeckCovers {
        /// The revision read with [`Request::OwnDeckCovers`].
        revision: u64,
        /// Only covers the player chose to publish.
        covers: Vec<crate::book::DeckCover>,
    },
    /// Public handles at one table, under the host's SSO or bridge credential.
    GatewayPlayers {
        /// One to eight distinct accounts.
        accounts: Vec<crate::ranked::Id>,
    },
    /// Whether this deployment offers optional answers.
    AboutOffered {},
    /// Website registration with the same proof and invite rules as Register.
    RegisterAbout {
        /// Sign-in name.
        username: String,
        /// Proof nonce.
        nonce: String,
        /// Proof counters.
        counters: Vec<u64>,
        /// Public name.
        display_name: Option<String>,
        /// Friend invite.
        invite_code: Option<String>,
        /// Voluntary answers and first page.
        visit: Box<crate::about::Visit>,
    },
    /// Read the session owner's answers.
    AboutYou {},
    /// Replace or clear the session owner's answers.
    SaveAbout {
        /// Blank fields withdraw earlier answers.
        answers: crate::about::Answers,
    },
    /// Report the installed client's language and platform.
    ClientInfo {
        /// Only bounded metadata.
        client: crate::about::ClientInfo,
    },
    /// Additional metadata for a fresh account download.
    DownloadAbout {},
    /// Active service announcements.
    Announcements {},
    /// Private chat files.
    ChatMedia {
        /// One native request.
        request: crate::chat_media::Request,
    },
    /// What two contacts' programs tell each other about a call.
    Call {
        /// One native request.
        request: crate::call::CallRequest,
    },
}

/// What a reset does with the account's encrypted data.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResetVault {
    /// The same master key, opened with the recovery code or held by a device
    /// still signed in: the epoch, documents, objects and recovery wrapper stay.
    Keep,
    /// A new master key at the next epoch (the identity's epoch plus one):
    /// the old documents and objects, which no one can open any more, are
    /// replaced and deleted.
    New {
        /// The new first account document, sealed under the new key as object
        /// one at the new epoch.
        document: Vec<u8>,
        /// The new key under a new recovery code, 73 bytes: required for a
        /// registered account, optional for a moved one.
        recovery: Option<Vec<u8>>,
    },
}

/// Where an account came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSource {
    /// Moved from the official gateway, which kept no recovery code.
    Legacy,
    /// Registered on the website (with a beta key while the beta was closed).
    Registered,
}

/// Account credential destination decision; transport errors are never legacy eligibility.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Discovery {
    /// Existing enrolled account.
    Central {
        /// Authenticated account mapping.
        identity: Identity,
    },
    /// Explicit legacy enrollment path, only valid with the compiled live endpoint policy.
    Legacy,
}

/// Durable migration state visible only to its authenticated gateway bridge.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MigrationState {
    /// Enrollment has not committed; old data and login remain available.
    Pending,
    /// Credential and encrypted data committed, but restoration is not confirmed.
    Enrolled,
    /// An authenticated client confirmed successful decryption; cutover may proceed.
    Restored,
}

/// Native response. Cryptographic material and bearer tokens are deliberately not printable.
#[derive(Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    /// Only the two approved surfaces on the specific casual table.
    AdventHost {
        /// Host-authenticated result.
        response: crate::advent::table::HostResponse,
    },
    /// Private seasonal progress or entitlement.
    Advent {
        /// Response scoped to the authenticated native call.
        response: crate::advent::Response,
    },
    /// The assistant's answer, for the session's account alone.
    Assistant {
        /// Its checked answer.
        response: crate::assistant::Response,
    },
    /// Scoped identity access; contains no ordinary Central session capability.
    TowerToken {
        /// Destination, opaque bearer and expiry.
        grant: crate::tower_access::Grant,
    },
    /// Current identity under a live Tower credential and its original session.
    TowerIdentity {
        /// No rules, currency, permissions or accomplishment claims.
        identity: crate::tower_access::Identity,
    },
    /// Exact durable result binding for an authenticated accomplishment delivery.
    TowerAward {
        /// Exact event/account/run/ordinal and durable disposition.
        receipt: crate::tower_awards::Receipt,
    },
    /// Session-owned permanent totals, independent of live Tower availability.
    TowerProgress {
        /// Deduplicated permanent cosmetic counters.
        progress: crate::tower_awards::Progress,
    },
    /// Session-owned bounded receipt export.
    TowerAwardExport {
        /// Bounded owned receipts and exclusive continuation cursor.
        export: crate::tower_awards::Export,
    },
    /// Public competitive data or an account-owned queue receipt.
    Ranked {
        /// Public ranking data or the caller's private seat.
        response: crate::ranked::Response,
    },
    /// Verified host's ranked reply.
    RankedHost {
        /// Private assignment or idempotent acknowledgement.
        response: crate::ranked::HostResponse,
    },
    /// The decision for this offer or visit alone.
    RankedWatch(crate::ranked::WatchResponse),
    /// Public or account-owned challenge result.
    Challenges {
        /// Closed challenge response.
        response: crate::challenges::Response,
    },
    /// Official bridge's private challenge response.
    ChallengeHost {
        /// May contain an execution package; never returned to a player.
        response: crate::challenges::HostResponse,
    },
    /// The answer to an authenticated social operation.
    /// Browser notification settings.
    Notifications {
        /// Current account-scoped settings.
        state: crate::notifications::NotificationState,
    },
    /// Account contacts and encrypted conversations.
    Social {
        /// Closed social reply, without credentials or private login names.
        response: crate::social::SocialResponse,
    },
    /// The account's e-mail address after an [`Request::Email`].
    Email {
        /// What Central holds now.
        state: crate::email::EmailState,
    },
    /// Live session metadata, checked against the current credential and exclusive login.
    SessionStatus {
        /// Identity bound to this session.
        identity: Identity,
        /// Absolute Unix-seconds expiry; this query does not renew it.
        expires_at: i64,
        /// The legacy bridge has permanently surrendered credential-reset authority.
        migration_closed: bool,
    },
    /// A renewed session's new expiry, on either listener.
    Renewed {
        /// Absolute Unix-seconds expiry: 30 minutes from the renewal, or the
        /// session's 12-hour cap when that comes first.
        expires_at: i64,
    },
    /// An object reservation or committed mutation.
    ObjectState {
        /// Server-generated identity and monotone state.
        state: crate::object::ObjectState,
    },
    /// Authenticated owner's encrypted object, or an explicit empty/deleted state.
    Object {
        /// Object identity/revision/status.
        state: crate::object::ObjectState,
        /// Ciphertext, never plaintext; None means reserved or deleted, not empty content.
        document: Option<Vec<u8>>,
    },
    /// Bounded page of owned object identities, including tombstones.
    Objects {
        /// At most 100 items in ascending UUID order.
        objects: Vec<crate::object::ObjectState>,
    },
    /// Pending registration; credentials are shown once and are not central sessions.
    GatewayRegistered {
        /// New server-generated gateway ID, initially unapproved and unlisted.
        gateway: [u8; 16],
        /// Gateway-only redemption/introspection credential.
        credential: Token,
        /// Separate metadata/presence credential, with no SSO or administration rights.
        heartbeat: Token,
    },
    /// One bounded page of approved public gateways.
    GatewayDirectory {
        /// At most 100 records; use the final ID as the next cursor.
        gateways: Vec<crate::gateway::GatewayListing>,
    },
    /// Central's public figures ([`Request::PublicFigures`]): counts only.
    PublicFigures {
        /// Accounts that can sign in: enrolled and not deleted. The same on
        /// every page; Central counts about once a minute.
        accounts: u64,
        /// At most 100 gateways in ascending ID order, each approved, online
        /// and with an activity it reported within the last 90 seconds; use
        /// the final ID as the next cursor. A gateway that does not report
        /// is not here, though the directory lists it.
        gateways: Vec<crate::gateway::GatewayFigures>,
    },
    /// Central's separate account and AI availability figures.
    PublicPopulation {
        /// Aggregate counts from the same cached snapshot.
        population: crate::gateway::PublicPopulation,
    },
    /// The donation figures ([`Request::PublicFunding`]): totals only, no row of a
    /// single donation, no time of one and nothing about who gave.
    PublicFunding {
        /// Each platform's monthly part and what was given once, each absent while
        /// Central has no figure for it.
        funding: crate::funding::Funding,
    },
    /// Administrator-list update committed.
    GatewayAdmins {
        /// New revision for later compare-and-swap updates.
        revision: u64,
    },
    /// Account lookup decision.
    Discovery {
        /// Closed decision type; never an arbitrary credential URL.
        discovery: Discovery,
    },
    /// A registration's older proof of work, SHA-256 ([`crate::register`]):
    /// find, for each of `parts`, a counter with `difficulty` leading zero
    /// bits, and send them with `Register` no sooner than three seconds
    /// from now and before `expires_at`. What a Central from before
    /// answers; one of this build never does.
    RegisterChallenge {
        /// 32 random bytes in hex, used once.
        nonce: String,
        /// Parts to solve ([`crate::register::PARTS`]).
        parts: u8,
        /// Leading zero bits each part needs.
        difficulty: u8,
        /// Absolute Unix seconds after which it is not taken.
        expires_at: i64,
    },
    /// A registration's proof of work with a cost in memory
    /// ([`crate::register`]): find, for each of `parts`, the smallest
    /// counter whose Argon2id output at `memory` and `passes` has
    /// `difficulty` leading zero bits, and send them with `Register` no
    /// sooner than three seconds from now and before `expires_at`. The
    /// price is Central's, kept with the nonce.
    RegisterWork {
        /// 32 random bytes in hex, used once.
        nonce: String,
        /// Parts to solve.
        parts: u8,
        /// Leading zero bits each part needs.
        difficulty: u8,
        /// Memory of one evaluation, in KiB.
        memory: u32,
        /// Passes over the memory.
        passes: u32,
        /// Absolute Unix seconds after which it is not taken.
        expires_at: i64,
    },
    /// Registration is closed: an administrator stopped it during an
    /// attack, and this is the answer to `RegisterChallengeFor` until it
    /// opens again. It is also what `RegisterChallenge`, the request for
    /// the older proof, always gets.
    RegistrationClosed,
    /// OPAQUE KE2 plus a one-use attempt capability.
    LoginChallenge {
        /// Attempt identifier/capability, unrelated to account UUIDs.
        attempt: Token,
        /// OPAQUE KE2.
        message: Vec<u8>,
    },
    /// Issued only after successful KE3 verification and current credential checks.
    Session {
        /// Short-lived revocable central bearer.
        token: SignedToken,
        /// Account and epoch bound into the completed OPAQUE exchange.
        identity: Identity,
        /// Stored client-encrypted master key.
        wrapped_master: Vec<u8>,
    },
    /// A runner session, the answer to [`Request::AiRunnerSession`]: the same
    /// signed bearer a sign-in yields, for a session that no password opened
    /// and that carries no master key.
    AiRunnerSession {
        /// Short-lived revocable central bearer.
        token: SignedToken,
        /// The AI account and its vault epoch.
        identity: Identity,
        /// Absolute Unix-seconds expiry, 30 minutes after the exchange;
        /// renewed by [`Request::RenewSession`] up to 12 hours after it.
        expires_at: i64,
    },
    /// The browser listener's answer to a successful `LoginFinish`. The session
    /// token travels only in the `__Host-central` cookie, never in a body.
    BrowserSession {
        /// Account and epoch bound into the completed OPAQUE exchange.
        identity: Identity,
        /// The account's canonical username, for the page to show.
        username: String,
        /// Stored client-encrypted master key, to check the password worked.
        wrapped_master: Vec<u8>,
        /// Absolute Unix-seconds expiry of the browser session, until it is
        /// renewed ([`Request::RenewSession`]).
        expires_at: i64,
    },
    /// The browser listener's answer to `SessionStatus`: the live browser
    /// session's account and expiry. The native answer stays
    /// [`Response::SessionStatus`], unchanged for clients built before this one.
    BrowserStatus {
        /// Identity bound to this session.
        identity: Identity,
        /// The account's canonical username, for the page to show.
        username: String,
        /// Absolute Unix-seconds expiry; this query does not renew it.
        expires_at: i64,
    },
    /// Newly reserved registration, or newly reserved or resumable legacy enrollment.
    Enrollment {
        /// Central identity reserved by PostgreSQL before client key derivation.
        identity: Identity,
        /// Fresh short-lived enrollment capability, bound to this account.
        ticket: Token,
    },
    /// OPAQUE registration response.
    EnrollmentChallenge {
        /// Suite-specific registration response.
        message: Vec<u8>,
    },
    /// The answer to [`Request::ResetStart`]. `identity` is the account's
    /// current one: a reset that keeps the vault registers at its epoch, one
    /// that makes a new vault at its epoch plus one.
    ResetChallenge {
        /// One-use attempt capability, bound to the account and the code.
        attempt: Token,
        /// The account's current identity.
        identity: Identity,
        /// OPAQUE registration response for the new password.
        registration: Vec<u8>,
        /// The account's recovery wrapper, if it has one, for the recovery code
        /// to open; the reset code authorizes handing it out before any proof.
        recovery: Option<Vec<u8>>,
    },
    /// The answer to [`Request::ChangePasswordStart`]: KE2 for the current
    /// password and the registration response for the new one.
    PasswordChallenge {
        /// One-use attempt capability, bound to the session that started it.
        attempt: Token,
        /// OPAQUE KE2 under the stored credential.
        login: Vec<u8>,
        /// OPAQUE registration response for the new password.
        registration: Vec<u8>,
    },
    /// The answer to [`Request::DeleteAccountStart`]: KE2, and the gateways
    /// the account owns, which the deletion takes with it, for the warning
    /// shown before the proof is sent.
    DeleteChallenge {
        /// One-use attempt capability, bound to the session that started it.
        attempt: Token,
        /// OPAQUE KE2 under the stored credential.
        login: Vec<u8>,
        /// The gateways the account owns.
        gateways: Vec<crate::admin::OwnedGateway>,
    },
    /// The answer to [`Request::AccountExport`].
    AccountExport {
        /// What Central stores about the account.
        export: Box<crate::export::AccountExport>,
    },
    /// Authenticated encrypted account document.
    Document {
        /// Monotonically increasing compare-and-swap revision.
        revision: u64,
        /// Ciphertext; successful HTTP does not mean the client can decrypt it.
        document: Vec<u8>,
    },
    /// A legacy sign-in's reservation: as [`Response::Enrollment`], with the
    /// stored source and the official gateway's origin it moves from.
    LegacyEnrollment {
        /// Central identity reserved by PostgreSQL before client key derivation.
        identity: Identity,
        /// Fresh short-lived enrollment capability, bound to this account.
        ticket: Token,
        /// The official gateway the account moves from, by the origin its
        /// documents name: [`crate::LEGACY_ORIGIN`] live, the development
        /// gateway's in development.
        gateway: String,
        /// The account's source, as the gateway exported it.
        snapshot: crate::legacy::LegacySnapshot,
    },
    /// The answer to [`Request::LegacyExport`].
    LegacySnapshot {
        /// The account's source, as the gateway exported it.
        snapshot: crate::legacy::LegacySnapshot,
    },
    /// A bounded slice of the live account's original legacy archive.
    LegacySourcePage {
        /// Generation requested and read.
        generation: [u8; 32],
        /// Zero-based page index.
        page: u16,
        /// Original source bytes in order.
        bytes: Vec<u8>,
    },
    /// Durable migration status; bridge-authenticated only.
    LegacyStatus {
        /// Current monotone migration stage.
        state: MigrationState,
        /// Immutable central account mapping.
        identity: Identity,
    },
    /// A token for one gateway ([`Request::GatewayToken`], [`Request::GatewayActToken`],
    /// [`Request::GatewayOrderToken`]).
    GatewayToken {
        /// The signed token, for that gateway alone.
        token: SignedToken,
        /// Absolute Unix-seconds expiry.
        expires_at: i64,
    },
    /// What was asked needs a password sign-in less than 30 minutes old
    /// ([`Request::GatewayOrderToken`]) or less than ten ([`Request::DeviceEnroll`]), and
    /// this session's is older or none. Nothing was signed or stored.
    ProveAgain {},
    /// A heartbeat was taken; the answer names the revocations to catch up to.
    GatewayHeartbeat {
        /// The gateway's last revocation number; 0 when it has none.
        last_revocation: u64,
    },
    /// A page of revocations ([`Request::GatewayRevocations`]).
    GatewayRevocations {
        /// One fresh signed message for the next numbers; none when up to date.
        token: Option<SignedToken>,
        /// The gateway's last revocation number.
        last: u64,
        /// The lowest number held, or `last + 1` when none is.
        floor: u64,
    },
    /// Mutation committed. Lost replies require an authenticated read before retry.
    Done,
    /// A terms document in force, or none.
    Terms {
        /// The current version with its texts.
        terms: Option<TermsDocument>,
    },
    /// Central's terms for this session.
    TermsStatus {
        /// Central's version in force, or none.
        current: Option<TermsVersion>,
        /// True when the account accepted `current`, or when none is in force.
        accepted: bool,
    },
    /// A gateway's terms version was published (or already was, identically).
    TermsPublished {
        /// Central's digest of the published texts.
        digest: [u8; 32],
    },
    /// What an account's own request found or made ([`Request::Owner`]).
    Owner {
        /// The answer.
        answer: crate::owner::OwnerAnswer,
    },
    /// Whether the account administers the gateway that asked
    /// ([`Request::GatewayAdministrator`]).
    GatewayAdministrator {
        /// It is on the gateway's list or owns the gateway; for the official gateway,
        /// it is an administrator of Central.
        administers: bool,
    },
    /// The token's gateway as Central knows it ([`Request::GatewayStatus`]).
    GatewayStatus {
        /// The gateway's id.
        gateway: [u8; 16],
        /// Its origin, the audience of its players' tickets.
        origin: String,
        /// Its public metadata as Central holds it.
        metadata: crate::gateway::GatewayMetadata,
        /// Whether it is approved, and so listed and able to sign players in.
        state: crate::gateway::GatewayState,
        /// What the token allows.
        scopes: crate::owner::GatewayScopes,
        /// When the token stops working, in Unix seconds.
        expires_at: i64,
    },
    /// What an administrator's reading request found ([`Request::Admin`]).
    Admin {
        /// The answer.
        answer: crate::admin::AdminAnswer,
    },
    /// What an administrator asked from the game client ([`Request::AdminClient`]).
    AdminClient {
        /// A [`crate::admin::client::Answer`], left as it is for the client to read
        /// leniently: a field that is new there breaks no client that is out.
        answer: serde_json::Value,
    },
    /// The browser session's account ([`Request::AccountSummary`]).
    AccountSummary {
        /// Identity bound to this session.
        identity: Identity,
        /// The account's canonical username, its private sign-in name.
        username: String,
        /// The display name other players see; none until the account
        /// chose one (or the bridge carried it).
        display_name: Option<String>,
        /// The tag beside the display name: drawn for a registered account,
        /// carried from the official gateway for a moved one; none until then.
        tag: Option<u32>,
        /// Where the account came from.
        source: AccountSource,
        /// The account has a recovery wrapper.
        recovery: bool,
        /// The account holds Central's administrator role.
        admin: bool,
        /// Absolute Unix seconds of the session's password sign-in; renewal
        /// never moves it. 0 for a session a device's key made, which proves
        /// no password ([`Request::DeviceLogin`]).
        signed_in_at: i64,
        /// Absolute Unix-seconds expiry; this query does not renew it.
        expires_at: i64,
    },
    /// Whether the account has a key check ([`Request::KeyCheckStatus`]).
    KeyCheck {
        /// One is stored.
        set: bool,
    },
    /// The account's chosen status as it is stored now ([`Request::SetPresence`],
    /// [`Request::Presence`]).
    Presence {
        /// What friends are shown.
        choice: crate::presence::Choice,
    },
    /// A pairing started ([`Request::PairStart`]).
    PairStarted {
        /// The pairing's handle, for the link.
        handle: Token,
        /// Absolute Unix-seconds end of the pairing.
        expires_at: i64,
    },
    /// The client's claim ([`Request::PairStatus`]).
    PairClaimed {
        /// The client's X25519 public key, 32 bytes.
        public_key: Vec<u8>,
        /// SHA-256 of the client's verifier, 32 bytes.
        challenge: Vec<u8>,
        /// The claim's MAC under the link's secret, 32 bytes.
        mac: Vec<u8>,
    },
    /// A claim taken ([`Request::PairClaim`]).
    PairAccepted {
        /// Absolute Unix-seconds end of the pairing, bound into the seal.
        expires_at: i64,
    },
    /// Not yet: no claim, or no approval.
    Pending,
    /// The pairing is approved and may be redeemed ([`Request::PairPoll`]).
    Approved,
    /// The redeemed pairing ([`Request::PairRedeem`]): a native session and
    /// the master key sealed to the client, together and once.
    PairSession {
        /// The new native session's bearer.
        token: SignedToken,
        /// The account and epoch the seal is bound to.
        identity: Identity,
        /// The account's canonical username, for the client's question.
        username: String,
        /// Its display name, for the question beside the username; none
        /// until the account chose one.
        display_name: Option<String>,
        /// Its tag beside the display name; none until drawn or carried.
        tag: Option<u32>,
        /// The master key sealed to the client's key, 80 bytes.
        sealed: Vec<u8>,
        /// Absolute Unix-seconds expiry of the session.
        expires_at: i64,
    },
    /// A device may sign in from now on ([`Request::DeviceEnroll`]).
    DeviceEnrolled {
        /// Its id, for the record on the device and every later request.
        device: [u8; 16],
        /// The account and the epoch the record is bound to.
        identity: Identity,
        /// Central's half of what opens the master key put away on the device, 32
        /// bytes. Never keep it there and never log it.
        half: Vec<u8>,
    },
    /// Something to sign, once and soon ([`Request::DeviceChallenge`]).
    DeviceChallenge {
        /// 32 random bytes.
        nonce: Vec<u8>,
    },
    /// The session a device made ([`Request::DeviceLogin`]). It rests on no
    /// password, so whatever asks for a recent one refuses it.
    DeviceSession {
        /// The new native session's bearer.
        token: SignedToken,
        /// The account and the epoch: the record on the device is opened for
        /// exactly these.
        identity: Identity,
        /// The account's canonical username.
        username: String,
        /// Its display name; none until the account chose one.
        display_name: Option<String>,
        /// Its tag beside the display name; none until drawn or carried.
        tag: Option<u32>,
        /// Central's half, as [`Response::DeviceEnrolled`] gave it.
        half: Vec<u8>,
        /// Absolute Unix-seconds expiry of the session.
        expires_at: i64,
    },
    /// The page Central signs in as a client ([`Request::PageServed`]).
    PageServed {
        /// Its origin, as the operator configured it.
        origin: String,
    },
    /// A sign-in of the page has begun ([`Request::PageStart`]).
    PageStarted {
        /// The code, for the seal and then for the fragment of
        /// [`Response::PageApproved`]'s address alone. Never log it.
        code: Token,
        /// Absolute Unix-seconds end of the code, bound into the seal.
        expires_at: i64,
    },
    /// The page may redeem its code ([`Request::PageApprove`]).
    PageApproved {
        /// Where the website goes: the configured origin and `/`.
        return_to: String,
    },
    /// The page's session and the master key sealed to it, together and once
    /// ([`Request::PageRedeem`]).
    PageSession {
        /// The page session's bearer, for the page's listener alone.
        token: SignedToken,
        /// The account and epoch the seal is bound to.
        identity: Identity,
        /// The account's canonical username.
        username: String,
        /// Its display name; none until the account chose one.
        display_name: Option<String>,
        /// Its tag beside the display name; none until drawn or carried.
        tag: Option<u32>,
        /// The master key sealed to the page's key, 80 bytes.
        sealed: Vec<u8>,
        /// The code's end, which the seal is bound to, Unix seconds.
        seal_until: i64,
        /// The session's end unless it is renewed, Unix seconds.
        expires_at: i64,
        /// The end no renewal moves, Unix seconds.
        ends_at: i64,
        /// Central's half for what the page keeps of the master key across a
        /// reload, 32 random bytes that stay the same until the session ends.
        half: Vec<u8>,
    },
    /// Central's half once more ([`Request::PageHalf`]). Never log it.
    PageHalf {
        /// The 32 bytes of [`Response::PageSession`].
        half: Vec<u8>,
    },
    /// A ticket for one socket ([`Request::SocketTicket`]), shown as the
    /// socket's first message and never in an address.
    SocketTicket {
        /// What it opens.
        socket: PageSocket,
        /// Where: Central's origin, or the Tower service's.
        origin: String,
        /// The ticket. Never log it.
        ticket: Token,
        /// Absolute Unix-seconds end of the ticket.
        expires_at: i64,
    },
    /// What a page's ticket gave the Tower service ([`Request::TowerSocket`]).
    TowerSocket {
        /// An ordinary Tower token of that session, for
        /// [`Request::TowerIdentity`].
        token: Token,
        /// The account, as [`Response::TowerIdentity`] says it.
        identity: crate::tower_access::Identity,
    },
    /// The gateway to consent to ([`Request::WebPlayTarget`]), from Central's
    /// registry and never from the request.
    WebPlayTarget {
        /// The registered origin, in the spelling asked for where the official
        /// gateway has more than one.
        origin: String,
        /// Its name, the gateway's own untrusted text.
        name: String,
        /// Whether it is the official gateway.
        official: bool,
        /// This gateway's terms in force when the account has not accepted
        /// them yet; none when nothing is open.
        terms: Option<TermsDocument>,
        /// Whether its page names itself to the website (`Referer`, its origin
        /// alone), as Baylee's do from 0.6.0 on: the website then asks only
        /// for a browser that says it comes from `origin`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        referrer: bool,
    },
    /// A code for one gateway ([`Request::WebPlayApprove`]).
    WebPlayApproved {
        /// The code, for the fragment of `return_to` alone. Never log it.
        code: Token,
        /// Where the website goes: the registered origin and `/play/`.
        return_to: String,
        /// Absolute Unix-seconds end of the code.
        expires_at: i64,
    },
    /// A play session's token ([`Request::WebPlayRedeem`],
    /// [`Request::WebPlayRefresh`]): an ordinary gateway token with `purpose`
    /// `admit`. Central has no bearer for a play session.
    WebPlaySession {
        /// The signed token, for the gateway the code was made for.
        token: SignedToken,
        /// The token's absolute Unix-seconds expiry, as
        /// [`Response::GatewayToken`] names it.
        expires_at: i64,
        /// The end no refresh moves: 12 hours after the password sign-in on
        /// the website, Unix seconds.
        ends_at: i64,
    },
    /// The session's own profile picture
    /// ([`crate::picture::PictureRequest::Mine`], and the answer to an
    /// upload).
    MyPicture {
        /// The current picture, if any.
        picture: Option<crate::picture::Picture>,
        /// An administrator's last removal, if any: when and why.
        notice: Option<crate::picture::PictureNotice>,
        /// An upload block in force, if any.
        block: Option<crate::picture::UploadBlock>,
    },
    /// The picture reports this account filed
    /// ([`crate::picture::PictureRequest::Reports`]).
    MyPictureReports {
        /// Newest first.
        reports: Vec<crate::picture::FiledReport>,
    },
    /// Private personal details and public showcase toggle for the owner.
    ProfileDetails {
        /// Owner-only details.
        details: crate::profile::ProfileDetails,
    },
    /// All badge and competitive progression tracks for the signed-in owner.
    OwnBadges {
        /// Ranked + Challenge + Tower + Echoes badges.
        badges: Box<crate::profile::PublicBadges>,
    },
    /// Public player showcase for `/{lang}/player/{Name}-{tag}`.
    PublicProfile {
        /// Public display identity, picture key, ranked stats and badges.
        profile: Box<crate::profile::PublicProfile>,
    },
    /// The signed-in player's standings, distinctions and medals.
    OwnAwards {
        /// Sorted for display.
        awards: Box<crate::awards::Awards>,
    },
    /// A player with a public profile, with everything earned.
    PlayerAwards {
        /// Public display identity and awards.
        player: Box<crate::awards::PlayerAwards>,
    },
    /// Public capability-scoped preview for a friend invite code.
    FriendInviteInfo {
        /// Inviter summary, status, expiry and registration-open metadata.
        invite: crate::social::FriendInvitePreview,
    },
    /// A page of the signed-in player's ranked games.
    OwnGames {
        /// Newest first.
        page: crate::games::GamePage,
    },
    /// A page of the ranked games of a player with a public profile.
    PlayerGames {
        /// Public display identity and the page.
        player: crate::games::PlayerGames,
    },
    /// Newest seasons first.
    PlayerSeasons {
        /// Public standings, without account ids or deck fingerprints.
        player: crate::book::PlayerSeasons,
    },
    /// Published deck covers.
    PlayerDecks {
        /// The player's public list.
        player: crate::book::PlayerDecks,
    },
    /// The owner's current list.
    OwnDeckCovers {
        /// Includes the revision even for an empty list.
        decks: crate::book::DeckCovers,
    },
    /// A successful replacement.
    PutDeckCovers {
        /// The new revision.
        revision: u64,
    },
    /// Only known public players at the asking gateway.
    GatewayPlayers {
        /// In request order, with all other accounts omitted.
        players: Vec<crate::book::GatewayPlayer>,
    },
    /// Whether the service offers optional answers.
    AboutOffered {
        /// False by default.
        enabled: bool,
    },
    /// Only the account holder's answers.
    AboutYou {
        /// Current answers.
        answers: crate::about::Answers,
    },
    /// No account or answer was written.
    TooYoung {},
    /// An invalid answer, without echoing any field.
    InvalidAnswer {},
    /// Active service announcements.
    Announcements {
        /// Plain text notices and their intended languages.
        items: Vec<crate::admin::client::Notice>,
    },
    /// Correct password, account suspended.
    Suspended {
        /// Reason and optional end.
        suspension: crate::admin::client::Suspension,
    },
    /// Owner metadata, for the account holder's own download.
    DownloadAbout {
        /// Account supplement.
        details: Box<crate::about::Details>,
    },
    /// Private chat files.
    ChatMedia {
        /// One native answer.
        answer: crate::chat_media::Answer,
    },
    /// What waits of a call.
    Call {
        /// One native answer.
        response: crate::call::CallResponse,
    },
}

impl Response {
    /// Leave out every field protocol 3 added (AI players' badges and the
    /// fill-in time), for a caller of protocol 2, whose types refuse a field
    /// they do not know. Every answer is named, so a new one does not compile
    /// until it is decided here.
    #[expect(clippy::too_many_lines, reason = "one line for every answer")]
    pub fn omit_ai(&mut self) {
        match self {
            Self::Ranked { response } => response.omit_ai(),
            Self::PublicProfile { profile } => profile.ai = None,
            Self::PlayerAwards { player } => player.ai = None,
            Self::AdventHost { .. }
            | Self::Advent { .. }
            | Self::Assistant { .. }
            | Self::TowerToken { .. }
            | Self::TowerIdentity { .. }
            | Self::TowerAward { .. }
            | Self::TowerProgress { .. }
            | Self::TowerAwardExport { .. }
            | Self::RankedHost { .. }
            | Self::RankedWatch(_)
            | Self::Challenges { .. }
            | Self::ChallengeHost { .. }
            | Self::Notifications { .. }
            | Self::ChatMedia { .. }
            | Self::Call { .. }
            | Self::Social { .. }
            | Self::Email { .. }
            | Self::SessionStatus { .. }
            | Self::Renewed { .. }
            | Self::ObjectState { .. }
            | Self::Object { .. }
            | Self::Objects { .. }
            | Self::GatewayRegistered { .. }
            | Self::GatewayDirectory { .. }
            | Self::PublicFigures { .. }
            | Self::PublicPopulation { .. }
            | Self::PublicFunding { .. }
            | Self::GatewayAdmins { .. }
            | Self::Discovery { .. }
            | Self::RegisterChallenge { .. }
            | Self::RegisterWork { .. }
            | Self::RegistrationClosed
            | Self::LoginChallenge { .. }
            | Self::Session { .. }
            // Only a runner speaking protocol 3 asks for one, and it holds
            // no field protocol 3 added.
            | Self::AiRunnerSession { .. }
            | Self::BrowserSession { .. }
            | Self::BrowserStatus { .. }
            | Self::Enrollment { .. }
            | Self::EnrollmentChallenge { .. }
            | Self::ResetChallenge { .. }
            | Self::PasswordChallenge { .. }
            | Self::DeleteChallenge { .. }
            | Self::AccountExport { .. }
            | Self::Document { .. }
            | Self::LegacyEnrollment { .. }
            | Self::LegacySnapshot { .. }
            | Self::LegacySourcePage { .. }
            | Self::LegacyStatus { .. }
            | Self::GatewayToken { .. }
            | Self::GatewayHeartbeat { .. }
            | Self::GatewayRevocations { .. }
            | Self::Done
            | Self::Terms { .. }
            | Self::TermsStatus { .. }
            | Self::TermsPublished { .. }
            | Self::Owner { .. }
            | Self::GatewayStatus { .. }
            | Self::GatewayAdministrator { .. }
            | Self::Admin { .. }
            | Self::AdminClient { .. }
            | Self::AccountSummary { .. }
            | Self::KeyCheck { .. }
            | Self::Presence { .. }
            | Self::PairStarted { .. }
            | Self::PairClaimed { .. }
            | Self::PairAccepted { .. }
            | Self::Pending
            | Self::Approved
            | Self::PairSession { .. }
            // So is a device's sign-in, and none of these three holds one either.
            | Self::DeviceEnrolled { .. }
            | Self::DeviceChallenge { .. }
            | Self::DeviceSession { .. }
            // The page is younger than protocol 3, and none of these holds a
            // field protocol 3 added.
            | Self::PageServed { .. }
            | Self::PageStarted { .. }
            | Self::PageApproved { .. }
            | Self::PageSession { .. }
            | Self::PageHalf { .. }
            | Self::SocketTicket { .. }
            | Self::TowerSocket { .. }
            | Self::WebPlayTarget { .. }
            | Self::WebPlayApproved { .. }
            | Self::WebPlaySession { .. }
            | Self::MyPicture { .. }
            | Self::MyPictureReports { .. }
            | Self::ProfileDetails { .. }
            | Self::OwnBadges { .. }
            | Self::OwnAwards { .. }
            // Both questions are younger than protocol 3: who asks them reads
            // an AI opponent whole, and one is never shown without its label.
            | Self::OwnGames { .. } | Self::AboutYou { .. } | Self::AboutOffered { .. } | Self::DownloadAbout { .. } | Self::Announcements { .. } | Self::Suspended { .. } | Self::TooYoung {} | Self::InvalidAnswer {}
            | Self::PlayerGames { .. }
            | Self::PlayerSeasons { .. }
            | Self::PlayerDecks { .. }
            | Self::OwnDeckCovers { .. }
            | Self::PutDeckCovers { .. }
            | Self::GatewayPlayers { .. }
            | Self::FriendInviteInfo { .. }
            | Self::ProveAgain {} => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maximum_ciphertext_fits_even_with_worst_case_json_expansion() {
        let request = Request::EnrollmentFinish {
            ticket: Token::generate().unwrap(),
            record: vec![255; 1024],
            wrapped_master: vec![255; 73],
            document: vec![255; 262_185],
            recovery: Some(vec![255; 73]),
        };
        let bytes = crate::encode(&request).unwrap();
        assert!(bytes.len() <= crate::MAX_WIRE_BYTES);
        assert!(crate::decode::<Request>(&bytes).is_ok());
    }
    #[test]
    fn enrollment_without_recovery_keeps_the_earlier_wire() {
        // A client built before the recovery wrapper sends no such field.
        let earlier = br#"{"operation":"enrollment_finish","ticket":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"record":[1],"wrapped_master":[2],"document":[3]}"#;
        let Request::EnrollmentFinish { recovery, .. } = crate::decode(earlier).unwrap() else {
            panic!("an enrollment");
        };
        assert!(recovery.is_none());
        // And a legacy enrollment is sent exactly as before, without the field.
        let encoded = crate::encode(&Request::EnrollmentFinish {
            ticket: Token::generate().unwrap(),
            record: vec![1],
            wrapped_master: vec![2],
            document: vec![3],
            recovery: None,
        })
        .unwrap();
        assert!(!String::from_utf8(encoded).unwrap().contains("recovery"));
        let with = br#"{"operation":"enrollment_finish","ticket":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"record":[1],"wrapped_master":[2],"document":[3],"recovery":[4]}"#;
        let Request::EnrollmentFinish { recovery, .. } = crate::decode(with).unwrap() else {
            panic!("an enrollment");
        };
        assert_eq!(recovery, Some(vec![4]));
    }

    /// `ReportPresence` as every Central before the table read it, frozen:
    /// `Request` is `deny_unknown_fields`, so such a Central refuses a report
    /// that carries a table, which is why a client sends one only after the
    /// socket's `ready` announced tables.
    #[derive(Deserialize)]
    #[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
    #[allow(dead_code)] // only decoded, never read
    enum Before {
        ReportPresence {
            activity: Option<crate::presence::Activity>,
            idle: bool,
        },
    }

    fn table() -> crate::presence::Table {
        crate::presence::Table {
            origin: "https://gateway.example".into(),
            game: "01937d4e-7b1c-7000-8000-000000000001".into(),
            name: "Friday \"night\" \\ draft".into(),
            seats: 4,
            taken: 2,
        }
    }

    #[test]
    fn a_report_without_a_table_is_the_bytes_it_always_was_both_ways() {
        let report = Request::ReportPresence {
            activity: Some(crate::presence::Activity::Table),
            idle: true,
            table: None,
        };
        let bytes = crate::encode(&report).unwrap();
        assert_eq!(
            bytes,
            br#"{"operation":"report_presence","activity":"table","idle":true}"#
        );
        // an older Central reads it as before
        assert!(crate::decode::<Before>(&bytes).is_ok());
        // and this one reads an older client's report, with no table
        let Request::ReportPresence {
            activity,
            idle,
            table,
        } = crate::decode(br#"{"operation":"report_presence","activity":"playing","idle":false}"#)
            .unwrap()
        else {
            panic!("a report");
        };
        assert_eq!(activity, Some(crate::presence::Activity::Playing));
        assert!(!idle && table.is_none());
    }

    #[test]
    fn a_report_with_a_table_round_trips_and_an_older_central_refuses_it() {
        let report = Request::ReportPresence {
            activity: Some(crate::presence::Activity::Table),
            idle: false,
            table: Some(table()),
        };
        let bytes = crate::encode(&report).unwrap();
        let Request::ReportPresence { table: read, .. } = crate::decode(&bytes).unwrap() else {
            panic!("a report");
        };
        assert_eq!(read, Some(table()));
        // the frozen reader of before refuses it whole
        assert!(crate::decode::<Before>(&bytes).is_err());
    }

    #[test]
    fn a_table_that_does_not_decode_is_dropped_and_the_report_still_read() {
        for table in [
            "null",
            "7",
            r#""a table""#,
            "[]",
            "{}",
            r#"{"origin":"https://gateway.example","game":"g","name":"n","seats":300,"taken":1}"#,
            r#"{"origin":"https://gateway.example","game":"g","name":"n","seats":4}"#,
            r#"{"origin":"https://gateway.example","game":"g","name":"n","seats":"4","taken":1}"#,
            r#"{"origin":1,"game":"g","name":"n","seats":4,"taken":1}"#,
            r#"{"origin":"https://gateway.example","game":"g","name":{"deep":[[[]]]},"seats":4,"taken":1}"#,
        ] {
            let bytes = format!(
                r#"{{"operation":"report_presence","activity":"playing","idle":true,"table":{table}}}"#
            );
            let Ok(Request::ReportPresence {
                activity,
                idle,
                table: read,
            }) = crate::decode(bytes.as_bytes())
            else {
                panic!("the report around {table} is read");
            };
            assert_eq!(activity, Some(crate::presence::Activity::Playing));
            assert!(idle);
            assert_eq!(read, None, "{table}");
        }
        // a later field of a table is read past, as a later field of a report is not
        let later = r#"{"operation":"report_presence","activity":"table","idle":false,"table":{"origin":"https://gateway.example","game":"g","name":"n","seats":4,"taken":1,"format":"draft"}}"#;
        let Request::ReportPresence { table: read, .. } = crate::decode(later.as_bytes()).unwrap()
        else {
            panic!("a report");
        };
        assert_eq!(read.map(|table| table.game), Some("g".to_owned()));
        assert!(
            crate::decode::<Request>(
                br#"{"operation":"report_presence","activity":null,"idle":false,"tables":[]}"#
            )
            .is_err()
        );
        // what no JSON reader takes refuses the request, as it always did:
        // a field given twice, a value nested past the parser's depth
        let twice = br#"{"operation":"report_presence","activity":null,"idle":false,"table":null,"table":null}"#;
        assert!(crate::decode::<Request>(twice).is_err());
        let deep = format!(
            r#"{{"operation":"report_presence","activity":null,"idle":false,"table":{}{}}}"#,
            "[".repeat(200),
            "]".repeat(200)
        );
        assert!(crate::decode::<Request>(deep.as_bytes()).is_err());
    }

    #[test]
    fn the_account_summary_and_set_recovery_have_the_designed_shapes() {
        let summary = Response::AccountSummary {
            identity: Identity {
                account: [7; 16],
                epoch: 2,
            },
            username: "synthetic".into(),
            display_name: None,
            tag: None,
            source: AccountSource::Legacy,
            recovery: false,
            admin: false,
            signed_in_at: 1_800_000_000,
            expires_at: 1_800_001_800,
        };
        let text = String::from_utf8(crate::encode(&summary).unwrap()).unwrap();
        assert_eq!(
            text,
            r#"{"result":"account_summary","identity":{"account":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7],"epoch":2},"username":"synthetic","display_name":null,"tag":null,"source":"legacy","recovery":false,"admin":false,"signed_in_at":1800000000,"expires_at":1800001800}"#
        );
        assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        let registered = text.replace(r#""legacy""#, r#""registered""#);
        let Response::AccountSummary { source, .. } =
            crate::decode::<Response>(registered.as_bytes()).unwrap()
        else {
            panic!("a summary");
        };
        assert_eq!(source, AccountSource::Registered);
        for bad in [
            text.replace(r#""legacy""#, r#""official""#),
            text.replace(r#","admin":false"#, ""),
            text.replace(r#""admin":false"#, r#""admin":false,"role":"admin""#),
        ] {
            assert!(crate::decode::<Response>(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(matches!(
            crate::decode::<Request>(br#"{"operation":"account_summary"}"#).unwrap(),
            Request::AccountSummary
        ));
        let Request::SetRecovery { recovery } =
            crate::decode(br#"{"operation":"set_recovery","recovery":[1,2,3]}"#).unwrap()
        else {
            panic!("a recovery");
        };
        assert_eq!(recovery, [1, 2, 3]);
        assert!(crate::decode::<Request>(br#"{"operation":"set_recovery"}"#).is_err());
    }

    #[test]
    fn a_registration_carries_its_proof_and_legacy_reserve_still_decodes() {
        // A registration without the proof of work is not one any more.
        assert!(
            crate::decode::<Request>(
                br#"{"operation":"register","username":"synthetic","beta_key":"k"}"#
            )
            .is_err()
        );
        let Request::Register {
            username,
            display_name,
            nonce,
            counters,
            ..
        } = crate::decode(
            br#"{"operation":"register","username":"synthetic","nonce":"n","counters":[1,2]}"#,
        )
        .unwrap()
        else {
            panic!("a registration");
        };
        assert_eq!((username.as_str(), display_name), ("synthetic", None));
        assert_eq!((nonce.as_str(), counters), ("n", vec![1, 2]));
        let challenge = crate::encode(&Response::RegisterChallenge {
            nonce: "n".into(),
            parts: 8,
            difficulty: 16,
            expires_at: 1,
        })
        .unwrap();
        assert_eq!(
            String::from_utf8(challenge).unwrap(),
            r#"{"result":"register_challenge","nonce":"n","parts":8,"difficulty":16,"expires_at":1}"#
        );
        assert!(matches!(
            crate::decode::<Request>(br#"{"operation":"register_challenge"}"#).unwrap(),
            Request::RegisterChallenge
        ));
        // What the page sent before it reported its browser is sent the
        // same, byte for byte: nothing was added to it.
        assert_eq!(
            crate::encode(&Request::RegisterChallenge).unwrap(),
            br#"{"operation":"register_challenge"}"#
        );
        // The bridge built before display names sends neither field.
        let Request::LegacyReserve {
            display_name, tag, ..
        } = crate::decode(
            br#"{"operation":"legacy_reserve","legacy_id":"x","username":"synthetic"}"#,
        )
        .unwrap()
        else {
            panic!("a reservation");
        };
        assert_eq!((display_name, tag), (None, None));
        let earlier = Request::LegacyReserve {
            legacy_id: "x".into(),
            username: "synthetic".into(),
            display_name: None,
            tag: None,
        };
        assert_eq!(
            String::from_utf8(crate::encode(&earlier).unwrap()).unwrap(),
            r#"{"operation":"legacy_reserve","legacy_id":"x","username":"synthetic"}"#
        );
        let Request::LegacyReserve {
            display_name, tag, ..
        } = crate::decode(
            br#"{"operation":"legacy_reserve","legacy_id":"x","username":"synthetic","display_name":"Alice","tag":7}"#,
        )
        .unwrap()
        else {
            panic!("a reservation");
        };
        assert_eq!((display_name.as_deref(), tag), (Some("Alice"), Some(7)));
        for bad in [
            br#"{"operation":"legacy_reserve","legacy_id":"x","username":"synthetic","tag":-1}"#.as_slice(),
            br#"{"operation":"legacy_reserve","legacy_id":"x","username":"synthetic","tag":4294967296}"#,
            br#"{"operation":"register","username":"synthetic","nonce":"n","counters":[],"name":"Alice"}"#,
            // the closed beta's key is no field any more
            br#"{"operation":"register","username":"synthetic","beta_key":"k","nonce":"n","counters":[]}"#,
        ] {
            assert!(crate::decode::<Request>(bad).is_err());
        }
    }

    #[test]
    fn a_challenge_for_a_reported_browser_is_its_own_operation() {
        let sent = crate::encode(&Request::RegisterChallengeFor { signals: 3 }).unwrap();
        assert_eq!(
            String::from_utf8(sent).unwrap(),
            r#"{"operation":"register_challenge_for","signals":3}"#
        );
        // Bits a later page may send decode; Central reads the ones it knows.
        assert!(matches!(
            crate::decode::<Request>(br#"{"operation":"register_challenge_for","signals":255}"#)
                .unwrap(),
            Request::RegisterChallengeFor { signals: 255 }
        ));
        for refused in [
            &br#"{"operation":"register_challenge_for"}"#[..],
            br#"{"operation":"register_challenge_for","signals":256}"#,
            br#"{"operation":"register_challenge_for","signals":-1}"#,
            br#"{"operation":"register_challenge_for","signals":"1"}"#,
            br#"{"operation":"register_challenge_for","signals":1,"difficulty":1}"#,
        ] {
            assert!(crate::decode::<Request>(refused).is_err());
        }
        // Why the report has a request of its own: serde takes a stray
        // field on a variant without fields, so a Central from before
        // would have ignored a `signals` on the old request silently.
        assert!(matches!(
            crate::decode::<Request>(br#"{"operation":"register_challenge","signals":1}"#),
            Ok(Request::RegisterChallenge)
        ));
        // Its answer is the challenge as it was: no field tells the page
        // what Central made of its report.
        let answer: Response = crate::decode(
            br#"{"result":"register_challenge","nonce":"n","parts":8,"difficulty":20,"expires_at":1}"#,
        )
        .unwrap();
        assert!(matches!(
            answer,
            Response::RegisterChallenge { difficulty: 20, .. }
        ));
        assert!(
            crate::decode::<Response>(
                br#"{"result":"register_challenge","nonce":"n","parts":8,"difficulty":20,"expires_at":1,"points":4}"#
            )
            .is_err()
        );
    }

    #[test]
    fn the_memory_hard_challenge_is_an_answer_of_its_own() {
        let work = Response::RegisterWork {
            nonce: "n".into(),
            parts: 8,
            difficulty: 4,
            memory: 16_384,
            passes: 1,
            expires_at: 1,
        };
        assert_eq!(
            String::from_utf8(crate::encode(&work).unwrap()).unwrap(),
            r#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":16384,"passes":1,"expires_at":1}"#
        );
        let Response::RegisterWork {
            nonce,
            parts,
            difficulty,
            memory,
            passes,
            expires_at,
        } = crate::decode(
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":16384,"passes":1,"expires_at":1}"#,
        )
        .unwrap()
        else {
            panic!("a challenge");
        };
        assert_eq!((nonce.as_str(), parts, difficulty), ("n", 8, 4));
        assert_eq!((memory, passes, expires_at), (16_384, 1, 1));
        for refused in [
            // every field is the price or the nonce: none may be missing
            &br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"passes":1,"expires_at":1}"#[..],
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":16384,"expires_at":1}"#,
            br#"{"result":"register_work","nonce":"n","difficulty":4,"memory":16384,"passes":1,"expires_at":1}"#,
            br#"{"result":"register_work","nonce":"n","parts":8,"memory":16384,"passes":1,"expires_at":1}"#,
            // none out of its type's range, none of another type
            br#"{"result":"register_work","nonce":"n","parts":256,"difficulty":4,"memory":16384,"passes":1,"expires_at":1}"#,
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":-1,"memory":16384,"passes":1,"expires_at":1}"#,
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":4294967296,"passes":1,"expires_at":1}"#,
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":"16384","passes":1,"expires_at":1}"#,
            // and none beside them
            br#"{"result":"register_work","nonce":"n","parts":8,"difficulty":4,"memory":16384,"passes":1,"expires_at":1,"lanes":1}"#,
        ] {
            assert!(crate::decode::<Response>(refused).is_err());
        }
        // Why it is an answer of its own: the older one takes no field
        // more, so a page from before could not have been told a memory.
        assert!(
            crate::decode::<Response>(
                br#"{"result":"register_challenge","nonce":"n","parts":8,"difficulty":4,"memory":16384,"passes":1,"expires_at":1}"#
            )
            .is_err()
        );
        // The registration that follows is the one it was, byte for byte:
        // nonce and counters say everything, the price stays with Central.
        let register = Request::Register {
            username: "synthetic".into(),
            nonce: "n".into(),
            counters: vec![1, 2],
            display_name: None,
            invite_code: None,
        };
        assert_eq!(
            String::from_utf8(crate::encode(&register).unwrap()).unwrap(),
            r#"{"operation":"register","username":"synthetic","nonce":"n","counters":[1,2]}"#
        );
        for refused in [
            &br#"{"operation":"register","username":"synthetic","nonce":"n","counters":[1],"memory":8}"#[..],
            br#"{"operation":"register","username":"synthetic","nonce":"n","counters":[1],"difficulty":0}"#,
        ] {
            assert!(crate::decode::<Request>(refused).is_err());
        }
        // What the older request always gets from this build.
        assert_eq!(
            crate::encode(&Response::RegistrationClosed).unwrap(),
            br#"{"result":"registration_closed"}"#
        );
        // Registration with an invite omits `invite_code` when `None` and preserves it when set.
        let invited = Request::Register {
            username: "synthetic".into(),
            nonce: "n".into(),
            counters: vec![1],
            display_name: None,
            invite_code: Some("AAAAAAAAAAAAAAAAAAAAAA".into()),
        };
        assert_eq!(
            String::from_utf8(crate::encode(&invited).unwrap()).unwrap(),
            r#"{"operation":"register","username":"synthetic","nonce":"n","counters":[1],"invite_code":"AAAAAAAAAAAAAAAAAAAAAA"}"#
        );
        let challenge: Request = crate::decode(
            br#"{"operation":"register_invite_challenge","signals":2,"invite_code":"AAAAAAAAAAAAAAAAAAAAAA"}"#,
        )
        .unwrap();
        assert!(matches!(
            challenge,
            Request::RegisterInviteChallenge { signals: 2, .. }
        ));
        let info: Request =
            crate::decode(br#"{"operation":"friend_invite_info","code":"AAAAAAAAAAAAAAAAAAAAAA"}"#)
                .unwrap();
        assert!(matches!(info, Request::FriendInviteInfo { .. }));
    }

    #[test]
    fn the_profile_requests_and_answer_have_the_designed_shapes() {
        let Request::SetDisplayName { display_name } =
            crate::decode(br#"{"operation":"set_display_name","display_name":"Alice"}"#).unwrap()
        else {
            panic!("a name");
        };
        assert_eq!(display_name, "Alice");
        assert!(crate::decode::<Request>(br#"{"operation":"set_display_name"}"#).is_err());
        let Request::LegacyProfile {
            legacy_id,
            display_name,
            tag,
        } = crate::decode(
            br#"{"operation":"legacy_profile","legacy_id":"x","display_name":null,"tag":13}"#,
        )
        .unwrap()
        else {
            panic!("a profile");
        };
        assert_eq!((legacy_id.as_str(), display_name, tag), ("x", None, 13));
        // The tag is what a profile carries; it is never left out.
        assert!(
            crate::decode::<Request>(
                br#"{"operation":"legacy_profile","legacy_id":"x","display_name":"Alice"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn the_session_token_requests_have_the_agreed_shapes() {
        assert!(matches!(
            crate::decode::<Request>(
                br#"{"operation":"gateway_token","gateway":"https://gateway.example","purpose":"admit"}"#
            )
            .unwrap(),
            Request::GatewayToken {
                purpose: GatewayPurpose::Admit,
                ..
            }
        ));
        assert!(matches!(
            crate::decode::<Request>(
                br#"{"operation":"register_invalidate","path":"/auth/central/invalidate"}"#
            )
            .unwrap(),
            Request::RegisterInvalidate { .. }
        ));
        assert!(matches!(
            crate::decode::<Request>(br#"{"operation":"gateway_revocations","after":7}"#).unwrap(),
            Request::GatewayRevocations { after: 7 }
        ));
        let token = || SignedToken::new(zeroize::Zeroizing::new("a.b.c".to_owned())).unwrap();
        for (answer, text) in [
            (
                Response::GatewayToken {
                    token: token(),
                    expires_at: 9,
                },
                r#"{"result":"gateway_token","token":"a.b.c","expires_at":9}"#,
            ),
            (Response::ProveAgain {}, r#"{"result":"prove_again"}"#),
            (
                Response::GatewayHeartbeat { last_revocation: 4 },
                r#"{"result":"gateway_heartbeat","last_revocation":4}"#,
            ),
            (
                Response::GatewayRevocations {
                    token: Some(token()),
                    last: 3,
                    floor: 1,
                },
                r#"{"result":"gateway_revocations","token":"a.b.c","last":3,"floor":1}"#,
            ),
            (
                Response::GatewayRevocations {
                    token: None,
                    last: 3,
                    floor: 4,
                },
                r#"{"result":"gateway_revocations","token":null,"last":3,"floor":4}"#,
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&answer).unwrap()).unwrap(),
                text
            );
            assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        }
    }

    /// The page's sign-in (`docs/accounts/page-sign-in.md`): the exact JSON both
    /// repositories build against.
    #[test]
    fn the_page_s_requests_have_the_agreed_shapes() {
        let code = || Token::from_secret_bytes(zeroize::Zeroizing::new([1; 32]));
        let ones = format!("[{}]", vec!["1"; 32].join(","));
        let twos = format!("[{}]", vec!["2"; 32].join(","));
        for (request, text) in [
            (
                Request::PageServed {},
                r#"{"operation":"page_served"}"#.to_owned(),
            ),
            (
                Request::PageStart {
                    public_key: vec![1; 32],
                    challenge: vec![2; 32],
                },
                format!(r#"{{"operation":"page_start","public_key":{ones},"challenge":{twos}}}"#),
            ),
            (
                Request::PageApprove {
                    code: code(),
                    sealed: vec![1; 32],
                    proof: vec![2; 32],
                    sign_out: true,
                },
                format!(
                    r#"{{"operation":"page_approve","code":{ones},"sealed":{ones},"proof":{twos},"sign_out":true}}"#
                ),
            ),
            (
                Request::PageCancel { code: code() },
                format!(r#"{{"operation":"page_cancel","code":{ones}}}"#),
            ),
            (
                Request::PageRedeem {
                    code: code(),
                    verifier: vec![2; 32],
                },
                format!(r#"{{"operation":"page_redeem","code":{ones},"verifier":{twos}}}"#),
            ),
            (
                Request::PageHalf {},
                r#"{"operation":"page_half"}"#.to_owned(),
            ),
            (
                Request::SocketTicket {
                    socket: PageSocket::Push,
                },
                r#"{"operation":"socket_ticket","socket":"push"}"#.to_owned(),
            ),
            (
                Request::SocketTicket {
                    socket: PageSocket::Tower,
                },
                r#"{"operation":"socket_ticket","socket":"tower"}"#.to_owned(),
            ),
            (
                Request::TowerSocket {},
                r#"{"operation":"tower_socket"}"#.to_owned(),
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&request).unwrap()).unwrap(),
                text
            );
            assert!(crate::decode::<Request>(text.as_bytes()).is_ok());
            // Nothing beside the named fields: no address, no origin, no account.
            for more in ["return_to", "origin", "account"] {
                let more = format!("{},\"{more}\":\"x\"}}", &text[..text.len() - 1]);
                assert!(crate::decode::<Request>(more.as_bytes()).is_err());
            }
        }
    }

    /// And what is answered to them.
    #[test]
    fn the_page_s_answers_have_the_agreed_shapes() {
        let code = || Token::from_secret_bytes(zeroize::Zeroizing::new([1; 32]));
        let ones = format!("[{}]", vec!["1"; 32].join(","));
        let token = SignedToken::new(zeroize::Zeroizing::new("a.b.c".to_owned())).unwrap();
        for (answer, text) in [
            (
                Response::PageServed {
                    origin: "https://play.example".into(),
                },
                r#"{"result":"page_served","origin":"https://play.example"}"#.to_owned(),
            ),
            (
                Response::PageStarted {
                    code: code(),
                    expires_at: 9,
                },
                format!(r#"{{"result":"page_started","code":{ones},"expires_at":9}}"#),
            ),
            (
                Response::PageApproved {
                    return_to: "https://play.example/".into(),
                },
                r#"{"result":"page_approved","return_to":"https://play.example/"}"#.to_owned(),
            ),
            (
                Response::PageSession {
                    token,
                    identity: Identity {
                        account: [3; 16],
                        epoch: 1,
                    },
                    username: "person".into(),
                    display_name: None,
                    tag: Some(7),
                    sealed: vec![1; 32],
                    seal_until: 8,
                    expires_at: 9,
                    ends_at: 10,
                    half: vec![1; 32],
                },
                format!(
                    r#"{{"result":"page_session","token":"a.b.c","identity":{{"account":[{}],"epoch":1}},"username":"person","display_name":null,"tag":7,"sealed":{ones},"seal_until":8,"expires_at":9,"ends_at":10,"half":{ones}}}"#,
                    vec!["3"; 16].join(",")
                ),
            ),
            (
                Response::PageHalf { half: vec![1; 32] },
                format!(r#"{{"result":"page_half","half":{ones}}}"#),
            ),
            (
                Response::SocketTicket {
                    socket: PageSocket::Push,
                    origin: "https://central.example".into(),
                    ticket: code(),
                    expires_at: 9,
                },
                format!(
                    r#"{{"result":"socket_ticket","socket":"push","origin":"https://central.example","ticket":{ones},"expires_at":9}}"#
                ),
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&answer).unwrap()).unwrap(),
                text
            );
            assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        }
    }

    /// A browser's sign-in at a gateway (Baylee
    /// `baylee:docs/proposals/browser-sign-in.md`): the exact JSON both repositories
    /// build against. A peer that knows none of it refuses each by its name.
    #[test]
    fn the_browser_sign_in_has_the_agreed_shapes() {
        let code = || Token::from_secret_bytes(zeroize::Zeroizing::new([1; 32]));
        let ones = format!("[{}]", vec!["1"; 32].join(","));
        let twos = format!("[{}]", vec!["2"; 32].join(","));
        for (request, text) in [
            (
                Request::WebPlayTarget {
                    gateway: "https://gateway.example".into(),
                },
                r#"{"operation":"web_play_target","gateway":"https://gateway.example"}"#.to_owned(),
            ),
            (
                Request::WebPlayApprove {
                    gateway: "https://gateway.example".into(),
                    challenge: vec![2; 32],
                },
                format!(
                    r#"{{"operation":"web_play_approve","gateway":"https://gateway.example","challenge":{twos}}}"#
                ),
            ),
            (
                Request::WebPlayRedeem {
                    code: code(),
                    verifier: vec![2; 32],
                },
                format!(r#"{{"operation":"web_play_redeem","code":{ones},"verifier":{twos}}}"#),
            ),
            (
                Request::WebPlayRefresh { sid: "ab".into() },
                r#"{"operation":"web_play_refresh","sid":"ab"}"#.to_owned(),
            ),
            (
                Request::WebPlayEnd { sid: "ab".into() },
                r#"{"operation":"web_play_end","sid":"ab"}"#.to_owned(),
            ),
            (
                Request::WebPlayServed {},
                r#"{"operation":"web_play_served"}"#.to_owned(),
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&request).unwrap()).unwrap(),
                text
            );
            assert!(crate::decode::<Request>(text.as_bytes()).is_ok());
            // Nothing beside the named fields: no other address, no state.
            let more = format!("{},\"return_to\":\"x\"}}", &text[..text.len() - 1]);
            assert!(crate::decode::<Request>(more.as_bytes()).is_err());
        }
        let token = SignedToken::new(zeroize::Zeroizing::new("a.b.c".to_owned())).unwrap();
        for (answer, text) in [
            (
                Response::WebPlayTarget {
                    origin: "https://gateway.example".into(),
                    name: "Example".into(),
                    official: false,
                    terms: None,
                    referrer: false,
                },
                r#"{"result":"web_play_target","origin":"https://gateway.example","name":"Example","official":false,"terms":null}"#.to_owned(),
            ),
            (
                Response::WebPlayTarget {
                    origin: "https://gateway.example".into(),
                    name: "Example".into(),
                    official: true,
                    terms: None,
                    referrer: true,
                },
                r#"{"result":"web_play_target","origin":"https://gateway.example","name":"Example","official":true,"terms":null,"referrer":true}"#.to_owned(),
            ),
            (
                Response::WebPlayApproved {
                    code: code(),
                    return_to: "https://gateway.example/play/".into(),
                    expires_at: 9,
                },
                format!(
                    r#"{{"result":"web_play_approved","code":{ones},"return_to":"https://gateway.example/play/","expires_at":9}}"#
                ),
            ),
            (
                Response::WebPlaySession {
                    token,
                    expires_at: 9,
                    ends_at: 10,
                },
                r#"{"result":"web_play_session","token":"a.b.c","expires_at":9,"ends_at":10}"#
                    .to_owned(),
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&answer).unwrap()).unwrap(),
                text
            );
            assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        }
    }

    /// A runner's exchange carries its token in the body and nothing else;
    /// its answer is a bearer without a master key.
    #[test]
    fn the_runner_s_exchange_has_the_designed_shapes() {
        let token = Token::generate().unwrap();
        let request = Request::AiRunnerSession {
            token,
            account: [7; 16],
        };
        let text = String::from_utf8(crate::encode(&request).unwrap()).unwrap();
        assert!(text.starts_with(r#"{"operation":"ai_runner_session","token":["#));
        assert!(text.ends_with(r#""account":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]}"#));
        assert!(matches!(
            crate::decode::<Request>(text.as_bytes()).unwrap(),
            Request::AiRunnerSession { account, .. } if account == [7; 16]
        ));
        for bad in [
            text.replace(r#","account":["#, r#","name":"x","account":["#),
            text.replace(r#","account":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]"#, ""),
            r#"{"operation":"ai_runner_session","token":"bat_00","account":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]}"#.to_owned(),
        ] {
            assert!(crate::decode::<Request>(bad.as_bytes()).is_err(), "{bad}");
        }
        let answer = Response::AiRunnerSession {
            token: SignedToken::new(zeroize::Zeroizing::new("a.b.c".to_owned())).unwrap(),
            identity: Identity {
                account: [7; 16],
                epoch: 1,
            },
            expires_at: 9,
        };
        let text = String::from_utf8(crate::encode(&answer).unwrap()).unwrap();
        assert_eq!(
            text,
            r#"{"result":"ai_runner_session","token":"a.b.c","identity":{"account":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7],"epoch":1},"expires_at":9}"#
        );
        assert!(!text.contains("wrapped_master"));
        let mut decoded = crate::decode::<Response>(text.as_bytes()).unwrap();
        // a caller of protocol 2 is never answered one, and nothing in it is cut
        decoded.omit_ai();
        assert_eq!(
            String::from_utf8(crate::encode(&decoded).unwrap()).unwrap(),
            text
        );
    }

    #[test]
    fn a_request_for_one_act_names_the_act_and_the_game() {
        for (act, text) in [(GatewayAct::Close, "close"), (GatewayAct::Watch, "watch")] {
            let request = Request::GatewayActToken {
                gateway: "https://gateway.example".into(),
                act,
                game: [7; 16],
            };
            let written = String::from_utf8(crate::encode(&request).unwrap()).unwrap();
            assert_eq!(
                written,
                format!(
                    r#"{{"operation":"gateway_act_token","gateway":"https://gateway.example","act":"{text}","game":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]}}"#
                )
            );
            let Request::GatewayActToken {
                gateway,
                act: read,
                game,
            } = crate::decode(written.as_bytes()).unwrap()
            else {
                panic!("another request");
            };
            assert_eq!(
                (gateway.as_str(), read, game),
                ("https://gateway.example", act, [7; 16])
            );
        }
        // Every field is asked for, nothing else is taken, and neither request is the
        // other with a field more.
        let start = r#"{"operation":"gateway_act_token","gateway":"https://g.example""#;
        for text in [
            format!("{start}}}"),
            format!(r#"{start},"act":"close"}}"#),
            format!(r#"{start},"game":{ID}}}"#),
            format!(r#"{start},"act":"close","game":null}}"#),
            format!(r#"{start},"act":"close","game":[1,2,3]}}"#),
            format!(r#"{start},"act":"open","game":{ID}}}"#),
            format!(r#"{start},"act":"Close","game":{ID}}}"#),
            format!(r#"{start},"act":["close","watch"],"game":{ID}}}"#),
            format!(r#"{start},"act":"close","game":{ID},"purpose":"admin"}}"#),
            format!(r#"{start},"act":"close","act":"watch","game":{ID}}}"#),
            format!(
                r#"{{"operation":"gateway_token","gateway":"https://g.example","purpose":"admin","act":"close","game":{ID}}}"#
            ),
            r#"{"operation":"gateway_token","gateway":"https://g.example","purpose":"admin_act"}"#
                .to_owned(),
        ] {
            assert!(crate::decode::<Request>(text.as_bytes()).is_err(), "{text}");
        }
    }

    #[test]
    fn what_the_tokens_replaced_is_gone_from_the_wire() {
        const LEASE: &str = "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]";
        for operation in [
            r#"{"operation":"gateway_ticket","gateway":"https://g.example","purpose":"admit"}"#
                .to_owned(),
            format!(r#"{{"operation":"redeem_gateway","ticket":{LEASE},"purpose":"admit"}}"#),
            format!(r#"{{"operation":"gateway_session","lease":{LEASE},"purpose":"admit"}}"#),
            format!(r#"{{"operation":"gateway_profile","lease":{LEASE},"purpose":"admit"}}"#),
            format!(
                r#"{{"operation":"gateway_authorize","lease":{LEASE},"purpose":"admit","terms":null}}"#
            ),
            format!(r#"{{"operation":"check_gateway_admin","account":{LEASE}}}"#),
            r#"{"operation":"gateway_token","gateway":"https://g.example","purpose":"export"}"#
                .to_owned(),
            r#"{"operation":"gateway_token","gateway":"https://g.example","purpose":"link"}"#
                .to_owned(),
        ] {
            assert!(
                crate::decode::<Request>(operation.as_bytes()).is_err(),
                "{operation}"
            );
        }
    }

    const METADATA: &str =
        r#"{"name":"Synthetic","version":"1.2.3-test","website":"https://gateway.invalid/"}"#;
    const ACTIVITY: &str = r#"{"players":12,"playing":8,"tables":3,"games":4}"#;
    /// A pulse's activity as it was before the fourth count.
    const THREE: &str = r#"{"players":12,"tables":3,"games":4}"#;
    const ID: &str = "[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]";
    const COUNTED: crate::gateway::GatewayActivity = crate::gateway::GatewayActivity {
        players: 12,
        playing: 8,
        tables: 3,
        games: 4,
    };

    fn gateway_id() -> [u8; 16] {
        core::array::from_fn(|i| u8::try_from(i + 1).unwrap())
    }

    fn metadata() -> crate::gateway::GatewayMetadata {
        crate::gateway::GatewayMetadata {
            name: "Synthetic".into(),
            version: "1.2.3-test".into(),
            website: "https://gateway.invalid/".into(),
        }
    }

    fn text<T: Serialize>(value: &T) -> String {
        String::from_utf8(crate::encode(value).unwrap()).unwrap()
    }

    /// The pulse and the figures are operations of their own. The heartbeat,
    /// the directory and a listing are, byte for byte, what a client or
    /// gateway built before them sends and reads, and take nothing new.
    #[test]
    fn the_heartbeat_and_the_directory_keep_the_earlier_wire_and_take_no_activity() {
        let id = gateway_id();
        let heartbeat = format!(r#"{{"operation":"gateway_heartbeat","metadata":{METADATA}}}"#);
        assert_eq!(
            text(&Request::GatewayHeartbeat {
                metadata: metadata()
            }),
            heartbeat
        );
        assert!(matches!(
            crate::decode::<Request>(heartbeat.as_bytes()).unwrap(),
            Request::GatewayHeartbeat { .. }
        ));
        for (request, wire) in [
            (
                Request::GatewayDirectory { after: None },
                r#"{"operation":"gateway_directory","after":null}"#.to_owned(),
            ),
            (
                Request::GatewayDirectory { after: Some(id) },
                format!(r#"{{"operation":"gateway_directory","after":{ID}}}"#),
            ),
        ] {
            assert_eq!(text(&request), wire);
            assert!(matches!(
                crate::decode::<Request>(wire.as_bytes()).unwrap(),
                Request::GatewayDirectory { .. }
            ));
        }
        let listing = format!(
            r#"{{"id":{ID},"origin":"https://gateway.invalid","metadata":{METADATA},"online":true}}"#
        );
        let directory = format!(r#"{{"result":"gateway_directory","gateways":[{listing}]}}"#);
        assert_eq!(
            text(&Response::GatewayDirectory {
                gateways: vec![crate::gateway::GatewayListing {
                    id,
                    origin: "https://gateway.invalid".into(),
                    metadata: metadata(),
                    online: true,
                }],
            }),
            directory
        );
        assert!(crate::decode::<Response>(directory.as_bytes()).is_ok());
        assert_eq!(text(&Response::Done), r#"{"result":"done"}"#);
        // None of them takes an activity: the old shapes stay closed.
        let with_activity =
            heartbeat.replace(r#"/"}}"#, &format!(r#"/"}},"activity":{ACTIVITY}}}"#));
        assert!(with_activity.contains("activity"));
        assert!(crate::decode::<Request>(with_activity.as_bytes()).is_err());
        for changed in [
            directory.replace(
                r#","online":true"#,
                &format!(r#","online":true,"activity":{ACTIVITY}"#),
            ),
            directory.replace(r#""gateways":["#, r#""accounts":1,"gateways":["#),
        ] {
            assert_ne!(changed, directory);
            assert!(crate::decode::<Response>(changed.as_bytes()).is_err());
        }
    }

    /// The pulse: a heartbeat's metadata and the four counts, all required.
    #[test]
    fn the_pulse_has_the_designed_shape() {
        let pulse = format!(
            r#"{{"operation":"gateway_pulse","metadata":{METADATA},"activity":{ACTIVITY}}}"#
        );
        assert_eq!(
            text(&Request::GatewayPulse {
                metadata: metadata(),
                activity: COUNTED,
            }),
            pulse
        );
        let Request::GatewayPulse {
            metadata: read,
            activity,
        } = crate::decode(pulse.as_bytes()).unwrap()
        else {
            panic!("a pulse");
        };
        assert_eq!((read.name.as_str(), activity), ("Synthetic", COUNTED));
        for bad in [
            format!(r#"{{"operation":"gateway_pulse","metadata":{METADATA}}}"#),
            format!(r#"{{"operation":"gateway_pulse","activity":{ACTIVITY}}}"#),
            format!(
                r#"{{"operation":"gateway_pulse","metadata":{METADATA},"activity":{ACTIVITY},"origin":"https://elsewhere.invalid"}}"#
            ),
            format!(
                r#"{{"operation":"gateway_pulse","metadata":{METADATA},"activity":{{"players":12,"playing":8,"tables":3,"games":4,"names":[]}}}}"#
            ),
            // The three counts from before the fourth are no pulse.
            format!(r#"{{"operation":"gateway_pulse","metadata":{METADATA},"activity":{THREE}}}"#),
        ] {
            assert!(crate::decode::<Request>(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    /// The donation figures: nothing in, totals out, and nothing else either way.
    #[test]
    fn the_donation_figures_have_the_designed_shapes() {
        use crate::funding::{Funding, Monthly, Once};
        let request = r#"{"operation":"public_funding"}"#;
        assert_eq!(text(&Request::PublicFunding {}), request);
        assert!(matches!(
            crate::decode::<Request>(request.as_bytes()).unwrap(),
            Request::PublicFunding {}
        ));
        for bad in [
            r#"{"operation":"public_funding","after":null}"#,
            r#"{"operation":"public_funding","platform":"kofi"}"#,
        ] {
            assert!(crate::decode::<Request>(bad.as_bytes()).is_err(), "{bad}");
        }
        let funding = Funding {
            github: None,
            liberapay: Some(Monthly {
                month: 10_010,
                supporters: 3,
            }),
            kofi: Some(Monthly {
                month: 0,
                supporters: 0,
            }),
            once: Some(Once {
                total: 23_500,
                count: 12,
                since: "2026-11-18".into(),
            }),
        };
        let answer = r#"{"result":"public_funding","funding":{"github":null,"liberapay":{"month":10010,"supporters":3},"kofi":{"month":0,"supporters":0},"once":{"total":23500,"count":12,"since":"2026-11-18"}}}"#;
        assert_eq!(
            text(&Response::PublicFunding {
                funding: funding.clone()
            }),
            answer
        );
        let Response::PublicFunding { funding: read } = crate::decode(answer.as_bytes()).unwrap()
        else {
            panic!("the donation figures");
        };
        assert_eq!(read, funding);
        assert!(
            crate::decode::<Response>(
                answer
                    .replace(r#""count":12,"#, r#""count":12,"donors":[],"#)
                    .as_bytes()
            )
            .is_err()
        );
    }

    /// The figures: a cursor in, the accounts and a page of counts out.
    #[test]
    fn the_figures_have_the_designed_shapes() {
        use crate::gateway::GatewayFigures;
        let id = gateway_id();
        for (request, wire) in [
            (
                Request::PublicFigures { after: None },
                r#"{"operation":"public_figures","after":null}"#.to_owned(),
            ),
            (
                Request::PublicFigures { after: Some(id) },
                format!(r#"{{"operation":"public_figures","after":{ID}}}"#),
            ),
        ] {
            assert_eq!(text(&request), wire);
            assert!(matches!(
                crate::decode::<Request>(wire.as_bytes()).unwrap(),
                Request::PublicFigures { .. }
            ));
        }
        // A cursor left out is none, as the directory reads it.
        for operation in ["public_figures", "gateway_directory"] {
            assert!(matches!(
                crate::decode::<Request>(format!(r#"{{"operation":"{operation}"}}"#).as_bytes())
                    .unwrap(),
                Request::PublicFigures { after: None } | Request::GatewayDirectory { after: None }
            ));
        }
        assert!(
            crate::decode::<Request>(br#"{"operation":"public_figures","after":null,"token":"x"}"#)
                .is_err()
        );
        let figures = format!(
            r#"{{"result":"public_figures","accounts":42,"gateways":[{{"id":{ID},"activity":{ACTIVITY}}}]}}"#
        );
        let page = || {
            vec![GatewayFigures {
                id,
                activity: COUNTED,
            }]
        };
        assert_eq!(
            text(&Response::PublicFigures {
                accounts: 42,
                gateways: page(),
            }),
            figures
        );
        let Response::PublicFigures { accounts, gateways } =
            crate::decode(figures.as_bytes()).unwrap()
        else {
            panic!("the figures");
        };
        assert_eq!((accounts, gateways), (42, page()));
        for bad in [
            figures.replace(r#""accounts":42,"#, ""),
            figures.replace(r#""accounts":42"#, r#""accounts":-1"#),
            figures.replace(r#""activity""#, r#""name":"Synthetic","activity""#),
            figures.replace(r#""accounts":42"#, r#""accounts":42,"usernames":[]"#),
            // A gateway's three counts from before the fourth.
            figures.replace(ACTIVITY, THREE),
        ] {
            assert!(crate::decode::<Response>(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_password_change_has_the_designed_shapes() {
        const ATTEMPT: &str = "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]";
        let start = br#"{"operation":"change_password_start","login":[1],"registration":[2]}"#;
        let Request::ChangePasswordStart {
            login,
            registration,
        } = crate::decode(start).unwrap()
        else {
            panic!("a start");
        };
        assert_eq!((login, registration), (vec![1], vec![2]));
        let finish = format!(
            r#"{{"operation":"change_password_finish","attempt":{ATTEMPT},"proof":[3],"record":[4],"wrapped_master":[5]}}"#
        );
        let Request::ChangePasswordFinish {
            proof,
            record,
            wrapped_master,
            ..
        } = crate::decode(finish.as_bytes()).unwrap()
        else {
            panic!("a finish");
        };
        assert_eq!((proof, record, wrapped_master), (vec![3], vec![4], vec![5]));
        let challenge = Response::PasswordChallenge {
            attempt: Token::from_secret_bytes(zeroize::Zeroizing::new([0; 32])),
            login: vec![6],
            registration: vec![7],
        };
        let text = String::from_utf8(crate::encode(&challenge).unwrap()).unwrap();
        assert_eq!(
            text,
            format!(
                r#"{{"result":"password_challenge","attempt":{ATTEMPT},"login":[6],"registration":[7]}}"#
            )
        );
        assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        // Neither part may be left out, and no password or identity rides along.
        for bad in [
            br#"{"operation":"change_password_start","login":[1]}"#.to_vec(),
            br#"{"operation":"change_password_start","login":[1],"registration":[2],"password":"never"}"#.to_vec(),
            br#"{"operation":"change_password_start","login":[1],"registration":[2],"identity":{"account":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"epoch":1}}"#.to_vec(),
            finish.replace(r#","wrapped_master":[5]"#, "").into_bytes(),
            finish.replace(r#""proof":[3],"#, "").into_bytes(),
            finish.replace(r#""record":[4]"#, r#""record":[4],"recovery":[6]"#).into_bytes(),
        ] {
            assert!(crate::decode::<Request>(&bad).is_err(), "{}", String::from_utf8_lossy(&bad));
        }
    }

    #[test]
    fn deletion_and_export_have_the_designed_shapes() {
        const ATTEMPT: &str = "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]";
        assert!(matches!(
            crate::decode(br#"{"operation":"account_export"}"#).unwrap(),
            Request::AccountExport
        ));
        let Request::DeleteAccountStart { login } =
            crate::decode(br#"{"operation":"delete_account_start","login":[1]}"#).unwrap()
        else {
            panic!("a start");
        };
        assert_eq!(login, vec![1]);
        let finish =
            format!(r#"{{"operation":"delete_account_finish","attempt":{ATTEMPT},"proof":[2]}}"#);
        let Request::DeleteAccountFinish { proof, .. } = crate::decode(finish.as_bytes()).unwrap()
        else {
            panic!("a finish");
        };
        assert_eq!(proof, vec![2]);
        let challenge = Response::DeleteChallenge {
            attempt: Token::from_secret_bytes(zeroize::Zeroizing::new([0; 32])),
            login: vec![3],
            gateways: vec![crate::admin::OwnedGateway {
                id: [1; 16],
                origin: "https://gateway.example".into(),
                approved: true,
            }],
        };
        let text = String::from_utf8(crate::encode(&challenge).unwrap()).unwrap();
        assert_eq!(
            text,
            format!(
                r#"{{"result":"delete_challenge","attempt":{ATTEMPT},"login":[3],"gateways":[{{"id":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"origin":"https://gateway.example","approved":true}}]}}"#
            )
        );
        assert!(crate::decode::<Response>(text.as_bytes()).is_ok());
        // No password, identity or session rides along, and nothing is left out.
        for bad in [
            br#"{"operation":"delete_account_start"}"#.to_vec(),
            br#"{"operation":"delete_account_start","login":[1],"password":"never"}"#.to_vec(),
            br#"{"operation":"delete_account_start","login":[1],"account":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}"#.to_vec(),
            finish.replace(r#","proof":[2]"#, "").into_bytes(),
            finish.replace(r#""proof":[2]"#, r#""proof":[2],"login":[1]"#).into_bytes(),
        ] {
            assert!(crate::decode::<Request>(&bad).is_err(), "{}", String::from_utf8_lossy(&bad));
        }
    }

    #[test]
    fn wire_rejects_passwords_unknown_operations_and_unbounded_messages() {
        for bytes in [
            br#"{"operation":"discover","username":"synthetic","password":"never"}"#.as_slice(),
            br#"{"operation":"reset_everything"}"#,
            br#"{"operation":"logout"} trailing"#,
            br#"{"operation":"logout","operation":"read_document"}"#,
        ] {
            assert!(crate::decode::<Request>(bytes).is_err());
        }
        assert!(crate::decode::<Request>(&vec![b' '; crate::MAX_WIRE_BYTES + 1]).is_err());
    }
}
