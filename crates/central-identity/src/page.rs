//! Signing in from Baylee's own page (`docs/accounts/page-sign-in.md`): a client's
//! session and the sealed master key for the whole game in a browser, at the one
//! origin the operator configured.
//!
//! The page sends the browser to the website with its public key and a
//! challenge. After the password the website starts a code, seals the master
//! key to the page's key, approves with a proof under the key check, which is
//! verified here, and sends the browser back to the configured origin with the
//! code. The page redeems it once with its verifier. No request names an
//! address: where the browser goes and which page may ask is the
//! configuration's alone.
//!
//! With each page session goes a random half of what opens the master key the
//! page keeps in the browser. It is given at the redeem and to the live session
//! after a reload, and it ends with the session, so that nothing kept in a
//! browser opens after that.
//!
//! Until the operator names the origin, each of these requests is refused
//! before any budget, as by a Central that does not know it.
use super::{
    Error, IdentityService, Listener, Place, Presented, Request, Response, Surface, Token,
};
use central_api::{Endpoint, page::PageSocket, ranked, wire::GatewayPurpose};
use central_crypto::pairing::{self, SEALED_LEN};
use central_crypto::sealed::SealKey;
use central_crypto::vault::{KeyCheck, PageHalf};
use central_postgres::Session;
use std::time::Instant;
use zeroize::Zeroizing;

/// What a page session's half is sealed under in the database, bound to the
/// session's digest: a copy of the database alone gives nobody a half.
const HALF_PURPOSE: &[u8] = b"baylee-central/page-half/v1";

// A page's bearer is signed once, at the redeem. Longer page sessions than a
// Central token lives would need a new bearer with each renewal.
const _: () = assert!(
    central_api::page::TOTAL_HOURS as i64 * 3600 <= central_crypto::jwt::CENTRAL_TOKEN_SECONDS,
    "a page session may not outlive its signed bearer"
);

/// The requests of this feature, which only a Central with a configured page
/// serves.
pub(super) const fn page(request: &Request) -> bool {
    matches!(
        request,
        Request::PageServed {}
            | Request::PageStart { .. }
            | Request::PageApprove { .. }
            | Request::PageCancel { .. }
            | Request::PageRedeem { .. }
            | Request::PageHalf {}
            | Request::SocketTicket { .. }
            | Request::TowerSocket {}
    )
}

/// The requests the page's listener alone serves.
pub(super) const fn page_only(request: &Request) -> bool {
    matches!(
        request,
        Request::PageRedeem { .. } | Request::PageHalf {} | Request::SocketTicket { .. }
    )
}

