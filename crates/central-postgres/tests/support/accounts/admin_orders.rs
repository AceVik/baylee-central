//! What an administrator does to an account, an AI player and a gateway from the game
//! client (migration 000085, `docs/administration.md`
//! §"From the game client (25 December 2026)"), and what they read of the seasons and the
//! tasks' calendar.
use super::admin::{age, browser};
use super::admin_stats::{number, sql, uuid};
use super::page::{approved_code, opened, page_session};
use super::{AccountStore, DatabaseConnection, Error, Identity, ServerKeys, Token, enroll, login};
use central_api::admin::AiPlayerSettings;
use central_api::admin::calendar::{Calendar, Standing};
use central_api::ranked::ai::{AiKind, AiOpponents};
use central_api::ranked::bar::MAX_BAR_DAYS;
use central_api::ranked::export::{Entry, Table};
use central_api::ranked::replica::{SeatRequest, SeatResponse};
use central_api::ranked::{Format, QueueState, Request, Response};
use central_postgres::{AdminSession, Appointed, Session, appoint_admin, sweep};

const WHY: &str = "Left four matches on purpose.";

fn key(number: u8) -> [u8; 16] {
    let mut bytes = [0; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[14] = 0x85;
    bytes[15] = number;
    bytes
}

async fn search(store: &AccountStore, player: &Token, number: u8) -> Result<QueueState, Error> {
    let request = SeatRequest::Join {
        key: key(number),
        format: Format::Commander,
        deck: [number; 32],
        ai: AiOpponents::None,
    };
    match store
        .ranked(Some(player.into()), Request::Replicate { request })
        .await?
    {
        Response::Replica {
            response: SeatResponse::Queue { state },
        } => Ok(state),
        _ => panic!("a search is answered with its state"),
    }
}

/// A match of `a` against `b` that waits for its game, at a host with `b`'s id.
async fn reserved(db: &DatabaseConnection, a: [u8; 16], b: [u8; 16]) {
    sql(
        db,
        "INSERT INTO central_identity.ranked_matches
             (season_id, format, account_a, account_b, commitment_a, commitment_b, host_id, ranked_epoch,
              origin, lease_until)
         VALUES ((SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1), 'standard',
             $1, $2, $3, $3, $2, 1, 'https://orders-host.example',
             pg_catalog.clock_timestamp() + interval '1 hour')",
        vec![uuid(a).into(), uuid(b).into(), vec![7_u8; 32].into()],
    )
    .await;
}

async fn waiting(db: &DatabaseConnection, account: [u8; 16]) -> i64 {
    let of = "SELECT count(*) AS n FROM central_identity.ranked_tickets
              WHERE account_id = $1 AND state = 'waiting'";
    number(db, of, vec![uuid(account).into()]).await
}

async fn events(db: &DatabaseConnection, account: [u8; 16], action: &str) -> i64 {
    let of = "SELECT count(*) AS n FROM central_identity.audit_events
              WHERE account_id = $1 AND action = $2 AND detail IS NULL";
    number(db, of, vec![uuid(account).into(), action.into()]).await
}

async fn person(store: &AccountStore, keys: &ServerKeys, name: &str) -> (Identity, Token) {
    let identity = enroll(store, keys, name, name).await;
    let token = login(store, keys, identity).await;
    store.confirm_restore(&token, 1).await.unwrap();
    store.close_legacy(name, identity).await.unwrap();
    (identity, token)
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let admin = enroll(store, keys, "orders-admin", "orders-admin").await;
    assert_eq!(
        appoint_admin(db, "orders-admin").await,
        Ok(Appointed::Appointed)
    );
    let cookie = browser(store, admin).await;
    let (ada, ada_token) = person(store, keys, "orders-ada").await;
    let (ben, ben_token) = person(store, keys, "orders-ben").await;
    let stranger = browser(store, ben).await;
    let ai = ai(store, &cookie).await;

    nobody_else(store, &stranger, ada.account, ai).await;
    kept_out(store, db, &cookie, [(ada, &ada_token), (ben, &ben_token)]).await;
    let_in_again(store, db, &cookie, (ada, &ada_token)).await;
    at_the_same_time(store, db, &cookie, (ada, &ada_token)).await;
    hosts(store, db, &cookie, [ada.account, ben.account]).await;
    games_a_day(store, db, &cookie, ai).await;
    calendar(store, db, &cookie).await;
    signed_out(store, db, keys, &cookie, ada).await;
    // What lets somebody in, or lets more be played, needs a young sign-in; what ends or
    // keeps out does not.
    age(db, admin, 31).await;
    let by = AdminSession::Website(&cookie);
    for refused in [
        store.lift_ranked_bar(by, ada.account).await,
        store.set_ai_daily_games(by, ai, Some(1)).await,
        store
            .set_ranked_verification(&cookie, ada.account, false)
            .await,
    ] {
        assert_eq!(refused, Err(Error::Rejected));
    }
    store.bar_ranked(by, ada.account, 1, WHY).await.unwrap();
    store.sign_out_everywhere(by, ada.account).await.unwrap();

    let accounts: Vec<_> = [admin.account, ada.account, ben.account, ai]
        .map(uuid)
        .into();
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
        vec![accounts.into()],
    )
    .await;
    let left = "SELECT count(*) AS n FROM central_identity.ranked_bars WHERE account_id = $1";
    assert_eq!(number(db, left, vec![uuid(ada.account).into()]).await, 0);
}

