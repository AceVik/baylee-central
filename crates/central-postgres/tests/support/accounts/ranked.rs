//! Two real sessions and a registered game host traverse the same store calls as native ranked.
use super::{
    AccountStore, DatabaseConnection, Error, Identity, ServerKeys, Token, apart, enroll, login,
};
use central_api::{
    gateway::GatewayMetadata,
    ranked::{self as api, Format, HostRequest, HostResponse, Outcome, QueueState, Request},
};
use central_postgres::RankedHostCredential::{Official, Registered};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

mod administers;
mod ai;
mod ai_league;
mod ai_operator;
mod ai_runner;
mod ai_setup;
mod boards;
mod carousel;
mod credentials;
mod elsewhere;
mod export;
mod grants;
mod history;
mod lift;
mod played;
pub(super) mod replicas;
mod rerank;
mod scoring;
mod watch;

const ORIGIN: &str = "https://ranked-test.example";

fn id(number: u8) -> api::Id {
    let mut bytes = [0; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[15] = number;
    bytes
}

async fn queue(store: &AccountStore, token: &Token, request: Request) -> Result<QueueState, Error> {
    match store.ranked(Some(token.into()), request).await? {
        api::Response::Queue { state }
        | api::Response::Replica {
            response: api::replica::SeatResponse::Queue { state },
        } => Ok(state),
        _ => panic!("ranked queue returned a public response"),
    }
}

fn join(key: u8, deck: u8) -> Request {
    Request::Replicate {
        request: api::replica::SeatRequest::Join {
            key: id(key),
            format: Format::Standard,
            deck: [deck; 32],
            ai: api::ai::AiOpponents::None,
        },
    }
}

async fn play(store: &AccountStore, tokens: [&Token; 2], seed: u8) -> api::Assignment {
    assert!(matches!(
        queue(store, tokens[0], join(seed, 1)).await.unwrap(),
        QueueState::Waiting { .. }
    ));
    let result = queue(store, tokens[1], join(seed + 1, 2)).await.unwrap();
    let QueueState::Assigned { assignment, .. } = result else {
        panic!("the second arrival should reserve a table")
    };
    assert_eq!(assignment.origin, ORIGIN);
    assert_eq!(assignment.deck, [2; 32]);
    for token in tokens {
        replicas::privacy::approve_all(store, token, assignment.match_id).await;
    }
    assignment
}

async fn verify(db: &DatabaseConnection, host: api::Id, enabled: bool) {
    db.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "INSERT INTO central_identity.gateway_approvals (gateway_id,enabled,ranked_verified) VALUES($1,true,$2)
         ON CONFLICT(gateway_id) DO UPDATE SET ranked_verified=EXCLUDED.ranked_verified",
        vec![Uuid::from_bytes(host).into(),enabled.into()])).await.unwrap();
}

async fn rejected_claims(
    store: &AccountStore,
    credential: &Token,
    matched: api::Id,
    seats: [(api::Id, [u8; 16]); 2],
) {
    let operated = |request| store.ranked_host(Registered(credential), request);
    let aliases = seats.map(|(alias, _)| alias);
    assert_eq!(
        operated(HostRequest::Claim {
            match_id: matched,
            account: aliases[0],
            proof: api::SeatProof::from_bytes(seats[0].1),
            deck: [2; 32]
        })
        .await
        .unwrap_err(),
        Error::Rejected
    );
    for invalid in [seats[1].1, id(80)] {
        let request = HostRequest::Claim {
            match_id: matched,
            account: aliases[0],
            deck: [1; 32],
            proof: api::SeatProof::from_bytes(invalid),
        };
        assert_eq!(operated(request).await.unwrap_err(), Error::Rejected);
    }
}

