//! Deployed operation: the live account service, explicit migrations,
//! appointing an administrator, the audit's sweep and secret generation. Configuration arrives over stdin, never argv
//! or the environment.
//!
//! The endpoint is always [`Endpoint::live`] and the database is reached only over
//! verified TLS ([`ServerConfig`]). A supervisor such as systemd opens the
//! operator's root-owned configuration file and hands it over as standard input,
//! so the service identity itself never needs read access to that file.
use super::opening::{open, open_accounts};
use super::{
    gateway_push::TokenKeyConfig,
    listeners::{self, Listeners},
};
use central_api::{Deployment, Endpoint, MAX_WIRE_BYTES, Token};
use central_crypto::{jwt::SigningKey, opaque::server::ServerKeys};
use central_http::{BROWSER_REQUEST_BYTES, BrowserOrigin, DevelopmentServer};
use central_identity::IdentityService;
use central_policy::config::Config;
use central_postgres::{
    AccountStore, Appointed, LegacyStore, ServerConfig, appoint_admin, connect_to_migrate,
    sweep_legacy, sweep_with,
};
use serde::Deserialize;
use std::{
    io::{IsTerminal, Read, Write},
    process::ExitCode,
    sync::Arc,
};
use tokio::sync::watch;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// Upper bound on one configuration document; the CA bundle is most of it.
pub(super) const MAX_SETTINGS: usize = 131_072;

/// The browser listener's connections at once: the policy's most. Each holds
/// at most a 64 KiB body, one address at most four of them
/// (`central_http`'s places in flight), so a stalled body takes no more than
/// its own address's share.
const BROWSER_CONNECTIONS: &str = "128";

/// The account listener's connections at once: the policy's most too. A
/// quarter of them (32) are the places of bodies that are late or larger
/// than 64 KiB, four an address (`central_http`'s boundary), so bodies that
/// are withheld leave 96 connections to requests whose small body is there,
/// and no more bodies of up to 1 MiB are in memory at once than the 32 the
/// listener's connections allowed before.
const ACCOUNT_CONNECTIONS: &str = "128";

/// One deployed database login. The address must be a loopback or private IP
/// literal and the certificate authority a PEM bundle (see [`ServerConfig`]).
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub(super) struct Database {
    host: String,
    port: u16,
    name: String,
    user: String,
    password: String,
    ca_certificate: String,
}

impl Database {
    pub(super) fn server(&mut self) -> Result<ServerConfig, ()> {
        ServerConfig::new(
            &self.host,
            self.port,
            &self.user,
            std::mem::take(&mut self.password),
            &self.name,
            std::mem::take(&mut self.ca_certificate).into_bytes(),
        )
        .map_err(|_| ())
    }
}

/// The deployed account service. There is no endpoint field: the document names a
/// deployment at most, and that one's endpoint, official gateway and every other
/// name are compiled ([`Deployment`]).
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one switch of the operator's file"
)]
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Service {
    /// Which deployment this host is; absent means live (`docs/operations.md`
    /// §"Running staging").
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
    #[serde(default)]
    mcp: central_http::McpConfig,
    listen: String,
    /// Sole trusted HTTPS Tower authority; absent disables Tower identity access.
    #[serde(default)]
    tower_origin: Option<String>,
    /// The website's browser listener; absent means off.
    #[serde(default)]
    browser: Option<Browser>,
    database: Database,
    opaque_setup: Vec<u8>,
    bridge: Token,
    /// The key that signs Central's tokens and the keys listed beside it.
    token_keys: TokenKeyConfig,
    /// The numeric address the official gateway answers at when it runs beside this service
    /// (`docs/operations.md` §"The official gateway"); absent means by its public name.
    #[serde(default)]
    official_address: Option<String>,
    /// The legacy store's own login, from the cutover until its deadline
    /// (`docs/operations.md` §"The legacy store"); absent means no legacy
    /// sign-in.
    #[serde(default)]
    legacy: Option<Legacy>,
    #[serde(default)]
    push: Option<Push>,
    /// The mailer on this host (`docs/accounts/email.md`); absent means Central
    /// sends no mail.
    #[serde(default)]
    mail: Option<super::mail::Mail>,
    #[serde(default)]
    telegram: Option<super::telegram::Config>,
    /// The picture worker's socket
    /// (`docs/accounts/profile-pictures.md`,
    /// `ops/central-picture.socket`); absent means uploads are
    /// `Unavailable`, while stored pictures are still served.
    #[serde(default)]
    pictures: Option<Pictures>,
    /// The donation platforms (`docs/operations.md` §"Donations"): absent
    /// means Liberapay's public figures and nothing else.
    #[serde(default)]
    funding: Option<super::funding::Funding>,
    /// DB-IP's "IP to Country Lite" CSV, unpacked, for the monthly country
    /// counts (`docs/operations.md` §"Countries"): an absolute path. It is
    /// also the switch: absent, nothing is looked up or counted, which is
    /// the default until the privacy notice names the counts. Given, a file
    /// that cannot be read counts every address as `ZZ`; the service starts
    /// all the same.
    #[serde(default)]
    countries: Option<String>,
    /// Whether the two players of a ranked match see each other's deck title
    /// and record (`docs/operations.md` §"Ranked deck titles and records").
    /// Absent means no: Central then refuses the request as a release without
    /// it does, and keeps no title, until the privacy notice names this.
    #[serde(default)]
    ranked_table_decks: bool,
    /// Whether an administrator is told who sits in a ranked game, with rating and
    /// deck, and sees the running match as its players do (`docs/operations.md`
    /// §"The players of a ranked game in the administration"). Absent means no,
    /// until the privacy notice names this.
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
    /// The browser's sign-in at a gateway (`docs/operations.md` §"The
    /// browser's sign-in at a gateway"); absent or false means off, and
    /// Central then refuses its requests as one that does not know them.
    #[serde(default)]
    web_play: bool,
    /// The official gateway's page names itself to the website, which then
    /// asks for no other (`docs/operations.md` §"The browser's sign-in at a
    /// gateway"); absent or false means that it need not.
    #[serde(default)]
    web_play_referrer: bool,
    /// Baylee's own page (`docs/operations.md` §"Baylee's own page"): its
    /// listener and the one origin it serves; absent means off, and Central
    /// then refuses the page's requests as one that does not know them.
    #[serde(default)]
    page: Option<Page>,
}

/// Both listeners with the country table at `path` ([`countries`]), or
/// without one, counting nothing, when no path is set.
async fn with_countries(mut listeners: Listeners, path: Option<String>) -> Listeners {
    let Some(path) = path else {
        eprintln!("central: no country table set; nothing is counted by country");
        return listeners;
    };
    let countries = countries(path).await;
    listeners.browser = listeners
        .browser
        .map(|(browser, site)| (browser.with_countries(Arc::clone(&countries)), site));
    listeners.account = listeners.account.with_countries(countries);
    listeners
}

/// The country table at `path`, read off the executor; empty, and said so
/// on standard error, where it cannot be read.
async fn countries(path: String) -> Arc<central_http::Countries> {
    let read = tokio::task::spawn_blocking(move || {
        let path = std::path::Path::new(&path);
        if path.is_absolute() {
            central_http::Countries::read(path)
        } else {
            Err(central_http::CountriesUnread::File)
        }
    })
    .await;
    match read {
        Ok(Ok(table)) => {
            eprintln!("central: country table with {} ranges", table.len());
            Arc::new(table)
        }
        Ok(Err(why)) => {
            eprintln!(
                "central: the country table was not read ({why}); every address counts as ZZ"
            );
            Arc::default()
        }
        Err(_) => {
            eprintln!("central: the country table was not read; every address counts as ZZ");
            Arc::default()
        }
    }
}

