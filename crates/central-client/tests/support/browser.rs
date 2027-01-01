//! The website's flow over the real browser listener, as the web pages and
//! their WebAssembly crypto run it: register with a beta key, enroll with a
//! recovery wrapper, sign in to a browser session held in the cookie, accept
//! Central's terms, sign out; its display name chosen at registration and the
//! tag drawn for it are in its summary. Then the same account plays natively,
//! and the official gateway's bridge admits it without a legacy ID. Last, an
//! account moved from the official gateway, its name and tag carried by the
//! bridge, signs in on the website, accepts the terms there and stores the
//! recovery code the page makes for it.
use super::Http;
use central_api::{
    Bearer, Error, SignedToken, Token,
    profile::REGISTERED_TAG_FLOOR,
    terms::TermsSubject,
    wire::{AccountSource, Discovery, GatewayPurpose, Identity, Request, Response},
};
use central_client::Transport;
use central_crypto::{
    Context,
    opaque::{Enrollment, Login},
    vault::{MasterKey, ObjectContext, RecoveryCode, WrappedMasterKey},
};
use central_identity::BrowserReply;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};
use tokio::runtime::Runtime;

const PASSWORD: &str = "synthetic browser password";
const GATEWAY: &str = "http://127.0.0.1:28766";
/// The initial account document of `docs/accounts/web-accounts.md`, with this fixture's gateway.
const DOCUMENT: &[u8] = br#"{"version":1,"gateways":["http://127.0.0.1:28766"],"preferences":{},"legacy":null,"chat":{"devices":[],"installations":[]}}"#;
const SET: &str = "; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=900";
const REFRESH_SET: &str = "; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=259200";
const CLEARED: &str = "__Host-central=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0";
const REFRESH_CLEARED: &str =
    "__Host-central-refresh=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0";

