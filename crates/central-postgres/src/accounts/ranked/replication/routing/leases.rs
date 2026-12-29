//! Lease and verification evidence come from Central's own clock and registry.
use super::super::alone::{self, FIRST_WAITS, STRETCH};
use super::{
    Error, KEEPS_PLACE, SECOND_WAITS, clock, column, offers, privacy, statement,
    stops::{self, Cause},
    unavailable,
};
use central_api::ranked::replica::Role;
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

pub(super) struct Health {
    lead: Lead,
    pub(super) standby: bool,
    pub(super) expired: bool,
    paused: Paused,
    kept: Option<Kept>,
}

enum Lead {
    Live,
    /// Its lease is over, but the match was on it alone, and it is around again,
    /// though maybe without its engine.
    Waited,
    Gone,
}

/// Seconds of a pause after which a match goes on with one host although the
/// second is not there. With the 45 of its lease, 75 pass from its last sign of
/// life, so neither a restart nor an update costs a match its second host.
const ABSENT_SECS: u8 = 30;
/// Seconds of a pause after which a match goes on without a host that is there
/// but not ready, because its engine still catches up or the players have not
/// approved it yet: the leader alone, or led by a second host that is ready.
const UNREADY_SECS: u8 = 60;
/// Seconds a leader has for its own vote after the second host's in a pause. A
/// takeover makes both start afresh, so without this the two could take the lead
/// from each other for as long as the pause lasts.
const BEHIND_SECS: u8 = 45;

/// How long the match has been paused, as far as that decides anything.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Paused {
    /// Not at all, or so briefly that a host which restarts is waited for.
    Briefly,
    /// Long enough to go on without a host that is not there.
    ForAbsent,
    /// Long enough to go on without one that is there and not ready.
    ForUnready,
}

/// The second host has voted in this match and its grant stands, so that a
/// pause keeps the place for it.
struct Kept {
    /// It is around, though maybe without its engine.
    seen: bool,
    /// It has voted in this term.
    voted: bool,
}

impl Health {
    /// Whether the leader holds its lease.
    pub(super) fn primary(&self) -> bool {
        matches!(self.lead, Lead::Live)
    }

    /// Whether the leader may take its lead up again in a pause.
    pub(super) fn lead_waits(&self) -> bool {
        matches!(self.lead, Lead::Waited)
    }

    /// Whether the second host may take its place up again in a pause.
    pub(super) fn waits(&self) -> bool {
        self.kept.as_ref().is_some_and(|kept| kept.seen)
    }

    /// Whether the match can go on with `leader` alone by now. Then the players
    /// are asked for no further host: whoever refuses it would leave a running
    /// match without a score.
    async fn asks_nobody(
        &self,
        db: &DatabaseTransaction,
        id: Uuid,
        leader: Uuid,
    ) -> Result<bool, Error> {
        Ok(self.paused >= Paused::ForAbsent && alone::may(db, id, leader).await?)
    }
}

/// Why a match that is being played stops although its hosts are there.
enum Interrupted {
    /// An input has waited too long for its certificate.
    Late,
    /// The players' approval of a host has lapsed.
    Unapproved,
}

// Ready can already own another offer. Defer maintenance when a concurrent
// heartbeat holds either role, preserving both roles until the next poll.
async fn can_maintain(db: &DatabaseTransaction, row: &QueryResult) -> Result<bool, Error> {
    let id: Uuid = column(row, "host_id")?;
    let backup: Option<Uuid> = column(row, "standby_id")?;
    let row=db.query_one_raw(statement("WITH assigned AS MATERIALIZED (
       SELECT h.host_id FROM central_identity.ranked_hosts h JOIN central_identity.gateway_approvals p
       ON p.gateway_id=h.host_id WHERE h.host_id IN ($1,$2)), locked AS MATERIALIZED (
       SELECT h.host_id FROM central_identity.ranked_hosts h JOIN central_identity.gateway_approvals p
       ON p.gateway_id=h.host_id WHERE h.host_id IN ($1,$2) ORDER BY h.host_id FOR SHARE OF h,p SKIP LOCKED)
       SELECT (SELECT count(*) FROM assigned)=(SELECT count(*) FROM locked) AS available",
       vec![id.into(),backup.into()])).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
    column(&row, "available")
}

