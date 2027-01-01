use crate::Error;
use serde::{Deserialize as _, Deserializer, de::Error as _};
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use url::Url;

/// Official central service. A gateway cannot override this credential destination.
pub const LIVE_ORIGIN: &str = "https://central.baylee.app";
/// Sole live gateway permitted to receive the one-time legacy migration password,
/// and the official gateway's origin before it moved: migrated account
/// documents name it (`legacy.gateway`), so it never changes.
pub const LEGACY_ORIGIN: &str = "https://baylee.acevik.de";
/// The official gateway's canonical origin, where its bridge answers now.
pub const OFFICIAL_ORIGIN: &str = "https://gateway.baylee.app";
/// Further origins of the official gateway: installed clients ask Central for
/// its tickets at the address they know, and players who accepted its terms
/// there keep that acceptance. Compiled, as the official origin is: no
/// configuration can name another gateway the bridge's authority.
pub const OFFICIAL_ALIASES: &[&str] = &[LEGACY_ORIGIN];
/// Baylee's own page, the whole game in a browser: the one site a master key may
/// be sealed to (the owner's decision of 29.12.2026, `docs/accounts/page-sign-in.md`).
/// Compiled: a live Central's configuration turns it on and names no other.
pub const PLAY_ORIGIN: &str = "https://play.baylee.app";
/// Baylee's website, the only place where a password is typed for Baylee's own
/// page (`docs/accounts/page-sign-in.md`).
pub const SITE_ORIGIN: &str = "https://baylee.app";

/// Every name of one deployment. An address that is in neither table belongs to
/// no deployment, whoever names it.
struct Names {
    name: &'static str,
    central: &'static str,
    gateway: &'static str,
    gateway_aliases: &'static [&'static str],
    legacy_move: Option<&'static str>,
    play: &'static str,
    site: &'static str,
    tower: &'static str,
    /// Live has none: its Tower's workers stand beside it and have no address.
    tower_worker: Option<&'static str>,
}

const LIVE: Names = Names {
    name: "live",
    central: LIVE_ORIGIN,
    gateway: OFFICIAL_ORIGIN,
    gateway_aliases: OFFICIAL_ALIASES,
    legacy_move: Some(LEGACY_ORIGIN),
    play: PLAY_ORIGIN,
    site: SITE_ORIGIN,
    tower: "https://tower.baylee.app",
    tower_worker: None,
};

const STAGING: Names = Names {
    name: "staging",
    central: "https://central-staging.home.baylee.app",
    gateway: "https://gateway-staging.home.baylee.app",
    gateway_aliases: &[],
    legacy_move: None,
    play: "https://play-staging.home.baylee.app",
    site: "https://staging.home.baylee.app",
    tower: "https://tower-staging.home.baylee.app",
    tower_worker: Some("https://tower-worker-staging.home.baylee.app"),
};

/// The two places Baylee runs at, each under compiled names.
///
/// It is chosen while the program runs, by a document on the host, and it is no
/// cargo feature on purpose: the very files that were tried on staging are signed
/// and go live unchanged. A feature would make two builds, and what was tried
/// would not be what players get.
///
/// Only the operator's document chooses, or an installed client's start switch;
/// for a page it is the address it stands at ([`Self::of_site`],
/// [`Self::of_page`]). Nothing a server, a link or a saved setting says does.
/// There is no `Default`: whoever means live writes it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Deployment {
    /// What players use.
    Live,
    /// The private rehearsal of it, with made-up accounts alone.
    Staging,
}

impl Deployment {
    /// Both.
    pub const ALL: [Self; 2] = [Self::Live, Self::Staging];

