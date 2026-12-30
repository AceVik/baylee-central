//! What an account does with its own sessions and gateways on the website
//! (`docs/accounts/browser.md` §"The account area", `docs/gateways/gateway-registry.md`
//! §"Gateway tokens"): on the browser listener only, with the cookie's
//! session and Central's terms accepted. Minting a token is a change that
//! hands out a credential, so it needs a password sign-in less than 30
//! minutes old, as an administrator's change does.
//!
//! A gateway token is the credential a self-hosted gateway pastes into its
//! admin console: one [`Token`], shown once, stored as its SHA-256 digest,
//! scoped ([`GatewayScopes`]), named, expiring and revocable. It
//! authenticates exactly as its gateway, for what its scopes allow, and only
//! while the gateway is approved.
pub use crate::device::{DeviceInfo, DevicePlatform};
use crate::gateway::{GatewayMetadata, GatewayState};
use crate::{Error, Token};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Live (neither revoked nor expired) tokens one gateway may hold at once.
pub const TOKENS_PER_GATEWAY: usize = 8;
/// The longest a token lives, in days; the database holds it to 366 too.
pub const MAX_TOKEN_DAYS: u16 = 366;
/// The longest token name, in bytes.
pub const MAX_TOKEN_NAME: usize = 64;
/// What a token's text form starts with, so a person (and a secret scanner)
/// can tell it from any other secret: `bgt_` and 64 lowercase hex digits.
pub const TOKEN_PREFIX: &str = "bgt_";

/// What a gateway token lets its gateway do. At least one is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayScopes {
    /// Sign players in through Central: read its revocations, name its invalidate path and
    /// publish its terms.
    pub sso: bool,
    /// Beat for the public gateway directory: its name, version, website and
    /// whether it is online.
    pub listing: bool,
    /// Host assigned ranked games and attest their results after administrator verification.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranked: bool,
}

impl GatewayScopes {
    /// The scopes, unless none is set.
    ///
    /// # Errors
    /// `Rejected` for a token that would allow nothing.
    pub const fn validate(self) -> Result<Self, Error> {
        if self.sso || self.listing || self.ranked {
            Ok(self)
        } else {
            Err(Error::Rejected)
        }
    }
}

/// Check a token's name: 1 to [`MAX_TOKEN_NAME`] bytes of text of
/// [`crate::gateway::shown_char`]s without surrounding space. It is the
/// owner's own label, shown to them and to administrators as text, never as
/// markup.
///
/// # Errors
/// `Rejected` for an empty, overlong or padded name, or one with a control
/// or invisible formatting character.
pub fn token_name(name: &str) -> Result<&str, Error> {
    if name.is_empty()
        || name.len() > MAX_TOKEN_NAME
        || name.trim() != name
        || !name.chars().all(crate::gateway::shown_char)
    {
        return Err(Error::Rejected);
    }
    Ok(name)
}

/// A token's text form, as the website shows it and a gateway's console
/// takes it: [`TOKEN_PREFIX`] and the token's 64 hex digits, in a zeroizing
/// buffer. Never log it.
#[must_use]
pub fn token_text(token: &Token) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(TOKEN_PREFIX.len() + 64));
    out.push_str(TOKEN_PREFIX);
    out.push_str(&token.hex());
    out
}

/// Read a token's text form, exactly as [`token_text`] writes it; surrounding
/// whitespace from a paste is the one allowance.
///
/// # Errors
/// `Rejected` for anything else: another prefix, case, length or character.
pub fn parse_token_text(text: &str) -> Result<Token, Error> {
    Token::from_hex(
        text.trim()
            .strip_prefix(TOKEN_PREFIX)
            .ok_or(Error::Rejected)?,
    )
}

/// Which listener a session belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    /// The client's sign-in, on the native API.
    Native,
    /// The website's sign-in, the `__Host-central` cookie.
    Browser,
}

