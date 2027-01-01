//! Signing in from Baylee's own page over the real listeners
//! (`docs/accounts/page-sign-in.md`): the installed client's, the website's and the
//! page's own, one service and PostgreSQL behind them. The website's half is
//! made here as its page and its crypto Worker make it; the page's half is the
//! SDK's. What each step gives, that everything ends where it should, and what
//! a stolen, late, repeated or foreign piece is worth. Every answer of the
//! page's listener is checked for the permission without which the page could
//! not read it, refusals too.
use super::{Http, answered, browser::Browser, config, email::Recorder, password, push};
use crate::{browser_policy_config, central_policy_config, prepare};
use central_api::{
    Bearer, Endpoint, Error, PROTOCOL_HEADER, PROTOCOL_VERSION, Token,
    owner::{OwnerAnswer, OwnerRequest},
    page::{PATH, PICTURE_PATH, PageSocket, SOCKET_PATH, request_digest},
    wire::{GatewayPurpose, Request, Response},
};
use central_client::{
    PairingSecret, Session, Transport,
    page::{PageSignIn, tower_socket},
    tower_identity,
};
use central_crypto::{
    opaque::server::ServerKeys,
    pairing::{self, SEALED_LEN, SealBinding},
};
use central_http::{BrowserOrigin, DevelopmentServer};
use central_identity::IdentityService;
use central_postgres::AccountStore;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, Value, prelude::Uuid};
use std::{
    net::{SocketAddr, TcpStream},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};
use tokio::{runtime::Runtime, sync::oneshot};

mod codes;
mod devices;
mod ranked;

/// The page's origin: nothing listens there, the browser would.
const PLAY: &str = "http://127.0.0.1:28795";
/// The website's, as the page is configured with it.
const SITE: &str = "http://127.0.0.1:28794";
const TOWER: &str = "http://127.0.0.1:29872";

/// The page's transport: its listener, asked as a browser asks it.
struct Page {
    endpoint: Endpoint,
    address: SocketAddr,
}

impl Page {
    /// One request as given, from `origin`; the page may read every answer to
    /// its own, and nothing gives another one that permission.
    fn raw(
        &self,
        start: &str,
        origin: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, String, Vec<u8>) {
        let mut sent = vec![("Origin", origin)];
        sent.extend_from_slice(headers);
        let (status, head, body) =
            Http::raw_at(self.address, &self.address.to_string(), start, &sent, body);
        let head = head.to_lowercase();
        // Named twice it is nobody's, as no browser names it.
        let ours = origin == PLAY && headers.iter().all(|(name, _)| *name != "Origin");
        let said = |line: &str| head.lines().any(|other| other == line);
        assert!(said("vary: origin"), "{head}");
        assert_eq!(
            said(&format!("access-control-allow-origin: {PLAY}")),
            ours,
            "{head}"
        );
        assert_eq!(said("access-control-expose-headers: date"), ours, "{head}");
        for never in [
            "access-control-allow-credentials",
            "location:",
            "set-cookie",
        ] {
            assert!(!head.contains(never), "{head}");
        }
        (status, head, body)
    }

    fn posted(
        &self,
        path: &str,
        kind: &str,
        body: &[u8],
        bearer: Option<Bearer<'_>>,
    ) -> Result<Vec<u8>, Error> {
        let bearer = bearer.map(Bearer::header);
        let mut headers = vec![(PROTOCOL_HEADER, PROTOCOL_VERSION), ("Content-Type", kind)];
        if let Some(bearer) = &bearer {
            headers.push(("Authorization", bearer.as_str()));
        }
        let (status, _, body) = self.raw(&format!("POST {path}"), PLAY, &headers, body);
        answered(&status.to_string())?;
        Ok(body)
    }

    fn socket(&self, first: &str) -> push::Socket {
        push::page_socket(self.address, SOCKET_PATH, PLAY, "", first).unwrap()
    }
}

