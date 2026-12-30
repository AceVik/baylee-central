//! Fresh verified offers, immutable seat claims and retry-safe engine results.

use super::{Error, api, column, scoring, statement, unavailable, uuid};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};
use sha2::{Digest, Sha256};

pub(super) struct Host {
    pub(super) id: Uuid,
    pub(super) epoch: i64,
    pub(super) origin: String,
}

pub(super) async fn allocate(
    db: &DatabaseTransaction,
    replicated: bool,
    players: [Uuid; 2],
) -> Result<Option<super::replication::routing::Allocation>, Error> {
    super::replication::routing::allocate(db, replicated, players).await
}

/// Check only the polling account's assigned match, including host revocation and liveness.
pub(super) async fn expire(db: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    if let Some(row)=db.query_one_raw(statement("SELECT r.match_id FROM central_identity.ranked_tickets t
       JOIN central_identity.ranked_replicas r ON r.match_id=t.match_id WHERE t.account_id=$1 AND t.state='assigned'",vec![account.into()])).await.map_err(unavailable)? {
        return super::replication::routing::maintain(db,column(&row,"match_id")?).await;
    }
    db.execute_raw(statement(
        "WITH dead AS (SELECT m.id FROM central_identity.ranked_matches m
         WHERE m.state IN ('reserved','playing') AND
           m.id=(SELECT t.match_id FROM central_identity.ranked_tickets t
              WHERE t.account_id=$1 AND t.state='assigned')
           AND NOT EXISTS(SELECT 1 FROM central_identity.ranked_replicas r WHERE r.match_id=m.id)
           AND (m.lease_until<=pg_catalog.clock_timestamp() OR NOT EXISTS (
             SELECT 1 FROM central_identity.gateway_approvals p JOIN central_identity.ranked_hosts h
              ON h.host_id=p.gateway_id WHERE p.gateway_id=m.host_id AND p.enabled AND p.ranked_verified
              AND p.ranked_epoch=m.ranked_epoch AND h.ranked_epoch=m.ranked_epoch
              AND m.created_at>=h.continuity_since AND h.seen_at>pg_catalog.clock_timestamp()-interval '5 minutes'))
         FOR UPDATE OF m SKIP LOCKED)
         UPDATE central_identity.ranked_matches m SET state='void',deck_a=NULL,deck_b=NULL,finished_at=pg_catalog.clock_timestamp()
         FROM dead WHERE m.id=dead.id",vec![account.into()]
    )).await.map_err(unavailable)?;
    Ok(())
}

/// A host's offer. `compatibility` decides what new matches it gets and says
/// nothing about those it runs: a host that comes back updated carries its
/// matches on and takes new ones on its new build at once. A new grant, or
/// five minutes of silence, ends its single-host matches and its roles.
/// What a host cannot carry on it has to void itself.
pub(super) async fn ready(
    db: &DatabaseTransaction,
    host: &Host,
    capacity: u8,
    compatibility: Option<&[u8; 32]>,
) -> Result<api::HostResponse, Error> {
    if capacity > 64 {
        return Err(Error::Rejected);
    }
    db.execute_raw(statement(
        "INSERT INTO central_identity.ranked_hosts AS h(host_id,ranked_epoch,capacity,compatibility) VALUES ($1,$2,$3,$4)
         ON CONFLICT(host_id) DO UPDATE SET capacity=EXCLUDED.capacity,ranked_epoch=EXCLUDED.ranked_epoch,compatibility=EXCLUDED.compatibility,
          continuity_since=CASE WHEN h.ranked_epoch<>EXCLUDED.ranked_epoch OR
            h.seen_at<=pg_catalog.clock_timestamp()-interval '5 minutes' THEN EXCLUDED.seen_at ELSE h.continuity_since END,
          seen_at=EXCLUDED.seen_at",
        vec![host.id.into(),host.epoch.into(),i16::from(capacity).into(),compatibility.map(|c|c.to_vec()).into()]
    )).await.map_err(unavailable)?;
    db.execute_raw(statement(
        "WITH stale AS (SELECT id FROM central_identity.ranked_matches WHERE state IN ('reserved','playing')
          AND NOT EXISTS(SELECT 1 FROM central_identity.ranked_replicas r WHERE r.match_id=ranked_matches.id)
          AND lease_until<=now() ORDER BY lease_until LIMIT 64 FOR UPDATE SKIP LOCKED)
         UPDATE central_identity.ranked_matches m SET state='void',deck_a=NULL,deck_b=NULL,finished_at=pg_catalog.clock_timestamp()
          FROM stale WHERE m.id=stale.id",
        vec![],
    )).await.map_err(unavailable)?;
    db.execute_raw(statement(
        "WITH stale AS (SELECT account_id,request_id FROM central_identity.ranked_tickets
           WHERE state='waiting' AND expires_at<=pg_catalog.clock_timestamp() ORDER BY expires_at
           LIMIT 128 FOR UPDATE SKIP LOCKED)
         UPDATE central_identity.ranked_tickets t SET state='closed' FROM stale
          WHERE t.account_id=stale.account_id AND t.request_id=stale.request_id",
        vec![],
    ))
    .await
    .map_err(unavailable)?;
    super::replication::sweep(db).await?;
    Ok(api::HostResponse::Ready)
}