/// What the `funding` block turns on, or Liberapay alone without one. A token
/// of another shape stops the start.
fn funding(
    settings: &mut Service,
) -> Result<(central_identity::FundingSources, super::funding::Plan), ()> {
    settings.funding.as_mut().map_or_else(
        || Ok(super::funding::Funding::absent()),
        super::funding::Funding::plan,
    )
}

/// Where systemd accepts for the picture worker: an absolute path.
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct Pictures {
    socket: String,
}

impl Pictures {
    #[cfg(unix)]
    fn worker(&self) -> Result<central_picture::Worker, ()> {
        let path = std::path::PathBuf::from(&self.socket);
        if !path.is_absolute() {
            return Err(());
        }
        Ok(central_picture::Worker::socket(path))
    }

    #[cfg(not(unix))]
    fn worker(&self) -> Result<central_picture::Worker, ()> {
        let _ = self;
        Err(())
    }
}

/// Server-only persistent VAPID key, read with the other private configuration.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Push {
    vapid_key: Vec<u8>,
}

impl Push {
    fn sender(&self, deployment: Deployment) -> Result<Arc<central_push::Sender>, ()> {
        central_push::Sender::new(&self.vapid_key, deployment)
            .map(Arc::new)
            .map_err(|_| ())
    }
}

/// The legacy store's login: the `central_legacy` role, never the runtime's.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Legacy {
    database: Database,
}

/// The browser listener for the website, a numeric loopback address behind
/// the site's proxy (`docs/accounts/web-accounts.md`).
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct Browser {
    listen: String,
}

/// Baylee's own page: a numeric loopback address behind the proxy of
/// Central's name, and the page's origin, which must be the deployment's compiled
/// one ([`Deployment::play`]). It is named here so that the operator says
/// which site gets a session and a master key, and no file can say another.
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
struct Page {
    listen: String,
    origin: String,
}

/// An explicit migration run under the separate DDL login; the daily sweep,
/// the restore's steps and the imports read the same document, so it holds
/// the database and nothing else.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Migration {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
}

/// An administrator to appoint under the migrator login
/// (`docs/administration.md`): an enrolled account's username, which arrives
/// at run time so the repository names nobody.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Appoint {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
    username: String,
}

pub(super) fn read_settings() -> Result<Zeroizing<Vec<u8>>, ()> {
    let mut bytes = Zeroizing::new(Vec::new());
    std::io::stdin()
        .lock()
        .take(MAX_SETTINGS as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > MAX_SETTINGS {
        return Err(());
    }
    Ok(bytes)
}

pub(super) fn parse<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, ()> {
    serde_json::from_slice(bytes).map_err(|_| ())
}

/// Serve the live account protocol until SIGTERM/SIGINT.
pub(super) async fn run_service() -> ExitCode {
    // On the heap: the service's future holds every task it joins.
    if Box::pin(serve()).await.is_ok() {
        ExitCode::SUCCESS
    } else {
        eprintln!("central: account service rejected configuration or failed");
        ExitCode::FAILURE
    }
}

/// One [`Config`] for each listener the document names.
struct Configs {
    account: Config,
    browser: Option<Config>,
    page: Option<Config>,
}

fn listener_configs(settings: &Service) -> Result<Configs, ()> {
    let request_bytes = MAX_WIRE_BYTES.to_string();
    // The page is the whole client: its listener has the same bounds, and
    // budgets of its own.
    let client = |listen: &str| {
        Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", listen),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", request_bytes.as_str()),
            ("BAYLEE_CENTRAL_CONCURRENT_REQUESTS", ACCOUNT_CONNECTIONS),
        ])
        .map_err(|_| ())
    };
    let account = client(&settings.listen)?;
    let page = settings
        .page
        .as_ref()
        .map(|page| client(&page.listen))
        .transpose()?;
    let browser_bytes = BROWSER_REQUEST_BYTES.to_string();
    let browser = settings
        .browser
        .as_ref()
        .map(|browser| {
            Config::from_pairs([
                ("BAYLEE_CENTRAL_LISTEN", browser.listen.as_str()),
                ("BAYLEE_CENTRAL_REQUEST_BYTES", browser_bytes.as_str()),
                ("BAYLEE_CENTRAL_CONCURRENT_REQUESTS", BROWSER_CONNECTIONS),
            ])
        })
        .transpose()
        .map_err(|_| ())?;
    Ok(Configs {
        account,
        browser,
        page,
    })
}

/// The bound listeners the document names, each with its own configuration.
async fn bound(configs: Configs, deployment: Deployment) -> Result<Listeners, ()> {
    let bind = |config| async move { DevelopmentServer::bind(config).await.map_err(|_| ()) };
    Ok(Listeners {
        account: bind(configs.account).await?,
        browser: match configs.browser {
            Some(config) => Some((bind(config).await?, BrowserOrigin::of(deployment))),
            None => None,
        },
        page: match configs.page {
            Some(config) => Some(bind(config).await?),
            None => None,
        },
    })
}

/// The services outside this process the configuration names: the mailer
/// on this host and the picture worker's socket.
struct Outside {
    mailer: Option<Arc<central_mail::Client>>,
    pictures: Option<central_picture::Worker>,
}

/// A mailer that is not on loopback, a token that is none, or a picture
/// socket that is no absolute path stops the start here, before a port is
/// bound or the database is reached.
fn outside(settings: &mut Service) -> Result<Outside, ()> {
    let mailer = settings
        .mail
        .as_mut()
        .map(|mail| mail.client(false))
        .transpose()?;
    let pictures = settings
        .pictures
        .as_ref()
        .map(Pictures::worker)
        .transpose()?;
    Ok(Outside { mailer, pictures })
}

/// The identity service with what the configuration turned on: the legacy
/// sign-in, the notifications' public key, the mailer, the picture worker;
/// and the assistant's desk, which offers nothing until an administrator
/// switches it on (`docs/website/assistant-settings.md` §8).
fn composed(
    identity: IdentityService,
    legacy: Option<&LegacyStore>,
    push: Option<&central_push::Sender>,
    outside: Outside,
) -> Result<IdentityService, central_api::Error> {
    let Outside { mailer, pictures } = outside;
    let mut identity = identity.with_assistant(super::assistant::desk(false));
    if let Some(legacy) = legacy {
        identity = identity.with_legacy(legacy.clone())?;
    }
    if let Some(push) = push {
        identity = identity.with_push_key(push.public_key().into());
    }
    if let Some(mailer) = mailer {
        identity = identity.with_mailer(mailer);
    }
    if let Some(worker) = pictures {
        identity = identity.with_pictures(worker);
    }
    Ok(identity)
}