/// A registration's proof of work, asked for on `browser`'s listener and
/// solved here: the nonce and the counters `Register` carries.
pub(crate) fn proof(browser: &Browser) -> (String, Vec<u64>) {
    let Response::RegisterWork {
        nonce,
        parts,
        difficulty,
        memory,
        passes,
        ..
    } = browser
        .answer(&Request::RegisterChallengeFor { signals: 0 }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let work = central_crypto::proof::Work {
        memory,
        passes,
        parts,
        difficulty,
    };
    let counters = central_crypto::proof::solve(&nonce, work).unwrap();
    (nonce, counters)
}

/// The page's `fetch`, as `baylee.app`'s Caddy passes it to the listener.
pub(crate) struct Browser {
    pub(crate) address: SocketAddr,
    /// The client address the proxy appends to `X-Forwarded-For`.
    pub(crate) client: &'static str,
}

/// A raw answer: status, `Set-Cookie` lines and body.
struct Answer {
    status: u16,
    cookies: Vec<String>,
    body: Vec<u8>,
}

impl Answer {
    fn cookie(&self, prefix: &str) -> Option<&str> {
        self.cookies
            .iter()
            .find(|line| line.starts_with(prefix))
            .map(String::as_str)
    }
}

impl Browser {
    fn post(&self, origin: &str, body: &[u8], cookie: Option<&Token>) -> Answer {
        super::pace();
        self.send(origin, "", body, cookie)
    }

    /// One request with `extra` header lines (each ending in CRLF) besides
    /// the page's own, at once: `post` paces, a race does not.
    fn send(&self, origin: &str, extra: &str, body: &[u8], cookie: Option<&Token>) -> Answer {
        let mut stream = TcpStream::connect_timeout(&self.address, Duration::from_secs(3)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut request = Vec::new(); // sent in one piece, see `Http::raw_at`
        write!(
            request,
            "POST /api/v1 HTTP/1.1\r\nHost: baylee.app\r\nOrigin: {origin}\r\nSec-Fetch-Site: same-origin\r\n\
             Content-Type: application/json\r\nX-Baylee-Central: 1\r\nX-Forwarded-For: {}\r\nContent-Length: {}\r\n{extra}",
            self.client,
            body.len()
        )
        .unwrap();
        if let Some(token) = cookie {
            write!(
                request,
                "Cookie: theme=dark; __Host-central={}\r\n",
                token.hex().as_str()
            )
            .unwrap();
        }
        request.extend_from_slice(b"\r\n");
        request.extend_from_slice(body);
        stream.write_all(&request).unwrap();
        let mut response = Vec::new();
        stream.take(1 << 20).read_to_end(&mut response).unwrap();
        let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = std::str::from_utf8(&response[..split]).unwrap().to_owned();
        assert!(head.to_lowercase().contains("cache-control: no-store"));
        assert!(!head.to_lowercase().contains("access-control-"));
        let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        let cookies: Vec<&str> = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
            .map(|(_, value)| value.trim())
            .collect();
        assert!(cookies.len() <= 2);
        Answer {
            status,
            cookies: cookies.into_iter().map(str::to_owned).collect(),
            body: response[split + 4..].to_vec(),
        }
    }

    pub(crate) fn call(
        &self,
        request: &Request,
        cookie: Option<&Token>,
    ) -> Result<BrowserReply, Error> {
        let logout = matches!(request, Request::Logout);
        // Both end the session in the cookie with what they do.
        let ends = matches!(
            request,
            Request::DeleteAccountFinish { .. } | Request::PageApprove { sign_out: true, .. }
        );
        let answer = self.post(
            "https://baylee.app",
            &central_api::encode(&request)?,
            cookie,
        );
        if logout {
            assert_eq!(
                answer.cookies,
                vec![CLEARED.to_owned(), REFRESH_CLEARED.to_owned()],
                "signing out clears the cookies"
            );
        }
        if ends {
            let expected = if answer.status == 200 {
                vec![CLEARED.to_owned(), REFRESH_CLEARED.to_owned()]
            } else {
                Vec::new()
            };
            assert_eq!(
                answer.cookies, expected,
                "it clears the cookies once it is done, and only then"
            );
        }
        match answer.status {
            200 => {}
            403 => return Err(Error::TermsRequired),
            409 => return Err(Error::Conflict),
            429 => return Err(Error::Busy),
            503 => return Err(Error::Unavailable),
            _ => return Err(Error::Rejected),
        }
        let response = central_api::decode(&answer.body)?;
        let parse_cookie = |prefix: &str, suffix: &str| {
            answer
                .cookie(prefix)
                .filter(|_| !logout && !ends)
                .map(|cookie| {
                    let value = cookie.strip_prefix(prefix).unwrap();
                    let value = value
                        .strip_suffix(suffix)
                        .expect("the cookie's exact attributes");
                    let token = Token::from_hex(value).unwrap();
                    // The token is in the cookie and nowhere in the body.
                    assert!(!String::from_utf8_lossy(&answer.body).contains(value));
                    token
                })
        };
        let session = parse_cookie("__Host-central=", SET);
        let refresh = parse_cookie("__Host-central-refresh=", REFRESH_SET);
        Ok(BrowserReply {
            response,
            session,
            refresh,
            clear_cookies: false,
        })
    }

    /// The status and the body of the answer to a body as written.
    pub(crate) fn raw(&self, body: &[u8], cookie: Option<&Token>) -> (u16, Vec<u8>) {
        let answer = self.post("https://baylee.app", body, cookie);
        assert_eq!(answer.cookies, [] as [String; 0]);
        (answer.status, answer.body)
    }

    /// A sign-out with exactly these cookies, from the page at `origin`: the status, and
    /// whether the answer cleared both.
    pub(crate) fn signs_out(&self, origin: &str, cookies: &str) -> (u16, bool) {
        super::pace();
        let body = central_api::encode(&Request::Logout).unwrap();
        let extra = match cookies {
            "" => String::new(),
            cookies => format!("Cookie: {cookies}\r\n"),
        };
        let answer = self.send(origin, &extra, &body, None);
        (
            answer.status,
            answer.cookies == [CLEARED.to_owned(), REFRESH_CLEARED.to_owned()],
        )
    }

    /// The listener's own refusal: 403 before any account operation.
    pub(crate) fn refused(&self, request: &Request, cookie: Option<&Token>) -> bool {
        let answer = self.post(
            "https://baylee.app",
            &central_api::encode(request).unwrap(),
            cookie,
        );
        answer.status == 403
            && answer.body == b"request not permitted\n"
            && answer.cookies.is_empty()
    }

    /// The answer to a request without a session that also sends `headers`
    /// (a browser's own, or a tool's: `registration.rs`), paced like every
    /// other request unless it races.
    pub(crate) fn answer_as(
        &self,
        request: &Request,
        headers: &str,
        paced: bool,
    ) -> Result<Response, Error> {
        if paced {
            super::pace();
        }
        let body = central_api::encode(request)?;
        let answer = self.send("https://baylee.app", headers, &body, None);
        assert_eq!(answer.cookies, [] as [String; 0]);
        match answer.status {
            200 => central_api::decode(&answer.body),
            409 => Err(Error::Conflict),
            429 => Err(Error::Busy),
            503 => Err(Error::Unavailable),
            _ => Err(Error::Rejected),
        }
    }

    /// An answer that issues no session.
    pub(crate) fn answer(
        &self,
        request: &Request,
        cookie: Option<&Token>,
    ) -> Result<Response, Error> {
        let reply = self.call(request, cookie)?;
        assert!(reply.session.is_none());
        Ok(reply.response)
    }
}

fn copy(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

pub(crate) fn run(
    browser: &Browser,
    http: &Http,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let named = |name: &str, display_name: &str| {
        let (nonce, counters) = proof(browser);
        Request::Register {
            username: name.into(),
            display_name: Some(display_name.into()),
            nonce,
            counters,
            invite_code: None,
        }
    };
    let register = |name: &str| named(name, "Web_Player");
    refusals(browser, http, &named);
    let Response::Enrollment {
        identity: account,
        ticket,
    } = browser.answer(&register("web-player"), None).unwrap()
    else {
        panic!("an enrollment");
    };
    let context = Context::new(http.endpoint.issuer(), account.account, account.epoch).unwrap();
    let (enrollment, message) = Enrollment::start(PASSWORD.into(), context).unwrap();
    let Response::EnrollmentChallenge { message } = browser
        .answer(
            &Request::EnrollmentStart {
                ticket: copy(&ticket),
                message,
            },
            None,
        )
        .unwrap()
    else {
        panic!("a challenge");
    };
    let result = enrollment.finish(&message).unwrap();
    let master = MasterKey::generate().unwrap();
    let wrapped = result.wrapping_key.wrap(&master).unwrap();
    let code = RecoveryCode::generate().unwrap();
    let recovery = code.wrap(context, &master).unwrap();
    let object = ObjectContext::new(context, account.account, 1).unwrap();
    let document = master.seal_object(object, DOCUMENT).unwrap();
    let finish = |recovery: Option<&WrappedMasterKey>| Request::EnrollmentFinish {
        ticket: copy(&ticket),
        record: result.upload.clone(),
        wrapped_master: wrapped.as_bytes().to_vec(),
        document: document.clone(),
        recovery: recovery.map(|r| r.as_bytes().to_vec()),
    };
    assert_eq!(
        browser.answer(&finish(None), None).err(),
        Some(Error::Rejected)
    );
    assert!(matches!(
        browser.answer(&finish(Some(&recovery)), None).unwrap(),
        Response::Done
    ));
    // Central stores the recovery wrapper as sent: the code opens it to the same key.
    let stored: Vec<u8> = runtime
        .block_on(operator.query_one_raw(sea_orm::Statement::from_string(
            sea_orm::DbBackend::Postgres,
            "SELECT recovery_wrapped_master FROM central_identity.accounts WHERE username_key = 'web-player'",
        )))
        .unwrap()
        .unwrap()
        .try_get("", "recovery_wrapped_master")
        .unwrap();
    let opened = code
        .unwrap(context, &WrappedMasterKey::from_bytes(&stored).unwrap())
        .unwrap();
    let first = ObjectContext::new(context, account.account, 1).unwrap();
    assert_eq!(&opened.open_object(first, &document).unwrap()[..], DOCUMENT);
    budgets(browser);
    let cookie = sign_in(browser, http, context);
    let private = super::mcp_account::run(http, browser, &cookie, runtime, operator);
    summary(browser, http, &cookie, account, &recovery);
    session(browser, http, bridge, &cookie);
    directory(browser, http, &cookie, runtime, operator);
    // With the terms accepted, the registration's own wrapper is `Done` again
    // and another is a conflict: a registered account keeps its code.
    let set = |r: &WrappedMasterKey| Request::SetRecovery {
        recovery: r.as_bytes().to_vec(),
    };
    assert!(matches!(
        browser.answer(&set(&recovery), Some(&cookie)).unwrap(),
        Response::Done
    ));
    let other = RecoveryCode::generate()
        .unwrap()
        .wrap(context, &master)
        .unwrap();
    assert_eq!(
        browser.answer(&set(&other), Some(&cookie)).err(),
        Some(Error::Conflict)
    );
    play(browser, http, &cookie);
    super::mcp_account::after_logout(http, &private);
    moved(browser, http, bridge, runtime, operator);
}

/// Registration is the browser listener's; with a good key a taken name is
/// a conflict, and a display name a person may not choose is refused (from
/// another address: these count against its budget).
fn refusals(browser: &Browser, http: &Http, named: &dyn Fn(&str, &str) -> Request) {
    assert_eq!(
        http.exchange(&named("web-player", "Web_Player"), None)
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        browser
            .answer(&named("synthetic", "Web_Player"), None)
            .err(),
        Some(Error::Conflict),
        "a registration learns that the name is taken"
    );
    let elsewhere = Browser {
        address: browser.address,
        client: "198.51.100.78",
    };
    for refused in [
        "Admin",
        "b-a-y-l-e-e",
        "_Web",
        "Web Player",
        "seventeen_chars_x",
    ] {
        assert_eq!(
            elsewhere.answer(&named("web-player", refused), None).err(),
            Some(Error::Rejected),
            "{refused}"
        );
    }
}

/// The account page's summary of a registered account; storing a code needs
/// the terms accepted, checked against the cookie's browser session.
fn summary(
    browser: &Browser,
    http: &Http,
    cookie: &Token,
    account: Identity,
    recovery: &WrappedMasterKey,
) {
    let Response::AccountSummary {
        identity,
        username,
        display_name: Some(display_name),
        tag: Some(tag),
        source: AccountSource::Registered,
        recovery: true,
        admin: false,
        signed_in_at,
        expires_at,
    } = browser
        .answer(&Request::AccountSummary, Some(cookie))
        .unwrap()
    else {
        panic!("a registered account's summary");
    };
    assert_eq!(identity.account, account.account);
    assert_eq!(username, "web-player");
    // The name chosen at registration, as typed, and the tag drawn with it.
    assert_eq!(display_name, "Web_Player");
    super::ranked::public(http, identity.account, &display_name, tag);
    assert!((REGISTERED_TAG_FLOOR..=0xffff).contains(&tag), "{tag}");
    assert_eq!(expires_at - signed_in_at, 900, "issued at the sign-in");
    assert_eq!(
        browser.answer(&Request::AccountSummary, None).err(),
        Some(Error::Rejected)
    );
    assert!(
        http.exchange(&Request::AccountSummary, Some(cookie.into()))
            .is_err()
    );
    let set = Request::SetRecovery {
        recovery: recovery.as_bytes().to_vec(),
    };
    assert_eq!(
        browser.answer(&set, Some(cookie)).err(),
        Some(Error::TermsRequired),
        "the terms in force are not accepted yet"
    );
}

/// A player of the official gateway, its move closed, signs in on the
/// website: the summary says it moved and has no code; the code the page
/// makes is stored once the terms are accepted, on the website only, and
/// opens the account's master key.
fn moved(
    browser: &Browser,
    http: &Http,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let (context, identity, master, cookie) = moved_sign_in(browser, http, bridge);
    // What the page's `recovery_create` does: the same master key under a new code.
    let code = RecoveryCode::generate().unwrap();
    let recovery = code.wrap(context, &master).unwrap();
    let set = |r: &WrappedMasterKey| Request::SetRecovery {
        recovery: r.as_bytes().to_vec(),
    };
    // The native listener stores none, with its own session or the cookie.
    let token = native_refuses(http, context, identity, &cookie, &set(&recovery));
    assert_eq!(
        browser.answer(&set(&recovery), None).err(),
        Some(Error::Rejected)
    );
    // Not before the terms in force are accepted, then stored once; the same
    // bytes again are done, another code a conflict.
    assert_eq!(
        browser.answer(&set(&recovery), Some(&cookie)).err(),
        Some(Error::TermsRequired)
    );
    let name = |display_name: &str| Request::SetDisplayName {
        display_name: display_name.into(),
    };
    assert_eq!(
        browser.answer(&name("Moved_Player"), Some(&cookie)).err(),
        Some(Error::TermsRequired)
    );
    accept_terms(browser, &cookie);
    for _ in 0..2 {
        assert!(matches!(
            browser.answer(&set(&recovery), Some(&cookie)).unwrap(),
            Response::Done
        ));
    }
    // The carried name is the account's: the same again is done, another
    // is a rename, which waits (and a reserved one is no name at all).
    assert!(matches!(
        browser
            .answer(&name("Moved_Player"), Some(&cookie))
            .unwrap(),
        Response::Done
    ));
    for (other, refusal) in [("Someone", Error::Conflict), ("Admin", Error::Rejected)] {
        assert_eq!(
            browser.answer(&name(other), Some(&cookie)).err(),
            Some(refusal)
        );
    }
    assert_eq!(
        browser.answer(&name("Moved_Player"), None).err(),
        Some(Error::Rejected),
        "no cookie, no account"
    );
    let other = RecoveryCode::generate()
        .unwrap()
        .wrap(context, &master)
        .unwrap();
    assert_eq!(
        browser.answer(&set(&other), Some(&cookie)).err(),
        Some(Error::Conflict)
    );
    assert!(matches!(
        browser
            .answer(&Request::AccountSummary, Some(&cookie))
            .unwrap(),
        Response::AccountSummary { recovery: true, .. }
    ));
    // The stored wrapper opens with the code to the account's master key.
    let stored: Vec<u8> = runtime
        .block_on(operator.query_one_raw(sea_orm::Statement::from_string(
            sea_orm::DbBackend::Postgres,
            "SELECT recovery_wrapped_master FROM central_identity.accounts WHERE legacy_id = 'moved-legacy'",
        )))
        .unwrap()
        .unwrap()
        .try_get("", "recovery_wrapped_master")
        .unwrap();
    let opened = code
        .unwrap(context, &WrappedMasterKey::from_bytes(&stored).unwrap())
        .unwrap();
    let probe = ObjectContext::new(context, identity.account, 9).unwrap();
    let sealed = master.seal_object(probe, b"probe").unwrap();
    assert_eq!(&opened.open_object(probe, &sealed).unwrap()[..], b"probe");
    assert!(matches!(
        browser.answer(&Request::Logout, Some(&cookie)).unwrap(),
        Response::Done
    ));
    http.exchange(&Request::Logout, Some((&token).into()))
        .unwrap();
}

/// The cookie's account accepts Central's terms in force, which it had not.
pub(crate) fn accept_terms(browser: &Browser, cookie: &Token) {
    let Response::TermsStatus {
        current: Some(current),
        accepted: false,
    } = browser.answer(&Request::TermsStatus, Some(cookie)).unwrap()
    else {
        panic!("terms to accept");
    };
    assert!(matches!(
        browser
            .answer(
                &Request::AcceptTerms {
                    subject: TermsSubject::Central,
                    version: current.version,
                    digest: current.digest,
                },
                Some(cookie),
            )
            .unwrap(),
        Response::Done
    ));
}

/// Registration is budgeted per client address, five an hour; a page from
/// another origin is refused before any of that.
fn budgets(browser: &Browser) {
    let discover = central_api::encode(&Request::Discover {
        username: "web-player".into(),
    })
    .unwrap();
    for origin in ["https://evil.example", "null", "https://central.baylee.app"] {
        assert_eq!(
            browser.post(origin, &discover, None).status,
            403,
            "{origin}"
        );
    }
    // Two registrations so far from this address; three more refused for
    // their name, after their proof of work.
    let wrong = |name: &str| {
        let (nonce, counters) = proof(browser);
        Request::Register {
            username: name.into(),
            display_name: None,
            nonce,
            counters,
            invite_code: None,
        }
    };
    for _ in 0..3 {
        assert_eq!(
            browser.answer(&wrong("ab"), None).err(),
            Some(Error::Rejected)
        );
    }
    let right = |name: &str| {
        let (nonce, counters) = proof(browser);
        Request::Register {
            username: name.into(),
            display_name: None,
            nonce,
            counters,
            invite_code: None,
        }
    };
    assert_eq!(
        browser.answer(&right("budget-probe"), None).err(),
        Some(Error::Busy)
    );
    let neighbour = Browser {
        address: browser.address,
        client: "198.51.100.77",
    };
    // its neighbour's budget is its own: answered, and refused for the name
    assert_eq!(
        neighbour.answer(&wrong("ab"), None).err(),
        Some(Error::Rejected)
    );
}

/// Sign-in on the website: the session goes to the cookie, never into the body.
fn sign_in(browser: &Browser, http: &Http, context: Context) -> Token {
    let Response::Discovery {
        discovery: Discovery::Central { identity },
    } = browser
        .answer(
            &Request::Discover {
                username: "Web-Player".into(),
            },
            None,
        )
        .unwrap()
    else {
        panic!("a central account");
    };
    // An attempt started on the native surface does not finish on the website.
    let (login, message) = Login::start(PASSWORD.into(), context).unwrap();
    let Response::LoginChallenge { attempt, message } = http
        .exchange(&Request::LoginStart { identity, message }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let result = login.finish(&message).unwrap();
    let finish = Request::LoginFinish {
        attempt,
        message: result.finalization,
    };
    assert_eq!(browser.call(&finish, None).err(), Some(Error::Rejected));
    let (login, message) = Login::start(PASSWORD.into(), context).unwrap();
    let Response::LoginChallenge { attempt, message } = browser
        .answer(&Request::LoginStart { identity, message }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let result = login.finish(&message).unwrap();
    let reply = browser
        .call(
            &Request::LoginFinish {
                attempt,
                message: result.finalization,
            },
            None,
        )
        .unwrap();
    let Response::BrowserSession {
        identity: signed_in,
        username,
        wrapped_master,
        expires_at,
    } = reply.response
    else {
        panic!("a browser session");
    };
    assert_eq!(signed_in.account, identity.account);
    assert_eq!(
        username, "web-player",
        "the canonical name, though typed Web-Player"
    );
    assert!(expires_at > 0);
    // The page unwraps the master key only to see that the password worked.
    result
        .wrapping_key
        .unwrap(&WrappedMasterKey::from_bytes(&wrapped_master).unwrap())
        .unwrap();
    reply.session.expect("a session for the cookie")
}

/// The cookie is a browser session only: as a native bearer it is nothing.
fn no_native_bearer(http: &Http, cookie: &Token) {
    for request in [Request::SessionStatus, Request::RenewSession] {
        assert!(http.exchange(&request, Some(cookie.into())).is_err());
    }
}

/// Operations outside the browser listener's list are refused, with any token.
fn outside(browser: &Browser, bridge: &Token, cookie: &Token) {
    let metadata = || central_api::gateway::GatewayMetadata {
        name: "Synthetic official gateway".into(),
        version: "test-1".into(),
        website: format!("{GATEWAY}/"),
    };
    for (request, token) in [
        (Request::ReadDocument, cookie),
        (Request::CreateObject, cookie),
        (
            Request::GatewayToken {
                gateway: GATEWAY.into(),
                purpose: GatewayPurpose::Admit,
            },
            cookie,
        ),
        (
            Request::GatewayActToken {
                gateway: GATEWAY.into(),
                act: central_api::wire::GatewayAct::Close,
                game: super::GAME,
            },
            cookie,
        ),
        (
            Request::GatewayOrderToken {
                gateway: GATEWAY.into(),
                order: central_api::wire::GatewayOrder::Announce {},
            },
            cookie,
        ),
        (
            Request::AdminClient {
                request: central_api::admin::client::Ask::Overview {},
            },
            cookie,
        ),
        // (a gateway's terms are accepted here since 19.12.2026, for one a browser may
        // be sent to: `web_play.rs`)
        (
            Request::WebPlayRefresh {
                sid: "ab".repeat(16),
            },
            bridge,
        ),
        (
            Request::LegacyStatus {
                legacy_id: "synthetic-legacy".into(),
            },
            bridge,
        ),
        (
            Request::GatewayHeartbeat {
                metadata: metadata(),
            },
            bridge,
        ),
        (
            Request::GatewayPulse {
                metadata: metadata(),
                activity: central_api::gateway::GatewayActivity {
                    players: 1,
                    playing: 1,
                    tables: 1,
                    games: 1,
                },
            },
            bridge,
        ),
    ] {
        assert!(browser.refused(&request, Some(token)));
    }
}

fn session(browser: &Browser, http: &Http, bridge: &Token, cookie: &Token) {
    no_native_bearer(http, cookie);
    // The browser's status names the account, which the native one does not.
    let Response::BrowserStatus {
        username,
        expires_at,
        ..
    } = browser
        .answer(&Request::SessionStatus, Some(cookie))
        .unwrap()
    else {
        panic!("a browser status");
    };
    assert_eq!(username, "web-player");
    assert!(expires_at > 0);
    assert_eq!(
        browser.answer(&Request::SessionStatus, None).err(),
        Some(Error::Rejected)
    );
    // The page renews its session with the cookie, never as a native bearer.
    let Response::Renewed {
        expires_at: renewed,
    } = browser
        .answer(&Request::RenewSession, Some(cookie))
        .unwrap()
    else {
        panic!("a renewal");
    };
    assert!(
        renewed >= expires_at,
        "a renewal never shortens the session"
    );
    assert_eq!(
        browser.answer(&Request::RenewSession, None).err(),
        Some(Error::Rejected)
    );
    outside(browser, bridge, cookie);
    // Central's terms are read and accepted on the website.
    let Response::TermsStatus {
        current: Some(current),
        accepted: false,
    } = browser.answer(&Request::TermsStatus, Some(cookie)).unwrap()
    else {
        panic!("terms to accept");
    };
    assert!(matches!(
        browser
            .answer(
                &Request::AcceptTerms {
                    subject: TermsSubject::Central,
                    version: current.version.clone(),
                    digest: current.digest,
                },
                Some(cookie),
            )
            .unwrap(),
        Response::Done
    ));
    assert!(matches!(
        browser.answer(&Request::TermsStatus, Some(cookie)).unwrap(),
        Response::TermsStatus { accepted: true, .. }
    ));
}

/// The public directory is read on the browser listener without a session,
/// as on the native route, and lists the same gateways; so are the public
/// figures, with the same accounts and counts, and a cookie sent along
/// changes nothing.
fn directory(
    browser: &Browser,
    http: &Http,
    cookie: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let Response::GatewayDirectory { gateways } = browser
        .answer(&Request::GatewayDirectory { after: None }, None)
        .unwrap()
    else {
        panic!("the directory");
    };
    let native = central_client::gateway_directory(http, None).unwrap();
    assert!(!gateways.is_empty());
    assert_eq!(
        gateways.iter().map(|entry| entry.id).collect::<Vec<_>>(),
        native.iter().map(|entry| entry.id).collect::<Vec<_>>()
    );
    // As if every listed gateway had just reported (their pulses are the
    // native route's, and are tested there).
    runtime
        .block_on(operator.execute_unprepared(
            "UPDATE central_identity.gateways g SET last_seen = pg_catalog.clock_timestamp(),
                 activity_players = 5, activity_playing = 4, activity_tables = 2,
                 activity_games = 1,
                 activity_at = pg_catalog.clock_timestamp()
             WHERE EXISTS (SELECT 1 FROM central_identity.gateway_approvals p
                 WHERE p.gateway_id = g.id AND p.enabled)",
        ))
        .unwrap();
    let native = central_client::public_figures(http, None).unwrap();
    assert_eq!(
        native.gateways.iter().map(|g| g.id).collect::<Vec<_>>(),
        gateways.iter().map(|entry| entry.id).collect::<Vec<_>>()
    );
    assert!(native.accounts >= 1);
    for sent in [None, Some(cookie)] {
        let Response::PublicFigures { accounts, gateways } = browser
            .answer(&Request::PublicFigures { after: None }, sent)
            .unwrap()
        else {
            panic!("the figures");
        };
        assert_eq!((accounts, &gateways), (native.accounts, &native.gateways));
        assert_eq!(
            gateways[0].activity,
            central_api::gateway::GatewayActivity {
                players: 5,
                playing: 4,
                tables: 2,
                games: 1,
            }
        );
    }
    runtime
        .block_on(operator.execute_unprepared(
            "UPDATE central_identity.gateways SET activity_players = NULL, activity_playing = NULL,
                 activity_tables = NULL, activity_games = NULL, activity_at = NULL",
        ))
        .unwrap();
}

/// The same account plays natively beside its browser session; signing out of
/// the website ends only the browser session.
fn play(browser: &Browser, http: &Http, cookie: &Token) {
    let Discovery::Central { identity } =
        central_client::discover(http, "web-player".into()).unwrap()
    else {
        panic!("a central account");
    };
    let mut session = central_client::login(http, identity, PASSWORD.into()).unwrap();
    assert_eq!(session.document(), DOCUMENT);
    assert!(session.migration_closed(http).unwrap());
    browser
        .answer(&Request::SessionStatus, Some(cookie))
        .unwrap();
    session.confirm_restored(http).unwrap();
    let (token, _) = session
        .gateway_token(http, GATEWAY.into(), GatewayPurpose::Admit)
        .unwrap();
    let admitted = http.gateway_claims(&token, GATEWAY);
    assert_eq!(admitted.account(), Some(identity.account));
    assert_eq!(admitted.legacy_id, None);
    assert!(matches!(
        browser.answer(&Request::Logout, Some(cookie)).unwrap(),
        Response::Done
    ));
    assert!(
        browser
            .answer(&Request::SessionStatus, Some(cookie))
            .is_err()
    );
    assert_eq!(
        browser.answer(&Request::Logout, None).err(),
        Some(Error::Rejected)
    );
    session.check_active(http).unwrap();
    session.logout(http).unwrap();
}

const MOVED: &str = "synthetic moved password";

/// A player moved from the official gateway as Baylee's client moves one
/// (`LegacyReserve` by the bridge, enrollment, restore, `LegacyClose`), then
/// its sign-in on the website, as the page runs it: its context, identity,
/// master key and cookie. The summary says it moved here and has no code.
fn moved_sign_in(
    browser: &Browser,
    http: &Http,
    bridge: &Token,
) -> (Context, Identity, MasterKey, Token) {
    let Response::Enrollment { identity, ticket } = http
        .exchange(
            &Request::LegacyReserve {
                legacy_id: "moved-legacy".into(),
                username: "moved-player".into(),
                display_name: Some("Moved_Player".into()),
                tag: Some(13),
            },
            Some(bridge.into()),
        )
        .unwrap()
    else {
        panic!("a legacy enrollment");
    };
    central_client::enroll(http, identity, ticket, MOVED.into(), DOCUMENT).unwrap();
    let mut session = central_client::login(http, identity, MOVED.into()).unwrap();
    session.confirm_restored(http).unwrap();
    http.exchange(
        &Request::LegacyClose {
            legacy_id: "moved-legacy".into(),
            identity,
        },
        Some(bridge.into()),
    )
    .unwrap();
    session.logout(http).unwrap();
    let Response::Discovery {
        discovery: Discovery::Central { identity },
    } = browser
        .answer(
            &Request::Discover {
                username: "Moved-Player".into(),
            },
            None,
        )
        .unwrap()
    else {
        panic!("a central account");
    };
    let context = Context::new(http.endpoint.issuer(), identity.account, identity.epoch).unwrap();
    let (login, message) = Login::start(MOVED.into(), context).unwrap();
    let Response::LoginChallenge { attempt, message } = browser
        .answer(&Request::LoginStart { identity, message }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let result = login.finish(&message).unwrap();
    let reply = browser
        .call(
            &Request::LoginFinish {
                attempt,
                message: result.finalization,
            },
            None,
        )
        .unwrap();
    let Response::BrowserSession { wrapped_master, .. } = reply.response else {
        panic!("a browser session");
    };
    let cookie = reply.session.expect("a session for the cookie");
    // The bridge carried its name and tag from the official gateway.
    let Response::AccountSummary {
        identity: summarized,
        username,
        display_name: Some(display_name),
        tag: Some(13),
        source: AccountSource::Legacy,
        recovery: false,
        admin: false,
        ..
    } = browser
        .answer(&Request::AccountSummary, Some(&cookie))
        .unwrap()
    else {
        panic!("a moved account's summary");
    };
    assert_eq!(summarized.account, identity.account);
    assert_eq!(username, "moved-player");
    assert_eq!(display_name, "Moved_Player");
    let master = result
        .wrapping_key
        .unwrap(&WrappedMasterKey::from_bytes(&wrapped_master).unwrap())
        .unwrap();
    (context, identity, master, cookie)
}

/// A native session of the moved account: the native listener takes no
/// recovery code, tells the account's name but not whether it is an
/// administrator's, and knows no cookie. Returns the session.
fn native_refuses(
    http: &Http,
    context: Context,
    identity: Identity,
    cookie: &Token,
    set: &Request,
) -> SignedToken {
    let (native, message) = Login::start(MOVED.into(), context).unwrap();
    let Response::LoginChallenge { attempt, message } = http
        .exchange(&Request::LoginStart { identity, message }, None)
        .unwrap()
    else {
        panic!("a challenge");
    };
    let finished = native.finish(&message).unwrap();
    let Response::Session { token, .. } = http
        .exchange(
            &Request::LoginFinish {
                attempt,
                message: finished.finalization,
            },
            None,
        )
        .unwrap()
    else {
        panic!("a native session");
    };
    let name = Request::SetDisplayName {
        display_name: "Moved_Player".into(),
    };
    let own = |request: &Request| http.exchange(request, Some(Bearer::from(&token)));
    assert_eq!(own(set).err(), Some(Error::Rejected));
    assert_eq!(own(&name).err(), Some(Error::TermsRequired));
    assert!(matches!(
        own(&Request::AccountSummary),
        Ok(Response::AccountSummary { admin: false, .. })
    ));
    for request in [&Request::AccountSummary, set, &name] {
        assert_eq!(
            http.exchange(request, Some(Bearer::from(cookie))).err(),
            Some(Error::Rejected)
        );
    }
    token
}