pub(super) fn outcome(value: i16) -> Result<api::Outcome, Error> {
    match value {
        0 => Ok(api::Outcome::Draw),
        1 => Ok(api::Outcome::FirstWins),
        2 => Ok(api::Outcome::SecondWins),
        _ => Err(Error::Unavailable),
    }
}

pub(super) fn valid(id: api::Id) -> Result<Uuid, Error> {
    if super::super::gateways::valid_id(id) {
        Ok(uuid(id))
    } else {
        Err(Error::Rejected)
    }
}

fn assignment(row: &QueryResult, aliases: [api::Id; 2]) -> Result<api::HostAssignment, Error> {
    Ok(api::HostAssignment {
        match_id: column::<Uuid>(row, "id")?.into_bytes(),
        format: column::<String>(row, "format")?
            .parse()
            .map_err(unavailable)?,
        accounts: aliases,
        decks: [
            column::<Vec<u8>>(row, "commitment_a")?
                .try_into()
                .map_err(unavailable)?,
            column::<Vec<u8>>(row, "commitment_b")?
                .try_into()
                .map_err(unavailable)?,
        ],
        game: column::<Option<Uuid>>(row, "game_id")?.map(Uuid::into_bytes),
    })
}

/// Which seats an AI account holds, one bit per seat as `ai_matches.ai_seats`
/// counts them, read from who sits there rather than from how the match
/// was made ([`api::HostRequest::AiSeats`]). The host gives a person facing
/// an AI no decision clock.
pub(super) async fn ai_seats(db: &DatabaseTransaction, [a, b]: [Uuid; 2]) -> Result<u8, Error> {
    let seats = db
        .query_one_raw(statement(
            "SELECT (CASE WHEN EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=$1) THEN 1 ELSE 0 END
               + CASE WHEN EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=$2) THEN 2 ELSE 0 END)::smallint AS ai_seats",
            vec![a.into(), b.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    u8::try_from(column::<i16>(&seats, "ai_seats")?).map_err(unavailable)
}

pub(super) async fn claim(
    db: &DatabaseTransaction,
    row: &QueryResult,
    host: Uuid,
    alias: api::Id,
    proof: &api::SeatProof,
    deck: &[u8; 32],
) -> Result<api::HostResponse, Error> {
    let aliases = super::privacy::aliases(db, column(row, "id")?, host).await?;
    let assignment = assignment(row, aliases)?;
    let seat = assignment
        .accounts
        .iter()
        .position(|&id| id == alias)
        .ok_or(Error::Rejected)?;
    if assignment.decks[seat] != *deck {
        return Err(Error::Rejected);
    }
    let account: Uuid = column(row, if seat == 0 { "account_a" } else { "account_b" })?;
    super::privacy::presented(db, uuid(assignment.match_id), host, account, proof).await?;
    if !matches!(
        column::<String>(row, "state")?.as_str(),
        "reserved" | "playing"
    ) {
        return Err(Error::Conflict);
    }
    let sql = if seat == 0 {
        "UPDATE central_identity.ranked_matches SET claimed_a=true WHERE id=$1 AND NOT claimed_a"
    } else {
        "UPDATE central_identity.ranked_matches SET claimed_b=true WHERE id=$1 AND NOT claimed_b"
    };
    db.execute_raw(statement(sql, vec![uuid(assignment.match_id).into()]))
        .await
        .map_err(unavailable)?;
    Ok(api::HostResponse::Assignment { assignment })
}

/// Validates the shape of a host-attested combined deck. The trusted game host verifies format
/// legality against its catalog. Distinct sorted card digests keep persistence deterministic.
fn pool(entries: &[api::PoolEntry]) -> Result<String, Error> {
    if !api::valid_pool(entries) {
        return Err(Error::Rejected);
    }
    String::from_utf8(central_api::encode(&entries)?).map_err(unavailable)
}

pub(super) async fn start(
    db: &DatabaseTransaction,
    row: &QueryResult,
    game: api::Id,
    pools: &[Vec<api::PoolEntry>; 2],
) -> Result<api::HostResponse, Error> {
    let id: Uuid = column(row, "id")?;
    let game = valid(game)?;
    let decks = [pool(&pools[0])?, pool(&pools[1])?];
    if !column::<bool>(row, "claimed_a")? || !column::<bool>(row, "claimed_b")? {
        return Err(Error::Conflict);
    }
    // The sealed receipt retains this digest, not another copy of both players' lists.
    // Fixed-width binary card/count pairs and a length for each seat make boundaries unique.
    let mut fingerprint = Sha256::new();
    fingerprint.update(b"Baylee ranked host start v1\0");
    for entries in pools {
        fingerprint.update(
            u16::try_from(entries.len())
                .map_err(unavailable)?
                .to_be_bytes(),
        );
        for entry in entries {
            fingerprint.update(entry.card);
            fingerprint.update(entry.copies.to_be_bytes());
        }
    }
    let fingerprint = fingerprint.finalize().to_vec();
    match column::<String>(row, "state")?.as_str() {
        "reserved" => {
            db.execute_raw(statement(
                "UPDATE central_identity.ranked_matches SET game_id=$2,deck_a=$3::jsonb,deck_b=$4::jsonb,start_fingerprint=$5,state='playing',
                 lease_until=pg_catalog.clock_timestamp()+interval '12 hours' WHERE id=$1",
                vec![id.into(),game.into(),decks[0].as_str().into(),decks[1].as_str().into(),fingerprint.into()]
            )).await.map_err(|error| match error.sql_err() {Some(sea_orm::SqlErr::UniqueConstraintViolation(_))=>Error::Conflict,_=>Error::Unavailable})?;
        }
        "playing" | "finished" => {
            if column::<Option<Uuid>>(row, "game_id")? != Some(game)
                || column::<Option<Vec<u8>>>(row, "start_fingerprint")?.as_ref()
                    != Some(&fingerprint)
            {
                return Err(Error::Conflict);
            }
        }
        _ => return Err(Error::Conflict),
    }
    Ok(api::HostResponse::Done)
}

pub(super) async fn finish(
    db: &DatabaseTransaction,
    row: &QueryResult,
    game: api::Id,
    result: api::Outcome,
) -> Result<api::HostResponse, Error> {
    let id: Uuid = column(row, "id")?;
    if column::<Option<Uuid>>(row, "game_id")? != Some(valid(game)?) {
        return Err(Error::Conflict);
    }
    let score = match result {
        api::Outcome::Draw => 0_i16,
        api::Outcome::FirstWins => 1,
        api::Outcome::SecondWins => 2,
    };
    match column::<String>(row, "state")?.as_str() {
        "finished" if column::<Option<i16>>(row, "outcome")? == Some(score) => {}
        "playing" => {
            // The scorer saves the exact deck versions before the two temporary pools are
            // removed. Ratings, receipt and terminal state commit together under the row lock.
            scoring::settle(db, id, score).await?;
            db.execute_raw(statement(
                "UPDATE central_identity.ranked_matches SET state='finished',outcome=$2,
                 deck_a=NULL,deck_b=NULL,finished_at=pg_catalog.clock_timestamp() WHERE id=$1",
                vec![id.into(), score.into()],
            ))
            .await
            .map_err(unavailable)?;
        }
        _ => return Err(Error::Conflict),
    }
    Ok(api::HostResponse::Done)
}

pub(super) async fn handle(
    db: &DatabaseTransaction,
    host: &Host,
    request: &api::HostRequest,
) -> Result<api::HostResponse, Error> {
    let id = match request {
        api::HostRequest::Replicate { request } => {
            return Ok(api::HostResponse::Replica {
                response: super::replication::handle(db, host, request).await?,
            });
        }
        api::HostRequest::Ready { capacity } => return ready(db, host, *capacity, None).await,
        // No match of its own to lock: it reads finished ones only.
        api::HostRequest::Played { proof, before } => {
            return super::played::list(db, host, proof, *before).await;
        }
        api::HostRequest::PublicPlayed { handle, before } => {
            return super::played::public(db, host, handle, *before).await;
        }
        api::HostRequest::Claim { match_id, .. }
        | api::HostRequest::Start { match_id, .. }
        | api::HostRequest::Void { match_id }
        | api::HostRequest::AiSeats { match_id }
        | api::HostRequest::Finish { match_id, .. } => valid(*match_id)?,
    };
    let row = db
        .query_one_raw(statement(
            "SELECT m.*, EXISTS (SELECT 1 FROM central_identity.ranked_tickets t WHERE t.match_id=m.id AND t.replicable) AS consent_required,
         (m.lease_until>pg_catalog.clock_timestamp() AND EXISTS (
         SELECT 1 FROM central_identity.ranked_hosts h WHERE h.host_id=m.host_id AND
         h.ranked_epoch=m.ranked_epoch AND m.created_at>=h.continuity_since
         AND h.seen_at>pg_catalog.clock_timestamp()-interval '5 minutes')) AS live
         FROM central_identity.ranked_matches m WHERE id=$1 AND host_id=$2 AND ranked_epoch=$3
         FOR UPDATE OF m",
            vec![id.into(), host.id.into(), host.epoch.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    if super::replication::protected(db, id).await? {
        return super::replication::legacy(db, host, request, id).await;
    }
    let state: String = column(&row, "state")?;
    if matches!(state.as_str(), "reserved" | "playing")
        && !column::<bool>(&row, "live")?
        && !matches!(request, api::HostRequest::Void { .. })
    {
        return Err(Error::Conflict);
    }
    match request {
        api::HostRequest::Claim {
            account,
            proof,
            deck,
            ..
        } => claim(db, &row, host.id, *account, proof, deck).await,
        api::HostRequest::Start { game, pools, .. } => {
            if state == "reserved" && !super::privacy::consented(db, id, host.id).await? {
                return Err(Error::Rejected);
            }
            start(db, &row, *game, pools).await
        }
        api::HostRequest::Finish { game, outcome, .. } => {
            if state == "playing"
                && column::<bool>(&row, "consent_required")?
                && !super::privacy::consented(db, id, host.id).await?
            {
                return Err(Error::Rejected);
            }
            finish(db, &row, *game, *outcome).await
        }
        api::HostRequest::Void { .. } => {
            if state == "finished" {
                return Err(Error::Conflict);
            }
            if state != "void" {
                db.execute_raw(statement("UPDATE central_identity.ranked_matches SET state='void',deck_a=NULL,deck_b=NULL,finished_at=pg_catalog.clock_timestamp() WHERE id=$1",vec![id.into()])).await.map_err(unavailable)?;
            }
            Ok(api::HostResponse::Done)
        }
        // Read-only, and answered only for a live match whose seats have
        // consented to this host, as its aliases are: the host learns
        // nothing sooner than it does today.
        api::HostRequest::AiSeats { .. } => {
            if !super::privacy::consented(db, id, host.id).await? {
                return Err(Error::Rejected);
            }
            Ok(api::HostResponse::AiSeats {
                seats: ai_seats(db, [column(&row, "account_a")?, column(&row, "account_b")?])
                    .await?,
            })
        }
        api::HostRequest::Ready { .. }
        | api::HostRequest::Replicate { .. }
        | api::HostRequest::Played { .. }
        | api::HostRequest::PublicPlayed { .. } => Err(Error::Rejected),
    }
}
