//! What happens at once: one code and many redeems, a redeem against a new password, a
//! sign-out, a disabled gateway and a deleted account, and many ends together. Each
//! outcome is one of the two orders, nothing hangs, and no session outlives what ended it.
use super::{
    CHALLENGE, Error, Identity, ONE, Origins, Play, Session, TWO, Token, approve, browser, count,
    id, refused, registration, sid, sql,
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait};
use std::time::Duration;

pub(super) async fn run(play: &Play<'_>, first: [u8; 16]) {
    one_code_gives_one_session_however_many_redeem(play).await;
    a_redeem_and_what_ends_it_never_both_stand(play, first).await;
    many_ends_at_once_number_every_one(play).await;
    a_deleted_owner_takes_others_along_in_order(play).await;
    every_end_takes_the_streams_by_origin(play).await;
}

/// `ending` while somebody holds the stream of `first`: it waits there, and has not
/// taken the one of `later`, or two such ends could each hold what the other needs.
async fn ordered(play: &Play<'_>, (first, later): (&str, &str), ending: impl Future<Output = ()>) {
    let holder = play.operator.begin().await.unwrap();
    let take = |origin: &str, how: &str| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            format!(
                "SELECT 1 FROM central_identity.gateway_streams
                 WHERE origin = $1 FOR NO KEY UPDATE {how}"
            ),
            [origin.into()],
        )
    };
    holder.execute_raw(take(first, "")).await.unwrap();
    let backend = count(
        &holder,
        "SELECT pg_catalog.pg_backend_pid()::bigint AS n",
        vec![],
    )
    .await;
    tokio::join!(ending, async {
        tokio::time::timeout(Duration::from_secs(4), async {
            while count(
                play.operator,
                "SELECT count(*) AS n FROM pg_catalog.pg_stat_activity
                 WHERE $1 = ANY(pg_catalog.pg_blocking_pids(pid))",
                vec![i32::try_from(backend).unwrap().into()],
            )
            .await
                == 0
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("it waits for the first stream");
        holder
            .execute_raw(take(later, "NOWAIT"))
            .await
            .expect("the later stream is still free");
        holder.rollback().await.unwrap();
    });
}

/// Signing out, a new password and the deletion of an account that owns a gateway, each
/// with play sessions on two streams and, for the password, the client's beside them.
async fn every_end_takes_the_streams_by_origin(play: &Play<'_>) {
    let (_, cookie) = play.player("play-order-out").await;
    play.begin(&cookie, &play.two).await;
    play.begin(&cookie, &play.one).await;
    ordered(play, (ONE, TWO), async {
        play.store.logout(Session::Browser(&cookie)).await.unwrap();
    })
    .await;

    // The client is at the first gateway, the browser at the later one.
    let (identity, cookie) = play.player("play-order-password").await;
    client_too(play, identity).await;
    play.begin(&cookie, &play.two).await;
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let new = super::super::register::credentials(play.keys, identity);
    ordered(play, (ONE, TWO), async {
        play.store
            .change_password(
                Session::Browser(&cookie),
                &credential,
                &new.upload,
                &new.wrapped,
                Session::Browser(&Token::generate().unwrap()),
            )
            .await
            .unwrap();
    })
    .await;

    // A guest plays at the owner's gateway, the owner at the later one.
    let owner = registration(play.store, play.keys, "play-order-host", None).await;
    let host = browser(play.store, owner).await;
    let home = "https://play-a-order.invalid";
    super::gateway(play.store, play.operator, &host, home, false).await;
    let (_, cookie) = play.player("play-order-guest").await;
    let guest = play.begin(&cookie, &Origins::of(home)).await;
    play.begin(&host, &play.two).await;
    let (credential, _) = play
        .store
        .deletion_start(Session::Browser(&host))
        .await
        .unwrap();
    ordered(play, (home, TWO), async {
        play.store
            .delete_account(Session::Browser(&host), &credential)
            .await
            .unwrap();
    })
    .await;
    assert_eq!(play.revoked(&Origins::of(home), 0).await, [guest]);
}

/// The native client signed in beside the browser, with a session at each gateway, the
/// later origin first: what ends the account ends these on the same streams.
async fn client_too(play: &Play<'_>, identity: Identity) -> [[u8; 16]; 2] {
    let credential = play.store.credential(identity).await.unwrap().unwrap();
    let native = Token::generate().unwrap();
    play.store
        .issue_session(&credential, &native)
        .await
        .unwrap();
    let held = [sid(), sid()];
    for (origin, sid) in [(TWO, held[1]), (ONE, held[0])] {
        sql(
            play.operator,
            "INSERT INTO central_identity.gateway_sids (sid, session_digest, stream, purpose)
             VALUES ($1, $2, $3, 'admit')",
            vec![
                sid.to_vec().into(),
                native.digest().to_vec().into(),
                origin.into(),
            ],
        )
        .await;
    }
    held
}

async fn one_code_gives_one_session_however_many_redeem(play: &Play<'_>) {
    let (identity, cookie) = play.player("play-race").await;
    for _ in 0..8 {
        let code = play.code(&cookie, &play.one).await;
        let redeem = || async {
            play.store
                .redeem_play(play.one.at(), &code, Some(&CHALLENGE), None, sid())
                .await
        };
        // The right page, and somebody who presents the code with another verifier,
        // all at once from every connection the pool has.
        let wrong = || async {
            play.store
                .redeem_play(play.one.at(), &code, Some(&[0; 32]), None, sid())
                .await
        };
        let (a, b, c, d) = tokio::join!(redeem(), redeem(), wrong(), redeem());
        let given = [a.is_ok(), b.is_ok(), c.is_ok(), d.is_ok()];
        assert!(!given[2], "never with another verifier");
        assert!(
            given.iter().filter(|ok| **ok).count() <= 1,
            "at most one, and none when the wrong one came first: {given:?}"
        );
        for refusal in [a.err(), b.err(), c.err(), d.err()].into_iter().flatten() {
            assert_eq!(refusal, Error::Rejected);
        }
        assert_eq!(play.held(identity).await.0, 0);
        // The page alone, sending it again and again: exactly one answer is a session.
        let code = play.code(&cookie, &play.one).await;
        let redeem = || play.redeem(&play.one, &code);
        let (a, b, c, d) = tokio::join!(redeem(), redeem(), redeem(), redeem());
        assert_eq!(
            [a, b, c, d].iter().filter(|answer| answer.is_ok()).count(),
            1
        );
    }
}

/// The redeem of a fresh code beside each thing that ends a play session. Whatever came
/// first, no session is left once both are done.
async fn a_redeem_and_what_ends_it_never_both_stand(play: &Play<'_>, gateway: [u8; 16]) {
    for round in 0..4 {
        for what in 0..4 {
            let (identity, cookie) = play.player(&format!("play-race-{what}-{round}")).await;
            let code = play.code(&cookie, &play.one).await;
            let (begun, ()) = tokio::time::timeout(Duration::from_secs(20), async {
                tokio::join!(play.redeem(&play.one, &code), async {
                    match what {
                        0 => play.store.logout(Session::Browser(&cookie)).await.unwrap(),
                        1 => {
                            let credential =
                                play.store.credential(identity).await.unwrap().unwrap();
                            let new = super::super::register::credentials(play.keys, identity);
                            play.store
                                .change_password(
                                    Session::Browser(&cookie),
                                    &credential,
                                    &new.upload,
                                    &new.wrapped,
                                    Session::Browser(&Token::generate().unwrap()),
                                )
                                .await
                                .unwrap();
                        }
                        2 => approve(play.operator, gateway, false).await,
                        _ => {
                            let (credential, _) = play
                                .store
                                .deletion_start(Session::Browser(&cookie))
                                .await
                                .unwrap();
                            play.store
                                .delete_account(Session::Browser(&cookie), &credential)
                                .await
                                .unwrap();
                        }
                    }
                })
            })
            .await
            .expect("neither waits on the other in a circle");
            if let Err(refusal) = &begun {
                assert_eq!(*refusal, Error::Rejected, "{what}: never a failed store");
            }
            assert_eq!(play.held(identity).await, (0, 0), "{what}");
            if let Ok(begun) = begun {
                assert_eq!(
                    refused(play.refresh(&play.one, begun.grant.sid).await),
                    Some(Error::Rejected)
                );
                assert_eq!(
                    count(
                        play.operator,
                        "SELECT count(*) AS n FROM central_identity.gateway_revocations WHERE sid = $1",
                        vec![begun.grant.sid.to_vec().into()],
                    )
                    .await,
                    1,
                    "{what}: the gateway learns the one it was given"
                );
            }
            if what == 2 {
                approve(play.operator, gateway, true).await;
            }
        }
    }
}

/// Accounts that play at both gateways end at once, by different ways: the streams are
/// taken in one order, so none is refused for a deadlock and no number is missing.
async fn many_ends_at_once_number_every_one(play: &Play<'_>) {
    let mut players = Vec::new();
    for number in 0..4 {
        let (identity, cookie) = play.player(&format!("play-crowd-{number}")).await;
        // Half of them in the other order, so that the rows lie both ways round.
        let held = if number % 2 == 0 {
            [
                play.begin(&cookie, &play.one).await,
                play.begin(&cookie, &play.two).await,
            ]
        } else {
            let two = play.begin(&cookie, &play.two).await;
            [play.begin(&cookie, &play.one).await, two]
        };
        let native = client_too(play, identity).await;
        players.push((identity, cookie, held, native));
    }
    let before = [play.last(&play.one).await, play.last(&play.two).await];
    let end = |number: usize| {
        let (identity, cookie, ..) = &players[number];
        async move {
            if number < 2 {
                let credential = play.store.credential(*identity).await.unwrap().unwrap();
                let new = super::super::register::credentials(play.keys, *identity);
                play.store
                    .change_password(
                        Session::Browser(cookie),
                        &credential,
                        &new.upload,
                        &new.wrapped,
                        Session::Browser(&Token::generate().unwrap()),
                    )
                    .await
                    .unwrap();
            } else {
                let (credential, _) = play
                    .store
                    .deletion_start(Session::Browser(cookie))
                    .await
                    .unwrap();
                play.store
                    .delete_account(Session::Browser(cookie), &credential)
                    .await
                    .unwrap();
            }
            assert_eq!(play.held(*identity).await, (0, 0));
        }
    };
    tokio::time::timeout(Duration::from_secs(20), async {
        tokio::join!(end(0), end(1), end(2), end(3));
    })
    .await
    .expect("no circle");
    for (at, which, after) in [(&play.one, 0, before[0]), (&play.two, 1, before[1])] {
        let mut learned = play.revoked(at, after).await;
        learned.sort_unstable();
        let mut held: Vec<[u8; 16]> = players
            .iter()
            .flat_map(|(_, _, held, native)| [held[which], native[which]])
            .collect();
        held.sort_unstable();
        assert_eq!(learned, held);
        assert_eq!(play.last(at).await, after + 8, "and no hole");
    }
}

/// An account that owns a gateway is deleted while somebody who plays there and
/// elsewhere signs out, and the other way round in time: the owner's own play session is
/// on the later stream, the gateway it takes along on the earlier one.
async fn a_deleted_owner_takes_others_along_in_order(play: &Play<'_>) {
    for round in 0..6 {
        let name = format!("play-host-{round}");
        let owner = registration(play.store, play.keys, &name, None).await;
        let home = format!("https://play-a-{round}.invalid");
        let host = browser(play.store, owner).await;
        super::gateway(play.store, play.operator, &host, &home, false).await;
        let home = Origins::of(&home);
        let elsewhere = play.begin(&host, &play.two).await;
        let (guest, cookie) = play.player(&format!("play-guest-{round}")).await;
        let held = [
            play.begin(&cookie, &home).await,
            play.begin(&cookie, &play.two).await,
        ];
        let before = [play.last(&home).await, play.last(&play.two).await];
        let (credential, _) = play
            .store
            .deletion_start(Session::Browser(&host))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(
                async {
                    play.store
                        .delete_account(Session::Browser(&host), &credential)
                        .await
                        .unwrap();
                },
                async { play.store.logout(Session::Browser(&cookie)).await.unwrap() },
            )
        })
        .await
        .expect("no circle");
        assert_eq!(play.held(owner).await, (0, 0));
        assert_eq!(play.held(guest).await, (0, 0));
        assert_eq!(play.revoked(&home, before[0]).await, [held[0]]);
        let mut learned = play.revoked(&play.two, before[1]).await;
        learned.sort_unstable();
        let mut ended = [elsewhere, held[1]];
        ended.sort_unstable();
        assert_eq!(learned, ended);
        assert_eq!(
            count(
                play.operator,
                "SELECT count(*) AS n FROM central_identity.accounts WHERE id = $1",
                vec![id(owner)],
            )
            .await,
            0
        );
    }
}
