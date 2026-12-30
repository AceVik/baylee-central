//! The administration's statistics (migration 000069, `docs/administration.md`
//! §"Statistics (18 December 2026)"): the runtime reads the activity counts
//! and writes none; the operator's sweep writes today's, grows a week's
//! retention and never shrinks it, ignores AI players and deletes counts older
//! than 25 months; an administrator reads counts of accounts, games, leagues,
//! hosts and durations, and nobody else does. The suite shares its database
//! with every other, so each figure is checked by what this suite adds to it.
use super::admin::browser;
use super::{AccountStore, DatabaseConnection, Error, ServerKeys, Token, config, enroll};
use central_api::admin::AiPlayerSettings;
use central_api::admin::stats::{GameDay, Statistics};
use central_api::ranked::ai::AiKind;
use central_api::ranked::{Format, League};
use central_postgres::{ACTIVITY_MONTHS, Appointed, Counting, appoint_admin, sweep, sweep_with};

/// The sweep with the activity counts on, as the operator turns them on.
const COUNTING: Counting = Counting { activity: true };
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

const ORIGIN: &str = "https://stats-host.example";

pub(super) fn statement(sql: &str, values: Vec<sea_orm::Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

pub(super) async fn sql(db: &DatabaseConnection, text: &str, values: Vec<sea_orm::Value>) {
    db.execute_raw(statement(text, values)).await.unwrap();
}

pub(super) async fn number(
    db: &DatabaseConnection,
    text: &str,
    values: Vec<sea_orm::Value>,
) -> i64 {
    db.query_one_raw(statement(text, values))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "n")
        .unwrap()
}

pub(super) fn uuid(account: [u8; 16]) -> Uuid {
    Uuid::from_bytes(account)
}

