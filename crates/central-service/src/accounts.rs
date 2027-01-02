//! Explicit synthetic development service; secret configuration arrives over stdin, never argv.
use super::{gateway_push::TokenKeyConfig, listeners};
use central_api::{Endpoint, Token};
use central_crypto::opaque::server::ServerKeys;
use central_http::{BROWSER_REQUEST_BYTES, BrowserOrigin, DevelopmentServer};
use central_identity::IdentityService;
use central_policy::config::Config;
use central_postgres::{AccountStore, DevConfig, LegacyStore};
use serde::Deserialize;
use std::{io::Read, process::ExitCode, sync::Arc};
use tokio::sync::watch;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a switch of the document, read by its name"
)]
struct Settings {
    #[serde(default)]
    mcp: central_http::McpConfig,
    endpoint: String,
    gateway: String,
    /// Separate loopback Tower authority; absent disables Tower identity access.
    #[serde(default)]
    tower_origin: Option<String>,
    /// Further numeric-loopback origins of the official gateway, as a live
    /// service has its compiled aliases; absent means none.
    #[serde(default)]
    gateway_aliases: Vec<String>,
    database_port: u16,
    database_user: String,
    database_name: String,
    database_password: String,
    opaque_setup: Vec<u8>,
    bridge: Token,
    /// The key that signs Central's tokens and the keys listed beside it.
    token_keys: TokenKeyConfig,
    /// A browser listener for a page served locally; absent means off.
    #[serde(default)]
    browser: Option<Browser>,
    /// The legacy store's own login on the same loopback database
    /// (`docs/accounts/native-login.md` §"Legacy login"); absent means no legacy
    /// sign-in.
    #[serde(default)]
    legacy: Option<Legacy>,
    /// A mailer on this host (`docs/accounts/email.md`), its site a numeric loopback
    /// origin; absent means no mail.
    #[serde(default)]
    mail: Option<super::mail::Mail>,
    /// The picture worker's binary (`docs/accounts/profile-pictures.md`), an
    /// absolute path, started as a child for each upload; absent means the
    /// `central-picture-worker` beside this program, when there is one.
    #[serde(default)]
    picture_worker: Option<String>,
    /// The ffmpeg the worker encodes animations with, an absolute path;
    /// absent means the worker's own default, the first of
    /// `/usr/bin/ffmpeg`, `/opt/homebrew/bin/ffmpeg` and
    /// `/usr/local/bin/ffmpeg` there is. With `libaom-av1` every animation
    /// moves, with only `libsvtav1` the opaque ones; without either,
    /// animations are kept as their stills.
    #[serde(default)]
    picture_ffmpeg: Option<String>,
    /// The assistant answers from the player's words with a development
    /// model and calls no provider (`docs/website/assistant-settings.md` §8,
    /// "Development"); absent or false calls the provider the stored
    /// settings name, which must be a public HTTPS address. The production
    /// document has no such field.
    #[serde(default)]
    assistant_fake: bool,
    /// The decks at a ranked table, as the production document's field of the
    /// same name (`docs/operations.md` §"Ranked deck titles and records");
    /// absent means off here too.
    #[serde(default)]
    ranked_table_decks: bool,
    /// Who sits in a ranked game, told to an administrator, as the production
    /// document's field of the same name (`docs/operations.md` §"The players of a
    /// ranked game in the administration"); absent means off here too.
    #[serde(default)]
    admin_ranked_players: bool,
    #[serde(default)]
    about_you: bool,
    #[serde(default)]
    #[zeroize(skip)]
    chat_media: Option<super::ChatMedia>,
    #[serde(default)]
    #[zeroize(skip)]
    call_relay: Option<super::CallRelay>,
    /// The browser's sign-in at a gateway, as the deployed service's field
    /// (`docs/operations.md` §"The browser's sign-in at a gateway"); absent
    /// means off.
    #[serde(default)]
    web_play: bool,
    /// The official gateway's page names itself to the website, as the deployed
    /// service's field of the same name; absent means that it need not.
    #[serde(default)]
    web_play_referrer: bool,
    /// Baylee's own page (`docs/accounts/page-sign-in.md`): its listener
    /// and its own numeric loopback `http` origin; absent means off.
    #[serde(default)]
    page: Option<Page>,
}