async fn ai(store: &AccountStore, cookie: &Token) -> [u8; 16] {
    let settings = AiPlayerSettings {
        kind: AiKind::Model,
        profile: "model:orders".into(),
        label: "Orders".into(),
        max_games: 2,
        daily_games: Some(12),
        display_name: "OrdersModel".into(),
    };
    let made = store.create_ai_player(cookie, &settings, None).await;
    made.unwrap().0
}

async fn nobody_else(store: &AccountStore, stranger: &Token, account: [u8; 16], ai: [u8; 16]) {
    let unknown = Token::generate().unwrap();
    for session in [stranger, &unknown] {
        let by = AdminSession::Website(session);
        for refused in [
            store.sign_out_everywhere(by, account).await,
            store.bar_ranked(by, account, 7, WHY).await,
            store.lift_ranked_bar(by, account).await,
            store.set_ai_daily_games(by, ai, Some(1)).await,
            store.set_ranked_verification(session, account, false).await,
            store.admin_bars(by, &[account]).await.map(drop),
            store.admin_ranked_load(by, &[account]).await.map(drop),
            store.admin_calendar(by).await.map(drop),
        ] {
            assert_eq!(refused, Err(Error::Rejected));
        }
    }
}

/// A bar ends the search that waits and refuses the next, says until when and why to that
/// player alone, touches no match that runs, and is over when it is lifted or its time is up.
async fn kept_out(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    [(ada, ada_token), (ben, ben_token)]: [(Identity, &Token); 2],
) {
    let by = AdminSession::Website(cookie);
    for (days, why) in [
        (0, WHY),
        (MAX_BAR_DAYS + 1, WHY),
        (7, " "),
        (7, "two\nlines"),
    ] {
        let refused = store.bar_ranked(by, ada.account, days, why).await;
        assert_eq!(refused, Err(Error::Rejected), "{days} {why:?}");
    }
    let nobody = store.bar_ranked(by, key(9), 7, WHY).await;
    assert_eq!(nobody, Err(Error::Rejected));

    reserved(db, ada.account, ben.account).await;
    assert!(matches!(
        search(store, ada_token, 1).await,
        Ok(QueueState::Waiting { .. })
    ));
    store.bar_ranked(by, ada.account, 7, WHY).await.unwrap();
    assert_eq!(waiting(db, ada.account).await, 0, "the search is over");
    assert_eq!(
        search(store, ada_token, 2).await.err(),
        Some(Error::Rejected)
    );
    let running = "SELECT count(*) AS n FROM central_identity.ranked_matches
                   WHERE account_a = $1 AND state = 'reserved'";
    let of = vec![uuid(ada.account).into()];
    assert_eq!(number(db, running, of).await, 1, "and no match is");

    let Response::Barred { bar: Some(bar) } = barred(store, ada_token).await else {
        panic!("the player is told");
    };
    assert_eq!(bar.reason, WHY);
    assert_eq!(bar.until - bar.since, 7 * 86_400);
    assert!(matches!(
        barred(store, ben_token).await,
        Response::Barred { bar: None }
    ));
    let seen = store
        .admin_bars(by, &[ada.account, ben.account])
        .await
        .unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[&ada.account], bar);
    for (token, rows) in [(ada_token, 1), (ben_token, 0)] {
        let request = Request::Export {
            table: Table::Bars,
            after: None,
        };
        let Ok(Response::Export { entries, after }) =
            store.ranked(Some(token.into()), request).await
        else {
            panic!("it is in the download");
        };
        assert_eq!((entries.len(), after), (rows, None));
        for entry in entries {
            assert!(matches!(entry, Entry::Bar { account, bar: read }
                if account == ada.account && read == bar));
        }
    }
}