/// The identity service with the Tower authority it serves, and with the decks at
/// a ranked table, the players of a ranked game in the administration, the browser's
/// sign-in at a gateway and Baylee's own page each on or off, which the start says
/// either way.
fn scoped(
    identity: IdentityService,
    settings: &Service,
) -> Result<IdentityService, central_api::Error> {
    let on = settings.ranked_table_decks;
    println!("{}", table_decks_announced(on));
    println!("{}", web_play_announced(settings.web_play));
    if settings.web_play {
        println!("{}", referrer_announced(settings.web_play_referrer));
    }
    println!(
        "{}",
        page_announced(settings.page.as_ref().map(|page| page.origin.as_str()))
    );
    println!(
        "{}",
        ranked_players_announced(settings.admin_ranked_players)
    );
    identity
        .with_service_info(
            env!("CARGO_PKG_VERSION"),
            Some(settings.deployment),
            &[
                ("about_you", settings.about_you),
                ("admin_ranked_players", settings.admin_ranked_players),
                ("ranked_table_decks", on),
                ("web_play", settings.web_play),
                ("web_play_referrer", settings.web_play_referrer),
            ],
            &[
                ("database", true),
                ("listen", true),
                ("bridge", true),
                ("opaque_setup", true),
                ("token_keys", true),
                ("mcp", true),
                ("browser", settings.browser.is_some()),
                ("page", settings.page.is_some()),
                ("countries", settings.countries.is_some()),
                ("telegram", settings.telegram.is_some()),
                ("pictures", settings.pictures.is_some()),
                ("mail", settings.mail.is_some()),
                ("push", settings.push.is_some()),
                ("funding", settings.funding.is_some()),
                ("legacy", settings.legacy.is_some()),
                ("tower_origin", settings.tower_origin.is_some()),
                ("official_address", settings.official_address.is_some()),
                ("call_relay", settings.call_relay.is_some()),
            ],
        )
        .with_table_decks(on)
        .with_ranked_players_shown(settings.admin_ranked_players)
        .with_about_you(settings.about_you)
        .with_chat_media(settings.chat_media.as_ref().map(super::ChatMedia::setting))?
        .with_call_relay(settings.call_relay.as_ref().map(super::CallRelay::setting))?
        .with_web_play(settings.web_play)
        .with_web_play_referrer(settings.web_play_referrer)
        .with_page(settings.page.as_ref().map(|page| page.origin.as_str()))?
        .with_tower(settings.tower_origin.as_deref())
}

/// The start's line on `page`, which must not be there before the privacy notice
/// says what the page keeps. `page` is its origin.
fn page_announced(page: Option<&str>) -> String {
    page.map_or_else(
        || "central: Baylee's own page is off; its requests are refused".into(),
        |origin| format!("central: Baylee's own page at {origin} may sign accounts in"),
    )
}

/// The start's line on `ranked_table_decks`, which must not be on before the
/// privacy notice says so.
const fn table_decks_announced(on: bool) -> &'static str {
    if on {
        "central: ranked players see each other's deck title and record"
    } else {
        "central: ranked deck titles and records are off; none is kept or shown"
    }
}

/// The start's line on `admin_ranked_players`, which must not be on before the
/// privacy notice says so.
const fn ranked_players_announced(on: bool) -> &'static str {
    if on {
        "central: administrators see who plays a ranked game, with rating and deck"
    } else {
        "central: administrators are not told who plays a ranked game"
    }
}

/// The start's line on `web_play`, which must not be on before the privacy notice
/// says so.
const fn web_play_announced(on: bool) -> &'static str {
    if on {
        "central: browsers may sign in at approved gateways"
    } else {
        "central: the browser's sign-in at a gateway is off; its requests are refused"
    }
}

/// The start's line on `web_play_referrer`, which must not be on before the official
/// gateway serves a page that names itself.
const fn referrer_announced(on: bool) -> &'static str {
    if on {
        "central: the official gateway's page names itself to the website"
    } else {
        "central: the official gateway's page need not name itself to the website"
    }
}

/// What the log says at a start: where each listener is, and what the
/// configuration turned on. No value of the configuration is in it.
fn announce(
    listeners: &Listeners,
    endpoint: &Endpoint,
    legacy: bool,
    mailing: bool,
    donations: &central_identity::FundingSources,
) {
    if endpoint.deployment() == Some(Deployment::Staging) {
        println!("central: this is staging, not what players use");
    }
    println!(
        "central: account listener at http://{} for {}",
        listeners.account.local_addr(),
        endpoint.origin()
    );
    if let Some((browser, _)) = &listeners.browser {
        println!(
            "central: browser listener at http://{} for {}",
            browser.local_addr(),
            endpoint.site()
        );
    }
    if let Some(page) = &listeners.page {
        println!(
            "central: the page's listener at http://{} for {}",
            page.local_addr(),
            endpoint.deployment().map_or("", Deployment::play)
        );
    }
    if legacy {
        println!("central: legacy sign-in from the legacy store");
    }
    if mailing {
        println!("central: mail through the mailer on this host");
    }
    println!("{}", super::funding::announced(donations));
}

/// The endpoint of the document's deployment, once every address the operator
/// names is one that deployment may have, and no old password can be asked for
/// where there is no legacy move. Anything else stops the start here: before a
/// port is bound, a key is used or the database is reached.
fn placed(settings: &Service) -> Result<Endpoint, ()> {
    let endpoint = Endpoint::from(settings.deployment);
    if settings.legacy.is_some() && !endpoint.has_legacy_move() {
        return Err(());
    }
    if let Some(origin) = &settings.tower_origin {
        central_api::gateway::validate_origin(origin, false).map_err(|_| ())?;
        if origin == endpoint.origin() || !endpoint.takes_tower(origin) {
            return Err(());
        }
    }
    if let Some(page) = &settings.page
        && page.origin != settings.deployment.play()
    {
        return Err(());
    }
    if let Some(mail) = &settings.mail
        && !endpoint.takes_site(mail.site())
    {
        return Err(());
    }
    Ok(endpoint)
}

fn push_sender(settings: &Service) -> Result<Option<Arc<central_push::Sender>>, ()> {
    let push = settings.push.as_ref();
    push.map(|push| push.sender(settings.deployment))
        .transpose()
}

fn official_pin(settings: &Service) -> Result<Option<central_outbound::Pin>, ()> {
    super::gateway_push::official_pin(settings.official_address.as_deref(), settings.deployment)
}

/// The legacy store, where the document has one. `store` is closed if it does
/// not open.
async fn old_accounts(
    config: Option<ServerConfig>,
    store: &AccountStore,
) -> Result<Option<LegacyStore>, ()> {
    let Some(config) = config else {
        return Ok(None);
    };
    if let Ok(legacy) = LegacyStore::connect(config).await {
        return Ok(Some(legacy));
    }
    let _ = store.clone().close().await;
    Err(())
}

