//! A match that goes on with one host. The cases carry the names of the table in
//! `docs/ranked-replication-assurance.md` §"Who is missing, and what happens".
//! Only the fixture moves the leases, the beginning of a pause and the wait of an
//! input; whatever follows from them traverses the runtime role.
use super::{
    BUILD, Error, Node, Table, apart, api,
    game::{Game, attestation},
    privacy, r,
    recovery::{Deadline, expire, stale},
    updates::{NEXT, approve, listed, open, place, pulse, waits::down, work},
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value, prelude::Uuid};

mod abuse;
mod again;
mod disagree;
mod homes;
mod late;
mod owners;
mod races;

/// One stretch on one host: its generation, the host, from and until where.
type Stretch = (i64, api::Id, i64, Option<i64>);

async fn rows(table: &Table<'_>, sql: &str, matched: api::Id) -> Vec<sea_orm::QueryResult> {
    table
        .db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            [Uuid::from_bytes(matched).into()],
        ))
        .await
        .unwrap()
}

/// What the match's record says of its time on one host.
async fn record(table: &Table<'_>, matched: api::Id) -> Vec<Stretch> {
    rows(
        table,
        "SELECT generation,host_id,from_position,until_position FROM central_identity.ranked_alone
         WHERE match_id=$1 ORDER BY id",
        matched,
    )
    .await
    .iter()
    .map(|row| {
        (
            row.try_get("", "generation").unwrap(),
            row.try_get::<Uuid>("", "host_id").unwrap().into_bytes(),
            row.try_get("", "from_position").unwrap(),
            row.try_get("", "until_position").unwrap(),
        )
    })
    .collect()
}

/// For which hosts the match has had to stop, and in which generation.
async fn stops(table: &Table<'_>, matched: api::Id) -> Vec<(i64, api::Id)> {
    let sql = "SELECT generation,host_id FROM central_identity.ranked_stops
               WHERE match_id=$1 ORDER BY id";
    rows(table, sql, matched)
        .await
        .iter()
        .map(|row| {
            (
                row.try_get("", "generation").unwrap(),
                row.try_get::<Uuid>("", "host_id").unwrap().into_bytes(),
            )
        })
        .collect()
}

/// Why the match has had to stop for whom, whether that says nothing about the
/// host, and whom it contradicted.
type Stop = (api::Id, String, bool, Option<api::Id>);

async fn causes(table: &Table<'_>, matched: api::Id) -> Vec<Stop> {
    let sql = "SELECT host_id,cause,shared,against_id FROM central_identity.ranked_stops
               WHERE match_id=$1 ORDER BY id";
    rows(table, sql, matched)
        .await
        .iter()
        .map(|row| {
            let host = |name| row.try_get::<Option<Uuid>>("", name).unwrap();
            (
                host("host_id").unwrap().into_bytes(),
                row.try_get("", "cause").unwrap(),
                row.try_get("", "shared").unwrap(),
                host("against_id").map(Uuid::into_bytes),
            )
        })
        .collect()
}

/// The pause that the match is in began so many seconds ago.
async fn paused_for(table: &Table<'_>, matched: api::Id, seconds: i32) {
    let changed = table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.ranked_replicas
             SET paused_until=clock_timestamp()+interval '5 minutes'-make_interval(secs=>$2)
             WHERE match_id=$1 AND phase='paused'",
            [
                Uuid::from_bytes(matched).into(),
                Value::from(f64::from(seconds)),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1, "the match is paused");
}

/// A host that is gone: it is not heard any more and its lease is over.
async fn gone(table: &Table<'_>, node: &Node, matched: api::Id, role: Deadline) {
    down(table, node).await;
    expire(table, matched, role).await;
}

/// Every vote of the match is so many seconds older.
async fn voted_ago(table: &Table<'_>, matched: api::Id, seconds: i32) {
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.ranked_witnesses SET voted_at=voted_at-make_interval(secs=>$2)
             WHERE match_id=$1",
            [
                Uuid::from_bytes(matched).into(),
                Value::from(f64::from(seconds)),
            ],
        ))
        .await
        .unwrap();
}