impl Transport for Page {
    fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }
    fn exchange(&self, request: &Request, bearer: Option<Bearer<'_>>) -> Result<Response, Error> {
        let body = central_api::encode(request)?;
        central_api::decode(&self.posted(PATH, "application/json", &body, bearer)?)
    }
    fn upload(
        &self,
        _path: &'static str,
        media_type: &'static str,
        file: &[u8],
        bearer: Bearer<'_>,
    ) -> Result<Vec<u8>, Error> {
        self.posted(PICTURE_PATH, media_type, file, Some(bearer))
    }
}

struct Fixture<'a> {
    http: &'a Http,
    browser: &'a Browser,
    page: &'a Page,
    store: &'a AccountStore,
    keys: &'a ServerKeys,
    bridge: &'a Token,
    /// The mailer's place: no mail leaves the process.
    mailer: &'a Arc<Recorder>,
    runtime: &'a Runtime,
    operator: &'a DatabaseConnection,
}

/// An account, signed in with the installed client and on the website.
struct Person {
    account: password::Registered,
    native: Session,
    cookie: Token,
}

/// What the website holds between its start and its approval.
struct Consent {
    code: Token,
    secret: PairingSecret,
    key: [u8; 32],
    challenge: [u8; 32],
    state: String,
    expires_at: i64,
}

