//! The server's settings: a JSON document on standard input (deployed), or
//! development defaults (`--dev`). Nothing in it is a secret: the server has
//! no database, no key and no session.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// What the server is told at start.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Where to listen: a loopback address, behind Caddy.
    pub listen: SocketAddr,
    /// The site's public origin, `https://baylee.app`; canonical addresses
    /// and the sitemap name it.
    pub origin: String,
    /// The built assets (`cargo xtask site`): `manifest.json` and the files.
    pub site: PathBuf,
    /// Central's browser listener on loopback, for the gateway directory, the
    /// public figures and the donation figures.
    #[serde(default)]
    pub central: Option<SocketAddr>,
    /// Ask GitHub for the newest release, the CI state and the card status.
    #[serde(default = "yes")]
    pub github: bool,
    /// Data to use when GitHub or Central do not answer (and in tests in
    /// place of them): `release.json`, `cards.json`, `gateways.json`,
    /// `repo.json` in the shapes of `central_web::data`.
    #[serde(default)]
    pub fallback: Option<PathBuf>,
    /// A search console's verification value, if the owner sets one.
    #[serde(default)]
    pub verification: Option<String>,
    /// The file the count of page views is kept in (`views.rs`): the one
    /// file this server writes. The baylee.app systemd service uses its
    /// state directory by default.
    #[serde(default)]
    pub views: Option<PathBuf>,
    /// Offer Baylee in the browser (`https://gateway.baylee.app/play/`): the
    /// button, its section on the download page, the question in the FAQ and
    /// the structured data. Off until the operator turns it on, once a
    /// player can sign in there (docs/operations.md §"The server-rendered
    /// website (central-web)").
    #[serde(default)]
    pub browser: bool,
}

fn yes() -> bool {
    true
}

