//! Allocate verified capacity under the same locks for ordinary games, mirrored
//! games and standby replacements. The operator of the official host is NULL.
use super::{Error, Host, column, statement, stops, unavailable};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

const OFFERS: &str = "SELECT h.host_id,g.origin,g.owner_id,h.ranked_epoch,h.compatibility,
   load.games::float8 / NULLIF(h.capacity,0) AS pressure,load.games,h.seen_at
 FROM central_identity.ranked_hosts h JOIN central_identity.gateways g ON g.id=h.host_id
 JOIN central_identity.gateway_approvals p ON p.gateway_id=g.id
 CROSS JOIN LATERAL (SELECT (
    (SELECT count(*) FROM central_identity.ranked_matches m WHERE m.host_id=h.host_id
        AND m.ranked_epoch=h.ranked_epoch AND m.state IN ('reserved','playing')
        AND m.lease_until>clock_timestamp() AND (m.created_at>=h.continuity_since OR EXISTS
         (SELECT 1 FROM central_identity.ranked_replicas r WHERE r.match_id=m.id))) +
    (SELECT count(*) FROM central_identity.ranked_replicas r
        JOIN central_identity.ranked_matches m ON m.id=r.match_id WHERE r.standby_id=h.host_id
        AND r.standby_epoch=h.ranked_epoch AND m.state IN ('reserved','playing')
        AND m.lease_until>clock_timestamp())) AS games) load
 WHERE h.capacity>load.games AND p.enabled AND p.ranked_verified AND p.ranked_epoch=h.ranked_epoch
   AND h.seen_at>clock_timestamp()-interval '90 seconds'";

/// True unless an update of Central waits for the matches to end (migration
/// 000083, `docs/gateways/ranked.md` §"While an update waits"). Asked for a new match only:
/// a running one gets its standby all the same. The installer asks for minutes
/// at a time, so a row that says more is none of its own and holds nothing up.
const OPEN: &str = "NOT EXISTS (SELECT 1 FROM central_identity.ranked_pause u
   WHERE u.paused_until>clock_timestamp() AND u.paused_until<clock_timestamp()+interval '1 hour')";

/// Both players approved host `h` for match `$4`, under the grant and the terms
/// it has now. The checks of every disclosure and vote stay as they are
/// (`privacy`); this only keeps a host that would fail them from being chosen.
const APPROVED: &str = "(SELECT count(*) FROM central_identity.ranked_host_permissions q
   LEFT JOIN LATERAL (SELECT version,digest FROM central_identity.gateway_terms WHERE audience=g.origin
     ORDER BY published_at DESC,version DESC LIMIT 1) t ON true
   WHERE q.match_id=$4 AND q.host_id=h.host_id AND q.allowed AND q.epoch=h.ranked_epoch AND q.origin=g.origin
     AND q.version IS NOT DISTINCT FROM t.version AND q.digest IS NOT DISTINCT FROM t.digest)=2";

/// Host `h` has not stopped the match of replica `r` too often.
const WELCOME: &str = stops::welcome!();

const ORDER: &str = "pressure,games,seen_at DESC,host_id";

/// The one host of a match between the accounts `$a` and `$b`, out of `offers`.
/// First one that belongs to neither of them. Then one with the build that the
/// home gateways of both offer, so that a match does not go to an older host
/// than its players use: of both, for the home of one alone would let that
/// player choose the host. Then as everywhere else. These are preferences:
/// where none is better, any host in `offers` will do.
fn single(offers: &str, [a, b]: [u8; 2]) -> String {
    format!(
        "WITH offers AS ({offers}),
          home AS (SELECT DISTINCT ON (s.account_id) s.account_id,h.compatibility
            FROM central_identity.sessions s
            JOIN central_identity.gateway_sids k ON k.session_digest=s.digest AND k.purpose='admit'
            LEFT JOIN central_identity.gateways g ON g.origin=k.stream AND g.deleted_at IS NULL
            LEFT JOIN central_identity.ranked_hosts h ON h.host_id=g.id
            WHERE s.account_id IN (${a},${b}) AND s.kind='native' AND s.expires_at>clock_timestamp()
            ORDER BY s.account_id,k.created_at DESC,k.sid)
         SELECT host_id FROM offers ORDER BY COALESCE(owner_id IN (${a},${b}),false),
          COALESCE(compatibility=(SELECT x.compatibility FROM home x JOIN home y
            ON x.account_id<y.account_id AND x.compatibility=y.compatibility),false) DESC,
          {ORDER} LIMIT 1"
    )
}

pub(in crate::accounts::ranked) struct Allocation {
    pub(in crate::accounts::ranked) primary: Host,
    pub(in crate::accounts::ranked) replica: Option<(Host, Vec<u8>)>,
}

fn host(row: &QueryResult) -> Result<Host, Error> {
    Ok(Host {
        id: column(row, "host_id")?,
        epoch: column(row, "ranked_epoch")?,
        origin: column(row, "origin")?,
    })
}