async fn game(
    store: &AccountStore,
    db: &DatabaseConnection,
    credential: &Token,
    denied: &[Token],
    accounts: [api::Id; 2],
    tokens: [&Token; 2],
) {
    let assigned = play(store, tokens, 11).await;
    let operated = |request| store.ranked_host(Registered(credential), request);
    let matched = assigned.match_id;
    let seats = [
        grants::assigned(store, tokens[0], matched).await,
        grants::alias(store, tokens[1], matched).await,
    ];
    let aliases = seats.map(|(alias, _)| alias);
    assert_ne!(aliases[0], aliases[1]);
    for alias in aliases {
        assert!(!accounts.contains(&alias));
    }
    let claim = |n: usize| HostRequest::Claim {
        match_id: matched,
        account: aliases[n],
        proof: api::SeatProof::from_bytes(seats[n].1),
        deck: [u8::try_from(n + 1).unwrap(); 32],
    };
    rejected_claims(store, credential, matched, seats).await;
    let HostResponse::Assignment { assignment } = operated(claim(0)).await.unwrap() else {
        panic!("host expects both bound seats")
    };
    // Two people: the host is told no AI seat, and plays both on the clock.
    assert_eq!(
        operated(HostRequest::AiSeats { match_id: matched }).await,
        Ok(HostResponse::AiSeats { seats: 0 })
    );
    assert!(matches!(
        queue(store, tokens[0], Request::Cancel { key: id(11) })
            .await
            .unwrap(),
        QueueState::Assigned { .. }
    ));
    let pools = [
        vec![api::PoolEntry {
            card: [1; 32],
            copies: 60,
        }],
        vec![api::PoolEntry {
            card: [2; 32],
            copies: 60,
        }],
    ];
    let start = HostRequest::Start {
        match_id: matched,
        game: id(21),
        pools: pools.clone(),
    };
    assert_eq!(operated(start.clone()).await.unwrap_err(), Error::Conflict);
    operated(claim(1)).await.unwrap();
    let bad = HostRequest::Start {
        match_id: matched,
        game: id(21),
        pools: [Vec::new(), pools[1].clone()],
    };
    assert_eq!(operated(bad).await.unwrap_err(), Error::Rejected);
    assert_eq!(operated(start.clone()).await.unwrap(), HostResponse::Done);
    assert_eq!(operated(start.clone()).await.unwrap(), HostResponse::Done);
    // The host restarts on another build: first without an engine, then with its new one.
    for offer in [HostRequest::Ready { capacity: 1 }, offering(1, [10; 32])] {
        operated(offer).await.unwrap();
        assert!(matches!(
            queue(store, tokens[0], Request::Status).await.unwrap(),
            QueueState::Assigned { .. }
        ));
        assert_eq!(
            operated(HostRequest::AiSeats { match_id: matched }).await,
            Ok(HostResponse::AiSeats { seats: 0 })
        );
    }
    // A game that is just over has no seat to come back to. Its result counts.
    answered(store, tokens[0], matched, false).await;
    let finish = HostRequest::Finish {
        match_id: matched,
        game: id(21),
        outcome: Outcome::FirstWins,
    };
    for token in denied {
        assert_eq!(
            store
                .ranked_host(Registered(token), finish.clone())
                .await
                .unwrap_err(),
            Error::Rejected
        );
    }
    let (first, again) = tokio::join!(operated(finish.clone()), operated(finish));
    assert_eq!(first.unwrap(), HostResponse::Done);
    assert_eq!(again.unwrap(), HostResponse::Done);
    compacted(store, db, credential, start).await;
    assert_eq!(
        operated(HostRequest::Finish {
            match_id: matched,
            game: id(21),
            outcome: Outcome::SecondWins
        })
        .await
        .unwrap_err(),
        Error::Conflict
    );
    receipts(store, tokens, aliases, &assignment).await;
}

