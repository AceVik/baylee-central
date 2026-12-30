//! The country counts over the real listeners (`docs/administration.md`
//! §"Countries (18 December 2026)"): the listener looks a registration's
//! and a password sign-in's address up and lets only its country in,
//! which the month's count takes. The suite's table puts documentation
//! addresses, each sent as the proxy's `X-Forwarded-For`, in countries of
//! their own:
//! 198.51.100.66 in `BV` (this suite's browser), 198.51.100.67 and the
//! IPv6 block `2001:db8::/64` in `AQ` (its native sign-ins). Every other
//! address is in `ZZ`, and so is a native request that came without the
//! proxy's address. A password that is wrong sends no finish and counts
//! nothing; an administrator's browser reads the counts, below five
//! without the number, and the native listener does not answer the read.
use super::{
    Http,
    browser::Browser,
    password::{OLD, browser_sign_in, close, context, moved, register},
};
use central_api::{
    Error, Token,
    admin::{AdminAnswer, AdminRequest, countries::Country},
    wire::{Identity, Request, Response},
};
use central_client::Transport;
use central_crypto::opaque::Login;
use central_postgres::{Appointed, appoint_admin};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use tokio::runtime::Runtime;

/// The suite's table: its browser's address and its native one.
pub(crate) const TABLE: &str = "\
198.51.100.66,198.51.100.66,BV
198.51.100.67,198.51.100.67,AQ
2001:db8::,2001:db8::ffff:ffff:ffff:ffff,AQ
";

/// The native sign-in's address, as the proxy appends it.
const NATIVE: &str = "198.51.100.67";

/// A native password sign-in through the proxy from `hop`, or with none as a
/// development listener takes it without one.
fn native(http: &Http, identity: Identity, hop: Option<&str>) {
    let (login, message) = Login::start(OLD.into(), context(http, identity)).unwrap();
    let Response::LoginChallenge { attempt, message } = http
        .sent(&Request::LoginStart { identity, message }, None, hop)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let message = login.finish(&message).unwrap().finalization;
    let finish = Request::LoginFinish { attempt, message };
    let Ok(Response::Session { .. }) = http.sent(&finish, None, hop) else {
        panic!("a session");
    };
}

/// This month's count of `event` from `country`, 0 where there is none.
fn stored(runtime: &Runtime, operator: &DatabaseConnection, country: &str, event: &str) -> i64 {
    runtime.block_on(async {
        operator
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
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
    })
}

pub(crate) fn run(
    http: &Http,
    browser: &Browser,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let browser = Browser {
        address: browser.address,
        client: "198.51.100.66",
    };
    let count = |country, event| stored(runtime, operator, country, event);
    let (identity, session) = moved(http, bridge, "countries-web");
    close(http, bridge, "countries-web", identity);
    drop(session);
    let (unplaced, natively, browser_signs, registrations) = (
        count("ZZ", "sign_in"),
        count("AQ", "sign_in"),
        count("BV", "sign_in"),
        count("BV", "registration"),
    );
    // a native password sign-in through the proxy: its address's country
    native(http, identity, Some(NATIVE));
    assert_eq!(count("AQ", "sign_in"), natively + 1);
    // an IPv6 address by its /64
    native(http, identity, Some("2001:db8::5"));
    assert_eq!(count("AQ", "sign_in"), natively + 2);
    // without the proxy's address: unknown
    native(http, identity, None);
    assert_eq!(count("ZZ", "sign_in"), unplaced + 1);
    assert_eq!(count("AQ", "sign_in"), natively + 2);
    // the website's: from its forwarded address, BV
    let cookie = browser_sign_in(&browser, identity, context(http, identity), OLD);
    assert_eq!(count("BV", "sign_in"), browser_signs + 1);
    assert_eq!(count("AQ", "sign_in"), natively + 2);
    // a wrong password never finishes: the client cannot open its answer,
    // so nothing is sent and nothing counted
    let (login, message) =
        Login::start("not the password".into(), context(http, identity)).unwrap();
    let Response::LoginChallenge { message, .. } = browser
        .answer(&Request::LoginStart { identity, message }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    assert!(login.finish(&message).is_err());
    assert_eq!(count("BV", "sign_in"), browser_signs + 1);
    // a registration on the website: BV
    let _ = register("countries-new", http, &browser);
    assert_eq!(count("BV", "registration"), registrations + 1);

    // only an administrator's browser reads the counts
    let admin = |request: AdminRequest| Request::Admin { request };
    assert_eq!(
        browser
            .answer(&admin(AdminRequest::Countries), Some(&cookie))
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        runtime.block_on(appoint_admin(operator, "countries-web")),
        Ok(Appointed::Appointed)
    );
    for token in [&cookie, &Token::generate().unwrap()] {
        assert_eq!(
            http.exchange(&admin(AdminRequest::Countries), Some(token.into()))
                .err(),
            Some(Error::Rejected)
        );
    }
    let read = || {
        let Response::Admin {
            answer: AdminAnswer::Countries { counts },
        } = browser
            .answer(&admin(AdminRequest::Countries), Some(&cookie))
            .unwrap()
        else {
            panic!("the counts");
        };
        counts
    };
    let shown = |code: &[u8; 2], event: &str| {
        let country = Country::from_code(*code).unwrap();
        read()
            .into_iter()
            .filter(|c| c.country == country && c.event.as_str() == event)
            .max_by_key(|c| c.month)
            .map(|c| c.count.shown())
    };
    // one registration and one sign-in from BV: counted, but fewer than
    // five have no number
    assert_eq!(count("BV", "registration"), 1);
    assert_eq!(shown(b"BV", "registration"), Some(None));
    assert_eq!(shown(b"BV", "sign_in"), Some(None));
    runtime.block_on(async {
        operator
            .execute_unprepared(
                "UPDATE central_identity.country_counts SET count = 9
                 WHERE country = 'AQ' AND event = 'sign_in'
                 AND month = pg_catalog.date_trunc('month', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date",
            )
            .await
            .unwrap();
    });
    assert_eq!(shown(b"AQ", "sign_in"), Some(Some(9)));
}

/// Both listeners with the suite's table ([`TABLE`]).
pub(crate) fn tabled(
    server: central_http::DevelopmentServer,
    browser: central_http::DevelopmentServer,
) -> (
    central_http::DevelopmentServer,
    central_http::DevelopmentServer,
) {
    let countries = std::sync::Arc::new(central_http::Countries::parse(TABLE).unwrap());
    (
        server.with_countries(std::sync::Arc::clone(&countries)),
        browser.with_countries(countries),
    )
}