async fn serve() -> Result<(), ()> {
    let bytes = read_settings()?;
    let mut settings: Service = parse(&bytes)?;
    drop(bytes);
    let endpoint = placed(&settings)?;
    let push = push_sender(&settings)?;
    let telegram = settings
        .telegram
        .as_mut()
        .map(super::telegram::Config::take)
        .transpose()?;
    let outside = outside(&mut settings)?;
    let (donations, plan) = funding(&mut settings)?;
    // A signing key that does not restore stops the start here too.
    let tokens = settings.token_keys.keys()?;
    let configs = listener_configs(&settings)?;
    let mcp = std::mem::take(&mut settings.mcp);
    mcp.validate().map_err(|_| ())?;
    let keys = ServerKeys::from_secret_bytes(&settings.opaque_setup).map_err(|_| ())?;
    let official = official_pin(&settings)?;
    let database = settings.database.server()?;
    let legacy = settings
        .legacy
        .as_mut()
        .map(|legacy| legacy.database.server())
        .transpose()?;
    // Bind before connecting: a taken port fails fast without touching the database.
    let listeners = with_countries(
        bound(configs, settings.deployment).await?,
        settings.countries.clone(),
    )
    .await;
    let store = open_accounts(database, settings.deployment).await?;
    let legacy = old_accounts(legacy, &store).await?;
    let mailing = outside.mailer.is_some();
    let identity = IdentityService::new(
        store.clone(),
        &endpoint,
        keys,
        &settings.bridge,
        settings.deployment.gateway(),
        tokens,
    )
    .and_then(|identity| scoped(identity, &settings))
    .and_then(|identity| composed(identity, legacy.as_ref(), push.as_deref(), outside))
    .map(|identity| identity.with_funding(donations))
    .map_err(|_| ());
    drop(settings);
    let result = async {
        let identity = Arc::new(identity?);
        announce(&listeners, &endpoint, legacy.is_some(), mailing, &donations);
        let (stop, _) = watch::channel(false);
        let mail = super::mail::run(identity.clone(), stop.subscribe());
        let funding = super::funding::run(identity.clone(), plan, stop.subscribe());
        let assistant = super::assistant::run(identity.clone(), stop.subscribe());
        let revocations = super::gateway_push::run(identity.clone(), official, stop.subscribe());
        if push.is_some() {
            store
                .announce_release(env!("CARGO_PKG_VERSION"))
                .await
                .map_err(|_| ())?;
        }
        store
            .telegram_start(
                telegram.as_ref().map(|bot| bot.id),
                env!("CARGO_PKG_VERSION"),
            )
            .await
            .map_err(|_| ())?;
        let (result, (), (), (), (), (), ()) = tokio::join!(
            Box::pin(listeners::accounts(
                listeners,
                mcp,
                identity.clone(),
                &endpoint,
                &stop,
                shutdown()
            )),
            super::push::run(store.clone(), push, stop.subscribe(), &identity),
            super::telegram::run(store.clone(), telegram, stop.subscribe(), &identity),
            revocations,
            mail,
            funding,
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

/// Read a service document as [`serve`] would, and connect to nothing. Whatever would stop the
/// service from starting stops this.
fn configured(bytes: &[u8]) -> Result<(), ()> {
    let mut settings: Service = parse(bytes)?;
    if let Some(media) = &settings.chat_media {
        let (root, limits) = media.setting();
        if !root.is_absolute() || !limits.valid() {
            return Err(());
        }
    }
    if let Some(relay) = &settings.call_relay
        && !relay.setting().valid()
    {
        return Err(());
    }
    settings.mcp.validate().map_err(|_| ())?;
    placed(&settings)?;
    push_sender(&settings)?;
    settings
        .telegram
        .as_mut()
        .map(super::telegram::Config::take)
        .transpose()?;
    outside(&mut settings)?;
    funding(&mut settings)?;
    listener_configs(&settings)?;
    ServerKeys::from_secret_bytes(&settings.opaque_setup).map_err(|_| ())?;
    official_pin(&settings)?;
    settings.token_keys.keys()?;
    settings.database.server()?;
    if let Some(legacy) = settings.legacy.as_mut() {
        legacy.database.server()?;
    }
    Ok(())
}

/// Whether this build can start under the document on standard input. The installer asks
/// before it stops anything: found out after a migration, no earlier binary would start either.
pub(super) fn run_check() -> ExitCode {
    if read_settings().and_then(|bytes| configured(&bytes)).is_ok() {
        println!("central: configuration accepted");
        ExitCode::SUCCESS
    } else {
        eprintln!("central: invalid configuration");
        ExitCode::FAILURE
    }
}

/// The two store logins alone. No listener, signing keys, background jobs
/// or release announcement. Connecting checks the pending store as well.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckDatabase {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    deployment: Deployment,
    legacy: Database,
}

pub(super) async fn check_database() -> ExitCode {
    if checked_database().await.is_ok() {
        println!("central: database accepted");
        ExitCode::SUCCESS
    } else {
        eprintln!("central: database check failed");
        ExitCode::FAILURE
    }
}

async fn checked_database() -> Result<(), ()> {
    let mut settings: CheckDatabase = parse(&read_settings()?)?;
    let accounts = open_accounts(settings.database.server()?, settings.deployment).await?;
    let read = accounts.registration_open().await;
    accounts.close().await.map_err(|_| ())?;
    read.map_err(|_| ())?;
    let legacy = LegacyStore::connect(settings.legacy.server()?)
        .await
        .map_err(|_| ())?;
    let read = legacy.candidate("trialabsent").await;
    legacy.close().await.map_err(|_| ())?;
    read.map(|_| ()).map_err(|_| ())
}

/// Apply pending migrations once, under the migration login, then exit.
pub(super) async fn run_migration() -> ExitCode {
    if migrate().await.is_ok() {
        println!("central: migrations applied");
        ExitCode::SUCCESS
    } else {
        eprintln!("central: migration rejected configuration or failed");
        ExitCode::FAILURE
    }
}

async fn migrate() -> Result<(), ()> {
    let bytes = read_settings()?;
    let mut settings: Migration = parse(&bytes)?;
    drop(bytes);
    let database = settings.database.server()?;
    let deployment = settings.deployment;
    drop(settings);
    let db = connect_to_migrate(database).await.map_err(|_| ())?;
    let applied = central_migration::apply_for(&db, deployment)
        .await
        .map_err(|_| ());
    let closed = db.close().await.map_err(|_| ());
    applied.and(closed)
}

/// Appoint an enrolled account as an administrator: the first one, and the
/// way back in when none can sign in. Again is no error.
pub(super) async fn run_appoint_admin() -> ExitCode {
    match appoint().await {
        Ok(Appointed::Appointed) => {
            eprintln!("central: administrator appointed");
            ExitCode::SUCCESS
        }
        Ok(Appointed::Already) => {
            eprintln!("central: already an administrator; nothing changed");
            ExitCode::SUCCESS
        }
        Err(()) => {
            eprintln!(
                "central: appointment rejected configuration, found no enrolled account of that name, or failed"
            );
            ExitCode::FAILURE
        }
    }
}

async fn appoint() -> Result<Appointed, ()> {
    let bytes = read_settings()?;
    let mut settings: Appoint = parse(&bytes)?;
    drop(bytes);
    let database = settings.database.server()?;
    let db = open(database, settings.deployment).await.map_err(|_| ())?;
    let appointed = appoint_admin(&db, &settings.username).await.map_err(|_| ());
    let closed = db.close().await.map_err(|_| ());
    let appointed = appointed?;
    closed?;
    Ok(appointed)
}

/// Delete audit events older than three years, expired reset codes, expired
/// pairings, reports past their retention, e-mail addresses whose code is
/// over, closed ranked queue tickets older than a day and what the legacy
/// store no longer needs under the migrator login, which a daily timer runs
/// (`docs/operations.md`).
/// The daily sweep; with `activity`, as `--sweep-and-count-stdin`, it also
/// counts active people for the administration's statistics (migration
/// 000069), which the operator turns on only once the privacy notice names
/// the counts (`docs/operations.md` §"Administration").
pub(super) async fn run_sweep(activity: bool) -> ExitCode {
    if let Ok((swept, legacy)) = swept(activity).await {
        eprintln!(
            "central: {} audit events older than three years, {} expired reset codes, {} expired pairings and {} reports past their retention deleted",
            swept.events, swept.codes, swept.pairings, swept.reports
        );
        eprintln!(
            "central: {} e-mail addresses whose code was over deleted",
            swept.addresses
        );
        eprintln!(
            "central: {} donations older than {} days added to their sums and deleted",
            swept.donations,
            central_postgres::donations::DONATION_DAYS
        );
        eprintln!(
            "central: {} closed ranked queue tickets older than {} hours deleted",
            swept.tickets,
            central_postgres::CLOSED_TICKET_HOURS
        );
        eprintln!(
            "central: today's activity {}, and {} activity counts older than {} months deleted",
            if activity {
                "counted"
            } else {
                "not counted (the sweep runs without counting)"
            },
            swept.activity,
            central_postgres::ACTIVITY_MONTHS
        );
        eprintln!(
            "central: {} country counts older than {} months deleted",
            swept.countries,
            central_api::admin::countries::MONTHS
        );
        eprintln!(
            "central: {} ended browser sessions at gateways deleted",
            swept.plays
        );
        eprintln!(
            "central: {} ended sessions of Baylee's own page deleted",
            swept.pages
        );
        eprintln!(
            "central: {} devices that no longer sign in deleted",
            swept.devices
        );
        eprintln!(
            "central: {} moved and {} expired legacy accounts and {} unused legacy reservations deleted",
            legacy.moved, legacy.expired, legacy.reservations
        );
        ExitCode::SUCCESS
    } else {
        eprintln!("central: sweep rejected configuration or failed");
        ExitCode::FAILURE
    }
}

async fn swept(
    activity: bool,
) -> Result<(central_postgres::Swept, central_postgres::LegacySwept), ()> {
    let bytes = read_settings()?;
    let mut settings: Migration = parse(&bytes)?;
    drop(bytes);
    let database = settings.database.server()?;
    let deployment = settings.deployment;
    drop(settings);
    let counting = central_postgres::Counting { activity };
    let db = open(database, deployment).await.map_err(|_| ())?;
    let swept = sweep_with(&db, counting).await.map_err(|_| ());
    let legacy = match swept {
        Ok(_) => sweep_legacy(&db).await.map_err(|_| ()),
        Err(()) => Err(()),
    };
    let closed = db.close().await.map_err(|_| ());
    let swept = swept?;
    let legacy = legacy?;
    closed?;
    Ok((swept, legacy))
}

/// What `--rerank-stdin` takes: the migration document, and whether to
/// write; without `apply` it is a dry run.
#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Reranking {
    database: Database,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    #[zeroize(skip)]
    deployment: Deployment,
    #[serde(default)]
    #[zeroize(skip)]
    apply: bool,
}

/// Give every placed ranked record the rank the rule of the day gives it
/// (`docs/gateways/ranked.md` §"Progress and deck edits"; once after the rule changed
/// on 28.11.2026), under the migrator login. Each record the rule places
/// elsewhere goes to standard output as one tab-separated line: track,
/// format, season, account, Elo, games, league.division stored and under the
/// rule. Standard error says how many, how many higher, and whether they
/// were written or it was a dry run.
pub(super) async fn run_rerank() -> ExitCode {
    let Ok((changes, applied)) = reranked().await else {
        eprintln!("central: re-ranking rejected configuration or failed; nothing written");
        return ExitCode::FAILURE;
    };
    let mut stdout = std::io::stdout().lock();
    if changes
        .iter()
        .try_for_each(|c| {
            writeln!(
                stdout,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}.{}\t{}.{}",
                c.track,
                c.format,
                c.season,
                c.account,
                c.elo,
                c.games,
                c.before.0,
                c.before.1,
                c.after.0,
                c.after.1
            )
        })
        .and_then(|()| stdout.flush())
        .is_err()
    {
        eprintln!("central: re-ranking output failed");
        return ExitCode::FAILURE;
    }
    let players = changes.iter().filter(|c| c.track == "player").count();
    let higher = changes.iter().filter(|c| c.promoted()).count();
    eprintln!(
        "central: {players} player and {} deck ranks the rule places elsewhere, {higher} higher and {} lower; {}",
        changes.len() - players,
        changes.len() - higher,
        if applied {
            "written"
        } else {
            "dry run, nothing written"
        }
    );
    ExitCode::SUCCESS
}

