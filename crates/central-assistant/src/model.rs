//! What carries a call to the provider: over HTTPS through
//! `central-outbound` in service, a fake in development and tests.

use crate::provider::BODY_LIMIT;
use central_api::assistant::settings::ProviderKey;
use central_outbound::{Error, Limits, Timeout, agent};
use std::time::Duration;
use zeroize::Zeroizing;

/// One call: where it goes, the key it carries, its body and how long it
/// may take in all. Not `Debug`: it holds the key and the player's words.
pub struct Call<'a> {
    /// `{base}/chat/completions` of the settings the job began under.
    pub url: &'a str,
    /// The key, bound to that URL's host.
    pub key: &'a ProviderKey,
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

/// The provider over HTTPS: port 443, a public address pinned at
/// resolution, no redirect, no proxy, no cookie (`central-outbound`); the
/// key in the `Authorization` header and nowhere else.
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
        let agent = agent(Limits {
            port: Some(443),
            total: call.within,
            connect: CONNECT.min(call.within),
            pin: None,
        });
        let header = Zeroizing::new(format!("Bearer {}", call.key.expose()));
        let mut response = agent
            .post(call.url)
            .header("Content-Type", "application/json")
            .header("Authorization", header.as_str())
            .send(call.body)
            .map_err(|error| transport(&error))?;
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
}