    const fn names(self) -> &'static Names {
        match self {
            Self::Live => &LIVE,
            Self::Staging => &STAGING,
        }
    }

    /// `live` or `staging`, as a database records it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.names().name
    }

    /// The deployment of that [`Self::name`], spelled exactly so.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.name() == name)
    }

    /// What a host document without the key `deployment` means: live, as before
    /// there was a second one. For `#[serde(default = "Deployment::unsaid")]`.
    #[must_use]
    pub const fn unsaid() -> Self {
        Self::Live
    }

    /// What a host document's key `deployment` says, for
    /// `#[serde(deserialize_with = "Deployment::said")]` beside
    /// [`Self::unsaid`]. It takes `"staging"` and nothing else: live has one
    /// spelling, the key's absence, and a slip stops the start.
    ///
    /// # Errors
    /// Any other value.
    pub fn said<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        if name == STAGING.name {
            Ok(Self::Staging)
        } else {
            Err(D::Error::custom("no such deployment"))
        }
    }

    /// Central's origin.
    #[must_use]
    pub const fn central(self) -> &'static str {
        self.names().central
    }

    /// The official gateway's canonical origin.
    #[must_use]
    pub const fn gateway(self) -> &'static str {
        self.names().gateway
    }

    /// Further origins of the official gateway.
    #[must_use]
    pub const fn gateway_aliases(self) -> &'static [&'static str] {
        self.names().gateway_aliases
    }

    /// The gateway the one-time legacy move comes from, where there is one.
    #[must_use]
    pub const fn legacy_move(self) -> Option<&'static str> {
        self.names().legacy_move
    }

    /// The origin of Baylee's own page.
    #[must_use]
    pub const fn play(self) -> &'static str {
        self.names().play
    }

    /// The website's origin.
    #[must_use]
    pub const fn site(self) -> &'static str {
        self.names().site
    }

    /// The Tower authority's origin.
    #[must_use]
    pub const fn tower(self) -> &'static str {
        self.names().tower
    }

    /// The origin of the Tower's workers, where they have one of their own.
    #[must_use]
    pub const fn tower_worker(self) -> Option<&'static str> {
        self.names().tower_worker
    }

    /// Whether `origin` is one of the official gateway's.
    fn is_gateway(self, origin: &str) -> bool {
        origin == self.gateway() || self.gateway_aliases().contains(&origin)
    }

    /// Whether `origin` is any compiled name of this deployment.
    fn holds(self, origin: &str) -> bool {
        self.is_gateway(origin)
            || [self.central(), self.play(), self.site(), self.tower()].contains(&origin)
            || self.legacy_move() == Some(origin)
            || self.tower_worker() == Some(origin)
    }

    /// The deployment whose website stands at exactly `origin`. A page asks with
    /// its own address, which the browser vouches for; `None` is no deployment's,
    /// and such a page keeps live's names, which Central's check of the `Origin`
    /// then refuses.
    #[must_use]
    pub fn of_site(origin: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.site() == origin)
    }

    /// The deployment whose game in a browser stands at exactly `origin`:
    /// Baylee's own page, or the official gateway, which serves the game too.
    /// Asked as [`Self::of_site`] is.
    #[must_use]
    pub fn of_page(origin: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|known| known.play() == origin || known.is_gateway(origin))
    }
}

/// Whether `origin` is the official gateway's in either deployment, which no
/// registered gateway may hold anywhere. Whether it is *this* service's official
/// gateway is another question: [`Endpoint::is_official`].
#[must_use]
pub fn is_reserved_origin(origin: &str) -> bool {
    Deployment::ALL
        .into_iter()
        .any(|known| known.is_gateway(origin))
}

/// Explicit environment selection: one of the two deployments, or a development
/// endpoint on loopback, which never falls back to a deployment's services.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Endpoint(Place);

#[derive(Clone, Debug, Eq, PartialEq)]
enum Place {
    Deployed(Deployment),
    Development {
        origin: String,
        /// The page's listener and the website, where they have ports of their
        /// own.
        page: Option<(String, String)>,
    },
}

impl From<Deployment> for Endpoint {
    fn from(deployment: Deployment) -> Self {
        Self(Place::Deployed(deployment))
    }
}

impl Endpoint {
    /// The compiled, canonical production endpoint.
    #[must_use]
    pub fn live() -> Self {
        Deployment::Live.into()
    }

    /// The compiled endpoint of the private rehearsal ([`Deployment::Staging`]).
    #[must_use]
    pub fn staging() -> Self {
        Deployment::Staging.into()
    }

    /// An explicit numeric loopback development endpoint with a nonzero port.
    ///
    /// # Errors
    /// Rejects remote hosts, DNS aliases, credentials, paths, fragments and query parameters.
    pub fn development(value: &str) -> Result<Self, Error> {
        loopback(value).map(|origin| Self(Place::Development { origin, page: None }))
    }

