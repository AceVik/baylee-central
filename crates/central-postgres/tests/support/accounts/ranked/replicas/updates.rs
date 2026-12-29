//! Hosts that come back updated: the build they offer changes under a running match.
use super::{
    BUILD, Node, Table, api,
    game::{Game, attestation},
    r,
    recovery::{Deadline, expire, input, stale},
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

pub(super) mod waits;

pub(super) const NEXT: r::Digest = [0xc3; 32];

/// Offers without an engine, as a host does while its own is not back yet.
async fn bare(table: &Table<'_>, node: &Node, capacity: u8) {
    table
        .store
        .ranked_host(
            super::Registered(&node.token),
            api::HostRequest::Ready { capacity },
        )
        .await
        .unwrap();
}

pub(super) async fn pulse(
    table: &Table<'_>,
    node: &Node,
    fence: r::Fence,
) -> Result<r::HostResponse, super::Error> {
    node.host(table.store, r::HostRequest::Pulse { fence })
        .await
}

#[track_caller]
pub(super) fn work(response: r::HostResponse) -> r::Work {
    let r::HostResponse::Assignment { work } = response else {
        panic!("an approved assignment, not {response:?}")
    };
    work
}

/// The roles the host is told of, match by match.
pub(super) async fn listed(table: &Table<'_>, node: &Node, matched: api::Id) -> Option<r::Role> {
    let r::HostResponse::Work { items, .. } =
        node.host(table.store, r::HostRequest::Work).await.unwrap()
    else {
        panic!("bounded assigned list")
    };
    items
        .iter()
        .find(|work| work.fence.match_id == matched)
        .map(|work| work.role)
}

/// `standby_id` and `paused_until`, which no participant reads.
pub(super) async fn place(table: &Table<'_>, matched: api::Id) -> (Option<Uuid>, Option<String>) {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT standby_id,paused_until::text FROM central_identity.ranked_replicas WHERE match_id=$1",
            [Uuid::from_bytes(matched).into()],
        ))
        .await
        .unwrap()
        .unwrap();
    (
        row.try_get("", "standby_id").unwrap(),
        row.try_get("", "paused_until").unwrap(),
    )
}

/// When the leader's lease ends, and the other host's.
async fn leases(table: &Table<'_>, matched: api::Id) -> (String, Option<String>) {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT primary_until::text,standby_until::text FROM central_identity.ranked_replicas WHERE match_id=$1",
            [Uuid::from_bytes(matched).into()],
        ))
        .await
        .unwrap()
        .unwrap();
    (
        row.try_get("", "primary_until").unwrap(),
        row.try_get("", "standby_until").unwrap(),
    )
}

/// When the match ends for want of a result.
async fn until(table: &Table<'_>, matched: api::Id) -> String {
    table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT lease_until::text FROM central_identity.ranked_matches WHERE id=$1",
            [Uuid::from_bytes(matched).into()],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "lease_until")
        .unwrap()
}

/// The host is told that it waits for the players, and nothing of the match.
async fn awaiting(table: &Table<'_>, node: &Node, fence: r::Fence, role: r::Role) {
    assert_eq!(
        pulse(table, node, fence).await.unwrap(),
        r::HostResponse::AwaitingConsent { fence, role }
    );
}

pub(super) async fn approve(table: &Table<'_>, matched: api::Id) {
    for (_, player) in table.seats {
        super::privacy::approve_all(table.store, player, matched).await;
    }
}

/// The match's record names this host among those that have voted in it.
async fn remembered(table: &Table<'_>, matched: api::Id, node: &Node) {
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.ranked_witnesses(match_id,generation,position,host_id,chain,evidence)
             VALUES ($1,1,0,$2,decode(repeat('00',32),'hex'),'{}')",
            [
                Uuid::from_bytes(matched).into(),
                Uuid::from_bytes(node.id).into(),
            ],
        ))
        .await
        .unwrap();
}

/// A pair on the old build, led by `second`. No other host has room.
pub(super) async fn pair(table: &Table<'_>) {
    table.sibling.ready(table.store, 0, BUILD).await;
    table.outsider.ready(table.store, 0, BUILD).await;
    table.first.ready(table.store, 2, BUILD).await;
    table.second.ready(table.store, 2, BUILD).await;
    // All have been up for longer than a lease, so that one can end here at once.
    table
        .db
        .execute_unprepared(
            "UPDATE central_identity.ranked_hosts SET continuity_since=continuity_since-interval '5 minutes'",
        )
        .await
        .unwrap();
}

pub(super) async fn open<'a>(table: &'a Table<'_>, key: u16) -> Game<'a> {
    pair(table).await;
    let live = Game::open(table, key).await;
    assert_eq!(live.leader.id, table.second.id);
    live
}

