use central_api::{
    Bearer, Endpoint, Error, PROTOCOL_HEADER, PROTOCOL_VERSION, SignedToken, Token,
    wire::{Request, Response},
};
use central_client::Transport;
use central_crypto::jwt::{self, Expected, GatewayClaims, KeySet, RevocationClaims, SigningKey};
use central_identity::{IdentityService, TokenKeys};
use central_postgres::DevConfig;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub(super) mod admin;
pub(super) mod admin_client;
pub(super) mod advent;
pub(super) mod ai_runner;
pub(super) mod assistant;
pub(super) mod assistant_settings;
pub(super) mod browser;
pub(super) mod challenges;
pub(super) mod countries;
pub(super) mod deletion;
pub(super) mod deployments;
pub(super) mod donations;
pub(super) mod email;
pub(super) mod gateways;
pub(super) mod guessing;
pub(super) mod legacy;
pub(super) mod mcp;
pub(super) mod mcp_account;
pub(super) mod media;
pub(super) mod notifications;
pub(super) mod page;
pub(super) mod pairing;
pub(super) mod password;
pub(super) mod push;
pub(super) mod ranked;
pub(super) mod registration;
pub(super) mod report_tokens;
pub(super) mod reports;
pub(super) mod reset;
pub(super) mod strangers;
pub(super) mod terms;
pub(super) mod tokens;
pub(super) mod web_play;

/// The administration's suites, in order: roles and accounts, report tokens,
/// AI runner tokens, the assistant's settings.
pub(super) fn administration(
    http: &Http,
    browser: &browser::Browser,
    bridge: &Token,
    runtime: &tokio::runtime::Runtime,
    operator: &sea_orm::DatabaseConnection,
) {
    admin::run(http, browser, bridge, runtime, operator);
    admin_client::run(http, browser, bridge, runtime, operator);
    report_tokens::run(http, browser, bridge, runtime, operator);
    ai_runner::run(http, browser, bridge, runtime, operator);
    assistant_settings::run(http, browser, bridge, runtime, operator);
}

/// A game's well-formed id, which no gateway of the suite runs.
pub(crate) const GAME: [u8; 16] = [1, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 1];

pub(super) fn config(user: &str, password: &str) -> DevConfig {
    assert_eq!(
        std::env::var("CENTRAL_TEST_FIXTURE").unwrap(),
        "isolated-v1"
    );
    DevConfig::new(
        std::env::var("CENTRAL_TEST_PORT").unwrap().parse().unwrap(),
        user,
        std::env::var(password).unwrap(),
        "central_native_test",
    )
    .unwrap()
}

pub(super) struct Http {
    pub(super) endpoint: Endpoint,
    pub(super) address: SocketAddr,
    /// The service behind the listener, for what no request reaches: the revocation sender.
    pub(super) identity: Arc<IdentityService>,
    pub(super) lose_write_reply: AtomicBool,
    /// Lose the answer to the next committed `ChangePasswordFinish`.
    pub(super) lose_password_reply: AtomicBool,
    /// Lose the answer to the next committed `DeleteAccountFinish`.
    pub(super) lose_delete_reply: AtomicBool,
}

impl Transport for Http {
    fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }
    fn exchange(&self, request: &Request, bearer: Option<Bearer<'_>>) -> Result<Response, Error> {
        self.sent(request, bearer, None)
    }
    fn upload(
        &self,
        path: &'static str,
        media_type: &'static str,
        file: &[u8],
        bearer: Bearer<'_>,
    ) -> Result<Vec<u8>, Error> {
        let (status, _, body) = self.raw(
            &format!("PUT {path}"),
            &[
                (PROTOCOL_HEADER, PROTOCOL_VERSION),
                ("Content-Type", media_type),
                ("Authorization", bearer.header().as_str()),
            ],
            file,
        );
        answered(&status.to_string())?;
        Ok(body)
    }
}

/// What a status is to a client, as its transport tells it.
pub(super) fn answered(status: &str) -> Result<(), Error> {
    match status {
        "200" => Ok(()),
        "403" => Err(Error::TermsRequired),
        "409" => Err(Error::Conflict),
        "426" => Err(Error::UpdateRequired),
        "429" => Err(Error::Busy),
        "503" => Err(Error::Unavailable),
        _ => Err(Error::Rejected),
    }
}