/// Another one stands in its place, lifting it lets the player search again, and one
/// whose time is up holds nobody until the sweep takes it away.
async fn let_in_again(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    (ada, ada_token): (Identity, &Token),
) {
    let by = AdminSession::Website(cookie);
    let of = vec![uuid(ada.account).into()];
    store
        .bar_ranked(by, ada.account, 1, "Again.")
        .await
        .unwrap();
    let seen = store.admin_bars(by, &[ada.account]).await.unwrap();
    assert_eq!(seen[&ada.account].reason, "Again.");
    store.lift_ranked_bar(by, ada.account).await.unwrap();
    store.lift_ranked_bar(by, ada.account).await.unwrap();
    assert_eq!(events(db, ada.account, "account.ranked_barred").await, 2);
    assert_eq!(
        events(db, ada.account, "account.ranked_bar_lifted").await,
        1,
        "nothing was lifted the second time"
    );
    assert!(matches!(
        search(store, ada_token, 3).await,
        Ok(QueueState::Waiting { .. })
    ));

    store.bar_ranked(by, ada.account, 1, WHY).await.unwrap();
    sql(
        db,
        "UPDATE central_identity.ranked_bars SET set_at = set_at - interval '2 days',
             until = until - interval '2 days' WHERE account_id = $1",
        of.clone(),
    )
    .await;
    assert!(
        store
            .admin_bars(by, &[ada.account])
            .await
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        search(store, ada_token, 4).await,
        Ok(QueueState::Waiting { .. })
    ));
    sweep(db).await.unwrap();
    let left = "SELECT count(*) AS n FROM central_identity.ranked_bars WHERE account_id = $1";
    assert_eq!(number(db, left, of).await, 0);
}

async fn barred(store: &AccountStore, player: &Token) -> Response {
    store
        .ranked(Some(player.into()), Request::Barred)
        .await
        .unwrap()
}

/// Whichever is first, nobody who is kept out is left searching.
async fn at_the_same_time(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    (ada, token): (Identity, &Token),
) {
    let by = AdminSession::Website(cookie);
    for round in 0..10 {
        store.lift_ranked_bar(by, ada.account).await.unwrap();
        sql(
            db,
            "DELETE FROM central_identity.ranked_tickets WHERE account_id = $1",
            vec![uuid(ada.account).into()],
        )
        .await;
        let (barred, _) = tokio::join!(
            store.bar_ranked(by, ada.account, 7, WHY),
            search(store, token, 20 + round)
        );
        barred.unwrap();
        assert_eq!(waiting(db, ada.account).await, 0, "round {round}");
    }
}

/// How many matches a gateway hosts, and how many of them nobody else could take over.
async fn hosts(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    [ada, ben]: [[u8; 16]; 2],
) {
    let by = AdminSession::Website(cookie);
    // `reserved` writes the second player's id for the host's.
    let load = store.admin_ranked_load(by, &[ben, ada]).await.unwrap();
    assert_eq!(load.get(&ben), Some(&(1, 1)));
    assert_eq!(load.get(&ada), None);
    sql(
        db,
        "UPDATE central_identity.ranked_matches SET state = 'void', finished_at = now()
         WHERE account_a = $1 AND state = 'reserved'",
        vec![uuid(ada).into()],
    )
    .await;
    assert!(
        store
            .admin_ranked_load(by, &[ben])
            .await
            .unwrap()
            .is_empty()
    );
}

