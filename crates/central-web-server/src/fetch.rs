//! The public data the pages show, read by this server and never by the
//! visitor's browser (no third party learns who reads the site): Baylee's
//! newest release, its card status and the CI state from GitHub, every ten
//! minutes; Central's gateway directory and its public figures (the number
//! of accounts, and what each gateway says is happening on it), every
//! minute. What does not answer keeps its last good value, else the
//! deployment's fallback copy; the figures are never kept beyond the minute
//! they were read in, so a number nobody reports any more goes.
//!
//! Only two fixed hosts are asked over HTTPS (`api.github.com` and
//! `raw.githubusercontent.com`, Baylee's repository only), with no proxy,
//! no redirect, bounded answers and a ten-second deadline; Central over
//! plain HTTP on loopback, as the site's own Caddy would.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use central_api::gateway::{GatewayListing, validate_origin};
use central_api::wire::{Request, Response};
use central_api::{Deployment, Endpoint};
use central_web::data::{
    Activity, AndroidBefore, CardStats, CardStatus, Change, DownloadCounts, Downloads, Funding,
    Gateway, Monthly, Once, Platform, Release, ReleaseDownloads, ReleaseFile, ReleaseNote, Repo,
    SetCoverage, classify, counted,
};
use central_web::site::Snapshot;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::config::Config;

/// Baylee's repository on GitHub's API.
const API: &str = "https://api.github.com/repos/AceVik/baylee";
/// Baylee's files at a tag.
const RAW: &str = "https://raw.githubusercontent.com/AceVik/baylee";
/// Where a release's files must be downloaded from.
const DOWNLOADS: &str = "https://github.com/AceVik/baylee/releases/download/";
/// A release's own page: this and the tag.
const RELEASE_PAGES: &str = "https://github.com/AceVik/baylee/releases/tag/";
/// The largest answer read from GitHub.
const LIMIT: u64 = 4 * 1024 * 1024;

/// The data, shared by every request: a request takes the `Arc` and lets
/// the lock go; a change installs a new `Arc` ([`install`]), which also
/// tells the rendered pages they are stale (`routes::Pages`).
pub type Shared = Arc<RwLock<Arc<Snapshot>>>;

/// Whether two snapshots hold the same data. Every field is named, so a
/// new one cannot be forgotten here.
fn same(one: &Snapshot, other: &Snapshot) -> bool {
    let Snapshot {
        about_you,
        release,
        cards,
        notes,
        downloads,
        gateways,
        repo,
        accounts,
        population,
        views,
        funding,
    } = one;
    *about_you == other.about_you
        && *release == other.release
        && *cards == other.cards
        && *notes == other.notes
        && *downloads == other.downloads
        && *gateways == other.gateways
        && *repo == other.repo
        && *accounts == other.accounts
        && *population == other.population
        && *views == other.views
        && *funding == other.funding
}

/// Change the data in `shared` with `change`: a new snapshot when that
/// changes anything, else the one there stays (and so do its pages).
pub fn install(shared: &Shared, change: impl FnOnce(&mut Snapshot)) {
    let Ok(mut current) = shared.write() else {
        return;
    };
    let mut next = Snapshot::clone(&current);
    change(&mut next);
    if !same(&current, &next) {
        *current = Arc::new(next);
    }
}

fn agent(https: bool) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .https_only(https)
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(10)))
        .timeout_connect(Some(Duration::from_secs(3)))
        .max_response_header_size(16 * 1024)
        .http_status_as_error(false)
        .user_agent("baylee.app")
        .build();
    ureq::Agent::new_with_config(config)
}

fn get<T: DeserializeOwned>(agent: &ureq::Agent, url: &str) -> Option<T> {
    serde_json::from_str(&text(agent, url)?).ok()
}

/// What `url` answers, as text of at most [`LIMIT`].
fn text(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut response = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    response
        .body_mut()
        .with_config()
        .limit(LIMIT)
        .read_to_string()
        .ok()
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    download_count: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
    #[serde(default)]
    body: String,
}

/// Where Baylee's pull requests live: a change's link is one below it.
const PULLS: &str = "https://github.com/AceVik/baylee/pull/";

/// A release's changes from its notes: the items under "What's Changed",
/// each its title (one line of text, without "by @who in …") and the pull
/// request it names where that is one of Baylee's. Nothing in the notes is
/// read as markup.
fn changes(body: &str) -> Vec<Change> {
    let mut lines = body
        .lines()
        .skip_while(|line| line.trim() != "## What's Changed");
    lines.next();
    lines
        .map(str::trim)
        .take_while(|line| !line.starts_with("## ") && !line.starts_with("**Full Changelog**"))
        .filter_map(|line| line.strip_prefix("* ").or_else(|| line.strip_prefix("- ")))
        .filter_map(|item| {
            let (title, by) = item.rsplit_once(" by @").unwrap_or((item, ""));
            let title = title.trim();
            let plain = !title.is_empty()
                && title.chars().count() <= 200
                && !title.chars().any(char::is_control);
            let link = by
                .rsplit_once(" in ")
                .map(|(_, url)| url.trim())
                .filter(|url| {
                    below(url, PULLS, 1) && url[PULLS.len()..].bytes().all(|b| b.is_ascii_digit())
                })
                .map(str::to_owned);
            plain.then(|| Change {
                title: title.to_owned(),
                link,
            })
        })
        .take(ReleaseNote::CHANGES)
        .collect()
}

/// The newest releases' changes, in GitHub's order (newest first): a
/// release that is a draft, or whose tag, page or day is not plain, is
/// left out.
fn notes(releases: &[GhRelease]) -> Vec<ReleaseNote> {
    releases
        .iter()
        .filter(|release| {
            !release.draft
                && plain_tag(&release.tag_name)
                && below(&release.html_url, RELEASE_PAGES, 1)
        })
        .filter_map(|release| {
            let date = release.published_at.as_deref()?.get(..10)?;
            let plain_date = date.bytes().enumerate().all(|(at, b)| match at {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            });
            plain_date.then(|| ReleaseNote {
                tag: release.tag_name.clone(),
                page: release.html_url.clone(),
                date: date.to_owned(),
                changes: changes(&release.body),
            })
        })
        .take(ReleaseNote::MOST)
        .collect()
}

/// A tag or a file's name as one plain segment of an address: letters,
/// digits and `. - + _`, and not a segment that climbs (`.` or `..`).
fn plain_tag(tag: &str) -> bool {
    (1..=64).contains(&tag.len())
        && tag != "."
        && tag != ".."
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_'))
}

/// Whether `url` is `prefix` and then exactly `segments` plain segments
/// (a percent-encoded octet counts as plain): an address that begins as
/// Baylee's and climbs out of it (`…/download/../../../other/…`), or
/// carries a query, is none of ours, whoever sent it. A dot may be
/// written `%2e`, and a browser reads `%2e%2e` as it reads `..`: a
/// segment that is only dots, however they are spelled, is refused.
fn below(url: &str, prefix: &str, segments: usize) -> bool {
    let Some(rest) = url.strip_prefix(prefix) else {
        return false;
    };
    let dots_only = |segment: &str| {
        segment
            .replace("%2e", ".")
            .replace("%2E", ".")
            .bytes()
            .all(|b| b == b'.')
    };
    rest.len() <= 512
        && rest.split('/').count() == segments
        && rest.split('/').all(|segment| {
            !segment.is_empty()
                && !dots_only(segment)
                && segment.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_' | b'%')
                })
        })
}