fn copy(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

/// The error of what must be refused; a session has no `Debug`.
#[track_caller]
fn refused<T>(answer: Result<T, Error>) -> Error {
    answer.err().expect("this is refused")
}

impl Consent {
    fn binding(&self, person: &Person) -> SealBinding {
        SealBinding {
            context: person.account.context,
            handle: *self.code.to_secret_bytes(),
            expires_at: self.expires_at,
        }
    }

    fn seal(&self, person: &Person) -> [u8; SEALED_LEN] {
        person
            .account
            .master
            .seal_for_pairing(&self.secret, &self.key, &self.binding(person))
            .unwrap()
    }

    /// The approval of `person`, as the Worker makes it.
    fn approval(&self, person: &Person) -> Request {
        self.approval_and(person, false)
    }

    /// The same, and with `sign_out` the end of the website's session.
    fn approval_and(&self, person: &Person, sign_out: bool) -> Request {
        let sealed = self.seal(person);
        let check = person
            .account
            .master
            .key_check(person.account.context)
            .unwrap();
        Request::PageApprove {
            code: copy(&self.code),
            proof: pairing::approval_proof(
                &check,
                &self.code.to_secret_bytes(),
                &self.key,
                &self.challenge,
                &sealed,
            )
            .to_vec(),
            sealed: sealed.to_vec(),
            sign_out,
        }
    }

    fn fragment(&self) -> String {
        let secret =
            Token::from_secret_bytes(zeroize::Zeroizing::new(*self.secret.as_bytes())).hex();
        format!(
            "#code={}&secret={}&state={}",
            self.code.hex().as_str(),
            secret.as_str(),
            self.state
        )
    }
}

impl Fixture<'_> {
    /// Another service on the same store with the same keys, for `page`.
    fn service(&self, page: Option<&str>) -> Arc<IdentityService> {
        service(
            self.store,
            self.http.endpoint(),
            self.keys,
            self.bridge,
            self.mailer,
            page,
        )
    }

    fn person(&self, name: &str, client: &'static str) -> Person {
        // Its own address: registrations are counted by it.
        let browser = Browser {
            address: self.browser.address,
            client,
        };
        let account = password::register(name, self.http, &browser);
        let mut native =
            central_client::login(self.http, account.identity, password::OLD.into()).unwrap();
        native.ensure_key_check(self.http).unwrap();
        native.confirm_restored(self.http).unwrap();
        let cookie =
            password::browser_sign_in(&browser, account.identity, account.context, password::OLD);
        super::browser::accept_terms(&browser, &cookie);
        Person {
            account,
            native,
            cookie,
        }
    }

    fn asked(&self, person: &Person, request: &Request) -> Result<Response, Error> {
        self.browser.answer(request, Some(&person.cookie))
    }

    /// The website at the `address` the page sent the browser to, after the
    /// password: the code is started and nothing is approved.
    fn started(&self, person: &Person, address: &str) -> Consent {
        let (digest, fields) = address
            .strip_prefix(SITE)
            .and_then(|rest| rest.strip_prefix("/authorize-page?request="))
            .and_then(|rest| rest.split_once('#'))
            .expect("the website's consent page");
        let field = |name: &str| {
            fields
                .split('&')
                .find_map(|field| field.strip_prefix(name)?.strip_prefix('='))
                .unwrap()
        };
        let bytes = |name: &str| *Token::from_hex(field(name)).unwrap().to_secret_bytes();
        let (key, challenge) = (bytes("key"), bytes("challenge"));
        assert_eq!(digest, request_digest(&key, &challenge, &bytes("state")));
        let Ok(Response::PageStarted { code, expires_at }) = self.asked(
            person,
            &Request::PageStart {
                public_key: key.to_vec(),
                challenge: challenge.to_vec(),
            },
        ) else {
            panic!("a code");
        };
        assert!((1..=60).contains(&(expires_at - super::now())));
        Consent {
            code,
            secret: PairingSecret::generate().unwrap(),
            key,
            challenge,
            state: field("state").to_owned(),
            expires_at,
        }
    }

    /// The whole consent: the fragment the browser goes back with, to the
    /// configured page and nowhere else.
    fn consent(&self, person: &Person, address: &str) -> String {
        let consent = self.started(person, address);
        let Ok(Response::PageApproved { return_to }) =
            self.asked(person, &consent.approval(person))
        else {
            panic!("an approval");
        };
        assert_eq!(return_to, format!("{PLAY}/"));
        consent.fragment()
    }

    /// Signed in from the page.
    fn signed_in(&self, person: &Person) -> Session {
        let sign_in = PageSignIn::begin(self.page.endpoint()).unwrap();
        let fragment = self.consent(person, &sign_in.address());
        let (mut session, _) = sign_in.redeem(self.page, &fragment).unwrap();
        session.confirm_restored(self.page).unwrap();
        session
    }

    fn sql(&self, sql: &str, account: [u8; 16]) -> u64 {
        self.runtime
            .block_on(self.operator.execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                sql,
                [Value::from(Uuid::from_bytes(account))],
            )))
            .unwrap()
            .rows_affected()
    }

    /// The account's page sessions in the store, ended or not.
    fn page_sessions(&self, person: &Person) -> i64 {
        self.runtime
            .block_on(self.operator.query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT count(*) AS count FROM central_identity.sessions
                 WHERE account_id=$1 AND kind='page'",
                [Value::from(Uuid::from_bytes(
                    person.account.identity.account,
                ))],
            )))
            .unwrap()
            .unwrap()
            .try_get("", "count")
            .unwrap()
    }

    /// What the website's account page says of the page's session.
    fn listed(&self, person: &Person) -> Option<central_api::owner::PageSessionInfo> {
        let Ok(Response::Owner {
            answer: OwnerAnswer::PageSession { session },
        }) = self.asked(
            person,
            &Request::Owner {
                request: OwnerRequest::PageSession,
            },
        )
        else {
            panic!("the account page's answer");
        };
        session
    }
}

pub(crate) fn run() {
    over_the_listeners(scenarios);
}

/// Signing in with a device's own key, over the same three
/// (`docs/accounts/device-sign-in.md`).
pub(crate) fn devices() {
    over_the_listeners(devices::run);
}

