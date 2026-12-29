//! Whose gateway is left. One that belongs to a player decides nothing alone;
//! Central's own belongs to nobody.
use super::{
    super::{
        Node, Table, Token, api,
        game::{Game, attestation},
        r,
        recovery::{Deadline, expire},
        updates::{NEXT, open, place, pulse, work},
    },
    BUILD, agreed, belongs, gone, input, paused_for, record, vote,
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

/// Both players see the same: the match is paused and asks them for nothing.
async fn both_wait(table: &Table<'_>, matched: api::Id, consent: r::ConsentState) {
    for (_, player) in table.seats {
        let request = r::SeatRequest::Status { match_id: matched };
        let r::SeatResponse::Status { status } = table.seat(player, request).await.unwrap() else {
            panic!("seat status")
        };
        assert_eq!((status.phase, status.consent), (r::Phase::Paused, consent));
        assert!(status.clock.is_none_or(|clock| !clock.running));
    }
}

/// The second host is gone, and the one that is left belongs to either player.
/// Nothing goes on, however long the pause has lasted. Another host is asked for
/// until its end, and the question does not lapse. Then the match is unrated.
async fn second_gone_players_leader(table: &Table<'_>) {
    for (seat, key) in [(0, 306), (1, 309)] {
        let live = open(table, key).await;
        let (leader, matched) = (live.leader, live.fence.match_id);
        belongs(table, leader, table.seats[seat].0).await;
        gone(table, live.witness, matched, Deadline::Standby).await;
        let fence = work(pulse(table, leader, live.fence).await.unwrap()).fence;
        vote(table, leader, fence, live.opening).await.unwrap();
        for seconds in [30, 60, 200] {
            paused_for(table, matched, seconds).await;
            pulse(table, leader, fence).await.unwrap();
            both_wait(table, matched, r::ConsentState::Ready).await;
        }
        assert_eq!(record(table, matched).await, []);

        table.outsider.ready(table.store, 2, BUILD).await;
        let asked = Some(Uuid::from_bytes(table.outsider.id));
        for seconds in [200, 290] {
            paused_for(table, matched, seconds).await;
            pulse(table, leader, table.status(matched).await.fence)
                .await
                .unwrap();
            assert_eq!(place(table, matched).await.0, asked);
            both_wait(table, matched, r::ConsentState::Needed).await;
        }
        table.outsider.ready(table.store, 0, BUILD).await;
        expire(table, matched, Deadline::Recovery).await;
        assert_eq!(table.status(matched).await.phase, r::Phase::Void);
        assert_eq!(table.receipt_count(matched).await, 0);
        assert_eq!(record(table, matched).await, []);
        belongs(table, leader, table.operators[1]).await;
    }
}

/// The leader is gone and the second host belongs to a player. It takes the lead
/// and certifies nothing by itself. When the first comes back within the pause
/// there are two again, and the match goes on to its result.
async fn leader_gone_players_second(table: &Table<'_>) {
    let live = open(table, 312).await;
    let (second, matched) = (live.witness, live.fence.match_id);
    belongs(table, second, table.seats[0].0).await;
    gone(table, live.leader, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.host_id),
        (r::Phase::Paused, second.id)
    );
    vote(table, second, status.fence, live.opening)
        .await
        .unwrap();
    paused_for(table, matched, 200).await;
    pulse(table, second, status.fence).await.unwrap();
    both_wait(table, matched, r::ConsentState::Ready).await;
    assert_eq!(record(table, matched).await, []);

    live.leader.ready(table.store, 2, NEXT).await;
    let fence = work(pulse(table, second, status.fence).await.unwrap()).fence;
    pulse(table, live.leader, fence).await.unwrap();
    for host in [second, live.leader] {
        vote(table, host, fence, live.opening).await.unwrap();
    }
    agreed(table, matched, live.opening, &[second, live.leader]).await;
    let last = input(table, &live, fence, second, live.opening).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    for host in [second, live.leader] {
        assert_eq!(table.receipt_count(matched).await, 0);
        host.host(table.store, result.clone()).await.unwrap();
    }
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await, []);
    belongs(table, second, table.operators[0]).await;
}

