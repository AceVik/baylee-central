//! A browser's sign-in at a gateway (`docs/web-accounts.md` §"Signing in at a
//! gateway from the browser"; migration 000072): the website's session approves
//! a code for one gateway, that gateway redeems it once with the page's
//! verifier, and the play session it gets is a `sid` at that gateway, for which
//! Central has no bearer.
//!
//! Only approved, enabled gateways take part, and every question about another
//! origin is refused alike. A code is kept as its digest and deleted by the
//! first redeem that names it, whatever that redeem finds. A play session's end
//! is a revocation of its `sid`, by the same trigger as every other one's; a new
//! password, a deleted account and a disabled gateway end it by triggers of the
//! migration, so no statement here has to remember them.
//!
//! **One order of locks**, so that two of these wait on each other and never in a
//! circle: the account, its sessions, the gateway, its approval, the revocation
//! streams by origin, then the codes and play sessions.
use super::{
    AccountStore, Error, GatewayGrant, Session, Token, any_origin, origins, statement,
    tokens::LIVE_TOKEN,
};
use central_api::{owner::PlaySession, terms::TermsVersion};
use sea_orm::{
    ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait,
    prelude::{TimeDateTimeWithTimeZone, Uuid},
};
use subtle::ConstantTimeEq;

/// Codes one account may have open at once.
pub const PLAY_CODES_PER_ACCOUNT: i64 = 3;
/// Codes open in all, whoever approved them.
pub const PLAY_CODES_IN_ALL: i64 = 1_000;

/// Whose play sessions a request is about: the origins the gateway answers for,
/// canonical first, and whether it is the official one, whose authority is the
/// bridge and whose registry row holds no credential.
#[derive(Clone, Copy)]
pub struct PlayAt<'a> {
    /// The gateway's origins; its revocation stream is the first one's.
    pub origins: &'a [String],
    /// The official gateway.
    pub official: bool,
}

/// A gateway a browser may be sent to, from the registry.
pub struct PlayTarget {
    /// Its origin as registered.
    pub origin: String,
    /// Its public name, untrusted display text.
    pub name: String,
    /// The session's account accepted its terms in force, or it has none.
    pub terms_accepted: bool,
    /// The version its last heartbeat named; none before its first, since what
    /// stands there until then was typed in when it was registered.
    pub version: Option<String>,
}

/// What a redeemed or refreshed play session gives its gateway.
pub struct PlayGrant {
    /// What the token says; `cap` is the end no refresh moves.
    pub grant: GatewayGrant,
    /// The origin the code was made for: the token's `aud`.
    pub audience: String,
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, column: &str) -> Result<T, Error> {
    row.try_get("", column).map_err(|_| Error::Unavailable)
}

/// An account that plays at a gateway: it can sign in, and its move from the
/// official gateway's old accounts is over, if it had one.
const PLAYS: &str = "a.credential IS NOT NULL AND (a.source = 'registered' OR a.legacy_closed)
    AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players ai WHERE ai.account_id = a.id)";

/// What a token says about its account `a`.
const CLAIMS: &str = "a.display_name, a.tag, a.legacy_id, a.legacy_deck_source";

/// The gateway at one of the origins `$n`, official as `$m` says, approved and
/// enabled by an administrator, and able to sign players in: the bridge always,
/// a registered one by its credential or a live token with `sso`.
fn playable(origins: u8, official: u8) -> String {
    format!(
        "g.origin = {} AND g.official = ${official} AND g.deleted_at IS NULL
         AND EXISTS (SELECT 1 FROM central_identity.gateway_approvals p
             WHERE p.gateway_id = g.id AND p.enabled)
         AND (g.official OR g.credential_digest IS NOT NULL
             OR EXISTS (SELECT 1 FROM central_identity.gateway_tokens t
                 WHERE t.gateway_id = g.id AND t.sso AND {LIVE_TOKEN}))",
        any_origin(origins)
    )
}