/// One live session of the account, which has at most one of each kind. It does not say
/// which device it is on; the devices that may sign in with a key of their own are a list
/// of their own ([`OwnerRequest::Devices`]).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionInfo {
    /// The listener it belongs to.
    pub kind: SessionKind,
    /// It is the session that asked.
    pub current: bool,
    /// Its sign-in, in Unix seconds: when the password was proven, or when a device's key
    /// made it. Renewal never moves it.
    pub signed_in_at: i64,
    /// When it ends unless renewed, in Unix seconds.
    pub expires_at: i64,
    /// The gateways it holds a token for (the streams of its `sid`s), at most [`TOKENS_PER_GATEWAY`] times four, sorted.
    pub gateways: Vec<String>,
}

/// The account's page session (`docs/accounts/page-sign-in.md`): the whole game in a
/// browser, at Baylee's own page. At most one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageSessionInfo {
    /// It is the session that asked.
    pub current: bool,
    /// The password sign-in on the website it came of, in Unix seconds.
    pub signed_in_at: i64,
    /// When it ends unless renewed, in Unix seconds.
    pub expires_at: i64,
    /// When it ends in any case, in Unix seconds.
    pub ends_at: i64,
}

/// One play session of the account (`docs/accounts/pairing.md` §"Signing in at a
/// gateway from the browser"): a browser signed in at one gateway. Never its
/// `sid`, which stays between Central and that gateway.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaySession {
    /// What [`OwnerRequest::EndPlaySession`] names it by.
    pub id: [u8; 16],
    /// The gateway's origin, as the browser was sent there.
    pub origin: String,
    /// The gateway's public name, its own untrusted text.
    pub name: String,
    /// Whether it is the official gateway.
    pub official: bool,
    /// When it began, in Unix seconds.
    pub started_at: i64,
    /// When it ends unless the gateway renews it, in Unix seconds.
    pub expires_at: i64,
    /// When it ends in any case, in Unix seconds.
    pub ends_at: i64,
}

/// One token of a gateway, as its owner and administrators see it: never the
/// token itself, which only its creation answer carries.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenInfo {
    /// The token's id.
    pub id: [u8; 16],
    /// Its owner's label.
    pub name: String,
    /// What it allows.
    pub scopes: GatewayScopes,
    /// When it was made, in Unix seconds.
    pub created_at: i64,
    /// When it stops working, in Unix seconds.
    pub expires_at: i64,
    /// When it was revoked, if it was.
    pub revoked_at: Option<i64>,
    /// When its gateway last used it (a heartbeat, a sign-in or a status
    /// check), to the minute, if ever.
    pub last_used_at: Option<i64>,
}

/// A gateway the account owns.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MyGateway {
    /// The gateway's id.
    pub id: [u8; 16],
    /// Its origin.
    pub origin: String,
    /// Its public metadata, as registered or last sent by its heartbeat.
    pub metadata: GatewayMetadata,
    /// Whether an administrator approved it.
    pub state: GatewayState,
    /// Whether an administrator verified it for ranked hosting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranked_verified: bool,
    /// A heartbeat arrived in the last 90 seconds.
    pub online: bool,
    /// Live activity counts last reported by the gateway within 90 seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<crate::gateway::GatewayActivity>,
    /// Its last heartbeat, in Unix seconds, if any.
    pub last_seen: Option<i64>,
    /// When it was registered, in Unix seconds.
    pub created_at: i64,
    /// Its tokens, newest first: live ones, and those revoked or expired in
    /// the last 30 days.
    pub tokens: Vec<TokenInfo>,
}