async fn admitted(table: &Table<'_>, live: &Game<'_>, fence: r::Fence, host: &Node, sid: u8) {
    for (seat, offset) in live.seats.iter().zip(0..) {
        table
            .store
            .gateway_grant_scoped(
                *seat,
                &[host.origin],
                true,
                central_api::wire::GatewayPurpose::Ranked,
                super::super::id(sid + offset),
                Some(fence),
            )
            .await
            .unwrap();
        table
            .seat(seat, r::SeatRequest::RelayRoute { fence })
            .await
            .unwrap();
    }
}

/// A draw: a win would widen the players' gap until the queue keeps them apart.
async fn settle(
    table: &Table<'_>,
    live: &Game<'_>,
    [leader, standby]: [&Node; 2],
    fence: r::Fence,
    head: r::Head,
) {
    let result = attestation(fence, head, 8, Some(api::Outcome::Draw));
    leader.host(table.store, result.clone()).await.unwrap();
    assert_eq!(table.receipt_count(live.fence.match_id).await, 0);
    standby.host(table.store, result).await.unwrap();
    assert_eq!(
        table.status(live.fence.match_id).await.phase,
        r::Phase::Finished
    );
    assert_eq!(table.receipt_count(live.fence.match_id).await, 2);
}

/// Both hosts update within their leases. The match ends with its result.
async fn within_the_lease(table: &Table<'_>) {
    let live = open(table, 170).await;
    let (fence, matched) = (live.fence, live.fence.match_id);
    for (node, role) in [
        (live.leader, r::Role::Primary),
        (live.witness, r::Role::Standby),
    ] {
        bare(table, node, 2).await;
        assert_eq!(listed(table, node, matched).await, Some(role));
        node.ready(table.store, 2, NEXT).await;
        assert_eq!(listed(table, node, matched).await, Some(role));
        let kept = work(pulse(table, node, fence).await.unwrap());
        assert_eq!(
            (kept.fence, kept.role, kept.phase, kept.compatibility),
            (fence, role, r::Phase::Playing, BUILD)
        );
    }
    admitted(table, &live, fence, live.leader, 175).await;
    // One host's word that it has no such seat ends nothing here: the leases decide.
    let ends = until(table, matched).await;
    let refused = table
        .store
        .ranked_seat_answered(live.seats[0].into(), matched, false)
        .await;
    assert_eq!((refused, until(table, matched).await), (Ok(()), ends));
    let head = input(table, &live, 177).await;
    settle(table, &live, [live.leader, live.witness], fence, head).await;
}

/// The leader is away for longer than its lease and returns on another build,
/// which only this match's own record lets it back in for.
async fn after_the_lease(table: &Table<'_>) {
    let live = open(table, 180).await;
    let matched = live.fence.match_id;
    let head = input(table, &live, 183).await;
    live.leader.ready(table.store, 0, BUILD).await;
    expire(table, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.host_id, status.phase),
        (live.witness.id, r::Phase::Paused)
    );
    // One owner never fills both places, not even with a host that once voted here.
    remembered(table, matched, &table.sibling).await;
    table.sibling.ready(table.store, 2, NEXT).await;
    // Nor does a host that offers another build and never played this match.
    table.outsider.ready(table.store, 2, NEXT).await;
    pulse(table, live.witness, status.fence).await.unwrap();
    assert_eq!(place(table, matched).await.0, None);

    live.leader.ready(table.store, 2, NEXT).await;
    let led = work(pulse(table, live.witness, status.fence).await.unwrap());
    assert_eq!(led.role, r::Role::Primary);
    assert!(led.fence.generation > status.fence.generation);
    assert_eq!(
        place(table, matched).await.0,
        Some(Uuid::from_bytes(live.leader.id))
    );
    stale(table, &live, head).await;
    let back = work(pulse(table, live.leader, led.fence).await.unwrap());
    assert_eq!((back.role, back.fence), (r::Role::Standby, led.fence));
    // Neither place carries an old vote over: the new term is agreed on afresh.
    let agree = attestation(led.fence, live.opening, 5, None);
    live.leader.host(table.store, agree.clone()).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    live.witness.host(table.store, agree).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Playing);
    admitted(table, &live, led.fence, live.witness, 185).await;
    settle(table, &live, [live.witness, live.leader], led.fence, head).await;
}

