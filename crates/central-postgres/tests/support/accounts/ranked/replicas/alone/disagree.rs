//! Two hosts that do not agree. If one is Central's own gateway and the other
//! belongs to a player, the match goes on with Central's. Between any others
//! nobody is believed: each case is played by the three pairs of [`Pair`], and
//! `abuse` has the one of two third parties.
use super::{
    super::{
        BUILD, Node, Table, api,
        game::{Game, attestation},
        r,
        recovery::{Deadline, expire},
        updates::{listed, open, place, pulse, work},
    },
    agreed, an_hour_later, belongs, causes, gone, input, left_alone, neutral,
    owners::as_central,
    paused_for, vote,
};

/// Whose the two hosts are. The one that a case calls `kept` is named first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pair {
    CentralAndPlayer,
    ThirdAndPlayer,
    CentralAndThird,
}

const PAIRS: [Pair; 3] = [
    Pair::CentralAndPlayer,
    Pair::ThirdAndPlayer,
    Pair::CentralAndThird,
];

impl Pair {
    /// Plays with the hosts as this pair says. `play` gets the first of them.
    async fn play(
        self,
        table: &Table<'_>,
        [kept, other]: [&Node; 2],
        seat: usize,
        play: impl AsyncFnOnce(&Node),
    ) {
        if self != Self::CentralAndThird {
            belongs(table, other, table.seats[seat].0).await;
        }
        if self == Self::ThirdAndPlayer {
            Box::pin(play(kept)).await;
        } else {
            Box::pin(as_central(table, kept, play)).await;
        }
        neutral(table, other).await;
    }

    /// What becomes of the match once the two have contradicted each other.
    async fn settle(
        self,
        table: &Table<'_>,
        live: &Game<'_>,
        [kept, other]: [&Node; 2],
        open: r::Head,
    ) {
        let matched = live.fence.match_id;
        if self == Self::CentralAndPlayer {
            dropped(table, matched, other, kept).await;
            ends(table, live, kept, live.opening, Some(open)).await;
        } else {
            unrated(table, matched).await;
        }
    }
}

/// The player's own host is out, against the other, and stays out.
async fn dropped(table: &Table<'_>, matched: api::Id, own: &Node, kept: &Node) {
    let disagreed = (own.id, "disagreed".to_owned(), false, Some(kept.id));
    assert_eq!(causes(table, matched).await.last(), Some(&disagreed));
    own.ready(table.store, 2, BUILD).await;
    let status = table.status(matched).await;
    assert_eq!(status.host_id, kept.id);
    assert!(pulse(table, own, status.fence).await.is_err());
    assert_eq!(listed(table, own, matched).await, None);
}

/// Nobody is believed and nobody dropped. Five minutes later the match is over.
async fn unrated(table: &Table<'_>, matched: api::Id) {
    assert_eq!(table.status(matched).await.phase, r::Phase::Disputed);
    let causes = causes(table, matched).await;
    assert!(causes.iter().all(|(_, cause, ..)| cause != "disagreed"));
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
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
    rated(table, live, fence, kept, head).await;
}

/// A last input and its result, by this host alone.
async fn rated(table: &Table<'_>, live: &Game<'_>, fence: r::Fence, host: &Node, head: r::Head) {
    let last = input(table, live, fence, host, head).await;
    let result = attestation(fence, last, 8, Some(api::Outcome::Draw));
    host.host(table.store, result).await.unwrap();
    assert_eq!(table.receipt_count(fence.match_id).await, 2);
}

/// The two see an open input differently, whoever says so first. A player's own
/// second host is out beside Central's, which has the input anew.
async fn votes_differ_players_second(table: &Table<'_>) {
    let cases = PAIRS
        .into_iter()
        .flat_map(|pair| [(pair, true), (pair, false)]);
    for (key, (pair, own_first)) in (411..).step_by(3).zip(cases) {
        let live = open(table, key).await;
        let (own, matched) = (live.witness, live.fence.match_id);
        pair.play(table, [live.leader, own], 1, async |kept| {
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
            if pair == Pair::CentralAndPlayer {
                assert_eq!(status.fence.generation, live.fence.generation + 1);
                assert_eq!(place(table, matched).await.0, None);
            }
            pair.settle(table, &live, [kept, own], head).await;
            // What the other had said is known, and is not held against the result.
            assert!(causes(table, matched).await.len() < 2);
        })
        .await;
    }
}

/// The same when the player's own host leads: Central's takes over at once.
async fn votes_differ_players_leader(table: &Table<'_>) {
    for (key, pair) in (429..).step_by(3).zip(PAIRS) {
        let live = open(table, key).await;
        let own = live.leader;
        pair.play(table, [live.witness, own], 0, async |kept| {
            let head = input(table, &live, live.fence, own, live.opening).await;
            vote(table, kept, live.fence, head).await.unwrap();
            let otherwise = attestation(live.fence, head, 9, None);
            own.host(table.store, otherwise).await.unwrap();
            pair.settle(table, &live, [kept, own], head).await;
        })
        .await;
    }
}