/// An account's request about its own sessions and gateways, tagged by
/// `action`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum OwnerRequest {
    /// The account's live sessions. Answered with [`OwnerAnswer::Sessions`].
    Sessions,
    /// End the account's client session (and with it its tickets and its
    /// sign-ins at gateways). The website's own session ends with `Logout`.
    /// `Done` also when there is none.
    EndClientSession,
    /// The browsers signed in at gateways for this account. Answered with
    /// [`OwnerAnswer::PlaySessions`]. A request of its own, so that a page and
    /// a Central of two releases still agree on [`OwnerRequest::Sessions`].
    PlaySessions,
    /// End one of them; its gateway learns it as every other end. `Done` also
    /// when it had ended.
    EndPlaySession {
        /// [`PlaySession::id`].
        session: [u8; 16],
    },
    /// End the account's website session, asked by its game client: the
    /// other way round of [`OwnerRequest::EndClientSession`]. `Done` also
    /// when there is none. The website's own session ends with `Logout`.
    EndBrowserSession,
    /// The account's page session, if there is one. Answered with
    /// [`OwnerAnswer::PageSession`]. A request of its own, because a client
    /// built before there was one could not read its kind in
    /// [`OwnerAnswer::Sessions`].
    PageSession,
    /// End it, asked by the website or the installed client. `Done` also when
    /// there is none. The page ends its own with `Logout`.
    EndPageSession,
    /// The devices that may sign in to the account with a key of their own
    /// (`docs/accounts/device-sign-in.md`). Answered with
    /// [`OwnerAnswer::Devices`].
    Devices {},
    /// Remove one of them: it signs in no more, and the session it made ends. `Done` also
    /// when it is not there.
    RemoveDevice {
        /// [`DeviceInfo::id`].
        device: [u8; 16],
    },
    /// Remove them all. `Done` also when there is none.
    RemoveDevices {},
    /// Whether the account's public page is shown. Answered with
    /// [`OwnerAnswer::PublicPage`]. A client that only has the switch asks
    /// this and never the details beside it, which are private.
    PublicPage,
    /// Show the public page, or not; the account's other details stay.
    ShowPublicPage {
        /// Whether it is shown.
        shown: bool,
    },
    /// The gateways the account owns, with their tokens. Answered with
    /// [`OwnerAnswer::Gateways`].
    Gateways,
    /// Register a gateway at `origin` under `name`, awaiting an
    /// administrator's approval; it authenticates by tokens alone. Answered
    /// with [`OwnerAnswer::GatewayAdded`]. An origin already registered is a
    /// `Conflict`; an account owns at most eight gateways.
    AddGateway {
        /// Its canonical https origin.
        origin: String,
        /// Its public name until its first heartbeat sends one.
        name: String,
    },
    /// Update the public display name of an owned non-official gateway.
    UpdateGateway {
        /// The gateway's id.
        gateway: [u8; 16],
        /// Its updated public name (1..=80 `shown_char`s, trimmed).
        name: String,
    },
    /// Soft-delete an owned non-official gateway, revoking its tokens and
    /// active sessions at it while preserving audit history. Requires a
    /// password sign-in less than 30 minutes old.
    DeleteGateway {
        /// The gateway's id.
        gateway: [u8; 16],
    },
    /// Mint a token for an owned gateway: a change, so it needs a password
    /// sign-in less than 30 minutes old. Answered with
    /// [`OwnerAnswer::TokenCreated`], the only answer that carries a token.
    CreateToken {
        /// The gateway's id.
        gateway: [u8; 16],
        /// The owner's label for it ([`token_name`]).
        name: String,
        /// What it allows.
        scopes: GatewayScopes,
        /// How many days it lives, 1 to [`MAX_TOKEN_DAYS`].
        days: u16,
    },
    /// Revoke a token of an owned gateway at once. `Done` again for one
    /// revoked already.
    RevokeToken {
        /// The token's id.
        token: [u8; 16],
    },
}

impl OwnerRequest {
    /// Whether the request hands out a credential and so needs a recent
    /// password sign-in. Every action is named, so a new one does not compile
    /// until it is decided here.
    #[must_use]
    pub const fn mints(&self) -> bool {
        match self {
            Self::CreateToken { .. } => true,
            Self::Sessions
            | Self::EndClientSession
            | Self::PlaySessions
            | Self::EndPlaySession { .. }
            | Self::EndBrowserSession
            | Self::PageSession
            | Self::EndPageSession
            | Self::Devices {}
            | Self::RemoveDevice { .. }
            | Self::RemoveDevices {}
            | Self::PublicPage
            | Self::ShowPublicPage { .. }
            | Self::Gateways
            | Self::AddGateway { .. }
            | Self::UpdateGateway { .. }
            | Self::DeleteGateway { .. }
            | Self::RevokeToken { .. } => false,
        }
    }

