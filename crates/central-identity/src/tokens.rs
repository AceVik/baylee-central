//! Central's signed tokens: the keys, what a request presents, and what each token says.
//!
//! A Central token's `sid` is the session's random capability, of which the store keeps only
//! a digest, so the signing key alone forges no session. That capability alone must open
//! nothing either: [`credential_operation`] keeps the two kinds of bearer apart, so a
//! capability copied out of a token, presented bare, is refused like any other wrong bearer.
use super::{Error, IdentityService, Place, Request, Response, Token, verified};
use central_api::{
    SignedToken,
    wire::{GatewayAct, GatewayOrder, GatewayPurpose, OrderName},
};
use central_crypto::jwt::{
    self, Act, ActClaim, CENTRAL_TOKEN_SECONDS, CentralClaims, Expected, GATEWAY_ACT_SECONDS,
    GATEWAY_TOKEN_SECONDS, GatewayClaims, KeySet, Kind, OrderClaim, PublicKey, Purpose,
    REVOCATION_SECONDS, RevocationClaims, SigningKey, TermsClaim,
};
use central_postgres::{GatewayActGrant, GatewayGrant, Session};
use std::{
    fmt::Write as _,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

/// The key that signs, and every key the JWKS lists: that one, those still verifying what
/// they signed before a rotation, and the next one, listed before it signs.
pub struct TokenKeys {
    signing: SigningKey,
    published: KeySet,
    document: Vec<u8>,
}

impl TokenKeys {
    /// Sign with `signing` and list it beside `others`.
    ///
    /// # Errors
    /// Rejects more keys than a set holds and one key listed twice.
    pub fn new(signing: SigningKey, others: Vec<PublicKey>) -> Result<Self, Error> {
        let mut keys = vec![signing.public().clone()];
        keys.extend(others);
        let published = KeySet::new(keys).map_err(|_| Error::Rejected)?;
        let document = published.to_jwks().map_err(|_| Error::Rejected)?;
        Ok(Self {
            signing,
            published,
            document,
        })
    }

    /// The JWKS document, made once: serving it costs no signing and no parsing.
    #[must_use]
    pub fn jwks(&self) -> &[u8] {
        &self.document
    }
}

/// What a request's `Authorization` header turned out to be.
pub enum Presented {
    /// A gateway's credential or the bridge's: a bare random capability.
    Credential(Token),
    /// A verified Central token's capability.
    Session(Token),
}

impl Presented {
    /// The capability, for the digest lookups that follow.
    pub(super) const fn token(&self) -> &Token {
        match self {
            Self::Credential(token) | Self::Session(token) => token,
        }
    }
}

/// Whether an operation is a gateway's, under its credential or the bridge's, and never a
/// client's. Every other operation refuses a bare credential, and these refuse a signed
/// session. The match names every operation, so a new one does not compile until it is
/// decided here.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "one line for each operation, so that none is left out"
)]
pub const fn credential_operation(request: &Request) -> bool {
    match request {
        Request::TowerIdentity {}
        | Request::TowerAward { .. }
        | Request::ChallengeHost { .. }
        | Request::RankedHost { .. }
        | Request::RankedWatch(_)
        | Request::AdventHost { .. }
        | Request::GatewayHeartbeat { .. }
        | Request::GatewayPulse { .. }
        | Request::GatewayStatus
        | Request::GatewayPlayers { .. }
        | Request::GatewayAdministrator { .. }
        | Request::RegisterInvalidate { .. }
        | Request::GatewayRevocations { .. }
        | Request::PublishGatewayTerms { .. }
        // a code or a play session is the gateway's it was given to, never its player's
        | Request::WebPlayRedeem { .. }
        | Request::WebPlayRefresh { .. }
        | Request::WebPlayEnd { .. }
        // the Tower service shows the page's ticket, never the page's session
        | Request::TowerSocket {}
        | Request::LegacyReserve { .. }
        | Request::LegacyInvalidate { .. }
        | Request::LegacyClose { .. }
        | Request::LegacyProfile { .. }
        | Request::LegacyStatus { .. } => true,
        Request::TowerToken {}
        | Request::TowerProgress {}
        | Request::TowerAwardExport { .. }
        | Request::Challenges { .. }
        | Request::Advent { .. }
        | Request::Assistant { .. }
        | Request::Ranked { .. }
        | Request::Notifications { .. }
        | Request::ChatMedia { .. }
        | Request::Call { .. }
        | Request::Social { .. }
        | Request::SessionStatus
        | Request::RenewSession
        | Request::CreateObject
        | Request::ReadObject { .. }
        | Request::ListObjects { .. }
        | Request::WriteObject { .. }
        | Request::DeleteObject { .. }
        | Request::RegisterGateway { .. }
        | Request::GatewayDirectory { .. }
        | Request::PublicFigures { .. }
        | Request::PublicPopulation {}
        | Request::PublicFunding {}
        | Request::SetGatewayAdmins { .. }
        | Request::Discover { .. }
        | Request::LoginStart { .. }
        | Request::LoginFinish { .. }
        // the runner token travels in the body; a bearer of either kind is refused
        | Request::AiRunnerSession { .. }
        | Request::LegacyLogin { .. }
        | Request::LegacyExport
        | Request::LegacySourcePage { .. }
        | Request::LegacyFinishArchive { .. }
        | Request::LegacyLink { .. }
        | Request::RegisterChallenge
        | Request::RegisterChallengeFor { .. }
        | Request::RegisterInviteChallenge { .. }
        | Request::Register { .. } | Request::RegisterAbout { .. } | Request::AboutOffered {} | Request::Announcements {}
        | Request::EnrollmentStart { .. }
        | Request::EnrollmentFinish { .. }
        | Request::ReadDocument
        | Request::WriteDocument { .. }
        | Request::ConfirmRestore { .. }
        | Request::GatewayToken { .. }
        | Request::GatewayActToken { .. }
        | Request::GatewayOrderToken { .. }
        | Request::RankedToken { .. }
        | Request::Logout
        | Request::Terms
        | Request::GatewayTerms { .. }
        | Request::TermsStatus
        | Request::AcceptTerms { .. }
        | Request::AccountSummary
        | Request::SetRecovery { .. }
        | Request::SetDisplayName { .. }
        | Request::ChangePasswordStart { .. }
        | Request::ChangePasswordFinish { .. }
        | Request::ResetStart { .. }
        | Request::ResetFinish { .. }
        | Request::ResetMail { .. }
        | Request::Email { .. }
        | Request::Owner { .. }
        | Request::Picture { .. }
        | Request::Admin { .. }
        | Request::AdminClient { .. }
        | Request::RefreshSession
        | Request::ProfileDetails
        | Request::SetProfileDetails { .. }
        | Request::ExportProfileDetails
        | Request::OwnBadges
        | Request::OwnAwards {}
        | Request::OwnGames { .. } | Request::AboutYou {} | Request::DownloadAbout {} | Request::SaveAbout { .. } | Request::ClientInfo { .. }
        | Request::OwnDeckCovers {}
        | Request::PutDeckCovers { .. }
        | Request::PublicProfile { .. }
        | Request::PlayerAwards { .. }
        | Request::PlayerGames { .. }
        | Request::PlayerSeasons { .. }
        | Request::PlayerDecks { .. }
        | Request::FriendInviteInfo { .. }
        | Request::SendRecoveryBackupMail { .. }
        | Request::AccountExport
        | Request::DeleteAccountStart { .. }
        | Request::DeleteAccountFinish { .. }
        | Request::KeyCheckStatus
        | Request::SetKeyCheck { .. }
        | Request::SetPresence { .. }
        | Request::Presence
        | Request::ReportPresence { .. }
        | Request::PairStart
        | Request::PairStatus { .. }
        | Request::PairApprove { .. }
        | Request::PairCancel { .. }
        | Request::WebPlayServed {}
        | Request::WebPlayTarget { .. }
        | Request::WebPlayApprove { .. }
        | Request::PairClaim { .. }
        | Request::PairPoll { .. }
        | Request::PairRedeem { .. }
        | Request::PageServed {}
        | Request::PageStart { .. }
        | Request::PageApprove { .. }
        | Request::PageCancel { .. }
        | Request::PageRedeem { .. }
        | Request::DeviceEnroll { .. }
        | Request::DeviceChallenge { .. }
        | Request::DeviceLogin { .. }
        | Request::PageHalf {}
        | Request::SocketTicket { .. } => false,
    }
}

