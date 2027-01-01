//! A browser's sign-in at a gateway over the real listeners (`docs/accounts/pairing.md`
//! §"Signing in at a gateway from the browser"): the website's half with its cookie, the
//! gateway's with its credential, and the token verified as the gateway verifies it. What
//! each side may not ask, what an outsider learns from a refusal, and a Central whose
//! operator has not turned the sign-in on, which answers as one that does not know it.
use super::{
    Http,
    browser::{Browser, accept_terms},
    password::{self, OLD},
};
use central_api::{
    Bearer, Endpoint, Error, SignedToken, Token,
    owner::{OwnerAnswer, OwnerRequest},
    terms::TermsSubject,
    wire::{Request, Response},
};
use central_client::Transport;
use central_crypto::{jwt::Purpose, opaque::server::ServerKeys, pairing::challenge_of};
use central_http::{BrowserOrigin, DevelopmentServer};
use central_identity::IdentityService;
use central_postgres::AccountStore;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value};
use std::{net::SocketAddr, sync::Arc};
use tokio::{runtime::Runtime, sync::oneshot};

mod flood;

const OFFICIAL: &str = "http://127.0.0.1:28766";
const OTHER: &str = "http://127.0.0.1:29301";
const PENDING: &str = "http://127.0.0.1:29302";
const DISABLED: &str = "http://127.0.0.1:29303";
const VERIFIER: [u8; 32] = [0x77; 32];

/// What this file needs of the fixture.
struct Fixture<'a> {
    http: &'a Http,
    browser: &'a Browser,
    store: &'a AccountStore,
    keys: &'a ServerKeys,
    bridge: &'a Token,
    runtime: &'a Runtime,
    operator: &'a DatabaseConnection,
}

impl Fixture<'_> {
    fn sql(&self, sql: &str, values: Vec<Value>) {
        self.runtime
            .block_on(self.operator.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                sql,
                values,
            )))
            .unwrap();
    }

    /// A gateway of `owner`'s with a live `sso` token; `enabled` is the administrator's
    /// decision, none while it waits.
    fn gateway(&self, owner: [u8; 16], origin: &str, enabled: Option<bool>) -> Token {
        let token = Token::generate().unwrap();
        let owner: Value = sea_orm::prelude::Uuid::from_bytes(owner).into();
        self.sql(
            "INSERT INTO central_identity.gateways (owner_id, origin, name, version, website)
             VALUES ($1, $2, 'Play gateway', '1', $2 || '/')",
            vec![owner, origin.into()],
        );
        self.sql(
            "INSERT INTO central_identity.gateway_tokens (gateway_id, name, digest, sso, listing, expires_at)
             SELECT id, 'Main', $2, true, true, clock_timestamp() + interval '1 day'
             FROM central_identity.gateways WHERE origin = $1 AND deleted_at IS NULL",
            vec![origin.into(), token.digest().to_vec().into()],
        );
        if let Some(enabled) = enabled {
            self.sql(
                "INSERT INTO central_identity.gateway_approvals (gateway_id, enabled)
                 SELECT id, $2 FROM central_identity.gateways WHERE origin = $1 AND deleted_at IS NULL",
                vec![origin.into(), enabled.into()],
            );
        }
        token
    }
}

