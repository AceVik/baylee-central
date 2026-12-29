//! What a host or a player could try, and what comes of it.
use super::{
    super::{
        Error, Table, api,
        game::attestation,
        privacy, r,
        recovery::{Deadline, expire},
        updates::{listed, open, place, pulse, work},
    },
    BUILD, agreed, generation, gone, input, left_alone, paused_for, record, stops, vote,
};
use sea_orm::prelude::Uuid;

/// The host that comes back has another result for what the leader certified by
/// itself. Neither is believed.
async fn votes_differ_after_a_return(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 69).await;
    let (matched, back) = (fence.match_id, live.witness);
    let head = input(table, &live, fence, live.leader, live.opening).await;
    vote(table, live.leader, fence, head).await.unwrap();
    back.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    let other = attestation(fence, head, 6, None);
    back.host(table.store, other).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Disputed);
    assert!(vote(table, live.leader, fence, head).await.is_err());
    paused_until_nothing(table, matched).await;
}

/// A dispute or a pause runs out, and nothing was rated.
async fn paused_until_nothing(table: &Table<'_>, matched: api::Id) {
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

/// The second host had already seen an input otherwise when it was lost. Its
/// vote is of a term that is over, and still the leader cannot settle that input
/// by itself: cutting the other off is no way round what it said.
async fn votes_differ_with_a_lost_host(table: &Table<'_>) {
    let live = open(table, 72).await;
    let matched = live.fence.match_id;
    let head = input(table, &live, live.fence, live.leader, live.opening).await;
    let won = |fence, state| attestation(fence, head, state, Some(api::Outcome::Draw));
    live.witness
        .host(table.store, won(live.fence, 8))
        .await
        .unwrap();
    gone(table, live.witness, matched, Deadline::Standby).await;
    let fence = work(pulse(table, live.leader, live.fence).await.unwrap()).fence;
    vote(table, live.leader, fence, live.opening).await.unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, live.leader, fence).await.unwrap();
    agreed(table, matched, live.opening, &[live.leader]).await;
    live.leader.host(table.store, won(fence, 9)).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Disputed);
    paused_until_nothing(table, matched).await;
}

/// Beside a match on one host the other certifies nothing by itself, whatever it
/// believes. When both vote for the next input it is theirs together.
async fn one_leads(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 75).await;
    let (matched, back) = (fence.match_id, live.witness);
    back.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    let head = input(table, &live, fence, live.leader, live.opening).await;
    vote(table, back, fence, head).await.unwrap();
    let promote = back.host(table.store, r::HostRequest::Promote { fence });
    assert!(promote.await.is_err());
    agreed(table, matched, live.opening, &[live.leader]).await;
    // Its lease ends beside the running game. Its place is empty, and the game
    // is not touched.
    gone(table, back, matched, Deadline::Standby).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(place(table, matched).await, (None, None));
    assert!(vote(table, back, fence, head).await.is_err());
    back.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(listed(table, back, matched).await, Some(r::Role::Standby));
    vote(table, live.leader, fence, head).await.unwrap();
    agreed(table, matched, head, &[live.leader, back]).await;
    let ended = (generation(fence), live.leader.id, 0, Some(1));
    assert_eq!(record(table, matched).await, [ended]);
    // Two again: when the leader is lost now, the other takes over at once.
    gone(table, live.leader, matched, Deadline::Leader).await;
    let status = table.status(matched).await;
    assert_eq!((status.phase, status.host_id), (r::Phase::Paused, back.id));
    // The first is not waited for as one that was alone would be.
    paused_until_nothing(table, matched).await;
}

/// A vote is weighed by who is there when it comes, though nobody has looked
/// after the match since. One of a host that is absent by then makes no two.
async fn weighed_at_once(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 300).await;
    let (matched, back) = (fence.match_id, live.witness);
    back.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    let head = input(table, &live, fence, live.leader, live.opening).await;
    vote(table, back, fence, head).await.unwrap();
    expire(table, matched, Deadline::Standby).await;
    vote(table, live.leader, fence, head).await.unwrap();
    let alone = (generation(fence), live.leader.id, 0, None);
    assert_eq!(record(table, matched).await, [alone]);
    agreed(table, matched, head, &[live.leader]).await;

    let last = input(table, &live, fence, live.leader, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    live.leader.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await, [alone]);
}

