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
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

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
    let ai = ai(store, &cookie, "Orders").await;
    let gateway = host(store, db, &cookie, ben).await;

    nobody_else(store, &stranger, [ada.account, ai, gateway]).await;
    kept_out(store, db, &cookie, [(ada, &ada_token), (ben, &ben_token)]).await;
    let_in_again(store, db, &cookie, (ada, &ada_token)).await;
    at_the_same_time(store, db, &cookie, (ada, &ada_token)).await;
    hosts(store, db, &cookie, [ada.account, ben.account]).await;
    games_a_day(store, db, &cookie, ai).await;
    calendar(store, db, &cookie).await;
    signed_out(store, db, keys, &cookie, ada).await;
    out_of_the_audit(store, db, keys, &cookie, admin).await;
    behind_a_deletion(store, db, keys, &cookie).await;
    once_for_those_before(store, db, &cookie, ada).await;
    an_old_sign_in(store, db, (admin, &cookie), [ada.account, ai, gateway]).await;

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

async fn ai(store: &AccountStore, cookie: &Token, name: &str) -> [u8; 16] {
    let settings = AiPlayerSettings {
        kind: AiKind::Model,
        profile: format!("model:{}", name.to_lowercase()),
        label: name.into(),
        max_games: 2,
        daily_games: Some(12),
        display_name: format!("{name}Model"),
    };
    let made = store.create_ai_player(cookie, &settings, None).await;
    made.unwrap().0
}

/// An approved gateway of `owner` that may host ranked matches.
async fn host(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    owner: Identity,
) -> [u8; 16] {
    sql(
        db,
        "INSERT INTO central_identity.gateways
             (owner_id, origin, name, version, website, credential_digest, heartbeat_digest)
         VALUES ($1, 'https://orders-host.example', 'Orders', '0', 'https://orders-host.example/',
             decode(repeat('51', 32), 'hex'), decode(repeat('52', 32), 'hex'))",
        vec![uuid(owner.account).into()],
    )
    .await;
    let (gateways, _) = store.admin_gateways(cookie, None, None).await.unwrap();
    let gateway = gateways
        .iter()
        .find(|gateway| gateway.origin == "https://orders-host.example")
        .unwrap()
        .id;
    store
        .set_gateway_approval(cookie, gateway, true)
        .await
        .unwrap();
    store
        .set_ranked_verification(cookie, gateway, true)
        .await
        .unwrap();
    gateway
}

/// Whether the gateway may host ranked matches.
async fn hosting(db: &DatabaseConnection, gateway: [u8; 16]) -> bool {
    let of = "SELECT count(*) AS n FROM central_identity.gateway_approvals
              WHERE gateway_id = $1 AND ranked_verified";
    number(db, of, vec![uuid(gateway).into()]).await == 1
}

/// What lets somebody in, or lets more be played, needs a young sign-in, and so does
/// whatever is done to another administrator; what ends or keeps out does not.
async fn an_old_sign_in(
    store: &AccountStore,
    db: &DatabaseConnection,
    (admin, cookie): (Identity, &Token),
    [ada, ai, gateway]: [[u8; 16]; 3],
) {
    let by = AdminSession::Website(cookie);
    assert!(hosting(db, gateway).await);
    store.bar_ranked(by, ada, 1, WHY).await.unwrap();
    age(db, admin, 31).await;
    for refused in [
        store.lift_ranked_bar(by, ada).await,
        store.set_ai_daily_games(by, ai, Some(1)).await,
        store.set_ranked_verification(by, gateway, false).await,
    ] {
        assert_eq!(refused, Err(Error::Rejected));
    }
    assert!(hosting(db, gateway).await, "it still hosts");
    store.bar_ranked(by, ada, 1, WHY).await.unwrap();
    store.sign_out_everywhere(by, ada).await.unwrap();

    // Once she is an administrator herself, both ask for it.
    let before = events(db, ada, "account.ranked_barred").await;
    assert_eq!(
        appoint_admin(db, "orders-ada").await,
        Ok(Appointed::Appointed)
    );
    for refused in [
        store.bar_ranked(by, ada, 1, WHY).await,
        store.sign_out_everywhere(by, ada).await,
    ] {
        assert_eq!(refused, Err(Error::Rejected));
    }
    assert_eq!(events(db, ada, "account.ranked_barred").await, before);
    // Not for one's own account: that is no act against another.
    store.bar_ranked(by, admin.account, 1, WHY).await.unwrap();
    age(db, admin, -31).await;
    store.bar_ranked(by, ada, 1, WHY).await.unwrap();
    store.lift_ranked_bar(by, ada).await.unwrap();
    store
        .set_ranked_verification(by, gateway, false)
        .await
        .unwrap();
    assert!(!hosting(db, gateway).await);
}

