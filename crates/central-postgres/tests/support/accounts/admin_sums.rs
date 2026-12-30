//! The administration's sums from the game client (migration 000082,
//! `docs/administration.md` §"From the game client (25 December 2026)"): the
//! ladder, the AI players' results, the tasks and the Tower, and the chat's
//! counts, each beside the period before. The suite shares its database with
//! every other, so each figure is checked by what this suite adds to it.
use super::admin::browser;
use super::admin_stats::{made, number, sql, uuid};
use super::{AccountStore, DatabaseConnection, Error, ServerKeys, Token, enroll};
use central_api::admin::AiPlayerSettings;
use central_api::admin::sums::{Challenges, ChatSums, Ladder, Movement, Tally};
use central_api::ranked::Format;
use central_api::ranked::ai::AiKind;
use central_postgres::{AdminSession, Appointed, appoint_admin};
use sea_orm::prelude::Uuid;

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let admin = enroll(store, keys, "sums-admin", "sums-admin").await;
    assert_eq!(
        appoint_admin(operator, "sums-admin").await,
        Ok(Appointed::Appointed)
    );
    let cookie = browser(store, admin).await;
    let ada = enroll(store, keys, "sums-ada", "sums-ada").await;
    let ben = enroll(store, keys, "sums-ben", "sums-ben").await;
    let stranger = browser(store, ada).await;
    let (ai, _) = store
        .create_ai_player(
            &cookie,
            &AiPlayerSettings {
                kind: AiKind::House,
                profile: "house:expert".into(),
                label: "Sums".into(),
                max_games: 1,
                daily_games: None,
                display_name: "SumsHaus".into(),
            },
            None,
        )
        .await
        .unwrap();
    refused(store, &cookie, &stranger).await;

    let by = AdminSession::Website(&cookie);
    let before = store.admin_ladder(by, 1).await.unwrap();
    games(operator, ada.account, ben.account, ai).await;
    ladder(&before, &store.admin_ladder(by, 1).await.unwrap());
    ais(store, by, ai).await;
    chat(store, operator, by).await;

    let accounts: Vec<Uuid> = [admin.account, ada.account, ben.account, ai]
        .map(uuid)
        .into();
    sql(
        operator,
        "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
        vec![accounts.into()],
    )
    .await;
}

/// Nobody but an administrator, and no period that is none.
/// Every match made by the ranked suite until here has its waits: of both
/// people, of the one whom an AI was given to, or of none among AI players.
pub(super) async fn waits_are_kept(db: &DatabaseConnection, arranged: &str, people: i32) {
    let kept = |held: &str| {
        format!(
            "SELECT count(*) AS n FROM central_identity.ranked_waits w
                LEFT JOIN central_identity.ai_matches a ON a.match_id = w.match_id
             WHERE COALESCE(a.arranged, 'people') = $1
                AND num_nonnulls(w.waited_a, w.waited_b) {held} $2"
        )
    };
    let of = || vec![arranged.into(), people.into()];
    assert!(number(db, &kept("="), of()).await > 0, "{arranged}");
    assert_eq!(number(db, &kept("<>"), of()).await, 0, "{arranged}");
}

async fn refused(store: &AccountStore, cookie: &Token, stranger: &Token) {
    let unknown = Token::generate().unwrap();
    for (session, days) in [(cookie, 0), (cookie, 367), (stranger, 7), (&unknown, 7)] {
        let by = AdminSession::Website(session);
        let answers = [
            store.admin_ladder(by, days).await.err(),
            store.admin_ai_results(by, days).await.err(),
            store.admin_challenges(by, days).await.err(),
            store.admin_chat_health(by, days).await.err(),
        ];
        assert_eq!(answers, [Some(Error::Rejected); 4], "{days} days");
    }
}