/// Whether the account `account` (an expression) accepted the terms in force of
/// the gateway at `$n`, or none are: the newest published under its canonical
/// origin `$m`, accepted under any of its origins.
fn gateway_terms_accepted(account: &str, origins: u8, canonical: u8) -> String {
    format!(
        "NOT EXISTS (SELECT 1 FROM (SELECT version, digest FROM central_identity.gateway_terms
                 WHERE audience = ${canonical} ORDER BY published_at DESC, version DESC LIMIT 1) t
             WHERE NOT EXISTS (SELECT 1 FROM central_identity.terms_acceptances y
                 WHERE y.account_id = {account} AND y.subject = {}
                 AND y.version = t.version AND y.digest = t.digest))",
        any_origin(origins)
    )
}

/// Central's terms in force as the account accepted them, or none in force.
async fn central_terms(
    tx: &DatabaseTransaction,
    account: Uuid,
    current: Option<&TermsVersion>,
) -> Result<(), Error> {
    let Some(current) = current else {
        return Ok(());
    };
    tx.query_one_raw(statement(
        "SELECT 1 AS accepted FROM central_identity.terms_acceptances
         WHERE account_id = $1 AND subject = 'central' AND version = $2 AND digest = $3",
        vec![
            account.into(),
            current.version.clone().into(),
            current.digest.to_vec().into(),
        ],
    ))
    .await
    .map_err(|_| Error::Unavailable)?
    .map(|_| ())
    .ok_or(Error::TermsRequired)
}

/// Lock the streams of the play sessions that `which` selects (over
/// `play_sessions p`), by origin: their ends then number their revocations in the
/// order every other end takes the streams.
async fn lock_streams(
    tx: &impl ConnectionTrait,
    which: &str,
    values: Vec<sea_orm::Value>,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        &format!(
            "SELECT 1 FROM central_identity.gateway_streams t
             WHERE t.origin IN (SELECT p.stream FROM central_identity.play_sessions p WHERE {which})
             ORDER BY t.origin FOR NO KEY UPDATE"
        ),
        values,
    ))
    .await
    .map(|_| ())
    .map_err(|_| Error::Unavailable)
}