fn now() -> Result<i64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .ok_or(Error::Unavailable)
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// 16 bytes from the operating system, as a token's `jti` or a new `sid`.
pub(super) fn random_id() -> Result<[u8; 16], Error> {
    let token = Token::generate()?;
    let bytes = token.to_secret_bytes();
    let mut id = [0; 16];
    id.copy_from_slice(&bytes[..16]);
    Ok(id)
}

/// An account's UUID as a token's `sub` writes it.
fn subject(account: [u8; 16]) -> String {
    let text = hex(&account);
    format!(
        "{}-{}-{}-{}-{}",
        &text[..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..]
    )
}

fn signed(token: Zeroizing<String>) -> Result<SignedToken, Error> {
    SignedToken::new(token)
}

impl IdentityService {
    /// Read a request's `Authorization` value, sent from `place`. A signed value must be a
    /// Central token that verifies, or one this process issued or verified before and whose
    /// `exp` is still ahead (`verified.rs`); everything else about it, and whether it may do
    /// what it asks, comes later.
    ///
    /// # Errors
    /// Rejects any other spelling, a token longer than a Central token may be, a token that
    /// does not verify, and `Busy` past the budget of signature checks, all places' or
    /// `place`'s share of it, which keeps made-up tokens from costing more than other
    /// requests.
    pub fn present(&self, header: &str, place: Option<Place>) -> Result<Presented, Error> {
        let value = header.strip_prefix("Bearer ").ok_or(Error::Rejected)?;
        if !value.contains('.') {
            return Ok(Presented::Credential(Token::from_hex(value)?));
        }
        // Bounded before anything is computed of it: the digest below comes before every
        // budget.
        if value.len() > Kind::Central.max_bytes() {
            return Err(Error::Rejected);
        }
        let key = verified::key(value);
        let time = now()?;
        {
            let mut limits = self.limits.lock().map_err(|_| Error::Unavailable)?;
            let at = Instant::now();
            if let Some(capability) = limits.verified.find(&key, time, at) {
                return Ok(Presented::Session(capability));
            }
            limits.signature(place, at)?;
        }
        let claims: CentralClaims = jwt::verify(
            value,
            &self.tokens.published,
            Expected {
                issuer: &self.origin,
                audience: &self.origin,
                now: time,
            },
        )
        .map_err(|_| Error::Rejected)?;
        let capability = Token::from_hex(&claims.sid)?;
        // Remembered only while its session is vouched for: a token that verifies may be
        // one whose session was replaced or ended, which must cost a sign-in to enter, not
        // a check (`limits.rs` `may_remember`). A lock that cannot be had only costs the
        // token its next check.
        if let Ok(mut limits) = self.limits.lock() {
            let at = Instant::now();
            if limits.may_remember(&capability.digest(), place, at) {
                limits
                    .verified
                    .remember(key, &capability, claims.exp, time, at);
            }
        }
        Ok(Presented::Session(capability))
    }