async fn compacted(
    store: &AccountStore,
    db: &DatabaseConnection,
    credential: &Token,
    mut retry: HostRequest,
) {
    assert_eq!(
        store
            .ranked_host(Registered(credential), retry.clone())
            .await
            .unwrap(),
        HostResponse::Done
    );
    let HostRequest::Start {
        match_id, pools, ..
    } = &mut retry
    else {
        panic!("expected a start request")
    };
    let matched = Uuid::from_bytes(*match_id);
    pools[0][0].copies += 1;
    assert_eq!(
        store
            .ranked_host(Registered(credential), retry)
            .await
            .unwrap_err(),
        Error::Conflict
    );
    let persisted=db.query_one_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "SELECT deck_a IS NULL AND deck_b IS NULL AND octet_length(start_fingerprint)=32 AS compact
         FROM central_identity.ranked_matches WHERE id=$1",vec![matched.into()])).await.unwrap().unwrap();
    assert!(persisted.try_get::<bool>("", "compact").unwrap());
}

async fn receipts(
    store: &AccountStore,
    tokens: [&Token; 2],
    accounts: [api::Id; 2],
    assignment: &api::HostAssignment,
) {
    let mut deltas = [0; 2];
    for index in 0..2 {
        let QueueState::Finished {
            delta,
            seat,
            match_id,
            ..
        } = queue(store, tokens[index], Request::Status).await.unwrap()
        else {
            panic!("expected a receipt")
        };
        assert_eq!(assignment.match_id, match_id);
        assert_eq!(accounts[index], assignment.accounts[usize::from(seat)]);
        assert_eq!(seat == 0, delta > 0);
        deltas[index] = delta;
    }
    assert_ne!(deltas[0].signum(), deltas[1].signum());
    grants::ended(store, tokens[0]).await;
}

