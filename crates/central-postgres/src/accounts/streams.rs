//! Sessions as gateways know them, and what each gateway must learn when one ends.
//!
//! A `sid` is issued here; the migration's trigger turns every end of one into a numbered
//! revocation, so no path that ends a session can forget. Nothing here signs: the identity
//! service does, and the sender takes the page it is given.
use super::ranked::replication::KEEPS_PLACE;
use super::{
    AccountStore, Error, NOT_DISABLED, Session, Token, any_origin, number, origins,
    proof::{BY_PASSWORD, PLAY_END, fresh},
    ranked::elsewhere,
    statement,
};
use central_api::{
    gateway::valid_invalidate_path,
    terms::TermsVersion,
    wire::{GatewayOrder, GatewayPurpose},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, TransactionTrait, prelude::Uuid};

/// Most `sid`s one session holds: each gateway and purpose is one.
pub const MAX_SIDS_PER_SESSION: i64 = 32;
/// Most numbers one revocation message covers.
pub const REVOCATION_PAGE: i64 = 256;
/// Most orders for the official gateway signed for one administrator in a minute, so that
/// the audit's lines of them stay bounded. The gateway takes fewer (`POST /manage/orders`).
pub const ORDERS_A_MINUTE: i64 = 30;
/// How many times a gateway is called for one page before catch-up is left to carry it.
pub const PUSH_ATTEMPTS: i16 = 5;

/// What a token for one gateway says about its account.
pub struct GatewayGrant {
    /// Match binding for a game-only credential.
    pub ranked_match: Option<[u8; 16]>,
    /// Leadership generation of a replicated match.
    pub ranked_generation: Option<u64>,
    /// The session as this gateway knows it.
    pub sid: [u8; 16],
    /// The match/host seat alias for ranked. Otherwise the account UUID.
    pub account: [u8; 16],
    /// The session's end that no renewal moves, in Unix seconds. No token outlives it.
    pub cap: i64,
    /// The account's display name, while it has one.
    pub display_name: Option<String>,
    /// The account's tag, while it has one.
    pub tag: Option<u32>,
    /// The official gateway's old id, for a closed move only.
    pub legacy_id: Option<String>,
    /// Verified source for an oversized closed move, only for its official gateway.
    pub legacy_deck_source: Option<[u8; 32]>,
    /// This gateway's terms the account accepted last.
    pub terms: Option<TermsVersion>,
}

/// What a token for one act of an administrator on one game says beyond the act.
pub struct GatewayActGrant {
    /// The session as this gateway knows it: the `sid` of its `admin` token.
    pub sid: [u8; 16],
    /// The administrator's account UUID.
    pub account: [u8; 16],
    /// The session's end that no renewal moves, in Unix seconds. No token outlives it.
    pub cap: i64,
    /// Central's match, when the game is a ranked match's at this gateway.
    pub ranked_match: Option<[u8; 16]>,
}

/// One gateway's position, and the next numbers after the one asked for.
pub struct RevocationPage {
    /// The first number of `sids`, when there are any.
    pub from: u64,
    /// The `sid`s, in order, one for each number from `from`.
    pub sids: Vec<[u8; 16]>,
    /// The gateway's last number.
    pub last: u64,
    /// The lowest number held, or `last + 1` when none is.
    pub floor: u64,
}

/// A page claimed for sending to one gateway.
pub struct GatewayPush {
    /// The gateway's canonical origin, which is the message's `aud`.
    pub origin: String,
    /// The path it registered.
    pub path: String,
    /// The first number of `sids`.
    pub from: u64,
    /// The `sid`s to name; none when the numbers aged out, which then need no call.
    pub sids: Vec<[u8; 16]>,
    /// The last number this push covers, for [`AccountStore::finish_gateway_push`].
    pub through: u64,
}

/// What became of a push.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GatewayPushResult {
    /// Taken.
    Delivered,
    /// Refused: asking again would change nothing, so catch-up carries it.
    Refused,
    /// Not answered, or asked to wait.
    Retry,
}

fn count(value: i64) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| Error::Unavailable)
}

fn sid_bytes(bytes: &[u8]) -> Result<[u8; 16], Error> {
    bytes.try_into().map_err(|_| Error::Unavailable)
}