    /// Whether the game client's session may ask it too: the account's
    /// sessions and its public page. Gateways and their tokens are the
    /// website's. Every action is named, so a new one does not compile until
    /// it is decided here.
    #[must_use]
    pub const fn from_a_client(&self) -> bool {
        match self {
            Self::Sessions
            | Self::PlaySessions
            | Self::EndPlaySession { .. }
            | Self::EndBrowserSession
            | Self::PageSession
            | Self::EndPageSession
            | Self::Devices {}
            | Self::RemoveDevice { .. }
            | Self::RemoveDevices {}
            | Self::PublicPage
            | Self::ShowPublicPage { .. } => true,
            Self::EndClientSession
            | Self::Gateways
            | Self::AddGateway { .. }
            | Self::UpdateGateway { .. }
            | Self::DeleteGateway { .. }
            | Self::CreateToken { .. }
            | Self::RevokeToken { .. } => false,
        }
    }

    /// Whether a page session may ask it: what the installed client may, but
    /// not the end of its own session, which is `Logout`. Every action is
    /// named, so a new one does not compile until it is decided here.
    #[must_use]
    pub const fn from_the_page(&self) -> bool {
        match self {
            Self::Sessions
            | Self::PlaySessions
            | Self::EndPlaySession { .. }
            | Self::EndBrowserSession
            | Self::PageSession
            | Self::PublicPage
            | Self::ShowPublicPage { .. } => true,
            // The devices are the installed client's and the website's.
            Self::EndPageSession
            | Self::Devices {}
            | Self::RemoveDevice { .. }
            | Self::RemoveDevices {}
            | Self::EndClientSession
            | Self::Gateways
            | Self::AddGateway { .. }
            | Self::UpdateGateway { .. }
            | Self::DeleteGateway { .. }
            | Self::CreateToken { .. }
            | Self::RevokeToken { .. } => false,
        }
    }

    /// Whether the request needs a password sign-in less than 30 minutes old.
    #[must_use]
    pub const fn requires_fresh_proof(&self) -> bool {
        matches!(self, Self::CreateToken { .. } | Self::DeleteGateway { .. })
    }
}