// All allocators lock capacities in host UUID order, then re-read committed
// reservations in a new statement. A busy slot can be retried on the next poll.
async fn lock(
    db: &DatabaseTransaction,
    first: Uuid,
    second: Option<Uuid>,
) -> Result<Vec<QueryResult>, Error> {
    let ids = || vec![first.into(), second.into()];
    let locked = db
        .query_all_raw(statement(
            "SELECT h.host_id FROM central_identity.ranked_hosts h
         JOIN central_identity.gateways g ON g.id=h.host_id
         JOIN central_identity.gateway_approvals p ON p.gateway_id=h.host_id
         WHERE h.host_id IN ($1,$2) ORDER BY h.host_id
         FOR UPDATE OF h SKIP LOCKED FOR SHARE OF p,g SKIP LOCKED",
            ids(),
        ))
        .await
        .map_err(unavailable)?;
    if locked.len() != 1 + usize::from(second.is_some()) {
        return Ok(Vec::new());
    }
    db.query_all_raw(statement(
        &format!(
            "{OFFERS} AND h.host_id IN ($1,$2)
         ORDER BY (h.host_id=$1) DESC"
        ),
        ids(),
    ))
    .await
    .map_err(unavailable)
}

/// Two hosts of one build and two owners for a match between `players`, else one
/// ([`single`]). Of the hosts of a build Central's own comes first, then those
/// that belong to neither player, then the players' own (`whose`: 0, 1, 2). The
/// first two of them are its pair, and the first leads. Between builds the better
/// leader decides, then the better second host.
pub(in crate::accounts::ranked) async fn allocate(
    db: &DatabaseTransaction,
    replicated: bool,
    players: [Uuid; 2],
) -> Result<Option<Allocation>, Error> {
    let pick = if replicated {
        let offers = format!("{OFFERS} AND {OPEN} AND h.compatibility IS NOT NULL");
        let single = single(&offers, [1, 2]);
        format!("WITH offers AS ({offers}),
          owners AS (SELECT DISTINCT ON (compatibility,owner_id) *,
              CASE WHEN owner_id IS NULL THEN 0 WHEN owner_id IN ($1,$2) THEN 2 ELSE 1 END AS whose
              FROM offers ORDER BY compatibility,owner_id,{ORDER}),
          ranked AS (SELECT *,row_number() OVER w AS r,first_value(whose) OVER w AS leader FROM owners
              WINDOW w AS (PARTITION BY compatibility ORDER BY whose,{ORDER})),
          build AS (SELECT compatibility FROM ranked WHERE r=2 ORDER BY leader,whose,{ORDER} LIMIT 1)
          SELECT host_id FROM (
             SELECT host_id,r FROM ranked JOIN build USING(compatibility) WHERE r<=2
             UNION ALL SELECT host_id,1 FROM ({single}) one WHERE NOT EXISTS(SELECT 1 FROM build)) chosen ORDER BY r")
    } else {
        single(&format!("{OFFERS} AND {OPEN}"), [1, 2])
    };
    let selected = db
        .query_all_raw(statement(&pick, players.map(Into::into).to_vec()))
        .await
        .map_err(unavailable)?;
    let Some(first) = selected.first() else {
        return Ok(None);
    };
    let second = selected
        .get(1)
        .map(|r| column::<Uuid>(r, "host_id"))
        .transpose()?;
    let rows = lock(db, column(first, "host_id")?, second).await?;
    if !open(db).await? {
        return Ok(None);
    }
    match rows.as_slice() {
        [primary]
            if second.is_none()
                && (!replicated
                    || column::<Option<Vec<u8>>>(primary, "compatibility")?.is_some()) =>
        {
            Ok(Some(Allocation {
                primary: host(primary)?,
                replica: None,
            }))
        }
        [primary, standby] if replicated => {
            let build: Option<Vec<u8>> = column(primary, "compatibility")?;
            let Some(build) = build else { return Ok(None) };
            if column::<Option<Vec<u8>>>(standby, "compatibility")?.as_ref() != Some(&build)
                || column::<Option<Uuid>>(primary, "owner_id")?
                    == column::<Option<Uuid>>(standby, "owner_id")?
            {
                return Ok(None);
            }
            Ok(Some(Allocation {
                primary: host(primary)?,
                replica: Some((host(standby)?, build)),
            }))
        }
        _ => Ok(None),
    }
}

/// Whether a new match may be made, read again once the host is locked: the
/// installer writes its pause under a lock that waits for whoever holds a host,
/// so a match it does not count afterwards is not made.
async fn open(db: &DatabaseTransaction) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(&format!("SELECT 1 WHERE {OPEN}"), vec![]))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// The hosts that could take one more match with an AI seat and still keep
/// `$1` slots, offering a compatibility digest when `compatible`.
fn room(compatible: bool) -> String {
    format!(
        "{OFFERS} AND {OPEN} AND h.capacity - load.games > $1{}",
        if compatible {
            " AND h.compatibility IS NOT NULL"
        } else {
            ""
        }
    )
}

