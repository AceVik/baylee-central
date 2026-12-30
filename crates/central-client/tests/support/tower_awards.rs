//! Real native HTTP and SDK scope tests, using only owned synthetic identities.
#![forbid(unsafe_code)]
use super::*;
use central_api::awards::{Group, Medal, MedalKind};
use central_api::games::{GameCursor, GamePage};
use central_api::tower_awards::{Delivery, Disposition, Fact, Outcome, Progress};
use sea_orm::{DbBackend, Statement, prelude::Uuid};

const ORIGIN: &str = "http://127.0.0.1:29871";

#[test]
#[ignore = "owned fixture: cargo xtask postgres --tower-awards-only"]
fn scoped_delivery() {
    tower_access::with_fixture(exercise);
}

fn id(tail: u8) -> [u8; 16] {
    let mut id = [0; 16];
    id[6] = 0x70;
    id[8] = 0x80;
    id[15] = tail;
    id
}

fn exercise(
    http: &Http,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
    _store: &AccountStore,
) {
    let credential = Token::generate().unwrap();
    runtime
        .block_on(central_postgres::provision_tower_award_issuer(
            operator,
            ORIGIN,
            &credential,
            true,
        ))
        .unwrap();
    let (account, session) = support::password::moved(http, bridge, "tower-awards-fixture");
    let grant = session.tower_token(http).unwrap();
    let delivery = Delivery {
        event: id(1),
        account: account.account,
        fact: Fact {
            schema: 2,
            run: id(2),
            cohort: id(3),
            stage: 1,
            outcome: Outcome::Victory,
            wins: 1,
            defeats: 0,
        },
    };
    runtime
        .block_on(operator.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.accounts
             SET display_name='TowerFixture',tag=7,display_name_at=now() WHERE id=$1",
            vec![Uuid::from_bytes(delivery.account).into()],
        )))
        .unwrap();
    browser_listener(http, runtime, &credential, delivery, account);
    assert_eq!(
        session.tower_award_progress(http).unwrap(),
        Progress::default()
    );
    for forbidden in [bridge, &grant.token, &Token::generate().unwrap()] {
        assert!(central_client::deliver_tower_award(http, forbidden, delivery).is_err());
    }
    assert!(!central_identity::browser_operation(&Request::TowerAward {
        delivery
    }));
    assert!(central_identity::browser_operation(
        &Request::TowerProgress {}
    ));
    assert!(central_identity::browser_operation(
        &Request::TowerAwardExport { after: None }
    ));
    let recorded = central_client::deliver_tower_award(http, &credential, delivery).unwrap();
    assert_eq!(recorded.disposition, Disposition::Recorded);
    assert!(central_client::deliver_tower_award(http, &credential, delivery).unwrap() == recorded);
    assert_eq!(session.tower_award_progress(http).unwrap().victories, 1);
    awards(http, &session);
    let export = session.tower_award_export(http, None).unwrap();
    assert_eq!(export.receipts.len(), 1);
    assert!(export.receipts[0].fact == delivery.fact);
    for operation in [
        Request::TowerProgress {},
        Request::TowerAwardExport { after: None },
        Request::TowerIdentity {},
    ] {
        assert!(
            http.exchange(&operation, Some((&credential).into()))
                .is_err()
        );
    }
    signed_session_refuses_issuer_scope(http, account, delivery);
    malformed_requests(http, &credential, delivery);
    runtime.block_on(operator.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "DELETE FROM central_identity.terms_acceptances WHERE account_id=$1 AND subject='central'",
        vec![Uuid::from_bytes(account.account).into()]))).unwrap();
    let (native, _) = support::password::sign_in(http, account, support::password::OLD);
    assert!(
        http.exchange(&Request::TowerProgress {}, Some((&native).into()))
            .is_ok()
    );
    assert!(
        http.exchange(
            &Request::TowerAwardExport { after: None },
            Some((&native).into())
        )
        .is_ok()
    );
    revoke_and_delete(http, runtime, operator, &credential, delivery);
}

