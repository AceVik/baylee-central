//! Fixed authenticated seat operations forwarded through Central. The
//! selected host never receives a player's network address or Central session.
use super::{Fence, Id, SetupBytes};
use crate::Error;
use crate::private_bytes::PrivateBytes;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use zeroize::Zeroizing;

/// Maximum response body necessary for one seat admission, grant or acknowledgement.
pub type HttpBytes = PrivateBytes<4096>;

/// Opaque scoped credential. Its contents are never formatted.
#[derive(Clone, Eq, PartialEq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Import a bounded printable credential.
    ///
    /// # Errors
    /// Rejects empty, oversized, non-ASCII or whitespace-bearing material.
    pub fn new(value: String) -> Result<Self, Error> {
        let text = Zeroizing::new(value);
        if text.is_empty()
            || text.len() > crate::SignedToken::MAX_BYTES
            || !text.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Error::Rejected);
        }
        Ok(Self(text))
    }
    /// Present only to the intended fixed relay operation.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Validate the canonical spelling of gateway, seat and one-use socket capabilities.
    #[must_use]
    pub fn is_capability(&self) -> bool {
        self.0.len() == 64 && self.0.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}
impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.expose())
    }
}
impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// Only these operations exist at the game relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Call {
    /// Ask Central to mint and present a pseudonymous proof to its assigned host.
    Admit {},
    /// Submit one player's projected, frozen playable deck.
    Play {
        #[doc = "Scoped host session."]
        bearer: Secret,
        #[doc = "Encoded normalized deck, bounded on ingestion."]
        deck: SetupBytes,
    },
    /// Reclaim this participant's already-bound game seat.
    Reclaim {
        #[doc = "Scoped host session."]
        bearer: Secret,
        #[doc = "Current engine game."]
        game: Id,
    },
    /// Exchange a host seat credential for a one-use socket admission at Central.
    SocketTicket {
        #[doc = "Current engine game."]
        game: Id,
        #[doc = "Host's seat capability."]
        seat_token: Secret,
    },
    /// Ask an enrolled model runner for a transferable one-use admission to
    /// its own already-approved, bound seat. The worker receives no session.
    ModelHandoff {
        #[doc = "Current engine game."]
        game: Id,
        #[doc = "Opaque Central seat handle obtained on the runner's own session."]
        seat_token: Secret,
    },
}

impl Call {
    pub(super) fn valid(&self) -> bool {
        match self {
            Self::Admit {} => true,
            Self::Play { bearer, .. } => bearer.is_capability(),
            Self::Reclaim { bearer, game } => {
                bearer.is_capability() && super::validation::uuid(game)
            }
            Self::SocketTicket { seat_token, game } | Self::ModelHandoff { seat_token, game } => {
                seat_token.is_capability() && super::validation::uuid(game)
            }
        }
    }
}

/// Successful response or generic fixed-path HTTP refusal from the scoped relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    /// Bounded host-local seat exchange. Only successful grant bodies may pass.
    Http {
        #[doc = "HTTP status."]
        status: u16,
        #[doc = "Private bounded response."]
        body: Option<HttpBytes>,
    },
    /// One-use socket ticket issued by Central, never the host capability.
    Socket {
        #[doc = "Short-lived Central-only ticket."]
        ticket: Secret,
    },
    /// The scoped handoff of a model runner's single seat.
    ModelHandoff {
        #[doc = "One socket admission and the assignment it belongs to."]
        handoff: ModelHandoff,
    },
}

/// One model worker's assignment at the runner's configured Central.
/// Present only the ticket as the first binary frame on `/v1/ranked/socket`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelHandoff {
    /// Match and primary generation authorized by Central.
    pub fence: Fence,
    /// The bound engine game.
    pub game: Id,
    /// This AI's zero-based Ranked seat.
    pub seat: u8,
    /// Single-use Central socket ticket, valid at most 15 seconds.
    pub ticket: Secret,
}
