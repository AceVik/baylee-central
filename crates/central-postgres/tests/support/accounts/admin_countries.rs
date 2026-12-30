//! Countries in the administration (migration 000070,
//! `docs/administration.md` §"Countries (18 December 2026)"): the runtime
//! adds one to a month's count of a country and an event and can do
//! nothing else to the table; an administrator reads the last 25 months
//! with every count below five without its number, and nobody else reads
//! them; the operator's sweep deletes the months before. The table holds
//! two letters, an event and a count, and no address or account.
use super::admin::browser;
use super::{AccountStore, DatabaseConnection, Error, ServerKeys, Token, config, enroll};
use central_api::admin::countries::{Country, CountryEvent, MONTHS};
use central_postgres::{Appointed, appoint_admin, sweep};
use sea_orm::{ConnectionTrait, DbBackend, Statement};

fn statement(sql: &str, values: Vec<sea_orm::Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

/// This month's count of `event` from `country`, 0 where there is none.
async fn stored(db: &DatabaseConnection, country: &str, event: &str) -> i64 {
    db.query_one_raw(statement(
        "SELECT COALESCE((SELECT count::bigint FROM central_identity.country_counts
             WHERE month = pg_catalog.date_trunc('month', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date
             AND country = $1 AND event = $2), 0) AS n",
        vec![country.into(), event.into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "n")
    .unwrap()
}

fn country(code: [u8; 2]) -> Country {
    Country::from_code(code).unwrap()
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    grants(operator).await;
    let admin = enroll(store, keys, "countries-admin", "countries-admin").await;
    assert_eq!(
        appoint_admin(operator, "countries-admin").await,
        Ok(Appointed::Appointed)
    );
    let cookie = browser(store, admin).await;
    let outsider = enroll(store, keys, "countries-outsider", "countries-outsider").await;
    let stranger = browser(store, outsider).await;
    assert_eq!(store.admin_countries(&stranger).await, Err(Error::Rejected));
    assert_eq!(
        store.admin_countries(&Token::generate().unwrap()).await,
        Err(Error::Rejected)
    );

    counted(store, operator).await;
    read(store, &cookie).await;
    kept(store, operator, &cookie).await;

    operator
        .execute_unprepared(
            "DELETE FROM central_identity.country_counts WHERE country IN ('XA', 'XB')",
        )
        .await
        .unwrap();
    let accounts = vec![
        sea_orm::prelude::Uuid::from_bytes(admin.account),
        sea_orm::prelude::Uuid::from_bytes(outsider.account),
    ];
    operator
        .execute_raw(statement(
            "DELETE FROM central_identity.accounts WHERE id = ANY($1)",
            vec![accounts.into()],
        ))
        .await
        .unwrap();
}

/// XA and XB, codes ISO 3166 leaves to its users and no lookup gives: one
/// more of each count, two at once both kept.
async fn counted(store: &AccountStore, operator: &DatabaseConnection) {
    for _ in 0..4 {
        store
            .count_country(country(*b"XA"), CountryEvent::SignIn)
            .await
            .unwrap();
    }
    store
        .count_country(country(*b"XA"), CountryEvent::Registration)
        .await
        .unwrap();
    for _ in 0..7 {
        store
            .count_country(country(*b"XB"), CountryEvent::SignIn)
            .await
            .unwrap();
    }
    assert_eq!(stored(operator, "XA", "sign_in").await, 4);
    assert_eq!(stored(operator, "XA", "registration").await, 1);
    assert_eq!(stored(operator, "XB", "sign_in").await, 7);
    let (one, two) = tokio::join!(
        store.count_country(country(*b"XB"), CountryEvent::SignIn),
        store.count_country(country(*b"XB"), CountryEvent::SignIn)
    );
    one.unwrap();
    two.unwrap();
    assert_eq!(stored(operator, "XB", "sign_in").await, 9);
}

/// The administrator's read: below five counted, but never answered as its
/// number; newest month first.
async fn read(store: &AccountStore, cookie: &Token) {
    let counts = store.admin_countries(cookie).await.unwrap();
    let this_month = counts.iter().map(|c| c.month).max().unwrap();
    let cell = |code: [u8; 2], event| {
        counts
            .iter()
            .find(|c| c.month == this_month && c.country == country(code) && c.event == event)
            .map(|c| c.count.shown())
    };
    assert_eq!(cell(*b"XA", CountryEvent::SignIn), Some(None));
    assert_eq!(cell(*b"XA", CountryEvent::Registration), Some(None));
    assert_eq!(cell(*b"XB", CountryEvent::SignIn), Some(Some(9)));
    assert_eq!(cell(*b"XB", CountryEvent::Registration), None);
    let text = String::from_utf8(
        central_api::encode(&central_api::admin::AdminAnswer::Countries {
            counts: counts.clone(),
        })
        .unwrap(),
    )
    .unwrap();
    // a count is each object's last field
    for few in [
        r#""count":0}"#,
        r#""count":1}"#,
        r#""count":2}"#,
        r#""count":3}"#,
        r#""count":4}"#,
    ] {
        assert!(!text.contains(few), "{few}");
    }
    assert!(text.contains(r#""country":"XA","event":"sign_in","count":null}"#));
    assert!(counts.windows(2).all(|pair| pair[0].month >= pair[1].month));
}

/// The last 25 months are read and kept; the one before is neither.
async fn kept(store: &AccountStore, operator: &DatabaseConnection, cookie: &Token) {
    let before = |months: i32| {
        format!(
            "INSERT INTO central_identity.country_counts VALUES
                 (pg_catalog.date_trunc('month', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date
                  - pg_catalog.make_interval(months => {months}), 'XA', 'sign_in', 6)"
        )
    };
    let last = i32::from(MONTHS) - 1;
    operator.execute_unprepared(&before(last)).await.unwrap();
    operator
        .execute_unprepared(&before(last + 1))
        .await
        .unwrap();
    let counts = store.admin_countries(cookie).await.unwrap();
    let old: Vec<_> = counts
        .iter()
        .filter(|c| c.country == country(*b"XA") && c.count.shown() == Some(6))
        .collect();
    assert_eq!(old.len(), 1, "the month before the last 25 is not read");
    assert_eq!(old[0].month, counts.iter().map(|c| c.month).min().unwrap());
    let swept = sweep(operator).await.unwrap();
    assert_eq!(swept.countries, 1);
    assert_eq!(store.admin_countries(cookie).await.unwrap(), counts);
}

/// The runtime adds rows and counts and changes nothing else; a store
/// with a wider or narrower right refuses to start. Two letters only.
async fn grants(operator: &DatabaseConnection) {
    let runtime =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    for statement in [
        "DELETE FROM central_identity.country_counts",
        "TRUNCATE central_identity.country_counts",
        "UPDATE central_identity.country_counts SET country = 'DE'",
        "UPDATE central_identity.country_counts SET month = '2000-01-01'",
        "UPDATE central_identity.country_counts SET event = 'sign_in'",
        "INSERT INTO central_identity.country_counts VALUES ('2000-01-01', 'de', 'sign_in', 1)",
        "INSERT INTO central_identity.country_counts VALUES ('2000-01-01', '1.2.3.4', 'sign_in', 1)",
        "INSERT INTO central_identity.country_counts VALUES ('2000-01-02', 'DE', 'sign_in', 1)",
        "INSERT INTO central_identity.country_counts VALUES ('2000-01-01', 'DE', 'visit', 1)",
        "INSERT INTO central_identity.country_counts VALUES ('2000-01-01', 'DE', 'sign_in', 0)",
    ] {
        assert!(
            runtime.execute_unprepared(statement).await.is_err(),
            "{statement}"
        );
    }
    runtime
        .execute_unprepared("UPDATE central_identity.country_counts SET count = count WHERE false")
        .await
        .unwrap();
    runtime.close().await.unwrap();
    for (change, undo) in [
        (
            "GRANT DELETE ON central_identity.country_counts TO central_runtime",
            "REVOKE DELETE ON central_identity.country_counts FROM central_runtime",
        ),
        (
            "GRANT UPDATE (country) ON central_identity.country_counts TO central_runtime",
            "REVOKE UPDATE (country) ON central_identity.country_counts FROM central_runtime",
        ),
        (
            "REVOKE UPDATE (count) ON central_identity.country_counts FROM central_runtime",
            "GRANT UPDATE (count) ON central_identity.country_counts TO central_runtime",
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