/// The leader returns without the match's engine and never pulses. The pause
/// keeps its place, and that costs the new leader no further term: two in all,
/// one to take over and one to seat it. The first deadline of the pause stands.
async fn without_the_engine(table: &Table<'_>) {
    let live = open(table, 190).await;
    let matched = live.fence.match_id;
    let returned = Some(Uuid::from_bytes(live.leader.id));
    live.leader.ready(table.store, 2, NEXT).await;
    expire(table, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!(status.host_id, live.witness.id);
    let deadline = place(table, matched).await.1;
    assert!(deadline.is_some());
    let led = work(pulse(table, live.witness, status.fence).await.unwrap());
    assert_eq!(place(table, matched).await, (returned, deadline.clone()));

    waits::undisturbed(table, live.witness, matched, led.fence).await;
    // Nor does another host that has voted here take the place from it.
    remembered(table, matched, &table.outsider).await;
    table.outsider.ready(table.store, 2, NEXT).await;
    waits::undisturbed(table, live.witness, matched, led.fence).await;
    assert_eq!(led.fence.generation, live.fence.generation + 2);
    assert_eq!(place(table, matched).await, (returned, deadline.clone()));
    // It does once the first is not around.
    waits::down(table, live.leader).await;
    let other = Some(Uuid::from_bytes(table.outsider.id));
    pulse(table, live.witness, led.fence).await.unwrap();
    assert_eq!(place(table, matched).await, (other, deadline));

    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
    table.outsider.ready(table.store, 0, BUILD).await;
}

/// A host that offers the build takes the place, and the pause does not wait for
/// it before its first vote: without its lease or the build it is out. The one
/// that has voted is asked again.
async fn not_a_voter(table: &Table<'_>) {
    let live = open(table, 205).await;
    let matched = live.fence.match_id;
    let place_of = |node: &Node| Some(Uuid::from_bytes(node.id));
    expire(table, matched, Deadline::Standby).await;
    let mut fence = work(pulse(table, live.leader, live.fence).await.unwrap()).fence;
    for expired in [true, false] {
        table.outsider.ready(table.store, 2, BUILD).await;
        expire(table, matched, Deadline::Standby).await;
        let r::HostResponse::AwaitingConsent { fence: next, .. } =
            pulse(table, live.leader, fence).await.unwrap()
        else {
            panic!("a new operator needs both players' approval")
        };
        assert_eq!(place(table, matched).await.0, place_of(&table.outsider));
        pulse(table, &table.outsider, next).await.unwrap();
        if expired {
            table.outsider.ready(table.store, 0, BUILD).await;
            expire(table, matched, Deadline::Standby).await;
        } else {
            table.outsider.ready(table.store, 0, NEXT).await;
        }
        assert!(pulse(table, &table.outsider, next).await.is_err());
        live.witness.ready(table.store, 2, NEXT).await;
        fence = work(pulse(table, live.leader, next).await.unwrap()).fence;
        assert_eq!(place(table, matched).await.0, place_of(live.witness));
    }
    // The pause waits for a verified host alone.
    waits::undisturbed(table, live.leader, matched, fence).await;
    let tail = || r::HostRequest::Tail { fence, after: 0 };
    live.witness.host(table.store, tail()).await.unwrap();
    super::super::verify(table.db, live.witness.id, false).await;
    assert!(live.witness.host(table.store, tail()).await.is_err());
    assert!(pulse(table, live.witness, fence).await.is_err());
    super::super::verify(table.db, live.witness.id, true).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

/// The old leader is back by its vote, and its terms change. It pulses while it
/// waits for the players' approval, as a host does before it has an engine, and
/// that does not hold the place against a host that offers the build.
async fn without_approval(table: &Table<'_>) {
    let live = open(table, 210).await;
    let matched = live.fence.match_id;
    live.leader.ready(table.store, 2, NEXT).await;
    expire(table, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    let fence = work(pulse(table, live.witness, status.fence).await.unwrap()).fence;
    let returned = Some(Uuid::from_bytes(live.leader.id));
    assert_eq!(place(table, matched).await.0, returned);

    super::privacy::terms(table.store, live.leader, "after-update").await;
    let given = leases(table, matched).await.1;
    awaiting(table, live.leader, fence, r::Role::Standby).await;
    assert_eq!(leases(table, matched).await.1, given);
    approve(table, matched).await;
    work(pulse(table, live.leader, fence).await.unwrap());
    let held = leases(table, matched).await.1;
    assert_ne!(held, given);
    // Nor does it lose the place because the other host waits for approval.
    super::privacy::terms(table.store, live.witness, "after-update").await;
    awaiting(table, live.leader, fence, r::Role::Standby).await;
    assert_ne!(leases(table, matched).await.1, held);
    approve(table, matched).await;

    // They have more than its lease, while no other host offers the build.
    super::privacy::terms(table.store, live.leader, "at-minute-two").await;
    waits::undisturbed(table, live.witness, matched, fence).await;
    let over = leases(table, matched).await.1;
    awaiting(table, live.leader, fence, r::Role::Standby).await;
    assert_eq!(leases(table, matched).await.1, over);
    approve(table, matched).await;
    assert_eq!(
        listed(table, live.leader, matched).await,
        Some(r::Role::Standby)
    );
    work(pulse(table, live.leader, fence).await.unwrap());
    assert_ne!(leases(table, matched).await.1, over);

    // One that does is asked first.
    super::privacy::terms(table.store, live.leader, "once-more").await;
    awaiting(table, live.leader, fence, r::Role::Standby).await;
    expire(table, matched, Deadline::Standby).await;
    table.outsider.ready(table.store, 2, BUILD).await;
    let r::HostResponse::AwaitingConsent { fence, role } =
        pulse(table, live.witness, fence).await.unwrap()
    else {
        panic!("a new operator needs both players' approval")
    };
    assert_eq!(role, r::Role::Primary);
    assert_eq!(
        place(table, matched).await.0,
        Some(Uuid::from_bytes(table.outsider.id))
    );

    // The new host waits for its approval and offers the build: it keeps its place.
    let given = leases(table, matched).await;
    awaiting(table, &table.outsider, fence, r::Role::Standby).await;
    assert_ne!(leases(table, matched).await.1, given.1);
    // A leader on another build whose terms change as well keeps the lead: the
    // pause is the players' time to approve it, and ends the match without.
    live.witness.ready(table.store, 2, NEXT).await;
    super::privacy::terms(table.store, live.witness, "once-more").await;
    awaiting(table, live.witness, fence, r::Role::Primary).await;
    assert_ne!(leases(table, matched).await.0, given.0);
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
    table.outsider.ready(table.store, 0, BUILD).await;
}

/// The old leader loses its grant, gets a new one and returns on another build.
/// Its vote has it asked, and the players decide about it as about a new host.
async fn granted_again(table: &Table<'_>) {
    let live = open(table, 220).await;
    let matched = live.fence.match_id;
    let head = input(table, &live, 223).await;
    live.leader.ready(table.store, 0, BUILD).await;
    expire(table, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!(status.host_id, live.witness.id);

    for granted in [false, true] {
        super::super::verify(table.db, live.leader.id, granted).await;
    }
    live.leader.ready(table.store, 2, NEXT).await;
    assert!(pulse(table, live.leader, live.fence).await.is_err());
    let r::HostResponse::AwaitingConsent { fence, .. } =
        pulse(table, live.witness, status.fence).await.unwrap()
    else {
        panic!("a new grant needs both players' approval")
    };
    assert_eq!(
        place(table, matched).await.0,
        Some(Uuid::from_bytes(live.leader.id))
    );
    super::privacy::private(table, live.leader, fence, r::Role::Standby).await;
    let given = leases(table, matched).await.1;
    awaiting(table, live.leader, fence, r::Role::Standby).await;
    assert_eq!(leases(table, matched).await.1, given);

    approve(table, matched).await;
    let back = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((back.role, back.compatibility), (r::Role::Standby, BUILD));
    let agree = attestation(fence, live.opening, 5, None);
    live.leader.host(table.store, agree.clone()).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    live.witness.host(table.store, agree).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Playing);
    admitted(table, &live, fence, live.witness, 225).await;
    settle(table, &live, [live.witness, live.leader], fence, head).await;
}

/// New matches pair on the new build at once. One that has no game yet has
/// nothing to carry over and keeps to the build it was given for.
async fn before_the_game(table: &Table<'_>) {
    pair(table).await;
    table.first.ready(table.store, 2, NEXT).await;
    table.second.ready(table.store, 2, NEXT).await;
    let matched = table.start_pair(200).await.match_id;
    let status = table.status(matched).await;
    assert_eq!(status.phase, r::Phase::Preparing);
    for (_, player) in table.seats {
        super::privacy::approve_all(table.store, player, matched).await;
    }
    let leader = table.host(status.host_id);
    let given = work(pulse(table, leader, status.fence).await.unwrap());
    assert_eq!(given.compatibility, NEXT);
    leader.ready(table.store, 2, BUILD).await;
    assert!(pulse(table, leader, status.fence).await.is_err());
    assert_eq!(listed(table, leader, matched).await, None);
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

pub(super) async fn run(table: &Table<'_>) {
    // The earlier cases have used most of an hour's searches.
    table
        .db
        .execute_unprepared(
            "UPDATE central_identity.ranked_tickets SET created_at=created_at-interval '1 hour'",
        )
        .await
        .unwrap();
    before_the_game(table).await;
    without_the_engine(table).await;
    without_approval(table).await;
    not_a_voter(table).await;
    within_the_lease(table).await;
    waits::run(table).await;
    after_the_lease(table).await;
    granted_again(table).await;
    pair(table).await;
}