/// The operations the page's listener serves: what a person does with the
/// installed client, and nothing else. No administration, whoever asks; no
/// request that takes a password or changes how the account is reached; no
/// gateway of one's own; nothing of the website's, of an AI runner's, of a move
/// from the old accounts, or of a gateway's. The match names every operation, so
/// a new one does not compile until it is decided here.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one line for each operation, so that none is left out"
)]
pub fn page_operation(request: &Request) -> bool {
    match request {
        Request::Ranked { request } => !matches!(request, ranked::Request::Ai { .. }),
        // Admission as a player. An administrator's is another purpose, and
        // the store refuses it to a page session as well.
        Request::GatewayToken { purpose, .. } => matches!(purpose, GatewayPurpose::Admit),
        Request::Owner { request } => request.from_the_page(),
        Request::Picture { request } => {
            !matches!(request, central_api::picture::PictureRequest::Reports)
        }
        // The page's own three.
        Request::PageRedeem { .. }
        | Request::PageHalf {}
        | Request::SocketTicket { .. }
        // The session, the terms.
        | Request::SessionStatus
        | Request::RenewSession
        | Request::Logout
        | Request::Terms
        | Request::GatewayTerms { .. }
        | Request::TermsStatus
        | Request::AcceptTerms { .. }
        // The account's settings, decks and profile.
        | Request::ReadDocument
        | Request::WriteDocument { .. }
        | Request::ConfirmRestore { .. }
        | Request::CreateObject
        | Request::ReadObject { .. }
        | Request::ListObjects { .. }
        | Request::WriteObject { .. }
        | Request::DeleteObject { .. }
        | Request::AccountSummary
        | Request::SetDisplayName { .. }
        | Request::OwnAwards {}
        | Request::OwnGames { .. }
        | Request::OwnDeckCovers {}
        | Request::PutDeckCovers { .. }
        // Friends, chats, presence, the assistant.
        | Request::Social { .. }
        | Request::SetPresence { .. }
        | Request::Presence
        | Request::ReportPresence { .. }
        | Request::Assistant { .. }
        // Where and what to play.
        | Request::GatewayDirectory { .. }
        | Request::RankedToken { .. }
        | Request::Challenges { .. }
        | Request::TowerProgress {}
        | Request::Advent { .. }
        // What anybody may read.
        | Request::PublicFigures { .. }
        | Request::PublicPopulation {}
        | Request::PublicFunding {}
        | Request::PublicProfile { .. }
        | Request::PlayerAwards { .. }
        | Request::PlayerGames { .. }
        | Request::PlayerSeasons { .. }
        | Request::PlayerDecks { .. }
        | Request::FriendInviteInfo { .. } => true,
        // Administration.
        Request::Admin { .. }
        | Request::ChatMedia { .. }
        | Request::Call { .. }
        | Request::AdminClient { .. }
        | Request::GatewayActToken { .. }
        | Request::GatewayOrderToken { .. }
        // A password, or another way into the account.
        | Request::Discover { .. }
        | Request::LoginStart { .. }
        | Request::LoginFinish { .. }
        | Request::ChangePasswordStart { .. }
        | Request::ChangePasswordFinish { .. }
        | Request::ResetMail { .. }
        | Request::ResetStart { .. }
        | Request::ResetFinish { .. }
        | Request::Email { .. }
        | Request::SetRecovery { .. }
        | Request::SendRecoveryBackupMail { .. }
        | Request::DeleteAccountStart { .. }
        | Request::DeleteAccountFinish { .. }
        | Request::RegisterChallenge
        | Request::RegisterChallengeFor { .. }
        | Request::RegisterInviteChallenge { .. }
        | Request::Register { .. } | Request::RegisterAbout { .. } | Request::AboutOffered {} | Request::Announcements {} | Request::ClientInfo { .. } | Request::AboutYou {} | Request::DownloadAbout {} | Request::SaveAbout { .. }
        | Request::EnrollmentStart { .. }
        | Request::EnrollmentFinish { .. }
        | Request::KeyCheckStatus
        | Request::SetKeyCheck { .. }
        // The website's.
        | Request::RefreshSession
        | Request::Notifications { .. }
        | Request::ProfileDetails
        | Request::SetProfileDetails { .. }
        | Request::ExportProfileDetails
        | Request::OwnBadges
        | Request::AccountExport
        | Request::TowerAwardExport { .. }
        | Request::PageServed {}
        | Request::PageStart { .. }
        | Request::PageApprove { .. }
        | Request::PageCancel { .. }
        | Request::PairStart
        | Request::PairStatus { .. }
        | Request::PairApprove { .. }
        | Request::PairCancel { .. }
        | Request::WebPlayServed {}
        | Request::WebPlayTarget { .. }
        | Request::WebPlayApprove { .. }
        // The installed client's.
        | Request::PairClaim { .. }
        | Request::PairPoll { .. }
        | Request::PairRedeem { .. }
        | Request::DeviceEnroll { .. }
        | Request::DeviceChallenge { .. }
        | Request::DeviceLogin { .. }
        | Request::RegisterGateway { .. }
        | Request::SetGatewayAdmins { .. }
        // the page asks for a ticket instead: no Tower bearer reaches it
        | Request::TowerToken {}
        | Request::AiRunnerSession { .. }
        | Request::LegacyLogin { .. }
        | Request::LegacyExport
        | Request::LegacySourcePage { .. }
        | Request::LegacyFinishArchive { .. }
        | Request::LegacyLink { .. }
        // A gateway's, a host's, the Tower's.
        | Request::TowerSocket {}
        | Request::TowerIdentity {}
        | Request::TowerAward { .. }
        | Request::ChallengeHost { .. }
        | Request::RankedHost { .. }
        | Request::RankedWatch(_)
        | Request::AdventHost { .. }
        | Request::LegacyInvalidate { .. }
        | Request::LegacyClose { .. }
        | Request::LegacyProfile { .. }
        | Request::LegacyReserve { .. }
        | Request::LegacyStatus { .. }
        | Request::GatewayHeartbeat { .. }
        | Request::GatewayPulse { .. }
        | Request::RegisterInvalidate { .. }
        | Request::GatewayRevocations { .. }
        | Request::PublishGatewayTerms { .. }
        | Request::GatewayStatus
        | Request::GatewayPlayers { .. }
        | Request::GatewayAdministrator { .. }
        | Request::WebPlayRedeem { .. }
        | Request::WebPlayRefresh { .. }
        | Request::WebPlayEnd { .. } => false,
    }
}