pub(super) async fn health(db: &DatabaseTransaction, id: Uuid) -> Result<Health, Error> {
    // A pause always begins with five minutes ahead of it, which nothing extends.
    let row=db.query_one_raw(statement(&format!("WITH slots AS (
        SELECT r.match_id,r.generation,r.position,r.compatibility,m.lease_until,r.paused_until,m.host_id,m.ranked_epoch,r.primary_until,
            r.standby_id,r.standby_epoch,r.standby_until,clock_timestamp()-(r.paused_until-interval '5 minutes') AS paused_for,
            {STRETCH} AS stretch FROM central_identity.ranked_matches m
            JOIN central_identity.ranked_replicas r ON r.match_id=m.id WHERE m.id=$1),
        alive AS (
        SELECT assigned.leader,assigned.until_at>clock_timestamp() AS leased,
            h.seen_at>clock_timestamp()-interval '90 seconds' AS seen,
            EXISTS(SELECT 1 FROM central_identity.ranked_witnesses w WHERE w.match_id=r.match_id
             AND w.host_id=assigned.id) AS known,
            EXISTS(SELECT 1 FROM central_identity.ranked_witnesses w WHERE w.match_id=r.match_id
             AND w.host_id=assigned.id AND w.generation=r.generation) AS voted FROM slots r
        CROSS JOIN LATERAL(VALUES (true,r.host_id,r.ranked_epoch,r.primary_until),
                                  (false,r.standby_id,r.standby_epoch,r.standby_until)) assigned(leader,id,epoch,until_at)
        JOIN central_identity.ranked_hosts h ON h.host_id=assigned.id
        JOIN central_identity.gateway_approvals p ON p.gateway_id=h.host_id
        WHERE p.enabled AND p.ranked_verified AND p.ranked_epoch=assigned.epoch AND h.ranked_epoch=assigned.epoch
         AND {KEEPS_PLACE} AND h.continuity_since<=assigned.until_at-interval '45 seconds'
         ORDER BY h.host_id FOR SHARE OF h,p)
        SELECT EXISTS(SELECT 1 FROM alive WHERE leader AND leased AND seen) AS primary_live,
         EXISTS(SELECT 1 FROM alive WHERE NOT leader AND leased AND seen) AS standby_live,
         (stretch AND EXISTS(SELECT 1 FROM alive WHERE leader AND seen)) AS lead_waits,
         EXISTS(SELECT 1 FROM alive WHERE NOT leader AND known) AS standby_keeps,
         EXISTS(SELECT 1 FROM alive WHERE NOT leader AND seen) AS standby_seen,
         EXISTS(SELECT 1 FROM alive WHERE NOT leader AND voted) AS standby_voted,
         COALESCE(paused_for>=interval '{ABSENT_SECS} seconds',false) AS for_absent,
         COALESCE(paused_for>=interval '{UNREADY_SECS} seconds',false) AS for_unready,
         (lease_until<=clock_timestamp() OR COALESCE(paused_until<=clock_timestamp(),false)) AS expired FROM slots"),
        vec![id.into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
    Ok(Health {
        lead: if column(&row, "primary_live")? {
            Lead::Live
        } else if column(&row, "lead_waits")? {
            Lead::Waited
        } else {
            Lead::Gone
        },
        standby: column(&row, "standby_live")?,
        expired: column(&row, "expired")?,
        paused: if column(&row, "for_unready")? {
            Paused::ForUnready
        } else if column(&row, "for_absent")? {
            Paused::ForAbsent
        } else {
            Paused::Briefly
        },
        kept: column::<bool>(&row, "standby_keeps")?
            .then(|| {
                Ok::<_, Error>(Kept {
                    seen: column(&row, "standby_seen")?,
                    voted: column(&row, "standby_voted")?,
                })
            })
            .transpose()?,
    })
}

/// Whether the second host has voted for the agreed position in this term, so
/// many seconds ago.
async fn proven(db: &DatabaseTransaction, id: Uuid, seconds: u8) -> Result<bool, Error> {
    let row=db.query_one_raw(statement("SELECT EXISTS(SELECT 1 FROM central_identity.ranked_replicas r
      JOIN central_identity.ranked_witnesses w ON w.match_id=r.match_id AND w.generation=r.generation
       AND w.host_id=r.standby_id AND w.position=r.position AND w.chain=r.head_digest
       AND w.evidence=r.evidence WHERE r.match_id=$1 AND r.state_digest IS NOT NULL
       AND w.voted_at<=clock_timestamp()-make_interval(secs=>$2)) AS confirmed",
      vec![id.into(),f64::from(seconds).into()])).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
    column(&row, "confirmed")
}

async fn pause(db: &DatabaseTransaction, id: Uuid) -> Result<(), Error> {
    clock::suspend(db, id).await?;
    db.execute_raw(statement(
        "UPDATE central_identity.ranked_replicas SET phase='paused',
     paused_until=COALESCE(paused_until, clock_timestamp()+interval '5 minutes')
     WHERE match_id=$1 AND phase IN ('playing','preparing')",
        vec![id.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

async fn rotate(
    db: &DatabaseTransaction,
    id: Uuid,
    standby: Option<(Uuid, i64)>,
) -> Result<(), Error> {
    clock::suspend(db, id).await?;
    db.execute_raw(statement(
        "UPDATE central_identity.ranked_replicas SET generation=generation+1,
      standby_id=$2,standby_epoch=$3,standby_until=CASE WHEN $2::uuid IS NULL THEN NULL
       ELSE clock_timestamp()+interval '45 seconds' END, phase='paused',
      paused_until=COALESCE(paused_until,clock_timestamp()+interval '5 minutes') WHERE match_id=$1",
        vec![
            id.into(),
            standby.map(|(host, _)| host).into(),
            standby.map(|(_, epoch)| epoch).into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    db.execute_raw(statement(
        "DELETE FROM central_identity.gateway_sids WHERE ranked_match=$1",
        vec![id.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Give the second place, in the current generation, to a host both players
/// have approved, or empty it. The leader and its engine notice nothing.
async fn place(
    db: &DatabaseTransaction,
    id: Uuid,
    standby: Option<(Uuid, i64)>,
) -> Result<(), Error> {
    db.execute_raw(statement(
        "UPDATE central_identity.ranked_replicas SET standby_id=$2,standby_epoch=$3,
          standby_until=CASE WHEN $2::uuid IS NOT NULL THEN clock_timestamp()+interval '45 seconds' END
          WHERE match_id=$1",
        vec![
            id.into(),
            standby.map(|(host, _)| host).into(),
            standby.map(|(_, epoch)| epoch).into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// One host certifies the match by itself. It keeps the lead while its lease
/// and the players' approval of it stand and it votes in time. A host they have
/// approved before may catch up beside it, and is one of two again with its
/// first equal vote (`evidence::attest`). Nobody else is asked for: the question
/// would stop the game, and refusing it would end a running match without a
/// score.
async fn carry_on(
    db: &DatabaseTransaction,
    row: &QueryResult,
    live: &Health,
    interrupted: bool,
) -> Result<(), Error> {
    let id: Uuid = column(row, "id")?;
    let beside = match column::<Option<Uuid>>(row, "standby_id")? {
        Some(host) if live.standby && privacy::approves(db, id, host).await? => {
            Some((host, column::<i64>(row, "standby_epoch")?))
        }
        _ => None,
    };
    if !live.primary() || interrupted {
        // The right to certify alone ends with this term. Whoever leads the
        // match from here has to vote for its agreed position afresh.
        return rotate(db, id, beside).await;
    }
    if beside.is_some() {
        return Ok(());
    }
    returning(db, row).await
}

/// Fill the second place with a host that both players have approved in this
/// match, whichever it is, or empty it.
async fn returning(db: &DatabaseTransaction, row: &QueryResult) -> Result<(), Error> {
    let id: Uuid = column(row, "id")?;
    let build: Vec<u8> = column(row, "compatibility")?;
    let wanted = offers::Wanted {
        build: &build,
        voters: true,
        approved: true,
    };
    let next = offers::replacement(db, id, column(row, "host_id")?, None, &wanted).await?;
    if next.is_none() && column::<Option<Uuid>>(row, "standby_id")?.is_none() {
        return Ok(());
    }
    place(db, id, next.map(|host| (host.id, host.epoch))).await
}

/// The leader is gone, or is there and has not got ready in a pause. A second
/// host that has executed the exact certified prefix takes the lead, by the
/// players' approval of that host alone: the one that is gone may have lost its
/// own.
async fn take_over(
    db: &DatabaseTransaction,
    row: &QueryResult,
    live: &Health,
) -> Result<(), Error> {
    let id: Uuid = column(row, "id")?;
    let primary: Uuid = column(row, "host_id")?;
    let backup: Option<Uuid> = column(row, "standby_id")?;
    let leader = match backup {
        Some(host)
            if live.standby
                && proven(db, id, 0).await?
                && privacy::approves(db, id, host).await? =>
        {
            host
        }
        _ => {
            // Nobody stood beside a match on one host. Whoever was approved for
            // it may still come and prove that it knows it.
            if column::<bool>(row, "stretch")? && !live.standby && !live.waits() {
                returning(db, row).await?;
            }
            return pause(db, id).await;
        }
    };
    // A leader that is only slow stays, in the second place.
    let slow = live.primary() && privacy::approves(db, id, primary).await?;
    // Time the lost leader no longer witnessed goes back to the players. Its
    // own lease says since when, so this comes before that is overwritten.
    clock::suspend(db, id).await?;
    // The former standby has executed this exact certified prefix. Its
    // evidence, the stable game identity and both home gateways survive.
    let changed = db
        .execute_raw(statement(
            "UPDATE central_identity.ranked_matches m SET
       host_id=g.id,origin=g.origin,ranked_epoch=r.standby_epoch
       FROM central_identity.ranked_replicas r JOIN central_identity.gateways g ON g.id=r.standby_id
       WHERE r.match_id=$1 AND m.id=r.match_id",
            vec![id.into()],
        ))
        .await
        .map_err(unavailable)?;
    if changed.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    db.execute_raw(statement(
        "UPDATE central_identity.ranked_replicas SET primary_until=standby_until
      WHERE match_id=$1",
        vec![id.into()],
    ))
    .await
    .map_err(unavailable)?;
    if slow {
        return rotate(db, id, Some((primary, column(row, "ranked_epoch")?))).await;
    }
    let build: Vec<u8> = column(row, "compatibility")?;
    let wanted = offers::Wanted {
        build: &build,
        voters: true,
        approved: live.asks_nobody(db, id, leader).await?,
    };
    let next = offers::replacement(db, id, leader, Some(primary), &wanted).await?;
    rotate(db, id, next.map(|h| (h.id, h.epoch))).await
}

/// The pause has been long enough: the match goes on with its leader alone, if
/// it may be on that host ([`alone::may`]) and the players' approval of it
/// stands. The answer is whether that decided what becomes of the second place.
async fn go_on(db: &DatabaseTransaction, row: &QueryResult, live: bool) -> Result<bool, Error> {
    let id: Uuid = column(row, "id")?;
    let leader: Uuid = column(row, "host_id")?;
    if !alone::may(db, id, leader).await? || !privacy::approves(db, id, leader).await? {
        return Ok(false);
    }
    let approved = match column::<Option<Uuid>>(row, "standby_id")? {
        Some(second) => Some(privacy::approves(db, id, second).await?),
        None => None,
    };
    if alone::begin(db, id, live && approved == Some(true)).await? {
        return Ok(true);
    }
    // The leader has not voted in this term yet. It cannot while the players
    // still think about a second host, and they get no longer to do so: nobody
    // may end a running match by not answering.
    if approved == Some(false) {
        place(db, id, None).await?;
        return Ok(true);
    }
    Ok(false)
}

/// What stops a match that is being played, and a record of the hosts it stops
/// for. Whoever only catches up beside a match on one host stops nothing.
async fn stopped(
    db: &DatabaseTransaction,
    row: &QueryResult,
    live: &Health,
) -> Result<(bool, Option<Interrupted>), Error> {
    let id: Uuid = column(row, "id")?;
    let late = clock::late(db, id).await?;
    let mut why = late.then_some(Interrupted::Late);
    let mut causes = Vec::new();
    let mut hosts = vec![(column::<Uuid>(row, "host_id")?, live.primary())];
    if !column::<bool>(row, "alone")? {
        hosts.extend(column::<Option<Uuid>>(row, "standby_id")?.map(|host| (host, live.standby)));
    }
    for (host, here) in hosts {
        let approved = privacy::approves(db, id, host).await?;
        if !approved {
            why = Some(Interrupted::Unapproved);
        }
        if !here {
            causes.push((host, Cause::Gone));
        } else if !approved {
            causes.push((host, Cause::Unapproved));
        } else if late && !stops::voted(db, id, host).await? {
            causes.push((host, Cause::Late));
        }
    }
    // Both leases end within a pulse of each other when Central was away, though
    // only one may be over yet.
    let shared = causes.len() > 1
        || matches!(causes[..], [(_, Cause::Gone)]) && column::<bool>(row, "together")?;
    stops::record(db, id, &causes, shared).await?;
    Ok((!causes.is_empty(), why))
}

/// One of the two hosts has just lost its place for good. Beside a match on one
/// host that stops nothing. Otherwise the match pauses, and the other goes on
/// from the last agreed position as if this one were gone.
pub(super) async fn without(db: &DatabaseTransaction, id: Uuid) -> Result<(), Error> {
    let row = super::super::lock_match(db, id).await?;
    if column::<bool>(&row, "alone")? {
        return place(db, id, None).await;
    }
    pause(db, id).await?;
    maintain(db, &super::super::lock_match(db, id).await?).await
}

// Caller holds the match and replica locks, in that order. No observation or
// takeover on the previous generation can race certification in this transaction.
pub(super) async fn maintain(db: &DatabaseTransaction, row: &QueryResult) -> Result<(), Error> {
    let id: Uuid = column(row, "id")?;
    let phase: String = column(row, "phase")?;
    if matches!(phase.as_str(), "finished" | "void") {
        return Ok(());
    }
    if !can_maintain(db, row).await? {
        return Ok(());
    }
    let mut live = health(db, id).await?;
    if live.expired || column::<String>(row, "state")? == "void" {
        return super::super::void(db, id).await;
    }
    if phase == "disputed" {
        return Ok(());
    }
    let mut interrupted = None;
    if phase == "playing" {
        let any;
        (any, interrupted) = stopped(db, row, &live).await?;
        if any {
            // One of them may have lost its right to a place by it.
            live = health(db, id).await?;
        }
    }
    if column::<bool>(row, "alone")? {
        return carry_on(db, row, &live, interrupted.is_some()).await;
    }
    if !live.primary() {
        return take_over(db, row, &live).await;
    }
    let primary: Uuid = column(row, "host_id")?;
    let backup: Option<Uuid> = column(row, "standby_id")?;
    if live.standby {
        let second = backup.ok_or(Error::Unavailable)?;
        match interrupted {
            // Their votes stand, so either can lead while the other is asked for.
            Some(Interrupted::Unapproved) => return pause(db, id).await,
            // Both vote afresh, for a host votes once in a term.
            Some(Interrupted::Late) => {
                return rotate(db, id, Some((second, column(row, "standby_epoch")?))).await;
            }
            None => {}
        }
        // Whoever is ready goes on without the other.
        if live.paused >= Paused::ForUnready
            && !go_on(db, row, true).await?
            && proven(db, id, BEHIND_SECS).await?
        {
            return take_over(db, row, &live).await;
        }
        return Ok(());
    }
    if live.paused >= Paused::ForAbsent && go_on(db, row, false).await? {
        return Ok(());
    }
    // The second host has no lease. A host that offers the build takes the
    // place, another that has voted here only when the second is not around.
    let build: Vec<u8> = column(row, "compatibility")?;
    let wanted = offers::Wanted {
        build: &build,
        voters: !live.waits(),
        approved: live.asks_nobody(db, id, primary).await?,
    };
    let next = offers::replacement(db, id, primary, backup, &wanted).await?;
    let standby = match (next, backup, live.kept) {
        (Some(host), ..) => Some((host.id, host.epoch)),
        (None, None, _) => return pause(db, id).await,
        // Each new term costs the leader its engine. A term the second host has
        // not voted in yet waits for it as it is, for as long as the pause
        // lasts. One it has voted in ends here, because it votes once in a
        // term and has to vote afresh when it comes back.
        (None, Some(_), Some(kept)) if !kept.voted => return pause(db, id).await,
        (None, Some(host), Some(_)) => Some((host, column(row, "standby_epoch")?)),
        (None, Some(_), None) => None,
    };
    rotate(db, id, standby).await
}

pub(super) async fn pulse(db: &DatabaseTransaction, id: Uuid, role: Role) -> Result<(), Error> {
    // Only the caller's own role can extend its lease; the generic offer never can.
    // A lead that has run out stays lost, unless the match was on that host
    // alone. The second place may be waited for.
    let (field, stands) = match role {
        Role::Primary => ("primary_until", FIRST_WAITS),
        Role::Standby => ("standby_until", SECOND_WAITS),
    };
    let changed = db
        .execute_raw(statement(
            &format!(
                "UPDATE central_identity.ranked_replicas r SET
      {field}=clock_timestamp()+interval '45 seconds' WHERE r.match_id=$1 AND {stands}
      AND r.phase IN ('preparing','playing','paused')"
            ),
            vec![id.into()],
        ))
        .await
        .map_err(unavailable)?;
    if changed.rows_affected() == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}
