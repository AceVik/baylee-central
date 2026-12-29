//! The pause waits for a second host that has voted, however late it is.
use super::{
    super::{
        Error, Node, Table, api,
        game::{Game, attestation},
        r,
        recovery::{Deadline, expire, input},
    },
    NEXT, admitted, leases, listed, open, place, pulse, settle, work,
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

/// Down for longer than any lease and shorter than the pause.
pub(in super::super) async fn down(table: &Table<'_>, node: &Node) {
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.ranked_hosts SET seen_at=clock_timestamp()-interval '100 seconds' WHERE host_id=$1",
            [Uuid::from_bytes(node.id).into()],
        ))
        .await
        .unwrap();
}

/// The second host's lease ends again and again, and the leader goes on
/// pulsing: its term stays what it is.
pub(super) async fn undisturbed(
    table: &Table<'_>,
    leader: &Node,
    matched: api::Id,
    fence: r::Fence,
) {
    let held = place(table, matched).await;
    for _ in 0..4 {
        expire(table, matched, Deadline::Standby).await;
        for _ in 0..2 {
            let (r::HostResponse::Assignment {
                work: r::Work { fence: led, .. },
            }
            | r::HostResponse::AwaitingConsent { fence: led, .. }) =
                pulse(table, leader, fence).await.unwrap()
            else {
                panic!("the leader keeps the lead")
            };
            assert_eq!(led, fence);
            assert_eq!(place(table, matched).await, held);
        }
    }
}

/// The second host reads the match before its first pulse, for its engine has
/// to be there. It votes with a lease alone.
async fn back(table: &Table<'_>, live: &Game<'_>, node: &Node, fence: r::Fence) {
    let agree = attestation(fence, live.opening, 5, None);
    let early = node.host(table.store, agree.clone()).await;
    assert!(matches!(early, Err(Error::Conflict)));
    let page = node
        .host(table.store, r::HostRequest::Tail { fence, after: 0 })
        .await
        .unwrap();
    assert!(matches!(page, r::HostResponse::Page { .. }));
    let given = leases(table, fence.match_id).await.1;
    let seated = work(pulse(table, node, fence).await.unwrap());
    assert_eq!((seated.role, seated.fence), (r::Role::Standby, fence));
    assert_ne!(leases(table, fence.match_id).await.1, given);
    node.host(table.store, agree).await.unwrap();
}

/// The second host goes down just after it was heard, its lease ends twice, and
/// it comes back updated. It costs the leader one new term, and one more when
/// it is away a second time, having voted in between.
async fn second_try(table: &Table<'_>) {
    let live = open(table, 230).await;
    let matched = live.fence.match_id;
    let head = input(table, &live, 233).await;
    let mut fence = live.fence;
    for _ in 0..2 {
        expire(table, matched, Deadline::Standby).await;
        let led = work(pulse(table, live.leader, fence).await.unwrap());
        assert_eq!(led.fence.generation, fence.generation + 1);
        fence = led.fence;
        assert_eq!(
            place(table, matched).await.0,
            Some(Uuid::from_bytes(live.witness.id))
        );
        down(table, live.witness).await;
        undisturbed(table, live.leader, matched, fence).await;
        assert!(pulse(table, live.witness, fence).await.is_err());

        live.witness.ready(table.store, 2, NEXT).await;
        assert_eq!(
            listed(table, live.witness, matched).await,
            Some(r::Role::Standby)
        );
        back(table, &live, live.witness, fence).await;
        assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
        live.leader
            .host(table.store, attestation(fence, live.opening, 5, None))
            .await
            .unwrap();
        assert_eq!(table.status(matched).await.phase, r::Phase::Playing);
    }
    admitted(table, &live, fence, live.leader, 235).await;
    settle(table, &live, [live.leader, live.witness], fence, head).await;
}

/// Both hosts are away at once, as when both take a new version. The lead is
/// lost for good. The second host has played every certified input in this
/// term, so it comes back for the lead, and the other for its place.
async fn both_away(table: &Table<'_>) {
    let live = open(table, 240).await;
    let (fence, matched) = (live.fence, live.fence.match_id);
    let head = input(table, &live, 243).await;
    expire(table, matched, Deadline::Leader).await;
    expire(table, matched, Deadline::Standby).await;
    let paused = table.status(matched).await;
    assert_eq!(
        (paused.phase, paused.fence, paused.host_id),
        (r::Phase::Paused, fence, live.leader.id)
    );
    live.leader.ready(table.store, 2, NEXT).await;
    live.witness.ready(table.store, 2, NEXT).await;
    let promote = r::HostRequest::Promote { fence };
    // Neither has a lease, and only the second place gets one again.
    assert!(pulse(table, live.leader, fence).await.is_err());
    assert_eq!(listed(table, live.leader, matched).await, None);
    let early = live.witness.host(table.store, promote.clone()).await;
    assert!(early.is_err());
    back(table, &live, live.witness, fence).await;
    let led = work(live.witness.host(table.store, promote).await.unwrap());
    assert_eq!(led.role, r::Role::Primary);
    assert!(led.fence.generation > fence.generation);

    let led = work(pulse(table, live.witness, led.fence).await.unwrap());
    assert_eq!(
        place(table, matched).await.0,
        Some(Uuid::from_bytes(live.leader.id))
    );
    let agree = attestation(led.fence, live.opening, 5, None);
    work(pulse(table, live.leader, led.fence).await.unwrap());
    live.leader.host(table.store, agree.clone()).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    live.witness.host(table.store, agree).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Playing);
    admitted(table, &live, led.fence, live.witness, 245).await;
    settle(table, &live, [live.witness, live.leader], led.fence, head).await;
}

pub(super) async fn run(table: &Table<'_>) {
    second_try(table).await;
    both_away(table).await;
}