impl Http {
    /// A request without a session as the proxy would hand it on from
    /// `hop`: the address the account listener's budgets count it by.
    pub(super) fn from(&self, hop: &str, request: &Request) -> Result<Response, Error> {
        self.sent(request, None, Some(hop))
    }

    /// A body as written, not as this build's types encode it: what a
    /// program built against another shape of the wire would send.
    pub(super) fn written(
        &self,
        body: &str,
        bearer: Option<Bearer<'_>>,
    ) -> Result<Response, Error> {
        central_api::decode(&self.posted(body.as_bytes(), bearer, None, true)?)
    }

    fn sent(
        &self,
        request: &Request,
        bearer: Option<Bearer<'_>>,
        hop: Option<&str>,
    ) -> Result<Response, Error> {
        let answer = self.posted(&central_api::encode(request)?, bearer, hop, true)?;
        if matches!(request, Request::WriteDocument { .. })
            && self.lose_write_reply.swap(false, Ordering::AcqRel)
        {
            return Err(Error::Unavailable);
        }
        if matches!(request, Request::ChangePasswordFinish { .. })
            && self.lose_password_reply.swap(false, Ordering::AcqRel)
        {
            return Err(Error::Unavailable);
        }
        if matches!(request, Request::DeleteAccountFinish { .. })
            && self.lose_delete_reply.swap(false, Ordering::AcqRel)
        {
            return Err(Error::Unavailable);
        }
        central_api::decode(&answer)
    }

    /// One request's bytes to the native route, and its answer's body once
    /// the status says there is one.
    fn posted(
        &self,
        bytes: &[u8],
        bearer: Option<Bearer<'_>>,
        hop: Option<&str>,
        mat_framing: bool,
    ) -> Result<Vec<u8>, Error> {
        pace();
        self.posted_now(bytes, bearer, hop, mat_framing)
    }

    /// A request from `hop` with a bare bearer, beside whatever else is on its way: what
    /// asks as fast as it can.
    pub(super) fn at_once(
        &self,
        request: &Request,
        bearer: &Token,
        hop: &str,
    ) -> Result<Response, Error> {
        let bytes = central_api::encode(request)?;
        central_api::decode(&self.posted_now(&bytes, Some(bearer.into()), Some(hop), true)?)
    }

    fn posted_now(
        &self,
        bytes: &[u8],
        bearer: Option<Bearer<'_>>,
        hop: Option<&str>,
        mat_framing: bool,
    ) -> Result<Vec<u8>, Error> {
        let mut stream = TcpStream::connect_timeout(&self.address, Duration::from_secs(3))
            .map_err(|_| Error::Unavailable)?;
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = Vec::new(); // sent in one piece, see `raw_at`
        write!(request, "POST /v1/native HTTP/1.1\r\nHost: {}\r\n{PROTOCOL_HEADER}: {PROTOCOL_VERSION}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", self.address, bytes.len()).unwrap();
        if let Some(token) = bearer {
            write!(request, "Authorization: {}\r\n", token.header().as_str()).unwrap();
        }
        if mat_framing {
            write!(
                request,
                "{}: 1\r\n",
                central_api::advent::framing::CAPABILITY_HEADER
            )
            .unwrap();
        }
        if let Some(hop) = hop {
            write!(request, "X-Forwarded-For: {hop}\r\n").unwrap();
        }
        request.extend_from_slice(b"\r\n");
        request.extend_from_slice(bytes);
        stream.write_all(&request).unwrap();
        let mut response = Vec::new();
        stream
            .take((central_api::MAX_WIRE_BYTES + 4096) as u64)
            .read_to_end(&mut response)
            .map_err(|_| Error::Unavailable)?;
        let split = response
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or(Error::Rejected)?;
        let head = std::str::from_utf8(&response[..split]).map_err(|_| Error::Rejected)?;
        assert!(head.to_lowercase().contains("cache-control: no-store"));
        answered(head.split_whitespace().nth(1).ok_or(Error::Rejected)?)?;
        Ok(response.split_off(split + 4))
    }
}