/// The gateway of this host is Central's own while `play` runs. There is one of
/// those, so the one that an earlier suite has left behind steps aside.
pub(super) async fn as_central(table: &Table<'_>, node: &Node, play: impl AsyncFnOnce(&Node)) {
    let id = Uuid::from_bytes(node.id);
    let sql = |text: &str| Statement::from_sql_and_values(DbBackend::Postgres, text, [id.into()]);
    let aside = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.gateways SET official=false,owner_id=$1,
              credential_digest=sha256('aside'),heartbeat_digest=sha256('aside too')
             WHERE official RETURNING id",
            [Uuid::from_bytes(table.operators[0]).into()],
        ))
        .await
        .unwrap();
    let kept = table
        .db
        .query_one_raw(sql(
            "SELECT owner_id,credential_digest,heartbeat_digest FROM central_identity.gateways WHERE id=$1",
        ))
        .await
        .unwrap()
        .unwrap();
    table
        .db
        .execute_raw(sql(
            "UPDATE central_identity.gateways SET official=true,owner_id=NULL,credential_digest=NULL,
             heartbeat_digest=NULL WHERE id=$1",
        ))
        .await
        .unwrap();
    let official = Node {
        id: node.id,
        origin: node.origin,
        token: Token::generate().unwrap(),
        official: true,
    };
    Box::pin(play(&official)).await;
    let digest = |name: &str| kept.try_get::<Vec<u8>>("", name).unwrap().into();
    let changed = table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.gateways SET official=false,owner_id=$2,credential_digest=$3,
             heartbeat_digest=$4 WHERE id=$1",
            [
                id.into(),
                kept.try_get::<Uuid>("", "owner_id").unwrap().into(),
                digest("credential_digest"),
                digest("heartbeat_digest"),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1);
    if let Some(aside) = aside {
        let id: Uuid = aside.try_get("", "id").unwrap();
        table
            .db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "UPDATE central_identity.gateways SET official=true,owner_id=NULL,credential_digest=NULL,
                 heartbeat_digest=NULL WHERE id=$1",
                [id.into()],
            ))
            .await
            .unwrap();
    }
}

/// It has voted for the opening in this term, and the match goes on with it alone
/// to a result that is rated.
async fn ends_alone(table: &Table<'_>, live: &Game<'_>, host: &Node, fence: r::Fence) {
    let matched = fence.match_id;
    vote(table, host, fence, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, host, fence).await.unwrap();
    agreed(table, matched, live.opening, &[host]).await;
    let last = input(table, live, fence, host, live.opening).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    host.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// Central's own gateway is left. Whoever runs it may well be playing: it has no
/// owner to compare with a player, by a constraint of the table, and goes on.
async fn second_gone_official_leader(table: &Table<'_>) {
    let live = open(table, 315).await;
    let matched = live.fence.match_id;
    as_central(table, live.leader, async |official| {
        gone(table, live.witness, matched, Deadline::Standby).await;
        let fence = work(pulse(table, official, live.fence).await.unwrap()).fence;
        ends_alone(table, &live, official, fence).await;
    })
    .await;
}

/// The same when it is the second host, takes over and has nobody beside it.
async fn leader_gone_official_second(table: &Table<'_>) {
    let live = open(table, 354).await;
    let matched = live.fence.match_id;
    as_central(table, live.witness, async |official| {
        gone(table, live.leader, matched, Deadline::Leader).await;
        let status = table.status(matched).await;
        assert_eq!(status.host_id, official.id);
        ends_alone(table, &live, official, status.fence).await;
    })
    .await;
}

pub(super) async fn run(table: &Table<'_>) {
    second_gone_players_leader(table).await;
    leader_gone_players_second(table).await;
    second_gone_official_leader(table).await;
    leader_gone_official_second(table).await;
}
