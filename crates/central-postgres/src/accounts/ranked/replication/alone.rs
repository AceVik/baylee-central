//! A match goes on with one host while the other stays away (`docs/gateways/ranked.md`
//! §"When one host stays away"). The open row of `ranked_alone` is the leader's
//! right to certify by itself, in the one generation it names, and the match's
//! record of it. Central alone writes it, under the match lock, so there is one
//! such host at most however many believe it of themselves.
use super::{DatabaseTransaction, Error, Uuid, rpc, statement, unavailable};
use sea_orm::ConnectionTrait;

/// Whether one host certifies replica `r` by itself now.
pub(super) const ALONE: &str = "EXISTS (SELECT 1 FROM central_identity.ranked_alone a
 WHERE a.match_id=r.match_id AND a.generation=r.generation AND a.until_position IS NULL)";

/// Whether the match of replica `r` has been on one host since two last agreed,
/// be it interrupted now.
pub(super) const STRETCH: &str = "EXISTS (SELECT 1 FROM central_identity.ranked_alone a
 WHERE a.match_id=r.match_id AND a.until_position IS NULL)";

/// Whether the leader of replica `r` may act: its lease runs, or the match was
/// on one host and is paused for want of any. Nobody was there to take over
/// from that host, so it has the pause to come back in, as the host of a match
/// that never had two has its five minutes.
pub(super) const FIRST_WAITS: &str =
    "(r.primary_until>clock_timestamp() OR (r.phase='paused' AND EXISTS
 (SELECT 1 FROM central_identity.ranked_alone a WHERE a.match_id=r.match_id AND a.until_position IS NULL)))";

/// Whether the match may be on this host alone: two hosts agreed on its opening,
/// and the host belongs to neither player. Central's own gateway belongs to
/// nobody, so it always does. The players accepted a host of one of them beside
/// another, and without that other one the match waits and ends unrated.
pub(super) async fn may(db: &DatabaseTransaction, id: Uuid, host: Uuid) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            "SELECT 1 FROM central_identity.ranked_replicas r
             JOIN central_identity.ranked_matches m ON m.id=r.match_id
             JOIN central_identity.gateways g ON g.id=$2
             WHERE r.match_id=$1 AND r.state_digest IS NOT NULL
              AND g.owner_id IS DISTINCT FROM m.account_a AND g.owner_id IS DISTINCT FROM m.account_b",
            vec![id.into(), host.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// Whether this host is Central's own gateway, whose word settles a disagreement
/// with a player's own host. That of a third party's host does not: it may go on
/// alone when nobody contradicts it, and no more.
pub(super) async fn central(db: &DatabaseTransaction, host: Uuid) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            "SELECT 1 FROM central_identity.gateways WHERE id=$1 AND official",
            vec![host.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// The leader goes on by itself from the agreed position, if it has voted for
/// exactly that position in the current generation. The second place is left to
/// a host that is still catching up (`keep`) or is emptied. Ends the pause.
/// Without that vote nothing changes, and the answer is no. The caller has
/// established that the leader [`may`] do so.
pub(super) async fn begin(db: &DatabaseTransaction, id: Uuid, keep: bool) -> Result<bool, Error> {
    let able = db
        .query_one_raw(statement(
            "SELECT r.position FROM central_identity.ranked_replicas r
             JOIN central_identity.ranked_matches m ON m.id=r.match_id
             JOIN central_identity.ranked_witnesses w ON w.match_id=r.match_id AND w.generation=r.generation
              AND w.position=r.position AND w.host_id=m.host_id AND w.chain=r.head_digest AND w.evidence=r.evidence
             WHERE r.match_id=$1 AND r.phase='paused'",
            vec![id.into()],
        ))
        .await
        .map_err(unavailable)?;
    let Some(able) = able else { return Ok(false) };
    let position = super::column::<i64>(&able, "position")?;
    end(db, id, position).await?;
    for (sql, values) in [
        (
            "INSERT INTO central_identity.ranked_alone(match_id,generation,host_id,from_position)
             SELECT r.match_id,r.generation,m.host_id,r.position FROM central_identity.ranked_replicas r
             JOIN central_identity.ranked_matches m ON m.id=r.match_id WHERE r.match_id=$1",
            vec![id.into()],
        ),
        (
            "UPDATE central_identity.ranked_replicas SET phase='playing',paused_until=NULL,
              standby_id=CASE WHEN $2 THEN standby_id END,standby_epoch=CASE WHEN $2 THEN standby_epoch END,
              standby_until=CASE WHEN $2 THEN standby_until END WHERE match_id=$1",
            vec![id.into(), keep.into()],
        ),
    ] {
        let changed = db
            .execute_raw(statement(sql, values))
            .await
            .map_err(unavailable)?;
        if changed.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
    }
    Ok(true)
}

/// Two hosts agree on `position` again, or another stretch begins there.
pub(super) async fn end(db: &DatabaseTransaction, id: Uuid, position: i64) -> Result<(), Error> {
    db.execute_raw(statement(
        "UPDATE central_identity.ranked_alone SET until_position=$2
         WHERE match_id=$1 AND until_position IS NULL",
        vec![id.into(), position.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// The hosts that have ever voted otherwise for this input in this match. A vote
/// outlives its generation here: one host must not settle by itself what another
/// had already seen differently.
pub(super) async fn contradicted(
    db: &DatabaseTransaction,
    id: Uuid,
    cursor: rpc::Head,
    proof: &str,
) -> Result<Vec<Uuid>, Error> {
    db.query_all_raw(statement(
        "SELECT DISTINCT host_id FROM central_identity.ranked_witnesses
             WHERE match_id=$1 AND position=$2 AND chain=$3 AND evidence<>$4",
        vec![
            id.into(),
            i64::try_from(cursor.position).map_err(unavailable)?.into(),
            cursor.chain.to_vec().into(),
            proof.into(),
        ],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| super::column(row, "host_id"))
    .collect()
}
