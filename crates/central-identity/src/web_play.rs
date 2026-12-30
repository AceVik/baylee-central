//! A browser's sign-in at a gateway (`docs/accounts/pairing.md` §"Signing in at a
//! gateway from the browser"; Baylee `baylee:docs/proposals/browser-sign-in.md`, whose
//! section "The interface between Central and Baylee" is the contract).
//!
//! The website asks what gateway the browser came from and, once the person
//! presses Continue, for a code; the gateway redeems the code with the page's
//! verifier and gets an ordinary gateway token, which it renews and ends under its
//! own credential. No player's credential reaches the gateway's requests
//! (`tokens.rs` `credential_operation`), and the browser listener serves none of
//! them. Where the website sends the browser is the registry's origin with a fixed
//! path: nothing of a request is an address here.
//!
//! The operator turns it on (`docs/operations.md` §"The browser's sign-in at a
//! gateway"); until then each of these requests is refused before any budget, as by a
//! Central that does not know it.
use super::{Error, IdentityService, Request, Response, Token};
use central_api::{gateway::validate_origin, wire::GatewayPurpose};
use central_crypto::pairing::challenge_of;
use central_postgres::{PlayAt, PlayGrant};
use std::time::Instant;
use zeroize::Zeroizing;

/// The page of a gateway's browser client, under its origin.
const PLAY_PATH: &str = "/play/";

/// The first release whose page names itself to the website as it leaves for it.
const NAMES_ITSELF: [u64; 3] = [0, 6, 0];

/// Whether the page of a gateway of `version` names itself to the website: the release
/// [`NAMES_ITSELF`] and every later one, the betas that open them included
/// (`0.6.0-beta.o1`). What is no version does not.
fn names_itself(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let mut numbers = core.split('.').map(|number| {
        let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| number.parse::<u64>().ok()).flatten()
    });
    let (Some(Some(major)), Some(Some(minor)), Some(Some(patch)), None) = (
        numbers.next(),
        numbers.next(),
        numbers.next(),
        numbers.next(),
    ) else {
        return false;
    };
    [major, minor, patch] >= NAMES_ITSELF
}

/// A gateway that asks for its browsers: the origins it answers for, canonical first.
struct PlayGateway {
    origins: Vec<String>,
    official: bool,
}

impl PlayGateway {
    fn at(&self) -> PlayAt<'_> {
        PlayAt {
            origins: &self.origins,
            official: self.official,
        }
    }
}

/// The requests of this feature, which only a Central whose operator turned it on
/// serves.
pub(super) const fn web_play(request: &Request) -> bool {
    matches!(
        request,
        Request::WebPlayServed {}
            | Request::WebPlayTarget { .. }
            | Request::WebPlayApprove { .. }
            | Request::WebPlayRedeem { .. }
            | Request::WebPlayRefresh { .. }
            | Request::WebPlayEnd { .. }
    )
}

/// A `sid` as a token spells it: 32 lowercase hex digits.
fn sid(text: &str) -> Result<[u8; 16], Error> {
    if text.len() != 32
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::Rejected);
    }
    let mut id = [0; 16];
    for (at, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).map_err(|_| Error::Rejected)?;
    }
    Ok(id)
}

impl IdentityService {
    /// Serve the browser's sign-in at a gateway (`web_play` in the service's
    /// configuration). Off unless this is called with `true`.
    #[must_use]
    pub fn with_web_play(mut self, on: bool) -> Self {
        self.switches.web_play = on;
        self
    }

    /// Have the website ask only for a browser that says it comes from the official
    /// gateway's page (`web_play_referrer` in the service's configuration). Off unless
    /// this is called with `true`. A registered gateway's own version says it for that one.
    #[must_use]
    pub fn with_web_play_referrer(mut self, on: bool) -> Self {
        self.switches.web_play_referrer = on;
        self
    }

    /// Whether this Central knows `request` at all: every one but this module's
    /// and the page's (`page.rs`) while its operator has not turned them on. A listener asks before it spends any
    /// budget, and answers as it answers an operation it cannot read.
    #[must_use]
    pub const fn serves(&self, request: &Request) -> bool {
        (self.switches.web_play || !web_play(request))
            && (self.page.is_some() || !super::page::page(request))
    }