/// Against what both had agreed on, and against its own vote, only the host that
/// speaks can be wrong. A player's is out beside Central's. Central's is not
/// believed for being Central's, and the match ends as between any others.
async fn contradicts_what_is_settled(table: &Table<'_>) {
    let cases = PAIRS
        .into_iter()
        .flat_map(|pair| [(pair, true, false), (pair, true, true)])
        .chain([false, true].map(|itself| (Pair::CentralAndPlayer, false, itself)));
    for (key, (pair, own_speaks, itself)) in (438..).step_by(3).zip(cases) {
        let live = open(table, key).await;
        let own = live.witness;
        pair.play(table, [live.leader, own], 0, async |kept| {
            let speaker = if own_speaks { own } else { kept };
            let head = input(table, &live, live.fence, kept, live.opening).await;
            let subject = if itself { head } else { live.opening };
            if itself {
                vote(table, speaker, live.fence, head).await.unwrap();
            }
            let otherwise = attestation(live.fence, subject, 9, None);
            speaker.host(table.store, otherwise).await.unwrap();
            if own_speaks {
                pair.settle(table, &live, [kept, own], head).await;
            } else {
                unrated(table, live.fence.match_id).await;
            }
        })
        .await;
    }
}

/// The match is on one host. Another one catches up beside it and disagrees,
/// after the leader has certified the position or by voting first. Beside
/// Central's a player's own host loses its place, and the game is not touched.
/// A third party's word does not settle it, though it certified by itself.
async fn votes_differ_beside_a_lone_leader(table: &Table<'_>) {
    let cases = PAIRS
        .into_iter()
        .flat_map(|pair| [(pair, false), (pair, true)]);
    for (key, (pair, ahead)) in (462..).step_by(3).zip(cases) {
        let (live, fence) = left_alone(table, key).await;
        let (matched, own) = (fence.match_id, live.witness);
        pair.play(table, [live.leader, own], 1, async |kept| {
            own.ready(table.store, 2, BUILD).await;
            pulse(table, kept, fence).await.unwrap();
            assert_eq!(listed(table, own, matched).await, Some(r::Role::Standby));
            let head = input(table, &live, fence, kept, live.opening).await;
            for own_votes in [ahead, !ahead] {
                if own_votes {
                    let otherwise = attestation(fence, head, 9, None);
                    own.host(table.store, otherwise).await.unwrap();
                } else {
                    vote(table, kept, fence, head).await.unwrap();
                }
            }
            if pair != Pair::CentralAndPlayer {
                unrated(table, matched).await;
                return;
            }
            agreed(table, matched, head, &[kept]).await;
            assert_eq!(table.status(matched).await.fence, fence);
            dropped(table, matched, own, kept).await;
            pulse(table, kept, fence).await.unwrap();
            assert_eq!(place(table, matched).await, (None, None));
            rated(table, &live, fence, kept, head).await;
        })
        .await;
    }
}

/// The second host votes otherwise and goes away. What a player's own host said
/// does not keep Central's from settling the input by itself, and it cannot come
/// back. Between others the input is disputed as soon as the leader votes.
async fn votes_differ_with_a_lost_players_host(table: &Table<'_>) {
    for (key, pair) in (480..).step_by(3).zip(PAIRS) {
        let live = open(table, key).await;
        let (own, matched) = (live.witness, live.fence.match_id);
        pair.play(table, [live.leader, own], 0, async |kept| {
            let head = input(table, &live, live.fence, kept, live.opening).await;
            let otherwise = attestation(live.fence, head, 9, None);
            own.host(table.store, otherwise).await.unwrap();
            gone(table, own, matched, Deadline::Standby).await;
            let fence = work(pulse(table, kept, live.fence).await.unwrap()).fence;
            if pair == Pair::CentralAndPlayer {
                ends(table, &live, kept, live.opening, Some(head)).await;
                let disagreed = (own.id, "disagreed".to_owned(), false, Some(kept.id));
                assert_eq!(causes(table, matched).await.last(), Some(&disagreed));
                return;
            }
            vote(table, kept, fence, live.opening).await.unwrap();
            paused_for(table, matched, 30).await;
            pulse(table, kept, fence).await.unwrap();
            agreed(table, matched, live.opening, &[kept]).await;
            vote(table, kept, fence, head).await.unwrap();
            unrated(table, matched).await;
        })
        .await;
    }
}

/// Each player has one of the hosts. Neither is believed.
async fn votes_differ_of_both_players(table: &Table<'_>) {
    let live = open(table, 489).await;
    belongs(table, live.leader, table.seats[0].0).await;
    belongs(table, live.witness, table.seats[1].0).await;
    let head = input(table, &live, live.fence, live.leader, live.opening).await;
    for (host, state) in [(live.leader, 5), (live.witness, 6)] {
        let vote = attestation(live.fence, head, state, None);
        host.host(table.store, vote).await.unwrap();
    }
    unrated(table, live.fence.match_id).await;
    for host in [live.leader, live.witness] {
        neutral(table, host).await;
    }
}

pub(super) async fn run(table: &Table<'_>) {
    an_hour_later(table).await;
    votes_differ_players_second(table).await;
    votes_differ_players_leader(table).await;
    an_hour_later(table).await;
    contradicts_what_is_settled(table).await;
    an_hour_later(table).await;
    votes_differ_beside_a_lone_leader(table).await;
    votes_differ_with_a_lost_players_host(table).await;
    votes_differ_of_both_players(table).await;
}