/// End the play sessions that `which` selects, each a revocation at its gateway.
async fn end(
    tx: &impl ConnectionTrait,
    which: &str,
    values: &[sea_orm::Value],
) -> Result<u64, Error> {
    lock_streams(tx, which, values.to_vec()).await?;
    Ok(tx
        .execute_raw(statement(
            &format!("DELETE FROM central_identity.play_sessions p WHERE {which}"),
            values.to_vec(),
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected())
}

/// End the play sessions started from the website session stored under `digest`,
/// whose row the caller holds: a sign-out, or a refresh token used twice. Its
/// codes go with the row.
pub(super) async fn signed_out(tx: &impl ConnectionTrait, digest: &[u8]) -> Result<(), Error> {
    end(tx, "p.website_session = $1", &[digest.to_vec().into()])
        .await
        .map(|_| ())
}

/// End every play session of `account`, whose row the caller holds.
pub(super) async fn end_all(tx: &impl ConnectionTrait, account: Uuid) -> Result<u64, Error> {
    end(tx, "p.account_id = $1", &[account.into()]).await
}

/// The play sessions started from the website session `previous` of `account`,
/// before a sign-in in the same browser replaces it; [`carry`] hands them on.
pub(super) async fn started_from(
    tx: &impl ConnectionTrait,
    account: Uuid,
    previous: &Token,
) -> Result<Option<String>, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT pg_catalog.string_agg(pg_catalog.encode(sid, 'hex'), ' ') AS sids
             FROM central_identity.play_sessions WHERE account_id = $1 AND website_session = $2",
            vec![
                account.into(),
                Session::Browser(previous).digest().to_vec().into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Unavailable)?;
    get(&row, "sids")
}

/// Make `next` the website session whose sign-out ends the play sessions `sids`,
/// as [`started_from`] read them.
pub(super) async fn carry(
    tx: &impl ConnectionTrait,
    account: Uuid,
    sids: Option<String>,
    next: &[u8],
) -> Result<(), Error> {
    let Some(sids) = sids else {
        return Ok(());
    };
    tx.execute_raw(statement(
        "UPDATE central_identity.play_sessions SET website_session = $1
         WHERE account_id = $2 AND pg_catalog.encode(sid, 'hex')
             = ANY(pg_catalog.string_to_array($3::text, ' '))",
        vec![next.to_vec().into(), account.into(), sids.into()],
    ))
    .await
    .map(|_| ())
    .map_err(|_| Error::Unavailable)
}

/// Delete codes past their end and play sessions that ended (the operator's
/// daily sweep), in its transaction and last of all it does: the streams stay
/// locked until it commits. Returns how many play sessions went.
pub(super) async fn sweep(tx: &DatabaseTransaction) -> Result<u64, Error> {
    tx.execute_raw(statement(
        "DELETE FROM central_identity.play_codes WHERE expires_at <= pg_catalog.now()",
        vec![],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    end(tx, "p.expires_at <= pg_catalog.now()", &[]).await
}

/// A code as its first redeem deleted it.
struct Spent {
    live: bool,
    gateway: Uuid,
    audience: String,
    challenge: Vec<u8>,
    revision: i64,
    website: Vec<u8>,
    proven_at: TimeDateTimeWithTimeZone,
}

impl Spent {
    fn read(row: &QueryResult) -> Result<Self, Error> {
        Ok(Self {
            live: get(row, "live")?,
            gateway: get(row, "gateway_id")?,
            audience: get(row, "audience")?,
            challenge: get(row, "challenge")?,
            revision: get(row, "credential_revision")?,
            website: get(row, "session_digest")?,
            proven_at: get(row, "proven_at")?,
        })
    }
}

/// What a token says, from a row with [`CLAIMS`] and `cap`.
async fn grant(
    tx: &DatabaseTransaction,
    row: &QueryResult,
    at: PlayAt<'_>,
    account: Uuid,
    sid: [u8; 16],
    cap: i64,
) -> Result<GatewayGrant, Error> {
    let (display_name, tag) = super::profiles::columns(row)?;
    let legacy_id: Option<String> = get(row, "legacy_id")?;
    let source: Option<Vec<u8>> = get(row, "legacy_deck_source")?;
    Ok(GatewayGrant {
        ranked_match: None,
        ranked_generation: None,
        sid,
        account: account.into_bytes(),
        cap,
        display_name,
        tag,
        // Only the official gateway ever learns an old id.
        legacy_id: legacy_id.filter(|_| at.official),
        legacy_deck_source: source
            .filter(|_| at.official)
            .map(|digest| digest.try_into().map_err(|_| Error::Unavailable))
            .transpose()?,
        terms: super::streams::accepted_terms(tx, account, at.origins).await?,
    })
}

impl AccountStore {
    /// The gateway at `at` as the registry has it, for the live website session
    /// `browser`.
    ///
    /// # Errors
    /// `Rejected` alike for a session that is not live, an account that may not
    /// play yet and an origin that is not registered, approved and enabled or
    /// cannot sign players in; storage failure.
    pub async fn play_target(&self, browser: &Token, at: PlayAt<'_>) -> Result<PlayTarget, Error> {
        let canonical = at.origins.first().ok_or(Error::Rejected)?;
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT g.origin, g.name, {} AS terms_accepted,
                         CASE WHEN g.last_seen IS NOT NULL THEN g.version END AS version
                     FROM central_identity.sessions s JOIN central_identity.accounts a
                         ON a.id = s.account_id AND a.credential_revision = s.credential_revision
                     JOIN central_identity.gateways g ON {}
                     WHERE s.digest = $1 AND s.kind = 'browser'
                     AND s.expires_at > pg_catalog.clock_timestamp() AND {PLAYS}",
                    gateway_terms_accepted("a.id", 2, 4),
                    playable(2, 3)
                ),
                vec![
                    Session::Browser(browser).digest().to_vec().into(),
                    origins(at.origins)?,
                    at.official.into(),
                    canonical.clone().into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        Ok(PlayTarget {
            origin: get(&row, "origin")?,
            name: get(&row, "name")?,
            terms_accepted: get(&row, "terms_accepted")?,
            version: get(&row, "version")?,
        })
    }

    /// Store the digest of `code` for the website session `browser`'s account, the
    /// gateway at `at` and the page's `challenge`: 60 seconds, at most
    /// [`PLAY_CODES_PER_ACCOUNT`] open for it and [`PLAY_CODES_IN_ALL`] in all.
    /// `spelled` is the official gateway's origin the page was asked for, one of its
    /// compiled ones; a registered gateway has the one it is registered under. Returns
    /// the origin the code is for, from there and never from the request, and the
    /// code's end in Unix seconds.
    ///
    /// # Errors
    /// `Rejected` as [`Self::play_target`]; `TermsRequired` while the gateway's terms
    /// are open (Central's are the caller's to check); `Conflict` when the password
    /// sign-in leaves less than a minute of the 12 hours; `Busy` past the caps;
    /// storage failure.
    pub async fn approve_play(
        &self,
        browser: &Token,
        at: PlayAt<'_>,
        spelled: Option<&str>,
        challenge: &[u8; 32],
        code: &Token,
    ) -> Result<(String, i64), Error> {
        let canonical = at.origins.first().ok_or(Error::Rejected)?;
        let session = Session::Browser(browser).digest().to_vec();
        // On its own, so that it waits for a redeem while it holds nothing.
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.play_codes
                 WHERE expires_at <= pg_catalog.clock_timestamp()",
                vec![],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        // The account's row first: two approvals of one account count one after the
        // other, and a password change that ran meanwhile is seen below.
        let locked = tx
            .query_one_raw(statement(
                "SELECT a.id FROM central_identity.accounts a
                 WHERE a.id = (SELECT s.account_id FROM central_identity.sessions s
                     WHERE s.digest = $1 AND s.kind = 'browser') FOR UPDATE OF a",
                vec![session.clone().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let account: Uuid = get(&locked, "id")?;
        // The gateway's approval is read, not locked: the redeem asks for it again
        // under its lock, and a disabled gateway redeems nothing.
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT g.id AS gateway, g.origin, a.credential_revision,
                         COALESCE(s.proven_at, s.created_at) AS proven_at,
                         COALESCE(s.proven_at, s.created_at) + interval '12 hours'
                             > pg_catalog.clock_timestamp() + interval '1 minute' AS young,
                         {} AS terms_accepted,
                         (SELECT count(*) FROM central_identity.play_codes c WHERE c.account_id = a.id)
                             AS mine,
                         (SELECT count(*) FROM central_identity.play_codes) AS every
                     FROM central_identity.sessions s JOIN central_identity.accounts a
                         ON a.id = s.account_id AND a.credential_revision = s.credential_revision
                     JOIN central_identity.gateways g ON {}
                     WHERE s.digest = $1 AND s.kind = 'browser' AND a.id = $5
                     AND s.expires_at > pg_catalog.clock_timestamp() AND {PLAYS}
                     FOR SHARE OF s",
                    gateway_terms_accepted("a.id", 2, 4),
                    playable(2, 3)
                ),
                vec![
                    session.clone().into(),
                    origins(at.origins)?,
                    at.official.into(),
                    canonical.clone().into(),
                    account.into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        if !get::<bool>(&row, "terms_accepted")? {
            return Err(Error::TermsRequired);
        }
        if !get::<bool>(&row, "young")? {
            return Err(Error::Conflict);
        }
        if get::<i64>(&row, "mine")? >= PLAY_CODES_PER_ACCOUNT
            || get::<i64>(&row, "every")? >= PLAY_CODES_IN_ALL
        {
            return Err(Error::Busy);
        }
        let audience = match spelled {
            Some(spelled) => spelled.to_owned(),
            None => get(&row, "origin")?,
        };
        let stored = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.play_codes
                 (digest, account_id, session_digest, credential_revision, gateway_id, audience,
                  challenge, proven_at, created_at, expires_at)
                 SELECT $1, $2, $3, $4, $5, $6, $7, $8, t, t + interval '60 seconds'
                 FROM (SELECT pg_catalog.clock_timestamp() AS t) clock
                 RETURNING floor(extract(epoch FROM expires_at))::bigint AS expires_at",
                vec![
                    code.digest().to_vec().into(),
                    account.into(),
                    session.into(),
                    get::<i64>(&row, "credential_revision")?.into(),
                    get::<Uuid>(&row, "gateway")?.into(),
                    audience.clone().into(),
                    challenge.to_vec().into(),
                    get::<TimeDateTimeWithTimeZone>(&row, "proven_at")?.into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?;
        let expires_at = get(&stored, "expires_at")?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok((audience, expires_at))
    }

    /// The registered gateway whose credential `credential` is, approved and enabled by an
    /// administrator and allowed to sign players in with it: its origin, and the account
    /// that owns it. One read. The official gateway's authority is the bridge, which the
    /// caller compares itself.
    ///
    /// # Errors
    /// `Rejected` for every other token, a gateway's that waits for its approval among them;
    /// storage failure.
    pub async fn authenticate_play(&self, credential: &Token) -> Result<(String, [u8; 16]), Error> {
        // Two lookups by a unique digest, as `authenticate_gateway`; at most one answers.
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT g.origin, g.owner_id FROM central_identity.gateways g
                     JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
                     WHERE g.credential_digest = $1 AND NOT g.official AND g.deleted_at IS NULL
                     UNION ALL
                     SELECT g.origin, g.owner_id FROM central_identity.gateway_tokens t
                     JOIN central_identity.gateways g ON g.id = t.gateway_id
                     JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
                     WHERE t.digest = $1 AND t.sso AND {LIVE_TOKEN} AND NOT g.official
                     AND g.deleted_at IS NULL LIMIT 1"
                ),
                vec![credential.digest().to_vec().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        Ok((
            get(&row, "origin")?,
            get::<Uuid>(&row, "owner_id")?.into_bytes(),
        ))
    }

    /// Redeem `code` for the gateway at `at`, whose credential the caller checked. The
    /// code is deleted whatever this finds; only a storage failure leaves it. With the
    /// right gateway and `challenge` (the digest of the verifier presented, none when
    /// it was malformed) a play session begins under `fresh`, replacing the account's
    /// earlier one at this gateway. Its 12 hours count from the password sign-in on the
    /// website, never from now.
    ///
    /// # Errors
    /// `Rejected` for a code that is unknown, spent, past its end or another gateway's, a
    /// wrong verifier, a gateway no longer approved, or an account whose password
    /// changed; `TermsRequired` when `current`, Central's terms in force, is not
    /// accepted; storage failure.
    pub async fn redeem_play(
        &self,
        at: PlayAt<'_>,
        code: &Token,
        challenge: Option<&[u8; 32]>,
        current: Option<&TermsVersion>,
        fresh: [u8; 16],
    ) -> Result<PlayGrant, Error> {
        let digest = code.digest().to_vec();
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        // Whose it is and where, read without a lock: both never change, and the
        // parents are locked before the code, as every path that ends one does.
        let named = tx
            .query_one_raw(statement(
                "SELECT account_id, gateway_id FROM central_identity.play_codes WHERE digest = $1",
                vec![digest.clone().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let account: Uuid = get(&named, "account_id")?;
        for parent in [
            "SELECT 1 FROM central_identity.accounts WHERE id = $1 FOR UPDATE",
            // The one website session an account has; its digest may be rotating.
            "SELECT 1 FROM central_identity.sessions WHERE account_id = $1 AND kind = 'browser' FOR SHARE",
        ] {
            tx.execute_raw(statement(parent, vec![account.into()]))
                .await
                .map_err(|_| Error::Unavailable)?;
        }
        for parent in [
            "SELECT 1 FROM central_identity.gateways WHERE id = $1 FOR KEY SHARE",
            "SELECT 1 FROM central_identity.gateway_approvals WHERE gateway_id = $1 FOR SHARE",
        ] {
            tx.execute_raw(statement(
                parent,
                vec![get::<Uuid>(&named, "gateway_id")?.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        }
        let spent = tx
            .query_one_raw(statement(
                "DELETE FROM central_identity.play_codes WHERE digest = $1
                 RETURNING expires_at > pg_catalog.clock_timestamp() AS live, gateway_id, audience,
                     challenge, credential_revision, session_digest, proven_at",
                vec![digest.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let spent = Spent::read(&spent)?;
        let proven = challenge
            .is_some_and(|challenge| bool::from(spent.challenge.ct_eq(challenge.as_slice())));
        let begun = if spent.live && proven {
            // In a savepoint: a refusal undoes the session, never the code's deletion.
            let issue = tx.begin().await.map_err(|_| Error::Unavailable)?;
            match begin(&issue, at, account, spent, current, fresh).await {
                Ok(begun) => {
                    issue.commit().await.map_err(|_| Error::Unavailable)?;
                    Ok(begun)
                }
                Err(refused @ (Error::Rejected | Error::TermsRequired)) => {
                    issue.rollback().await.map_err(|_| Error::Unavailable)?;
                    Err(refused)
                }
                Err(error) => return Err(error),
            }
        } else {
            Err(Error::Rejected)
        };
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        begun
    }

    /// Renew the play session `sid` of the gateway at `at`: it lasts 30 minutes from now,
    /// never past its 12 hours, and what its token says is read again.
    ///
    /// # Errors
    /// `Rejected` alike for an unknown or ended session and one of another gateway;
    /// `TermsRequired` when Central's terms in force, `current`, are not accepted, which
    /// renews nothing; storage failure.
    pub async fn refresh_play(
        &self,
        at: PlayAt<'_>,
        sid: [u8; 16],
        current: Option<&TermsVersion>,
    ) -> Result<PlayGrant, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id, {CLAIMS}, p.audience,
                         floor(extract(epoch FROM p.proven_at + interval '12 hours'))::bigint AS cap
                     FROM central_identity.play_sessions p JOIN central_identity.accounts a
                         ON a.id = p.account_id AND a.credential_revision = p.credential_revision
                     JOIN central_identity.gateways g ON g.id = p.gateway_id AND {}
                     WHERE p.sid = $1 AND p.expires_at > pg_catalog.clock_timestamp() AND {PLAYS}
                     FOR UPDATE OF p",
                    playable(2, 3)
                ),
                vec![
                    sid.to_vec().into(),
                    origins(at.origins)?,
                    at.official.into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let account: Uuid = get(&row, "id")?;
        central_terms(&tx, account, current).await?;
        tx.execute_raw(statement(
            "UPDATE central_identity.play_sessions SET expires_at = LEAST(
                 pg_catalog.clock_timestamp() + interval '30 minutes', proven_at + interval '12 hours')
             WHERE sid = $1",
            vec![sid.to_vec().into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        let renewed = PlayGrant {
            grant: grant(&tx, &row, at, account, sid, get(&row, "cap")?).await?,
            audience: get(&row, "audience")?,
        };
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(renewed)
    }

    /// End the play session `sid` if it is one of the gateway at `at`. One that had
    /// ended, or never was, is answered alike by a single read: nothing is written or
    /// locked, since a gateway asks with a made-up `sid` to learn whether this Central
    /// serves browser sign-ins.
    ///
    /// # Errors
    /// `Rejected` for a gateway that is not approved and enabled; storage failure.
    pub async fn end_play(&self, at: PlayAt<'_>, sid: [u8; 16]) -> Result<(), Error> {
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT g.id, EXISTS (SELECT 1 FROM central_identity.play_sessions p
                         WHERE p.sid = $3 AND p.gateway_id = g.id) AS held
                     FROM central_identity.gateways g WHERE {}",
                    playable(1, 2)
                ),
                vec![
                    origins(at.origins)?,
                    at.official.into(),
                    sid.to_vec().into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        if !get::<bool>(&row, "held")? {
            return Ok(());
        }
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        end(
            &tx,
            "p.sid = $1 AND p.gateway_id = $2",
            &[sid.to_vec().into(), get::<Uuid>(&row, "id")?.into()],
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// The live play sessions of the account behind `session`, newest first,
    /// with the gateway each is at and never its `sid`.
    ///
    /// # Errors
    /// `Rejected` without a live session; storage failure.
    pub async fn owner_play_sessions(
        &self,
        session: Session<'_>,
    ) -> Result<Vec<PlaySession>, Error> {
        let (account, _) = super::tokens::owner(&self.db, session, false).await?;
        self.db
            .query_all_raw(statement(
                "SELECT p.id, p.audience, g.name, g.official,
                     floor(extract(epoch FROM p.created_at))::bigint AS started_at,
                     floor(extract(epoch FROM p.expires_at))::bigint AS expires_at,
                     floor(extract(epoch FROM p.proven_at + interval '12 hours'))::bigint AS ends_at
                 FROM central_identity.play_sessions p
                 JOIN central_identity.gateways g ON g.id = p.gateway_id
                 WHERE p.account_id = $1 AND p.expires_at > pg_catalog.clock_timestamp()
                 ORDER BY p.id DESC LIMIT 100",
                vec![account.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(|row| {
                Ok(PlaySession {
                    id: get::<Uuid>(row, "id")?.into_bytes(),
                    origin: get(row, "audience")?,
                    name: get(row, "name")?,
                    official: get(row, "official")?,
                    started_at: get(row, "started_at")?,
                    expires_at: get(row, "expires_at")?,
                    ends_at: get(row, "ends_at")?,
                })
            })
            .collect()
    }

    /// End the play session `id` of the account behind `session`;
    /// nothing when it is no live one of that account's.
    ///
    /// # Errors
    /// `Rejected` without a live session; storage failure.
    pub async fn end_owner_play(&self, session: Session<'_>, id: [u8; 16]) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let (account, _) = super::tokens::owner(&tx, session, true).await?;
        end(
            &tx,
            "p.id = $1 AND p.account_id = $2",
            &[Uuid::from_bytes(id).into(), account.into()],
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Unavailable)
    }
}

/// The play session a redeemed code gives: under the locks of
/// [`AccountStore::redeem_play`], for an account whose password is still the one the
/// website session proved, at the gateway the code was made for and no other.
async fn begin(
    tx: &DatabaseTransaction,
    at: PlayAt<'_>,
    account: Uuid,
    code: Spent,
    current: Option<&TermsVersion>,
    fresh: [u8; 16],
) -> Result<PlayGrant, Error> {
    let stream = at.origins.first().ok_or(Error::Rejected)?;
    let row = tx
        .query_one_raw(statement(
            &format!(
                "SELECT {CLAIMS} FROM central_identity.accounts a
                 JOIN central_identity.gateways g ON g.id = $2 AND {}
                 WHERE a.id = $1 AND a.credential_revision = $5 AND {PLAYS}",
                playable(3, 4)
            ),
            vec![
                account.into(),
                code.gateway.into(),
                origins(at.origins)?,
                at.official.into(),
                code.revision.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
    central_terms(tx, account, current).await?;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.gateway_streams(origin) VALUES ($1)
         ON CONFLICT (origin) DO NOTHING",
        vec![stream.clone().into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    end(
        tx,
        "p.account_id = $1 AND p.gateway_id = $2",
        &[account.into(), code.gateway.into()],
    )
    .await?;
    // At least a minute of the 12 hours must be left, or no session.
    let begun = tx
        .query_one_raw(statement(
            "INSERT INTO central_identity.play_sessions
             (sid, account_id, credential_revision, gateway_id, stream, audience, website_session,
              proven_at, created_at, expires_at)
             SELECT $1, $2, $3, $4, $5, $6, $7, p, t,
                    LEAST(t + interval '30 minutes', p + interval '12 hours')
             FROM (SELECT pg_catalog.clock_timestamp() AS t, $8::timestamptz AS p) clock
             WHERE p + interval '12 hours' > t + interval '1 minute'
             RETURNING floor(extract(epoch FROM proven_at + interval '12 hours'))::bigint AS cap",
            vec![
                fresh.to_vec().into(),
                account.into(),
                code.revision.into(),
                code.gateway.into(),
                stream.clone().into(),
                code.audience.clone().into(),
                code.website.into(),
                code.proven_at.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
    Ok(PlayGrant {
        grant: grant(tx, &row, at, account, fresh, get(&begun, "cap")?).await?,
        audience: code.audience,
    })
}
