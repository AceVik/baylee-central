//! Hosts that are there and do not do their part: a vote that does not come, a
//! leader that does not get ready, and how often a match stops for one host.
use super::{
    super::{
        BUILD, Node, Table, api,
        game::{Game, attestation},
        privacy, r,
        recovery::{Deadline, expire},
        updates::{listed, open, place, pulse, work},
    },
    agreed, belongs, causes, clock, generation, gone, input, left_alone, paused_for, record, stops,
    vote, voted_ago,
};
use sea_orm::{ConnectionTrait, prelude::Uuid};

/// The open input has waited for so many seconds more.
async fn waited(table: &Table<'_>, matched: api::Id, seconds: i32) {
    // Whoever looks after the match first notes since when it waits.
    table.status(matched).await;
    let since =
        format!("(convert_from(checkpoint,'UTF8')::jsonb->>'held_since')::bigint-{seconds}000");
    clock(table, matched, "{held_since}", &since).await;
}

/// Both hosts vote for the agreed position in a new term, and play goes on.
async fn resumes(table: &Table<'_>, live: &Game<'_>, fence: r::Fence) {
    resume_at(table, live, fence, live.opening).await;
}

async fn resume_at(table: &Table<'_>, live: &Game<'_>, fence: r::Fence, head: r::Head) {
    for host in [live.leader, live.witness] {
        pulse(table, host, fence).await.unwrap();
        vote(table, host, fence, head).await.unwrap();
    }
    assert_eq!(table.status(fence.match_id).await.phase, r::Phase::Playing);
}

/// An input waits until the match stops. `there` finds it so by a pulse.
async fn overdue(table: &Table<'_>, there: &Node, fence: r::Fence) -> r::Fence {
    let matched = fence.match_id;
    waited(table, matched, 30).await;
    pulse(table, there, fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Playing);
    waited(table, matched, 15).await;
    pulse(table, there, fence).await.unwrap();
    let status = table.status(matched).await;
    assert_eq!(status.phase, r::Phase::Paused);
    status.fence
}