async fn setup_gateway(
    store: &AccountStore,
    db: &DatabaseConnection,
    alice: &Token,
) -> (api::Id, Token, Vec<Token>) {
    let meta = GatewayMetadata {
        name: "Ranked fixture".into(),
        version: "1".into(),
        website: format!("{ORIGIN}/status"),
    };
    let full = Token::generate().unwrap();
    let heartbeat = Token::generate().unwrap();
    let host = store
        .register_gateway(alice, ORIGIN, &meta, &full, &heartbeat, false)
        .await
        .unwrap();
    let (credential, mut denied) = credentials::named(db, host).await;
    denied.push(heartbeat);
    let ready = || store.ranked_host(Registered(&credential), HostRequest::Ready { capacity: 1 });
    verify(db, host, false).await;
    assert_eq!(ready().await.unwrap_err(), Error::Rejected);
    verify(db, host, true).await;
    denied.push(credentials::revocation_in_flight(store, db, host).await);
    assert_eq!(
        store
            .ranked_host(Official(ORIGIN), HostRequest::Ready { capacity: 1 })
            .await
            .unwrap_err(),
        Error::Rejected
    );
    assert_eq!(ready().await.unwrap(), HostResponse::Ready);
    assert_eq!(
        store.authenticate_gateway(&credential).await.unwrap_err(),
        Error::Rejected
    );
    assert!(
        store
            .ranked_host(Registered(&full), HostRequest::Ready { capacity: 1 })
            .await
            .is_ok()
    );
    for token in &denied {
        assert_eq!(
            store
                .ranked_host(Registered(token), HostRequest::Ready { capacity: 1 })
                .await
                .unwrap_err(),
            Error::Rejected
        );
    }
    (host, credential, denied)
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let a = enroll(store, keys, "ranked-fixture-one", "rankedone").await;
    let b = enroll(store, keys, "ranked-fixture-two", "rankedtwo").await;
    let alice = login(store, keys, a).await;
    store.confirm_restore(&alice, 1).await.unwrap();
    let bob = login(store, keys, b).await;
    assert_eq!(
        queue(store, &bob, join(1, 1)).await.unwrap_err(),
        Error::Rejected
    );
    store.confirm_restore(&bob, 1).await.unwrap();
    assert_eq!(
        queue(store, &bob, join(1, 1)).await.unwrap_err(),
        Error::Rejected
    );
    store.close_legacy("ranked-fixture-one", a).await.unwrap();
    store.close_legacy("ranked-fixture-two", b).await.unwrap();
    apart(|| boards::own_placements(store, &alice, a.account)).await;
    let (host, credential, denied) = setup_gateway(store, db, &alice).await;
    apart(|| admission(store, &alice, &bob)).await;
    apart(|| available(store, db, &credential, &alice, &bob)).await;
    apart(|| administers::run(store, db, keys, &credential)).await;
    apart(|| {
        game(
            store,
            db,
            &credential,
            &denied,
            [a.account, b.account],
            [&alice, &bob],
        )
    })
    .await;
    apart(|| elsewhere::run(store, db, keys, &credential)).await;
    apart(|| expiry(store, db, host, &credential, &alice, &bob)).await;
    apart(|| {
        scoring::run(
            store,
            db,
            [(a.account, &alice), (b.account, &bob)],
            host,
            &credential,
            ORIGIN,
        )
    })
    .await;
    store
        .ranked_host(Registered(&credential), HostRequest::Ready { capacity: 0 })
        .await
        .unwrap();
    apart(|| boards::run(store, db)).await;
    apart(|| export::run(store, db, keys)).await;
    apart(|| played::run(store, db, keys, host, &credential)).await;
    apart(|| watch::run(store, db, keys, host, &credential, &denied)).await;
    apart(|| history::run(store, db, keys)).await;
    apart(|| super::admin_sums::waits_are_kept(db, "people", 2)).await;
    // Removing our two fixture accounts also removes the gateway owned by the first,
    // its approval and every account-scoped ticket. Other suites share this instance.
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.accounts WHERE id IN ($1,$2)",
        vec![
            Uuid::from_bytes(a.account).into(),
            Uuid::from_bytes(b.account).into(),
        ],
    ))
    .await
    .unwrap();
    ai::run(store, db, keys).await;
    ai_runner::run(store, db, keys).await;
    ai_operator::run(store, db, keys).await;
    ai_setup::run(store, db, keys).await;
    carousel::run(store, db, keys).await;
    ai_league::run(store, db, keys).await;
    rerank::run(db).await;
    lift::run(db).await;
}

async fn admission(store: &AccountStore, alice: &Token, bob: &Token) {
    assert_eq!(
        queue(
            store,
            alice,
            Request::Join {
                key: id(1),
                format: Format::Standard,
                deck: [1; 32]
            }
        )
        .await,
        Err(Error::UpdateRequired)
    );
    assert_eq!(
        store.ranked(None, join(1, 1)).await.unwrap_err(),
        Error::Rejected
    );
    let (left, right) = tokio::join!(
        queue(store, alice, join(1, 1)),
        queue(store, alice, join(1, 1))
    );
    assert_eq!(left.unwrap(), right.unwrap());
    assert_eq!(
        queue(store, alice, join(1, 9)).await.unwrap_err(),
        Error::Conflict
    );
    assert_eq!(
        queue(store, alice, join(2, 1)).await.unwrap_err(),
        Error::Conflict
    );
    assert_eq!(
        queue(store, bob, Request::Cancel { key: id(1) })
            .await
            .unwrap(),
        QueueState::Idle
    );
    assert!(matches!(
        queue(store, alice, Request::Status).await.unwrap(),
        QueueState::Waiting { .. }
    ));
    assert_eq!(
        queue(store, alice, Request::Cancel { key: id(1) })
            .await
            .unwrap(),
        QueueState::Idle
    );
    assert_eq!(
        queue(store, alice, join(1, 1)).await.unwrap(),
        QueueState::Idle
    );
}

fn ready(capacity: u8) -> HostRequest {
    offering(capacity, [9; 32])
}

