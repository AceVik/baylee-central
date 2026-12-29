//! Signing in from Baylee's own page (`docs/page-sign-in.md`): where its
//! requests go and what a ticket for one of its sockets opens.
use serde::{Deserialize, Serialize};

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

/// How long a page session lives without a renewal, in minutes.
///
/// This and [`TOTAL_HOURS`] are the one place for both; the store keeps to them
/// and the website's consent page says them. `docs/page-sign-in.md` §"The page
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