async fn reranked() -> Result<(Vec<central_postgres::Rerank>, bool), ()> {
    let bytes = read_settings()?;
    let mut settings: Reranking = parse(&bytes)?;
    drop(bytes);
    let apply = settings.apply;
    let database = settings.database.server()?;
    let deployment = settings.deployment;
    drop(settings);
    let db = open(database, deployment).await.map_err(|_| ())?;
    let changes = central_postgres::rerank(&db, apply).await.map_err(|_| ());
    let closed = db.close().await.map_err(|_| ());
    let changes = changes?;
    closed?;
    Ok((changes, apply))
}

/// Write a fresh OPAQUE setup and bridge credential as one JSON document.
/// Refuses a terminal: the secrets belong in a file the operator redirects to.
pub(super) fn generate_secrets() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    if stdout.is_terminal() {
        eprintln!("central: refusing to print secrets to a terminal; redirect to a 0600 file");
        return ExitCode::FAILURE;
    }
    let Ok(document) = secrets_document() else {
        eprintln!("central: secret generation failed");
        return ExitCode::FAILURE;
    };
    if stdout
        .write_all(document.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        eprintln!("central: secret output failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn secrets_document() -> Result<Zeroizing<String>, ()> {
    let setup = ServerKeys::generate().to_secret_bytes();
    let bridge = Token::generate().map_err(|_| ())?.to_secret_bytes();
    let mut text = Zeroizing::new(String::with_capacity(1024));
    text.push_str("{\"opaque_setup\":");
    push_bytes(&mut text, &setup);
    text.push_str(",\"bridge\":");
    push_bytes(&mut text, bridge.as_slice());
    text.push_str(",\"token_keys\":{\"active\":");
    push_bytes(
        &mut text,
        SigningKey::generate_seed().map_err(|_| ())?.as_slice(),
    );
    text.push_str(",\"published\":[]},\"push\":{\"vapid_key\":");
    push_bytes(
        &mut text,
        &central_push::Sender::generate_key().map_err(|_| ())?,
    );
    text.push_str("}}\n");
    Ok(text)
}

/// Write one new signing key for a rotation: its seed for `token_keys.active`, and its public
/// half for `token_keys.published`, listed before it signs.
pub(super) fn generate_token_key() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    if stdout.is_terminal() {
        eprintln!("central: refusing to print secrets to a terminal; redirect to a 0600 file");
        return ExitCode::FAILURE;
    }
    let Ok(document) = token_key_document() else {
        eprintln!("central: secret generation failed");
        return ExitCode::FAILURE;
    };
    if stdout
        .write_all(document.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        eprintln!("central: secret output failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn token_key_document() -> Result<Zeroizing<String>, ()> {
    let seed = SigningKey::generate_seed().map_err(|_| ())?;
    let public = SigningKey::from_seed(&seed).public().to_bytes();
    let mut text = Zeroizing::new(String::with_capacity(512));
    text.push_str("{\"seed\":");
    push_bytes(&mut text, seed.as_slice());
    text.push_str(",\"public\":");
    push_bytes(&mut text, &public);
    text.push_str("}\n");
    Ok(text)
}

/// A JSON byte array, written without intermediate unzeroized buffers.
fn push_bytes(text: &mut String, bytes: &[u8]) {
    use std::fmt::Write as _;
    text.push('[');
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 {
            text.push(',');
        }
        let _ = write!(text, "{byte}");
    }
    text.push(']');
}

/// Resolves on SIGTERM (a supervisor's stop) or Ctrl-C. Signal registration
/// failure resolves at once, closing the listener rather than hanging.
async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let Ok(mut terminate) = signal(SignalKind::terminate()) else {
            return;
        };
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(test)]
mod tests {
    mod deployments;