/// A setting that cannot be used.
#[derive(Debug, PartialEq, Eq)]
pub struct Invalid(pub &'static str);

impl Config {
    /// Use a deployment's managed state directory, unless the operator
    /// supplied a count file in the configuration.
    pub fn use_service_views(&mut self, state: Option<&std::ffi::OsStr>) {
        if self.views.is_none()
            && central_api::Deployment::of_site(&self.origin).is_some()
            && let Some(directory) = state.map(Path::new)
            && directory.is_absolute()
        {
            self.views = Some(directory.join("views.json"));
        }
    }

    /// Checks what serde cannot: a loopback listener, a plain origin, a
    /// loopback Central, a verification value of plain characters.
    ///
    /// # Errors
    /// The first setting that is not acceptable.
    pub fn validate(&self) -> Result<(), Invalid> {
        if !self.listen.ip().is_loopback() {
            return Err(Invalid("listen must be a loopback address"));
        }
        if self
            .central
            .is_some_and(|central| !central.ip().is_loopback())
        {
            return Err(Invalid("central must be a loopback address"));
        }
        let plain_origin = |origin: &str| {
            let rest = origin
                .strip_prefix("https://")
                .or_else(|| origin.strip_prefix("http://127.0.0.1:"));
            rest.is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            })
        };
        if !plain_origin(&self.origin) {
            return Err(Invalid(
                "origin must be https://host or http://127.0.0.1:port",
            ));
        }
        if self.verification.as_deref().is_some_and(|value| {
            value.is_empty()
                || value.len() > 128
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        }) {
            return Err(Invalid(
                "verification must be 1 to 128 letters, digits, - or _",
            ));
        }
        Ok(())
    }

    /// The development settings: `127.0.0.1:28792`, its own origin, the
    /// assets `cargo xtask site` wrote, no GitHub, the given fallback data.
    #[must_use]
    pub fn development(site: PathBuf, fallback: Option<PathBuf>) -> Self {
        Config {
            listen: SocketAddr::from(([127, 0, 0, 1], 28792)),
            origin: "http://127.0.0.1:28792".into(),
            site,
            central: None,
            github: false,
            fallback,
            verification: None,
            views: None,
            browser: false,
        }
    }

    /// The `Host` and `Origin` Central's browser listener expects of this
    /// site: `baylee.app` live, the loopback origin in development.
    #[must_use]
    pub fn central_site(&self) -> (String, String) {
        let host = self
            .origin
            .split_once("://")
            .map_or_else(|| self.origin.clone(), |(_, host)| host.to_owned());
        (host, self.origin.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config::development(PathBuf::from("site"), None)
    }

    #[test]
    fn listens_on_loopback_only() {
        assert_eq!(config().validate(), Ok(()));
        let open = Config {
            listen: SocketAddr::from(([0, 0, 0, 0], 80)),
            ..config()
        };
        assert!(open.validate().is_err());
        let remote = Config {
            central: Some(SocketAddr::from(([10, 0, 0, 1], 80))),
            ..config()
        };
        assert!(remote.validate().is_err());
    }

    #[test]
    fn origins_and_verification() {
        assert!(
            Config {
                origin: "https://baylee.app".into(),
                ..config()
            }
            .validate()
            .is_ok()
        );
        assert!(
            Config {
                origin: "https://baylee.app/x".into(),
                ..config()
            }
            .validate()
            .is_err()
        );
        assert!(
            Config {
                origin: "http://example.com".into(),
                ..config()
            }
            .validate()
            .is_err()
        );
        assert!(
            Config {
                verification: Some("abc_DEF-1".into()),
                ..config()
            }
            .validate()
            .is_ok()
        );
        assert!(
            Config {
                verification: Some("a\"b".into()),
                ..config()
            }
            .validate()
            .is_err()
        );
        assert_eq!(
            config().central_site(),
            ("127.0.0.1:28792".into(), "http://127.0.0.1:28792".into())
        );
    }

    /// The browser's Baylee is offered only where the document says so in so
    /// many words; what is neither `true` nor `false` stops the start.
    #[test]
    fn the_browser_is_offered_only_when_asked_for() {
        let read = |more: &str| {
            serde_json::from_str::<Config>(&format!(
                r#"{{"listen":"127.0.0.1:1","origin":"https://baylee.app","site":"s"{more}}}"#
            ))
        };
        assert!(!read("").expect("a document").browser);
        assert!(!read(r#","browser":false"#).expect("a document").browser);
        assert!(read(r#","browser":true"#).expect("a document").browser);
        for other in [r#""true""#, "1", "null"] {
            assert!(read(&format!(r#","browser":{other}"#)).is_err(), "{other}");
        }
        assert!(!config().browser);
    }

    #[test]
    fn unknown_fields_are_refused() {
        let text =
            r#"{"listen":"127.0.0.1:1","origin":"https://baylee.app","site":"s","secret":"x"}"#;
        assert!(serde_json::from_str::<Config>(text).is_err());
        // The donation figures are Central's since 18.11.2026: the old switch
        // for asking Liberapay is unknown now, and a file with it is refused
        // (docs/operations.md says to take it out before the deploy).
        for funding in ["true", "false"] {
            let text = format!(
                r#"{{"listen":"127.0.0.1:1","origin":"https://baylee.app","site":"s","funding":{funding}}}"#
            );
            assert!(serde_json::from_str::<Config>(&text).is_err(), "{funding}");
        }
    }

    #[test]
    fn managed_baylee_website_uses_its_own_page_counter() {
        let directory = std::ffi::OsStr::new("/var/lib/baylee-app");
        let mut local = config();
        local.use_service_views(Some(directory));
        assert_eq!(local.views, None);

        let mut live = Config {
            origin: "https://baylee.app".into(),
            ..config()
        };
        live.use_service_views(Some(directory));
        assert_eq!(
            live.views,
            Some(PathBuf::from("/var/lib/baylee-app/views.json"))
        );

        let mut staging = Config {
            origin: "https://staging.home.baylee.app".into(),
            ..config()
        };
        staging.use_service_views(Some(directory));
        assert_eq!(staging.views, live.views);

        live.views = Some(PathBuf::from("/var/lib/baylee-app/other.json"));
        live.use_service_views(Some(directory));
        assert_eq!(
            live.views,
            Some(PathBuf::from("/var/lib/baylee-app/other.json"))
        );
    }
}