impl Settings {
    fn account_listener(&self) -> Result<(Endpoint, Config), ()> {
        let endpoint = Endpoint::development(&self.endpoint).map_err(|_| ())?;
        let listen = endpoint.origin().strip_prefix("http://").ok_or(())?;
        let config = Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", listen),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", "1056768"),
        ])
        .map_err(|_| ())?;
        Ok((endpoint, config))
    }
    fn identity_destinations(
        &self,
        identity: IdentityService,
    ) -> Result<IdentityService, central_api::Error> {
        identity
            .with_service_info(
                env!("CARGO_PKG_VERSION"),
                None,
                &[
                    ("about_you", self.about_you),
                    ("admin_ranked_players", self.admin_ranked_players),
                    ("ranked_table_decks", self.ranked_table_decks),
                    ("web_play", self.web_play),
                    ("web_play_referrer", self.web_play_referrer),
                ],
                &[
                    ("database", true),
                    ("bridge", true),
                    ("opaque_setup", true),
                    ("token_keys", true),
                    ("mcp", true),
                    ("browser", self.browser.is_some()),
                    ("page", self.page.is_some()),
                    ("pictures", self.picture_worker.is_some()),
                    ("mail", self.mail.is_some()),
                    ("legacy", self.legacy.is_some()),
                    ("tower_origin", self.tower_origin.is_some()),
                    ("call_relay", self.call_relay.is_some()),
                ],
            )
            .with_table_decks(self.ranked_table_decks)
            .with_ranked_players_shown(self.admin_ranked_players)
            .with_about_you(self.about_you)
            .with_chat_media(self.chat_media.as_ref().map(super::ChatMedia::setting))?
            .with_call_relay(self.call_relay.as_ref().map(super::CallRelay::setting))?
            .with_aliases(self.gateway_aliases.clone())?
            .with_page(self.page.as_ref().map(|page| page.origin.as_str()))?
            .with_tower(self.tower_origin.as_deref())
            .map(|identity| {
                identity
                    .with_web_play(self.web_play)
                    .with_web_play_referrer(self.web_play_referrer)
            })
    }
}

/// The development picture worker: the configured binary, or the one built
/// beside this program; none when neither is a file. `ffmpeg` is handed to
/// it on its command line.
fn picture_worker(
    configured: Option<&str>,
    ffmpeg: Option<&str>,
) -> Result<Option<central_picture::Worker>, ()> {
    let args: Vec<std::ffi::OsString> = match ffmpeg {
        Some(path) if std::path::Path::new(path).is_absolute() => {
            vec!["--ffmpeg".into(), path.into()]
        }
        Some(_) => return Err(()),
        None => Vec::new(),
    };
    if let Some(path) = configured {
        let path = std::path::PathBuf::from(path);
        if !path.is_absolute() || !path.is_file() {
            return Err(());
        }
        return Ok(Some(central_picture::Worker::program_with(path, args)));
    }
    let name = format!("central-picture-worker{}", std::env::consts::EXE_SUFFIX);
    Ok(std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(name))
        .filter(|path| path.is_file())
        .map(|path| central_picture::Worker::program_with(path, args)))
}

/// The development legacy store's role and password.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Legacy {
    database_user: String,
    database_password: String,
}

/// The development browser listener: a numeric loopback address, and the
/// page's numeric loopback `http` origin, which replaces `baylee.app`.
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct Browser {
    listen: String,
    origin: String,
}

/// The development page's listener, a numeric loopback address, and the page's
/// origin, which replaces `play.baylee.app`.
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct Page {
    listen: String,
    origin: String,
}

impl Page {
    fn config(&self) -> Result<Config, ()> {
        Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", self.listen.as_str()),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", "1056768"),
        ])
        .map_err(|_| ())
    }
}

impl Browser {
    fn config(&self) -> Result<(Config, BrowserOrigin), ()> {
        let bytes = BROWSER_REQUEST_BYTES.to_string();
        let config = Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", self.listen.as_str()),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", bytes.as_str()),
        ])
        .map_err(|_| ())?;
        Ok((
            config,
            BrowserOrigin::development(&self.origin).map_err(|_| ())?,
        ))
    }
}