    /// The bearer of a native session. It lasts to the session's cap, and the session's row
    /// decides whether it is live, so a renewal changes nothing here.
    pub(super) fn central_token(
        &self,
        capability: &Token,
        account: [u8; 16],
    ) -> Result<SignedToken, Error> {
        let time = now()?;
        let claims = CentralClaims {
            iss: self.origin.clone(),
            aud: self.origin.clone(),
            sub: subject(account),
            sid: capability.hex().to_string(),
            jti: hex(&random_id()?),
            iat: time,
            nbf: time,
            exp: time + CENTRAL_TOKEN_SECONDS,
        };
        let token = self
            .tokens
            .signing
            .sign(&claims)
            .map_err(|_| Error::Rejected)?;
        // Central signed it for a session it just issued and vouched for (`issued`): its
        // first request needs no check either.
        if let Ok(mut limits) = self.limits.lock() {
            limits.verified.remember(
                verified::key(&token),
                capability,
                claims.exp,
                time,
                Instant::now(),
            );
        }
        signed(token)
    }

    /// What every token for the gateway at `audience` says: whose it is, the session it
    /// names and its life, `seconds` and never past the session's cap.
    fn gateway_claims(
        &self,
        audience: &str,
        purpose: Purpose,
        account: [u8; 16],
        sid: [u8; 16],
        seconds: i64,
        cap: i64,
    ) -> Result<GatewayClaims, Error> {
        let time = now()?;
        let exp = (time + seconds).min(cap);
        if exp <= time {
            return Err(Error::Rejected);
        }
        Ok(GatewayClaims {
            iss: self.origin.clone(),
            aud: audience.to_owned(),
            sub: subject(account),
            sid: hex(&sid),
            jti: hex(&random_id()?),
            iat: time,
            nbf: time,
            exp,
            purpose,
            ranked_match: None,
            ranked_generation: None,
            name: None,
            tag: None,
            legacy_id: None,
            legacy_deck_source: None,
            terms: None,
            act: None,
            order: None,
        })
    }

