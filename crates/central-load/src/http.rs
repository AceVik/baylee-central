//! The two listeners as their proxy hands requests on: one request a
//! connection, the canonical `Host` (`central.baylee.app` for the native
//! listener, `baylee.app` for the website's), and the client appended to
//! `X-Forwarded-For`, which the service counts its budgets by. Every player
//! is a place of its own in 198.18.0.0/15 (RFC 2544, benchmarking), so no
//! per-address budget is shared and no address is anyone's.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use central_api::{
    Bearer, Endpoint, Error, PROTOCOL_HEADER, PROTOCOL_VERSION, Token,
    wire::{Request, Response},
};
use central_client::Transport;

use crate::tally::Tally;

/// The live native listener's name, which its boundary requires as `Host`.
pub const NATIVE_HOST: &str = "central.baylee.app";
/// The website's name and origin, which the browser listener requires.
const SITE_HOST: &str = "baylee.app";
const SITE_ORIGIN: &str = "https://baylee.app";

/// What a person's browser adds to the page's own headers: no sign of a
/// program, so a registration is priced as a person's.
const PERSON: &str = "User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0\r\n\
     Accept-Language: de-DE,de;q=0.9,en;q=0.8\r\n";

/// The answers this tool reads at most: the protocol's largest body and its head.
const MOST: u64 = central_api::MAX_WIRE_BYTES as u64 + 16 * 1024;

/// A place: the address the proxy appends for one synthetic player.
#[must_use]
pub fn place(index: usize) -> String {
    let n = index + 1;
    format!("198.18.{}.{}", (n / 250) % 250, 1 + n % 250)
}

/// One answer: its status, its head and its body.
pub struct Answer {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

impl Answer {
    /// The value of the cookie `name` this answer sets, if any.
    #[must_use]
    pub fn cookie(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|line| {
            let (header, value) = line.split_once(':')?;
            if !header.eq_ignore_ascii_case("set-cookie") {
                return None;
            }
            let value = value.trim().strip_prefix(name)?.strip_prefix('=')?;
            let value = value.split(';').next()?;
            (!value.is_empty()).then(|| value.to_owned())
        })
    }
}

/// Sends `head` and `body` to `address` and reads the whole answer.
///
/// # Errors
/// `Unavailable` when the listener cannot be reached or answers nothing an
/// HTTP/1.1 answer is.
pub fn exchange(address: SocketAddr, head: &str, body: &[u8]) -> Result<Answer, Error> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|_| Error::Unavailable)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_nodelay(true);
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .map_err(|_| Error::Unavailable)?;
    let mut response = Vec::new();
    stream
        .take(MOST)
        .read_to_end(&mut response)
        .map_err(|_| Error::Unavailable)?;
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(Error::Unavailable)?;
    let head = String::from_utf8_lossy(&response[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Unavailable)?;
    Ok(Answer {
        status,
        head,
        body: response.split_off(split + 4),
    })
}

/// The protocol's errors for a status, as the SDK's transports read them.
fn refusal(status: u16) -> Error {
    match status {
        403 => Error::TermsRequired,
        409 => Error::Conflict,
        426 => Error::UpdateRequired,
        429 => Error::Busy,
        503 => Error::Unavailable,
        _ => Error::Rejected,
    }
}

/// The native listener (`POST /v1/native`) as one player's client reaches it.
pub struct Native<'a> {
    address: SocketAddr,
    place: String,
    endpoint: Endpoint,
    tally: &'a Tally,
    /// The last session bearer sent, for the push socket: the SDK keeps its
    /// token to itself and hands it only to the transport, as the client's does.
    seen: Mutex<Option<Zeroizing<String>>>,
}

impl<'a> Native<'a> {
    #[must_use]
    pub fn new(address: SocketAddr, place: String, tally: &'a Tally) -> Self {
        Self {
            address,
            place,
            endpoint: Endpoint::live(),
            tally,
            seen: Mutex::new(None),
        }
    }