/// The legacy store's login on the same loopback database, if configured.
fn legacy_config(settings: &mut Settings) -> Result<Option<DevConfig>, ()> {
    let port = settings.database_port;
    let name = settings.database_name.clone();
    settings
        .legacy
        .as_mut()
        .map(|legacy| {
            DevConfig::new(
                port,
                &legacy.database_user,
                std::mem::take(&mut legacy.database_password),
                &name,
            )
            .map_err(|_| ())
        })
        .transpose()
}

/// The legacy store, if configured; one that will not open closes the
/// account store too.
async fn legacy_store(
    store: &AccountStore,
    config: Option<DevConfig>,
) -> Result<Option<LegacyStore>, ()> {
    let Some(config) = config else {
        return Ok(None);
    };
    if let Ok(legacy) = LegacyStore::connect_dev(config).await {
        Ok(Some(legacy))
    } else {
        let _ = store.clone().close().await;
        Err(())
    }
}

pub(super) async fn run() -> ExitCode {
    if serve().await.is_ok() {
        ExitCode::SUCCESS
    } else {
        eprintln!("central: development account service rejected configuration or failed");
        ExitCode::FAILURE
    }
}

/// The configuration on standard input, at most 16 KiB.
fn read_settings() -> Result<Settings, ()> {
    // Bounded input. The invoking developer owns secure persistence/permissions of
    // this synthetic configuration; restarting must reuse the same OPAQUE setup.
    let mut bytes = Zeroizing::new(Vec::new());
    std::io::stdin()
        .lock()
        .take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > 16_384 {
        return Err(());
    }
    serde_json::from_slice(&bytes).map_err(|_| ())
}

/// The three listeners, bound, and where each is.
async fn listening(
    account: Config,
    browser: Option<(Config, BrowserOrigin)>,
    page: Option<Config>,
    page_origin: Option<&str>,
) -> Result<listeners::Listeners, ()> {
    let bind = |config| async move { DevelopmentServer::bind(config).await.map_err(|_| ()) };
    let account = bind(account).await?;
    println!(
        "central: development account listener at http://{}",
        account.local_addr()
    );
    let browser = match browser {
        Some((config, site)) => Some((bind(config).await?, site)),
        None => None,
    };
    if let Some((browser, site)) = &browser {
        println!(
            "central: development browser listener at http://{} for {}",
            browser.local_addr(),
            site.origin()
        );
    }
    let page = match page {
        Some(config) => Some(bind(config).await?),
        None => None,
    };
    if let (Some(page), Some(origin)) = (&page, page_origin) {
        println!(
            "central: development page listener at http://{} for {origin}",
            page.local_addr()
        );
    }
    Ok(listeners::Listeners {
        account,
        browser,
        page,
    })
}