fn copy(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

fn target(gateway: &str) -> Request {
    Request::WebPlayTarget {
        gateway: gateway.into(),
    }
}

fn approve(gateway: &str) -> Request {
    Request::WebPlayApprove {
        gateway: gateway.into(),
        challenge: challenge_of(&VERIFIER).to_vec(),
    }
}

fn redeem(code: &Token) -> Request {
    Request::WebPlayRedeem {
        code: copy(code),
        verifier: VERIFIER.to_vec(),
    }
}

fn refresh(sid: &str) -> Request {
    Request::WebPlayRefresh { sid: sid.into() }
}

fn end(sid: &str) -> Request {
    Request::WebPlayEnd { sid: sid.into() }
}

fn hex(bytes: [u8; 16]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

pub(crate) fn run(
    http: &Http,
    browser: &Browser,
    store: &AccountStore,
    keys: &ServerKeys,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let fixture = &Fixture {
        http,
        browser,
        store,
        keys,
        bridge,
        runtime,
        operator,
    };
    // Addresses of its own: the other fixtures spent the shared one's registrations.
    let page = &Browser {
        address: browser.address,
        client: "198.51.100.91",
    };
    let owner = password::register("play-web-owner", http, page);
    let account = password::register("play-web", http, page);
    let cookie = password::browser_sign_in(page, account.identity, account.context, OLD);
    let other = fixture.gateway(owner.identity.account, OTHER, Some(true));
    let pending = fixture.gateway(owner.identity.account, PENDING, None);
    let _ = fixture.gateway(owner.identity.account, DISABLED, Some(false));

    until_it_is_turned_on(fixture, page, &cookie, &other);
    // The official gateway is a target by its row in the registry, like every other.
    assert_eq!(
        page.answer(&target(OFFICIAL), Some(&cookie)).err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        http.exchange(&end(&"ab".repeat(16)), Some(bridge.into()))
            .err(),
        Some(Error::Rejected)
    );
    fixture.sql(
        "INSERT INTO central_identity.gateways (official, origin, name, version, website)
         VALUES (true, $1, 'Synthetic official gateway', '1', $1 || '/')",
        vec![OFFICIAL.into()],
    );
    fixture.sql(
        "INSERT INTO central_identity.gateway_approvals (gateway_id)
         SELECT id FROM central_identity.gateways WHERE official",
        vec![],
    );
    a_page_names_itself_once_its_gateway_does(fixture, &cookie);
    terms_come_first(page, &cookie);
    let sid = the_whole_way(fixture, page, &cookie, account.identity.account, &other);
    nobody_else_reaches_it(fixture, page, &cookie, &sid, &other, &pending);
    an_outsider_learns_nothing(fixture, &cookie);
    a_gateway_may_ask_what_is_served(fixture, &other, &pending);
    signing_out_reaches_the_gateway(fixture, &cookie);
    signing_out_late_reaches_it_too(fixture);
    flood::one_account_holds_up_no_gateway(fixture);
    fixture.sql(
        "DELETE FROM central_identity.gateways WHERE official",
        vec![],
    );
}

/// The way there, with both sides' terms: Central's, then the gateway's, whose text the
/// question itself brings. An acceptance on the website is for such a gateway alone.
fn terms_come_first(page: &Browser, cookie: &Token) {
    // Asked without accepting anything: the page must be able to show what is open.
    let Response::WebPlayTarget {
        origin,
        name,
        official,
        terms: Some(open),
        referrer: false,
    } = page.answer(&target(OFFICIAL), Some(cookie)).unwrap()
    else {
        panic!("the official gateway, its terms open");
    };
    assert_eq!((origin.as_str(), official), (OFFICIAL, true));
    assert_eq!(name, "Synthetic official gateway");
    assert_eq!(
        central_api::terms::digest(&open.texts),
        open.version.digest,
        "what is shown is what is accepted"
    );
    assert_eq!(
        page.answer(&approve(OFFICIAL), Some(cookie)).err(),
        Some(Error::TermsRequired),
        "Central's are open"
    );
    accept_terms(page, cookie);
    assert_eq!(
        page.answer(&approve(OFFICIAL), Some(cookie)).err(),
        Some(Error::TermsRequired),
        "the gateway's are open"
    );
    let accept = |origin: &str, digest: [u8; 32]| Request::AcceptTerms {
        subject: TermsSubject::Gateway {
            origin: origin.into(),
        },
        version: open.version.version.clone(),
        digest,
    };
    let mut forged = open.version.digest;
    forged[0] ^= 1;
    assert_eq!(
        page.answer(&accept(OFFICIAL, forged), Some(cookie)).err(),
        Some(Error::Conflict)
    );
    for elsewhere in [PENDING, DISABLED, "http://127.0.0.1:29399", "nonsense"] {
        assert_eq!(
            page.answer(&accept(elsewhere, open.version.digest), Some(cookie))
                .err(),
            Some(Error::Rejected),
            "{elsewhere}"
        );
    }
    page.answer(&accept(OFFICIAL, open.version.digest), Some(cookie))
        .unwrap();
    assert!(matches!(
        page.answer(&target(OFFICIAL), Some(cookie)),
        Ok(Response::WebPlayTarget { terms: None, .. })
    ));
}

/// A code, its one redeem, an ordinary gateway token, its renewal, and the same for
/// another gateway beside it. Returns the official one's `sid`.
fn the_whole_way(
    fixture: &Fixture<'_>,
    page: &Browser,
    cookie: &Token,
    account: [u8; 16],
    other: &Token,
) -> String {
    let Fixture { http, bridge, .. } = fixture;
    let Response::WebPlayApproved {
        code,
        return_to,
        expires_at,
    } = page.answer(&approve(OFFICIAL), Some(cookie)).unwrap()
    else {
        panic!("a code");
    };
    assert_eq!(return_to, format!("{OFFICIAL}/play/"));
    assert!((super::now() + 55..=super::now() + 60).contains(&expires_at));
    let Response::WebPlaySession {
        token,
        expires_at,
        ends_at,
    } = http
        .exchange(&redeem(&code), Some((*bridge).into()))
        .unwrap()
    else {
        panic!("a play session");
    };
    let claims = http.gateway_claims(&token, OFFICIAL);
    assert!(claims.purpose == Purpose::Admit);
    assert_eq!((claims.aud.as_str(), claims.exp), (OFFICIAL, expires_at));
    assert_eq!(claims.account(), Some(account));
    assert_eq!(claims.name.as_deref(), Some("Pass_Web"));
    assert!(claims.tag.is_some() && claims.terms.is_some());
    assert!(claims.legacy_id.is_none() && claims.ranked_match.is_none());
    let hours = ends_at - super::now();
    assert!((11 * 3600..=12 * 3600).contains(&hours));
    assert!(expires_at <= super::now() + 3600);
    assert_eq!(
        http.exchange(&redeem(&code), Some((*bridge).into())).err(),
        Some(Error::Rejected),
        "once"
    );
    let Response::WebPlaySession {
        token: later,
        ends_at: end_again,
        ..
    } = http
        .exchange(&refresh(&claims.sid), Some((*bridge).into()))
        .unwrap()
    else {
        panic!("renewed");
    };
    let renewed = http.gateway_claims(&later, OFFICIAL);
    assert_eq!(
        (renewed.sid.as_str(), end_again),
        (claims.sid.as_str(), ends_at)
    );
    assert_ne!(renewed.jti, claims.jti);
    // Another gateway, beside it, and its token is its own.
    let Response::WebPlayApproved {
        code, return_to, ..
    } = page.answer(&approve(OTHER), Some(cookie)).unwrap()
    else {
        panic!("a code");
    };
    assert_eq!(return_to, format!("{OTHER}/play/"));
    let Response::WebPlaySession { token, .. } =
        http.exchange(&redeem(&code), Some(other.into())).unwrap()
    else {
        panic!("a play session");
    };
    let elsewhere = http.gateway_claims(&token, OTHER).sid;
    assert_ne!(elsewhere, claims.sid);
    the_account_page(http, page, cookie, other, [&claims.sid, &elsewhere]);
    claims.sid
}

/// The account page shows the play sessions at the official gateway and at the other one,
/// named by an id and never by their `sid`, and ends the second, which its gateway learns.
fn the_account_page(
    http: &Http,
    page: &Browser,
    cookie: &Token,
    other: &Token,
    [official, elsewhere]: [&String; 2],
) {
    let Response::Owner {
        answer: OwnerAnswer::PlaySessions { sessions },
    } = page
        .answer(
            &Request::Owner {
                request: OwnerRequest::PlaySessions,
            },
            Some(cookie),
        )
        .unwrap()
    else {
        panic!("the play sessions");
    };
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[1].origin, OFFICIAL);
    assert!(sessions[1].official && !sessions[0].official);
    assert!(sessions.iter().all(|session| {
        let id = hex(session.id);
        id != *official && id != *elsewhere
    }));
    page.answer(
        &Request::Owner {
            request: OwnerRequest::EndPlaySession {
                session: sessions[0].id,
            },
        },
        Some(cookie),
    )
    .unwrap();
    assert_eq!(
        http.exchange(&refresh(elsewhere), Some(other.into())).err(),
        Some(Error::Rejected)
    );
    assert!(
        http.revoked(other, OTHER, 0).0.contains(elsewhere),
        "its gateway learns it"
    );
}

/// Neither a player's credential nor another gateway's opens the gateway's requests, and
/// each listener keeps to its side.
fn nobody_else_reaches_it(
    fixture: &Fixture<'_>,
    page: &Browser,
    cookie: &Token,
    sid: &str,
    other: &Token,
    pending: &Token,
) {
    let Fixture {
        http,
        bridge,
        store,
        runtime,
        ..
    } = fixture;
    let Response::WebPlayApproved { code, .. } =
        page.answer(&approve(OFFICIAL), Some(cookie)).unwrap()
    else {
        panic!("a code");
    };
    // The player's own client, signed in.
    let identity = runtime
        .block_on(store.discover("play-web"))
        .unwrap()
        .unwrap();
    let (session, _): (SignedToken, _) = password::sign_in(http, identity, OLD);
    let stranger = Token::generate().unwrap();
    let bearers: [Option<Bearer<'_>>; 4] = [
        None,
        Some((&session).into()),
        Some((&stranger).into()),
        Some(cookie.into()),
    ];
    for bearer in bearers {
        for request in [redeem(&code), refresh(sid), end(sid)] {
            assert_eq!(http.exchange(&request, bearer).err(), Some(Error::Rejected));
        }
    }
    // Another gateway renews and ends nothing here, and one that waits for its approval is
    // refused whatever it asks.
    assert_eq!(
        http.exchange(&refresh(sid), Some(other.into())).err(),
        Some(Error::Rejected)
    );
    assert!(matches!(
        http.exchange(&end(sid), Some(other.into())),
        Ok(Response::Done)
    ));
    for request in [refresh(sid), end(sid)] {
        assert_eq!(
            http.exchange(&request, Some(pending.into())).err(),
            Some(Error::Rejected)
        );
    }
    http.exchange(&refresh(sid), Some((*bridge).into()))
        .expect("untouched by all of it");
    // Until a gateway named it, the code stands; the wrong one's redeem spends it.
    assert_eq!(
        http.exchange(&redeem(&code), Some(other.into())).err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        http.exchange(&redeem(&code), Some((*bridge).into())).err(),
        Some(Error::Rejected)
    );
    // The website's requests are the website's, the gateway's the gateway's.
    for request in [
        Request::WebPlayServed {},
        target(OFFICIAL),
        approve(OFFICIAL),
    ] {
        for bearer in [Some((&session).into()), Some((*bridge).into()), None] {
            assert_eq!(http.exchange(&request, bearer).err(), Some(Error::Rejected));
        }
    }
    for request in [redeem(&code), refresh(sid), end(sid)] {
        assert!(page.refused(&request, Some(cookie)));
    }
    http.exchange(&Request::Logout, Some((&session).into()))
        .unwrap();
}

/// Every origin that is no target gets the same answer, byte for byte, and so does a
/// request without a session.
fn an_outsider_learns_nothing(fixture: &Fixture<'_>, cookie: &Token) {
    let page = &Browser {
        address: fixture.browser.address,
        client: "198.51.100.92",
    };
    let answer = |request: &Request, cookie: Option<&Token>| {
        page.raw(&central_api::encode(request).unwrap(), cookie)
    };
    let expected = answer(&target("http://127.0.0.1:29399"), Some(cookie));
    assert_eq!(expected.0, 401);
    for origin in [
        PENDING,
        DISABLED,
        "http://127.0.0.1:29301/",
        "http://127.0.0.1:29301/play/",
        "http://user@127.0.0.1:29301",
        "https://gateway.example",
        "javascript:alert(1)",
        "",
        "\u{202e}",
    ] {
        assert_eq!(answer(&target(origin), Some(cookie)), expected, "{origin}");
        assert_eq!(answer(&approve(origin), Some(cookie)), expected, "{origin}");
    }
    let nobody = &Browser {
        address: fixture.browser.address,
        client: "198.51.100.94",
    };
    for request in [target(OFFICIAL), approve(OFFICIAL)] {
        let body = central_api::encode(&request).unwrap();
        for cookie in [None, Some(&Token::generate().unwrap())] {
            assert_eq!(nobody.raw(&body, cookie), expected);
        }
    }
    // A challenge is 32 bytes.
    let short = Request::WebPlayApprove {
        gateway: OTHER.into(),
        challenge: vec![1; 31],
    };
    assert_eq!(answer(&short, Some(cookie)), expected);
    // Nine and this one: the address's approvals for the minute, whoever asks for what.
    assert_eq!(answer(&short, Some(cookie)).0, 429);
    assert_eq!(answer(&target(OTHER), Some(cookie)).0, 200, "apart from it");
}

/// The gateway learns whether the sign-in is served by ending a session nobody has: that
/// answers, and only reads, the credential's check included. A transaction that writes or
/// locks a row takes the next transaction number, and none is taken. (The database's own
/// upkeep and the suite that runs beside this one on the same server may take one
/// meanwhile, so one quiet round of many proves it; a probe that wrote would take one
/// in each.)
fn a_gateway_may_ask_what_is_served(fixture: &Fixture<'_>, other: &Token, pending: &Token) {
    let Fixture {
        http,
        runtime,
        operator,
        bridge,
        ..
    } = fixture;
    let next = || -> i64 {
        runtime
            .block_on(operator.query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT pg_catalog.pg_snapshot_xmax(pg_catalog.pg_current_snapshot())::text::bigint
                     AS n",
            )))
            .unwrap()
            .unwrap()
            .try_get("", "n")
            .unwrap()
    };
    let mut quiet = false;
    for _ in 0..40 {
        let before = next();
        let nobody = hex(Token::generate().unwrap().digest()[..16]
            .try_into()
            .unwrap());
        for approved in [other, *bridge] {
            assert!(matches!(
                http.exchange(&end(&nobody), Some(approved.into())),
                Ok(Response::Done)
            ));
        }
        assert_eq!(
            http.exchange(&end(&nobody), Some(pending.into())).err(),
            Some(Error::Rejected)
        );
        quiet = next() == before;
        if quiet {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(quiet, "the question leaves no trace");
    for malformed in ["", "ab", &"AB".repeat(16)] {
        assert_eq!(
            http.exchange(&end(malformed), Some(other.into())).err(),
            Some(Error::Rejected)
        );
    }
}

/// Signing out on the website ends what was started from it, and the official gateway
/// reads so in its catch-up.
fn signing_out_reaches_the_gateway(fixture: &Fixture<'_>, cookie: &Token) {
    let Fixture { http, bridge, .. } = fixture;
    let page = &Browser {
        address: fixture.browser.address,
        client: "198.51.100.93",
    };
    let Response::WebPlayApproved { code, .. } =
        page.answer(&approve(OFFICIAL), Some(cookie)).unwrap()
    else {
        panic!("a code");
    };
    let Response::WebPlaySession { token, .. } = http
        .exchange(&redeem(&code), Some((*bridge).into()))
        .unwrap()
    else {
        panic!("a play session");
    };
    let sid = http.gateway_claims(&token, OFFICIAL).sid;
    let (_, last, _) = http.revoked(bridge, OFFICIAL, 0);
    page.answer(&Request::Logout, Some(cookie)).unwrap();
    assert_eq!(http.revoked(bridge, OFFICIAL, last).0, [sid.as_str()]);
    assert_eq!(
        http.exchange(&refresh(&sid), Some((*bridge).into())).err(),
        Some(Error::Rejected)
    );
}

/// After a quarter of an hour the access cookie is gone and the refresh cookie is not: the
/// sign-out with the second alone ends the website's session and the play session begun from
/// it. A page elsewhere cannot send it, another browser's cookie ends nothing here, and with
/// no cookie at all there is nothing to end.
fn signing_out_late_reaches_it_too(fixture: &Fixture<'_>) {
    const SITE: &str = "https://baylee.app";
    let Fixture {
        http,
        bridge,
        store,
        runtime,
        ..
    } = fixture;
    let page = &Browser {
        address: fixture.browser.address,
        client: "198.51.100.95",
    };
    let identity = runtime
        .block_on(store.discover("play-web"))
        .unwrap()
        .unwrap();
    let (cookie, refresh_cookie) =
        password::browser_sign_in_both(page, identity, password::context(http, identity), OLD);
    let Response::WebPlayApproved { code, .. } =
        page.answer(&approve(OFFICIAL), Some(&cookie)).unwrap()
    else {
        panic!("a code");
    };
    let Response::WebPlaySession { token, .. } = http
        .exchange(&redeem(&code), Some((*bridge).into()))
        .unwrap()
    else {
        panic!("a play session");
    };
    let sid = http.gateway_claims(&token, OFFICIAL).sid;
    let (_, last, _) = http.revoked(bridge, OFFICIAL, 0);
    let named = |token: &Token| format!("__Host-central-refresh={}", token.hex().as_str());
    let mine = named(&refresh_cookie);
    assert_eq!(page.signs_out("https://evil.example", &mine), (403, false));
    assert_eq!(
        page.signs_out(SITE, &named(&Token::generate().unwrap())),
        (200, true)
    );
    assert_eq!(page.signs_out(SITE, ""), (401, true));
    http.exchange(&refresh(&sid), Some((*bridge).into()))
        .expect("untouched by all of it");
    assert_eq!(page.signs_out(SITE, &mine), (200, true));
    assert_eq!(http.revoked(bridge, OFFICIAL, last).0, [sid.as_str()]);
    assert_eq!(
        http.exchange(&refresh(&sid), Some((*bridge).into())).err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        page.answer(&Request::SessionStatus, Some(&cookie)).err(),
        Some(Error::Rejected),
        "the website's session ended with it"
    );
}

/// A Central whose operator has not turned it on, on the same store: each request, with the
/// credential that would open it, is answered as an operation nobody knows, byte for byte,
/// however often it comes.
fn until_it_is_turned_on(fixture: &Fixture<'_>, page: &Browser, cookie: &Token, other: &Token) {
    let Fixture {
        store,
        keys,
        bridge,
        runtime,
        ..
    } = fixture;
    let bind = |bytes| {
        let config = central_policy::config::Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", "127.0.0.1:0"),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", bytes),
        ])
        .unwrap();
        runtime.block_on(DevelopmentServer::bind(config)).unwrap()
    };
    let (native, site) = (bind("1056768"), bind("65536"));
    let (native_address, site_address) = (native.local_addr(), site.local_addr());
    let endpoint = Endpoint::development(&format!("http://{native_address}")).unwrap();
    let service = Arc::new(
        IdentityService::new(
            (*store).clone(),
            &endpoint,
            ServerKeys::from_secret_bytes(&keys.to_secret_bytes()).unwrap(),
            bridge,
            OFFICIAL,
            super::token_keys(),
        )
        .unwrap()
        .with_terms(Some(super::terms::central_document())),
    );
    let (stop_native, native_stopped) = oneshot::channel::<()>();
    let (stop_site, site_stopped) = oneshot::channel::<()>();
    let behind = service.clone();
    let serving = [
        runtime.spawn(async move {
            native
                .run_with_identity(&endpoint, behind, async {
                    let _ = native_stopped.await;
                })
                .await
        }),
        runtime.spawn(site.run_browser(service, BrowserOrigin::live(), async {
            let _ = site_stopped.await;
        })),
    ];
    let tested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let off = Browser {
            address: site_address,
            client: page.client,
        };
        the_website_hears_of_nothing(&off, cookie);
        the_gateways_hear_of_nothing(native_address, [other, *bridge]);
        // Turned on, the same question is answered, to anyone.
        assert!(matches!(
            page.answer(&Request::WebPlayServed {}, None),
            Ok(Response::Done)
        ));
    }));
    let _ = stop_native.send(());
    let _ = stop_site.send(());
    runtime.block_on(async {
        for listener in serving {
            tokio::time::timeout(std::time::Duration::from_secs(5), listener)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
        }
    });
    if let Err(panic) = tested {
        std::panic::resume_unwind(panic);
    }
}

