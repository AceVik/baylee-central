//! An authenticated gateway bug may add one private receipt. No reporter
//! pseudonym, report text, session ID or time is kept with the account.
use super::{sessions::PLAYS, statement};
use central_api::{
    Error,
    reports::BugHunterAttribution,
    social::{SocialBadge, SocialBadgeKind},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// Resolve the official gateway's current human seat. Lock the session first,
/// as for renewal and revocation. A parallel retry waits and sees the original
/// in the next statement's snapshot. Neither identifier is an account ID.
pub(super) async fn submission(
    tx: &DatabaseTransaction,
    gateway: Uuid,
    credit: BugHunterAttribution,
) -> Result<Vec<u8>, Error> {
    tx.query_one_raw(statement(
        &format!("SELECT pg_catalog.sha256('bughunter-submission-v1'::bytea ||
             pg_catalog.uuid_send(a.id) || $3::bytea) AS submission
         FROM central_identity.sessions s
         JOIN central_identity.accounts a ON a.id=s.account_id AND a.credential_revision=s.credential_revision
         JOIN central_identity.gateway_sids k ON k.session_digest=s.digest AND k.sid=$2
         JOIN central_identity.gateways g ON g.id=$1 AND g.official AND g.origin=k.stream AND g.deleted_at IS NULL
         LEFT JOIN central_identity.ranked_replicas replica ON replica.match_id=k.ranked_match
         WHERE {PLAYS} AND s.expires_at>pg_catalog.clock_timestamp()
           AND a.restored AND a.credential IS NOT NULL AND NOT k.ai_seat
           AND (k.purpose='admit' OR (k.purpose='ranked'
               AND k.ranked_generation IS NOT DISTINCT FROM replica.generation
               AND k.ranked_proof_until>pg_catalog.clock_timestamp()))
           AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=a.id)
         FOR UPDATE OF s"),
        vec![gateway.into(), credit.sid.to_vec().into(), credit.request_id.to_vec().into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?
    .ok_or(Error::Rejected)?
    .try_get("", "submission")
    .map_err(|_| Error::Unavailable)
}

/// Report retention bounds replay of the original response. Deduplication
/// of the counter survives the report's eventual purge.
pub(super) async fn existing(tx: &DatabaseTransaction, key: &[u8]) -> Result<Option<Uuid>, Error> {
    tx.query_one_raw(statement(
        "SELECT id FROM central_identity.reports WHERE bughunter_key=$1",
        vec![key.to_vec().into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?
    .map(|r| r.try_get("", "id").map_err(|_| Error::Unavailable))
    .transpose()
}

/// The recorder takes identifiers only. The database supplies submission time
/// and checks the account and gateway against the freshly filed report.
pub(super) async fn record(
    tx: &DatabaseTransaction,
    report: Uuid,
    credit: BugHunterAttribution,
) -> Result<(), Error> {
    tx.query_one_raw(statement(
        "SELECT central_identity.record_bughunter($1,$2,$3)",
        vec![
            report.into(),
            credit.sid.to_vec().into(),
            credit.request_id.to_vec().into(),
        ],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

pub(super) async fn badge(
    tx: &DatabaseTransaction,
    account: Uuid,
) -> Result<Option<SocialBadge>, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT confirmed FROM central_identity.bughunter_totals WHERE account_id=$1",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
    row.map(|r| {
        let count: i64 = r.try_get("", "confirmed").map_err(|_| Error::Unavailable)?;
        Ok(SocialBadgeKind::BugHunter.progress(u32::try_from(count).unwrap_or(u32::MAX)))
    })
    .transpose()
}