/// Exactly 32 bytes, or refused.
fn exact(bytes: &[u8]) -> Result<[u8; 32], Error> {
    bytes.try_into().map_err(|_| Error::Rejected)
}

impl IdentityService {
    /// Let Baylee's own page at `origin` sign in. Off without one. A deployed
    /// service takes only its deployment's compiled page
    /// (`central_api::Deployment::play`), so no configuration can hand a master
    /// key to another site; development takes a numeric-loopback origin.
    ///
    /// # Errors
    /// `Rejected` for any other origin.
    pub fn with_page(mut self, origin: Option<&str>) -> Result<Self, Error> {
        if let Some(origin) = origin {
            let known = if let Some(deployment) = self.endpoint.deployment() {
                origin == deployment.play()
            } else {
                Endpoint::development(origin)?.origin() == origin && origin != self.origin
            };
            if !known {
                return Err(Error::Rejected);
            }
        }
        self.page = origin.map(str::to_owned);
        Ok(self)
    }

    /// The page's origin, if there is one: the only `Origin` its listener
    /// answers.
    #[must_use]
    pub fn page_origin(&self) -> Option<&str> {
        self.page.as_deref()
    }

    /// Process a command from the page's listener, as [`Self::handle_from`]
    /// does one from the installed client's. The bearer is a page session's and
    /// finds no other; only [`page_operation`]s are served.
    ///
    /// # Errors
    /// Returns generic authorization, capacity, conflict or availability errors only.
    pub async fn handle_page(
        &self,
        request: Request,
        presented: Option<&Presented>,
        place: Option<Place>,
    ) -> Result<Response, Error> {
        if self.page.is_none() || !page_operation(&request) {
            return Err(Error::Rejected);
        }
        self.handle_on(
            request,
            presented,
            place,
            super::Seen::default(),
            Surface::Page,
        )
        .await
    }

    /// Admit a push socket of the page (`GET /v1/page/ws`) by its one-use
    /// ticket, from `place`. The ticket is spent whatever comes of it.
    ///
    /// # Errors
    /// `Rejected` for a ticket that opens nothing here, `TermsRequired`, `Busy`
    /// for a limit, `Unavailable` for the store.
    pub async fn listen_page(
        &self,
        ticket: &Token,
        place: Option<Place>,
    ) -> Result<Listener, Error> {
        if self.page.is_none() {
            return Err(Error::Rejected);
        }
        // Anybody can open a socket and send digits: looking a ticket up is
        // counted with the bearers nobody has vouched for.
        self.limits
            .lock()
            .map_err(|_| Error::Unavailable)?
            .unproven(place, Instant::now())?;
        let session = self
            .store
            .redeem_socket_ticket(ticket, PageSocket::Push, &self.origin)
            .await?;
        self.listen_ticketed(session).await
    }