/// Every audit event `actor` wrote since `first`: what, about whom, and the detail.
async fn written(
    db: &DatabaseConnection,
    actor: Identity,
    since: i64,
) -> Vec<(String, Option<Uuid>, Option<String>)> {
    db.query_all_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT action, account_id, detail::text AS detail FROM central_identity.audit_events
         WHERE actor_account = $1 AND at IS NOT NULL ORDER BY id OFFSET $2",
        vec![uuid(actor.account).into(), since.into()],
    ))
    .await
    .unwrap()
    .iter()
    .map(|row| {
        (
            row.try_get("", "action").unwrap(),
            row.try_get("", "account_id").unwrap(),
            row.try_get("", "detail").unwrap(),
        )
    })
    .collect()
}

async fn so_far(db: &DatabaseConnection, actor: Identity) -> i64 {
    let of = "SELECT count(*) AS n FROM central_identity.audit_events WHERE actor_account = $1";
    number(db, of, vec![uuid(actor.account).into()]).await
}

/// Whoever deletes their account leaves the audit: what was done to them, when and by whom
/// stays, their id does not, nor the numbers others knew them by. An AI player's does.
async fn out_of_the_audit(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    cookie: &Token,
    admin: Identity,
) {
    let by = AdminSession::Website(cookie);
    let (cleo, _) = person(store, keys, "orders-cleo").await;
    let (dora, _) = person(store, keys, "orders-dora").await;
    let robot = ai(store, cookie, "Leaver").await;
    let since = so_far(db, admin).await;
    store
        .set_tag(cookie, cleo.account, 180_150_085)
        .await
        .unwrap();
    store.bar_ranked(by, cleo.account, 7, WHY).await.unwrap();
    store.lift_ranked_bar(by, cleo.account).await.unwrap();
    store.sign_out_everywhere(by, cleo.account).await.unwrap();
    store
        .issue_reset(cookie, cleo.account, &[0x85; 32])
        .await
        .unwrap();
    store.bar_ranked(by, dora.account, 7, WHY).await.unwrap();
    store.set_ai_daily_games(by, robot, Some(3)).await.unwrap();
    let before = written(db, admin, since).await;
    let (hers, his) = (Some(uuid(cleo.account)), Some(uuid(dora.account)));
    assert_eq!(before.iter().filter(|event| event.1 == hers).count(), 5);
    assert!(before[0].2.as_ref().unwrap().contains("180150085"));

    let native = login(store, keys, cleo).await;
    let session = Session::Native(&native);
    let (credential, _) = store.deletion_start(session).await.unwrap();
    store.delete_account(session, &credential).await.unwrap();
    store.remove_ai_player(cookie, robot).await.unwrap();

    let after = written(db, admin, since).await;
    let acts = [
        "account.tag_changed",
        "account.ranked_barred",
        "account.ranked_bar_lifted",
        "account.signed_out",
        "account.reset_issued",
    ];
    for (event, action) in after.iter().zip(acts) {
        assert_eq!(event, &(action.to_owned(), None, None));
    }
    let robot = Some(uuid(robot));
    let rest: Vec<_> = after[acts.len()..]
        .iter()
        .map(|event| (event.0.as_str(), event.1))
        .collect();
    assert_eq!(
        rest,
        [
            ("account.ranked_barred", his),
            ("ai.changed", robot),
            ("ai.removed", robot)
        ],
        "nobody else's"
    );
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE id = $1",
        vec![uuid(dora.account).into()],
    )
    .await;
}