fn offering(capacity: u8, compatibility: api::replica::Digest) -> HostRequest {
    HostRequest::Replicate {
        request: api::replica::HostRequest::Ready {
            capacity,
            compatibility,
        },
    }
}

/// The installer's pause for so many seconds, or none.
pub(super) async fn paused(db: &DatabaseConnection, seconds: Option<i32>) {
    let row = seconds.map_or_else(String::new, |seconds| {
        format!(
            "INSERT INTO central_identity.ranked_pause (paused_until)
             VALUES (now() + interval '{seconds} seconds');"
        )
    });
    db.execute_unprepared(&format!("DELETE FROM central_identity.ranked_pause;{row}"))
        .await
        .unwrap();
}

async fn available(
    store: &AccountStore,
    db: &DatabaseConnection,
    credential: &Token,
    alice: &Token,
    bob: &Token,
) {
    store
        .ranked_host(Registered(credential), ready(0))
        .await
        .unwrap();
    for (token, key) in [(alice, 3), (bob, 4)] {
        assert!(matches!(
            queue(store, token, join(key, key)).await.unwrap(),
            QueueState::Waiting { .. }
        ));
    }
    store
        .ranked_host(Registered(credential), ready(1))
        .await
        .unwrap();
    // While an update waits nobody is paired, though a host has room.
    paused(db, Some(60)).await;
    for token in [alice, bob, alice] {
        assert!(matches!(
            queue(store, token, Request::Status).await.unwrap(),
            QueueState::Waiting { .. }
        ));
    }
    // One that is over holds nothing up, nor does one no installer asks for.
    paused(db, Some(3 * 3600)).await;
    let (left, right) = tokio::join!(
        queue(store, alice, Request::Status),
        queue(store, bob, Request::Status)
    );
    assert!(matches!(
        left.unwrap(),
        QueueState::Assigned { .. } | QueueState::Waiting { .. }
    ));
    assert!(matches!(
        right.unwrap(),
        QueueState::Assigned { .. } | QueueState::Waiting { .. }
    ));
    let QueueState::Assigned { assignment, .. } =
        queue(store, alice, Request::Status).await.unwrap()
    else {
        panic!("the newly available host must receive both queued seats")
    };
    paused(db, Some(-1)).await;
    let release = HostRequest::Void {
        match_id: assignment.match_id,
    };
    for _ in 0..2 {
        assert_eq!(
            store
                .ranked_host(Registered(credential), release.clone())
                .await
                .unwrap(),
            HostResponse::Done
        );
    }
    let declined = play(store, [alice, bob], 6).await;
    assert_eq!(
        queue(store, alice, Request::Cancel { key: id(6) })
            .await
            .unwrap(),
        QueueState::Idle
    );
    assert_eq!(
        queue(store, bob, Request::Status).await.unwrap(),
        QueueState::Idle
    );
    assert_eq!(
        store
            .ranked_host(
                Registered(credential),
                HostRequest::Void {
                    match_id: declined.match_id
                }
            )
            .await
            .unwrap(),
        HostResponse::Done
    );
}

/// Seconds until the match ends for want of a result.
async fn left(db: &DatabaseConnection, matched: api::Id) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT extract(epoch FROM lease_until-clock_timestamp())::bigint AS left
         FROM central_identity.ranked_matches WHERE id=$1",
        [Uuid::from_bytes(matched).into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "left")
    .unwrap()
}

/// What the match's one host told the relay about a player's seat.
async fn answered(store: &AccountStore, seat: &Token, matched: api::Id, seated: bool) {
    store
        .ranked_seat_answered(seat.into(), matched, seated)
        .await
        .unwrap();
}