/// Only the account's current, live reservation can mint a game-scoped token.
/// A person's is the match of its one assigned ticket; an AI player, which
/// holds no ticket and may sit in several matches, names it by the fence
/// (`docs/play/ai-matches.md` section 4) and must sit in it.
async fn assigned_match(
    tx: &DatabaseTransaction,
    account: Uuid,
    origin: &str,
    registered: bool,
    ai_seat: Option<Uuid>,
) -> Result<(Uuid, Option<i64>, [u8; 16]), Error> {
    let seated = if ai_seat.is_some() {
        "central_identity.ranked_matches m WHERE m.id=$4 AND $1 IN (m.account_a,m.account_b)"
    } else {
        "central_identity.ranked_tickets t JOIN central_identity.ranked_matches m ON m.id=t.match_id
         WHERE t.account_id=$1 AND t.state='assigned' AND t.account_id IN(m.account_a,m.account_b)
         AND $4::uuid IS NULL"
    };
    // A standby reassignment may change only the replica row. Acquire the same
    // parent lock as routing *before* taking the snapshot of roles and grants.
    tx.query_one_raw(statement(
        // This statement binds two values: the account and the named match.
        &format!(
            "SELECT m.id FROM {} FOR SHARE OF m",
            seated.replace("$4", "$2")
        ),
        vec![account.into(), ai_seat.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?
    .ok_or(Error::Rejected)?;
    let (from, seated) = if ai_seat.is_some() {
        (
            "central_identity.ranked_matches m",
            "m.id=$4 AND $1 IN (m.account_a,m.account_b)",
        )
    } else {
        (
            "central_identity.ranked_tickets t JOIN central_identity.ranked_matches m ON m.id=t.match_id",
            "t.account_id=$1 AND t.state='assigned' AND t.account_id IN (m.account_a,m.account_b) AND $4::uuid IS NULL",
        )
    };
    let row = tx
        .query_one_raw(statement(
            &format!("SELECT m.id,m.host_id,m.account_a,r.generation FROM {from}
         LEFT JOIN central_identity.ranked_replicas r ON r.match_id=m.id
         JOIN central_identity.gateways g ON g.id=m.host_id AND g.origin=m.origin
         JOIN central_identity.gateway_approvals p ON p.gateway_id=g.id
         JOIN central_identity.ranked_hosts h ON h.host_id=g.id
         WHERE {seated}
           AND g.origin=$2 AND g.official<>$3 AND p.enabled AND p.ranked_verified
           AND p.ranked_epoch=m.ranked_epoch AND h.ranked_epoch=m.ranked_epoch
           AND ((r.match_id IS NULL AND m.created_at>=h.continuity_since) OR
                (r.phase IN ('preparing','playing','paused') AND {KEEPS_PLACE}
                 AND r.primary_until>clock_timestamp() AND h.continuity_since<=r.primary_until-interval '45 seconds'))
           AND h.seen_at>clock_timestamp()-interval '5 minutes'
           AND m.state IN ('reserved','playing') AND m.lease_until>clock_timestamp()
         FOR SHARE OF m,p"),
            vec![account.into(), origin.into(), registered.into(), ai_seat.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
    let id: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
    let generation = row
        .try_get("", "generation")
        .map_err(|_| Error::Unavailable)?;
    let host: Uuid = row.try_get("", "host_id").map_err(|_| Error::Unavailable)?;
    let first: Uuid = row
        .try_get("", "account_a")
        .map_err(|_| Error::Unavailable)?;
    let aliases = super::ranked::privacy::aliases(tx, id, host).await?;
    Ok((id, generation, aliases[usize::from(first != account)]))
}

/// What a grant's purpose asks of the account.
struct Scope<'a> {
    account: Uuid,
    stream: &'a str,
    registered: bool,
    purpose: GatewayPurpose,
    fence: Option<central_api::ranked::replica::Fence>,
    ai_seat: bool,
    /// The account has no legacy move under way.
    unmoved: bool,
}

/// The ranked match, generation and seat alias a grant binds, or none for
/// another purpose. An AI player is admitted to its ranked seats only, each
/// named by its fence: no lobby, no gateway administration
/// (`docs/play/ai-players.md` section 1).
async fn ranked_scope(
    tx: &DatabaseTransaction,
    scope: &Scope<'_>,
) -> Result<(Option<Uuid>, Option<i64>, [u8; 16]), Error> {
    if scope.ai_seat && scope.purpose != GatewayPurpose::Ranked {
        return Err(Error::Rejected);
    }
    if scope.purpose != GatewayPurpose::Ranked {
        return Ok((None, None, scope.account.into_bytes()));
    }
    if !scope.unmoved {
        return Err(Error::Rejected);
    }
    let named = scope
        .fence
        .filter(|_| scope.ai_seat)
        .map(|f| Uuid::from_bytes(f.match_id));
    if scope.ai_seat && named.is_none() {
        return Err(Error::Rejected);
    }
    let (id, generation, alias) =
        assigned_match(tx, scope.account, scope.stream, scope.registered, named).await?;
    if !scope.fence.is_some_and(|f| {
        f.match_id == id.into_bytes()
            && i64::try_from(f.generation).ok() == Some(generation.unwrap_or(0))
    }) {
        return Err(Error::Conflict);
    }
    Ok((Some(id), generation, alias))
}

/// A ranked `sid`'s match and generation, and whether an AI seat holds it.
#[derive(Clone, Copy)]
struct RankedSid {
    matched: Option<Uuid>,
    generation: Option<i64>,
    ai_seat: bool,
}

/// The `sid` a session has at a gateway for a purpose already, if any.
async fn known_sid(
    tx: &DatabaseTransaction,
    digest: &[u8],
    stream: &str,
    purpose: GatewayPurpose,
    ranked: RankedSid,
) -> Result<Option<[u8; 16]>, Error> {
    tx.query_one_raw(statement(
        "SELECT sid FROM central_identity.gateway_sids
         WHERE session_digest = $1 AND stream = $2 AND purpose = $3
         AND ranked_match IS NOT DISTINCT FROM $4 AND ranked_generation IS NOT DISTINCT FROM $5",
        vec![
            digest.to_vec().into(),
            stream.into(),
            purpose.as_str().into(),
            ranked.matched.into(),
            ranked.generation.into(),
        ],
    ))
    .await
    .map_err(|_| Error::Unavailable)?
    .map(|row| {
        let sid: Vec<u8> = row.try_get("", "sid").map_err(|_| Error::Unavailable)?;
        sid_bytes(&sid)
    })
    .transpose()
}

/// Reuse the SID for a refresh. A new ranked game gets its own revocable session.
async fn held_sid(
    tx: &DatabaseTransaction,
    digest: &[u8],
    stream: &str,
    purpose: GatewayPurpose,
    ranked: RankedSid,
    fresh: [u8; 16],
) -> Result<[u8; 16], Error> {
    let RankedSid {
        matched: ranked_match,
        generation,
        ai_seat,
    } = ranked;
    if let Some(sid) = known_sid(tx, digest, stream, purpose, ranked).await? {
        return Ok(sid);
    }
    if ai_seat {
        // An AI session keeps a ranked SID for each live match
        // (docs/play/ai-matches.md section 4). Only those of matches that ended,
        // and an older generation of this one, go; each is revoked as usual.
        tx.execute_raw(statement(
            "DELETE FROM central_identity.gateway_sids k WHERE k.session_digest=$1
             AND k.purpose='ranked' AND (k.ranked_match=$2 OR NOT EXISTS (
               SELECT 1 FROM central_identity.ranked_matches m WHERE m.id=k.ranked_match
               AND m.state IN ('reserved','playing') AND m.lease_until>clock_timestamp()))",
            vec![digest.to_vec().into(), ranked_match.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
    } else if ranked_match.is_some() {
        // The session is locked. Removing its previous ranked SID also publishes the normal
        // revocation to the previous host, which can be on a different gateway.
        tx.execute_raw(statement(
            "DELETE FROM central_identity.gateway_sids WHERE session_digest=$1 AND purpose='ranked'",
            vec![digest.to_vec().into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
    }
    tx.execute_raw(statement(
        "INSERT INTO central_identity.gateway_streams(origin) VALUES ($1)
         ON CONFLICT (origin) DO NOTHING",
        vec![stream.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    let inserted = tx
        .execute_raw(statement(
            "INSERT INTO central_identity.gateway_sids(sid, session_digest, stream, purpose, ranked_match, ranked_generation, ai_seat)
             SELECT $1, $2, $3, $4, $6, $7, $8 WHERE (SELECT count(*) FROM central_identity.gateway_sids
                 WHERE session_digest = $2) < $5",
            vec![
                fresh.to_vec().into(),
                digest.to_vec().into(),
                stream.into(),
                purpose.as_str().into(),
                MAX_SIDS_PER_SESSION.into(),
                ranked_match.into(),
                generation.into(),
                ai_seat.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
    if inserted.rows_affected() != 1 {
        return Err(Error::Busy);
    }
    Ok(fresh)
}

pub(super) async fn accepted_terms<S: AsRef<str> + Sync>(
    tx: &DatabaseTransaction,
    account: Uuid,
    set: &[S],
) -> Result<Option<TermsVersion>, Error> {
    let accepted = tx.query_one_raw(statement(
        &format!("SELECT version,digest FROM central_identity.terms_acceptances
                  WHERE account_id=$1 AND subject={} ORDER BY accepted_at DESC,version DESC LIMIT 1",any_origin(2)),
        vec![account.into(),origins(set)?],
    )).await.map_err(|_|Error::Unavailable)?;
    accepted
        .map(|row| {
            let digest: Vec<u8> = row.try_get("", "digest").map_err(|_| Error::Unavailable)?;
            Ok(TermsVersion {
                version: row.try_get("", "version").map_err(|_| Error::Unavailable)?,
                digest: digest.try_into().map_err(|_| Error::Unavailable)?,
            })
        })
        .transpose()
}

/// Lock a live session before its children, as ending the session does, so
/// nothing can record a token for a session concurrently being ended.
///
/// A player's sessions alone ask for one, and only the installed client's for
/// an administrator's: a page session is refused here too, whatever its list of
/// operations says (`docs/accounts/page-sign-in.md`).
async fn issuing_session(
    tx: &DatabaseTransaction,
    session: Session<'_>,
    purpose: GatewayPurpose,
) -> Result<sea_orm::QueryResult, Error> {
    match session {
        Session::Native(_) => {}
        Session::Page(_) if purpose != GatewayPurpose::Admin => {}
        Session::Page(_) | Session::PageOf(_) | Session::Browser(_) => {
            return Err(Error::Rejected);
        }
    }
    tx.query_one_raw(statement(
        &format!("SELECT a.id,a.display_name,a.tag,a.legacy_id,a.legacy_closed,a.legacy_deck_source,
            floor(extract(epoch FROM {PLAY_END}))::bigint AS cap,
            {} AS fresh
         FROM central_identity.sessions s JOIN central_identity.accounts a
           ON a.id=s.account_id AND a.credential_revision=s.credential_revision
         WHERE s.digest=$1 AND s.kind=$2 AND s.expires_at>pg_catalog.clock_timestamp() AND a.restored
         AND (NOT $3 OR {BY_PASSWORD})
         FOR UPDATE OF s", fresh(30)),vec![session.digest().to_vec().into(),session.kind().into(),(purpose == GatewayPurpose::Admin).into()]
    )).await.map_err(|_|Error::Unavailable)?.ok_or(Error::Rejected)
}

/// Whether `account` is one of Central's administrators now.
///
/// Asked after the session's row is locked ([`issuing_session`]). Taking the
/// role away locks the same rows first (`administrator_sids_end`), so it
/// either waits for this grant and ends the `sid` it made, or was before it
/// and is seen here.
pub(super) async fn holds_admin(tx: &impl ConnectionTrait, account: Uuid) -> Result<bool, Error> {
    Ok(tx
        .query_one_raw(statement(
            "SELECT 1 AS held FROM central_identity.account_roles
             WHERE account_id = $1 AND role = 'admin'",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .is_some())
}

/// Refuses an administrator's token while `account` plays a ranked match. The
/// tokens from before it ended when it was reserved ([`HeldAdministration`]).
///
/// A host sees a ranked player under a name made for that match, so it cannot
/// tell that the administrator who asks to follow or to end the match is one
/// of its two players. Central can.
async fn not_while_ranked(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    let playing = tx
        .query_one_raw(statement(
            "SELECT 1 AS playing FROM central_identity.ranked_matches m
             WHERE $1 IN (m.account_a, m.account_b) AND m.state IN ('reserved','playing')
             AND m.lease_until > pg_catalog.clock_timestamp() LIMIT 1",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .is_some();
    if playing {
        Err(Error::Conflict)
    } else {
        Ok(())
    }
}

/// Refuses a purpose to an account that may not have it at this gateway, for
/// every purpose but `ranked`, which its match decides ([`ranked_scope`]).
async fn admitted(tx: &DatabaseTransaction, scope: &Scope<'_>) -> Result<(), Error> {
    if scope.purpose == GatewayPurpose::Admin {
        not_while_ranked(tx, scope.account).await?;
    }
    if scope.registered {
        tx.query_one_raw(statement(
            &format!(
                "SELECT g.id FROM central_identity.gateways g
                 WHERE g.origin = $1 AND NOT g.official AND {NOT_DISABLED}
                 AND ($2 = 'admit' OR EXISTS(SELECT 1 FROM central_identity.gateway_admins m
                     WHERE m.gateway_id = g.id AND m.account_id = $3))"
            ),
            vec![
                scope.stream.into(),
                scope.purpose.as_str().into(),
                scope.account.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
        return Ok(());
    }
    // Admission needs a closed move, for an administrator too. The official
    // gateway keeps no list of its own: Central's administrators administer it.
    if !scope.unmoved
        || (scope.purpose == GatewayPurpose::Admin && !holds_admin(tx, scope.account).await?)
    {
        return Err(Error::Rejected);
    }
    Ok(())
}

/// Who asks for a token of one purpose at one gateway, once everything that
/// purpose asks of them holds. The session's row stays locked until the
/// transaction ends.
struct Asker {
    row: sea_orm::QueryResult,
    account: Uuid,
    legacy_id: Option<String>,
    ranked: RankedSid,
    /// The match/host seat alias for ranked, the account UUID otherwise.
    subject: [u8; 16],
}

async fn asker(
    tx: &DatabaseTransaction,
    session: Session<'_>,
    stream: &str,
    registered: bool,
    purpose: GatewayPurpose,
    fence: Option<central_api::ranked::replica::Fence>,
) -> Result<Asker, Error> {
    let row = issuing_session(tx, session, purpose).await?;
    let account: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
    if purpose == GatewayPurpose::Ranked && elsewhere::held(tx, account, session).await? {
        return Err(Error::Conflict);
    }
    let legacy_id: Option<String> = row
        .try_get("", "legacy_id")
        .map_err(|_| Error::Unavailable)?;
    let closed: bool = row
        .try_get("", "legacy_closed")
        .map_err(|_| Error::Unavailable)?;
    let ai_seat = super::ai::flagged(tx, account).await?;
    let scope = Scope {
        account,
        stream,
        registered,
        purpose,
        fence,
        ai_seat,
        unmoved: legacy_id.is_none() || closed,
    };
    let (matched, generation, subject) = ranked_scope(tx, &scope).await?;
    if matched.is_none() {
        admitted(tx, &scope).await?;
    }
    Ok(Asker {
        row,
        account,
        legacy_id,
        ranked: RankedSid {
            matched,
            generation,
            ai_seat,
        },
        subject,
    })
}

/// Write to the audit that `order` of `actor` for the official gateway is signed. One that
/// changes nothing has no line.
async fn order_signed<S: AsRef<str>>(
    tx: &DatabaseTransaction,
    actor: Uuid,
    set: &[S],
    order: &GatewayOrder,
) -> Result<(), Error> {
    let Some(detail) = order.audited().map_err(|_| Error::Rejected)? else {
        return Ok(());
    };
    let own = any_origin(4);
    // The session's row is locked, so one session's orders are counted one after another.
    let written = tx
        .execute_raw(statement(
            &format!(
                "INSERT INTO central_identity.audit_events
                     (actor_kind, actor_account, action, gateway_id, detail)
                 SELECT 'admin', $1, $2, (SELECT g.id FROM central_identity.gateways g
                         WHERE g.official AND g.deleted_at IS NULL AND g.origin = {own}), $3::jsonb
                 WHERE (SELECT count(*) FROM central_identity.audit_events e
                     WHERE e.at > pg_catalog.clock_timestamp() - interval '1 minute'
                     AND e.actor_account = $1 AND e.action = $2) < $5"
            ),
            vec![
                actor.into(),
                super::Action::OrderSigned.as_str().into(),
                detail.into(),
                origins(set)?,
                ORDERS_A_MINUTE.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected();
    if written == 1 {
        Ok(())
    } else {
        Err(Error::Busy)
    }
}

/// The ranked match `game` is at this gateway, or none when it is no ranked
/// match's.
///
/// A match's own players are refused with `Conflict`, whatever its state and
/// its lease: what they may do to it is a player's. The match is looked for by
/// the game alone, so that this holds wherever it is played. A match whose host
/// is another gateway, a mirrored one at its standby too, is refused to
/// everybody and answered alike: the gateway asked for does not run it. A game
/// that Central has not been told of is found by nobody, and the gateway, which
/// knows its own ranked games, refuses a token for one that names no match.
///
/// While the asker sits in a match whose game has no id yet, no game can be told
/// apart from theirs, so they are refused for every one, whatever the lease.
///
/// Nothing is locked: the two players never change, and a host that changes
/// afterwards has a minute at most to be named a match it ran.
async fn administered_match<S: AsRef<str> + Sync>(
    tx: &DatabaseTransaction,
    account: Uuid,
    set: &[S],
    registered: bool,
    game: Uuid,
) -> Result<Option<Uuid>, Error> {
    if tx
        .query_one_raw(statement(
            "SELECT 1 AS unnamed FROM central_identity.ranked_matches m
             WHERE $1 IN (m.account_a, m.account_b) AND m.state IN ('reserved','playing')
             AND m.game_id IS NULL LIMIT 1",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .is_some()
    {
        return Err(Error::Conflict);
    }
    let own = any_origin(3);
    let Some(row) = tx
        .query_one_raw(statement(
            &format!(
                "SELECT m.id, $2 IN (m.account_a, m.account_b) AS seated,
                     m.origin = {own} AND EXISTS(SELECT 1 FROM central_identity.gateways g
                         WHERE g.id = m.host_id AND g.origin = {own}
                         AND g.official <> $4 AND g.deleted_at IS NULL) AS here
                 FROM central_identity.ranked_matches m WHERE m.game_id = $1"
            ),
            vec![
                game.into(),
                account.into(),
                origins(set)?,
                registered.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
    else {
        return Ok(None);
    };
    let flag = |name| {
        row.try_get::<bool>("", name)
            .map_err(|_| Error::Unavailable)
    };
    if flag("seated")? || !flag("here")? {
        return Err(Error::Conflict);
    }
    row.try_get("", "id")
        .map(Some)
        .map_err(|_| Error::Unavailable)
}

/// End every `sid` that says `account` administers a gateway without being on
/// that gateway's own list, which leaves the official gateway's, in the
/// transaction that takes Central's role away.
///
/// The account's sessions are locked first, as a grant locks its own, so none
/// is made in between. The accounts are locked before their sessions by both.
pub(super) async fn administrator_sids_end(
    tx: &DatabaseTransaction,
    account: Uuid,
) -> Result<(), Error> {
    tx.query_all_raw(statement(
        "SELECT 1 AS locked FROM central_identity.sessions WHERE account_id = $1
         ORDER BY digest FOR UPDATE",
        vec![account.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    tx.execute_raw(statement(
        "DELETE FROM central_identity.gateway_sids i USING central_identity.sessions s
         WHERE s.digest = i.session_digest AND s.account_id = $1 AND i.purpose = 'admin'
         AND NOT EXISTS (SELECT 1 FROM central_identity.gateway_admins m
             JOIN central_identity.gateways g ON g.id = m.gateway_id
             WHERE g.origin = i.stream AND NOT g.official AND m.account_id = $1)",
        vec![account.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// Lock the sessions of everybody who leaves `gateway`'s list of administrators,
/// before the list changes, as [`administrator_sids_end`] locks an account's. A
/// grant locks its session first and reads the list after that: it either ends
/// before this and its `sid` is seen, or waits and finds the new list.
///
/// The caller holds the gateway's row, so the list is not changed by anybody else.
/// Every account of the old and the new list is locked before the sessions, as
/// accounts are everywhere, for the rows that name them. The caller's own session
/// is `calling` and is left out: they share it already, which a grant waits for too.
pub(super) async fn hold_leaving(
    tx: &DatabaseTransaction,
    gateway: Uuid,
    listed: Vec<Uuid>,
    calling: &Token,
) -> Result<(), Error> {
    tx.query_all_raw(statement(
        "SELECT a.id FROM central_identity.accounts a WHERE a.id = ANY($2) OR a.id IN (
             SELECT m.account_id FROM central_identity.gateway_admins m WHERE m.gateway_id = $1)
         ORDER BY a.id FOR KEY SHARE OF a",
        vec![gateway.into(), listed.clone().into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    tx.query_all_raw(statement(
        "SELECT s.digest FROM central_identity.sessions s WHERE s.account_id IN (
             SELECT m.account_id FROM central_identity.gateway_admins m WHERE m.gateway_id = $1)
         AND NOT s.account_id = ANY($2) AND s.digest <> $3
         ORDER BY s.digest FOR UPDATE OF s",
        vec![
            gateway.into(),
            listed.into(),
            calling.digest().to_vec().into(),
        ],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// The people about to be seated in a ranked match, and that every `admin` `sid`
/// of theirs is locked until the transaction ends. [`Self::end`] ends them once
/// the match is made; dropped, nothing has changed.
pub(super) struct HeldAdministration {
    people: [Uuid; 2],
    any: bool,
}

impl HeldAdministration {
    /// Lock what `people` administer, for a match about to be reserved for them:
    /// one person twice when the other seat is an AI's, which administers nothing.
    ///
    /// Called with their tickets locked and before anything else the match needs, so
    /// that nothing waits here while it holds a host or the AIs' settings. The order is
    /// the accounts, their native sessions, the `sid`s, then the gateways' streams by
    /// origin. The key share on a session is what a grant waits for, and everything
    /// that ends a session or takes a right away: a grant either ends before this and
    /// its `sid` is found, or waits and finds the match. A session in use, which its
    /// other requests share, is not waited for.
    pub(super) async fn hold(tx: &DatabaseTransaction, people: [Uuid; 2]) -> Result<Self, Error> {
        let both = || vec![people[0].into(), people[1].into()];
        for lock in [
            "SELECT id FROM central_identity.accounts WHERE id IN ($1, $2)
             ORDER BY id FOR KEY SHARE",
            "SELECT digest FROM central_identity.sessions WHERE account_id IN ($1, $2)
             AND kind = 'native' ORDER BY digest FOR KEY SHARE",
        ] {
            tx.query_all_raw(statement(lock, both()))
                .await
                .map_err(|_| Error::Unavailable)?;
        }
        let held = tx
            .query_all_raw(statement(
                "SELECT i.sid FROM central_identity.gateway_sids i
                 JOIN central_identity.sessions s ON s.digest = i.session_digest
                 WHERE s.account_id IN ($1, $2) AND i.purpose = 'admin'
                 ORDER BY i.stream, i.sid FOR UPDATE OF i",
                both(),
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let any = !held.is_empty();
        if any {
            tx.query_all_raw(statement(
                "SELECT t.origin FROM central_identity.gateway_streams t WHERE t.origin IN (
                     SELECT i.stream FROM central_identity.gateway_sids i
                     JOIN central_identity.sessions s ON s.digest = i.session_digest
                     WHERE s.account_id IN ($1, $2) AND i.purpose = 'admin')
                 ORDER BY t.origin FOR NO KEY UPDATE OF t",
                both(),
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        }
        Ok(Self { people, any })
    }

    /// The match is made: end every `admin` `sid` of its people at every gateway, each
    /// told to its gateway like any other end.
    pub(super) async fn end(self, tx: &DatabaseTransaction) -> Result<(), Error> {
        if !self.any {
            return Ok(());
        }
        tx.execute_raw(statement(
            "DELETE FROM central_identity.gateway_sids i USING central_identity.sessions s
             WHERE s.digest = i.session_digest AND s.account_id IN ($1, $2)
             AND i.purpose = 'admin'",
            vec![self.people[0].into(), self.people[1].into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        Ok(())
    }
}

/// Bind the online presentation to the same absolute expiry given to the signer.
async fn presentation_deadline(
    tx: &DatabaseTransaction,
    sid: [u8; 16],
    cap: i64,
) -> Result<i64, Error> {
    let deadline = tx
        .query_one_raw(statement(
            "UPDATE central_identity.gateway_sids SET ranked_proof_until=
         pg_catalog.to_timestamp(least($2::bigint,
            floor(extract(epoch FROM clock_timestamp()))::bigint+$3::bigint)::double precision)
         WHERE sid=$1 AND purpose='ranked' RETURNING
            floor(extract(epoch FROM ranked_proof_until))::bigint AS deadline",
            vec![
                sid.to_vec().into(),
                cap.into(),
                central_crypto::GATEWAY_TOKEN_SECONDS.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Unavailable)?;
    deadline
        .try_get("", "deadline")
        .map_err(|_| Error::Unavailable)
}

impl AccountStore {
    /// Record a session at one gateway and read what its token says. `set` holds the origins
    /// the gateway answers for, canonical first; `registered` is false for the official
    /// gateway, whose authority is the bridge. A repeat keeps its `sid`, so that one session
    /// at one gateway stays one thing to revoke; `fresh` is used only for a first time.
    ///
    /// # Errors
    /// Rejects a session not live, an unfinished move, a disabled or unknown gateway and an
    /// `admin` purpose without membership; `Busy` past the session's `sid`s.
    pub async fn gateway_grant<'a, S: AsRef<str> + Sync>(
        &self,
        session: impl Into<Session<'a>>,
        set: &[S],
        registered: bool,
        purpose: GatewayPurpose,
        fresh: [u8; 16],
    ) -> Result<GatewayGrant, Error> {
        let session = session.into();
        self.gateway_grant_scoped(session, set, registered, purpose, fresh, None)
            .await
    }

    /// Issue admission for an explicitly selected ranked match and generation.
    /// Ordinary purposes require no fence. A stale request cannot refresh a
    /// newer seat, rotate its revocation stream, or extend its presentation.
    ///
    /// # Errors
    /// The same refusals as `gateway_grant`, plus a stale or missing ranked scope.
    pub async fn gateway_grant_scoped<'a, S: AsRef<str> + Sync>(
        &self,
        session: impl Into<Session<'a>>,
        set: &[S],
        registered: bool,
        purpose: GatewayPurpose,
        fresh: [u8; 16],
        fence: Option<central_api::ranked::replica::Fence>,
    ) -> Result<GatewayGrant, Error> {
        let session = session.into();
        if (purpose == GatewayPurpose::Ranked) != fence.is_some() {
            return Err(Error::Rejected);
        }
        let stream = set.first().ok_or(Error::Rejected)?.as_ref();
        let digest = session.digest().to_vec();
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let Asker {
            row,
            account,
            legacy_id,
            ranked,
            subject,
        } = asker(&tx, session, stream, registered, purpose, fence).await?;
        let ranked_match = ranked.matched;
        let sid = held_sid(&tx, &digest, stream, purpose, ranked, fresh).await?;
        let (display_name, tag, terms) = if ranked_match.is_some() {
            (None, None, None)
        } else {
            let (display_name, tag) = super::profiles::columns(&row)?;
            (display_name, tag, accepted_terms(&tx, account, set).await?)
        };
        let mut cap: i64 = row.try_get("", "cap").map_err(|_| Error::Unavailable)?;
        if ranked_match.is_some() {
            cap = presentation_deadline(&tx, sid, cap).await?;
        }
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(GatewayGrant {
            ranked_match: ranked_match.map(Uuid::into_bytes),
            ranked_generation: ranked.generation.map(count).transpose()?,
            sid,
            account: subject,
            cap,
            display_name,
            tag,
            // Only the official gateway ever learns an old id.
            legacy_id: legacy_id.filter(|_| !registered && ranked_match.is_none()),
            legacy_deck_source: if registered || ranked_match.is_some() {
                None
            } else {
                row.try_get::<Option<Vec<u8>>>("", "legacy_deck_source")
                    .map_err(|_| Error::Unavailable)?
                    .map(<[u8; 32]>::try_from)
                    .transpose()
                    .map_err(|_| Error::Unavailable)?
            },
            terms,
        })
    }

    /// What a token for one act of an administrator on `game` at one gateway says. The
    /// asker meets every condition of an `admin` token there ([`Self::gateway_grant`]), in
    /// this transaction, and is no player of the ranked match the game is
    /// ([`administered_match`]).
    ///
    /// The token names the `sid` of the session's `admin` token and none is made for it.
    /// The gateway compares it with the session it holds, and there is none before that
    /// token was used, so a new `sid` would match nothing. And a `sid` that is only read
    /// cannot outlive its end: whatever takes the right away deletes the `sid`, a grant
    /// before that named one which is then revoked, and a grant after it finds none.
    ///
    /// # Errors
    /// Rejects a game that is no `UUIDv7`, a session not live, an account that does not
    /// administer this gateway and a session without an `admin` token there; `Conflict`
    /// while the asker plays a ranked match, for a game of their own ranked match in any
    /// state, and for a ranked match of another host.
    pub async fn gateway_act_grant<S: AsRef<str> + Sync>(
        &self,
        session: &Token,
        set: &[S],
        registered: bool,
        game: [u8; 16],
    ) -> Result<GatewayActGrant, Error> {
        self.administering_grant(session, set, registered, Some(game), None)
            .await?
            .ok_or(Error::Unavailable)
    }

    /// What a token for one order of an administrator at one gateway says: as
    /// [`Self::gateway_act_grant`], for the game the order is about, if it is about one. An
    /// order about anything else names no ranked match. None for an order that needs a
    /// password sign-in less than 30 minutes old where the session's is older
    /// ([`GatewayOrder::fresh`]); who has no right hears nothing of that.
    ///
    /// The transaction that grants an order for the official gateway also writes it to the
    /// audit, so no token for one is signed without its line. An order for a registered
    /// gateway is its owner's or their administrators' and no act of Central's
    /// administrators, so Central's audit has none of them (`docs/administration.md`
    /// §"Rules").
    ///
    /// # Errors
    /// As [`Self::gateway_act_grant`]; `Busy` past [`ORDERS_A_MINUTE`].
    pub async fn gateway_order_grant<S: AsRef<str> + Sync>(
        &self,
        session: &Token,
        set: &[S],
        registered: bool,
        order: &GatewayOrder,
    ) -> Result<Option<GatewayActGrant>, Error> {
        self.administering_grant(session, set, registered, order.game(), Some(order))
            .await
    }

    async fn administering_grant<S: AsRef<str> + Sync>(
        &self,
        session: &Token,
        set: &[S],
        registered: bool,
        game: Option<[u8; 16]>,
        order: Option<&GatewayOrder>,
    ) -> Result<Option<GatewayActGrant>, Error> {
        if game.is_some_and(|game| !super::gateways::valid_id(game)) {
            return Err(Error::Rejected);
        }
        let stream = set.first().ok_or(Error::Rejected)?.as_ref();
        let digest = session.digest().to_vec();
        let purpose = GatewayPurpose::Admin;
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let asker = asker(&tx, session.into(), stream, registered, purpose, None).await?;
        let sid = known_sid(&tx, &digest, stream, purpose, asker.ranked)
            .await?
            .ok_or(Error::Rejected)?;
        let ranked_match = match game {
            Some(game) => {
                administered_match(&tx, asker.account, set, registered, Uuid::from_bytes(game))
                    .await?
            }
            None => None,
        };
        let cap = asker
            .row
            .try_get("", "cap")
            .map_err(|_| Error::Unavailable)?;
        let fresh: bool = asker
            .row
            .try_get("", "fresh")
            .map_err(|_| Error::Unavailable)?;
        if let Some(order) = order {
            if order.fresh() && !fresh {
                return Ok(None);
            }
            if !registered {
                order_signed(&tx, asker.account, set, order).await?;
            }
        }
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(Some(GatewayActGrant {
            sid,
            account: asker.subject,
            cap,
            ranked_match: ranked_match.map(Uuid::into_bytes),
        }))
    }

    /// Name the path this gateway takes pushes on. `stream` comes from its credential.
    ///
    /// # Errors
    /// Rejects a path outside the rule and reports storage failure.
    pub async fn register_invalidate(&self, stream: &str, path: &str) -> Result<(), Error> {
        if !valid_invalidate_path(path) {
            return Err(Error::Rejected);
        }
        self.db
            .execute_raw(statement(
                "INSERT INTO central_identity.gateway_streams(origin, invalidate_path)
                 VALUES ($1, $2)
                 ON CONFLICT (origin) DO UPDATE SET invalidate_path = EXCLUDED.invalidate_path",
                vec![stream.into(), path.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(())
    }

    /// This gateway's last revocation number; 0 when it has none.
    ///
    /// # Errors
    /// Reports storage failure.
    pub async fn last_revocation(&self, stream: &str) -> Result<u64, Error> {
        let row = self
            .db
            .query_one_raw(statement(
                "SELECT last_seq FROM central_identity.gateway_streams WHERE origin = $1",
                vec![stream.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        match row {
            Some(row) => count(
                row.try_get("", "last_seq")
                    .map_err(|_| Error::Unavailable)?,
            ),
            None => Ok(0),
        }
    }

    /// The numbers after `after`, at most a page, with the gateway's position.
    ///
    /// # Errors
    /// Rejects a number too large for storage and reports storage failure.
    pub async fn revocation_page(&self, stream: &str, after: u64) -> Result<RevocationPage, Error> {
        let after = number(after)?;
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        // One snapshot: the page, `last` and `floor` describe the same moment.
        tx.execute_raw(statement(
            "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY",
            vec![],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        let position = tx
            .query_one_raw(statement(
                "SELECT COALESCE((SELECT last_seq FROM central_identity.gateway_streams
                     WHERE origin = $1), 0) AS last,
                 (SELECT min(seq) FROM central_identity.gateway_revocations WHERE stream = $1) AS low",
                vec![stream.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?;
        let last: i64 = position
            .try_get("", "last")
            .map_err(|_| Error::Unavailable)?;
        let low: Option<i64> = position
            .try_get("", "low")
            .map_err(|_| Error::Unavailable)?;
        let rows = tx
            .query_all_raw(statement(
                "SELECT seq, sid FROM central_identity.gateway_revocations
                 WHERE stream = $1 AND seq > $2 ORDER BY seq LIMIT $3",
                vec![stream.into(), after.into(), REVOCATION_PAGE.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        let mut from = 0;
        let mut sids = Vec::with_capacity(rows.len());
        for row in &rows {
            if sids.is_empty() {
                from = count(row.try_get("", "seq").map_err(|_| Error::Unavailable)?)?;
            }
            let sid: Vec<u8> = row.try_get("", "sid").map_err(|_| Error::Unavailable)?;
            sids.push(sid_bytes(&sid)?);
        }
        Ok(RevocationPage {
            from,
            sids,
            last: count(last)?,
            floor: count(low.unwrap_or(last + 1))?,
        })
    }

    /// Claim one gateway with numbers to push, if one is due. Only an approved, enabled
    /// gateway with a registered path is ever called: a pending gateway catches up instead.
    /// The claim counts an attempt and sets the next, so that a crash loses nothing and a
    /// sender that hangs holds nothing up.
    ///
    /// # Errors
    /// Reports storage failure.
    pub async fn claim_gateway_push(&self) -> Result<Option<GatewayPush>, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let claimed = tx
            .query_one_raw(statement(
                "UPDATE central_identity.gateway_streams t
                 SET attempts = CASE WHEN t.attempts >= $1 THEN 1 ELSE t.attempts + 1 END,
                 next_attempt_at = pg_catalog.clock_timestamp() + pg_catalog.make_interval(
                     secs => pow(2, CASE WHEN t.attempts >= $1 THEN 0 ELSE t.attempts END)::double precision)
                 WHERE t.origin = (SELECT d.origin FROM central_identity.gateway_streams d
                     JOIN central_identity.gateways g ON g.origin = d.origin
                     JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
                     WHERE d.pushed_seq < d.last_seq AND d.invalidate_path IS NOT NULL
                     AND (d.next_attempt_at IS NULL
                         OR d.next_attempt_at <= pg_catalog.clock_timestamp())
                     ORDER BY d.next_attempt_at NULLS FIRST LIMIT 1
                     FOR NO KEY UPDATE OF d SKIP LOCKED)
                 RETURNING t.origin, t.invalidate_path, t.pushed_seq",
                vec![PUSH_ATTEMPTS.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let Some(claimed) = claimed else {
            return Ok(None);
        };
        let origin: String = claimed
            .try_get("", "origin")
            .map_err(|_| Error::Unavailable)?;
        let path: String = claimed
            .try_get("", "invalidate_path")
            .map_err(|_| Error::Unavailable)?;
        let pushed: i64 = claimed
            .try_get("", "pushed_seq")
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        let page = self.revocation_page(&origin, count(pushed)?).await?;
        let through = if page.sids.is_empty() {
            page.last
        } else {
            page.from + count(i64::try_from(page.sids.len()).map_err(|_| Error::Unavailable)?)? - 1
        };
        Ok(Some(GatewayPush {
            origin,
            path,
            from: page.from,
            sids: page.sids,
            through,
        }))
    }

    /// Record what became of a push of numbers up to `through`. A page given up on is left
    /// to catch-up, and the gateway rests a minute, so that a gateway which never answers
    /// costs a few attempts per minute however many sessions end.
    ///
    /// # Errors
    /// Reports storage failure.
    pub async fn finish_gateway_push(
        &self,
        origin: &str,
        through: u64,
        result: GatewayPushResult,
    ) -> Result<(), Error> {
        let through = number(through)?;
        let sql = match result {
            GatewayPushResult::Delivered => {
                "UPDATE central_identity.gateway_streams
                 SET pushed_seq = GREATEST(pushed_seq, LEAST($2, last_seq)), attempts = 0,
                     next_attempt_at = NULL WHERE origin = $1"
            }
            GatewayPushResult::Refused => {
                "UPDATE central_identity.gateway_streams
                 SET pushed_seq = GREATEST(pushed_seq, LEAST($2, last_seq)), attempts = 0,
                     next_attempt_at = pg_catalog.clock_timestamp() + interval '1 minute'
                 WHERE origin = $1"
            }
            GatewayPushResult::Retry => {
                "UPDATE central_identity.gateway_streams
                 SET pushed_seq = CASE WHEN attempts >= $3
                         THEN GREATEST(pushed_seq, LEAST($2, last_seq)) ELSE pushed_seq END,
                     next_attempt_at = CASE WHEN attempts >= $3
                         THEN pg_catalog.clock_timestamp() + interval '1 minute'
                         ELSE next_attempt_at END,
                     attempts = CASE WHEN attempts >= $3 THEN 0 ELSE attempts END
                 WHERE origin = $1"
            }
        };
        let mut values: Vec<sea_orm::Value> = vec![origin.into(), through.into()];
        if result == GatewayPushResult::Retry {
            values.push(PUSH_ATTEMPTS.into());
        }
        self.db
            .execute_raw(statement(sql, values))
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(())
    }

    /// Forget revocations older than two hours, which outlives every token they could name.
    /// By age alone: a gateway reading from 0 must find every one still in force. It removes
    /// a prefix of each stream, so that a clock step can never leave a hole in a page. Returns
    /// how many went.
    ///
    /// # Errors
    /// Reports storage failure.
    pub async fn sweep_revocations(&self) -> Result<u64, Error> {
        let swept = self
            .db
            .execute_raw(statement(
                "DELETE FROM central_identity.gateway_revocations r USING
                 (SELECT stream, max(seq) AS upto FROM central_identity.gateway_revocations
                  WHERE revoked_at < pg_catalog.clock_timestamp() - interval '2 hours'
                  GROUP BY stream) old
                 WHERE r.stream = old.stream AND r.seq <= old.upto",
                vec![],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(swept.rows_affected())
    }
}