/// The two questions about awards on the native listener: a player's own with
/// the session, anybody else's as far as that player shows them, and nothing
/// for a caller without a session or with a made-up one.
fn awards(http: &Http, session: &central_client::Session) {
    let own = session.own_awards(http).unwrap();
    let leading = own.groups().nth(1).unwrap();
    assert_eq!(leading.0, Group::Tower);
    assert_eq!(
        leading.1[0],
        Medal {
            kind: MedalKind::EchoesVictories,
            count: 1,
            tier: Some(central_api::challenges::Tier::Bronze),
            next: Some(10),
        }
    );
    assert!(own.medals.contains(&Medal::advent(0)));
    assert!(http.exchange(&Request::OwnAwards {}, None).is_err());
    assert!(
        http.exchange(
            &Request::OwnAwards {},
            Some((&Token::generate().unwrap()).into())
        )
        .is_err()
    );
    let handle = central_api::profile::handle("TowerFixture", 7);
    session.show_public_page(http, true).unwrap();
    let shown = central_client::player_awards(http, &handle).unwrap();
    assert_eq!(shown.awards, own);
    games(http, session, &handle);
    let list = session.own_deck_covers(http).unwrap().unwrap();
    assert!(list.covers.is_empty());
    let saved = session
        .put_deck_covers(http, list.revision, &[cover()])
        .unwrap()
        .unwrap();
    assert_eq!(
        session.put_deck_covers(http, list.revision, &[]),
        Err(Error::Conflict)
    );
    let export = session.own_deck_covers(http).unwrap().unwrap();
    assert!(export.revision == saved && export.covers == [cover()]);
    let shown = central_client::player_decks(http, &handle)
        .unwrap()
        .unwrap();
    assert!(shown.covers.len() == 1 && shown.covers[0].deck.is_none());
    assert!(
        central_client::player_seasons(http, &handle)
            .unwrap()
            .unwrap()
            .seasons
            .is_empty()
    );
    assert!(http.exchange(&Request::OwnDeckCovers {}, None).is_err());
    session.show_public_page(http, false).unwrap();
    let after = session.own_deck_covers(http).unwrap().unwrap();
    assert!(after.covers.is_empty() && after.revision > saved);
    for unseen in [handle.as_str(), "NobodyHere#1fff"] {
        assert!(
            central_client::player_decks(http, unseen)
                .unwrap()
                .is_none()
        );
        assert!(
            central_client::player_seasons(http, unseen)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            central_client::player_awards(http, unseen),
            Err(Error::Rejected)
        );
        assert_eq!(
            central_client::player_games(http, unseen, None),
            Err(Error::Rejected)
        );
    }
    // the player's own list does not hang on the switch
    assert_eq!(
        session.own_games(http, None).unwrap(),
        GamePage {
            games: vec![],
            next: None
        }
    );
}

/// The two questions about ranked games, the same way, for a player whose
/// profile is public and who has not finished one yet.
fn games(http: &Http, session: &central_client::Session, handle: &str) {
    let shown = central_client::player_games(http, handle, None).unwrap();
    assert_eq!(
        (shown.display_name.as_str(), shown.tag),
        ("TowerFixture", 7)
    );
    assert_eq!(shown.page, session.own_games(http, None).unwrap());
    assert!(shown.page.games.is_empty() && shown.page.next.is_none());
    let nobody = Token::generate().unwrap();
    for token in [None, Some((&nobody).into())] {
        assert!(
            http.exchange(&Request::OwnGames { after: None }, token)
                .is_err()
        );
    }
    // A place no page ends at is refused by the listener as well.
    let after = Some(GameCursor { day: -1, left: 0 });
    let asked = Request::PlayerGames {
        handle: handle.to_owned(),
        after,
    };
    assert!(http.exchange(&asked, None).is_err());
    assert_eq!(session.own_games(http, after), Err(Error::Rejected));
}

fn signed_session_refuses_issuer_scope(http: &Http, account: Identity, delivery: Delivery) {
    let (native, _) = support::password::sign_in(http, account, support::password::OLD);
    assert!(
        http.exchange(&Request::TowerAward { delivery }, Some((&native).into()))
            .is_err()
    );
}