    use super::*;

    const CA: &str = "-----BEGIN CERTIFICATE-----\\nMIIB\\n-----END CERTIFICATE-----\\n";

    fn database() -> String {
        format!(
            r#"{{"host":"127.0.0.1","port":5432,"name":"baylee_central","user":"central_runtime","password":"PRIVATE_DB_CANARY","ca_certificate":"{CA}"}}"#
        )
    }

    fn service(extra: &str) -> String {
        let setup = ServerKeys::generate().to_secret_bytes();
        let setup = serde_json::to_string(setup.as_slice()).unwrap();
        let bridge = serde_json::to_string(&[7_u8; 32]).unwrap();
        format!(
            r#"{{"listen":"127.0.0.1:28790","database":{},"opaque_setup":{setup},"bridge":{bridge},"token_keys":{{"active":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7]}}{extra}}}"#,
            database()
        )
    }

    #[test]
    fn a_service_document_parses_and_yields_a_verified_tls_database() {
        let mut settings: Service = parse(service("").as_bytes()).unwrap();
        assert_eq!(settings.listen, "127.0.0.1:28790");
        assert!(ServerKeys::from_secret_bytes(&settings.opaque_setup).is_ok());
        assert!(settings.database.server().is_ok());
        // The secrets are moved out, not copied, into the connector.
        assert_eq!(settings.database.password, "");
        assert_eq!(settings.database.ca_certificate, "");
    }