    pub(super) async fn page_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let origin = self.page_origin().ok_or(Error::Rejected)?;
        match request {
            Request::PageServed {} => Ok(Response::PageServed {
                origin: origin.to_owned(),
            }),
            Request::PageStart {
                public_key,
                challenge,
            } => {
                let code = Token::generate()?;
                let expires_at = self
                    .store
                    .start_page_code(
                        bearer.ok_or(Error::Rejected)?,
                        origin,
                        &code,
                        &exact(&public_key)?,
                        &exact(&challenge)?,
                    )
                    .await?;
                Ok(Response::PageStarted { code, expires_at })
            }
            Request::PageApprove {
                code,
                sealed,
                proof,
                sign_out,
            } => {
                let browser = bearer.ok_or(Error::Rejected)?;
                self.approve_page(browser, origin, &code, &sealed, &proof, sign_out)
                    .await?;
                if sign_out {
                    self.live.ended(&Session::Browser(browser).digest());
                }
                Ok(Response::PageApproved {
                    return_to: format!("{origin}/"),
                })
            }
            Request::PageCancel { code } => {
                self.store
                    .cancel_page_code(bearer.ok_or(Error::Rejected)?, &code)
                    .await?;
                Ok(Response::Done)
            }
            Request::PageRedeem { code, verifier } => {
                self.redeem_page(origin, &code, &Zeroizing::new(verifier))
                    .await
            }
            Request::PageHalf {} => {
                let page = bearer.ok_or(Error::Rejected)?;
                let sealed = self.store.page_half(page).await?;
                let half = self
                    .half_key()?
                    .open(&sealed, &Session::Page(page).digest())
                    .map_err(|_| Error::Unavailable)?;
                Ok(Response::PageHalf {
                    half: half.to_vec(),
                })
            }
            Request::SocketTicket { socket } => {
                let opens = match socket {
                    PageSocket::Push => &self.origin,
                    PageSocket::Tower => self.tower_origin.as_ref().ok_or(Error::Unavailable)?,
                };
                let ticket = Token::generate()?;
                let expires_at = self
                    .store
                    .issue_socket_ticket(bearer.ok_or(Error::Rejected)?, socket, opens, &ticket)
                    .await?;
                Ok(Response::SocketTicket {
                    socket,
                    origin: opens.clone(),
                    ticket,
                    expires_at,
                })
            }
            Request::TowerSocket {} => self.tower_socket(bearer.ok_or(Error::Rejected)?).await,
            _ => Err(Error::Rejected),
        }
    }

    /// The website's approval, with the proof under the stored key check: a
    /// cookie alone cannot make it, and it covers this code, key, challenge and
    /// seal.
    async fn approve_page(
        &self,
        browser: &Token,
        origin: &str,
        code: &Token,
        sealed: &[u8],
        proof: &[u8],
        sign_out: bool,
    ) -> Result<(), Error> {
        let sealed: [u8; SEALED_LEN] = sealed.try_into().map_err(|_| Error::Rejected)?;
        let approval = self
            .store
            .page_code_for_approval(browser, origin, code)
            .await?;
        let check = KeyCheck::from_bytes(&approval.key_check).map_err(|_| Error::Unavailable)?;
        if !pairing::approval_ok(
            &check,
            &code.to_secret_bytes(),
            &approval.public_key,
            &approval.challenge,
            &sealed,
            proof,
        ) {
            return Err(Error::Rejected);
        }
        self.store
            .approve_page_code(browser, origin, code, &sealed, sign_out)
            .await
    }

    async fn redeem_page(
        &self,
        origin: &str,
        code: &Token,
        verifier: &[u8],
    ) -> Result<Response, Error> {
        // A verifier of another length proves nothing, and still spends the code.
        let challenge = <&[u8; 32]>::try_from(verifier)
            .ok()
            .map(pairing::challenge_of);
        let token = Token::generate()?;
        let half = PageHalf::generate().map_err(|_| Error::Unavailable)?;
        let kept = self
            .half_key()?
            .seal(half.as_bytes(), &Session::Page(&token).digest())
            .map_err(|_| Error::Unavailable)?;
        let redeemed = self
            .store
            .redeem_page_code(code, origin, challenge.as_ref(), &token, &kept)
            .await?;
        // Vouched for here, where its capability is at hand (`limits.rs`).
        self.issued(&token);
        // It replaced the account's page session.
        self.sessions_changed(&redeemed.identity.account);
        Ok(Response::PageSession {
            token: self.central_token(&token, redeemed.identity.account)?,
            identity: redeemed.identity,
            username: redeemed.username,
            display_name: redeemed.display_name,
            tag: redeemed.tag,
            sealed: redeemed.sealed,
            seal_until: redeemed.seal_until,
            expires_at: redeemed.expires_at,
            ends_at: redeemed.ends_at,
            half: half.as_bytes().to_vec(),
        })
    }

    fn half_key(&self) -> Result<SealKey, Error> {
        SealKey::derive(&self.keys, HALF_PURPOSE).map_err(|_| Error::Unavailable)
    }

    /// The Tower service's exchange of a page's ticket for a Tower token of the
    /// same session (`tower_access.rs`).
    async fn tower_socket(&self, ticket: &Token) -> Result<Response, Error> {
        let origin = self.tower_origin.as_deref().ok_or(Error::Unavailable)?;
        let token = Token::generate()?;
        self.store
            .redeem_tower_ticket(ticket, origin, &token)
            .await?;
        let identity = self
            .store
            .tower_identity(&token, origin, self.current())
            .await?;
        Ok(Response::TowerSocket { token, identity })
    }
}