fn generation(fence: r::Fence) -> i64 {
    i64::try_from(fence.generation).unwrap()
}

/// The leader's vote for `head`, which every position before the result gets.
async fn vote(table: &Table<'_>, node: &Node, fence: r::Fence, head: r::Head) -> Result<(), Error> {
    node.host(table.store, attestation(fence, head, 5, None))
        .await
        .map(|_| ())
}

/// The next input of the first seat: both players and the leader are heard, and
/// Central takes it.
async fn input(
    table: &Table<'_>,
    live: &Game<'_>,
    fence: r::Fence,
    leader: &Node,
    at: r::Head,
) -> r::Head {
    for player in live.seats {
        let request = r::SeatRequest::Presence {
            fence,
            connected: true,
        };
        table.seat(player, request).await.unwrap();
    }
    leader
        .host(table.store, r::HostRequest::Presence { fence, attached: 3 })
        .await
        .unwrap();
    let command_id = super::super::id(u8::try_from(at.position).unwrap() + 1);
    let body = r::CommandBytes::new(vec![0x61, 0x07]).unwrap();
    let next = at
        .next(fence.match_id, command_id, r::Source::Seat0, &body)
        .unwrap();
    assert_eq!(
        table
            .seat(
                live.seats[0],
                r::SeatRequest::Submit {
                    fence,
                    expected: at,
                    command_id,
                    body,
                },
            )
            .await
            .unwrap(),
        r::SeatResponse::Receipt {
            command_id,
            position: next.position,
        }
    );
    next
}

/// The match goes on: `head` is agreed, and the players are told of this many
/// hosts and asked for nothing.
async fn agreed(table: &Table<'_>, matched: api::Id, head: r::Head, hosts: &[&Node]) {
    let status = table.status(matched).await;
    assert_eq!((status.phase, status.head), (r::Phase::Playing, head));
    assert_eq!(status.consent, r::ConsentState::Ready);
    let (_, told) = privacy::offers(table.store, table.seats[0].1, matched).await;
    assert_eq!(
        told.iter()
            .map(|host| host.host.host_id)
            .collect::<Vec<_>>(),
        hosts.iter().map(|host| host.id).collect::<Vec<_>>()
    );
}

/// Two hosts have agreed on the opening, the second is gone for good, and the
/// leader goes on by itself.
async fn left_alone<'a>(table: &'a Table<'_>, key: u16) -> (Game<'a>, r::Fence) {
    let live = open(table, key).await;
    let matched = live.fence.match_id;
    gone(table, live.witness, matched, Deadline::Standby).await;
    let fence = work(pulse(table, live.leader, live.fence).await.unwrap()).fence;
    vote(table, live.leader, fence, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    let led = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((led.fence, led.phase), (fence, r::Phase::Playing));
    (live, fence)
}

/// The second host is gone and no other is there. Thirty seconds into the pause,
/// and not before, the leader certifies by itself, once it has voted in the new
/// term. The match is rated, and its record says from where one host confirmed it.
async fn second_gone_neutral_leader(table: &Table<'_>) {
    let live = open(table, 48).await;
    let matched = live.fence.match_id;
    gone(table, live.witness, matched, Deadline::Standby).await;
    let led = work(pulse(table, live.leader, live.fence).await.unwrap());
    let fence = led.fence;
    assert_eq!(led.phase, r::Phase::Paused);
    // However long it takes: without the leader's vote there is nothing to go on from.
    paused_for(table, matched, 200).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    vote(table, live.leader, fence, live.opening).await.unwrap();
    paused_for(table, matched, 25).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(record(table, matched).await, []);

    paused_for(table, matched, 30).await;
    let led = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((led.fence, led.phase), (fence, r::Phase::Playing));
    assert_eq!(place(table, matched).await, (None, None));
    agreed(table, matched, live.opening, &[live.leader]).await;
    let stretch = (generation(fence), live.leader.id, 0, None);
    assert_eq!(record(table, matched).await, [stretch]);

    let head = input(table, &live, fence, live.leader, live.opening).await;
    // Nothing of the term before counts, nor does the way of a match that never
    // had a second host, for either of the two.
    stale(table, &live, head).await;
    assert!(vote(table, live.witness, live.fence, head).await.is_err());
    assert!(vote(table, live.witness, fence, head).await.is_err());
    assert_eq!(table.status(matched).await.head, live.opening);
    vote(table, live.leader, fence, head).await.unwrap();
    agreed(table, matched, head, &[live.leader]).await;

    let last = input(table, &live, fence, live.leader, head).await;
    assert_eq!(table.receipt_count(matched).await, 0);
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    live.leader.host(table.store, result).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Finished);
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await, [stretch]);
    let stopped = (generation(live.fence), live.witness.id);
    assert_eq!(stops(table, matched).await, [stopped]);
}