    /// The signed token and its end in Unix seconds.
    fn signed_claims(&self, claims: &GatewayClaims) -> Result<(SignedToken, i64), Error> {
        let token = self
            .tokens
            .signing
            .sign(claims)
            .map_err(|_| Error::Rejected)?;
        Ok((signed(token)?, claims.exp))
    }

    /// A token for the gateway a client asked for, and its end in Unix seconds. `audience`
    /// is that origin as asked for.
    pub(super) fn signed_grant(
        &self,
        audience: &str,
        purpose: GatewayPurpose,
        grant: GatewayGrant,
    ) -> Result<(SignedToken, i64), Error> {
        let purpose = match purpose {
            GatewayPurpose::Admit => Purpose::Admit,
            GatewayPurpose::Admin => Purpose::Admin,
            GatewayPurpose::Ranked => Purpose::Ranked,
        };
        self.signed_claims(&GatewayClaims {
            ranked_match: grant.ranked_match,
            ranked_generation: grant.ranked_generation,
            name: grant.display_name,
            tag: grant.tag,
            legacy_id: grant.legacy_id,
            legacy_deck_source: grant.legacy_deck_source,
            terms: grant.terms.map(|terms| TermsClaim {
                version: terms.version,
                digest: hex(&terms.digest),
            }),
            ..self.gateway_claims(
                audience,
                purpose,
                grant.account,
                grant.sid,
                GATEWAY_TOKEN_SECONDS,
                grant.cap,
            )?
        })
    }

    /// A token for one act of an administrator on `game`, and its end in Unix seconds.
    fn signed_act(
        &self,
        audience: &str,
        act: GatewayAct,
        game: [u8; 16],
        grant: &GatewayActGrant,
    ) -> Result<(SignedToken, i64), Error> {
        let act = match act {
            GatewayAct::Close => Act::Close,
            GatewayAct::Watch => Act::Watch,
        };
        self.signed_claims(&GatewayClaims {
            ranked_match: grant.ranked_match,
            act: Some(ActClaim { act, game }),
            ..self.gateway_claims(
                audience,
                Purpose::AdminAct,
                grant.account,
                grant.sid,
                GATEWAY_ACT_SECONDS,
                grant.cap,
            )?
        })
    }

    /// A token for one order of an administrator, and its end in Unix seconds.
    fn signed_order(
        &self,
        audience: &str,
        order: OrderClaim,
        grant: &GatewayActGrant,
    ) -> Result<(SignedToken, i64), Error> {
        self.signed_claims(&GatewayClaims {
            ranked_match: grant.ranked_match,
            order: Some(order),
            ..self.gateway_claims(
                audience,
                Purpose::AdminOrder,
                grant.account,
                grant.sid,
                GATEWAY_ACT_SECONDS,
                grant.cap,
            )?
        })
    }

    /// Issue or refresh a client's token for one gateway.
    pub(super) async fn gateway_token(
        &self,
        gateway: &str,
        purpose: GatewayPurpose,
        fence: Option<central_api::ranked::replica::Fence>,
        session: Session<'_>,
    ) -> Result<Response, Error> {
        let official = self.is_official(gateway);
        let own = [gateway.to_owned()];
        let set: &[String] = if official { &self.official } else { &own };
        let grant = self
            .store
            .gateway_grant_scoped(session, set, !official, purpose, random_id()?, fence)
            .await?;
        if fence.is_some_and(|expected| {
            grant.ranked_match != Some(expected.match_id)
                || grant.ranked_generation.unwrap_or(0) != expected.generation
        }) {
            return Err(Error::Conflict);
        }
        let (token, expires_at) = self.signed_grant(gateway, purpose, grant)?;
        Ok(Response::GatewayToken { token, expires_at })
    }