/// Whether some host could take a match with an AI seat and keep `reserve`
/// slots, read without a lock: a cheap check before the AIs' locks are
/// taken, which [`allocate_single`] makes again under the host's.
pub(in crate::accounts::ranked) async fn room_single(
    db: &DatabaseTransaction,
    compatible: bool,
    reserve: i16,
) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            &format!("{} LIMIT 1", room(compatible)),
            vec![reserve.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// One host for a match with an AI seat, never a pair (`docs/play/ai-matches.md`
/// section 3): it must keep `reserve` slots free for people after this match,
/// and offer a compatibility digest when the person's ticket is `replicable`.
/// The reserve is checked again once the host is locked.
pub(in crate::accounts::ranked) async fn allocate_single(
    db: &DatabaseTransaction,
    compatible: bool,
    reserve: i16,
    [a, b]: [Uuid; 2],
) -> Result<Option<Host>, Error> {
    let room = room(compatible);
    let Some(first) = db
        .query_one_raw(statement(
            &single(&room, [2, 3]),
            vec![reserve.into(), a.into(), b.into()],
        ))
        .await
        .map_err(unavailable)?
    else {
        return Ok(None);
    };
    let id: Uuid = column(&first, "host_id")?;
    if lock(db, id, None).await?.len() != 1 {
        return Ok(None);
    }
    db.query_one_raw(statement(
        &format!("{room} AND h.host_id = $2"),
        vec![reserve.into(), id.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|row| host(&row))
    .transpose()
}

/// Whether the host offers this match's build now.
pub(super) async fn offered(db: &DatabaseTransaction, id: Uuid, host: Uuid) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            "SELECT 1 FROM central_identity.ranked_replicas r JOIN central_identity.ranked_hosts h
              ON h.compatibility=r.compatibility WHERE r.match_id=$1 AND h.host_id=$2",
            vec![id.into(), host.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// Whether the host has voted in this match, so that it has run its build.
async fn voted(db: &DatabaseTransaction, id: Uuid, host: Uuid) -> Result<bool, Error> {
    Ok(db
        .query_one_raw(statement(
            "SELECT 1 FROM central_identity.ranked_witnesses WHERE match_id=$1 AND host_id=$2 LIMIT 1",
            vec![id.into(), host.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some())
}

/// Which host may take an empty second place.
pub(super) struct Wanted<'a> {
    /// It offers this build, the match's own.
    pub(super) build: &'a [u8],
    /// Or it has voted in this very match, and may have been updated since.
    pub(super) voters: bool,
    /// Only one that both players have approved in this match, by the terms it
    /// has now.
    pub(super) approved: bool,
}

/// The host for the empty place beside `primary`. It has another owner than the
/// primary and needs both players' consent. One that cannot run the build after
/// all does not pulse, and leaves the place to the next that offers it.
pub(super) async fn replacement(
    db: &DatabaseTransaction,
    id: Uuid,
    primary: Uuid,
    exclude: Option<Uuid>,
    wanted: &Wanted<'_>,
) -> Result<Option<Host>, Error> {
    let (build, voters) = (wanted.build, wanted.voters);
    let pick = format!(
        "{OFFERS} AND (h.compatibility=$1 OR $5 AND EXISTS (SELECT 1 FROM central_identity.ranked_witnesses w
         WHERE w.match_id=$4 AND w.host_id=h.host_id)) AND h.host_id<>$2 AND h.host_id IS DISTINCT FROM $3
       AND h.seen_at>clock_timestamp()-interval '45 seconds' AND g.owner_id IS DISTINCT FROM
        (SELECT owner_id FROM central_identity.gateways WHERE id=$2) AND (NOT $6 OR {APPROVED})
       AND EXISTS (SELECT 1 FROM central_identity.ranked_replicas r WHERE r.match_id=$4 AND {WELCOME})
       ORDER BY (h.compatibility IS NOT DISTINCT FROM $1) DESC,{ORDER} LIMIT 1"
    );
    let row = db
        .query_one_raw(statement(
            &pick,
            vec![
                build.to_vec().into(),
                primary.into(),
                exclude.into(),
                id.into(),
                voters.into(),
                wanted.approved.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    let Some(row) = row else { return Ok(None) };
    let locked = lock(db, column(&row, "host_id")?, None).await?;
    let Some(row) = locked.first() else {
        return Ok(None);
    };
    if column::<Option<Vec<u8>>>(row, "compatibility")?.as_deref() != Some(build)
        && !(voters && voted(db, id, column(row, "host_id")?).await?)
    {
        return Ok(None);
    }
    let independent = db
        .query_one_raw(statement(
            "SELECT id FROM central_identity.gateways
        WHERE id=$1 AND owner_id IS DISTINCT FROM $2::uuid FOR SHARE SKIP LOCKED",
            vec![
                primary.into(),
                column::<Option<Uuid>>(row, "owner_id")?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    if independent.is_none() {
        return Ok(None);
    }
    host(row).map(Some)
}