    /// This development endpoint with the page's listener and the website at
    /// loopback addresses of their own. A deployment's are compiled.
    ///
    /// # Errors
    /// `Rejected` for a deployment, and for an address [`Self::development`]
    /// would refuse.
    pub fn with_page(self, listener: &str, site: &str) -> Result<Self, Error> {
        let Place::Development { origin, .. } = self.0 else {
            return Err(Error::Rejected);
        };
        let page = Some((loopback(listener)?, loopback(site)?));
        Ok(Self(Place::Development { origin, page }))
    }

    /// The deployment this is; `None` in development.
    #[must_use]
    pub const fn deployment(&self) -> Option<Deployment> {
        match &self.0 {
            Place::Deployed(deployment) => Some(*deployment),
            Place::Development { .. } => None,
        }
    }

    /// Whether this is a deployment, reached over `https` under compiled names,
    /// and not development. Live or staging: [`Self::deployment`] says which.
    #[must_use]
    pub const fn is_deployed(&self) -> bool {
        self.deployment().is_some()
    }

    /// The origin of the page's listener: Central's own, behind its proxy.
    fn page_origin(&self) -> &str {
        match &self.0 {
            Place::Development {
                page: Some((listener, _)),
                ..
            } => listener,
            _ => self.origin(),
        }
    }

    /// Where Baylee's own page sends its requests.
    #[must_use]
    pub fn page_url(&self) -> String {
        format!("{}{}", self.page_origin(), crate::page::PATH)
    }

    /// Where that page sends its profile picture's bytes.
    #[must_use]
    pub fn page_picture_url(&self) -> String {
        format!("{}{}", self.page_origin(), crate::page::PICTURE_PATH)
    }

    /// Where that page opens the push socket, ticket first.
    #[must_use]
    pub fn page_socket_url(&self) -> String {
        self.page_socket(crate::page::SOCKET_PATH)
    }

    /// Where that page opens the ranked relay's socket, ticket first.
    #[must_use]
    pub fn page_ranked_socket_url(&self) -> String {
        self.page_socket(crate::page::RANKED_SOCKET_PATH)
    }

    /// `http` becomes `ws` and `https` becomes `wss`.
    fn page_socket(&self, path: &str) -> String {
        format!("ws{}{path}", self.page_origin().trim_start_matches("http"))
    }

    /// Baylee's website, where the page sends the browser to sign in. A
    /// development endpoint without one of its own keeps live's.
    #[must_use]
    pub fn site(&self) -> &str {
        match &self.0 {
            Place::Deployed(deployment) => deployment.site(),
            Place::Development {
                page: Some((_, site)),
                ..
            } => site,
            Place::Development { page: None, .. } => SITE_ORIGIN,
        }
    }

    /// Canonical service origin, without a trailing slash.
    #[must_use]
    pub fn origin(&self) -> &str {
        match &self.0 {
            Place::Deployed(deployment) => deployment.central(),
            Place::Development { origin, .. } => origin,
        }
    }

    /// The `Host` a request to [`Self::origin`] carries.
    #[must_use]
    pub fn host(&self) -> &str {
        host(self.origin())
    }

    /// Native protocol endpoint. Transports must disable redirects and ambient proxy credentials.
    #[must_use]
    pub fn native_url(&self) -> String {
        format!("{}/v1/native", self.origin())
    }