fn over_the_listeners(scenarios: impl FnOnce(&Fixture<'_>)) {
    let runtime = Runtime::new().unwrap();
    let operator = runtime.block_on(prepare());
    let store = runtime
        .block_on(AccountStore::connect_dev(config(
            "central_runtime",
            "CENTRAL_TEST_RUNTIME_PASSWORD",
        )))
        .unwrap();
    let listener = |config| -> DevelopmentServer {
        runtime.block_on(DevelopmentServer::bind(config)).unwrap()
    };
    let native = listener(central_policy_config());
    let website = listener(browser_policy_config());
    let page = listener(central_policy_config());
    let (address, site, play) = (native.local_addr(), website.local_addr(), page.local_addr());
    let endpoint = Endpoint::development(&format!("http://{address}")).unwrap();
    let bridge = Token::generate().unwrap();
    let keys = ServerKeys::generate();
    let mailer = Arc::new(Recorder::default());
    let identity = service(&store, &endpoint, &keys, &bridge, &mailer, Some(PLAY));
    let (stops, tasks) = serve(&runtime, &endpoint, &identity, native, website, page);
    let http = Http {
        endpoint: endpoint.clone(),
        address,
        identity,
        lose_write_reply: AtomicBool::new(false),
        lose_password_reply: AtomicBool::new(false),
        lose_delete_reply: AtomicBool::new(false),
    };
    let tested = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        super::media::disabled(&http);
        scenarios(&Fixture {
            http: &http,
            browser: &Browser {
                address: site,
                client: "198.51.100.90",
            },
            page: &Page {
                endpoint: endpoint
                    .clone()
                    .with_page(&format!("http://{play}"), SITE)
                    .unwrap(),
                address: play,
            },
            store: &store,
            keys: &keys,
            bridge: &bridge,
            mailer: &mailer,
            runtime: &runtime,
            operator: &operator,
        });
    }));
    for stop in stops {
        let _ = stop.send(());
    }
    runtime.block_on(async {
        for task in tasks {
            tokio::time::timeout(Duration::from_secs(5), task)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
        }
        store.close().await.unwrap();
        operator.close().await.unwrap();
    });
    for closed in [address, site, play] {
        assert!(TcpStream::connect_timeout(&closed, Duration::from_millis(200)).is_err());
    }
    if let Err(panic) = tested {
        std::panic::resume_unwind(panic);
    }
}

type Tasks = [tokio::task::JoinHandle<std::io::Result<()>>; 3];

/// The three listeners, one service behind them.
fn serve(
    runtime: &Runtime,
    endpoint: &Endpoint,
    identity: &Arc<IdentityService>,
    native: DevelopmentServer,
    website: DevelopmentServer,
    page: DevelopmentServer,
) -> ([oneshot::Sender<()>; 3], Tasks) {
    let stops: [_; 3] = std::array::from_fn(|_| oneshot::channel::<()>());
    let [(a, native_stop), (b, website_stop), (c, page_stop)] = stops;
    let stopped = |stop: oneshot::Receiver<()>| async {
        let _ = stop.await;
    };
    let (native_stop, website_stop, page_stop) = (
        stopped(native_stop),
        stopped(website_stop),
        stopped(page_stop),
    );
    let to = || (endpoint.clone(), identity.clone());
    let ((e1, i1), (e3, i3)) = (to(), to());
    let tasks = [
        runtime.spawn(async move { native.run_with_identity(&e1, i1, native_stop).await }),
        runtime.spawn(website.run_browser(identity.clone(), BrowserOrigin::live(), website_stop)),
        runtime.spawn(async move { page.run_page(&e3, i3, page_stop).await }),
    ];
    ([a, b, c], tasks)
}

fn service(
    store: &AccountStore,
    endpoint: &Endpoint,
    keys: &ServerKeys,
    bridge: &Token,
    mailer: &Arc<Recorder>,
    page: Option<&str>,
) -> Arc<IdentityService> {
    let restored = ServerKeys::from_secret_bytes(&keys.to_secret_bytes()).unwrap();
    Arc::new(
        IdentityService::new(
            store.clone(),
            endpoint,
            restored,
            bridge,
            "http://127.0.0.1:28766",
            super::token_keys(),
        )
        .unwrap()
        .with_terms(Some(super::terms::central_document()))
        .with_tower(Some(TOWER))
        .unwrap()
        .with_page(page)
        .unwrap()
        .with_ranked_players_shown(true)
        .with_mailer(mailer.clone())
        .with_registration_challenge(1, 64, Duration::ZERO),
    )
}