/// The website is told that a gateway's page names itself: for the official one as the
/// operator says, for a registered one from the version its heartbeat brings.
fn a_page_names_itself_once_its_gateway_does(fixture: &Fixture<'_>, cookie: &Token) {
    let named = |official_does: bool, gateway: &str| {
        let service = IdentityService::new(
            fixture.store.clone(),
            &Endpoint::development("http://127.0.0.1:1").unwrap(),
            ServerKeys::from_secret_bytes(&fixture.keys.to_secret_bytes()).unwrap(),
            fixture.bridge,
            OFFICIAL,
            super::token_keys(),
        )
        .unwrap()
        .with_web_play(true)
        .with_web_play_referrer(official_does);
        let answer = service.handle_browser(target(gateway), Some(cookie));
        match fixture.runtime.block_on(answer).map(|reply| reply.response) {
            Ok(Response::WebPlayTarget { referrer, .. }) => referrer,
            _ => panic!("{gateway} is a target"),
        }
    };
    let version = |version: &str, beat: bool| {
        fixture.sql(
            "UPDATE central_identity.gateways SET version = $2,
                 last_seen = CASE WHEN $3 THEN pg_catalog.clock_timestamp() END
             WHERE origin = $1",
            vec![OTHER.into(), version.into(), beat.into()],
        );
    };
    for official_does in [false, true] {
        assert_eq!(named(official_does, OFFICIAL), official_does);
        // typed in when it was registered, and never said by the gateway
        version("0.6.0-beta.o1", false);
        assert!(!named(official_does, OTHER));
        version("0.6.0-beta.o1", true);
        assert!(named(official_does, OTHER));
        version("0.5.4-beta.o1", true);
        assert!(!named(official_does, OTHER));
    }
    version("1", false);
}