/// Ada beats the AI that filled their search and goes up, and beats Ben, who
/// goes down; the AI beats Ben in a match of the carousel, which is no search.
/// One more of Ada's wins was yesterday.
async fn games(operator: &DatabaseConnection, ada: [u8; 16], ben: [u8; 16], ai: [u8; 16]) {
    let standard = Format::Standard;
    let finished = "finished";
    made(operator, [ada, ai], standard, finished, 1, Some("fill_in")).await;
    made(operator, [ada, ben], standard, finished, 1, None).await;
    made(operator, [ben, ai], standard, finished, 2, Some("carousel")).await;
    made(operator, [ada, ben], Format::Highlander, finished, 1, None).await;
    // Two in one match, and one whom an AI was given to.
    sql(
        operator,
        "INSERT INTO central_identity.ranked_waits (match_id, waited_a, waited_b)
         SELECT m.id, 30, CASE WHEN m.account_b = $1 THEN 90 END
         FROM central_identity.ranked_matches m WHERE m.account_a = $2 AND m.format = 'standard'",
        vec![uuid(ben).into(), uuid(ada).into()],
    )
    .await;
    for (account, delta, elo, was, is) in [
        (
            ada,
            20,
            1520,
            r#"{"league":"silver","division":1}"#,
            r#"{"league":"gold","division":3}"#,
        ),
        (
            ben,
            -15,
            1485,
            r#"{"league":"gold","division":2}"#,
            r#"{"league":"gold","division":3}"#,
        ),
        (
            ai,
            5,
            1605,
            r#"{"league":"unranked"}"#,
            r#"{"league":"gold","division":3}"#,
        ),
    ] {
        sql(
            operator,
            "UPDATE central_identity.ranked_receipts SET delta = $2, elo = $3,
                 before_rank = $4::jsonb, after_rank = $5::jsonb WHERE account_id = $1",
            vec![
                uuid(account).into(),
                delta.into(),
                elo.into(),
                was.into(),
                is.into(),
            ],
        )
        .await;
    }
    sql(
        operator,
        "UPDATE central_identity.ranked_receipts SET settled_at = settled_at - interval '1 day'
         WHERE account_id = ANY($1) AND format = 'highlander'",
        vec![vec![uuid(ada), uuid(ben)].into()],
    )
    .await;
    sql(
        operator,
        "INSERT INTO central_identity.ranked_ratings
             (season_id, format, account_id, league, games, wins, losses, elo)
         SELECT s.id, 'commander', a.id, 7, 10, 6, 4, CASE WHEN a.id = $2 THEN 1650 ELSE 1549 END
         FROM central_identity.ranked_seasons s, unnest($1::uuid[]) a(id)
         WHERE s.starts_at <= pg_catalog.clock_timestamp()
         AND (s.ends_at IS NULL OR s.ends_at > pg_catalog.clock_timestamp())",
        vec![vec![uuid(ada), uuid(ben), uuid(ai)].into(), uuid(ai).into()],
    )
    .await;
}

fn ladder(before: &Ladder, after: &Ladder) {
    let (was, is) = (before.now, after.now);
    assert_eq!(is.matches, was.matches + 3, "the carousel's is no search");
    assert_eq!(is.filled, was.filled + 1);
    assert_eq!(is.waits, was.waits + 3);
    assert!(is.median_wait_secs <= is.p90_wait_secs && is.p90_wait_secs.is_some());
    let more = |is: Movement, was: Movement| (is.results - was.results, is.gained - was.gained);
    assert_eq!(more(is.people, was.people), (4, 20 + 20 - 15 - 15));
    assert_eq!(more(is.ais, was.ais), (2, 10));
    assert_eq!(is.up, was.up + 2, "an AI's league counts for nothing");
    assert_eq!(is.down, was.down + 2);
    let yesterday = (after.before.people.results, before.before.people.results);
    assert_eq!(yesterday.0, yesterday.1 + 2);

    let results: u64 = after.days.iter().map(|day| day.people.results).sum();
    assert_eq!(results, is.people.results, "the days are the period");
    assert!(
        after
            .days
            .iter()
            .all(|day| day.people.results == 0 || day.people.mean.is_some())
    );

    let commander = |ladder: &Ladder| {
        let formats = &ladder.formats;
        formats
            .iter()
            .find(|of| of.format == Format::Commander)
            .cloned()
    };
    let accounts = |spread: Option<u64>| spread.unwrap_or(0);
    let old = commander(before);
    let new = commander(after).expect("three have a rating");
    assert_eq!(
        new.people.accounts,
        accounts(old.as_ref().map(|of| of.people.accounts)) + 2
    );
    assert_eq!(
        new.ais.accounts,
        accounts(old.as_ref().map(|of| of.ais.accounts)) + 1
    );
    let step = new.people.steps.iter().find(|step| step.from == 1500);
    assert!(
        step.is_some_and(|step| step.accounts >= 2),
        "1549 is on the step from 1500"
    );
    assert!(new.ais.steps.iter().any(|step| step.from == 1600));
    for spread in [&new.people, &new.ais] {
        let all: u64 = spread.steps.iter().map(|step| step.accounts).sum();
        assert_eq!(all, spread.accounts);
    }
}

async fn ais(store: &AccountStore, by: AdminSession<'_>, ai: [u8; 16]) {
    let players = store.admin_ai_results(by, 1).await.unwrap();
    let ours = players.iter().find(|player| player.account == ai).unwrap();
    assert_eq!(ours.display_name.as_deref(), Some("SumsHaus"));
    let tally = |games, won| Tally {
        games,
        won,
        drawn: 0,
    };
    assert_eq!((ours.now.people, ours.now.ais), (tally(2, 1), tally(0, 0)));
    assert!(ours.now.median_secs.is_some_and(|secs| secs >= 590));
    assert_eq!(ours.before.people, tally(0, 0));
}