    /// Issue a token for one act on one game at a gateway its asker administers. It names
    /// the session that administers there already and never stands for one.
    pub(super) async fn gateway_act_token(
        &self,
        gateway: &str,
        act: GatewayAct,
        game: [u8; 16],
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let session = bearer.ok_or(Error::Rejected)?;
        let official = self.is_official(gateway);
        let own = [gateway.to_owned()];
        let set: &[String] = if official { &self.official } else { &own };
        let grant = self
            .store
            .gateway_act_grant(session, set, !official, game)
            .await?;
        let (token, expires_at) = self.signed_act(gateway, act, game, &grant)?;
        Ok(Response::GatewayToken { token, expires_at })
    }

    /// Issue a token for one order at a gateway its asker administers, on the terms of
    /// [`Self::gateway_act_token`]. One that names nothing or is out of its bounds is
    /// refused before anything is granted.
    pub(super) async fn gateway_order_token(
        &self,
        gateway: &str,
        order: GatewayOrder,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let session = bearer.ok_or(Error::Rejected)?;
        // Before the grant, whose audit line says that it was signed.
        let claim = order_claim(order.clone())
            .filter(|claim| claim.well_formed() && order.readable())
            .ok_or(Error::Rejected)?;
        let official = self.is_official(gateway);
        let own = [gateway.to_owned()];
        let set: &[String] = if official { &self.official } else { &own };
        let Some(grant) = self
            .store
            .gateway_order_grant(session, set, !official, &order)
            .await?
        else {
            return Ok(Response::ProveAgain {});
        };
        let (token, expires_at) = self.signed_order(gateway, claim, &grant)?;
        Ok(Response::GatewayToken { token, expires_at })
    }

    /// A message telling the gateway at `origin` that the sessions numbered from `from` ended.
    /// Signed fresh for every send, so that its short life also suits a late catch-up.
    ///
    /// # Errors
    /// Rejects an empty or oversized page.
    pub fn revocation_message(
        &self,
        origin: &str,
        from: u64,
        sids: &[[u8; 16]],
    ) -> Result<SignedToken, Error> {
        let time = now()?;
        let count = u64::try_from(sids.len()).map_err(|_| Error::Rejected)?;
        let claims = RevocationClaims {
            iss: self.origin.clone(),
            aud: origin.to_owned(),
            jti: hex(&random_id()?),
            iat: time,
            nbf: time,
            exp: time + REVOCATION_SECONDS,
            from,
            seq: from
                .checked_add(count)
                .and_then(|end| end.checked_sub(1))
                .ok_or(Error::Rejected)?,
            sids: sids.iter().map(|sid| hex(sid)).collect(),
        };
        signed(
            self.tokens
                .signing
                .sign(&claims)
                .map_err(|_| Error::Rejected)?,
        )
    }

    /// The JWKS document, past a budget that keeps this public route bounded.
    ///
    /// # Errors
    /// `Busy` past the budget; a caller keeps the keys it holds and tries again.
    pub fn jwks(&self) -> Result<&[u8], Error> {
        self.limits
            .lock()
            .map_err(|_| Error::Unavailable)?
            .jwks(Instant::now())?;
        Ok(self.tokens.jwks())
    }
}