/// An operation no Central knows.
const UNKNOWN: &[u8] = br#"{"operation":"web_play_tomorrow","gateway":"x"}"#;

fn the_website_hears_of_nothing(off: &Browser, cookie: &Token) {
    let expected = off.raw(UNKNOWN, Some(cookie));
    assert_eq!(expected.0, 401);
    for request in [Request::WebPlayServed {}, target(OTHER), approve(OTHER)] {
        let body = central_api::encode(&request).unwrap();
        // Past every budget the request would have.
        for _ in 0..40 {
            assert_eq!(off.raw(&body, Some(cookie)), expected);
        }
    }
    let accepts = Request::AcceptTerms {
        subject: TermsSubject::Gateway {
            origin: OFFICIAL.into(),
        },
        version: "g-1".into(),
        digest: [0; 32],
    };
    assert_eq!(
        off.answer(&accepts, Some(cookie)).err(),
        Some(Error::Rejected)
    );
    // The account page still reads its list, so nothing begun is out of reach.
    assert!(matches!(
        off.answer(
            &Request::Owner {
                request: OwnerRequest::PlaySessions
            },
            Some(cookie)
        ),
        Ok(Response::Owner { .. })
    ));
}

fn the_gateways_hear_of_nothing(address: SocketAddr, credentials: [&Token; 2]) {
    let sent = |body: &[u8], bearer: &Token| {
        let authorization = bearer.bearer();
        let (status, _, body) = Http::raw_at(
            address,
            &address.to_string(),
            "POST /v1/native",
            &[
                (central_api::PROTOCOL_HEADER, central_api::PROTOCOL_VERSION),
                ("Content-Type", "application/json"),
                ("Authorization", &authorization),
            ],
            body,
        );
        (status, body)
    };
    let expected = sent(UNKNOWN, credentials[0]);
    assert_eq!(expected.0, 401);
    let nobody = "ab".repeat(16);
    let code = Token::generate().unwrap();
    for request in [redeem(&code), refresh(&nobody), end(&nobody)] {
        let body = central_api::encode(&request).unwrap();
        for bearer in credentials {
            assert_eq!(sent(&body, bearer), expected);
        }
    }
}