    /// The official gateway's canonical origin; none in development, where the
    /// launcher names it.
    #[must_use]
    pub fn official_origin(&self) -> Option<&'static str> {
        self.deployment().map(Deployment::gateway)
    }

    /// The official gateway's origins, canonical first; none in development,
    /// where the launcher names them.
    #[must_use]
    pub fn official_origins(&self) -> Vec<String> {
        let Some(deployment) = self.deployment() else {
            return Vec::new();
        };
        std::iter::once(deployment.gateway())
            .chain(deployment.gateway_aliases().iter().copied())
            .map(String::from)
            .collect()
    }

    /// Whether `origin` is the official gateway's in this deployment. The other
    /// deployment's is not, and nothing is in development.
    #[must_use]
    pub fn is_official(&self, origin: &str) -> bool {
        self.deployment()
            .is_some_and(|deployment| deployment.is_gateway(origin))
    }

    /// Whether `origin` is a compiled name of a deployment other than this one:
    /// whatever holds a credential of this endpoint sends nothing there and
    /// opens no gateway there, whoever named it. In development every
    /// deployment is another.
    #[must_use]
    pub fn is_foreign(&self, origin: &str) -> bool {
        Deployment::ALL
            .into_iter()
            .any(|known| Some(known) != self.deployment() && known.holds(origin))
    }

    /// Whether the Tower authority may stand at `origin`: on staging the compiled
    /// one alone, elsewhere any that is not another deployment's.
    #[must_use]
    pub fn takes_tower(&self, origin: &str) -> bool {
        self.takes(origin, Deployment::tower)
    }

    /// Whether mails may link to the website at `origin`, by the rule of
    /// [`Self::takes_tower`].
    #[must_use]
    pub fn takes_site(&self, origin: &str) -> bool {
        self.takes(origin, Deployment::site)
    }

    /// Live's operator names these addresses themselves, as they did before there
    /// was a second deployment.
    fn takes(&self, origin: &str, own: fn(Deployment) -> &'static str) -> bool {
        match self.deployment() {
            Some(Deployment::Staging) => origin == own(Deployment::Staging),
            Some(Deployment::Live) | None => !self.is_foreign(origin),
        }
    }

    /// The gateway whose accounts may make the one-time legacy move here, which
    /// sends their old password to this Central. `None` is no such move: on
    /// staging there is none, and development's launcher names its own.
    ///
    /// It says nothing else. Whether this is a deployment is
    /// [`Self::is_deployed`], and which one [`Self::deployment`].
    #[must_use]
    pub fn legacy_move_origin(&self) -> Option<&'static str> {
        self.deployment().and_then(Deployment::legacy_move)
    }

    /// Whether an old password may leave a program for this endpoint at all:
    /// live, and development, where a fixture stands in for the old gateway.
    #[must_use]
    pub fn has_legacy_move(&self) -> bool {
        !self.is_deployed() || self.legacy_move_origin().is_some()
    }

    /// Public deployment identifier bound into OPAQUE and ciphertext contexts.
    #[must_use]
    pub fn issuer(&self) -> [u8; 32] {
        Sha256::digest(format!("baylee-central/issuer/v1\0{}", self.origin()).as_bytes()).into()
    }
}

/// The authority of a canonical origin.
fn host(origin: &str) -> &str {
    origin.split_once("://").map_or(origin, |(_, host)| host)
}