/// The runtime adds to today's counts; an administrator reads them by the word
/// the sender was told.
async fn chat(store: &AccountStore, operator: &DatabaseConnection, by: AdminSession<'_>) {
    let was = store.admin_chat_health(by, 1).await.unwrap();
    let counts = [("sent", 3), ("busy", 1)];
    store.count_chat(&counts).await.unwrap();
    store.count_chat(&counts).await.unwrap();
    sql(
        operator,
        "INSERT INTO central_identity.chat_days VALUES
             ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - 1, 'conflict', 7)",
        vec![],
    )
    .await;
    let is = store.admin_chat_health(by, 1).await.unwrap();
    let busy = |sums: &ChatSums, word| {
        let mut refused = sums.refused.iter();
        refused
            .find(|of| of.reason == word)
            .map_or(0, |of| of.count)
    };
    assert_eq!(is.now.accepted, was.now.accepted + 6);
    assert_eq!(busy(&is.now, "busy"), busy(&was.now, "busy") + 2);
    assert_eq!(busy(&is.before, "conflict"), 7);
    let [today] = &is.days[..] else {
        panic!("one day: {:?}", is.days);
    };
    assert_eq!(today.accepted, is.now.accepted);
    assert!(
        is.since
            .is_some_and(|since| since == (today.day - 1) * 86_400)
    );
    assert!(is.accounts <= is.devices);
    sql(
        operator,
        "DELETE FROM central_identity.chat_days WHERE answer = 'conflict' OR day >= $1::date",
        vec!["2000-01-01".into()],
    )
    .await;
}

/// After the challenges' own suite: what it left behind, counted here and
/// there.
pub(super) async fn played(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let admin = enroll(store, keys, "sums-played", "sums-played").await;
    appoint_admin(operator, "sums-played").await.unwrap();
    let cookie = browser(store, admin).await;
    let told = store
        .admin_challenges(AdminSession::Website(&cookie), 2)
        .await
        .unwrap();
    for kind in &told.kinds {
        let count = async |state: &str| {
            let sql = format!(
                "SELECT count(*) AS n FROM central_identity.challenge_attempts
                 WHERE kind = $1 AND started_at IS NOT NULL AND {state}"
            );
            u64::try_from(number(operator, &sql, vec![kind.kind.clone().into()]).await).unwrap()
        };
        let now = kind.now;
        assert_eq!(now.begun, count("true").await, "{}", kind.kind);
        assert!(now.begun > 0 && now.players > 0 && now.players <= now.begun);
        assert_eq!(now.won, count("state = 'won'").await);
        assert_eq!(now.lost, count("state = 'lost'").await);
        assert_eq!(now.given_up, count("state = 'abandoned'").await);
        assert_eq!(now.void, count("state = 'void'").await);
        assert_eq!(now.median_turn.is_some(), now.won > 0);
    }
    expeditions(operator, &told).await;
    let ids = vec![vec![uuid(admin.account)].into()];
    sql(
        operator,
        "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
        ids,
    )
    .await;
}

async fn expeditions(operator: &DatabaseConnection, told: &Challenges) {
    let begun = |kind| {
        told.kinds
            .iter()
            .find(|of| of.kind == kind)
            .map(|of| of.now.begun)
    };
    let tasks: u64 = told.tasks.iter().map(|task| task.tries.begun).sum();
    assert_eq!(
        Some(tasks),
        begun("daily").zip(begun("weekly")).map(|(a, b)| a + b)
    );
    let runs = &told.tower.now;
    let all = "SELECT count(*) AS n FROM central_identity.tower_runs";
    assert_eq!(
        runs.begun,
        u64::try_from(number(operator, all, vec![]).await).unwrap()
    );
    assert!(runs.begun > 0);
    assert_eq!(
        runs.begun,
        runs.conquered + runs.exhausted + runs.given_up + runs.open
    );
    assert_eq!(runs.cleared.iter().sum::<u64>(), runs.begun);
    let duels = "SELECT count(*) AS n FROM central_identity.challenge_attempts
        WHERE kind = 'tower' AND started_at IS NOT NULL";
    let floors: u64 = told
        .tower
        .floors
        .iter()
        .map(|floor| floor.tries.begun)
        .sum();
    assert_eq!(
        floors,
        u64::try_from(number(operator, duels, vec![]).await).unwrap()
    );
    assert!(
        told.tower
            .floors
            .iter()
            .all(|floor| (1..=5).contains(&floor.floor))
    );
    assert_eq!(told.tower.before.begun, 0);
}