/// A game under way at its one host, each seat with a proof of its own.
async fn seated(store: &AccountStore, credential: &Token, seats: [&Token; 2]) -> api::Id {
    let matched = play(store, seats, 45).await.match_id;
    for (seat, n) in seats.into_iter().zip(0_u8..) {
        let grant = store
            .gateway_grant_scoped(
                seat,
                &[ORIGIN],
                true,
                central_api::wire::GatewayPurpose::Ranked,
                id(91 + n),
                Some(api::replica::Fence {
                    match_id: matched,
                    generation: 0,
                }),
            )
            .await
            .unwrap();
        let claim = HostRequest::Claim {
            match_id: matched,
            account: grant.account,
            proof: api::SeatProof::from_bytes(grant.sid),
            deck: [n + 1; 32],
        };
        store
            .ranked_host(Registered(credential), claim)
            .await
            .unwrap();
    }
    let pool = |card| {
        vec![api::PoolEntry {
            card: [card; 32],
            copies: 60,
        }]
    };
    let start = HostRequest::Start {
        match_id: matched,
        game: id(47),
        pools: [pool(1), pool(2)],
    };
    store
        .ranked_host(Registered(credential), start)
        .await
        .unwrap();
    matched
}

/// The host no longer has the game: it tells a player who comes back that there
/// is no such seat. Its result has five minutes to arrive, and no more.
async fn missing_seat(
    store: &AccountStore,
    db: &DatabaseConnection,
    credential: &Token,
    seats: [&Token; 2],
) {
    let sql = |text: &'static str, matched: api::Id| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            text,
            [Uuid::from_bytes(matched).into()],
        )
    };
    let matched = seated(store, credential, seats).await;
    // Neither a stranger nor a seat whose proof has run out shortens a match.
    let proof = |ends: &'static str| async move {
        db.execute_raw(sql(ends, matched)).await.unwrap();
    };
    let stranger = Token::generate().unwrap();
    answered(store, &stranger, matched, false).await;
    proof("UPDATE central_identity.gateway_sids SET ranked_proof_until=clock_timestamp()-interval '1 second' WHERE ranked_match=$1").await;
    answered(store, seats[0], matched, false).await;
    assert!(left(db, matched).await > 11 * 3600);
    proof("UPDATE central_identity.gateway_sids SET ranked_proof_until=clock_timestamp()+interval '1 minute' WHERE ranked_match=$1").await;

    // The other player's seat takes it back, and says nothing of a game that runs.
    answered(store, seats[0], matched, false).await;
    assert!(left(db, matched).await <= 300);
    answered(store, seats[1], matched, true).await;
    let whole = left(db, matched).await;
    assert!(whole > 11 * 3600);
    answered(store, seats[1], matched, true).await;
    assert!(left(db, matched).await <= whole);

    // One player is enough, and neither can put the end off by asking again.
    answered(store, seats[0], matched, false).await;
    assert!((240..=300).contains(&left(db, matched).await));
    for seat in seats {
        assert!(matches!(
            queue(store, seat, Request::Status).await.unwrap(),
            QueueState::Assigned { .. }
        ));
    }
    db.execute_raw(sql("UPDATE central_identity.ranked_matches SET lease_until=clock_timestamp()+interval '1 minute' WHERE id=$1", matched)).await.unwrap();
    answered(store, seats[1], matched, false).await;
    assert!(left(db, matched).await <= 60);

    db.execute_raw(sql("UPDATE central_identity.ranked_matches SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1", matched)).await.unwrap();
    for seat in seats {
        assert_eq!(
            queue(store, seat, Request::Status).await.unwrap(),
            QueueState::Idle
        );
    }
    let ended = db
        .query_one_raw(sql(
            "SELECT state FROM central_identity.ranked_matches WHERE id=$1",
            matched,
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ended.try_get::<String>("", "state").unwrap(), "void");
}

