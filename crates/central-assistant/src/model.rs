//! What carries a call to the provider: through `central-outbound` in
//! service, a fake in development and tests.

use crate::provider::BODY_LIMIT;
use central_api::assistant::settings::ProviderKey;
use central_outbound::{Error, Limits, Timeout, agent, local_agent};
use std::time::Duration;
use zeroize::Zeroizing;

/// One call: where it goes, the key it carries, its body and how long it
/// may take in all. Not `Debug`: it holds the key and the player's words.
pub struct Call<'a> {
    /// `{base}/chat/completions` of the settings the job began under.
    pub url: &'a str,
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
/// one is set, goes in the `Authorization` header and nowhere else; without
/// one no `Authorization` is sent.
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
        let header = call
            .key
            .map(|key| Zeroizing::new(format!("Bearer {}", key.expose())));
        if let Some(header) = &header {
            request = request.header("Authorization", header.as_str());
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
        // Two calls: one with a key, one without.
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut seen = [0_u8; 2048];
                let read = stream.read(&mut seen).unwrap();
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
                    )
                    .unwrap();
                requests.push(String::from_utf8_lossy(&seen[..read]).into_owned());
            }
            requests
        });
        let key = ProviderKey::new("a-key-the-server-may-ignore".into()).unwrap();
        let call = |url: &str, key: Option<&ProviderKey>| {
            Outbound.call(&Call {
                url,
                key,
                body: b"{}",
                within: Duration::from_secs(5),
            })
        };
        let local = format!("http://127.0.0.1:{port}/v1/chat/completions");
        for key in [Some(&key), None] {
            let reply = call(&local, key).unwrap();
            assert_eq!(
                (reply.status, reply.body.as_slice()),
                (200, b"{}".as_slice())
            );
        }
        let requests = server.join().unwrap();
        for request in &requests {
            assert!(
                request.starts_with("POST /v1/chat/completions "),
                "{request}"
            );
        }
        assert!(requests[0].contains("Bearer a-key-the-server-may-ignore"));
        // Without a key, no Authorization at all.
        assert!(!requests[1].to_ascii_lowercase().contains("authorization"));
        // Plain HTTP to a public or a link-local address is refused before it is dialled.
        for url in [
            "http://8.8.8.8:1234/v1/chat/completions",
            "http://169.254.169.254/v1/chat/completions",
        ] {
            assert_eq!(
                call(url, Some(&key)).err(),
                Some(Transport::Failed),
                "{url}"
            );
        }
    }
}