fn scenarios(fixture: &Fixture<'_>) {
    let mut first = fixture.person("page-first", "198.51.100.91");
    let second = fixture.person("page-second", "198.51.100.92");
    listener(fixture);
    sign_in_and_reload(fixture, &mut first);
    each_listener_its_own(fixture);
    ends(fixture, &mut first);
    ends_with_the_password_and_the_account(fixture);
    codes::good_once(fixture, &first, &second);
    codes::not_the_accounts(fixture, &first, &second);
    codes::outlives_a_website_that_only_asked(fixture);
    codes::begun_by_somebody_else(fixture, &first, &second);
    sockets(fixture, &first);
    ranked::run(fixture, &first, &second);
}

/// What a browser asks before anything else, and what is refused whoever asks.
fn listener(f: &Fixture<'_>) {
    let page = f.page;
    let asks = [
        ("Access-Control-Request-Method", "POST"),
        (
            "Access-Control-Request-Headers",
            "authorization,content-type,baylee-central-protocol",
        ),
    ];
    for path in [PATH, PICTURE_PATH] {
        let (status, head, body) = page.raw(&format!("OPTIONS {path}"), PLAY, &asks, b"");
        assert_eq!((status, body.len()), (204, 0));
        for line in [
            "access-control-allow-methods: post",
            "access-control-allow-headers: authorization, content-type, baylee-central-protocol, baylee-mat-framing",
            "access-control-max-age: 7200",
        ] {
            assert!(head.lines().any(|other| other == line), "{head}");
        }
    }
    let known = (PROTOCOL_HEADER, PROTOCOL_VERSION);
    let json = ("Content-Type", "application/json");
    let body = central_api::encode(&Request::PublicPopulation {}).unwrap();
    assert_eq!(
        page.raw("POST /v1/page", PLAY, &[known, json], &body).0,
        200
    );
    for (start, origin, headers, status, why) in [
        ("OPTIONS /v1/native", PLAY, &asks[..], 404, "another path"),
        (
            "POST /v1/native",
            PLAY,
            &[known, json],
            404,
            "another listener's",
        ),
        ("POST /v1/page", SITE, &[known, json], 403, "the website"),
        ("OPTIONS /v1/page", "null", &asks, 403, "no origin"),
        (
            "POST /v1/page",
            PLAY,
            &[known, json, ("Origin", PLAY)],
            403,
            "twice",
        ),
        (
            "POST /v1/page",
            PLAY,
            &[known, json, ("Cookie", "a=b")],
            403,
            "a cookie",
        ),
        ("GET /v1/page", PLAY, &[known], 405, "another method"),
        ("POST /v1/page", PLAY, &[json], 426, "no protocol"),
    ] {
        let answered = page.raw(start, origin, headers, &body);
        assert_eq!(answered.0, status, "{why}: {}", answered.1);
    }
    // The other two listeners refuse this page's browser as they do any.
    let native = f
        .http
        .raw("POST /v1/native", &[known, json, ("Origin", PLAY)], &body);
    assert!(native.0 >= 400 && !native.1.to_lowercase().contains("access-control-"));
}