/// The lost host comes back beside the running game. It is one of two again with
/// its first vote for the agreed position, and not before.
async fn host_returns_beside_a_lone_leader(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 51).await;
    let (matched, back) = (fence.match_id, live.witness);
    let first = input(table, &live, fence, live.leader, live.opening).await;
    vote(table, live.leader, fence, first).await.unwrap();

    back.ready(table.store, 2, NEXT).await;
    let led = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((led.fence, led.phase), (fence, r::Phase::Playing));
    assert_eq!(listed(table, back, matched).await, Some(r::Role::Standby));
    // The game goes on beside it, and nobody is told of it or asked for it.
    agreed(table, matched, first, &[live.leader]).await;
    let seated = work(pulse(table, back, fence).await.unwrap());
    assert_eq!((seated.role, seated.head), (r::Role::Standby, first));
    vote(table, back, fence, live.opening).await.unwrap();
    let second = input(table, &live, fence, live.leader, first).await;
    vote(table, live.leader, fence, second).await.unwrap();
    // It is behind: what it says of an earlier position does not make two.
    vote(table, back, fence, first).await.unwrap();
    let alone = (generation(fence), live.leader.id, 0, None);
    assert_eq!(record(table, matched).await, [alone]);
    vote(table, back, fence, second).await.unwrap();
    let ended = (generation(fence), live.leader.id, 0, Some(2));
    assert_eq!(record(table, matched).await, [ended]);
    agreed(table, matched, second, &[live.leader, back]).await;

    let last = input(table, &live, fence, live.leader, second).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    live.leader.host(table.store, result.clone()).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 0, "two again");
    back.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await, [ended]);
}

/// The leader is the one that is gone. The other takes over, goes on alone and
/// is lost as well. It may come back within the pause, which its return does not
/// lengthen, and only a fresh vote lets it go on. When it is lost again the
/// first is there: it proves that it knows the match, and leads it.
async fn leader_gone_and_two_takeovers(table: &Table<'_>) {
    let live = open(table, 54).await;
    let matched = live.fence.match_id;
    let (first, second) = (live.leader, live.witness);
    gone(table, first, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.host_id),
        (r::Phase::Paused, second.id)
    );
    let one = status.fence;
    vote(table, second, one, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, second, one).await.unwrap();
    agreed(table, matched, live.opening, &[second]).await;
    let head = input(table, &live, one, second, live.opening).await;
    vote(table, second, one, head).await.unwrap();

    gone(table, second, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    let two = status.fence;
    assert_eq!(
        (status.phase, status.host_id, two.generation),
        (r::Phase::Paused, second.id, one.generation + 1)
    );
    let deadline = place(table, matched).await.1;
    second.ready(table.store, 2, NEXT).await;
    assert_eq!(listed(table, second, matched).await, Some(r::Role::Primary));
    // It reads the match for its engine before it has a lease, and votes with one.
    let tail = r::HostRequest::Tail {
        fence: two,
        after: 0,
    };
    second.host(table.store, tail).await.unwrap();
    assert!(vote(table, second, two, head).await.is_err());
    assert!(pulse(table, second, one).await.is_err());
    work(pulse(table, second, two).await.unwrap());
    vote(table, second, two, head).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(place(table, matched).await.1, deadline);
    paused_for(table, matched, 30).await;
    pulse(table, second, two).await.unwrap();
    agreed(table, matched, head, &[second]).await;

    gone(table, second, matched, Deadline::Leader).await;
    let three = table.status(matched).await.fence;
    first.ready(table.store, 2, NEXT).await;
    let deadline = place(table, matched).await.1;
    assert_eq!(table.status(matched).await.fence, three);
    assert_eq!(listed(table, first, matched).await, Some(r::Role::Standby));
    let promote = |fence| r::HostRequest::Promote { fence };
    pulse(table, first, three).await.unwrap();
    // The position that one host had certified is proven anew before it leads.
    assert!(first.host(table.store, promote(three)).await.is_err());
    vote(table, first, three, head).await.unwrap();
    let led = work(first.host(table.store, promote(three)).await.unwrap());
    assert_eq!((led.role, led.phase), (r::Role::Primary, r::Phase::Paused));
    assert_eq!(place(table, matched).await.1, deadline);
    let four = led.fence;
    assert!(vote(table, second, three, head).await.is_err());
    vote(table, first, four, head).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, first, four).await.unwrap();
    agreed(table, matched, head, &[first]).await;
    assert_eq!(
        record(table, matched).await,
        [
            (generation(one), second.id, 0, Some(1)),
            (generation(two), second.id, 1, Some(1)),
            (generation(four), first.id, 1, None),
        ]
    );
    let result = attestation(
        four,
        input(table, &live, four, first, head).await,
        8,
        Some(api::Outcome::Draw),
    );
    first.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// Both are gone: the five minutes of the pause, then no score.