/// An act beside a deletion leaves no id behind it, whichever is first.
async fn behind_a_deletion(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    cookie: &Token,
) {
    let by = AdminSession::Website(cookie);
    for round in 0..8 {
        let (leaver, _) = person(store, keys, &format!("orders-leaver-{round}")).await;
        store.bar_ranked(by, leaver.account, 7, WHY).await.unwrap();
        let native = login(store, keys, leaver).await;
        let session = Session::Native(&native);
        let (credential, _) = store.deletion_start(session).await.unwrap();
        let (gone, lifted) = tokio::join!(
            store.delete_account(session, &credential),
            store.lift_ranked_bar(by, leaver.account)
        );
        gone.unwrap();
        lifted.unwrap();
        let named = "SELECT count(*) AS n FROM central_identity.audit_events WHERE account_id = $1";
        let of = vec![uuid(leaver.account).into()];
        assert_eq!(number(db, named, of).await, 0, "round {round}");
    }
}

/// The migration's one statement over what was there: it takes the id of an account that
/// is no more, and of none that is, and an AI player's stays.
async fn once_for_those_before(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
    ada: Identity,
) {
    const BARS: &str =
        include_str!("../../../../central-migration/src/m20261229_000085_ranked_bars.sql");
    let once = &BARS[BARS.find("UPDATE central_identity.audit_events e").unwrap()..];
    let (gone, robot) = (key(0x71), key(0x72));
    let named = |id: [u8; 16]| async move {
        let of = "SELECT count(*) AS n FROM central_identity.audit_events WHERE account_id = $1";
        number(db, of, vec![uuid(id).into()]).await
    };
    for (action, account) in [
        ("account.signed_out", gone),
        ("account.tag_changed", gone),
        ("ai.removed", robot),
    ] {
        sql(
            db,
            "INSERT INTO central_identity.audit_events (at, actor_kind, action, account_id, detail)
             VALUES (now() - interval '1 year', 'operator', $1, $2, '{\"from\": 1, \"to\": 2}')",
            vec![action.into(), uuid(account).into()],
        )
        .await;
    }
    let hers = named(ada.account).await;
    let all = "SELECT count(*) AS n FROM central_identity.audit_events";
    let events = number(db, all, vec![]).await;
    for _ in 0..2 {
        sql(db, once, vec![]).await;
        assert_eq!((named(gone).await, named(robot).await), (0, 1));
        assert_eq!(named(ada.account).await, hers);
        assert_eq!(number(db, all, vec![]).await, events, "no event goes");
    }
    let numbers = "SELECT count(*) AS n FROM central_identity.audit_events
                   WHERE action = 'account.tag_changed' AND account_id IS NULL
                   AND detail IS NOT NULL";
    assert_eq!(number(db, numbers, vec![]).await, 0);
    assert!(store.admin_audit(cookie, None, None).await.is_ok());
    sql(
        db,
        "DELETE FROM central_identity.audit_events
         WHERE actor_kind = 'operator' AND at < now() - interval '300 days'",
        vec![],
    )
    .await;
}

async fn nobody_else(
    store: &AccountStore,
    stranger: &Token,
    [account, ai, gateway]: [[u8; 16]; 3],
) {
    let unknown = Token::generate().unwrap();
    for session in [stranger, &unknown] {
        let by = AdminSession::Website(session);
        for refused in [
            store.sign_out_everywhere(by, account).await,
            store.bar_ranked(by, account, 7, WHY).await,
            store.lift_ranked_bar(by, account).await,
            store.set_ai_daily_games(by, ai, Some(1)).await,
            store.set_ranked_verification(session, gateway, false).await,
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