/// The answer to an [`OwnerRequest`] that reads or creates; the others
/// answer `Done`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
pub enum OwnerAnswer {
    /// The account's live sessions, the asking one first.
    Sessions {
        /// At most one of each kind.
        sessions: Vec<SessionInfo>,
    },
    /// The account's live play sessions, newest first.
    PlaySessions {
        /// At most one for each gateway.
        sessions: Vec<PlaySession>,
    },
    /// The account's page session.
    PageSession {
        /// None when nobody is signed in from the page.
        session: Option<PageSessionInfo>,
    },
    /// The devices that may sign in with a key of their own, the newest first.
    Devices {
        /// At most [`crate::device::PER_ACCOUNT`].
        devices: Vec<DeviceInfo>,
    },
    /// Whether the account's public page is shown.
    PublicPage {
        /// As it is now.
        shown: bool,
    },
    /// The account's gateways, newest first.
    Gateways {
        /// At most eight.
        gateways: Vec<MyGateway>,
    },
    /// A gateway registered, awaiting approval.
    GatewayAdded {
        /// Its id.
        gateway: [u8; 16],
    },
    /// A token, shown to its owner once; Central keeps its digest.
    TokenCreated {
        /// The token's id.
        id: [u8; 16],
        /// The token: [`token_text`] is the form to show.
        token: Token,
        /// When it stops working, in Unix seconds.
        expires_at: i64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroizing;

    #[test]
    fn a_token_reads_back_from_its_text_and_from_nothing_else() {
        let token = Token::generate().unwrap();
        let text = token_text(&token);
        assert_eq!(text.len(), 68);
        assert!(text.starts_with("bgt_"));
        assert_eq!(parse_token_text(&text).unwrap().digest(), token.digest());
        assert_eq!(
            parse_token_text(&format!("  {}\n", text.as_str()))
                .unwrap()
                .digest(),
            token.digest(),
            "a paste's surrounding whitespace"
        );
        let hex = token.hex();
        for bad in [
            hex.to_string(),
            format!("BGT_{}", hex.as_str()),
            format!("bgt-{}", hex.as_str()),
            format!("bgt_{}", hex.to_uppercase()),
            format!("bgt_{}", &hex[1..]),
            format!("bgt_{}0", hex.as_str()),
            format!("bgt_ {}", hex.as_str()),
            format!("Bearer {}", hex.as_str()),
            String::new(),
        ] {
            assert!(parse_token_text(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_text_form_matches_the_websites_vector() {
        // the vector the removed React build's own test (12.11.2026) held the website to
        let token = Token::from_secret_bytes(Zeroizing::new([0xab; 32]));
        assert_eq!(
            token_text(&token).as_str(),
            format!("bgt_{}", "ab".repeat(32))
        );
    }

    #[test]
    fn a_name_is_a_short_plain_label() {
        for good in [
            "Production",
            "Mein Server – Haupt",
            &"x".repeat(MAX_TOKEN_NAME),
        ] {
            assert_eq!(token_name(good), Ok(good));
        }
        for bad in [
            "",
            " padded",
            "padded ",
            "line\nbreak",
            "nul\0",
            &"x".repeat(MAX_TOKEN_NAME + 1),
        ] {
            assert_eq!(token_name(bad), Err(Error::Rejected), "{bad:?}");
        }
    }

    #[test]
    fn a_token_allows_something() {
        assert!(
            GatewayScopes {
                sso: false,
                listing: false,
                ranked: false,
            }
            .validate()
            .is_err()
        );
        for (sso, listing, ranked) in [
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (false, false, true),
        ] {
            assert!(
                GatewayScopes {
                    sso,
                    listing,
                    ranked
                }
                .validate()
                .is_ok()
            );
        }
    }

    #[test]
    fn only_creating_a_token_mints() {
        assert!(
            OwnerRequest::CreateToken {
                gateway: [0; 16],
                name: "x".into(),
                scopes: GatewayScopes {
                    sso: true,
                    listing: true,
                    ranked: false,
                },
                days: 30,
            }
            .mints()
        );
        for request in [
            OwnerRequest::Sessions,
            OwnerRequest::EndClientSession,
            OwnerRequest::PlaySessions,
            OwnerRequest::EndPlaySession { session: [0; 16] },
            OwnerRequest::PageSession,
            OwnerRequest::EndPageSession,
            OwnerRequest::Gateways,
            OwnerRequest::AddGateway {
                origin: "https://gateway.invalid".into(),
                name: "x".into(),
            },
            OwnerRequest::RevokeToken { token: [0; 16] },
        ] {
            assert!(!request.mints());
        }
    }

    #[test]
    fn the_requests_and_answers_have_the_designed_shapes() {
        let request: OwnerRequest = crate::decode(
            br#"{"action":"create_token","gateway":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"name":"Main","scopes":{"sso":true,"listing":false},"days":90}"#,
        )
        .unwrap();
        assert!(matches!(
            request,
            OwnerRequest::CreateToken {
                days: 90,
                scopes: GatewayScopes {
                    sso: true,
                    listing: false,
                    ranked: false
                },
                ..
            }
        ));
        for bad in [
            br#"{"action":"create_token","gateway":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"name":"Main","scopes":{"sso":true},"days":90}"#.as_slice(),
            br#"{"action":"create_token","gateway":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"name":"Main","scopes":{"sso":true,"listing":true,"admin":true},"days":90}"#,
            br#"{"action":"end_session","kind":"browser"}"#,
        ] {
            assert!(crate::decode::<OwnerRequest>(bad).is_err());
        }
        let answer = OwnerAnswer::Sessions {
            sessions: vec![SessionInfo {
                kind: SessionKind::Native,
                current: false,
                signed_in_at: 1_800_000_000,
                expires_at: 1_800_001_800,
                gateways: vec!["https://gateway.invalid".into()],
            }],
        };
        let text = String::from_utf8(crate::encode(&answer).unwrap()).unwrap();
        assert!(text.starts_with(r#"{"answer":"sessions","sessions":[{"kind":"native","#));
        assert!(crate::decode::<OwnerAnswer>(text.as_bytes()).is_ok());
    }
}
