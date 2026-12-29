//! For which host a match that was being played had to stop (`docs/ranked.md`
//! §"A host that keeps the match waiting"). Being away, being late with a vote
//! and an approval that lapsed are the same to the players: nobody can move and
//! no clock runs. A host is forgiven twice in a match. After the third time it
//! counts as gone for good, so nobody can stop a match as often as they like.
//!
//! A stop that hits both hosts at once says nothing about either: Central may
//! have been away itself. It counts for neither once the match has moved on.
//! While it stands at that position it does, or an input that neither of them
//! gets through would hold the players for ever.
use super::{DatabaseTransaction, Error, Uuid, statement, unavailable};
use sea_orm::ConnectionTrait;

/// Whether host `h` may still have a place in the match of replica `r`.
macro_rules! welcome {
    () => {
        "(SELECT count(*) FILTER (WHERE NOT s.shared)<3
  AND count(*) FILTER (WHERE s.shared AND s.position=r.position)<3
 FROM central_identity.ranked_stops s WHERE s.match_id=r.match_id AND s.host_id=h.host_id)"
    };
}
pub(super) use welcome;

/// The match stops for these hosts, one or both, in its present generation and
/// at its last certified position.
pub(super) async fn record(
    db: &DatabaseTransaction,
    id: Uuid,
    hosts: &[Uuid],
) -> Result<(), Error> {
    for host in hosts {
        db.execute_raw(statement(
            "INSERT INTO central_identity.ranked_stops(match_id,host_id,generation,position,shared)
             SELECT match_id,$2,generation,position,$3 FROM central_identity.ranked_replicas
             WHERE match_id=$1",
            vec![id.into(), (*host).into(), (hosts.len() > 1).into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(())
}

/// Whether the host has voted, in the present generation, for the input that
/// waits for its certificate.
pub(super) async fn voted(db: &DatabaseTransaction, id: Uuid, host: Uuid) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            "SELECT 1 FROM central_identity.ranked_replicas r JOIN central_identity.ranked_witnesses w
              ON w.match_id=r.match_id AND w.generation=r.generation AND w.position=r.position+1
             WHERE r.match_id=$1 AND w.host_id=$2",
            vec![id.into(), host.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}