    #[test]
    fn chat_files_need_an_explicit_setting_with_valid_limits() {
        let off: Service = parse(service("").as_bytes()).unwrap();
        assert!(off.chat_media.is_none());
        let on: Service = parse(service(r#","chat_media":{}"#).as_bytes()).unwrap();
        let (root, limits) = on.chat_media.as_ref().unwrap().setting();
        assert_eq!(
            root,
            std::path::Path::new("/opt/baylee-central/state/chat-media")
        );
        assert_eq!(limits.floor_bytes, 1 << 30);
        assert!(
            configured(service(r#","chat_media":{"limits":{"seconds":60}}"#).as_bytes()).is_ok()
        );
        for extra in [
            r#","chat_media":true"#,
            r#","chat_media":{"directory":"relative"}"#,
            r#","chat_media":{"limits":{"seconds":61}}"#,
            r#","chat_media":{"limits":{"unknown":1}}"#,
        ] {
            assert!(configured(service(extra).as_bytes()).is_err());
        }
    }

    #[test]
    fn the_call_relay_needs_addresses_that_clients_can_reach() {
        let off: Service = parse(service("").as_bytes()).unwrap();
        assert!(off.call_relay.is_none());
        for extra in [
            r#","call_relay":{"listen":["203.0.113.7:3478","[2001:db8::7]:3478"]}"#,
            r#","call_relay":{"listen":["0.0.0.0:3478"],"public":["203.0.113.7:3478"]}"#,
        ] {
            assert!(configured(service(extra).as_bytes()).is_ok(), "{extra}");
        }
        for extra in [
            r#","call_relay":true"#,
            r#","call_relay":{}"#,
            r#","call_relay":{"listen":[]}"#,
            r#","call_relay":{"listen":["relay.example.org:3478"]}"#,
            r#","call_relay":{"listen":["0.0.0.0:3478"]}"#,
            r#","call_relay":{"listen":["203.0.113.7:3478"],"port":1}"#,
        ] {
            assert!(configured(service(extra).as_bytes()).is_err(), "{extra}");
        }
    }

    /// The browser's sign-in at a gateway is off until the operator says so.
    #[test]
    fn the_browser_s_sign_in_at_a_gateway_is_off_unless_turned_on() {
        for (extra, on) in [
            ("", false),
            (r#","web_play":false"#, false),
            (r#","web_play":true"#, true),
        ] {
            let settings: Service = parse(service(extra).as_bytes()).unwrap();
            assert_eq!(settings.web_play, on, "{extra}");
        }
        assert_ne!(web_play_announced(true), web_play_announced(false));
        for extra in [
            r#","web_play":"on""#,
            r#","web_play":1"#,
            r#","web_play":null"#,
        ] {
            assert!(
                parse::<Service>(service(extra).as_bytes()).is_err(),
                "{extra}"
            );
        }
    }

    #[test]
    fn tower_configuration_requires_a_distinct_canonical_https_origin() {
        assert!(configured(service("").as_bytes()).is_ok());
        assert!(
            configured(service(r#","tower_origin":"https://tower.example.invalid""#).as_bytes())
                .is_ok()
        );
        for origin in [
            "http://127.0.0.1:29871",
            "https://central.baylee.app",
            "https://user@tower.example.invalid",
            "https://tower.example.invalid/path",
            "https://tower.example.invalid/",
        ] {
            let extra = format!(r#","tower_origin":"{origin}""#);
            assert!(configured(service(&extra).as_bytes()).is_err());
        }
    }

    #[test]
    fn development_shaped_or_extended_documents_are_rejected() {
        // The development launcher's fields name a selectable endpoint and a
        // loopback-only database; neither exists in production.
        for extra in [
            r#","endpoint":"http://127.0.0.1:9000""#,
            r#","gateway":"https://gateway.baylee.app""#,
            r#","gateway_aliases":["https://gateway.baylee.app"]"#,
            r#","database_port":5432"#,
            r#","sslmode":"disable""#,
            // the development model answers without a provider
            r#","assistant_fake":true"#,
            r#","assistant_fake":false"#,
        ] {
            assert!(
                parse::<Service>(service(extra).as_bytes()).is_err(),
                "{extra}"
            );
        }
        let missing = service("").replace(r#""listen":"127.0.0.1:28790","#, "");
        assert!(parse::<Service>(missing.as_bytes()).is_err());
        let plaintext = database().replace(&format!(r#","ca_certificate":"{CA}""#), "");
        assert_ne!(plaintext, database());
        assert!(parse::<Database>(plaintext.as_bytes()).is_err());
    }

    #[test]
    fn a_migration_document_takes_only_its_database() {
        let document = format!(r#"{{"database":{}}}"#, database());
        let mut settings: Migration = parse(document.as_bytes()).unwrap();
        assert!(settings.database.server().is_ok());
        let extended = format!(r#"{{"database":{},"opaque_setup":[1]}}"#, database());
        assert!(parse::<Migration>(extended.as_bytes()).is_err());
    }

    #[test]
    fn the_browser_listener_is_optional_and_loopback_only() {
        let settings: Service = parse(service("").as_bytes()).unwrap();
        assert!(settings.browser.is_none(), "absent means off");
        let settings: Service =
            parse(service(r#","browser":{"listen":"127.0.0.1:28791"}"#).as_bytes()).unwrap();
        let listen = settings.browser.as_ref().unwrap().listen.clone();
        let config = |listen: &str| {
            Config::from_pairs([
                ("BAYLEE_CENTRAL_LISTEN", listen),
                ("BAYLEE_CENTRAL_REQUEST_BYTES", "65536"),
            ])
        };
        assert_eq!(config(&listen).unwrap().listen().port(), 28_791);
        for listen in ["0.0.0.0:28791", "192.168.1.2:28791", "baylee.app:443"] {
            assert!(config(listen).is_err(), "{listen}");
        }
        // The deployed listeners both take the policy's most connections.
        let configs = listener_configs(&settings).unwrap();
        let (native, browser) = (configs.account, configs.browser.unwrap());
        assert!(configs.page.is_none());
        assert_eq!(browser.concurrent_requests().get(), 128);
        assert_eq!(browser.request_bytes().get(), BROWSER_REQUEST_BYTES);
        assert_eq!(native.concurrent_requests().get(), 128);
        assert_eq!(native.request_bytes().get(), MAX_WIRE_BYTES);
        for extra in [
            r#","browser":{"listen":"127.0.0.1:28791","origin":"https://evil.example"}"#,
            r#","browser":{}"#,
            r#","browser":"127.0.0.1:28791""#,
        ] {
            assert!(
                parse::<Service>(service(extra).as_bytes()).is_err(),
                "{extra}"
            );
        }
    }

    #[test]
    fn baylee_s_own_page_is_off_unless_its_one_origin_is_named() {
        let settings: Service = parse(service("").as_bytes()).unwrap();
        assert!(settings.page.is_none(), "absent means off");
        let on = page_announced(Some("https://play.baylee.app"));
        assert_eq!(
            on,
            "central: Baylee's own page at https://play.baylee.app may sign accounts in"
        );
        assert_ne!(on, page_announced(None));
        let page = |listen: &str, origin: &str| {
            format!(r#","page":{{"listen":"{listen}","origin":"{origin}"}}"#)
        };
        let ours = page("127.0.0.1:28796", "https://play.baylee.app");
        assert!(configured(service(&ours).as_bytes()).is_ok());
        let settings: Service = parse(service(&ours).as_bytes()).unwrap();
        let listener = listener_configs(&settings).unwrap().page.unwrap();
        assert_eq!(listener.listen().port(), 28_796);
        assert_eq!(listener.request_bytes().get(), MAX_WIRE_BYTES);
        assert_eq!(listener.concurrent_requests().get(), 128);
        for wrong in [
            page("0.0.0.0:28796", "https://play.baylee.app"),
            page("play.baylee.app:443", "https://play.baylee.app"),
            page("127.0.0.1:28796", "https://play.baylee.app/"),
            page("127.0.0.1:28796", "http://play.baylee.app"),
            page("127.0.0.1:28796", "https://baylee.app"),
            page("127.0.0.1:28796", "https://play.example"),
            page("127.0.0.1:28796", "*"),
            r#","page":{"listen":"127.0.0.1:28796"}"#.into(),
            r#","page":{"origin":"https://play.baylee.app"}"#.into(),
            r#","page":true"#.into(),
        ] {
            assert!(configured(service(&wrong).as_bytes()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_mailer_is_optional_and_on_loopback_only() {
        let settings: Service = parse(service("").as_bytes()).unwrap();
        assert!(settings.mail.is_none(), "absent means no mail");
        let token = "01234567".repeat(8);
        let with = |endpoint: &str, site: &str| {
            let mail =
                format!(r#","mail":{{"endpoint":"{endpoint}","site":"{site}","token":"{token}"}}"#);
            parse::<Service>(service(&mail).as_bytes()).unwrap()
        };
        let mut settings = with("http://127.0.0.1:28795", "https://baylee.app");
        let client = settings.mail.as_mut().unwrap().client(false).unwrap();
        assert!(!client.logo(), "no logo unless the block says so");
        // The logo, once the mailer that attaches it is deployed.
        let mail = format!(
            r#","mail":{{"endpoint":"http://127.0.0.1:28795","site":"https://baylee.app","token":"{token}","logo":true}}"#
        );
        let mut settings = parse::<Service>(service(&mail).as_bytes()).unwrap();
        assert!(
            settings
                .mail
                .as_mut()
                .unwrap()
                .client(false)
                .unwrap()
                .logo()
        );
        // Refused when the service starts: a mailer anywhere else, a site
        // that is no HTTPS origin.
        for (endpoint, site) in [
            ("https://127.0.0.1:28795", "https://baylee.app"),
            ("http://192.168.1.2:28795", "https://baylee.app"),
            ("http://mailer.example.org:28795", "https://baylee.app"),
            ("http://localhost:28795", "https://baylee.app"),
            ("http://127.0.0.1:28795", "http://127.0.0.1:5173"),
            ("http://127.0.0.1:28795", "https://baylee.app/en"),
        ] {
            let mut settings = with(endpoint, site);
            assert!(
                settings.mail.as_mut().unwrap().client(false).is_err(),
                "{endpoint} {site}"
            );
        }
        for extra in [
            r#","mail":{}"#,
            r#","mail":"http://127.0.0.1:28795""#,
            r#","mail":{"endpoint":"http://127.0.0.1:28795","site":"https://baylee.app"}"#,
            r#","mail":{"endpoint":"http://127.0.0.1:28795","site":"https://baylee.app","token":"x","smtp":"mail.example.org"}"#,
            r#","mail":{"endpoint":"http://127.0.0.1:28795","site":"https://baylee.app","token":"x","logo":"true"}"#,
        ] {
            assert!(
                parse::<Service>(service(extra).as_bytes()).is_err(),
                "{extra}"
            );
        }
    }

    #[test]
    fn the_donations_block_is_optional_and_its_tokens_are_checked_at_the_start() {
        let mut settings: Service = parse(service("").as_bytes()).unwrap();
        assert!(settings.funding.is_none(), "absent means Liberapay alone");
        let (sources, _) = funding(&mut settings).unwrap();
        assert!(sources.liberapay && !sources.github && sources.kofi.is_none());
        let block = r#","funding":{"github":{"token":"synthetic-github-token-0123456789"},"kofi":{"token":"synthetic-kofi-verification-token","record":true}}"#;
        assert!(configured(service(block).as_bytes()).is_ok());
        let mut settings: Service = parse(service(block).as_bytes()).unwrap();
        let (sources, _) = funding(&mut settings).unwrap();
        assert!(sources.github && sources.kofi.is_some_and(|kofi| kofi.record));
        // Each would stop the service: found out before anything is stopped.
        for extra in [
            r#","funding":{"github":{"token":"short"}}"#,
            r#","funding":{"kofi":{"token":"a token with spaces"}}"#,
            r#","funding":{"kofi":{}}"#,
            r#","funding":{"patreon":{"token":"synthetic-patreon-token-01234"}}"#,
            r#","funding":true"#,
        ] {
            assert!(configured(service(extra).as_bytes()).is_err(), "{extra}");
        }
    }

    #[test]
    fn an_appointment_takes_a_username_and_its_database_only() {
        let appoint =
            |extra: &str| format!(r#"{{"database":{},"username":"Owner"{extra}}}"#, database());
        let mut settings: Appoint = parse(appoint("").as_bytes()).unwrap();
        assert_eq!(settings.username, "Owner");
        assert!(settings.database.server().is_ok());
        for extra in [
            r#","admin":true"#,
            r#","role":"admin""#,
            r#","account":[1]"#,
        ] {
            assert!(
                parse::<Appoint>(appoint(extra).as_bytes()).is_err(),
                "{extra}"
            );
        }
        let without = appoint("").replace(r#","username":"Owner""#, "");
        assert!(parse::<Appoint>(without.as_bytes()).is_err());
        // The sweep takes the migration document, nothing else.
        let sweep = format!(r#"{{"database":{}}}"#, database());
        assert!(parse::<Migration>(sweep.as_bytes()).is_ok());
        let longer = format!(r#"{{"database":{},"years":1}}"#, database());
        assert!(parse::<Migration>(longer.as_bytes()).is_err());
        // The re-ranking takes it too, and whether to write: a dry run unless told.
        let dry = parse::<Reranking>(sweep.as_bytes()).expect("the migration document");
        assert!(!dry.apply);
        let apply = format!(r#"{{"database":{},"apply":true}}"#, database());
        assert!(parse::<Reranking>(apply.as_bytes()).expect("apply").apply);
        let odd = format!(r#"{{"database":{},"apply":"yes"}}"#, database());
        assert!(parse::<Reranking>(odd.as_bytes()).is_err());
        assert!(parse::<Reranking>(longer.as_bytes()).is_err());
    }

    /// The owner approves the privacy notice first: a document that does not
    /// say otherwise, the one deployed today among them, leaves it off.
    #[test]
    fn the_decks_at_a_ranked_table_are_off_until_the_operator_says_so() {
        let read = |extra: &str| parse::<Service>(service(extra).as_bytes());
        assert!(!read("").unwrap().ranked_table_decks);
        assert!(
            !read(r#","ranked_table_decks":false"#)
                .unwrap()
                .ranked_table_decks
        );
        assert!(
            read(r#","ranked_table_decks":true"#)
                .unwrap()
                .ranked_table_decks
        );
        for odd in [
            r#","ranked_table_decks":"true""#,
            r#","ranked_table_decks":null"#,
            r#","ranked_table_decks":1"#,
        ] {
            assert!(read(odd).is_err(), "{odd}");
        }
        assert!(configured(service(r#","ranked_table_decks":true"#).as_bytes()).is_ok());
        assert_ne!(table_decks_announced(true), table_decks_announced(false));
    }

    /// As above, for the page of the official gateway.
    #[test]
    fn a_page_need_not_name_itself_until_the_operator_says_so() {
        let read = |extra: &str| {
            parse::<Service>(service(extra).as_bytes()).map(|read| read.web_play_referrer)
        };
        assert_eq!(read("").ok(), Some(false));
        assert_eq!(read(r#","web_play_referrer":false"#).ok(), Some(false));
        assert_eq!(read(r#","web_play_referrer":true"#).ok(), Some(true));
        for odd in [r#""true""#, "null", "1"] {
            let odd = format!(r#","web_play_referrer":{odd}"#);
            assert!(read(&odd).is_err(), "{odd}");
        }
        assert_ne!(referrer_announced(true), referrer_announced(false));
    }

    /// As above, for what an administrator is told of a ranked game.
    #[test]
    fn who_sits_in_a_ranked_game_is_off_until_the_operator_says_so() {
        let read = |extra: &str| {
            parse::<Service>(service(extra).as_bytes()).map(|read| read.admin_ranked_players)
        };
        assert_eq!(read("").ok(), Some(false));
        assert_eq!(read(r#","admin_ranked_players":false"#).ok(), Some(false));
        assert_eq!(read(r#","admin_ranked_players":true"#).ok(), Some(true));
        for odd in [r#""true""#, "null", "1"] {
            let odd = format!(r#","admin_ranked_players":{odd}"#);
            assert!(read(&odd).is_err(), "{odd}");
        }
        assert_ne!(
            ranked_players_announced(true),
            ranked_players_announced(false)
        );
    }

    #[test]
    fn database_values_are_validated_by_the_connector() {
        for (from, to) in [
            ("127.0.0.1", "db.example.org"),
            ("127.0.0.1", "8.8.8.8"),
            ("central_runtime", "central runtime"),
            ("-----BEGIN CERTIFICATE-----", "-----BEGIN PRIVATE KEY-----"),
        ] {
            let mut settings: Database = parse(database().replace(from, to).as_bytes()).unwrap();
            assert!(settings.server().is_err(), "{to}");
        }
    }

    #[test]
    fn the_check_refuses_what_would_stop_the_service() {
        assert!(configured(service("").as_bytes()).is_ok());
        assert!(configured(service(r#","official_address":"127.0.0.1:443""#).as_bytes()).is_ok());
        let token = "01234567".repeat(8);
        let mail = |endpoint: &str| {
            format!(
                r#","mail":{{"endpoint":"{endpoint}","site":"https://baylee.app","token":"{token}"}}"#
            )
        };
        assert!(configured(service(&mail("http://127.0.0.1:28795")).as_bytes()).is_ok());
        // Each of these would otherwise be found out after a migration.
        for extra in [
            r#","official_address":"8.8.8.8:443""#,
            r#","official_address":"gateway.baylee.app:443""#,
            r#","unknown":1"#,
            &mail("http://192.168.1.2:28795"),
            &mail("https://127.0.0.1:28795"),
            r#","pictures":{"socket":"run/central-picture.sock"}"#,
        ] {
            assert!(configured(service(extra).as_bytes()).is_err(), "{extra}");
        }
        let whole = service("");
        let start = whole.find(r#","token_keys""#).unwrap();
        let end = start + whole[start..].find('}').unwrap() + 1;
        let without = format!("{}{}", &whole[..start], &whole[end..]);
        assert!(configured(without.as_bytes()).is_err(), "no signing key");
    }

    #[test]
    fn a_new_token_key_is_a_seed_and_its_public_half() {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct NewKey {
            seed: Vec<u8>,
            public: Vec<u8>,
        }
        let key: NewKey = parse(token_key_document().unwrap().as_bytes()).unwrap();
        let seed: [u8; 32] = key.seed.as_slice().try_into().unwrap();
        let signing = SigningKey::from_seed(&Zeroizing::new(seed));
        assert_eq!(
            signing.public().to_bytes().as_slice(),
            key.public.as_slice()
        );
        let other: NewKey = parse(token_key_document().unwrap().as_bytes()).unwrap();
        assert_ne!(key.seed, other.seed);
    }

    #[test]
    fn generated_secrets_restore_and_differ_each_time() {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Secrets {
            opaque_setup: Vec<u8>,
            bridge: Token,
            token_keys: TokenKeyConfig,
            push: Push,
        }
        let first: Secrets = parse(secrets_document().unwrap().as_bytes()).unwrap();
        let second: Secrets = parse(secrets_document().unwrap().as_bytes()).unwrap();
        assert!(ServerKeys::from_secret_bytes(&first.opaque_setup).is_ok());
        assert_ne!(first.opaque_setup, second.opaque_setup);
        assert_ne!(first.bridge.digest(), second.bridge.digest());
        // Each document holds a signing key of its own, and it restores.
        let (one, two) = (
            first.token_keys.keys().unwrap(),
            second.token_keys.keys().unwrap(),
        );
        assert_ne!(one.jwks(), two.jwks());
        assert_ne!(first.push.vapid_key, second.push.vapid_key);
        assert!(central_push::Sender::new(&first.push.vapid_key, Deployment::Live).is_ok());
    }

    #[test]
    fn the_settings_bound_admits_a_certificate_bundle_and_nothing_unbounded() {
        let bundle = "A".repeat(60_000);
        let document = service("").replace("MIIB", &bundle);
        assert!(document.len() < MAX_SETTINGS);
        assert!(parse::<Service>(document.as_bytes()).is_ok());
    }
}