/// The website's listener: it refuses the issuer's delivery, and it serves the
/// two reads to the cookie's session and to nobody without one.
fn browser_listener(
    http: &Http,
    runtime: &Runtime,
    credential: &Token,
    delivery: Delivery,
    account: Identity,
) {
    let server = runtime
        .block_on(DevelopmentServer::bind(browser_policy_config()))
        .unwrap();
    let address = server.local_addr();
    let (stop, stopped) = oneshot::channel();
    let service = http.identity.clone();
    let task = runtime.spawn(server.run_browser(service, BrowserOrigin::live(), async {
        let _ = stopped.await;
    }));
    let tested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let browser = support::browser::Browser {
            address,
            client: "198.51.100.7",
        };
        assert!(
            browser
                .answer(&Request::TowerAward { delivery }, Some(credential))
                .is_err()
        );
        let cookie = support::password::browser_sign_in(
            &browser,
            account,
            support::password::context(http, account),
            support::password::OLD,
        );
        // Nothing has been delivered yet: the signed-in page reads an empty
        // record, and the same requests without the cookie read nothing.
        assert!(matches!(
            browser.answer(&Request::TowerProgress {}, Some(&cookie)),
            Ok(Response::TowerProgress { progress }) if progress == Progress::default()
        ));
        assert!(matches!(
            browser.answer(&Request::TowerAwardExport { after: None }, Some(&cookie)),
            Ok(Response::TowerAwardExport { export }) if export.receipts.is_empty()
        ));
        let Response::OwnAwards { awards } = browser
            .answer(&Request::OwnAwards {}, Some(&cookie))
            .unwrap()
        else {
            panic!("own awards")
        };
        assert_eq!(awards.earned(), 0, "{awards:?}");
        let list = Request::OwnDeckCovers {};
        assert!(
            matches!(browser.answer(&list,Some(&cookie)),Ok(Response::OwnDeckCovers { decks }) if decks.covers.is_empty())
        );
        assert!(browser.answer(&list, None).is_err());
        let handle = central_api::profile::handle("TowerFixture", 7);
        assert!(matches!(
            browser.answer(
                &Request::PlayerSeasons {
                    handle: handle.clone()
                },
                None
            ),
            Ok(Response::PlayerSeasons { .. })
        ));
        assert!(matches!(
            browser.answer(&Request::PlayerDecks { handle }, None),
            Ok(Response::PlayerDecks { .. })
        ));
        let own = Request::OwnGames { after: None };
        assert!(matches!(
            browser.answer(&own, Some(&cookie)),
            Ok(Response::OwnGames { page }) if page.games.is_empty()
        ));
        let of = |handle: &str| Request::PlayerGames {
            handle: handle.to_owned(),
            after: None,
        };
        assert!(matches!(
            browser.answer(&of("TowerFixture#0007"), None),
            Ok(Response::PlayerGames { player }) if player.page.games.is_empty()
        ));
        assert!(browser.answer(&of("NobodyHere#1fff"), None).is_err());
        for read in [
            Request::TowerProgress {},
            Request::TowerAwardExport { after: None },
            Request::OwnAwards {},
            own,
        ] {
            assert!(browser.answer(&read, None).is_err());
        }
        browser.answer(&Request::Logout, Some(&cookie)).unwrap();
    }));
    let _ = stop.send(());
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    });
    assert!(TcpStream::connect_timeout(&address, Duration::from_millis(100)).is_err());
    if let Err(panic) = tested {
        std::panic::resume_unwind(panic);
    }
}

fn malformed_requests(http: &Http, credential: &Token, delivery: Delivery) {
    let mut text =
        String::from_utf8(central_api::encode(&Request::TowerAward { delivery }).unwrap()).unwrap();
    assert_eq!(text.pop(), Some('}'));
    text.push_str(",\"gold\":999}");
    assert!(http.written(&text, Some(credential.into())).is_err());
    let mut changed = delivery;
    changed.fact.stage = 2;
    changed.fact.wins = 2;
    assert!(central_client::deliver_tower_award(http, credential, changed).is_err());
}

fn revoke_and_delete(
    http: &Http,
    runtime: &Runtime,
    operator: &DatabaseConnection,
    credential: &Token,
    delivery: Delivery,
) {
    runtime
        .block_on(
            operator.execute_unprepared(
                "UPDATE central_identity.tower_award_issuers SET enabled=false",
            ),
        )
        .unwrap();
    assert!(central_client::deliver_tower_award(http, credential, delivery).is_err());
    runtime
        .block_on(
            operator
                .execute_unprepared("UPDATE central_identity.tower_award_issuers SET enabled=true"),
        )
        .unwrap();
    runtime
        .block_on(operator.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM central_identity.accounts WHERE id=$1",
            vec![Uuid::from_bytes(delivery.account).into()],
        )))
        .unwrap();
    assert_eq!(
        central_client::deliver_tower_award(http, credential, delivery)
            .unwrap()
            .disposition,
        Disposition::AccountGone
    );
}

fn cover() -> central_api::book::DeckCover {
    central_api::book::DeckCover {
        id: "0195f1d0-0102-7000-8000-0123456789ab".into(),
        fingerprint: "a5".repeat(32),
        cover: central_api::book::Cover {
            name: "Test deck".into(),
            format: central_api::ranked::Format::Standard,
            colours: 2,
            commanders: Vec::new(),
            printing: None,
            last_played: Some(12000),
        },
    }
}