/// The newest release that is not a draft and offers at least one client
/// file, in GitHub's order (newest first), its files checked to come from
/// Baylee's own releases. While it has no Android package of its own, it
/// comes with the newest older one, and with whether that still speaks this
/// release's protocol; where `speaks` cannot say that of both, it does not.
fn pick(
    releases: &[GhRelease],
    mut speaks: impl FnMut(&str) -> Option<Protocol>,
) -> Option<Release> {
    let mut offered = releases.iter().filter_map(offers);
    let mut newest = offered.next()?;
    if newest.best(Platform::AndroidArm64).is_none() {
        newest.android_before = offered
            .find_map(|release| {
                let file = release.best(Platform::AndroidArm64)?.clone();
                Some((release, file))
            })
            .map(|(release, file)| AndroidBefore {
                works: speaks(&release.tag)
                    .is_some_and(|before| speaks(&newest.tag) == Some(before)),
                tag: release.tag,
                page: release.page,
                date: release.date,
                file,
            });
    }
    Some(newest)
}

/// What a client and a server compare when they meet: the protocol and the
/// view's version. Baylee lets two meet only where both are the same.
type Protocol = (u32, u32);

/// The protocol of the release `tag`, from the two constants its source
/// states. `None` where GitHub did not answer or the source says it some
/// other way.
fn protocol(agent: &ureq::Agent, tag: &str) -> Option<Protocol> {
    let of = |file: &str, name: &str| {
        constant(&text(agent, &format!("{RAW}/{tag}/crates/{file}"))?, name)
    };
    Some((
        of("baylee-protocol/src/lib.rs", "PROTOCOL_VERSION")?,
        of("baylee-view/src/lib.rs", "VIEW_VERSION")?,
    ))
}

/// The value of `pub const <name>: u32 = <value>;` in a Rust source.
fn constant(source: &str, name: &str) -> Option<u32> {
    let head = format!("pub const {name}: u32 = ");
    source
        .lines()
        .find_map(|line| line.strip_prefix(&head)?.strip_suffix(';')?.parse().ok())
}

/// What `release` offers, if it is not a draft and has at least one client
/// file, its files checked to come from Baylee's own releases.
fn offers(release: &GhRelease) -> Option<Release> {
    if release.draft || !plain_tag(&release.tag_name) || !below(&release.html_url, RELEASE_PAGES, 1)
    {
        return None;
    }
    let on_github = |asset: &GhAsset| below(&asset.browser_download_url, DOWNLOADS, 2);
    let beside = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name && on_github(asset))
            .map(|asset| asset.browser_download_url.clone())
    };
    let files: Vec<ReleaseFile> = release
        .assets
        .iter()
        .filter(|asset| on_github(asset))
        .filter_map(|asset| {
            let (platform, kind) = classify(&asset.name)?;
            Some(ReleaseFile {
                name: asset.name.clone(),
                platform,
                kind,
                size: asset.size,
                url: asset.browser_download_url.clone(),
                checksum: beside(&format!("{}.sha256", asset.name)),
                signature: beside(&format!("{}.sig", asset.name)),
            })
        })
        // The Android package is added to a release already out, with
        // its checksum and its signature: one without both is still
        // being added, and waits for the next round.
        .filter(|file| {
            file.platform != Platform::AndroidArm64
                || (file.checksum.is_some() && file.signature.is_some())
        })
        .collect();
    if files.is_empty() {
        return None;
    }
    let date = release
        .published_at
        .as_deref()
        .and_then(|d| d.get(..10))
        .unwrap_or("")
        .to_owned();
    Some(Release {
        tag: release.tag_name.clone(),
        page: release.html_url.clone(),
        date,
        prerelease: release.prerelease,
        files,
        android_before: None,
    })
}

#[derive(Deserialize)]
struct Totals {
    #[serde(default)]
    implemented: u64,
    #[serde(default)]
    generated: u64,
    #[serde(default)]
    partial: u64,
}

#[derive(Deserialize)]
struct SetsFile {
    corpus: u64,
    generated_at: String,
    totals: Totals,
    #[serde(default)]
    sets: Vec<SetRow>,
}

/// One set as `sets.json` writes it; the counts it leaves out are none.
#[derive(Deserialize)]
struct SetRow {
    code: String,
    name: String,
    released: String,
    #[serde(default)]
    implemented: u64,
    #[serde(default)]
    generated: u64,
    #[serde(default)]
    partial: u64,
    #[serde(default)]
    never: u64,
    total: u64,
}

/// The sets a page may show, newest first: each checked on its own, a set
/// that is not plain dropped, and none at all from a file that names more
/// than a list can hold.
fn coverage(rows: Vec<SetRow>) -> Vec<SetCoverage> {
    checked(
        rows.into_iter()
            .map(|row| SetCoverage {
                code: row.code,
                name: row.name,
                released: row.released,
                implemented: row.implemented,
                generated: row.generated,
                partial: row.partial,
                never: row.never,
                total: row.total,
            })
            .collect(),
    )
}

/// The sets of either source, GitHub's file or the deployment's fallback
/// copy of it ([`coverage`]).
fn checked(sets: Vec<SetCoverage>) -> Vec<SetCoverage> {
    if sets.len() > SetCoverage::MOST {
        return Vec::new();
    }
    let mut sets: Vec<SetCoverage> = sets.into_iter().filter_map(SetCoverage::checked).collect();
    sets.sort_by(|a, b| {
        b.released
            .cmp(&a.released)
            .then_with(|| a.name.cmp(&b.name))
    });
    sets
}

fn cards(agent: &ureq::Agent, tag: &str) -> Option<CardStatus> {
    let sets: SetsFile = get(agent, &format!("{RAW}/{tag}/web/site/data/sets.json"))?;
    Some(CardStatus {
        stats: CardStats {
            implemented: sets.totals.implemented,
            generated: sets.totals.generated,
            partial: sets.totals.partial,
            total: sets.corpus,
        },
        tag: tag.to_owned(),
        date: sets.generated_at.get(..10).unwrap_or("").to_owned(),
        sets: coverage(sets.sets),
    })
}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    conclusion: Option<String>,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
    commit: CommitInner,
}

#[derive(Deserialize)]
struct CommitInner {
    committer: Committer,
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct Repository {
    stargazers_count: u64,
    open_issues_count: u64,
}

/// A commit's subject: its first line, at most 120 characters, no control
/// characters (it is shown as text, never as markup).
fn subject(message: &str) -> Option<String> {
    let line: String = message
        .lines()
        .next()?
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    let line = line.trim().to_owned();
    (!line.is_empty()).then_some(line)
}

#[derive(Deserialize)]
struct Committer {
    date: String,
}

fn repo(agent: &ureq::Agent) -> Repo {
    let ci = get::<Runs>(
        agent,
        &format!(
            "{API}/actions/workflows/ci.yml/runs?branch=main&event=push&status=completed&per_page=1"
        ),
    )
    .and_then(|runs| runs.workflow_runs.into_iter().next())
    .and_then(|run| run.conclusion)
    .map(|conclusion| conclusion == "success");
    let newest = get::<Vec<Commit>>(agent, &format!("{API}/commits?sha=main&per_page=1"))
        .and_then(|commits| commits.into_iter().next())
        .filter(|commit| {
            commit.sha.len() >= 7 && commit.sha.bytes().all(|b| b.is_ascii_hexdigit())
        });
    let subject = newest
        .as_ref()
        .and_then(|commit| subject(&commit.commit.message));
    let commit = newest.map(|commit| {
        (
            commit.sha[..7].to_owned(),
            commit
                .commit
                .committer
                .date
                .get(..10)
                .unwrap_or("")
                .to_owned(),
        )
    });
    let repository = get::<Repository>(agent, API);
    Repo {
        ci,
        commit,
        subject,
        stars: repository.as_ref().map(|r| r.stargazers_count),
        issues: repository.as_ref().map(|r| r.open_issues_count),
    }
}

fn valid_id(id: [u8; 16]) -> bool {
    id[6] >> 4 == 7 && id[8] >> 6 == 2
}

/// Where Central is asked, and as whom: the site's own Caddy.
struct Central<'a> {
    agent: &'a ureq::Agent,
    address: std::net::SocketAddr,
    host: &'a str,
    origin: &'a str,
}