    /// The `Authorization` value of the last session request.
    #[must_use]
    pub fn bearer(&self) -> Option<Zeroizing<String>> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `GET path` as a gateway or a visitor sends it: the key set, the health checks.
    pub fn get(&self, path: &str) -> Result<Answer, Error> {
        let head = format!(
            "GET {path} HTTP/1.1\r\nHost: {NATIVE_HOST}\r\nX-Forwarded-For: {}\r\nAccept: */*\r\n\r\n",
            self.place
        );
        let started = Instant::now();
        let answer = exchange(self.address, &head, b"");
        self.tally.timed("get", started, answer.as_ref().err());
        answer
    }
}

impl Transport for Native<'_> {
    fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    fn exchange(&self, request: &Request, bearer: Option<Bearer<'_>>) -> Result<Response, Error> {
        let body = central_api::encode(request)?;
        let mut head = format!(
            "POST /v1/native HTTP/1.1\r\nHost: {NATIVE_HOST}\r\n{PROTOCOL_HEADER}: {PROTOCOL_VERSION}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n{}: 1\r\nX-Forwarded-For: {}\r\n",
            body.len(),
            central_api::advent::framing::CAPABILITY_HEADER,
            self.place,
        );
        if let Some(bearer) = bearer {
            let header = bearer.header();
            head.push_str("Authorization: ");
            head.push_str(header.as_str());
            head.push_str("\r\n");
            if matches!(bearer, Bearer::Signed(_)) {
                *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(header);
            }
        }
        head.push_str("\r\n");
        let name = crate::tally::name(request);
        if bearer.is_none() || crate::tally::public(request) {
            crate::tally::pace();
        }
        let started = Instant::now();
        let outcome = exchange(self.address, &head, &body).and_then(|answer| {
            if answer.status == 200 {
                central_api::decode(&answer.body)
            } else {
                Err(refusal(answer.status))
            }
        });
        self.tally.timed(&name, started, outcome.as_ref().err());
        outcome
    }
}

/// The website's listener (`POST /api/v1`) as the pages' `fetch` reaches
/// it through Caddy: the session in the `__Host-central` cookie.
pub struct Browser<'a> {
    address: SocketAddr,
    place: String,
    tally: &'a Tally,
}

/// A browser answer and the session cookie it set, if it set one.
pub struct Reply {
    pub response: Response,
    pub session: Option<Token>,
}

impl<'a> Browser<'a> {
    #[must_use]
    pub fn new(address: SocketAddr, place: String, tally: &'a Tally) -> Self {
        Self {
            address,
            place,
            tally,
        }
    }

    /// One request of the page, with the session cookie when there is one.
    ///
    /// # Errors
    /// The protocol's refusals, or `Unavailable`.
    pub fn call(&self, request: &Request, cookie: Option<&Token>) -> Result<Reply, Error> {
        let body = central_api::encode(request)?;
        let mut head = format!(
            "POST /api/v1 HTTP/1.1\r\nHost: {SITE_HOST}\r\nOrigin: {SITE_ORIGIN}\r\nSec-Fetch-Site: same-origin\r\n\
             Content-Type: application/json\r\nX-Baylee-Central: 1\r\nX-Forwarded-For: {}\r\nContent-Length: {}\r\n{PERSON}",
            self.place,
            body.len()
        );
        if let Some(token) = cookie {
            head.push_str("Cookie: theme=dark; __Host-central=");
            head.push_str(token.hex().as_str());
            head.push_str("\r\n");
        }
        head.push_str("\r\n");
        let name = crate::tally::name(request);
        if cookie.is_none() || crate::tally::public(request) {
            crate::tally::pace();
        }
        let started = Instant::now();
        let outcome = exchange(self.address, &head, &body).and_then(|answer| {
            if answer.status != 200 {
                return Err(refusal(answer.status));
            }
            let session = answer
                .cookie("__Host-central")
                .and_then(|hex| Token::from_hex(&hex).ok());
            Ok(Reply {
                response: central_api::decode(&answer.body)?,
                session,
            })
        });
        self.tally
            .timed(&format!("web:{name}"), started, outcome.as_ref().err());
        outcome
    }

    /// [`Self::call`] for its answer alone.
    ///
    /// # Errors
    /// As [`Self::call`].
    pub fn answer(&self, request: &Request, cookie: Option<&Token>) -> Result<Response, Error> {
        self.call(request, cookie).map(|reply| reply.response)
    }
}