async fn games_a_day(store: &AccountStore, db: &DatabaseConnection, cookie: &Token, ai: [u8; 16]) {
    let by = AdminSession::Website(cookie);
    let held = || async {
        let players = store.admin_ai_players(by).await.unwrap();
        let player = players.into_iter().find(|player| player.account == ai);
        player.unwrap().settings
    };
    let before = held().await;
    store.set_ai_daily_games(by, ai, Some(3)).await.unwrap();
    let after = held().await;
    assert_eq!(after.daily_games, Some(3));
    assert_eq!(
        AiPlayerSettings {
            daily_games: before.daily_games,
            ..after
        },
        before,
        "and nothing else changed"
    );
    let too_many = store.set_ai_daily_games(by, ai, Some(10_001)).await;
    assert_eq!(too_many, Err(Error::Rejected));
    let person = store.set_ai_daily_games(by, key(9), Some(1)).await;
    assert_eq!(person, Err(Error::Rejected));
    let changed = "SELECT count(*) AS n FROM central_identity.audit_events
                   WHERE account_id = $1 AND action = 'ai.changed'";
    assert_eq!(number(db, changed, vec![uuid(ai).into()]).await, 1);
    // Nor is one kept out like a person: it is switched off.
    let refused = store.bar_ranked(by, ai, 7, WHY).await;
    assert_eq!(refused, Err(Error::Rejected));
}

/// The stock ends at the first day without a task, and a task that was taken back is none.
async fn calendar(store: &AccountStore, db: &DatabaseConnection, cookie: &Token) {
    let by = AdminSession::Website(cookie);
    sql(
        db,
        "INSERT INTO central_identity.challenges (kind, starts_at, ends_at, description, digest,
             publication, withdrawn)
         SELECT 'daily', d.at, d.at + 86400, '{}', decode(repeat('85', 32), 'hex'), 'x', d.n = 3
         FROM (SELECT n, (extract(epoch FROM now())::bigint / 86400 + n) * 86400 AS at
               FROM generate_series(0, 4) n) d
         ON CONFLICT DO NOTHING",
        vec![],
    )
    .await;
    let read = store.admin_calendar(by).await.unwrap();
    let Calendar {
        ladder,
        stock,
        entries,
    } = &read;
    assert!(!ladder.is_empty(), "the season that runs");
    let daily = stock.iter().find(|stock| stock.kind == "daily").unwrap();
    assert_eq!(daily.days, 2);
    let next = entries
        .iter()
        .filter(|entry| entry.kind == "daily")
        .find(|entry| Some(entry.starts_at) == daily.until)
        .unwrap();
    assert_eq!(next.standing, Standing::Withdrawn);
    // Nothing of what a task is about is told to somebody who may still play it.
    let words = String::from_utf8(central_api::encode(&read).unwrap()).unwrap();
    assert!(!words.contains("digest") && !words.contains("description"));
    sql(
        db,
        "DELETE FROM central_identity.challenges WHERE digest = decode(repeat('85', 32), 'hex')",
        vec![],
    )
    .await;
}

/// Every session of the account ends, of the client and of the website, and no other's;
/// the password still opens it.
async fn signed_out(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    cookie: &Token,
    ada: Identity,
) {
    let by = AdminSession::Website(cookie);
    let client = login(store, keys, ada).await;
    let page = page_session(store, ada).await;
    // Approved, and not yet spent by the page.
    let code = approved_code(store, ada).await;
    let website = browser(store, ada).await;
    let sessions = "SELECT count(*) AS n FROM central_identity.sessions WHERE account_id = $1";
    let of = || vec![uuid(ada.account).into()];
    assert_eq!(number(db, sessions, of()).await, 3);
    store.sign_out_everywhere(by, ada.account).await.unwrap();
    assert_eq!(number(db, sessions, of()).await, 0);
    for ended in [
        Session::Native(&client),
        Session::Browser(&website),
        Session::Page(&page),
    ] {
        let refused = store.renew_session(ended).await;
        assert_eq!(refused.err(), Some(Error::Rejected));
    }
    let opened = opened(store, &code).await;
    assert_eq!(opened.err(), Some(Error::Rejected), "nor by a code");
    assert!(
        store.admin_calendar(by).await.is_ok(),
        "the administrator's"
    );
    store.sign_out_everywhere(by, ada.account).await.unwrap();
    assert_eq!(events(db, ada.account, "account.signed_out").await, 1);
    let nobody = store.sign_out_everywhere(by, key(9)).await;
    assert_eq!(nobody, Err(Error::Rejected));
    login(store, keys, ada).await;
}