/// The second host is heard all the time and leaves an input without its vote.
/// After 45 seconds the match stops for a new term, in which both vote afresh:
/// one long computation costs a host nothing more, and the input has its whole
/// time again when play goes on. The third time the host has no place in the
/// match any more, and the leader goes on as without a second host.
async fn vote_missing_of_the_second(table: &Table<'_>) {
    let live = open(table, 318).await;
    let (leader, silent, matched) = (live.leader, live.witness, live.fence.match_id);
    let head = input(table, &live, live.fence, leader, live.opening).await;
    let mut fence = live.fence;
    let mut expected = Vec::new();
    for _ in 0..2 {
        vote(table, leader, fence, head).await.unwrap();
        // The silent host's own pulse is as good as any to notice it.
        let next = overdue(table, silent, fence).await;
        expected.push((generation(fence), silent.id));
        assert_eq!(next.generation, fence.generation + 1);
        assert_eq!(stops(table, matched).await, expected);
        fence = next;
        assert_eq!(listed(table, silent, matched).await, Some(r::Role::Standby));
        resumes(table, &live, fence).await;
    }
    vote(table, leader, fence, head).await.unwrap();
    waited(table, matched, 45).await;
    let last = pulse(table, silent, fence).await.unwrap();
    assert_eq!(last, r::HostResponse::Done, "it has no place any more");
    expected.push((generation(fence), silent.id));
    assert_eq!(stops(table, matched).await, expected);
    let fence = table.status(matched).await.fence;
    assert!(pulse(table, silent, fence).await.is_err());
    assert_eq!(listed(table, silent, matched).await, None);

    vote(table, leader, fence, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, leader, fence).await.unwrap();
    agreed(table, matched, live.opening, &[leader]).await;
    vote(table, leader, fence, head).await.unwrap();
    // Both players have approved it, it has voted here, and it is not taken back.
    silent.ready(table.store, 2, BUILD).await;
    pulse(table, leader, fence).await.unwrap();
    assert_eq!(place(table, matched).await.0, None);
    agreed(table, matched, head, &[leader]).await;
    let last = input(table, &live, fence, leader, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    leader.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// The leader is the one that leaves an input without its vote. The third time
/// the second host takes over at once, without waiting for a lease to end, and
/// goes on alone: unless it belongs to a player.
async fn vote_missing_of_the_leader(table: &Table<'_>) {
    let live = open(table, 321).await;
    let (silent, second, matched) = (live.leader, live.witness, live.fence.match_id);
    let head = input(table, &live, live.fence, silent, live.opening).await;
    let mut fence = live.fence;
    for _ in 0..2 {
        vote(table, second, fence, head).await.unwrap();
        let next = overdue(table, silent, fence).await;
        assert_eq!(next.generation, fence.generation + 1);
        assert_eq!(table.status(matched).await.host_id, silent.id);
        fence = next;
        resumes(table, &live, fence).await;
    }
    vote(table, second, fence, head).await.unwrap();
    waited(table, matched, 45).await;
    let last = pulse(table, silent, fence).await.unwrap();
    assert_eq!(last, r::HostResponse::Done, "it has no place any more");
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.host_id, status.fence.generation),
        (r::Phase::Paused, second.id, fence.generation + 1)
    );
    let fence = status.fence;
    assert!(vote(table, silent, fence, live.opening).await.is_err());
    vote(table, second, fence, live.opening).await.unwrap();
    belongs(table, second, table.seats[1].0).await;
    paused_for(table, matched, 200).await;
    pulse(table, second, fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(place(table, matched).await.0, None);
    belongs(table, second, table.operators[0]).await;
    pulse(table, second, fence).await.unwrap();
    agreed(table, matched, live.opening, &[second]).await;
    vote(table, second, fence, head).await.unwrap();
    let last = input(table, &live, fence, second, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    second.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// Neither votes. That says nothing about either of them, but an input neither
/// gets through holds the players: after the third time at the same position
/// nobody is left.
async fn vote_missing_of_both(table: &Table<'_>) {
    let live = open(table, 324).await;
    let matched = live.fence.match_id;
    input(table, &live, live.fence, live.leader, live.opening).await;
    let mut fence = live.fence;
    for _ in 0..2 {
        fence = overdue(table, live.leader, fence).await;
        resumes(table, &live, fence).await;
    }
    waited(table, matched, 45).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(stops(table, matched).await.len(), 6);
    for host in [live.leader, live.witness] {
        let fence = table.status(matched).await.fence;
        assert!(pulse(table, host, fence).await.is_err());
    }
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

/// The match is on one host, and that one leaves an input without its vote. It
/// has the pause to vote afresh and then goes on alone again. A host that only
/// catches up beside it is late with nothing.
async fn vote_missing_of_a_lone_leader(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 327).await;
    let (matched, leader, back) = (fence.match_id, live.leader, live.witness);
    back.ready(table.store, 2, BUILD).await;
    pulse(table, leader, fence).await.unwrap();
    let head = input(table, &live, fence, leader, live.opening).await;
    let next = overdue(table, leader, fence).await;
    assert_eq!(
        stops(table, matched).await,
        [
            (generation(live.fence), back.id),
            (generation(fence), leader.id)
        ]
    );
    gone(table, back, matched, Deadline::Standby).await;
    let next = work(pulse(table, leader, next).await.unwrap()).fence;
    vote(table, leader, next, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, leader, next).await.unwrap();
    agreed(table, matched, live.opening, &[leader]).await;
    let result = attestation(next, head, 8, Some(api::Outcome::Draw));
    leader.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await.len(), 2);
}

/// Both are there after a stop, and only the second host has voted. A minute
/// into the pause and 45 seconds after its vote it leads, and the first keeps a
/// place beside it. That one is the first to vote now and does not get the lead
/// back for it: the other has its 45 seconds. With both votes there are two of
/// them again. The deadline of the pause stands.
async fn leader_not_ready(table: &Table<'_>) {
    let live = open(table, 330).await;
    let (slow, ready, matched) = (live.leader, live.witness, live.fence.match_id);
    expire(table, matched, Deadline::Standby).await;
    let fence = work(pulse(table, slow, live.fence).await.unwrap()).fence;
    pulse(table, ready, fence).await.unwrap();
    vote(table, ready, fence, live.opening).await.unwrap();
    for (pause, vote) in [(55, 45), (60, -15)] {
        paused_for(table, matched, pause).await;
        voted_ago(table, matched, vote).await;
        let led = work(pulse(table, slow, fence).await.unwrap());
        assert_eq!((led.role, led.fence), (r::Role::Primary, fence));
    }
    voted_ago(table, matched, 15).await;
    let deadline = place(table, matched).await.1;
    let led = work(pulse(table, slow, fence).await.unwrap());
    assert_eq!(led.role, r::Role::Standby);
    assert_eq!(led.fence.generation, fence.generation + 1);
    let kept = Some(Uuid::from_bytes(slow.id));
    assert_eq!(place(table, matched).await, (kept, deadline));
    let fence = led.fence;
    // It took longer to get ready in a pause, which does not count as a stop.
    assert_eq!(stops(table, matched).await.len(), 1);
    vote(table, slow, fence, live.opening).await.unwrap();
    pulse(table, ready, fence).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    vote(table, ready, fence, live.opening).await.unwrap();
    agreed(table, matched, live.opening, &[ready, slow]).await;

    // Its approval lapses, and nobody answers. The other has voted in this term,
    // so after a minute it leads, and the question is gone.
    privacy::terms(table.store, ready, "while-leading").await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.fence, status.consent),
        (r::Phase::Paused, fence, r::ConsentState::Needed)
    );
    voted_ago(table, matched, 45).await;
    paused_for(table, matched, 60).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.host_id, status.fence.generation),
        (slow.id, fence.generation + 1)
    );
    assert_eq!(status.consent, r::ConsentState::Ready);
    assert_eq!(place(table, matched).await.0, None);
    vote(table, slow, status.fence, live.opening).await.unwrap();
    pulse(table, slow, status.fence).await.unwrap();
    agreed(table, matched, live.opening, &[slow]).await;
    expire(table, matched, Deadline::Leader).await;
    table.status(matched).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
}