/// The canonical form of a numeric loopback `http` origin with a port.
fn loopback(value: &str) -> Result<String, Error> {
    let url = Url::parse(value).map_err(|_| Error::Rejected)?;
    let host = url
        .host_str()
        .ok_or(Error::Rejected)?
        .trim_matches(['[', ']']);
    let ip: IpAddr = host.parse().map_err(|_| Error::Rejected)?;
    if url.scheme() != "http"
        || !ip.is_loopback()
        || url.port().is_none_or(|p| p == 0)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::Rejected);
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn development_cannot_redirect_credentials_to_live_or_remote_services() {
        for value in [
            LIVE_ORIGIN,
            LEGACY_ORIGIN,
            "http://localhost:9000",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://127.0.0.1:9000/path",
            "http://u@127.0.0.1:9000",
            "http://127.0.0.1:9000/?next=live",
            "http://127.0.0.1:9000/#live",
            "http://10.0.0.1:9000",
        ] {
            assert!(Endpoint::development(value).is_err(), "{value}");
        }
        for value in ["http://127.0.0.1:9000", "http://[::1]:9000"] {
            let dev = Endpoint::development(value).unwrap();
            assert_eq!(dev.legacy_move_origin(), None);
            assert_ne!(dev.issuer(), Endpoint::live().issuer());
        }
        assert_eq!(Endpoint::live().legacy_move_origin(), Some(LEGACY_ORIGIN));
    }

    #[test]
    fn a_development_endpoint_is_one_canonical_loopback_origin_whatever_was_typed() {
        for (typed, origin) in [
            ("http://127.0.0.1:9000", "http://127.0.0.1:9000"),
            ("http://127.0.0.1:9000/", "http://127.0.0.1:9000"),
            ("HTTP://127.0.0.1:9000", "http://127.0.0.1:9000"),
            ("http://127.1:9000", "http://127.0.0.1:9000"),
            ("http://0x7f000001:9000", "http://127.0.0.1:9000"),
            ("http://127.8.9.10:1", "http://127.8.9.10:1"),
            ("http://[0:0:0:0:0:0:0:1]:65535", "http://[::1]:65535"),
        ] {
            let endpoint = Endpoint::development(typed).unwrap();
            assert_eq!(endpoint.origin(), origin, "{typed}");
            assert_eq!(endpoint.native_url(), format!("{origin}/v1/native"));
            // A typed spelling is an endpoint; only the canonical one is a stored origin.
            assert_eq!(
                crate::gateway::validate_origin(typed, true).is_ok(),
                typed == origin,
                "{typed}"
            );
        }
        for refused in [
            "",
            "127.0.0.1:9000",
            "//127.0.0.1:9000",
            "https://127.0.0.1:9000",
            "ws://127.0.0.1:9000",
            "http://127.0.0.1:80",
            "http://127.0.0.1:65536",
            "http://127.0.0.1.evil.example:9000",
            "http://127.0.0.1@evil.example:9000",
            "http://evil.example#@127.0.0.1:9000",
            "http://:secret@127.0.0.1:9000",
            "http://0.0.0.0:9000",
            "http://[::]:9000",
            "http://[::ffff:127.0.0.1]:9000",
            "http://169.254.169.254:9000",
            "http://2130706434.evil:9000",
            "http://128.0.0.1:9000",
            "http://127.0.0.1:9000?",
            "http://127.0.0.1:9000/..//v1",
        ] {
            assert!(Endpoint::development(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn only_the_live_endpoint_knows_official_gateways_and_only_by_their_exact_origin() {
        let live = Endpoint::live().official_origins();
        assert_eq!(live, [OFFICIAL_ORIGIN, LEGACY_ORIGIN]);
        for origin in &live {
            assert!(is_reserved_origin(origin), "{origin}");
            assert!(crate::gateway::validate_origin(origin, false).is_ok());
            for other in [
                format!("{origin}/"),
                format!("{origin}:443"),
                format!("{origin}."),
                format!("{origin}.evil.example"),
                origin.replace("https://", "http://"),
                origin.replace("https://", "https://user@"),
                origin.to_uppercase(),
                format!(" {origin}"),
                origin.replace("https://", ""),
            ] {
                assert!(!is_reserved_origin(&other), "{other}");
            }
        }
        // Central itself is no gateway.
        assert!(!is_reserved_origin(LIVE_ORIGIN));
        assert!(!is_reserved_origin(""));
        let development = Endpoint::development("http://127.0.0.1:9000").unwrap();
        assert_eq!(development.official_origins(), [""; 0]);
    }

    #[test]
    fn the_page_s_addresses_are_compiled_live_and_named_in_development() {
        let live = Endpoint::live();
        assert_eq!(live.page_url(), "https://central.baylee.app/v1/page");
        assert_eq!(
            live.page_picture_url(),
            "https://central.baylee.app/v1/page/picture"
        );
        assert_eq!(
            live.page_socket_url(),
            "wss://central.baylee.app/v1/page/ws"
        );
        assert_eq!(
            live.page_ranked_socket_url(),
            "wss://central.baylee.app/v1/page/ranked/socket"
        );
        assert_eq!(live.site(), "https://baylee.app");
        assert!(
            live.with_page("http://127.0.0.1:1", "http://127.0.0.1:2")
                .is_err()
        );
        let central = || Endpoint::development("http://127.0.0.1:9000").unwrap();
        let page = central()
            .with_page("http://127.0.0.1:9001", "http://127.0.0.1:9002")
            .unwrap();
        assert_eq!(page.origin(), "http://127.0.0.1:9000");
        assert_eq!(page.issuer(), central().issuer());
        assert_eq!(page.page_url(), "http://127.0.0.1:9001/v1/page");
        assert_eq!(page.page_socket_url(), "ws://127.0.0.1:9001/v1/page/ws");
        assert_eq!(page.site(), "http://127.0.0.1:9002");
        for elsewhere in ["https://baylee.app", "http://10.0.0.1:9001"] {
            assert!(
                central()
                    .with_page(elsewhere, "http://127.0.0.1:9002")
                    .is_err()
            );
            assert!(
                central()
                    .with_page("http://127.0.0.1:9001", elsewhere)
                    .is_err()
            );
        }
    }

    #[test]
    fn every_endpoint_is_an_issuer_of_its_own() {
        let development = |value: &str| Endpoint::development(value).unwrap();
        let base = development("http://127.0.0.1:9000");
        assert_eq!(base.issuer(), development("http://127.1:9000/").issuer());
        let mut seen = std::collections::BTreeSet::from([base.issuer()]);
        for other in [
            Endpoint::live(),
            development("http://127.0.0.1:9001"),
            development("http://127.0.0.2:9000"),
            development("http://[::1]:9000"),
        ] {
            assert!(seen.insert(other.issuer()), "{other:?}");
        }
    }

    /// Live's names and its issuer as they stand in players' databases, tokens and
    /// installed clients, written out: a change of the table must not move them.
    #[test]
    fn live_is_what_it_was_before_there_was_a_second_deployment() {
        let live = Endpoint::live();
        assert_eq!(live.origin(), "https://central.baylee.app");
        assert_eq!(live.host(), "central.baylee.app");
        assert_eq!(live.native_url(), "https://central.baylee.app/v1/native");
        assert_eq!(live.site(), "https://baylee.app");
        assert_eq!(live.official_origin(), Some("https://gateway.baylee.app"));
        assert_eq!(
            live.official_origins(),
            ["https://gateway.baylee.app", "https://baylee.acevik.de"]
        );
        assert_eq!(live.legacy_move_origin(), Some("https://baylee.acevik.de"));
        assert_eq!(Deployment::Live.play(), "https://play.baylee.app");
        assert_eq!(Deployment::Live.tower(), "https://tower.baylee.app");
        assert_eq!(Deployment::Live.tower_worker(), None);
        assert_eq!(
            live.issuer(),
            [
                0x04, 0xf2, 0xcf, 0xf8, 0x30, 0x11, 0x53, 0x3f, 0x0a, 0x5f, 0xde, 0xa0, 0x45, 0x39,
                0x8d, 0x66, 0xf3, 0x93, 0x3a, 0x3c, 0xa4, 0x20, 0x63, 0xc2, 0xad, 0x24, 0x28, 0x93,
                0xd7, 0x38, 0x4b, 0x3b,
            ]
        );
    }

    #[test]
    fn staging_has_every_name_of_its_own_and_no_legacy_move() {
        let staging = Endpoint::staging();
        assert!(staging.is_deployed());
        assert_eq!(staging.deployment(), Some(Deployment::Staging));
        assert_eq!(staging.origin(), "https://central-staging.home.baylee.app");
        assert_eq!(staging.host(), "central-staging.home.baylee.app");
        assert_eq!(staging.site(), "https://staging.home.baylee.app");
        assert_eq!(
            staging.official_origins(),
            ["https://gateway-staging.home.baylee.app"]
        );
        assert_eq!(
            staging.page_socket_url(),
            "wss://central-staging.home.baylee.app/v1/page/ws"
        );
        let own = Deployment::Staging;
        assert_eq!(own.play(), "https://play-staging.home.baylee.app");
        assert_eq!(own.tower(), "https://tower-staging.home.baylee.app");
        assert_eq!(
            own.tower_worker(),
            Some("https://tower-worker-staging.home.baylee.app")
        );
        assert_eq!(staging.legacy_move_origin(), None);
        assert!(!staging.has_legacy_move());
        assert!(
            staging
                .with_page("http://127.0.0.1:1", "http://127.0.0.1:2")
                .is_err()
        );
    }

    fn every_name(deployment: Deployment) -> Vec<&'static str> {
        let mut names = vec![
            deployment.central(),
            deployment.gateway(),
            deployment.play(),
            deployment.site(),
            deployment.tower(),
        ];
        names.extend(deployment.gateway_aliases());
        names.extend(deployment.legacy_move());
        names.extend(deployment.tower_worker());
        names
    }

    /// No name is in both tables, and each endpoint calls exactly the other's
    /// names foreign, which is what keeps a credential from crossing.
    #[test]
    fn the_two_deployments_share_no_name_and_each_refuses_the_other_s() {
        let development = Endpoint::development("http://127.0.0.1:9000").unwrap();
        for own in Deployment::ALL {
            let endpoint = Endpoint::from(own);
            for name in every_name(own) {
                assert!(crate::gateway::validate_origin(name, false).is_ok());
                assert!(!endpoint.is_foreign(name), "{name}");
                assert!(development.is_foreign(name), "{name}");
            }
            for other in Deployment::ALL.into_iter().filter(|other| *other != own) {
                assert_ne!(endpoint.issuer(), Endpoint::from(other).issuer());
                for name in every_name(other) {
                    assert!(endpoint.is_foreign(name), "{name}");
                    assert!(!endpoint.is_official(name), "{name}");
                    assert!(!endpoint.takes_tower(name), "{name}");
                    assert!(!endpoint.takes_site(name), "{name}");
                }
            }
            assert!(endpoint.is_official(own.gateway()));
            assert!(endpoint.takes_tower(own.tower()));
            assert!(endpoint.takes_site(own.site()));
            assert!(is_reserved_origin(own.gateway()));
        }
        let somebody = "https://somebody.example";
        for endpoint in [Endpoint::live(), Endpoint::staging(), development] {
            assert!(!endpoint.is_foreign(somebody));
            assert!(!endpoint.is_official(somebody));
        }
        // Live's operator still names these two; staging's are compiled.
        assert!(Endpoint::live().takes_tower(somebody));
        assert!(Endpoint::live().takes_site(somebody));
        assert!(!Endpoint::staging().takes_tower(somebody));
        assert!(!Endpoint::staging().takes_site(somebody));
    }

    /// A page is a deployment's only where it stands at the exact compiled name.
    #[test]
    fn a_page_s_own_address_decides_by_its_exact_name_alone() {
        for own in Deployment::ALL {
            assert_eq!(Deployment::of_site(own.site()), Some(own));
            assert_eq!(Deployment::of_page(own.play()), Some(own));
            assert_eq!(Deployment::of_page(own.gateway()), Some(own));
            assert_eq!(Deployment::of_site(own.play()), None);
            assert_eq!(Deployment::of_page(own.site()), None);
            for near in [
                format!("{}/", own.site()),
                format!("{}:443", own.site()),
                format!("{}.evil.example", own.site()),
                own.site().replace("https", "http"),
                own.site().to_uppercase(),
                own.site().replace("https://", "https://www."),
            ] {
                assert_eq!(Deployment::of_site(&near), None, "{near}");
            }
        }
        for nowhere in [
            "",
            "null",
            "http://127.0.0.1:5173",
            "https://home.baylee.app",
        ] {
            assert_eq!(Deployment::of_site(nowhere), None, "{nowhere}");
            assert_eq!(Deployment::of_page(nowhere), None, "{nowhere}");
        }
    }

    /// The host document's key: absent is live, `"staging"` is staging, and no
    /// other value, `null` among them, is either.
    #[test]
    fn a_host_document_says_staging_or_nothing() {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document {
            #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
            deployment: Deployment,
        }
        let read = |text: &str| {
            serde_json::from_str::<Document>(text)
                .map(|document| document.deployment)
                .ok()
        };
        assert_eq!(read("{}"), Some(Deployment::Live));
        assert_eq!(
            read(r#"{"deployment":"staging"}"#),
            Some(Deployment::Staging)
        );
        for refused in [
            r#"{"deployment":null}"#,
            r#"{"deployment":"live"}"#,
            r#"{"deployment":""}"#,
            r#"{"deployment":"Staging"}"#,
            r#"{"deployment":" staging"}"#,
            r#"{"deployment":"development"}"#,
            r#"{"deployment":true}"#,
            r#"{"deployment":["staging"]}"#,
            r#"{"deployment":{"staging":null}}"#,
            r#"{"deployment":"staging","deployment":"staging"}"#,
            r#"{"Deployment":"staging"}"#,
        ] {
            assert_eq!(read(refused), None, "{refused}");
        }
        for own in Deployment::ALL {
            assert_eq!(Deployment::named(own.name()), Some(own));
        }
        assert_eq!(Deployment::named("LIVE"), None);
        assert_eq!(Deployment::named(""), None);
    }
}