async fn expiry(
    store: &AccountStore,
    db: &DatabaseConnection,
    host: api::Id,
    credential: &Token,
    alice: &Token,
    bob: &Token,
) {
    let revoked = play(store, [alice, bob], 31).await;
    grants::next_match(store, alice, revoked.match_id).await;
    verify(db, host, false).await;
    verify(db, host, true).await;
    store
        .ranked_host(Registered(credential), ready(1))
        .await
        .unwrap();
    assert_eq!(
        store
            .ranked_host(
                Registered(credential),
                HostRequest::Void {
                    match_id: revoked.match_id
                }
            )
            .await
            .unwrap_err(),
        Error::Rejected
    );
    assert_eq!(
        queue(store, alice, Request::Status).await.unwrap(),
        QueueState::Idle
    );
    // Five minutes of silence end what a host ran, whatever build it returns with.
    let silent = play(store, [alice, bob], 43).await;
    db.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "UPDATE central_identity.ranked_hosts SET seen_at=clock_timestamp()-interval '5 minutes' WHERE host_id=$1",
        vec![Uuid::from_bytes(host).into()])).await.unwrap();
    store
        .ranked_host(Registered(credential), ready(1))
        .await
        .unwrap();
    assert_eq!(
        store
            .ranked_host(
                Registered(credential),
                HostRequest::AiSeats {
                    match_id: silent.match_id
                }
            )
            .await
            .unwrap_err(),
        Error::Conflict
    );
    // The failed request locked the match. Its rollback can still be on
    // the wire when Status arrives on another connection. Status skips
    // locked matches, so first observe the old reservation after rollback.
    let before = db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT m.state FROM central_identity.ranked_matches m
             JOIN central_identity.ranked_hosts h ON m.host_id=h.host_id
             WHERE m.id=$1 AND m.created_at<h.continuity_since FOR UPDATE OF m",
            [Uuid::from_bytes(silent.match_id).into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(before.try_get::<String>("", "state").unwrap(), "reserved");
    assert_eq!(
        queue(store, alice, Request::Status).await.unwrap(),
        QueueState::Idle
    );
    missing_seat(store, db, credential, [alice, bob]).await;
    let timed = play(store, [alice, bob], 41).await;
    db.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "UPDATE central_identity.ranked_matches SET lease_until=now()-interval '1 second' WHERE id=$1",
        vec![Uuid::from_bytes(timed.match_id).into()])).await.unwrap();
    assert_eq!(
        queue(store, alice, Request::Status).await.unwrap(),
        QueueState::Idle
    );
}

/// Replicated matches, between two accounts of their own
/// (`cargo xtask postgres --replicas-only`).
pub(super) async fn replicated(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    part: replicas::Part,
) {
    let mut seats = Vec::new();
    for (login_name, handle) in [
        ("ranked-fixture-one", "rankedone"),
        ("ranked-fixture-two", "rankedtwo"),
    ] {
        let account = enroll(store, keys, login_name, handle).await;
        let token = login(store, keys, account).await;
        store.confirm_restore(&token, 1).await.unwrap();
        store.close_legacy(login_name, account).await.unwrap();
        seats.push((account.account, token));
    }
    let (_, credential, _) = setup_gateway(store, db, &seats[0].1).await;
    admission(store, &seats[0].1, &seats[1].1).await;
    store
        .ranked_host(Registered(&credential), HostRequest::Ready { capacity: 0 })
        .await
        .unwrap();
    let seats = [(seats[0].0, &seats[0].1), (seats[1].0, &seats[1].1)];
    replicas::run(store, db, keys, seats, part).await;
    // The next suite over this database has the same names and origins.
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.accounts WHERE id IN ($1,$2)",
        seats.map(|(account, _)| Uuid::from_bytes(account).into()),
    ))
    .await
    .unwrap();
}

/// The AI players alone (`cargo xtask postgres --ai-only`).
pub(super) async fn ai_players(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    ai::run(store, db, keys).await;
    ai_runner::run(store, db, keys).await;
    ai_operator::run(store, db, keys).await;
    ai_setup::run(store, db, keys).await;
    carousel::run(store, db, keys).await;
    ai_league::run(store, db, keys).await;
}