async fn both_gone(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 57).await;
    let matched = fence.match_id;
    gone(table, live.leader, matched, Deadline::Leader).await;
    let paused = table.status(matched).await;
    assert_eq!(paused.phase, r::Phase::Paused);
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    live.leader.ready(table.store, 2, BUILD).await;
    assert!(pulse(table, live.leader, paused.fence).await.is_err());
    assert_eq!(table.receipt_count(matched).await, 0);
}

/// A match two hosts never agreed to begin has nothing to go on from. Another
/// host may still be asked for, and the question stands as long as the pause.
async fn no_agreed_opening(table: &Table<'_>) {
    super::updates::pair(table).await;
    let matched = table.start_pair(60).await.match_id;
    approve(table, matched).await;
    let status = table.status(matched).await;
    let leader = table.host(status.host_id);
    let other = if leader.id == table.first.id {
        &table.second
    } else {
        &table.first
    };
    gone(table, other, matched, Deadline::Standby).await;
    let r::HostResponse::Assignment { work: led } =
        pulse(table, leader, status.fence).await.unwrap()
    else {
        panic!("the leader keeps its lead")
    };
    assert_eq!(led.phase, r::Phase::Paused);
    paused_for(table, matched, 200).await;
    pulse(table, leader, led.fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(record(table, matched).await, []);

    paused_for(table, matched, 40).await;
    table.outsider.ready(table.store, 2, BUILD).await;
    let asked = Some(Uuid::from_bytes(table.outsider.id));
    let fence = table.status(matched).await.fence;
    assert_eq!(place(table, matched).await.0, asked);
    paused_for(table, matched, 200).await;
    pulse(table, leader, fence).await.unwrap();
    assert_eq!(place(table, matched).await.0, asked);
    table.outsider.ready(table.store, 0, BUILD).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
}

/// The decision time the first seat has spent on its question, in milliseconds.
async fn thinking(table: &Table<'_>, matched: api::Id) -> i64 {
    rows(
        table,
        "SELECT (convert_from(checkpoint,'UTF8')::jsonb->'thinking_ms'->>0)::bigint AS ms
         FROM central_identity.ranked_clocks WHERE match_id=$1",
        matched,
    )
    .await[0]
        .try_get("", "ms")
        .unwrap()
}

/// Sets one number of the match's clock, as an expression over its checkpoint.
async fn clock(table: &Table<'_>, matched: api::Id, path: &str, value: &str) {
    let sql = format!(
        "UPDATE central_identity.ranked_clocks SET checkpoint=convert_to(jsonb_set(
         convert_from(checkpoint,'UTF8')::jsonb,'{path}',({value})::text::jsonb)::text,'UTF8')
         WHERE match_id=$1"
    );
    let id = Uuid::from_bytes(matched).into();
    let changed = table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            [id],
        ))
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1);
}