impl Central<'_> {
    /// One public request; `None` when Central does not answer `200` with
    /// a response.
    fn ask(&self, request: &Request) -> Option<Response> {
        let body = serde_json::to_string(request).ok()?;
        let mut response = self
            .agent
            .post(&format!("http://{}/api/v1", self.address))
            .header("Host", self.host)
            .header("Origin", self.origin)
            .header("Content-Type", "application/json")
            .header("X-Baylee-Central", "1")
            .header("X-Forwarded-For", "127.0.0.1")
            .send(body.as_bytes())
            .ok()?;
        if response.status() != 200 {
            return None;
        }
        let text = response
            .body_mut()
            .with_config()
            .limit(LIMIT)
            .read_to_string()
            .ok()?;
        serde_json::from_str(&text).ok()
    }
}

/// The most pages read of the directory or of the figures: 2000 gateways.
const PAGES: usize = 20;

/// Central's whole directory, checked as `central-client` checks it;
/// `None` when Central does not answer or answers wrong.
fn listings(central: &Central<'_>) -> Option<Vec<GatewayListing>> {
    let development = central.origin.starts_with("http://");
    let mut after: Option<[u8; 16]> = None;
    let mut all: Vec<GatewayListing> = Vec::new();
    for _ in 0..PAGES {
        let Response::GatewayDirectory { gateways } =
            central.ask(&Request::GatewayDirectory { after })?
        else {
            return None;
        };
        if gateways.len() > 100 {
            return None;
        }
        for gateway in &gateways {
            if !valid_id(gateway.id) || after.is_some_and(|id| id >= gateway.id) {
                return None;
            }
            validate_origin(&gateway.origin, development).ok()?;
            gateway.metadata.validate(&gateway.origin).ok()?;
            after = Some(gateway.id);
        }
        let full = gateways.len() == 100;
        all.extend(gateways);
        if !full {
            break;
        }
    }
    Some(all)
}

/// Central's public figures, checked like the directory: the number of
/// accounts and what each online gateway reports, by its id. `None` when
/// Central does not answer, answers wrong or is a Central from before the
/// figures; the directory is shown without them then.
fn figures(central: &Central<'_>) -> Option<(u64, BTreeMap<[u8; 16], Activity>)> {
    let mut after: Option<[u8; 16]> = None;
    let mut counted = None;
    let mut all = BTreeMap::new();
    for _ in 0..PAGES {
        let Response::PublicFigures { accounts, gateways } =
            central.ask(&Request::PublicFigures { after })?
        else {
            return None;
        };
        if gateways.len() > 100 {
            return None;
        }
        counted.get_or_insert(accounts);
        let full = gateways.len() == 100;
        for gateway in gateways {
            if !valid_id(gateway.id) || after.is_some_and(|id| id >= gateway.id) {
                return None;
            }
            gateway.activity.validate().ok()?;
            after = Some(gateway.id);
            all.insert(
                gateway.id,
                Activity {
                    players: gateway.activity.players,
                    playing: gateway.activity.playing,
                    tables: gateway.activity.tables,
                    games: gateway.activity.games,
                },
            );
        }
        if !full {
            break;
        }
    }
    Some((counted?, all))
}

/// Central's donation figures (`docs/operations.md` §"Donations"), checked
/// against their bounds, in the shape the pages show. `None` when Central does
/// not answer, answers wrong or is a Central from before the figures; the
/// figures the site holds then stay as they are.
fn donations(central: &Central<'_>) -> Option<Funding> {
    let Response::PublicFunding { funding } = central.ask(&Request::PublicFunding {})? else {
        return None;
    };
    donated(funding)
}

/// Central's answer in the pages' shape, when every figure is within its
/// bound and the count's day is a date.
fn donated(funding: central_api::funding::Funding) -> Option<Funding> {
    funding.validate().ok()?;
    let monthly = |figure: Option<central_api::funding::Monthly>| {
        figure.map(|figure| Monthly {
            month: figure.month,
            supporters: figure.supporters,
        })
    };
    Some(Funding {
        github: monthly(funding.github),
        liberapay: monthly(funding.liberapay),
        kofi: monthly(funding.kofi),
        once: funding.once.map(|once| Once {
            total: once.total,
            count: once.count,
            since: once.since,
        }),
    })
}

/// The directory as the pages show it, official first, each online gateway
/// with what it reports. `site` is the website's origin, whose deployment says
/// which gateway is official; a site of none shows live's.
fn shown(
    site: &str,
    all: Vec<GatewayListing>,
    reported: &BTreeMap<[u8; 16], Activity>,
) -> Vec<Gateway> {
    let deployment = Deployment::of_site(site).unwrap_or(Deployment::Live);
    let endpoint = Endpoint::from(deployment);
    let mut out: Vec<Gateway> = all
        .into_iter()
        .map(|gateway| Gateway {
            official: endpoint.is_official(&gateway.origin),
            // only what an online gateway said counts as now
            activity: reported
                .get(&gateway.id)
                .copied()
                .filter(|_| gateway.online),
            origin: gateway.origin,
            name: gateway.metadata.name,
            version: gateway.metadata.version,
            website: gateway.metadata.website,
            online: gateway.online,
        })
        .collect();
    out.sort_by_key(|gateway| !gateway.official);
    out
}

/// What one minute's reading of Central found.
struct Read {
    about_you: bool,
    /// The gateways, and the number of accounts when Central says it; `None`
    /// when the directory does not come.
    directory: Option<(Vec<Gateway>, Option<u64>)>,
    population: Option<central_api::gateway::PublicPopulation>,
    /// The donation figures, when Central says them.
    funding: Option<Funding>,
}

/// Central's directory with its figures, and its donation figures.
fn directory(agent: &ureq::Agent, central: std::net::SocketAddr, host: &str, origin: &str) -> Read {
    let central = Central {
        agent,
        address: central,
        host,
        origin,
    };
    let directory = listings(&central).map(|all| {
        let (accounts, reported) = match figures(&central) {
            Some((accounts, reported)) => (Some(accounts), reported),
            None => (None, BTreeMap::new()),
        };
        (shown(central.origin, all, &reported), accounts)
    });
    Read {
        about_you: matches!(
            central.ask(&Request::AboutOffered {}),
            Some(Response::AboutOffered { enabled: true })
        ),
        directory,
        population: match central.ask(&Request::PublicPopulation {}) {
            Some(Response::PublicPopulation { population })
                if population.ai_online <= population.ai_accounts =>
            {
                Some(population)
            }
            _ => None,
        },
        funding: donations(&central),
    }
}