/// Away to the website, back, and signed in; and after a reload still.
fn sign_in_and_reload(f: &Fixture<'_>, person: &mut Person) {
    assert!(matches!(
        f.browser.answer(&Request::PageServed {}, None),
        Ok(Response::PageServed { origin }) if origin == PLAY
    ));
    assert_eq!(f.listed(person), None);
    let sign_in = PageSignIn::begin(f.page.endpoint()).unwrap();
    let (address, away) = (sign_in.address(), sign_in.put_away());
    drop(sign_in);
    let fragment = f.consent(person, &address);
    let sign_in = PageSignIn::take_up(f.page.endpoint(), &away).unwrap();
    let (mut session, named) = sign_in.redeem(f.page, &fragment).unwrap();
    assert_eq!(named.username, "page-first");
    assert_eq!(
        session.document(),
        password::DOCUMENT,
        "opened with the key"
    );
    session.confirm_restored(f.page).unwrap();

    // Listed, with both ends, and beside the other two.
    let info = f.listed(person).expect("listed on the account page");
    let now = super::now();
    assert!(!info.current && (1..=30 * 60).contains(&(info.expires_at - now)));
    assert!(info.ends_at - info.signed_in_at == 12 * 3600 && info.signed_in_at <= now);
    assert!(session.page_session(f.page).unwrap().unwrap().current);
    assert!(person.native.page_session(f.http).unwrap().is_some());
    person.native.refresh(f.http).unwrap();

    // A reload, and a renewal that moves the first end and not the second.
    let bytes = session.put_away().unwrap();
    drop(session);
    f.sql(
        "UPDATE central_identity.sessions SET expires_at=expires_at-interval '20 minutes'
         WHERE account_id=$1 AND kind='page'",
        person.account.identity.account,
    );
    let session = Session::take_up(f.page, &bytes).unwrap();
    assert_eq!(session.document(), password::DOCUMENT);
    let renewed = session.renew(f.page).unwrap();
    let after = f.listed(person).unwrap();
    assert!(renewed >= info.expires_at && after.ends_at == info.ends_at);
    // A write from the page is read by the installed client.
    let mut session = session;
    session
        .save(f.page, br#"{"version":1,"from":"page"}"#)
        .unwrap();
    person.native.refresh(f.http).unwrap();
    assert_eq!(person.native.document(), br#"{"version":1,"from":"page"}"#);
}

/// A bearer is worth something at its own kind's listener alone, and the page's
/// never for administration, a password or the account's end.
fn each_listener_its_own(f: &Fixture<'_>) {
    let person = &f.person("page-bearers", "198.51.100.95");
    let session = f.signed_in(person);
    let status = Request::SessionStatus;
    // What the page puts away ends with its bearer; no other session gives one.
    let text = session.put_away().unwrap()[130..].to_vec();
    let text = zeroize::Zeroizing::new(String::from_utf8(text).unwrap());
    let ours = central_api::SignedToken::new(text).unwrap();
    assert_eq!(refused(person.native.put_away()), Error::Rejected);
    let (native, _) = password::sign_in(f.http, person.account.identity, password::OLD);
    assert!(f.page.exchange(&status, Some((&ours).into())).is_ok());
    assert!(f.http.exchange(&status, Some((&native).into())).is_ok());
    assert_eq!(
        refused(f.http.exchange(&status, Some((&ours).into()))),
        Error::Rejected
    );
    assert_eq!(
        refused(f.page.exchange(&status, Some((&native).into()))),
        Error::Rejected
    );
    assert_eq!(
        refused(f.page.exchange(&status, Some((&person.cookie).into()))),
        Error::Rejected,
        "nor the website's"
    );
    for request in [
        Request::GatewayToken {
            gateway: "http://127.0.0.1:28766".into(),
            purpose: GatewayPurpose::Admin,
        },
        Request::ChangePasswordStart {
            login: vec![1; 32],
            registration: vec![1; 32],
        },
        Request::DeleteAccountStart { login: vec![1; 32] },
        Request::Discover {
            username: "page-bearers".into(),
        },
        Request::Owner {
            request: OwnerRequest::EndClientSession,
        },
        Request::PageStart {
            public_key: vec![1; 32],
            challenge: vec![2; 32],
        },
        Request::PairStart,
        Request::TowerToken {},
        Request::TowerSocket {},
    ] {
        assert_eq!(
            refused(f.page.exchange(&request, Some((&ours).into()))),
            Error::Rejected,
            "{}",
            String::from_utf8(central_api::encode(&request).unwrap()).unwrap()
        );
    }
    // The page's own are the page listener's, and the half its session's alone.
    let ticket = Request::SocketTicket {
        socket: PageSocket::Push,
    };
    for request in [ticket, Request::PageHalf {}] {
        for bearer in [&native, &ours] {
            assert_eq!(
                refused(f.http.exchange(&request, Some(bearer.into()))),
                Error::Rejected
            );
        }
        assert_eq!(
            refused(f.page.exchange(&request, Some((&native).into()))),
            Error::Rejected
        );
        assert_eq!(refused(f.page.exchange(&request, None)), Error::Rejected);
        assert!(f.browser.refused(&request, Some(&person.cookie)));
        assert!(f.page.exchange(&request, Some((&ours).into())).is_ok());
    }
    // Its picture goes up as a `POST`. This fixture has no worker, so an upload
    // that passed every check of its bearer ends there, as the installed
    // client's does (`push.rs`).
    let file = b"GIF89a";
    assert_eq!(
        session.upload_picture(f.page, file).err(),
        Some(Error::Unavailable)
    );
    let posted =
        |kind, bearer: Option<Bearer<'_>>| refused(f.page.posted(PICTURE_PATH, kind, file, bearer));
    assert_eq!(posted("image/gif", None), Error::Rejected);
    assert_eq!(posted("image/gif", Some((&native).into())), Error::Rejected);
    assert_eq!(posted("text/html", Some((&ours).into())), Error::Rejected);
    session.logout(f.page).unwrap();
}

/// Every end: the page's own, the account page's, the installed client's, a newer
/// page session, and its time. After each, what the page put away opens nothing:
/// Central gives its half to nobody.
fn ends(f: &Fixture<'_>, person: &mut Person) {
    let over = |bytes: &[u8]| assert_eq!(refused(Session::take_up(f.page, bytes)), Error::Rejected);
    let session = f.signed_in(person);
    let bytes = session.put_away().unwrap();
    session.logout(f.page).unwrap();
    over(&bytes);
    assert_eq!(f.listed(person), None);
    person.native.refresh(f.http).unwrap();

    let session = f.signed_in(person);
    let bytes = session.put_away().unwrap();
    let socket = f
        .page
        .socket(
            session
                .socket_ticket(f.page, PageSocket::Push)
                .unwrap()
                .ticket
                .hex()
                .as_str(),
        )
        .opened_alone();
    assert!(matches!(
        f.asked(
            person,
            &Request::Owner {
                request: OwnerRequest::EndPageSession
            }
        ),
        Ok(Response::Done)
    ));
    over(&bytes);
    socket.told_it_is_over();
    assert_eq!(refused(session.renew(f.page)), Error::Rejected);
    person.native.refresh(f.http).unwrap();

    let older = f.signed_in(person).put_away().unwrap();
    let newer = f.signed_in(person);
    over(&older);
    assert_eq!(f.page_sessions(person), 1);
    // The installed client ends it as well.
    person.native.end_page_session(f.http).unwrap();
    over(&newer.put_away().unwrap());

    // Silent for its idle time, and never renewed past its total one.
    let later = |by: &str, ends: &str| {
        let moved = f.sql(
            &format!(
                "UPDATE central_identity.sessions SET created_at=created_at-interval '{by}',
                 proven_at=proven_at-interval '{by}',
                 absolute_expires_at=absolute_expires_at-interval '{by}',
                 expires_at=clock_timestamp()+interval '{ends}'
                 WHERE account_id=$1 AND kind='page'"
            ),
            person.account.identity.account,
        );
        assert_eq!(moved, 1);
    };
    let bytes = f.signed_in(person).put_away().unwrap();
    later("31 minutes", "-1 second");
    over(&bytes);
    let session = f.signed_in(person);
    later("11 hours 50 minutes", "1 minute");
    let renewed = session.renew(f.page).unwrap();
    assert_eq!(renewed, f.listed(person).unwrap().ends_at);
    assert!(renewed - super::now() <= 10 * 60);
    session.logout(f.page).unwrap();
}

/// A new password and the account's deletion end the page as they end the rest.
fn ends_with_the_password_and_the_account(f: &Fixture<'_>) {
    let mut person = f.person("page-leaving", "198.51.100.93");
    let bytes = f.signed_in(&person).put_away().unwrap();
    drop(Session::take_up(f.page, &bytes).unwrap());
    person
        .native
        .change_password(f.http, password::OLD.into(), password::NEW.into())
        .unwrap();
    assert_eq!(
        refused(Session::take_up(f.page, &bytes)),
        Error::Rejected,
        "a new password"
    );
    assert_eq!(f.page_sessions(&person), 0);

    let browser = Browser {
        address: f.browser.address,
        client: "198.51.100.93",
    };
    person.cookie = password::browser_sign_in(
        &browser,
        person.account.identity,
        person.account.context,
        password::NEW,
    );
    let bytes = f.signed_in(&person).put_away().unwrap();
    drop(Session::take_up(f.page, &bytes).unwrap());
    let deletion = person
        .native
        .start_deletion(f.http, password::NEW.into())
        .unwrap();
    person.native.delete_account(f.http, deletion).unwrap();
    assert_eq!(
        refused(Session::take_up(f.page, &bytes)),
        Error::Rejected,
        "a deleted account"
    );
    assert_eq!(f.page_sessions(&person), 0);
}

/// A ticket opens one socket of its kind once, and what it opened ends with the
/// session.
fn sockets(f: &Fixture<'_>, person: &Person) {
    let session = f.signed_in(person);
    let ticket = |socket| session.socket_ticket(f.page, socket).unwrap();
    let push = ticket(PageSocket::Push);
    assert_eq!(
        push.origin,
        f.http
            .endpoint()
            .native_url()
            .trim_end_matches("/v1/native")
    );
    assert!((1..=30).contains(&(push.expires_at - super::now())));
    let hex = push.ticket.hex();
    let open = f.page.socket(hex.as_str()).opened_alone();
    f.page.socket(hex.as_str()).turned_away();

    // A socket is dialled by the page or not at all. What cookies the browser has
    // for the host change nothing: not for the page, and not for anybody else.
    let unused = ticket(PageSocket::Push).ticket.hex();
    let site = format!(
        "Cookie: __Host-central={}\r\n",
        person.cookie.hex().as_str()
    );
    for (origin, extra, status) in [
        (SITE, "", 403),
        (SITE, site.as_str(), 403),
        (PLAY, "Origin: http://127.0.0.1:28795\r\n", 403),
    ] {
        let refusal =
            push::page_socket(f.page.address, SOCKET_PATH, origin, extra, unused.as_str())
                .err()
                .unwrap();
        assert_eq!(refusal.status, status);
    }
    for (first, opens) in [(unused.as_str(), true), (unused.as_str(), false)] {
        let mut socket =
            push::page_socket(f.page.address, SOCKET_PATH, PLAY, &site, first).unwrap();
        if opens {
            drop(socket.opened_alone());
        } else {
            socket.turned_away();
        }
    }
    // The installed client's socket takes no ticket, and this one no bearer.
    f.page
        .socket(ticket(PageSocket::Tower).ticket.hex().as_str())
        .turned_away();
    f.page.socket(&"0".repeat(64)).turned_away();
    f.page.socket("not a ticket").ended();

    // The Tower's: redeemed by the service, once, for a token like any other.
    let tower = ticket(PageSocket::Tower);
    assert_eq!(tower.origin, TOWER);
    assert_eq!(
        refused(tower_socket(
            f.http,
            &ticket(PageSocket::Push).ticket,
            TOWER
        )),
        Error::Rejected,
        "a push ticket"
    );
    let (token, identity) = tower_socket(f.http, &tower.ticket, TOWER).unwrap();
    assert_eq!(identity.account, person.account.identity.account);
    assert_eq!(
        refused(tower_socket(f.http, &tower.ticket, TOWER)),
        Error::Rejected,
        "twice"
    );
    assert_eq!(
        tower_identity(f.http, &token, TOWER).unwrap().account,
        identity.account
    );
    session.logout(f.page).unwrap();
    open.told_it_is_over();
    assert!(tower_identity(f.http, &token, TOWER).is_err());
}
