//! What carries a call to the provider: through `central-outbound` in
//! service, a fake in development and tests.

use crate::provider::BODY_LIMIT;
use central_api::assistant::settings::ProviderKey;
use central_outbound::{Error, Limits, Timeout, agent, local_agent};
use std::time::Duration;
use zeroize::Zeroizing;

/// The dialect a provider speaks, which decides the headers a call carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// Chat completions: the key as `Authorization: Bearer`.
    Chat,
    /// Anthropic's Messages API: the key as `x-api-key`, and the API's version
    /// as `anthropic-version`.
    Messages,
}

/// The version of Anthropic's Messages API that Central speaks (it refuses
/// sampling parameters, which Central never sends).
pub const ANTHROPIC_VERSION: &str = "2026-10-21";

/// One call: where it goes, in which dialect, the key it carries, its body
/// and how long it may take in all. Not `Debug`: it holds the key and the
/// player's words.
pub struct Call<'a> {
    /// `{base}/chat/completions`, or `{base}/messages` for the Messages API,
    /// of the settings the job began under.
    pub url: &'a str,
    /// The provider's dialect.
    pub dialect: Dialect,
    /// The key, bound to that URL's host; none where none is set.
    pub key: Option<&'a ProviderKey>,
    /// The request's JSON.
    pub body: &'a [u8],
    /// The tier's time.
    pub within: Duration,
}

/// What the provider answered: its status, and its body if that is 200.
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// At most [`BODY_LIMIT`] bytes; empty for any other status.
    pub body: Vec<u8>,
}

/// Why a call has no reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// The tier's time ran out.
    Timeout,
    /// The provider could not be reached: no name, a refused address, no
    /// connection, a broken answer or one larger than Central reads.
    Failed,
}

/// What carries a call.
pub trait Model: Send + Sync + 'static {
    /// Send `call` and wait for the provider's answer.
    ///
    /// # Errors
    /// [`Transport`] when there is no answer to read.
    fn call(&self, call: &Call<'_>) -> Result<Reply, Transport>;
}

/// The provider through `central-outbound`: an `https://` base URL at a
/// public address only, an `http://` one (a model server on Central's own
/// machine or a network it reaches privately, `BaseUrl::parse`) at such an
/// address only, never link-local; each pinned at resolution, on the port
/// the URL names, with no redirect, no proxy and no cookie. The key, where
/// one is set, goes in the one header its [`Dialect`] names and nowhere
/// else; without one no such header is sent.
pub struct Outbound;

/// The longest a connection to the provider may take to open.
const CONNECT: Duration = Duration::from_secs(3);

/// A provider that cannot be found or connected to in time is down, which
/// rests the offer; one that is slow to answer is only slow.
fn transport(error: &Error) -> Transport {
    match error {
        Error::Timeout(Timeout::Resolve | Timeout::Connect) => Transport::Failed,
        Error::Timeout(_) => Transport::Timeout,
        _ => Transport::Failed,
    }
}

impl Model for Outbound {
    fn call(&self, call: &Call<'_>) -> Result<Reply, Transport> {
        let limits = Limits {
            port: None,
            total: call.within,
            connect: CONNECT.min(call.within),
            pin: None,
        };
        let agent = if call.url.starts_with("http://") {
            local_agent(limits)
        } else {
            agent(limits)
        };
        let mut request = agent
            .post(call.url)
            .header("Content-Type", "application/json");
        let (name, value) = match call.dialect {
            Dialect::Chat => (
                "Authorization",
                call.key
                    .map(|key| Zeroizing::new(format!("Bearer {}", key.expose()))),
            ),
            Dialect::Messages => {
                request = request.header("anthropic-version", ANTHROPIC_VERSION);
                (
                    "x-api-key",
                    call.key.map(|key| Zeroizing::new(key.expose().to_owned())),
                )
            }
        };
        if let Some(value) = &value {
            request = request.header(name, value.as_str());
        }
        let mut response = request.send(call.body).map_err(|error| transport(&error))?;
        let status = response.status().as_u16();
        if status != 200 {
            return Ok(Reply {
                status,
                body: Vec::new(),
            });
        }
        let body = response
            .body_mut()
            .with_config()
            .limit(BODY_LIMIT)
            .read_to_vec()
            .map_err(|error| transport(&error))?;
        Ok(Reply { status, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_out_of_reach_fails_and_a_slow_one_times_out() {
        for timeout in [Timeout::Resolve, Timeout::Connect] {
            assert_eq!(transport(&Error::Timeout(timeout)), Transport::Failed);
        }
        for timeout in [Timeout::Global, Timeout::RecvResponse, Timeout::RecvBody] {
            assert_eq!(transport(&Error::Timeout(timeout)), Transport::Timeout);
        }
        assert_eq!(transport(&Error::HostNotFound), Transport::Failed);
        assert_eq!(transport(&Error::BodyExceedsLimit(1)), Transport::Failed);
    }

    #[test]
    fn a_model_server_on_this_machine_is_called_over_plain_http_and_nothing_public_is() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // Four calls: chat completions with a key and without, then the
        // Messages API with a key and without.
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for _ in 0..4 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut seen = [0_u8; 2048];
                let read = stream.read(&mut seen).unwrap();
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
                    )
                    .unwrap();
                let request = String::from_utf8_lossy(&seen[..read]).to_ascii_lowercase();
                requests.push(request);
            }
            requests
        });
        let key = ProviderKey::new("a-key-the-server-may-ignore".into()).unwrap();
        let call = |url: &str, dialect: Dialect, key: Option<&ProviderKey>| {
            Outbound.call(&Call {
                url,
                dialect,
                key,
                body: b"{}",
                within: Duration::from_secs(5),
            })
        };
        let chat = format!("http://127.0.0.1:{port}/v1/chat/completions");
        let messages = format!("http://127.0.0.1:{port}/v1/messages");
        for (url, dialect) in [(&chat, Dialect::Chat), (&messages, Dialect::Messages)] {
            for key in [Some(&key), None] {
                let reply = call(url, dialect, key).unwrap();
                assert_eq!(
                    (reply.status, reply.body.as_slice()),
                    (200, b"{}".as_slice())
                );
            }
        }
        let requests = server.join().unwrap();
        for request in &requests[..2] {
            assert!(
                request.starts_with("post /v1/chat/completions "),
                "{request}"
            );
            assert!(!request.contains("x-api-key"), "{request}");
            assert!(!request.contains("anthropic-version"), "{request}");
        }
        assert!(requests[0].contains("authorization: bearer a-key-the-server-may-ignore\r\n"));
        // Without a key, no Authorization at all.
        assert!(!requests[1].contains("authorization"));
        for request in &requests[2..] {
            assert!(request.starts_with("post /v1/messages "), "{request}");
            assert!(
                request.contains("anthropic-version: 2026-10-21\r\n"),
                "{request}"
            );
            assert!(!request.contains("authorization"), "{request}");
        }
        // The Messages API takes the key bare, in its own header.
        assert!(requests[2].contains("x-api-key: a-key-the-server-may-ignore\r\n"));
        assert!(!requests[3].contains("x-api-key"));
        // Plain HTTP to a public or a link-local address is refused before it is dialled.
        for url in [
            "http://8.8.8.8:1234/v1/chat/completions",
            "http://169.254.169.254/v1/chat/completions",
        ] {
            assert_eq!(
                call(url, Dialect::Chat, Some(&key)).err(),
                Some(Transport::Failed),
                "{url}"
            );
        }
    }
}
