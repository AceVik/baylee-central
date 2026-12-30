//! For which host a match that was being played had to stop (`docs/gateways/ranked.md`
//! §"A host that keeps the match waiting"). Being away, being late with a vote
//! and an approval that lapsed are the same to the players: nobody can move and
//! no clock runs. A host is forgiven twice in a match. After the third time it
//! counts as gone for good, so nobody can stop a match as often as they like.
//!
//! A stop that hits both hosts at once says nothing about either: Central may
//! have been away itself. It counts for neither once the match has moved on.
//! While it stands at that position it does, or an input that neither of them
//! gets through would hold the players for ever.
//!
//! A player's host that contradicts Central's own is out at once
//! (`evidence::disagree`).
use super::{DatabaseTransaction, Error, Uuid, statement, unavailable};
use sea_orm::ConnectionTrait;

/// Why the match stopped for a host. The database knows a fourth reason,
/// `disagreed` ([`contradicts`]).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Cause {
    /// Its lease ended.
    Gone,
    /// The players' approval of it lapsed.
    Unapproved,
    /// Its vote for the open input was missing.
    Late,
}

impl Cause {
    fn name(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Unapproved => "unapproved",
            Self::Late => "late",
        }
    }
}

/// Whether host `h` may still have a place in the match of replica `r`.
macro_rules! welcome {
    () => {
        "(SELECT count(*) FILTER (WHERE NOT s.shared)<3
  AND count(*) FILTER (WHERE s.shared AND s.position=r.position)<3
  AND count(*) FILTER (WHERE s.cause='disagreed')=0
 FROM central_identity.ranked_stops s WHERE s.match_id=r.match_id AND s.host_id=h.host_id)"
    };
}
pub(super) use welcome;

/// The match stops for these hosts, one or both, in its present generation and
/// at its last certified position. `shared` if that says nothing about them.
pub(super) async fn record(
    db: &DatabaseTransaction,
    id: Uuid,
    hosts: &[(Uuid, Cause)],
    shared: bool,
) -> Result<(), Error> {
    for (host, cause) in hosts {
        db.execute_raw(statement(
            "INSERT INTO central_identity.ranked_stops(match_id,host_id,generation,position,shared,cause)
             SELECT match_id,$2,generation,position,$3,$4 FROM central_identity.ranked_replicas
             WHERE match_id=$1",
            vec![
                id.into(),
                (*host).into(),
                shared.into(),
                cause.name().into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(())
}

/// This host has no place in the match any more, because it contradicts `kept`,
/// with which the match goes on. Both are kept on record: if Central's own is the
/// one that is wrong, many matches of different players name it.
pub(super) async fn contradicts(
    db: &DatabaseTransaction,
    id: Uuid,
    host: Uuid,
    kept: Uuid,
) -> Result<(), Error> {
    db.execute_raw(statement(
        "INSERT INTO central_identity.ranked_stops(match_id,host_id,generation,position,shared,cause,against_id)
         SELECT match_id,$2,generation,position,false,'disagreed',$3 FROM central_identity.ranked_replicas r
         WHERE match_id=$1 AND NOT EXISTS (SELECT 1 FROM central_identity.ranked_stops s
          WHERE s.match_id=r.match_id AND s.host_id=$2 AND s.cause='disagreed')",
        vec![id.into(), host.into(), kept.into()],
    ))
    .await
    .map_err(unavailable)?;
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
