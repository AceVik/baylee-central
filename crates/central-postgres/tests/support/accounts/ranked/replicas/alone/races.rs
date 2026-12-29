//! Two requests at the same moment. The fixture holds a lock until both wait for
//! it, so each order is taken for certain, and lets the database go on.
use super::{
    super::{
        Table, api, privacy, r,
        recovery::{Deadline, expire},
        updates::{listed, open, pulse, work},
    },
    agreed, gone, paused_for, vote, voted_ago,
};
use sea_orm::{
    ConnectionTrait, DatabaseTransaction, DbBackend, Statement, TransactionTrait, prelude::Uuid,
};
use std::time::Duration;

const MATCH: &str = "SELECT 1 FROM central_identity.ranked_matches WHERE id=$1 FOR UPDATE";
/// The last thing a new generation touches.
const ADMISSIONS: &str =
    "SELECT 1 FROM central_identity.gateway_sids WHERE ranked_match=$1 FOR UPDATE";

/// Locks rows of the match in a transaction of the fixture's own.
async fn held(table: &Table<'_>, rows: &str, matched: api::Id) -> DatabaseTransaction {
    let hold = table.db.begin().await.unwrap();
    let locked = hold
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            rows,
            [Uuid::from_bytes(matched).into()],
        ))
        .await
        .unwrap();
    assert!(!locked.is_empty());
    hold
}

/// Until so many transactions wait for a lock.
async fn waiting(table: &Table<'_>, transactions: i64) {
    let sql =
        "SELECT count(DISTINCT pid)::bigint AS value FROM pg_catalog.pg_locks WHERE NOT granted";
    for _ in 0..400 {
        if super::super::super::super::super::scalar(table.db, sql).await == transactions {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{transactions} transactions wait for a lock");
}

/// Both wait for the match, the first before the second.
async fn in_order<A, B>(
    table: &Table<'_>,
    matched: api::Id,
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> (A, B) {
    let hold = held(table, MATCH, matched).await;
    let second = async {
        waiting(table, 1).await;
        Box::pin(second).await
    };
    let release = async {
        waiting(table, 2).await;
        hold.commit().await.unwrap();
    };
    let (first, second, ()) = tokio::join!(Box::pin(first), Box::pin(second), release);
    (first, second)
}

/// A minute into the pause the second host may take over from a leader that has
/// not voted, and at that moment the leader does. Whichever comes first, one
/// host leads, and at most one new generation begins.
async fn takeover_and_late_vote(table: &Table<'_>) {
    for (key, vote_first) in [(336, true), (339, false)] {
        let live = open(table, key).await;
        let (late, ready, matched) = (live.leader, live.witness, live.fence.match_id);
        expire(table, matched, Deadline::Standby).await;
        let fence = work(pulse(table, late, live.fence).await.unwrap()).fence;
        pulse(table, ready, fence).await.unwrap();
        vote(table, ready, fence, live.opening).await.unwrap();
        paused_for(table, matched, 60).await;
        voted_ago(table, matched, 45).await;
        let promote = ready.host(table.store, r::HostRequest::Promote { fence });
        let voted = vote(table, late, fence, live.opening);
        if vote_first {
            let (voted, promoted) = Box::pin(in_order(table, matched, voted, promote)).await;
            voted.unwrap();
            assert!(promoted.is_err());
            assert_eq!(table.status(matched).await.fence, fence);
            agreed(table, matched, live.opening, &[late, ready]).await;
        } else {
            let (promoted, voted) = Box::pin(in_order(table, matched, promote, voted)).await;
            let led = work(promoted.unwrap());
            assert!(voted.is_err());
            assert_eq!(led.fence.generation, fence.generation + 1);
            let status = table.status(matched).await;
            assert_eq!(
                (status.phase, status.host_id, status.fence),
                (r::Phase::Paused, ready.id, led.fence)
            );
            // Refused is not lost: it votes in the new term, for its new place.
            assert_eq!(listed(table, late, matched).await, Some(r::Role::Standby));
            for host in [ready, late] {
                vote(table, host, led.fence, live.opening).await.unwrap();
            }
            agreed(table, matched, live.opening, &[ready, late]).await;
        }
        ended(table, matched).await;
    }
}

/// The leader is gone, and while the second host takes over its operator
/// publishes new terms. Before the takeover has looked, they keep it from
/// leading; after it, it leads and may neither read nor vote until both players
/// have approved it again. There is one leader and no certificate in between.
async fn takeover_and_new_terms(table: &Table<'_>) {
    for (key, terms_first, version) in [
        (342, true, "before-the-takeover"),
        (345, false, "after-the-takeover"),
    ] {
        let live = open(table, key).await;
        let (second, matched) = (live.witness, live.fence.match_id);
        expire(table, matched, Deadline::Leader).await;
        let rows = if terms_first { MATCH } else { ADMISSIONS };
        let hold = held(table, rows, matched).await;
        let changed = async {
            waiting(table, 1).await;
            privacy::terms(table.store, second, version).await;
            hold.commit().await.unwrap();
        };
        let (status, ()) = tokio::join!(table.status(matched), changed);
        let leader = if terms_first {
            assert_eq!(status.fence, live.fence);
            live.leader.id
        } else {
            assert_eq!(status.fence.generation, live.fence.generation + 1);
            second.id
        };
        assert_eq!((status.phase, status.host_id), (r::Phase::Paused, leader));
        let status = table.status(matched).await;
        assert_eq!((status.phase, status.host_id), (r::Phase::Paused, leader));
        assert_eq!(status.consent, r::ConsentState::Needed);
        let fence = status.fence;
        assert!(vote(table, second, fence, live.opening).await.is_err());
        let read = r::HostRequest::Read { fence, after: 0 };
        assert!(second.host(table.store, read).await.is_err());
        ended(table, matched).await;
    }
}

/// Both players' clients ask at the moment the leader's lease is over. The second
/// host takes over once.
async fn one_takeover(table: &Table<'_>) {
    let live = open(table, 348).await;
    let matched = live.fence.match_id;
    gone(table, live.leader, matched, Deadline::Leader).await;
    let ask = |seat: usize| {
        let request = r::SeatRequest::Status { match_id: matched };
        table.seat(table.seats[seat].1, request)
    };
    let (one, other) = Box::pin(in_order(table, matched, ask(0), ask(1))).await;
    for response in [one, other] {
        let r::SeatResponse::Status { status } = response.unwrap() else {
            panic!("seat status")
        };
        assert_eq!(status.host_id, live.witness.id);
        assert_eq!(status.fence.generation, live.fence.generation + 1);
    }
    ended(table, matched).await;
}

/// The match stops if it has not yet, and its pause runs out.
async fn ended(table: &Table<'_>, matched: api::Id) {
    expire(table, matched, Deadline::Standby).await;
    table.status(matched).await;
    expire(table, matched, Deadline::Recovery).await;
    assert_eq!(table.status(matched).await.phase, r::Phase::Void);
    assert_eq!(table.receipt_count(matched).await, 0);
}

pub(super) async fn run(table: &Table<'_>) {
    takeover_and_late_vote(table).await;
    takeover_and_new_terms(table).await;
    one_takeover(table).await;
}