/// Today's activity row as the sweep wrote it.
async fn today_row(db: &DatabaseConnection) -> (i64, i64) {
    let row = db
        .query_one_raw(statement(
            "SELECT daily::bigint AS daily, weekly::bigint AS weekly FROM central_identity.activity_days
             WHERE day = (pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date",
            vec![],
        ))
        .await
        .unwrap()
        .unwrap();
    (
        row.try_get("", "daily").unwrap(),
        row.try_get("", "weekly").unwrap(),
    )
}

/// A retention cell: of the accounts made in the week `weeks_ago` weeks
/// before this one, those counted for this week.
async fn cell(db: &DatabaseConnection, weeks_ago: i32) -> i64 {
    number(
        db,
        "SELECT COALESCE((SELECT accounts::bigint FROM central_identity.activity_weeks
             WHERE week = pg_catalog.date_trunc('week', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date
             AND cohort = pg_catalog.date_trunc('week', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - 7 * $1),
             0) AS n",
        vec![weeks_ago.into()],
    )
    .await
}

/// Moves the accounts' last password sign-in to `ago` before now.
async fn signed_in(db: &DatabaseConnection, accounts: &[[u8; 16]], ago: &str) {
    let ids: Vec<Uuid> = accounts.iter().copied().map(uuid).collect();
    sql(
        db,
        "UPDATE central_identity.accounts SET last_sign_in_at = pg_catalog.clock_timestamp() - $2::interval
         WHERE id = ANY($1)",
        vec![ids.into(), ago.into()],
    )
    .await;
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    grants(operator).await;
    let admin = enroll(store, keys, "stats-admin", "stats-admin").await;
    assert_eq!(
        appoint_admin(operator, "stats-admin").await,
        Ok(Appointed::Appointed)
    );
    let cookie = browser(store, admin).await;
    let outsider = enroll(store, keys, "stats-outsider", "stats-outsider").await;
    let stranger = browser(store, outsider).await;
    for days in [0, 367, u16::MAX] {
        assert_eq!(
            store.admin_statistics(&cookie, days).await,
            Err(Error::Rejected)
        );
    }
    assert_eq!(
        store.admin_statistics(&stranger, 30).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        store
            .admin_statistics(&Token::generate().unwrap(), 30)
            .await,
        Err(Error::Rejected)
    );
    let before = store.admin_statistics(&cookie, 1).await.unwrap();
    let mut people = Vec::new();
    for name in ["stats-ada", "stats-ben", "stats-cleo", "stats-dan"] {
        people.push(enroll(store, keys, name, name).await.account);
    }
    let (ai, _) = store
        .create_ai_player(
            &cookie,
            &AiPlayerSettings {
                kind: AiKind::House,
                profile: "house:expert".into(),
                label: "Haus-KI".into(),
                max_games: 1,
                daily_games: None,
                display_name: "StatsHaus".into(),
            },
            None,
        )
        .await
        .unwrap();
    activity(operator, &people, ai).await;
    figures(store, operator, &cookie, &before, &people, ai).await;

    let accounts: Vec<Uuid> = [admin.account, outsider.account, ai]
        .into_iter()
        .chain(people)
        .map(uuid)
        .collect();
    sql(
        operator,
        "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
        vec![accounts.into()],
    )
    .await;
    super::admin_sums::run(store, operator, keys).await;
}

/// The runtime reads both tables and can write neither, and refuses to
/// start with a right to.
async fn grants(operator: &DatabaseConnection) {
    let runtime =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    for table in ["activity_days", "activity_weeks"] {
        runtime
            .execute_unprepared(&format!("SELECT count(*) FROM central_identity.{table}"))
            .await
            .unwrap();
    }
    for statement in [
        "INSERT INTO central_identity.activity_days VALUES ('2000-01-03', 0, 0)",
        "UPDATE central_identity.activity_days SET daily = 0",
        "DELETE FROM central_identity.activity_days",
        "TRUNCATE central_identity.activity_days",
        "INSERT INTO central_identity.activity_weeks VALUES ('2000-01-03', '2000-01-03', 0)",
        "UPDATE central_identity.activity_weeks SET accounts = 0",
        "DELETE FROM central_identity.activity_weeks",
    ] {
        assert!(
            runtime.execute_unprepared(statement).await.is_err(),
            "{statement}"
        );
    }
    runtime.close().await.unwrap();
    for (change, undo) in [
        (
            "GRANT INSERT ON central_identity.activity_days TO central_runtime",
            "REVOKE INSERT ON central_identity.activity_days FROM central_runtime",
        ),
        (
            "GRANT DELETE ON central_identity.activity_weeks TO central_runtime",
            "REVOKE DELETE ON central_identity.activity_weeks FROM central_runtime",
        ),
        (
            "REVOKE SELECT ON central_identity.activity_weeks FROM central_runtime",
            "GRANT SELECT ON central_identity.activity_weeks TO central_runtime",
        ),
    ] {
        operator.execute_unprepared(change).await.unwrap();
        let refused =
            AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
                .await
                .is_err();
        operator.execute_unprepared(undo).await.unwrap();
        assert!(refused, "{change}");
    }
}

/// The sweep's counts: people with a password sign-in in the day and the
/// week before it, never an AI player; a week's retention that only grows;
/// counts older than 25 months deleted.
async fn activity(operator: &DatabaseConnection, people: &[[u8; 16]], ai: [u8; 16]) {
    // off unless the operator turns it on: the sweep counts nothing
    sweep(operator).await.unwrap();
    let rows = "SELECT (SELECT count(*) FROM central_identity.activity_days)
         + (SELECT count(*) FROM central_identity.activity_weeks) AS n";
    assert_eq!(number(operator, rows, vec![]).await, 0);
    sweep_with(operator, COUNTING).await.unwrap();
    let (daily, weekly) = today_row(operator).await;
    let this_week = cell(operator, 0).await;
    let earlier = cell(operator, 2).await;
    // two signed in an hour ago, one three days ago, one a month ago; one
    // of the first two was made two weeks ago; the AI "signed in" too
    signed_in(operator, &people[..2], "1 hour").await;
    signed_in(operator, &people[2..3], "3 days").await;
    signed_in(operator, &people[3..], "30 days").await;
    signed_in(operator, &[ai], "1 hour").await;
    sql(
        operator,
        "UPDATE central_identity.accounts SET created_at = created_at - interval '14 days' WHERE id = $1",
        vec![uuid(people[1]).into()],
    )
    .await;
    let swept = sweep_with(operator, COUNTING).await.unwrap();
    assert_eq!(swept.activity, 0);
    assert_eq!(today_row(operator).await, (daily + 2, weekly + 3));
    // this week's cohort: the one made now and signed in an hour ago, and
    // the one three days ago where that is still this week
    let three_days_this_week = number(
        operator,
        "SELECT (pg_catalog.clock_timestamp() - interval '3 days' >=
             (pg_catalog.date_trunc('week', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'))::integer::bigint AS n",
        vec![],
    )
    .await;
    assert_eq!(
        cell(operator, 0).await,
        this_week + 1 + three_days_this_week
    );
    assert_eq!(cell(operator, 2).await, earlier + 1);
    // a last sign-in that moved back (as a later restore might) shrinks no
    // week's count; the day's counts follow it
    signed_in(operator, &people[..1], "40 days").await;
    sweep_with(operator, COUNTING).await.unwrap();
    assert_eq!(
        cell(operator, 0).await,
        this_week + 1 + three_days_this_week
    );
    assert_eq!(today_row(operator).await, (daily + 1, weekly + 2));
    signed_in(operator, &people[..1], "1 hour").await;
    sweep_with(operator, COUNTING).await.unwrap();
    // older than 25 months: deleted by the sweep, and counted, also while
    // the counting is off
    sql(
        operator,
        "INSERT INTO central_identity.activity_days VALUES
             ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - pg_catalog.make_interval(months => $1, days => 1), 1, 2)",
        vec![ACTIVITY_MONTHS.into()],
    )
    .await;
    sql(
        operator,
        "INSERT INTO central_identity.activity_weeks VALUES
             (pg_catalog.date_trunc('week', (pg_catalog.clock_timestamp() AT TIME ZONE 'UTC') - pg_catalog.make_interval(months => $1, days => 14))::date,
              pg_catalog.date_trunc('week', (pg_catalog.clock_timestamp() AT TIME ZONE 'UTC') - pg_catalog.make_interval(months => $1, days => 7))::date, 1)",
        vec![ACTIVITY_MONTHS.into()],
    )
    .await;
    assert_eq!(sweep(operator).await.unwrap().activity, 2);
    assert_eq!(
        number(
            operator,
            "SELECT count(*)::bigint AS n FROM central_identity.activity_days
             WHERE day < (pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - pg_catalog.make_interval(months => $1)",
            vec![ACTIVITY_MONTHS.into()],
        )
        .await,
        0
    );
}

/// A match made now between `a` and `b`, as `state` says, with receipts
/// when it is finished and how an AI match was made.
pub(super) async fn made(
    operator: &DatabaseConnection,
    [a, b]: [[u8; 16]; 2],
    format: Format,
    state: &str,
    outcome: i16,
    arranged: Option<&str>,
) {
    let id: Uuid = operator
        .query_one_raw(statement(
            "INSERT INTO central_identity.ranked_matches
                 (season_id, format, account_a, account_b, commitment_a, commitment_b, claimed_a, claimed_b,
                  start_fingerprint, host_id, ranked_epoch, origin, state, game_id, outcome, finished_at)
             VALUES ((SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1), $1::text,
                 $2::uuid, $3::uuid, $4::bytea, $4::bytea, true, true, $4::bytea, $3::uuid, 1, $5::text,
                 $6::text, pg_catalog.uuidv7(), CASE WHEN $6::text = 'finished' THEN $7::smallint END,
                 pg_catalog.clock_timestamp() + interval '600 seconds')
             RETURNING id",
            vec![
                format.as_str().into(),
                uuid(a).into(),
                uuid(b).into(),
                vec![7_u8; 32].into(),
                ORIGIN.into(),
                state.into(),
                outcome.into(),
            ],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "id")
        .unwrap();
    if state == "finished" {
        sql(
            operator,
            "INSERT INTO central_identity.ranked_receipts
                 (match_id, account_id, format, opponent_id, opponent_established, elo_gap, outcome, elo, delta,
                  before_rank, after_rank, deck_result)
             SELECT m.id, s.account, m.format, s.opponent, true, 0, s.mark, 1500, 0, '{}', '{}', '{}'
             FROM central_identity.ranked_matches m,
                 LATERAL (VALUES
                     (m.account_a, m.account_b, CASE m.outcome WHEN 1 THEN 1 WHEN 2 THEN -1 ELSE 0 END),
                     (m.account_b, m.account_a, CASE m.outcome WHEN 2 THEN 1 WHEN 1 THEN -1 ELSE 0 END))
                     AS s(account, opponent, mark)
             WHERE m.id = $1",
            vec![id.into()],
        )
        .await;
    }
    if let Some(arranged) = arranged {
        sql(
            operator,
            "INSERT INTO central_identity.ai_matches (match_id, arranged, ai_seats)
             VALUES ($1, $2::text, CASE WHEN $2::text = 'carousel' THEN 3 ELSE 2 END)",
            vec![id.into(), arranged.into()],
        )
        .await;
    }
}

fn day_of(stats: &Statistics, format: Format) -> GameDay {
    let today = stats.first_day;
    stats
        .games
        .iter()
        .find(|day| day.day == today && day.format == format)
        .copied()
        .unwrap_or(GameDay {
            day: today,
            format,
            finished: 0,
            void: 0,
            fill_in: 0,
            carousel: 0,
        })
}

/// The suite's games, made now: a person beats the AI that filled their
/// search and loses to it in another format; two people draw, and void one
/// more. Three of the running season's players stand in a league after their
/// ten placement games, and a fourth is still placing.
async fn played(operator: &DatabaseConnection, people: &[[u8; 16]], ai: [u8; 16]) {
    let [ada, ben, cleo, ..] = people else {
        panic!("four people");
    };
    // a person beats the AI that filled their search and loses to it in
    // another format; two people draw, and void one more
    made(
        operator,
        [*ada, ai],
        Format::Standard,
        "finished",
        1,
        Some("fill_in"),
    )
    .await;
    made(
        operator,
        [*ben, *cleo],
        Format::Standard,
        "finished",
        0,
        None,
    )
    .await;
    made(operator, [*ben, *cleo], Format::Standard, "void", 0, None).await;
    made(
        operator,
        [ai, *ada],
        Format::Highlander,
        "finished",
        1,
        Some("fill_in"),
    )
    .await;
    // the running season's leagues
    sql(
        operator,
        "INSERT INTO central_identity.ranked_ratings
             (season_id, format, account_id, league, games, wins, losses)
         SELECT s.id, 'commander', a.id, 7, n.games, n.games - n.losses, n.losses
         FROM central_identity.ranked_seasons s, unnest($1::uuid[]) a(id),
             LATERAL (SELECT CASE WHEN a.id = $2 THEN 3 ELSE 10 END AS games,
                 CASE WHEN a.id = $2 THEN 0 ELSE 4 END AS losses) n
         WHERE s.starts_at <= pg_catalog.clock_timestamp()
         AND (s.ends_at IS NULL OR s.ends_at > pg_catalog.clock_timestamp())",
        vec![
            vec![uuid(*ada), uuid(*ben), uuid(*cleo), uuid(ai)].into(),
            uuid(*cleo).into(),
        ],
    )
    .await;
}

/// The read: what this suite adds to accounts, games, leagues, hosts and
/// durations, and the sweep's counts as the table has them; no answer
/// names an account.
async fn figures(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &Token,
    before: &Statistics,
    people: &[[u8; 16]],
    ai: [u8; 16],
) {
    played(operator, people, ai).await;
    let after = store.admin_statistics(cookie, 1).await.unwrap();
    assert_eq!(after.first_day, before.first_day);
    assert_eq!(after.accounts.people, before.accounts.people + 4);
    assert_eq!(after.accounts.ai, before.accounts.ai + 1);
    let new_today = |stats: &Statistics| {
        stats
            .new_accounts
            .iter()
            .find(|day| day.day == stats.first_day)
            .map_or(0, |day| day.count)
    };
    // the admin and the outsider were made before the first read; one of
    // the four was moved two weeks back
    assert_eq!(new_today(&after), new_today(before) + 3);
    let (standard, earlier) = (
        day_of(&after, Format::Standard),
        day_of(before, Format::Standard),
    );
    assert_eq!(
        (
            standard.finished,
            standard.void,
            standard.fill_in,
            standard.carousel
        ),
        (
            earlier.finished + 2,
            earlier.void + 1,
            earlier.fill_in + 1,
            earlier.carousel
        )
    );
    let (highlander, earlier) = (
        day_of(&after, Format::Highlander),
        day_of(before, Format::Highlander),
    );
    assert_eq!(
        (highlander.finished, highlander.fill_in),
        (earlier.finished + 1, earlier.fill_in + 1)
    );
    // the person won one and lost one against the AI
    assert_eq!(
        after.people_against_ai.wins,
        before.people_against_ai.wins + 1
    );
    assert_eq!(
        after.people_against_ai.losses,
        before.people_against_ai.losses + 1
    );
    assert_eq!(
        after.people_against_ai.draws,
        before.people_against_ai.draws
    );
    let league = |stats: &Statistics, league| {
        stats
            .leagues
            .iter()
            .find(|l| l.format == Format::Commander && l.league == league)
            .map_or((0, 0), |l| (l.people, l.ai))
    };
    // the stored seventh league is Diamond; a player still placing is Unranked
    let (diamond, placing) = (League::Diamond, League::Unranked);
    assert_eq!(League::PLACED[7], diamond);
    assert_eq!(
        league(&after, diamond),
        (league(before, diamond).0 + 2, league(before, diamond).1 + 1)
    );
    assert_eq!(
        league(&after, placing),
        (league(before, placing).0 + 1, league(before, placing).1)
    );
    // a host of its own: exactly this suite's three finished games
    assert!(
        after
            .hosts
            .iter()
            .any(|host| host.origin == ORIGIN && host.games == 3)
    );
    for durations in &after.durations {
        assert!(durations.games > 0 && durations.median <= durations.p90);
    }
    counted(store, operator, cookie, &after, people, ai).await;
}

/// The sweep's counts as the tables hold them, and nothing in the answer
/// that names an account.
async fn counted(
    store: &AccountStore,
    operator: &DatabaseConnection,
    cookie: &Token,
    after: &Statistics,
    people: &[[u8; 16]],
    ai: [u8; 16],
) {
    let (daily, weekly) = today_row(operator).await;
    let today = after.activity.last().unwrap();
    assert_eq!(
        (today.day, today.daily, today.weekly),
        (
            after.first_day,
            u64::try_from(daily).unwrap(),
            u64::try_from(weekly).unwrap()
        )
    );
    let this_week = after
        .retention
        .iter()
        .find(|c| c.cohort == c.week && c.week > after.first_day - 7)
        .unwrap();
    assert_eq!(
        this_week.accounts,
        u64::try_from(cell(operator, 0).await).unwrap()
    );
    assert!(
        after
            .cohorts
            .iter()
            .any(|c| c.day == this_week.cohort && c.count >= 3)
    );
    // counts only: no account's id or name in the answer
    let text = String::from_utf8(
        central_api::encode(&central_api::admin::AdminAnswer::Statistics {
            statistics: Box::new(after.clone()),
        })
        .unwrap(),
    )
    .unwrap();
    for account in people.iter().chain([&ai]) {
        let bytes: Vec<String> = account.iter().map(u8::to_string).collect();
        assert!(!text.contains(&bytes.join(",")));
    }
    for word in [
        "stats-ada",
        "stats-ben",
        "StatsHaus",
        "Haus-KI",
        "username",
        "display_name",
        "\"id\"",
    ] {
        assert!(!text.contains(word), "{word}");
    }
    // a period of 366 days is read too
    let year = store.admin_statistics(cookie, 366).await.unwrap();
    assert_eq!(year.first_day, after.first_day - 365);
}