fn read<T: DeserializeOwned>(dir: &Path, name: &str) -> Option<T> {
    let text = std::fs::read_to_string(dir.join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The deployment's fallback copy (and the tests' data).
#[must_use]
pub fn fallback(dir: Option<&Path>) -> Snapshot {
    let Some(dir) = dir else {
        return Snapshot::default();
    };
    Snapshot {
        about_you: false,
        release: read(dir, "release.json"),
        cards: read(dir, "cards.json").map(|cards: CardStatus| CardStatus {
            sets: checked(cards.sets),
            ..cards
        }),
        notes: read(dir, "notes.json"),
        downloads: read(dir, "downloads.json"),
        gateways: read(dir, "gateways.json"),
        repo: read(dir, "repo.json").unwrap_or_default(),
        accounts: read(dir, "accounts.json"),
        population: read(dir, "population.json"),
        views: read(dir, "views.json"),
        funding: read(dir, "funding.json"),
    }
}

/// Takes away what was true for a minute only: the number of accounts and
/// every gateway's own counts.
fn forget_figures(snapshot: &mut Snapshot) {
    snapshot.about_you = false;
    snapshot.accounts = None;
    snapshot.population = None;
    for gateway in snapshot.gateways.iter_mut().flatten() {
        gateway.activity = None;
    }
}

/// The releases one request of the release list asks for: enough for the
/// changelog ([`ReleaseNote::MOST`] plain releases among the server's
/// tags) and, at about 115 KB a release as GitHub describes it, well
/// within [`LIMIT`].
const PER_PAGE: usize = 20;
const _: () = assert!(ReleaseNote::MOST <= PER_PAGE);

/// The pages of the release list read for the download counts at most.
const LIST_PAGES: usize = Downloads::MOST.div_ceil(PER_PAGE);

/// Every how many rounds (of ten minutes) the older pages of the release
/// list are read again: hourly, while the newest page comes every round
/// with the rest. A round asks GitHub's API four times and the hour 24
/// times; the older pages add one request an hour for each 20 releases,
/// within the 60 an hour GitHub allows an address without a token.
const OLDER_EVERY: u32 = 6;

/// The address of the release list's `page` (from 1).
fn release_list(page: usize) -> String {
    format!("{API}/releases?per_page={PER_PAGE}&page={page}")
}

/// The download counts of Baylee's own client releases in `releases`, in
/// their order: each release tagged `v…` (not the server's `server/v…`
/// and nothing else), not a draft, below Baylee's releases, with at least
/// one client package ([`counted`]) among its files on GitHub.
fn counts_of(releases: &[GhRelease]) -> Vec<ReleaseDownloads> {
    releases
        .iter()
        .filter(|release| {
            !release.draft
                && release.tag_name.starts_with('v')
                && plain_tag(&release.tag_name)
                && below(&release.html_url, RELEASE_PAGES, 1)
        })
        .filter_map(|release| {
            let mut counts = DownloadCounts::default();
            let mut any = false;
            for asset in &release.assets {
                if !below(&asset.browser_download_url, DOWNLOADS, 2) {
                    continue;
                }
                if let Some(place) = counted(&asset.name) {
                    counts.add(place, asset.download_count);
                    any = true;
                }
            }
            let date = release
                .published_at
                .as_deref()
                .and_then(|date| date.get(..10))
                .filter(|date| {
                    date.bytes().enumerate().all(|(at, b)| match at {
                        4 | 7 => b == b'-',
                        _ => b.is_ascii_digit(),
                    })
                })
                .unwrap_or("")
                .to_owned();
            any.then(|| ReleaseDownloads {
                tag: release.tag_name.clone(),
                date,
                counts,
            })
        })
        .take(Downloads::MOST)
        .collect()
}

/// The download counts between rounds: nothing until one round has read
/// every page of the release list; from then on every release's row,
/// refreshed from the newest page each round and from all of them hourly.
/// A round that could not read a page changes nothing it would have read,
/// so the overall total is never a part sum.
#[derive(Debug, Default)]
struct Tally {
    rows: Option<Vec<ReleaseDownloads>>,
    rounds: u32,
}

impl Tally {
    /// Whether this round reads the older pages too.
    const fn due(&self) -> bool {
        self.rows.is_none() || self.rounds.is_multiple_of(OLDER_EVERY)
    }

    /// Takes a round's reading: the newest page's rows, where that page
    /// was read, and every page's, where all of them were. Returns the
    /// counts to show, `None` while no round has read them all.
    fn update(
        &mut self,
        newest: Option<Vec<ReleaseDownloads>>,
        every: Option<Vec<ReleaseDownloads>>,
    ) -> Option<Downloads> {
        self.rounds = self.rounds.wrapping_add(1);
        if let Some(every) = every {
            self.rows = Some(every);
        } else if let (Some(rows), Some(newest)) = (self.rows.as_mut(), newest) {
            let fresh: Vec<ReleaseDownloads> = newest
                .into_iter()
                .filter(|row| match rows.iter_mut().find(|old| old.tag == row.tag) {
                    Some(old) => {
                        old.clone_from(row);
                        false
                    }
                    None => true,
                })
                .collect();
            rows.splice(0..0, fresh);
            rows.truncate(Downloads::MOST);
        }
        self.rows.clone().map(|releases| Downloads { releases })
    }
}

/// The release list's pages after `first`, while each is full and at most
/// [`LIST_PAGES`] in all; `None` if one of them could not be read.
fn older_pages(agent: &ureq::Agent, first: &[GhRelease]) -> Option<Vec<GhRelease>> {
    let mut older = Vec::new();
    let mut last = first.len();
    for page in 2..=LIST_PAGES {
        if last < PER_PAGE {
            break;
        }
        let releases: Vec<GhRelease> = get(agent, &release_list(page))?;
        last = releases.len();
        older.extend(releases);
    }
    Some(older)
}

/// What one round read from GitHub, each part `None` where it was not read.
struct GitHubRead {
    release: Option<Release>,
    cards: Option<CardStatus>,
    notes: Option<Vec<ReleaseNote>>,
    repo: Repo,
    downloads: Option<Downloads>,
}

/// Puts a round's reading into `snapshot`: what was read replaces what was
/// there, what was not leaves the last good value standing.
fn take_github(snapshot: &mut Snapshot, read: GitHubRead) {
    if read.notes.as_ref().is_some_and(|notes| !notes.is_empty()) {
        snapshot.notes = read.notes;
    }
    if read.release.is_some() {
        snapshot.release = read.release;
    }
    if read.cards.is_some() {
        snapshot.cards = read.cards;
    }
    if read.repo.ci.is_some() || read.repo.commit.is_some() || read.repo.stars.is_some() {
        snapshot.repo = read.repo;
    }
    if read.downloads.is_some() {
        snapshot.downloads = read.downloads;
    }
}

/// What the rounds keep between them: the download counts, and the
/// protocols already read, which a tag's source never changes.
#[derive(Debug, Default)]
struct Rounds {
    tally: Tally,
    protocols: BTreeMap<String, Protocol>,
}

/// One round's requests to GitHub, and what it keeps for the next.
fn read_github(mut rounds: Rounds) -> (GitHubRead, Rounds) {
    let Rounds { tally, protocols } = &mut rounds;
    let agent = agent(true);
    let first: Option<Vec<GhRelease>> = get(&agent, &release_list(1));
    let newest = first.as_deref().map(counts_of);
    let every = first.as_deref().filter(|_| tally.due()).and_then(|first| {
        let older = older_pages(&agent, first)?;
        let mut rows = counts_of(first);
        rows.extend(counts_of(&older));
        rows.truncate(Downloads::MOST);
        Some(rows)
    });
    let downloads = tally.update(newest, every);
    let notes = first.as_deref().map(notes);
    let release = first.as_deref().and_then(|releases| {
        pick(releases, |tag| {
            if let Some(known) = protocols.get(tag) {
                return Some(*known);
            }
            let read = protocol(&agent, tag)?;
            protocols.insert(tag.to_owned(), read);
            Some(read)
        })
    });
    let cards = release
        .as_ref()
        .and_then(|release| cards(&agent, &release.tag));
    let read = GitHubRead {
        release,
        cards,
        notes,
        repo: repo(&agent),
        downloads,
    };
    (read, rounds)
}

/// Keeps `shared` fresh until the process ends: GitHub every ten minutes,
/// Central's directory, figures and donation figures every minute.
pub fn spawn(config: &Config, shared: &Shared) {
    if config.github {
        let shared = Arc::clone(shared);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(600));
            let mut rounds = Rounds::default();
            loop {
                every.tick().await;
                // A round that panicked loses what the rounds kept: the next
                // reads every page.
                let Ok((read, kept)) =
                    tokio::task::spawn_blocking(move || read_github(rounds)).await
                else {
                    rounds = Rounds::default();
                    continue;
                };
                rounds = kept;
                install(&shared, |snapshot| take_github(snapshot, read));
            }
        });
    }
    if let Some(central) = config.central {
        let (host, origin) = config.central_site();
        let shared = Arc::clone(shared);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(60));
            loop {
                every.tick().await;
                let (host, origin) = (host.clone(), origin.clone());
                let found = tokio::task::spawn_blocking(move || {
                    directory(&agent(false), central, &host, &origin)
                })
                .await;
                let Ok(read) = found else {
                    install(&shared, forget_figures);
                    continue;
                };
                install(&shared, |snapshot| {
                    match read.directory {
                        Some((gateways, accounts)) => {
                            snapshot.gateways = Some(gateways);
                            snapshot.accounts = accounts;
                        }
                        // The directory keeps its last good value; "right now"
                        // does not: without Central nobody says it any more.
                        None => forget_figures(snapshot),
                    }
                    snapshot.about_you = read.about_you;
                    snapshot.population = read.population;
                    // The donation figures are a month's and a sum: a Central
                    // that does not say them leaves the last ones standing.
                    if read.funding.is_some() {
                        snapshot.funding = read.funding;
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_web::data::{Counted, Os, Platform};

    fn asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.into(),
            size: 1_000_000,
            browser_download_url: format!("{DOWNLOADS}v1/{name}"),
            download_count: 0,
        }
    }

    #[test]
    fn a_commit_subject_is_one_short_line_of_text() {
        assert_eq!(
            subject("Card rules: Equip\n\nThe body.").as_deref(),
            Some("Card rules: Equip")
        );
        assert_eq!(subject("a\u{7}b\tc").as_deref(), Some("abc"));
        assert_eq!(
            subject(&"x".repeat(500)).map(|s| s.chars().count()),
            Some(120)
        );
        assert_eq!(subject("   \n body"), None);
        assert_eq!(subject(""), None);
    }

    #[test]
    fn picks_the_newest_release_with_files_from_github() {
        let draft = GhRelease {
            tag_name: "v2".into(),
            html_url: "https://github.com/AceVik/baylee/releases/tag/v2".into(),
            published_at: None,
            draft: true,
            prerelease: false,
            assets: vec![asset("Baylee-2-x86_64.AppImage")],
            body: String::new(),
        };
        let foreign = GhRelease {
            tag_name: "v1.5".into(),
            html_url: "https://github.com/AceVik/baylee/releases/tag/v1.5".into(),
            published_at: None,
            draft: false,
            prerelease: false,
            assets: vec![GhAsset {
                browser_download_url: "https://evil.example/x".into(),
                ..asset("Baylee-1.5-x86_64.AppImage")
            }],
            body: String::new(),
        };
        let good = GhRelease {
            tag_name: "v1".into(),
            html_url: "https://github.com/AceVik/baylee/releases/tag/v1".into(),
            published_at: Some("2026-11-01T10:00:00Z".into()),
            draft: false,
            prerelease: true,
            assets: vec![
                asset("Baylee-1-x86_64.AppImage"),
                asset("Baylee-1-x86_64.AppImage.sha256"),
                asset("notes.txt"),
            ],
            body: String::new(),
        };
        let release = pick(&[draft, foreign, good], |_| None).expect("a release");
        assert_eq!(release.tag, "v1");
        assert_eq!(release.date, "2026-11-01");
        assert_eq!(release.files.len(), 1);
        assert!(
            release.files[0]
                .checksum
                .as_deref()
                .is_some_and(|url| url.ends_with(".sha256"))
        );
        assert!(release.files[0].signature.is_none());
    }

    #[test]
    fn a_change_installs_a_new_snapshot_and_no_change_keeps_the_old() {
        let shared: Shared = Arc::new(RwLock::new(Arc::new(fallback(None))));
        let first = Arc::clone(&shared.read().unwrap());
        install(&shared, |snapshot| snapshot.gateways = None);
        assert!(
            Arc::ptr_eq(&first, &shared.read().unwrap()),
            "nothing changed"
        );
        install(&shared, |snapshot| snapshot.gateways = Some(Vec::new()));
        let second = Arc::clone(&shared.read().unwrap());
        assert!(!Arc::ptr_eq(&first, &second), "a new snapshot");
        assert_eq!(first.gateways, None, "the old one is left as it was");
        assert_eq!(second.gateways, Some(Vec::new()));
    }

    fn listing(id: u8, origin: &str, online: bool) -> GatewayListing {
        let mut bytes = [id; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        GatewayListing {
            id: bytes,
            origin: origin.into(),
            metadata: central_api::gateway::GatewayMetadata {
                name: format!("Synthetic {id}"),
                version: "1.0.0".into(),
                website: format!("{origin}/"),
            },
            online,
        }
    }

    /// The website knows its own deployment's official gateway and no other's.
    #[test]
    fn the_official_gateway_is_the_one_of_the_site_s_deployment() {
        let official = |site: &str| {
            let all = vec![
                listing(1, "https://one.example.org", true),
                listing(2, "https://gateway.baylee.app", true),
                listing(3, "https://gateway-staging.home.baylee.app", true),
            ];
            let shown = shown(site, all, &BTreeMap::new());
            let official = shown.into_iter().filter(|gateway| gateway.official);
            official.map(|gateway| gateway.origin).collect::<Vec<_>>()
        };
        let live = ["https://gateway.baylee.app"];
        assert_eq!(official("https://baylee.app"), live);
        assert_eq!(official("http://127.0.0.1:5173"), live);
        assert_eq!(
            official("https://staging.home.baylee.app"),
            ["https://gateway-staging.home.baylee.app"]
        );
    }

    #[test]
    fn only_an_online_gateway_s_own_report_is_shown_and_it_goes_with_central() {
        let counts = |players| Activity {
            players,
            playing: players - 3,
            tables: 2,
            games: 1,
        };
        let all = vec![
            listing(1, "https://one.example.org", true),
            listing(2, "https://two.example.org", false),
            listing(3, "https://gateway.baylee.app", true),
            listing(4, "https://four.example.org", true),
        ];
        let reported: BTreeMap<[u8; 16], Activity> = all
            .iter()
            .filter(|gateway| gateway.origin != "https://four.example.org")
            .zip([7, 8, 9])
            .map(|(gateway, players)| (gateway.id, counts(players)))
            .collect();
        let shown = shown("https://baylee.app", all, &reported);
        assert!(shown[0].official, "the official gateway first");
        let of = |origin: &str| {
            shown
                .iter()
                .find(|gateway| gateway.origin == origin)
                .expect("listed")
                .activity
        };
        assert_eq!(of("https://one.example.org"), Some(counts(7)));
        assert_eq!(of("https://gateway.baylee.app"), Some(counts(9)));
        // offline: what it said before is not "now"; and one that says nothing
        assert_eq!(of("https://two.example.org"), None);
        assert_eq!(of("https://four.example.org"), None);
        assert_eq!(
            central_web::data::activity_of(&shown),
            Some((16, 10, 4, 2)),
            "the strip adds up what was reported"
        );

        let mut snapshot = Snapshot {
            gateways: Some(shown),
            accounts: Some(12),
            ..Snapshot::default()
        };
        forget_figures(&mut snapshot);
        assert_eq!(snapshot.accounts, None);
        let gateways = snapshot.gateways.expect("the directory stays");
        assert_eq!(gateways.len(), 4);
        assert!(gateways.iter().all(|gateway| gateway.activity.is_none()));
        assert_eq!(central_web::data::activity_of(&gateways), None);
    }

    /// Central's donation figures reach the pages as they are, or not at all.
    #[test]
    fn central_s_donation_figures_are_taken_within_their_bounds() {
        use central_api::funding as wire;
        let said = wire::Funding {
            github: Some(wire::Monthly {
                month: 4_194,
                supporters: 2,
            }),
            liberapay: Some(wire::Monthly {
                month: 10_010,
                supporters: 3,
            }),
            kofi: None,
            once: Some(wire::Once {
                total: 23_500,
                count: 12,
                since: "2026-11-18".into(),
            }),
        };
        let shown = donated(said.clone()).expect("figures");
        assert_eq!(
            shown.github,
            Some(Monthly {
                month: 4_194,
                supporters: 2
            })
        );
        assert_eq!(shown.kofi, None, "absent stays absent, never zero");
        assert_eq!(shown.once.map(|once| once.total), Some(23_500));
        // Central with no figure yet: the page shows the goal without a bar
        let none = donated(wire::Funding::default()).expect("figures");
        assert_eq!(none.covered(), None);
        // a figure beyond its bound or a day of another shape: nothing is taken
        let mut beyond = said.clone();
        beyond.liberapay = Some(wire::Monthly {
            month: wire::MOST_MONTH + 1,
            supporters: 1,
        });
        assert_eq!(donated(beyond), None);
        let mut dated = said;
        dated.once = Some(wire::Once {
            total: 1,
            count: 1,
            since: "<b>today</b>".into(),
        });
        assert_eq!(donated(dated), None);
    }

    fn row(code: &str, name: &str, released: &str, counts: [u64; 5]) -> SetRow {
        let [implemented, generated, partial, never, total] = counts;
        SetRow {
            code: code.into(),
            name: name.into(),
            released: released.into(),
            implemented,
            generated,
            partial,
            never,
            total,
        }
    }

    #[test]
    fn a_release_s_changes_are_its_listed_titles_and_baylee_s_pull_requests() {
        let body = "Unofficial fan content.\n\n**Install:** run it.\n\n\
            ## What's Changed\n\
            * Gateway: report people to Central by @AceVik in https://github.com/AceVik/baylee/pull/536\n\
            * fix(client): a <b>bold</b> claim by @someone in https://evil.example/pull/1\n\
            * climbs out by @x in https://github.com/AceVik/baylee/pull/../../other\n\
            * no author at all\n\
            *not an item\n\
            \n\
            **Full Changelog**: https://github.com/AceVik/baylee/compare/a...b\n\
            * after the list by @x in https://github.com/AceVik/baylee/pull/9\n";
        let found = changes(body);
        let titles: Vec<&str> = found.iter().map(|change| change.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Gateway: report people to Central",
                "fix(client): a <b>bold</b> claim",
                "climbs out",
                "no author at all",
            ]
        );
        assert_eq!(
            found[0].link.as_deref(),
            Some("https://github.com/AceVik/baylee/pull/536")
        );
        assert_eq!(found[1].link, None, "another site's address is no link");
        assert_eq!(found[2].link, None, "an address that climbs out is none");
        assert!(changes("no list here").is_empty(), "no list, no changes");
    }

    #[test]
    fn the_changelog_keeps_the_newest_plain_releases() {
        let release = |tag: &str, page: &str, at: Option<&str>, draft: bool| GhRelease {
            tag_name: tag.into(),
            html_url: page.into(),
            published_at: at.map(Into::into),
            draft,
            prerelease: true,
            assets: Vec::new(),
            body:
                "## What's Changed\n* One change by @a in https://github.com/AceVik/baylee/pull/1\n"
                    .into(),
        };
        let pages = "https://github.com/AceVik/baylee/releases/tag/";
        let kept = notes(&[
            release(
                "v3",
                &format!("{pages}v3"),
                Some("2026-12-05T11:37:06Z"),
                false,
            ),
            release(
                "v2",
                &format!("{pages}v2"),
                Some("2026-12-04T07:35:55Z"),
                true,
            ),
            release(
                "v1",
                "https://evil.example/v1",
                Some("2026-12-02T09:31:28Z"),
                false,
            ),
            release("v0", &format!("{pages}v0"), Some("soon"), false),
            release(
                "../x",
                &format!("{pages}x"),
                Some("2026-12-01T09:50:58Z"),
                false,
            ),
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].tag, "v3");
        assert_eq!(kept[0].date, "2026-12-05");
        assert_eq!(kept[0].changes.len(), 1);
    }

    #[test]
    fn a_set_is_shown_only_as_plain_as_the_page_needs_it() {
        let sets = coverage(vec![
            row(
                "lea",
                "Limited Edition Alpha",
                "1993-08-05",
                [286, 0, 0, 4, 290],
            ),
            row("ice", "Ice Age", "1995-06-03", [300, 25, 0, 4, 383]),
            row("new", "A Newer Set", "2026-11-20", [10, 5, 1, 0, 300]),
            // counts beyond the total, a name with a line break, a code with
            // a slash, a date that is none: each left out on its own
            row("bad", "Too Many", "2000-01-01", [10, 0, 0, 0, 9]),
            row("brk", "Two\nLines", "2000-01-01", [1, 0, 0, 0, 1]),
            row("a/b", "Slash", "2000-01-01", [1, 0, 0, 0, 1]),
            row("day", "No Day", "soon", [1, 0, 0, 0, 1]),
        ]);
        let codes: Vec<&str> = sets.iter().map(|set| set.code.as_str()).collect();
        assert_eq!(
            codes,
            ["new", "ice", "lea"],
            "newest first, the rest dropped"
        );
        assert!(
            sets[2].complete(),
            "Alpha: every card that can be built plays"
        );
        assert!(!sets[1].complete());
        assert!(
            !sets[0].complete(),
            "a partly implemented card is not complete"
        );
        assert_eq!(sets[0].playable(), 16);
        let many = (0..=SetCoverage::MOST)
            .map(|at| row(&format!("s{at}"), "Set", "2000-01-01", [0, 0, 0, 0, 1]))
            .collect();
        assert!(coverage(many).is_empty(), "too long a list is no list");
    }

    #[test]
    fn tags_are_plain() {
        assert!(plain_tag("v0.1.1-beta.9b"));
        assert!(!plain_tag("v1/../../x"));
        assert!(!plain_tag(""));
        assert!(!plain_tag("."));
        assert!(!plain_tag(".."));
    }

    /// A link is Baylee's only when nothing in it climbs out of Baylee's
    /// releases: a prefix alone says little, `..` resolves in the browser.
    #[test]
    fn a_release_s_links_stay_below_baylee_s_releases() {
        for url in [
            "https://github.com/AceVik/baylee/releases/download/v0.1.1-beta.9b/Baylee-0.1.1-beta.9b-arm64.dmg",
            "https://github.com/AceVik/baylee/releases/download/v1/baylee_1.0.0%2Bbuild_amd64.deb",
        ] {
            assert!(below(url, DOWNLOADS, 2), "{url}");
        }
        for url in [
            "https://github.com/AceVik/baylee/releases/download/../../../../other/repo/x.exe",
            "https://github.com/AceVik/baylee/releases/download/v1/../x.exe",
            // a dot spelled as an octet is a dot to the browser
            "https://github.com/AceVik/baylee/releases/download/%2e%2e/x.exe",
            "https://github.com/AceVik/baylee/releases/download/v1/.%2E",
            "https://github.com/AceVik/baylee/releases/download/%2E/x.exe",
            "https://github.com/AceVik/baylee/releases/download/v1/...",
            "https://github.com/AceVik/baylee/releases/download/v1/x.exe?to=elsewhere",
            "https://github.com/AceVik/baylee/releases/download/v1/x.exe#part",
            "https://github.com/AceVik/baylee/releases/download/v1/a/b.exe",
            "https://github.com/AceVik/baylee/releases/download/v1/",
            "https://github.com/AceVik/baylee/releases/download/v1",
            "https://github.com/AceVik/baylee/releases/download//x.exe",
            "https://github.com/AceVik/baylee/releases/download/v1\\x.exe/y",
            "https://github.com/AceVik/baylee-other/releases/download/v1/x.exe",
        ] {
            assert!(!below(url, DOWNLOADS, 2), "{url}");
        }
        assert!(below(
            "https://github.com/AceVik/baylee/releases/tag/v0.1.1-beta.9b",
            RELEASE_PAGES,
            1
        ));
        for url in [
            "https://github.com/AceVik/baylee/releases/tag/..",
            "https://github.com/AceVik/baylee/releases/tag/%2e%2E",
            "https://github.com/AceVik/baylee/releases/tag/v1/../../..",
            "https://github.com/AceVik/baylee/../../other",
        ] {
            assert!(!below(url, RELEASE_PAGES, 1), "{url}");
        }
    }

    /// A release as GitHub lists it, with each file's download count.
    fn listed(tag: &str, files: &[(&str, u64)]) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            html_url: format!("{RELEASE_PAGES}{tag}"),
            published_at: Some("2026-12-18T11:56:08Z".into()),
            draft: false,
            prerelease: true,
            assets: files
                .iter()
                .map(|(name, count)| GhAsset {
                    name: (*name).into(),
                    size: 1,
                    browser_download_url: format!("{DOWNLOADS}{tag}/{name}"),
                    download_count: *count,
                })
                .collect(),
            body: String::new(),
        }
    }

    /// Every kind of file Baylee's releases had up to 0.4.4, as they named
    /// them: each client package counts for its system and architecture
    /// (installers, Debian packages, archives and the `-v2` archives
    /// alike), nothing else counts, and "other" stays empty. One invented
    /// package (`-universal.dmg`) names no platform and is "other".
    #[test]
    fn each_client_package_counts_for_its_platform_and_nothing_else_counts() {
        let v = "0.4.2-beta.o1";
        let platforms: Vec<(String, Platform)> = [
            ("Baylee-Setup-{v}-x64.exe", Platform::WindowsX64),
            (
                "baylee-client-{v}-x86_64-pc-windows-msvc.zip",
                Platform::WindowsX64,
            ),
            (
                "baylee-client-{v}-x86_64-pc-windows-msvc-v2.zip",
                Platform::WindowsX64,
            ),
            ("Baylee-Setup-{v}-arm64.exe", Platform::WindowsArm64),
            (
                "baylee-client-{v}-aarch64-pc-windows-msvc.zip",
                Platform::WindowsArm64,
            ),
            ("Baylee-{v}-aarch64.dmg", Platform::MacArm64),
            (
                "baylee-client-{v}-aarch64-apple-darwin.zip",
                Platform::MacArm64,
            ),
            ("Baylee-{v}-x86_64.dmg", Platform::MacX64),
            (
                "baylee-client-{v}-x86_64-apple-darwin.zip",
                Platform::MacX64,
            ),
            (
                "baylee-client-{v}-x86_64-apple-darwin-v2.zip",
                Platform::MacX64,
            ),
            ("Baylee-{v}-x86_64.AppImage", Platform::LinuxX64),
            ("baylee_{v}_amd64.deb", Platform::LinuxX64),
            (
                "baylee-client-{v}-x86_64-unknown-linux-gnu.tar.gz",
                Platform::LinuxX64,
            ),
            (
                "baylee-client-{v}-x86_64-unknown-linux-gnu-v2.tar.gz",
                Platform::LinuxX64,
            ),
            ("Baylee-{v}-aarch64.AppImage", Platform::LinuxArm64),
            ("baylee_{v}_arm64.deb", Platform::LinuxArm64),
            (
                "baylee-client-{v}-aarch64-unknown-linux-gnu.tar.gz",
                Platform::LinuxArm64,
            ),
            ("Baylee-{v}-android-arm64-test.apk", Platform::AndroidArm64),
        ]
        .into_iter()
        .map(|(name, platform)| (name.replace("{v}", v), platform))
        .collect();
        for (name, platform) in &platforms {
            assert_eq!(counted(name), Some(Counted::Platform(*platform)), "{name}");
        }
        let left_out = [
            format!("baylee-client-{v}-x86_64-pc-windows-msvc.zip.sig"),
            format!("baylee-client-{v}-x86_64-pc-windows-msvc.zip.sha256"),
            format!("Baylee-Setup-{v}-x64.exe.sha256"),
            format!("Baylee-{v}-android-arm64-test.apk.sha256"),
            format!("Baylee-{v}-android-arm64-test.apk.sig"),
            format!("baylee-client-{v}-aarch64-apple-darwin.zip.minisig"),
            "client-aarch64-apple-darwin-5d1a31523260e41a7b8fd21db35c2d4b838e61e5.profdata".into(),
            "client-x86_64-pc-windows-msvc-5d1a31523260e41a7b8fd21db35c2d4b838e61e5.profdata.sha256"
                .into(),
            "baylee-engine-local-x86_64-unknown-linux-gnu-5d1a31523260e41a7b8fd21db35c2d4b838e61e5.zip"
                .into(),
            "baylee-engine-local-aarch64-apple-darwin-5d1a31523260e41a7b8fd21db35c2d4b838e61e5.zip"
                .into(),
            "README.txt".into(),
        ];
        for name in &left_out {
            assert_eq!(counted(name), None, "{name}");
        }
        // the one file here no rule names: a package, so "other"
        assert_eq!(counted("Baylee-0.5.0-universal.dmg"), Some(Counted::Other));

        // The counts of one release: each platform's files added, nothing
        // left out counted, the invented file in "other".
        let mut files: Vec<(&str, u64)> = platforms
            .iter()
            .zip(1..)
            .map(|((name, _), n)| (name.as_str(), n))
            .collect();
        files.extend(left_out.iter().map(|name| (name.as_str(), 1_000_000)));
        files.push(("Baylee-0.5.0-universal.dmg", 7));
        let rows = counts_of(&[listed("v0.4.2-beta.o1", &files)]);
        assert_eq!(rows.len(), 1);
        let counts = rows[0].counts;
        assert_eq!(rows[0].tag, "v0.4.2-beta.o1");
        assert_eq!(rows[0].date, "2026-12-18");
        assert_eq!(counts.of(Platform::WindowsX64), 1 + 2 + 3);
        assert_eq!(counts.of(Platform::WindowsArm64), 4 + 5);
        assert_eq!(counts.of(Platform::MacArm64), 6 + 7);
        assert_eq!(counts.of(Platform::MacX64), 8 + 9 + 10);
        assert_eq!(counts.of(Platform::LinuxX64), 11 + 12 + 13 + 14);
        assert_eq!(counts.of(Platform::LinuxArm64), 15 + 16 + 17);
        assert_eq!(counts.os(Os::Windows), 15);
        assert_eq!(counts.os(Os::Mac), 40);
        assert_eq!(counts.os(Os::Linux), 98);
        assert_eq!(counts.of(Platform::AndroidArm64), 18);
        assert_eq!(counts.os(Os::Android), 18);
        assert_eq!(counts.other, 7);
        assert_eq!(counts.total(), (1..=18).sum::<u64>() + 7);
    }

    /// The Android package joins a release that is out already: until it,
    /// its checksum and its signature are all there, the release offers what
    /// it had, and from then on the package with them.
    #[test]
    fn the_android_package_is_offered_once_it_and_what_checks_it_are_there() {
        let apk = "Baylee-0.4.4-beta.o1-android-arm64-test.apk";
        let (sum, sig) = (format!("{apk}.sha256"), format!("{apk}.sig"));
        let setup = ("Baylee-Setup-0.4.4-beta.o1-x64.exe", 0);
        let offered = |files: &[(&str, u64)]| {
            let release = pick(&[listed("v0.4.4-beta.o1", files)], |_| None).expect("a release");
            assert_eq!(release.android_before, None);
            assert!(release.best(Platform::WindowsX64).is_some());
            release.best(Platform::AndroidArm64).cloned()
        };
        assert_eq!(offered(&[setup]), None);
        assert_eq!(offered(&[setup, (apk, 0)]), None);
        assert_eq!(offered(&[setup, (apk, 0), (&sum, 0)]), None);
        let file = offered(&[setup, (apk, 0), (&sum, 0), (&sig, 0)]).expect("the package");
        assert_eq!(file.name, apk);
        let at = |name: &str| format!("{DOWNLOADS}v0.4.4-beta.o1/{name}");
        assert_eq!(file.url, at(apk));
        assert_eq!(file.checksum, Some(at(&sum)));
        assert_eq!(file.signature, Some(at(&sig)));
    }

    /// A newer release without its own package yet comes with the newest
    /// older one, which is offered only while it speaks the same protocol
    /// and the same view: else, and where nobody can say, the new one is on
    /// its way and that is all.
    #[test]
    fn an_older_android_package_is_offered_only_while_it_speaks_the_newest_protocol() {
        let setup = |v: &str| format!("Baylee-Setup-{v}-x64.exe");
        let apk = |v: &str| {
            let apk = format!("Baylee-{v}-android-arm64-test.apk");
            [format!("{apk}.sha256"), format!("{apk}.sig"), apk]
        };
        let with = |v: &str, android: bool| {
            let mut files = vec![setup(v)];
            if android {
                files.extend(apk(v));
            }
            let files: Vec<(&str, u64)> = files.iter().map(|name| (name.as_str(), 0)).collect();
            listed(&format!("v{v}"), &files)
        };
        let releases = [
            with("0.4.6-beta.o1", false),
            with("0.4.5-beta.o1", true),
            with("0.4.4-beta.o1", true),
        ];
        let speaks = |newest: Option<Protocol>, before: Option<Protocol>| {
            pick(&releases, |tag| match tag {
                "v0.4.6-beta.o1" => newest,
                "v0.4.5-beta.o1" => before,
                other => panic!("{other} is not asked for"),
            })
            .expect("a release")
            .android_before
            .expect("the older package")
        };
        let same = speaks(Some((70, 116)), Some((70, 116)));
        assert_eq!(same.tag, "v0.4.5-beta.o1");
        assert_eq!(same.file.name, apk("0.4.5-beta.o1")[2]);
        assert_eq!(same.date, "2026-12-18");
        assert!(same.works);
        for (newest, before) in [
            (Some((71, 116)), Some((70, 116))),
            (Some((70, 117)), Some((70, 116))),
            (None, Some((70, 116))),
            (Some((70, 116)), None),
            (None, None),
        ] {
            assert!(!speaks(newest, before).works, "{newest:?} {before:?}");
        }
        // with its own there is no need of an older one, and none is asked about
        let own = pick(&releases[1..], |_| panic!("asked")).expect("a release");
        assert_eq!(own.android_before, None);
        // and before the first package ever there is nothing to say
        let none = pick(&releases[..1], |_| panic!("asked")).expect("a release");
        assert_eq!(none.android_before, None);

        let source = "/// Version 70 carries\npub const PROTOCOL_VERSION: u32 = 70;\n";
        assert_eq!(constant(source, "PROTOCOL_VERSION"), Some(70));
        assert_eq!(constant(source, "VIEW_VERSION"), None);
        assert_eq!(
            constant("pub const VIEW_VERSION: u32 = X + 1;", "VIEW_VERSION"),
            None
        );
    }

    /// The counts are Baylee's client releases alone: tagged `v…`, not
    /// drafts, below Baylee's releases, with files on GitHub; a release
    /// without a client package has no row. All of them add up.
    #[test]
    fn only_the_client_releases_are_counted_and_all_of_them_add_up() {
        let mut draft = listed(
            "v0.4.3-beta.o1",
            &[("Baylee-Setup-0.4.3-beta.o1-x64.exe", 50)],
        );
        draft.draft = true;
        let mut elsewhere = listed("v0.4.0", &[("Baylee-Setup-0.4.0-x64.exe", 60)]);
        elsewhere.assets[0].browser_download_url =
            "https://evil.example/Baylee-Setup-0.4.0-x64.exe".into();
        let releases = [
            draft,
            listed(
                "v0.4.2-beta.o1",
                &[
                    ("Baylee-Setup-0.4.2-beta.o1-x64.exe", 3),
                    ("baylee_0.4.2-beta.o1_amd64.deb", 2),
                ],
            ),
            listed(
                "server/v0.4.2-beta.o1",
                &[(
                    "baylee-server-0.4.2-beta.o1-x86_64-unknown-linux-gnu.tar.gz",
                    90,
                )],
            ),
            listed("client-profiles", &[("Baylee-Setup-0.0.0-x64.exe", 80)]),
            elsewhere,
            listed(
                "v0.4.1-beta.o1",
                &[
                    ("Baylee-0.4.1-beta.o1-aarch64.dmg", 5),
                    ("client-aarch64-apple-darwin-00.profdata", 70),
                ],
            ),
            listed("v0.0.1", &[("notes.txt", 40)]),
        ];
        let rows = counts_of(&releases);
        let tags: Vec<&str> = rows.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(tags, ["v0.4.2-beta.o1", "v0.4.1-beta.o1"]);
        let downloads = Downloads { releases: rows };
        let all = downloads.all();
        assert_eq!(all.of(Platform::WindowsX64), 3);
        assert_eq!(all.of(Platform::LinuxX64), 2);
        assert_eq!(all.of(Platform::MacArm64), 5);
        assert_eq!(all.total(), 10);
    }

    fn tallied(tag: &str, windows: u64) -> ReleaseDownloads {
        let mut counts = DownloadCounts::default();
        counts.add(Counted::Platform(Platform::WindowsX64), windows);
        ReleaseDownloads {
            tag: tag.into(),
            date: "2026-12-18".into(),
            counts,
        }
    }

    /// The counts between rounds: nothing until a round read every page;
    /// then the newest page each round refreshes its releases and adds a
    /// new one first, the older rows stay; a round that read nothing
    /// changes nothing; the older pages are read again every sixth round.
    #[test]
    fn the_tally_shows_whole_counts_only_and_refreshes_the_newest_each_round() {
        let mut tally = Tally::default();
        assert!(tally.due(), "the first round reads every page");
        assert_eq!(
            tally.update(Some(vec![tallied("v2", 5)]), None),
            None,
            "a part is not shown"
        );
        assert!(tally.due(), "until every page was read");
        let whole = tally
            .update(
                Some(vec![tallied("v2", 5)]),
                Some(vec![tallied("v2", 5), tallied("v1", 100)]),
            )
            .expect("every page read");
        assert_eq!(whole.all().total(), 105);
        assert!(!tally.due());
        let shown = tally
            .update(Some(vec![tallied("v3", 1), tallied("v2", 9)]), None)
            .expect("refreshed");
        let tags: Vec<&str> = shown.releases.iter().map(|row| row.tag.as_str()).collect();
        assert_eq!(tags, ["v3", "v2", "v1"]);
        assert_eq!(shown.all().total(), 1 + 9 + 100);
        // a round GitHub did not answer leaves the counts as they were
        assert_eq!(tally.update(None, None), Some(shown.clone()));
        for _ in 0..2 {
            assert!(!tally.due());
            tally.update(None, None);
        }
        assert!(tally.due(), "the sixth round reads the older pages again");
        // and what it reads replaces the rows: a release gone is gone
        let fresh = tally
            .update(
                Some(vec![tallied("v3", 2)]),
                Some(vec![tallied("v3", 2), tallied("v1", 101)]),
            )
            .expect("every page read");
        assert_eq!(fresh.all().total(), 103);
    }

    /// The counts in the pages come from the server's last reading: a
    /// round's counts replace them, a round without leaves them standing,
    /// and no page view asks GitHub (the pages read the snapshot alone).
    #[test]
    fn a_round_without_counts_leaves_the_last_ones_standing() {
        let read = |downloads: Option<Downloads>| GitHubRead {
            release: None,
            cards: None,
            notes: None,
            repo: Repo::default(),
            downloads,
        };
        let mut snapshot = Snapshot::default();
        let counts = Downloads {
            releases: vec![tallied("v1", 3)],
        };
        take_github(&mut snapshot, read(Some(counts.clone())));
        assert_eq!(snapshot.downloads, Some(counts.clone()));
        take_github(&mut snapshot, read(None));
        assert_eq!(snapshot.downloads, Some(counts), "the last ones stand");
        let shared: Shared = Arc::new(RwLock::new(Arc::new(Snapshot::default())));
        install(&shared, |snapshot| take_github(snapshot, read(None)));
        assert_eq!(shared.read().expect("lock").downloads, None);
    }
}
