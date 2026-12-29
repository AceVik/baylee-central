//! Two hosts that do not agree, one of which belongs to a player. The match goes
//! on with the other, and what a player's own gateway says ends no match. The
//! cases where that is not so carry on in `abuse`.
use super::{
    super::{
        BUILD, Node, Table, api,
        game::{Game, attestation},
        r,
        recovery::{Deadline, expire},
        updates::{listed, open, place, pulse, work},
    },
    agreed, belongs, causes, gone, input, left_alone, neutral, paused_for, stops, vote,
};

/// The players' own host is out, against the other, and stays out.
async fn dropped(table: &Table<'_>, matched: api::Id, own: &Node, kept: &Node) {
    let disagreed = (own.id, "disagreed".to_owned(), false, Some(kept.id));
    assert_eq!(causes(table, matched).await.last(), Some(&disagreed));
    own.ready(table.store, 2, BUILD).await;
    let status = table.status(matched).await;
    assert_eq!(status.host_id, kept.id);
    assert!(pulse(table, own, status.fence).await.is_err());
    assert_eq!(listed(table, own, matched).await, None);
}

/// `kept` votes for `head` afresh, is alone after half a minute, and brings the
/// match with its open input, if there is one, to a result that is rated.
async fn ends(
    table: &Table<'_>,
    live: &Game<'_>,
    kept: &Node,
    head: r::Head,
    open: Option<r::Head>,
) {
    let matched = live.fence.match_id;
    let status = table.status(matched).await;
    let fence = status.fence;
    assert_eq!((status.phase, status.host_id), (r::Phase::Paused, kept.id));
    pulse(table, kept, fence).await.unwrap();
    vote(table, kept, fence, head).await.unwrap();
    assert_eq!(table.status(matched).await.phase, r::Phase::Paused);
    paused_for(table, matched, 30).await;
    pulse(table, kept, fence).await.unwrap();
    agreed(table, matched, head, &[kept]).await;
    let mut head = head;
    if let Some(waits) = open {
        // It sees the input as before. Its own vote is one that would count.
        vote(table, kept, fence, waits).await.unwrap();
        agreed(table, matched, waits, &[kept]).await;
        head = waits;
    }
    let last = input(table, live, fence, kept, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    kept.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(matched).await, 2);
}

/// The two see an open input differently. Whoever says so first, the second
/// player's own host is out, and the leader has the input anew.
async fn votes_differ_players_second(table: &Table<'_>) {
    for (key, own_first) in [(357, true), (360, false)] {
        let live = open(table, key).await;
        let (kept, own, matched) = (live.leader, live.witness, live.fence.match_id);
        belongs(table, own, table.seats[1].0).await;
        let head = input(table, &live, live.fence, kept, live.opening).await;
        for own_votes in [own_first, !own_first] {
            if own_votes {
                let otherwise = attestation(live.fence, head, 9, None);
                own.host(table.store, otherwise).await.unwrap();
            } else {
                vote(table, kept, live.fence, head).await.unwrap();
            }
        }
        let status = table.status(matched).await;
        assert_eq!(status.head, live.opening);
        assert_eq!(status.fence.generation, live.fence.generation + 1);
        assert_eq!(place(table, matched).await.0, None);
        dropped(table, matched, own, kept).await;
        ends(table, &live, kept, live.opening, Some(head)).await;
        // What the other had said is known, and is not held against the result.
        assert_eq!(causes(table, matched).await.len(), 1);
        neutral(table, own).await;
    }
}

/// The same when the player's own host leads: the second one takes over at once.
async fn votes_differ_players_leader(table: &Table<'_>) {
    let live = open(table, 363).await;
    let (own, kept, matched) = (live.leader, live.witness, live.fence.match_id);
    belongs(table, own, table.seats[0].0).await;
    let head = input(table, &live, live.fence, own, live.opening).await;
    vote(table, kept, live.fence, head).await.unwrap();
    let otherwise = attestation(live.fence, head, 9, None);
    own.host(table.store, otherwise).await.unwrap();
    dropped(table, matched, own, kept).await;
    ends(table, &live, kept, live.opening, Some(head)).await;
    neutral(table, own).await;
}