/// It does not matter why the match stops for a host. This one is gone twice and
/// comes back each time. The third time its return is too late.
async fn third_stop(table: &Table<'_>) {
    let live = open(table, 333).await;
    let (leader, flighty, matched) = (live.leader, live.witness, live.fence.match_id);
    let mut fence = live.fence;
    for round in 1..=3 {
        expire(table, matched, Deadline::Standby).await;
        fence = work(pulse(table, leader, fence).await.unwrap()).fence;
        assert_eq!(stops(table, matched).await.len(), round);
        flighty.ready(table.store, 2, BUILD).await;
        pulse(table, leader, fence).await.unwrap();
        let taken_back = place(table, matched).await.0.is_some();
        assert_eq!(taken_back, round < 3);
        if taken_back {
            resumes(table, &live, fence).await;
        }
    }
    assert!(pulse(table, flighty, fence).await.is_err());
    vote(table, leader, fence, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, leader, fence).await.unwrap();
    agreed(table, matched, live.opening, &[leader]).await;
    expire(table, matched, Deadline::Leader).await;
    table.status(matched).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
}

/// A stop for both at once counts for neither when the match has moved on, for
/// it may have been Central that was away. Here it happens three times, twice
/// with an input open and once with both leases over, to a second host that has
/// two stops of its own. It has its place all the same, until the third of its
/// own.
async fn stopped_together(table: &Table<'_>) {
    let live = open(table, 351).await;
    let (leader, second, matched) = (live.leader, live.witness, live.fence.match_id);
    let mut fence = live.fence;
    let mut head = live.opening;
    let mut next = input(table, &live, fence, leader, head).await;
    for _ in 0..2 {
        vote(table, leader, fence, next).await.unwrap();
        fence = overdue(table, leader, fence).await;
        resumes(table, &live, fence).await;
    }
    for _ in 0..2 {
        fence = overdue(table, leader, fence).await;
        resume_at(table, &live, fence, head).await;
        for host in [leader, second] {
            vote(table, host, fence, next).await.unwrap();
        }
        agreed(table, matched, next, &[leader, second]).await;
        head = next;
        next = input(table, &live, fence, leader, head).await;
    }
    // Central is back after a minute, and neither has a lease any more.
    expire(table, matched, Deadline::Leader).await;
    expire(table, matched, Deadline::Standby).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    assert_eq!(stops(table, matched).await.len(), 2 + 3 * 2);
    // The second place waits for its host, which leads with its vote. The first
    // host has the other place then, and it is two of them again.
    for host in [leader, second] {
        host.ready(table.store, 2, BUILD).await;
    }
    fence = table.status(matched).await.fence;
    pulse(table, second, fence).await.unwrap();
    vote(table, second, fence, head).await.unwrap();
    assert_eq!(table.status(matched).await.host_id, second.id);
    fence = table.status(matched).await.fence;
    let beside = Some(Uuid::from_bytes(leader.id));
    assert_eq!(place(table, matched).await.0, beside);
    resume_at(table, &live, fence, head).await;
    agreed(table, matched, head, &[second, leader]).await;

    vote(table, leader, fence, next).await.unwrap();
    waited(table, matched, 45).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.host_id),
        (r::Phase::Paused, leader.id)
    );
    assert!(pulse(table, second, status.fence).await.is_err());
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
}

/// Central was away for three quarters of a minute. One lease is over and the
/// other has a second left, for each host pulses in its own time. That counts for
/// neither host. A host whose lease ends long before the other's was away itself.
async fn leases_end_together(table: &Table<'_>) {
    let live = open(table, 390).await;
    let matched = live.fence.match_id;
    for (left, shared) in [("1 second", true), ("10 seconds", false)] {
        table
            .db
            .execute_unprepared(&format!(
                "UPDATE central_identity.ranked_replicas SET
                  primary_until=clock_timestamp()+interval '{left}',
                  standby_until=clock_timestamp()-interval '1 second' WHERE match_id='{}'",
                Uuid::from_bytes(matched)
            ))
            .await
            .unwrap();
        let status = table.status(matched).await;
        assert_eq!(status.phase, r::Phase::Paused);
        let gone = (live.witness.id, "gone".to_owned(), shared, None);
        assert_eq!(causes(table, matched).await.last(), Some(&gone));
        live.witness.ready(table.store, 2, BUILD).await;
        let fence = work(pulse(table, live.leader, status.fence).await.unwrap()).fence;
        resumes(table, &live, fence).await;
    }
    assert_eq!(stops(table, matched).await.len(), 2);
    expire(table, matched, Deadline::Leader).await;
    expire(table, matched, Deadline::Standby).await;
    table.status(matched).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
}

pub(super) async fn run(table: &Table<'_>) {
    vote_missing_of_the_second(table).await;
    vote_missing_of_the_leader(table).await;
    vote_missing_of_both(table).await;
    vote_missing_of_a_lone_leader(table).await;
    leader_not_ready(table).await;
    third_stop(table).await;
    stopped_together(table).await;
    leases_end_together(table).await;
}