/// The players get back the time the lost host no longer witnessed, whichever of
/// the two it was, and none runs in the pause.
async fn clocks(table: &Table<'_>) {
    for (key, lost) in [(63, Deadline::Leader), (66, Deadline::Standby)] {
        let live = open(table, key).await;
        let matched = live.fence.match_id;
        table.status(matched).await;
        clock(table, matched, "{thinking_ms,0}", "100000").await;
        // Its last sign of life was 46 seconds ago: the lease and one more.
        expire(table, matched, lost).await;
        assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
        let left = thinking(table, matched).await;
        assert!((40_000..=56_000).contains(&left), "{left}");
        table.status(matched).await;
        assert_eq!(thinking(table, matched).await, left);
        expire(table, matched, Deadline::Recovery).await;
        assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    }
}

/// A player's time ends with Central's receipt, however long the hosts take to
/// certify the input, whether they are two or one.
async fn receipts(table: &Table<'_>) {
    let two = open(table, 33).await;
    held(table, &two, two.fence, &[two.leader, two.witness]).await;
    let (one, fence) = left_alone(table, 36).await;
    held(table, &one, fence, &[one.leader]).await;
}

async fn held(table: &Table<'_>, live: &Game<'_>, fence: r::Fence, hosts: &[&Node]) {
    const EARLIER: &str = "(convert_from(checkpoint,'UTF8')::jsonb->>'sample')::bigint-10000";
    let matched = fence.match_id;
    let head = input(table, live, fence, hosts[0], live.opening).await;
    let spent = thinking(table, matched).await;
    clock(table, matched, "{sample}", EARLIER).await;
    let view = table.status(matched).await.clock.unwrap();
    assert!(!view.running);
    assert_eq!(thinking(table, matched).await, spent);
    for host in hosts {
        vote(table, host, fence, head).await.unwrap();
    }
    assert_eq!(table.status(matched).await.head, head);
    // Both engines say that the question is the same: its time goes on.
    clock(table, matched, "{sample}", EARLIER).await;
    let view = table.status(matched).await.clock.unwrap();
    assert!(view.running);
    assert!(thinking(table, matched).await >= spent + 10_000);
    let last = input(table, live, fence, hosts[0], head).await;
    for host in hosts {
        let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
        host.host(table.store, result).await.unwrap();
    }
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// Whose gateway a host is from now on.
async fn belongs(table: &Table<'_>, node: &Node, owner: api::Id) {
    let changed = table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.gateways SET owner_id=$2 WHERE id=$1",
            [
                Uuid::from_bytes(node.id).into(),
                Uuid::from_bytes(owner).into(),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1);
}

/// The host belongs to neither player again.
async fn neutral(table: &Table<'_>, node: &Node) {
    let operator = usize::from(node.id == table.second.id);
    belongs(table, node, table.operators[operator]).await;
}

pub(super) async fn run(table: &Table<'_>) {
    // Neither host is a player's, unless a case says so.
    belongs(table, &table.first, table.operators[0]).await;
    belongs(table, &table.second, table.operators[1]).await;
    // The earlier cases have used most of an hour's searches.
    let hour = "UPDATE central_identity.ranked_tickets SET created_at=created_at-interval '1 hour'";
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| second_gone_neutral_leader(table)).await;
    apart(|| host_returns_beside_a_lone_leader(table)).await;
    apart(|| leader_gone_and_two_takeovers(table)).await;
    apart(|| both_gone(table)).await;
    apart(|| no_agreed_opening(table)).await;
    apart(|| clocks(table)).await;
    apart(|| receipts(table)).await;
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| again::run(table)).await;
    apart(|| abuse::run(table)).await;
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| owners::run(table)).await;
    apart(|| late::run(table)).await;
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| disagree::run(table)).await;
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| races::run(table)).await;
    belongs(table, &table.first, table.seats[0].0).await;
    belongs(table, &table.second, table.seats[1].0).await;
    table.db.execute_unprepared(hour).await.unwrap();
    apart(|| homes::run(table)).await;
    apart(|| super::updates::pair(table)).await;
}