/// The claim an order becomes, one for one: the wire and the token are read by different
/// programs, so neither borrows the other's type. None for a name the token would not take.
fn order_claim(order: GatewayOrder) -> Option<OrderClaim> {
    let name = |name: OrderName| jwt::OrderName::new(name.as_str());
    Some(match order {
        GatewayOrder::Ban { account } => OrderClaim::Ban { account },
        GatewayOrder::LiftBan { account } => OrderClaim::LiftBan { account },
        GatewayOrder::BlockCard { card } => OrderClaim::BlockCard { card },
        GatewayOrder::LiftBlock { block } => OrderClaim::LiftBlock { block },
        GatewayOrder::Announce {} => OrderClaim::Announce {},
        GatewayOrder::EndAnnouncement { announcement } => {
            OrderClaim::EndAnnouncement { announcement }
        }
        GatewayOrder::Say { game } => OrderClaim::Say { game },
        GatewayOrder::Remove { game, account } => OrderClaim::Remove { game, account },
        GatewayOrder::BeginMaintenance {
            starts_in,
            minutes,
            end_games,
        } => OrderClaim::BeginMaintenance {
            starts_in,
            minutes,
            end_games,
        },
        GatewayOrder::EndMaintenance {} => OrderClaim::EndMaintenance {},
        GatewayOrder::SetLimit { limit, to } => OrderClaim::SetLimit {
            limit: name(limit)?,
            to,
        },
        GatewayOrder::SetSwitch { switch, to } => OrderClaim::SetSwitch {
            switch: name(switch)?,
            to: name(to)?,
        },
        GatewayOrder::SetThreshold { threshold, to } => OrderClaim::SetThreshold {
            threshold: name(threshold)?,
            to,
        },
        GatewayOrder::RaiseLog { part, minutes } => OrderClaim::RaiseLog {
            part: name(part)?,
            minutes,
        },
        GatewayOrder::Upkeep { task } => OrderClaim::Upkeep { task: name(task)? },
        GatewayOrder::SetProfile {
            host,
            profile,
            enabled,
        } => OrderClaim::SetProfile {
            host: name(host)?,
            profile: name(profile)?,
            enabled,
        },
        GatewayOrder::LookForUpdate {} => OrderClaim::LookForUpdate {},
        GatewayOrder::InstallUpdate { version } => OrderClaim::InstallUpdate {
            version: name(version)?,
        },
        GatewayOrder::AgreeToUpdate { version } => OrderClaim::AgreeToUpdate {
            version: name(version)?,
        },
        GatewayOrder::HoldUpdate { version } => OrderClaim::HoldUpdate {
            version: name(version)?,
        },
        GatewayOrder::GoBack { version } => OrderClaim::GoBack {
            version: name(version)?,
        },
        GatewayOrder::RestartPart { part } => OrderClaim::RestartPart { part: name(part)? },
        GatewayOrder::StartBackup {} => OrderClaim::StartBackup {},
        GatewayOrder::SignOutPlayer { account } => OrderClaim::SignOutPlayer { account },
        GatewayOrder::TellPlayer { account, text } => OrderClaim::TellPlayer { account, text },
        GatewayOrder::PlanMaintenance {
            begins_at,
            minutes,
            ends_games,
            text,
        } => OrderClaim::PlanMaintenance {
            begins_at,
            minutes,
            ends_games,
            text,
        },
        GatewayOrder::DropPlan { plan } => OrderClaim::DropPlan { plan },
        GatewayOrder::SetSignIn { mode } => OrderClaim::SetSignIn {
            mode: match mode {
                central_api::wire::SignInMode::Guests => central_crypto::jwt::SignInMode::Guests,
                central_api::wire::SignInMode::Central => central_crypto::jwt::SignInMode::Central,
                central_api::wire::SignInMode::Mixed => central_crypto::jwt::SignInMode::Mixed,
            },
        },
        GatewayOrder::DeletePlayer { account } => OrderClaim::DeletePlayer { account },
        GatewayOrder::StopGame { game } => OrderClaim::StopGame { game },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_crypto::jwt::SigningKey;

    /// The wire's order and the token's claim are written alike, so that each says the same
    /// to a reader of either.
    #[test]
    fn an_order_becomes_the_claim_of_the_same_words() {
        let id = [1; 16];
        let name = |text| OrderName::new(text).unwrap();
        for order in [
            GatewayOrder::Ban { account: id },
            GatewayOrder::LiftBan { account: id },
            GatewayOrder::BlockCard { card: 7 },
            GatewayOrder::LiftBlock { block: id },
            GatewayOrder::Announce {},
            GatewayOrder::EndAnnouncement { announcement: id },
            GatewayOrder::Say { game: id },
            GatewayOrder::Remove {
                game: id,
                account: id,
            },
            GatewayOrder::BeginMaintenance {
                starts_in: 10,
                minutes: 60,
                end_games: true,
            },
            GatewayOrder::EndMaintenance {},
            GatewayOrder::SetLimit {
                limit: name("tables"),
                to: 40,
            },
            GatewayOrder::SetSwitch {
                switch: name("updates"),
                to: name("tell"),
            },
            GatewayOrder::SetThreshold {
                threshold: name("disk"),
                to: 80,
            },
            GatewayOrder::RaiseLog {
                part: name("central"),
                minutes: 60,
            },
            GatewayOrder::Upkeep {
                task: name("analyse"),
            },
            GatewayOrder::SetProfile {
                host: name("host-1"),
                profile: name("a.model"),
                enabled: false,
            },
            GatewayOrder::LookForUpdate {},
            GatewayOrder::InstallUpdate {
                version: name("0.5.6-beta.o1"),
            },
            GatewayOrder::AgreeToUpdate {
                version: name("0.6.0"),
            },
            GatewayOrder::HoldUpdate {
                version: name("0.5.6"),
            },
            GatewayOrder::GoBack {
                version: name("0.5.5"),
            },
            GatewayOrder::RestartPart {
                part: name("agent"),
            },
            GatewayOrder::StartBackup {},
            GatewayOrder::SignOutPlayer { account: id },
            GatewayOrder::TellPlayer {
                account: id,
                text: "hello".into(),
            },
            GatewayOrder::PlanMaintenance {
                begins_at: 1_900_000_000,
                minutes: 20,
                ends_games: true,
                text: "update".into(),
            },
            GatewayOrder::DropPlan { plan: id },
            GatewayOrder::SetSignIn {
                mode: central_api::wire::SignInMode::Mixed,
            },
            GatewayOrder::DeletePlayer { account: id },
            GatewayOrder::StopGame { game: id },
        ] {
            let claim = order_claim(order.clone()).unwrap();
            assert_eq!(
                central_api::encode(&order).unwrap(),
                central_api::encode(&claim).unwrap()
            );
            assert_eq!(order.game(), claim.game());
        }
    }

    fn key(byte: u8) -> SigningKey {
        SigningKey::from_seed(&Zeroizing::new([byte; 32]))
    }

    #[test]
    fn a_key_set_lists_the_signing_key_and_the_others() {
        let keys = TokenKeys::new(key(1), vec![key(2).public().clone()]).unwrap();
        let read = KeySet::from_jwks(keys.jwks()).unwrap();
        assert_eq!(read.keys().len(), 2);
        assert!(read.find(key(1).public().kid()).is_some());
        assert!(read.find(key(2).public().kid()).is_some());
    }

    #[test]
    fn a_key_set_refuses_one_key_twice_and_too_many() {
        assert!(TokenKeys::new(key(1), vec![key(1).public().clone()]).is_err());
        let many = (2..=9).map(|byte| key(byte).public().clone()).collect();
        assert!(TokenKeys::new(key(1), many).is_err());
    }

    #[test]
    fn a_subject_is_a_hyphenated_lowercase_uuid() {
        let mut account = [0xab; 16];
        account[0] = 0x01;
        assert_eq!(subject(account), "01ababab-abab-abab-abab-abababababab");
    }

    #[test]
    fn only_a_gateways_operations_take_a_bare_credential() {
        assert!(credential_operation(&Request::GatewayRevocations {
            after: 0
        }));
        assert!(credential_operation(&Request::GatewayStatus));
        assert!(credential_operation(&Request::GatewayAdministrator {
            account: [1; 16]
        }));
        for request in [
            Request::WebPlayRedeem {
                code: Token::generate().unwrap(),
                verifier: vec![],
            },
            Request::WebPlayRefresh { sid: String::new() },
            Request::WebPlayEnd { sid: String::new() },
        ] {
            assert!(credential_operation(&request), "never a player's");
        }
        // A client's own requests: a capability copied out of a token opens none of them.
        for request in [
            Request::ReadDocument,
            Request::SessionStatus,
            Request::RenewSession,
            Request::Logout,
            Request::AccountExport,
            Request::WebPlayServed {},
            Request::WebPlayTarget {
                gateway: "https://gateway.invalid".into(),
            },
            Request::WebPlayApprove {
                gateway: "https://gateway.invalid".into(),
                challenge: vec![],
            },
            Request::GatewayToken {
                gateway: "https://gateway.invalid".into(),
                purpose: GatewayPurpose::Admit,
            },
            Request::GatewayActToken {
                gateway: "https://gateway.invalid".into(),
                act: central_api::wire::GatewayAct::Close,
                game: [0; 16],
            },
            Request::GatewayOrderToken {
                gateway: "https://gateway.invalid".into(),
                order: GatewayOrder::Announce {},
            },
            Request::AdminClient {
                request: central_api::admin::client::Ask::Overview {},
            },
            Request::FriendInviteInfo {
                code: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            },
            Request::RegisterInviteChallenge {
                signals: 0,
                invite_code: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            },
        ] {
            assert!(!credential_operation(&request));
        }
    }
}
