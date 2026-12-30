//! Signing in from Baylee's own page (`docs/accounts/page-sign-in.md`): where its
//! requests go and what a ticket for one of its sockets opens.
use crate::picture::hex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Where the page's requests go, on the page's listener alone.
pub const PATH: &str = "/v1/page";
/// Where its profile picture's bytes go: the upload the installed client sends
/// with `PUT`, as a `POST`.
pub const PICTURE_PATH: &str = "/v1/page/picture";
/// Where it opens the push socket.
pub const SOCKET_PATH: &str = "/v1/page/ws";
/// Where it opens the ranked relay's.
pub const RANKED_SOCKET_PATH: &str = "/v1/page/ranked/socket";
/// The website's page that asks the person, without the language before it.
pub const SITE_PATH: &str = "/authorize-page";
/// The name of the one query of that address: the [`request_digest`] of what
/// stands in its fragment.
pub const DIGEST_QUERY: &str = "request";

/// What ties the fragment of a page's request to the navigation that brought it.
///
/// A fragment can be exchanged in an open tab, by whatever may set the tab's
/// address, and the document stays the same: it still names Baylee's page as
/// where it came from. A query cannot be exchanged without a new navigation,
/// which that page did not make. So the digest stands in the query, and a
/// fragment that is not its own is no request. It says nothing the website
/// could use: the three values are public halves or random.
#[must_use]
pub fn request_digest(public_key: &[u8; 32], challenge: &[u8; 32], state: &[u8; 32]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"baylee-central/page-request/v1\0");
    digest.update(public_key);
    digest.update(challenge);
    digest.update(state);
    hex(&digest.finalize())
}

/// How long a page session lives without a renewal, in minutes.
///
/// This and [`TOTAL_HOURS`] are the one place for both; the store keeps to them
/// and the website's consent page says them. `docs/accounts/page-sign-in.md` §"The page
/// session" says what longer ones would cost.
pub const IDLE_MINUTES: i32 = 30;
/// How long a page session lives at most, in hours from the password on the
/// website. The store's table refuses more than 24.
pub const TOTAL_HOURS: i32 = 12;

/// A socket a page session gets a one-use ticket for.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageSocket {
    /// Central's push socket at [`SOCKET_PATH`].
    Push,
    /// The Tower service's player socket.
    Tower,
}

impl PageSocket {
    /// The word it is stored and sent as.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Tower => "tower",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digest_is_of_all_three_values_in_their_places() {
        let of = |key, challenge, state| request_digest(&[key; 32], &[challenge; 32], &[state; 32]);
        // Computed apart from this code: SHA-256 of the domain and 96 bytes.
        assert_eq!(of(1, 2, 3), KNOWN);
        for other in [of(9, 2, 3), of(1, 9, 3), of(1, 2, 9), of(2, 1, 3)] {
            assert_ne!(other, KNOWN);
        }
    }
    const KNOWN: &str = "72bd25a07db50e5c067d8b56d995ce7847b5ac00902e22361fca0d73278318a1";
}