/// Against what both had agreed on, and against its own vote, only the host that
/// speaks can be wrong. A player's is out. The other is not believed for being
/// nobody's, and the match ends as it does between two of neither.
async fn contradicts_what_is_settled(table: &Table<'_>) {
    for (key, own_speaks, itself) in [
        (366, true, false),
        (369, true, true),
        (372, false, false),
        (375, false, true),
    ] {
        let live = open(table, key).await;
        let (kept, own, matched) = (live.leader, live.witness, live.fence.match_id);
        belongs(table, own, table.seats[0].0).await;
        let speaker = if own_speaks { own } else { kept };
        let head = input(table, &live, live.fence, kept, live.opening).await;
        let subject = if itself { head } else { live.opening };
        if itself {
            vote(table, speaker, live.fence, head).await.unwrap();
        }
        let otherwise = attestation(live.fence, subject, 9, None);
        speaker.host(table.store, otherwise).await.unwrap();
        if own_speaks {
            dropped(table, matched, own, kept).await;
            ends(table, &live, kept, live.opening, Some(head)).await;
        } else {
            assert_eq!(table.status(matched).await.phase, r::Phase::Disputed);
            assert_eq!(causes(table, matched).await, []);
            unrated(table, matched).await;
        }
        neutral(table, own).await;
    }
}

async fn unrated(table: &Table<'_>, matched: api::Id) {
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

/// The match is on one host. A player's own host that catches up beside it and
/// disagrees loses its place, and the game is not touched: neither when it
/// contradicts what the leader has certified, nor when it votes first.
async fn votes_differ_beside_a_lone_leader(table: &Table<'_>) {
    for (key, ahead) in [(378, false), (381, true)] {
        let (live, fence) = left_alone(table, key).await;
        let (matched, kept, own) = (fence.match_id, live.leader, live.witness);
        belongs(table, own, table.seats[1].0).await;
        own.ready(table.store, 2, BUILD).await;
        pulse(table, kept, fence).await.unwrap();
        assert_eq!(listed(table, own, matched).await, Some(r::Role::Standby));
        let head = input(table, &live, fence, kept, live.opening).await;
        let otherwise = attestation(fence, head, 9, None);
        if ahead {
            own.host(table.store, otherwise).await.unwrap();
            vote(table, kept, fence, head).await.unwrap();
        } else {
            vote(table, kept, fence, head).await.unwrap();
            own.host(table.store, otherwise).await.unwrap();
        }
        agreed(table, matched, head, &[kept]).await;
        assert_eq!(table.status(matched).await.fence, fence);
        dropped(table, matched, own, kept).await;
        pulse(table, kept, fence).await.unwrap();
        assert_eq!(place(table, matched).await, (None, None));
        let last = input(table, &live, fence, kept, head).await;
        let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
        kept.host(table.store, result).await.unwrap();
        assert_eq!(table.receipt_count(matched).await, 2);
        neutral(table, own).await;
    }
}

/// A player's own host votes otherwise and goes away. What it said does not keep
/// the leader from settling the input by itself, and it cannot come back.
async fn votes_differ_with_a_lost_players_host(table: &Table<'_>) {
    let live = open(table, 384).await;
    let (kept, own, matched) = (live.leader, live.witness, live.fence.match_id);
    belongs(table, own, table.seats[0].0).await;
    let head = input(table, &live, live.fence, kept, live.opening).await;
    let otherwise = attestation(live.fence, head, 9, None);
    own.host(table.store, otherwise).await.unwrap();
    gone(table, own, matched, Deadline::Standby).await;
    work(pulse(table, kept, live.fence).await.unwrap());
    ends(table, &live, kept, live.opening, Some(head)).await;
    let disagreed = (own.id, "disagreed".to_owned(), false, Some(kept.id));
    assert_eq!(causes(table, matched).await.last(), Some(&disagreed));
    neutral(table, own).await;
}

/// Each player has one of the hosts. Neither is believed, as between two of
/// neither player.
async fn votes_differ_of_both_players(table: &Table<'_>) {
    let live = open(table, 387).await;
    let matched = live.fence.match_id;
    belongs(table, live.leader, table.seats[0].0).await;
    belongs(table, live.witness, table.seats[1].0).await;
    let head = input(table, &live, live.fence, live.leader, live.opening).await;
    for (host, state) in [(live.leader, 5), (live.witness, 6)] {
        let vote = attestation(live.fence, head, state, None);
        host.host(table.store, vote).await.unwrap();
    }
    assert_eq!(table.status(matched).await.phase, r::Phase::Disputed);
    assert_eq!(stops(table, matched).await, []);
    unrated(table, matched).await;
    for host in [live.leader, live.witness] {
        neutral(table, host).await;
    }
}

pub(super) async fn run(table: &Table<'_>) {
    votes_differ_players_second(table).await;
    votes_differ_players_leader(table).await;
    contradicts_what_is_settled(table).await;
    votes_differ_beside_a_lone_leader(table).await;
    votes_differ_with_a_lost_players_host(table).await;
    votes_differ_of_both_players(table).await;
}