/// The match is on its leader, and a second host makes two of them again without
/// a new generation. Then its operator changes its terms, nobody answers, and the
/// match goes on alone a second time, still in the same generation. The record
/// has both stretches, and the match is played to its end and rated.
async fn second_stretch_in_one_generation(table: &Table<'_>) {
    let (live, fence) = left_alone(table, 303).await;
    let (matched, back) = (fence.match_id, live.witness);
    back.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    let head = input(table, &live, fence, live.leader, live.opening).await;
    vote(table, live.leader, fence, head).await.unwrap();
    vote(table, back, fence, head).await.unwrap();
    let ended = (generation(fence), live.leader.id, 0, Some(1));
    assert_eq!(record(table, matched).await, [ended]);
    agreed(table, matched, head, &[live.leader, back]).await;

    privacy::terms(table.store, back, "beside").await;
    let status = table.status(matched).await;
    assert_eq!((status.phase, status.fence), (r::Phase::Paused, fence));
    let stopped = [
        (generation(live.fence), back.id),
        (generation(fence), back.id),
    ];
    assert_eq!(stops(table, matched).await, stopped);
    for seconds in [55, 60] {
        assert_eq!(record(table, matched).await, [ended]);
        paused_for(table, matched, seconds).await;
        pulse(table, live.leader, fence).await.unwrap();
    }
    agreed(table, matched, head, &[live.leader]).await;
    let again = (generation(fence), live.leader.id, 1, None);
    assert_eq!(record(table, matched).await, [ended, again]);
    let last = input(table, &live, fence, live.leader, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    live.leader.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
    assert_eq!(record(table, matched).await, [ended, again]);
}

/// A player who does not answer about a new host, or would refuse it, ends no
/// running match: after a minute the question is gone and the match goes on.
async fn second_not_ready_neutral_leader(table: &Table<'_>) {
    let live = open(table, 12).await;
    let matched = live.fence.match_id;
    gone(table, live.witness, matched, Deadline::Standby).await;
    table.outsider.ready(table.store, 2, BUILD).await;
    let status = table.status(matched).await;
    let fence = status.fence;
    assert_eq!(status.consent, r::ConsentState::Needed);
    for node in [live.leader, &table.outsider] {
        pulse(table, node, fence).await.unwrap();
    }
    let (_, asked) = privacy::offers(table.store, table.seats[0].1, matched).await;
    let new = asked.into_iter().find(|host| !host.approved).unwrap().host;
    assert_eq!(new.host_id, table.outsider.id);
    paused_for(table, matched, 55).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(
        place(table, matched).await.0,
        Some(Uuid::from_bytes(table.outsider.id))
    );

    paused_for(table, matched, 60).await;
    let led = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((led.fence, led.phase), (fence, r::Phase::Paused));
    assert_eq!(place(table, matched).await.0, None);
    let refuse = r::SeatRequest::DeclineHost { fence, host: new };
    assert_eq!(
        table.seat(table.seats[0].1, refuse).await,
        Err(Error::Conflict)
    );
    // It is there and has room all along. Nobody is asked for it again, neither
    // while the leader still has to vote nor afterwards.
    table.outsider.ready(table.store, 2, BUILD).await;
    let led = work(pulse(table, live.leader, fence).await.unwrap());
    assert_eq!((led.fence, led.phase), (fence, r::Phase::Paused));
    assert_eq!(place(table, matched).await.0, None);
    vote(table, live.leader, fence, live.opening).await.unwrap();
    pulse(table, live.leader, fence).await.unwrap();
    agreed(table, matched, live.opening, &[live.leader]).await;
    table.outsider.ready(table.store, 2, BUILD).await;
    pulse(table, live.leader, fence).await.unwrap();
    assert_eq!(place(table, matched).await.0, None);
    agreed(table, matched, live.opening, &[live.leader]).await;
    table.outsider.ready(table.store, 0, BUILD).await;

    // The players' approval of the one host is asked for as in any match.
    privacy::terms(table.store, live.leader, "while-alone").await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.consent),
        (r::Phase::Paused, r::ConsentState::Needed)
    );
    paused_until_nothing(table, matched).await;
}

/// The lost leader's gateway is not verified any more. The other goes on: the
/// players approved it, and need not approve the one that is gone.
async fn withdrawn(table: &Table<'_>) {
    let live = open(table, 15).await;
    let matched = live.fence.match_id;
    super::super::super::verify(table.db, live.leader.id, false).await;
    let status = table.status(matched).await;
    assert_eq!(
        (status.phase, status.host_id),
        (r::Phase::Paused, live.witness.id)
    );
    vote(table, live.witness, status.fence, live.opening)
        .await
        .unwrap();
    paused_for(table, matched, 30).await;
    pulse(table, live.witness, status.fence).await.unwrap();
    agreed(table, matched, live.opening, &[live.witness]).await;
    super::super::super::verify(table.db, live.leader.id, true).await;
    // A new grant is a new approval, which a match on one host does not ask for.
    live.leader.ready(table.store, 2, BUILD).await;
    pulse(table, live.witness, status.fence).await.unwrap();
    assert_eq!(place(table, matched).await.0, None);
    gone(table, live.witness, matched, Deadline::Leader).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    paused_until_nothing(table, matched).await;
}

pub(super) async fn run(table: &Table<'_>) {
    votes_differ_after_a_return(table).await;
    votes_differ_with_a_lost_host(table).await;
    one_leads(table).await;
    weighed_at_once(table).await;
    second_not_ready_neutral_leader(table).await;
    second_stretch_in_one_generation(table).await;
    withdrawn(table).await;
}