async fn serve() -> Result<(), ()> {
    let mut settings = read_settings()?;
    let mcp = std::mem::take(&mut settings.mcp);
    mcp.validate().map_err(|_| ())?;
    let (endpoint, config) = settings.account_listener()?;
    let keys = ServerKeys::from_secret_bytes(&settings.opaque_setup).map_err(|_| ())?;
    let database = DevConfig::new(
        settings.database_port,
        &settings.database_user,
        std::mem::take(&mut settings.database_password),
        &settings.database_name,
    )
    .map_err(|_| ())?;
    let browser = settings.browser.as_ref().map(Browser::config).transpose()?;
    let page = settings.page.as_ref().map(Page::config).transpose()?;
    let mailer = settings
        .mail
        .as_mut()
        .map(|mail| mail.client(true))
        .transpose()?;
    let legacy = legacy_config(&mut settings)?;
    let pictures = picture_worker(
        settings.picture_worker.as_deref(),
        settings.picture_ffmpeg.as_deref(),
    )?;
    let desk = super::assistant::desk(settings.assistant_fake);
    let store = AccountStore::connect_dev(database).await.map_err(|_| ())?;
    let legacy = legacy_store(&store, legacy).await?;
    let identity = IdentityService::new(
        store.clone(),
        &endpoint,
        keys,
        &settings.bridge,
        &settings.gateway,
        settings.token_keys.keys()?,
    )
    .and_then(|identity| settings.identity_destinations(identity))
    .and_then(|identity| match &legacy {
        Some(legacy) => identity.with_legacy(legacy.clone()),
        None => Ok(identity),
    })
    .map(|identity| match mailer {
        Some(mailer) => identity.with_mailer(mailer),
        None => identity,
    })
    .map(|identity| match pictures {
        Some(worker) => identity.with_pictures(worker),
        None => identity,
    })
    .map(|identity| identity.with_assistant(desk));
    drop(settings);
    let result = async {
        let identity = Arc::new(identity.map_err(|_| ())?);
        let listeners = listening(config, browser, page, identity.page_origin()).await?;
        let (stop, _) = watch::channel(false);
        let mail = super::mail::run(identity.clone(), stop.subscribe());
        let assistant = super::assistant::run(identity.clone(), stop.subscribe());
        let interrupted = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        let (result, (), ()) = tokio::join!(
            Box::pin(listeners::accounts(
                listeners,
                mcp,
                identity,
                &endpoint,
                &stop,
                interrupted
            )),
            mail,
            assistant
        );
        result.map_err(|_| ())
    }
    .await;
    let closed = store.close().await.map_err(|_| ());
    let legacy_closed = match legacy {
        Some(legacy) => legacy.close().await.map_err(|_| ()),
        None => Ok(()),
    };
    result.and(closed).and(legacy_closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(extra: &str) -> String {
        let setup =
            serde_json::to_string(ServerKeys::generate().to_secret_bytes().as_slice()).unwrap();
        let bridge = serde_json::to_string(&[7_u8; 32]).unwrap();
        format!(
            r#"{{"endpoint":"http://127.0.0.1:28780","gateway":"http://127.0.0.1:28766","database_port":5432,"database_user":"central_runtime","database_name":"central_dev","database_password":"PRIVATE_DB_CANARY","opaque_setup":{setup},"bridge":{bridge},"token_keys":{{"active":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]}}{extra}}}"#
        )
    }

    fn parse(text: &str) -> Result<Settings, serde_json::Error> {
        serde_json::from_str(text)
    }

    #[test]
    fn the_development_model_is_asked_for_and_off_by_default() {
        assert!(!parse(&settings("")).unwrap().assistant_fake);
        assert!(
            parse(&settings(r#","assistant_fake":true"#))
                .unwrap()
                .assistant_fake
        );
        assert!(parse(&settings(r#","assistant_fake":"yes""#)).is_err());
    }

    #[test]
    fn who_sits_in_a_ranked_game_is_asked_for_and_off_by_default() {
        assert!(!parse(&settings("")).unwrap().admin_ranked_players);
        assert!(
            parse(&settings(r#","admin_ranked_players":true"#))
                .unwrap()
                .admin_ranked_players
        );
    }

    #[test]
    fn the_decks_at_a_ranked_table_are_asked_for_and_off_by_default() {
        assert!(!parse(&settings("")).unwrap().ranked_table_decks);
        assert!(
            parse(&settings(r#","ranked_table_decks":true"#))
                .unwrap()
                .ranked_table_decks
        );
    }

    #[test]
    fn the_browser_s_sign_in_at_a_gateway_is_off_by_default() {
        assert!(!parse(&settings("")).unwrap().web_play);
        assert!(parse(&settings(r#","web_play":true"#)).unwrap().web_play);
        assert!(parse(&settings(r#","web_play":"yes""#)).is_err());
    }

    #[test]
    fn the_development_page_is_off_by_default_and_on_loopback_only() {
        assert!(parse(&settings("")).unwrap().page.is_none());
        let with = |listen: &str| {
            let page =
                format!(r#","page":{{"listen":"{listen}","origin":"http://127.0.0.1:28795"}}"#);
            parse(&settings(&page))
                .unwrap()
                .page
                .as_ref()
                .unwrap()
                .config()
        };
        assert_eq!(with("127.0.0.1:28796").unwrap().listen().port(), 28_796);
        assert!(with("0.0.0.0:28796").is_err());
        assert!(parse(&settings(r#","page":{"listen":"127.0.0.1:28796"}"#)).is_err());
    }

    #[test]
    fn the_development_browser_listener_is_optional_and_loopback_only() {
        assert!(
            parse(&settings("")).unwrap().browser.is_none(),
            "absent means off"
        );
        let with = |listen: &str, origin: &str| {
            parse(&settings(&format!(
                r#","browser":{{"listen":"{listen}","origin":"{origin}"}}"#
            )))
            .unwrap()
        };
        let parsed = with("127.0.0.1:28791", "http://127.0.0.1:5173");
        let (config, site) = parsed.browser.as_ref().unwrap().config().unwrap();
        assert_eq!(config.listen().port(), 28_791);
        assert_eq!(site.origin(), "http://127.0.0.1:5173");
        let ipv6 = with("[::1]:28791", "http://[::1]:5173");
        assert_eq!(
            ipv6.browser.as_ref().unwrap().config().unwrap().1.origin(),
            "http://[::1]:5173"
        );
        for (listen, origin) in [
            ("0.0.0.0:28791", "http://127.0.0.1:5173"),
            ("127.0.0.1:28791", "https://baylee.app"),
            ("127.0.0.1:28791", "http://localhost:5173"),
            ("127.0.0.1:28791", "https://127.0.0.1:5173"),
            ("127.0.0.1:28791", "http://127.0.0.1"),
            ("127.0.0.1:28791", "http://192.168.1.2:5173"),
            ("127.0.0.1:28791", "http://127.0.0.1:5173/app"),
            ("127.0.0.1:28791", "http://user@127.0.0.1:5173"),
        ] {
            let parsed = with(listen, origin);
            assert!(
                parsed.browser.as_ref().unwrap().config().is_err(),
                "{listen} {origin}"
            );
        }
        for extra in [
            r#","browser":{"listen":"127.0.0.1:28791"}"#,
            r#","browser":{"listen":"127.0.0.1:28791","origin":"http://127.0.0.1:5173","host":"baylee.app"}"#,
        ] {
            assert!(parse(&settings(extra)).is_err(), "{extra}");
        }
    }

    #[test]
    fn the_development_mailer_is_optional_and_on_loopback_only() {
        assert!(
            parse(&settings("")).unwrap().mail.is_none(),
            "absent means no mail"
        );
        let token = "01234567".repeat(8);
        let with = |endpoint: &str, site: &str| {
            parse(&settings(&format!(
                r#","mail":{{"endpoint":"{endpoint}","site":"{site}","token":"{token}"}}"#
            )))
            .unwrap()
        };
        let mut parsed = with("http://127.0.0.1:28795", "http://127.0.0.1:5173");
        let client = parsed.mail.as_mut().unwrap().client(true).unwrap();
        assert!(!client.logo(), "no logo unless the block says so");
        let mut parsed = parse(&settings(&format!(
            r#","mail":{{"endpoint":"http://127.0.0.1:28795","site":"http://127.0.0.1:5173","token":"{token}","logo":true}}"#
        )))
        .unwrap();
        assert!(parsed.mail.as_mut().unwrap().client(true).unwrap().logo());
        for (endpoint, site) in [
            ("http://192.168.1.2:28795", "http://127.0.0.1:5173"),
            ("https://127.0.0.1:28795", "http://127.0.0.1:5173"),
            ("http://127.0.0.1:28795", "https://baylee.app"),
            ("http://127.0.0.1:28795", "http://localhost:5173"),
        ] {
            let mut parsed = with(endpoint, site);
            assert!(
                parsed.mail.as_mut().unwrap().client(true).is_err(),
                "{endpoint} {site}"
            );
        }
        for extra in [
            r#","mail":{"endpoint":"http://127.0.0.1:28795"}"#,
            r#","mail":{"endpoint":"http://127.0.0.1:28795","site":"http://127.0.0.1:5173","token":"x","from":"central@example.org"}"#,
            r#","mail":{"endpoint":"http://127.0.0.1:28795","site":"http://127.0.0.1:5173","token":"x","logo":"on"}"#,
        ] {
            assert!(parse(&settings(extra)).is_err(), "{extra}");
        }
    }
}