    /// The origins the gateway `named` answers for, canonical first; whether it is the
    /// official one; and, for that one, the compiled spelling `named` is.
    fn play_origins(&self, named: &str) -> Result<(Vec<String>, Option<String>), Error> {
        validate_origin(named, self.development)?;
        Ok(
            match self.official.iter().find(|official| *official == named) {
                Some(spelled) => (self.official.clone(), Some(spelled.clone())),
                None => (vec![named.to_owned()], None),
            },
        )
    }

    pub(super) async fn web_play_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        match request {
            Request::WebPlayServed {} => Ok(Response::Done),
            Request::WebPlayTarget { gateway } => self.play_target(&gateway, bearer).await,
            Request::WebPlayApprove { gateway, challenge } => {
                self.approve_play(&gateway, &challenge, bearer).await
            }
            Request::WebPlayRedeem { code, verifier } => {
                let verifier = Zeroizing::new(verifier);
                let gateway = self.play_gateway(bearer).await?;
                // A verifier of another length proves nothing, and still spends the code.
                let challenge = <&[u8; 32]>::try_from(verifier.as_slice())
                    .ok()
                    .map(challenge_of);
                let grant = self
                    .store
                    .redeem_play(
                        gateway.at(),
                        &code,
                        challenge.as_ref(),
                        self.current(),
                        super::tokens::random_id()?,
                    )
                    .await?;
                self.play_session(grant)
            }
            Request::WebPlayRefresh { sid: named } => {
                let gateway = self.play_gateway(bearer).await?;
                let grant = self
                    .store
                    .refresh_play(gateway.at(), sid(&named)?, self.current())
                    .await?;
                self.play_session(grant)
            }
            Request::WebPlayEnd { sid: named } => {
                let gateway = self.play_gateway(bearer).await?;
                self.store.end_play(gateway.at(), sid(&named)?).await?;
                Ok(Response::Done)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// The gateway whose credential `bearer` is: the official one by its bridge, or one an
    /// administrator approved, by a credential that may sign players in. The limiter hears
    /// what the store made of the credential, apart from what becomes of a code or a `sid`
    /// that came with it: those are made up by anybody, the credential is the gateway's.
    async fn play_gateway(&self, bearer: Option<&Token>) -> Result<PlayGateway, Error> {
        let bearer = bearer.ok_or(Error::Rejected)?;
        if self.bridge(Some(bearer)).is_ok() {
            return Ok(PlayGateway {
                origins: self.official.clone(),
                official: true,
            });
        }
        let known = self.store.authenticate_play(bearer).await;
        if let Ok(mut limits) = self.limits.lock() {
            match &known {
                Ok((_, owner)) => limits.plays(bearer, *owner, Instant::now()),
                Err(Error::Rejected) => limits.no_gateway(bearer),
                Err(_) => {}
            }
        }
        let (origin, _) = known?;
        Ok(PlayGateway {
            origins: vec![origin],
            official: false,
        })
    }

    /// The gateway as the registry has it, and its terms while they are open.
    async fn play_target(&self, gateway: &str, bearer: Option<&Token>) -> Result<Response, Error> {
        let cookie = bearer.ok_or(Error::Rejected)?;
        let (origins, spelled) = self.play_origins(gateway)?;
        let at = PlayAt {
            origins: &origins,
            official: spelled.is_some(),
        };
        let target = self.store.play_target(cookie, at).await?;
        let terms = if target.terms_accepted {
            None
        } else {
            self.store.gateway_terms(&origins[0]).await?
        };
        Ok(Response::WebPlayTarget {
            referrer: if spelled.is_some() {
                self.switches.web_play_referrer
            } else {
                target.version.as_deref().is_some_and(names_itself)
            },
            official: spelled.is_some(),
            origin: spelled.unwrap_or(target.origin),
            name: target.name,
            terms,
        })
    }

    /// A code for the gateway, and where the website takes it.
    async fn approve_play(
        &self,
        gateway: &str,
        challenge: &[u8],
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let cookie = bearer.ok_or(Error::Rejected)?;
        let challenge = challenge.try_into().map_err(|_| Error::Rejected)?;
        let (origins, spelled) = self.play_origins(gateway)?;
        let at = PlayAt {
            origins: &origins,
            official: spelled.is_some(),
        };
        let code = Token::generate()?;
        let (origin, expires_at) = self
            .store
            .approve_play(cookie, at, spelled.as_deref(), challenge, &code)
            .await?;
        Ok(Response::WebPlayApproved {
            code,
            return_to: format!("{origin}{PLAY_PATH}"),
            expires_at,
        })
    }

    /// Whether the gateway at `origin` is one a browser may be sent to by this website
    /// session: its terms may then be accepted on the website too.
    pub(super) async fn plays_at(&self, cookie: &Token, origin: &str) -> Result<(), Error> {
        if !self.switches.web_play {
            return Err(Error::Rejected);
        }
        let (origins, spelled) = self.play_origins(origin)?;
        let at = PlayAt {
            origins: &origins,
            official: spelled.is_some(),
        };
        self.store.play_target(cookie, at).await.map(|_| ())
    }

    fn play_session(&self, grant: PlayGrant) -> Result<Response, Error> {
        let PlayGrant { grant, audience } = grant;
        let ends_at = grant.cap;
        let (token, expires_at) = self.signed_grant(&audience, GatewayPurpose::Admit, grant)?;
        Ok(Response::WebPlaySession {
            token,
            expires_at,
            ends_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sid_is_the_token_s_own_spelling() {
        assert_eq!(sid(&"ab".repeat(16)), Ok([0xab; 16]));
        for text in [
            String::new(),
            "ab".repeat(15),
            "ab".repeat(17),
            "AB".repeat(16),
            format!("{}g", "ab".repeat(15) + "a"),
            format!(" {}", "a".repeat(31)),
            "\u{e4}".repeat(16),
        ] {
            assert_eq!(sid(&text), Err(Error::Rejected), "{text}");
        }
    }

    #[test]
    fn a_page_names_itself_from_its_release_on() {
        for version in [
            "0.6.0-beta.o1",
            "0.6.0",
            "0.6.0+20270102",
            "0.6.1-beta.1",
            "0.6.10",
            "0.10.0",
            "1.0.0",
            "10.0.0-rc.1+x-y",
        ] {
            assert!(names_itself(version), "{version}");
        }
        for version in [
            "0.5.4-beta.o1",
            "0.5.4",
            "0.5.10",
            "0.5.4-0.6.0",
            "0.5.4+0.6.0",
            "0.4.9",
            "0.0.99",
            "0.5",
            "0.6.0.1",
            "v0.6.0",
            "0.5.+5",
            "0.5. 5",
            "0..5",
            "0.5.99999999999999999999999",
            "newest",
            "",
        ] {
            assert!(!names_itself(version), "{version}");
        }
    }

    #[test]
    fn exactly_the_browser_s_sign_in_waits_for_the_operator() {
        let token = || Token::generate().unwrap();
        for request in [
            Request::WebPlayServed {},
            Request::WebPlayTarget {
                gateway: String::new(),
            },
            Request::WebPlayApprove {
                gateway: String::new(),
                challenge: vec![],
            },
            Request::WebPlayRedeem {
                code: token(),
                verifier: vec![],
            },
            Request::WebPlayRefresh { sid: String::new() },
            Request::WebPlayEnd { sid: String::new() },
        ] {
            assert!(web_play(&request));
        }
        for request in [
            Request::SessionStatus,
            Request::PairRedeem {
                handle: token(),
                verifier: vec![],
            },
            Request::GatewayToken {
                gateway: String::new(),
                purpose: GatewayPurpose::Admit,
            },
            Request::GatewayActToken {
                gateway: String::new(),
                act: central_api::wire::GatewayAct::Close,
                game: [0; 16],
            },
            Request::GatewayOrderToken {
                gateway: String::new(),
                order: central_api::wire::GatewayOrder::Announce {},
            },
            Request::AdminClient {
                request: central_api::admin::client::Ask::Overview {},
            },
            Request::GatewayRevocations { after: 0 },
        ] {
            assert!(!web_play(&request));
        }
    }
}