/// Stay below 32 starts in any second. Count the time already spent on the
/// wire and deriving keys. Leave room for the unpaced probes. The flood tests exercise the real limits.
pub(super) fn pace() {
    use std::{collections::VecDeque, sync::Mutex, time::Instant};

    static STARTS: Mutex<VecDeque<Instant>> = Mutex::new(VecDeque::new());
    let mut starts = STARTS.lock().unwrap();
    if starts.len() == 28 {
        let oldest = starts.pop_front().unwrap();
        if let Some(rest) = Duration::from_secs(1).checked_sub(oldest.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    starts.push_back(Instant::now());
}

/// The fixture's key ring, as a restart restores it from its configuration: every service
/// of one run signs with one key, made once, so that a second service on the same store (a
/// restart, another mailer) verifies what the first one signed.
pub(super) fn token_keys() -> TokenKeys {
    static SEED: std::sync::OnceLock<zeroize::Zeroizing<[u8; 32]>> = std::sync::OnceLock::new();
    let seed = SEED.get_or_init(|| SigningKey::generate_seed().unwrap());
    TokenKeys::new(SigningKey::from_seed(seed), Vec::new()).unwrap()
}

/// What a gateway reads the clock as.
pub(super) fn now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
}

impl Http {
    /// One request exactly as given, with no protocol header but what `headers` says: what
    /// an old client, or an attacker, sends. Answers the status, the head and the body.
    pub(super) fn raw(
        &self,
        start: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, String, Vec<u8>) {
        Self::raw_at(
            self.address,
            &self.address.to_string(),
            start,
            headers,
            body,
        )
    }
    pub(super) fn raw_at(
        address: std::net::SocketAddr,
        host: &str,
        start: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, String, Vec<u8>) {
        pace();
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(3)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        // In one piece: a listener that refuses on the headers closes, and a body that
        // came after that would be answered with a reset in place of the response.
        let mut request = Vec::new();
        write!(request, "{start} HTTP/1.1\r\nHost: {host}\r\n").unwrap();
        for (name, value) in headers {
            write!(request, "{name}: {value}\r\n").unwrap();
        }
        write!(request, "Content-Length: {}\r\n\r\n", body.len()).unwrap();
        request.extend_from_slice(body);
        stream.write_all(&request).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = std::str::from_utf8(&response[..split]).unwrap().to_owned();
        let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, head, response[split + 4..].to_vec())
    }

    /// The keys, fetched as a gateway fetches them.
    pub(super) fn keys(&self) -> KeySet {
        let (status, _, body) = self.raw("GET /.well-known/jwks.json", &[], b"");
        assert_eq!(status, 200);
        KeySet::from_jwks(&body).unwrap()
    }

    fn expected<'a>(&'a self, audience: &'a str) -> Expected<'a> {
        Expected {
            issuer: self.endpoint.origin(),
            audience,
            now: now(),
        }
    }

    /// A gateway token, verified as the gateway at `audience` verifies it.
    pub(super) fn gateway_claims(&self, token: &SignedToken, audience: &str) -> GatewayClaims {
        jwt::verify(token.expose(), &self.keys(), self.expected(audience))
            .expect("a token this gateway accepts")
    }

    /// The `sid`s after `after` that `bearer`'s gateway at `audience` is told of, and its last
    /// number and floor.
    pub(super) fn revoked(
        &self,
        bearer: &Token,
        audience: &str,
        after: u64,
    ) -> (Vec<String>, u64, u64) {
        let Response::GatewayRevocations { token, last, floor } = self
            .exchange(&Request::GatewayRevocations { after }, Some(bearer.into()))
            .unwrap()
        else {
            panic!("a page of revocations");
        };
        let sids = token.map_or_else(Vec::new, |token| {
            let claims: RevocationClaims =
                jwt::verify(token.expose(), &self.keys(), self.expected(audience))
                    .expect("a message this gateway accepts");
            claims.sids
        });
        (sids, last, floor)
    }
}
