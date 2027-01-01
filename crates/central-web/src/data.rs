//! The public data the pages show, read by the server (GitHub, Central's
//! directory) and handed to the views: what a release offers, which file
//! suits the visitor's machine, the card status, the gateways.

use serde::{Deserialize, Serialize};

/// A platform Baylee's client is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Platform {
    /// Windows on x86-64.
    WindowsX64,
    /// Windows on ARM64.
    WindowsArm64,
    /// macOS on Apple silicon.
    MacArm64,
    /// macOS on an Intel processor: no release after Baylee 0.4.3 has a file
    /// for it ([`LAST_INTEL_MAC`]). It stays for the downloads counted.
    MacX64,
    /// Linux on x86-64.
    LinuxX64,
    /// Linux on ARM64.
    LinuxArm64,
    /// Android on 64-bit ARM: the test version, since Baylee 0.4.4.
    AndroidArm64,
}

/// The last release that runs on a Mac with an Intel processor (Baylee
/// `baylee:docs/releasing.md` §"No Intel Mac package"); its tag.
pub const LAST_INTEL_MAC: &str = "v0.4.3-beta.o1";

impl Platform {
    /// Every platform, in the order the counts keep them (a new one goes at
    /// the end).
    pub const ALL: [Platform; 7] = [
        Platform::WindowsX64,
        Platform::WindowsArm64,
        Platform::MacArm64,
        Platform::MacX64,
        Platform::LinuxX64,
        Platform::LinuxArm64,
        Platform::AndroidArm64,
    ];

    /// A stable identifier for anchors and tests: `windows-x64`, `mac-arm64`.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Platform::WindowsX64 => "windows-x64",
            Platform::WindowsArm64 => "windows-arm64",
            Platform::MacArm64 => "mac-arm64",
            Platform::MacX64 => "mac-x64",
            Platform::LinuxX64 => "linux-x64",
            Platform::LinuxArm64 => "linux-arm64",
            Platform::AndroidArm64 => "android-arm64",
        }
    }

    /// Its place in [`Platform::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Platform::WindowsX64 => 0,
            Platform::WindowsArm64 => 1,
            Platform::MacArm64 => 2,
            Platform::MacX64 => 3,
            Platform::LinuxX64 => 4,
            Platform::LinuxArm64 => 5,
            Platform::AndroidArm64 => 6,
        }
    }

    /// The operating system's family.
    #[must_use]
    pub const fn os(self) -> Os {
        match self {
            Platform::WindowsX64 | Platform::WindowsArm64 => Os::Windows,
            Platform::MacArm64 | Platform::MacX64 => Os::Mac,
            Platform::LinuxX64 | Platform::LinuxArm64 => Os::Linux,
            Platform::AndroidArm64 => Os::Android,
        }
    }

    /// Whether the site offers a download for it: every platform but the
    /// Intel Mac, whose last files stay with the release that has them.
    #[must_use]
    pub const fn offered(self) -> bool {
        !matches!(self, Platform::MacX64)
    }
}

/// An operating system family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Os {
    /// Windows.
    Windows,
    /// macOS.
    Mac,
    /// Linux.
    Linux,
    /// Android.
    Android,
}

/// What kind of file a release asset is, in the order offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    /// An installer (`.exe`, `.dmg`, `.AppImage`), or Android's app file
    /// (`.apk`).
    Installer,
    /// A Debian package.
    Deb,
    /// An archive to unpack (`.zip`, `.tar.gz`).
    Archive,
}

/// Which platform and kind an asset's file name is, by Baylee's release
/// names (Baylee `baylee:docs/releasing.md` §"Installers", `release.rs`); anything
/// else, checksums and signatures included, is `None`. So is a `-v2`
/// archive: since Baylee 0.2.6 it is a copy of the plain one, kept under its
/// old name for updaters from 0.2.5 (Baylee `baylee:docs/releasing.md` §"The
/// fallback build"), and no build for older processors any more.
#[must_use]
pub fn classify(name: &str) -> Option<(Platform, Kind)> {
    let base = |prefix: &str, suffix: &str| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
            .is_some_and(|middle| !middle.is_empty() && middle.bytes().all(version_byte))
    };
    let rules: [(&str, &str, Platform, Kind); 14] = [
        // added to a release hours after the others, or not at all
        // (Baylee `baylee:docs/mobile.md` §"The Android package of a release")
        (
            "Baylee-",
            "-android-arm64-test.apk",
            Platform::AndroidArm64,
            Kind::Installer,
        ),
        (
            "Baylee-Setup-",
            "-x64.exe",
            Platform::WindowsX64,
            Kind::Installer,
        ),
        (
            "Baylee-Setup-",
            "-arm64.exe",
            Platform::WindowsArm64,
            Kind::Installer,
        ),
        (
            "Baylee-",
            "-aarch64.dmg",
            Platform::MacArm64,
            Kind::Installer,
        ),
        ("Baylee-", "-x86_64.dmg", Platform::MacX64, Kind::Installer),
        (
            "Baylee-",
            "-x86_64.AppImage",
            Platform::LinuxX64,
            Kind::Installer,
        ),
        (
            "Baylee-",
            "-aarch64.AppImage",
            Platform::LinuxArm64,
            Kind::Installer,
        ),
        ("baylee_", "_amd64.deb", Platform::LinuxX64, Kind::Deb),
        ("baylee_", "_arm64.deb", Platform::LinuxArm64, Kind::Deb),
        (
            "baylee-client-",
            "-x86_64-pc-windows-msvc.zip",
            Platform::WindowsX64,
            Kind::Archive,
        ),
        (
            "baylee-client-",
            "-aarch64-pc-windows-msvc.zip",
            Platform::WindowsArm64,
            Kind::Archive,
        ),
        (
            "baylee-client-",
            "-aarch64-apple-darwin.zip",
            Platform::MacArm64,
            Kind::Archive,
        ),
        (
            "baylee-client-",
            "-x86_64-apple-darwin.zip",
            Platform::MacX64,
            Kind::Archive,
        ),
        (
            "baylee-client-",
            "-x86_64-unknown-linux-gnu.tar.gz",
            Platform::LinuxX64,
            Kind::Archive,
        ),
    ];
    if base("baylee-client-", "-aarch64-unknown-linux-gnu.tar.gz") {
        return Some((Platform::LinuxArm64, Kind::Archive));
    }
    rules
        .into_iter()
        .find(|(prefix, suffix, _, _)| base(prefix, suffix))
        .map(|(_, _, platform, kind)| (platform, kind))
}

/// A byte of a `SemVer` version as Baylee names its files.
fn version_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+')
}

/// Where a release file's downloads are counted: one of the platforms,
/// or "other" for a client package whose name says no platform the site
/// knows (a new kind of file, to be named here once it appears).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    /// A package for this platform: its installer, Debian package or
    /// archive, the `-v2` copies of the x86-64 archives included.
    Platform(Platform),
    /// A client package for no platform the site can name.
    Other,
}

/// The endings of a file a person downloads to install or unpack the
/// client; checksums, signatures, profiles and notes end otherwise.
const PACKAGES: [&str; 16] = [
    ".zip",
    ".tar.gz",
    ".tgz",
    ".tar.xz",
    ".tar.zst",
    ".dmg",
    ".pkg",
    ".exe",
    ".msi",
    ".msix",
    ".appimage",
    ".deb",
    ".rpm",
    ".apk",
    ".aab",
    ".ipa",
];

/// The files of a release that are not the client: the engine the client
/// fetches for a local game (`baylee-engine-local-<target>-<commit>.zip`)
/// and the compiler's profiles (`client-<target>-<commit>.profdata`).
const COMPONENTS: [&str; 2] = ["baylee-engine-", "client-"];

/// How a release file's downloads count, by its name: `None` for what is
/// not a client package (`.sig`, `.sha256`, `.minisig`, `.profdata`, the
/// engine's components), else its platform by [`classify`], the `-v2`
/// archives under the plain triple's platform (since Baylee 0.2.6 a copy
/// rewrapped under its old name for updaters from 0.2.5, before it the
/// build for older x86-64 processors: either way that platform), and
/// [`Counted::Other`] for a package nothing here names.
#[must_use]
pub fn counted(name: &str) -> Option<Counted> {
    let lower = name.to_ascii_lowercase();
    if !PACKAGES.iter().any(|ending| lower.ends_with(ending))
        || COMPONENTS.iter().any(|prefix| lower.starts_with(prefix))
    {
        return None;
    }
    let plain = [("-v2.zip", ".zip"), ("-v2.tar.gz", ".tar.gz")]
        .into_iter()
        .find_map(|(old, new)| Some(format!("{}{new}", name.strip_suffix(old)?)));
    let platform = classify(name).or_else(|| classify(plain.as_deref()?));
    Some(platform.map_or(Counted::Other, |(platform, _)| Counted::Platform(platform)))
}

/// Downloads per platform, as GitHub counts its release files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadCounts {
    /// Per platform, in [`Platform::ALL`]'s order.
    pub platforms: [u64; 7],
    /// Client packages for no platform the site can name ([`Counted::Other`]).
    pub other: u64,
}

impl DownloadCounts {
    /// Counts `n` more downloads where `counted` says.
    pub fn add(&mut self, counted: Counted, n: u64) {
        let slot = match counted {
            Counted::Platform(platform) => &mut self.platforms[platform.index()],
            Counted::Other => &mut self.other,
        };
        *slot = slot.saturating_add(n);
    }

    /// The downloads for `platform`.
    #[must_use]
    pub const fn of(&self, platform: Platform) -> u64 {
        self.platforms[platform.index()]
    }

    /// The downloads for every architecture of `os`.
    #[must_use]
    pub fn os(&self, os: Os) -> u64 {
        Platform::ALL
            .into_iter()
            .filter(|platform| platform.os() == os)
            .fold(0, |sum, platform| sum.saturating_add(self.of(platform)))
    }

    /// Every download, "other" included.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.platforms
            .iter()
            .fold(self.other, |sum, n| sum.saturating_add(*n))
    }

    /// These and `more`, added.
    #[must_use]
    pub fn plus(mut self, more: &DownloadCounts) -> DownloadCounts {
        for (n, more) in self.platforms.iter_mut().zip(more.platforms) {
            *n = n.saturating_add(more);
        }
        self.other = self.other.saturating_add(more.other);
        self
    }
}

/// One release's downloads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseDownloads {
    /// The tag, `v0.4.2-beta.o1`.
    pub tag: String,
    /// When it was published, `YYYY-MM-DD`.
    pub date: String,
    /// Its downloads.
    pub counts: DownloadCounts,
}

/// The client's downloads from GitHub, per release: every file a person
/// installs or unpacks, the automatic updates of an installed client
/// included (they download the same archives), so downloads, not people.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Downloads {
    /// Every release with a client package, newest first.
    pub releases: Vec<ReleaseDownloads>,
}

impl Downloads {
    /// The releases counted at most.
    pub const MOST: usize = 200;

    /// The downloads of every release together.
    #[must_use]
    pub fn all(&self) -> DownloadCounts {
        self.releases
            .iter()
            .fold(DownloadCounts::default(), |sum, release| {
                sum.plus(&release.counts)
            })
    }
}

/// One file of a release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    /// The file name.
    pub name: String,
    /// Its platform.
    pub platform: Platform,
    /// Its kind.
    pub kind: Kind,
    /// Its size in bytes.
    pub size: u64,
    /// GitHub's download address (`https://github.com/…`).
    pub url: String,
    /// The `.sha256` beside it, if the release has one.
    pub checksum: Option<String>,
    /// The `.sig` beside it, if the release has one.
    pub signature: Option<String>,
}

/// The newest release of Baylee's client, as the download page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// The tag, `v0.1.1-beta.9b`.
    pub tag: String,
    /// The release page on GitHub.
    pub page: String,
    /// When it was published, `YYYY-MM-DD`.
    pub date: String,
    /// Whether GitHub marks it a pre-release (every beta is one).
    pub prerelease: bool,
    /// Its client files, by platform and kind.
    pub files: Vec<ReleaseFile>,
    /// Android's test version of an older release, while this one has none
    /// of its own yet (it joins a release hours after the others).
    #[serde(default)]
    pub android_before: Option<AndroidBefore>,
}

/// The newest older release with an Android package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidBefore {
    /// Its tag, `v0.4.4-beta.o1`.
    pub tag: String,
    /// Its page on GitHub.
    pub page: String,
    /// When it was published, `YYYY-MM-DD`.
    pub date: String,
    /// Its package.
    pub file: ReleaseFile,
    /// Whether it speaks the protocol of the newest release, and so of a
    /// server that runs it: a server lets no client with another to a table
    /// (Baylee `baylee:docs/protocol.md` §"Which side checks the protocol"). One
    /// that does not is not offered any more.
    pub works: bool,
}

impl Release {
    /// The file to offer first for `platform`: an installer, then a Debian
    /// package, then an archive; a fallback build only when nothing else is.
    #[must_use]
    pub fn best(&self, platform: Platform) -> Option<&ReleaseFile> {
        self.files
            .iter()
            .filter(|file| file.platform == platform && platform.offered())
            .min_by_key(|file| file.kind)
    }

    /// Every file for `platform`, in the order offered (none for one the
    /// site does not offer, [`Platform::offered`]).
    #[must_use]
    pub fn for_platform(&self, platform: Platform) -> Vec<&ReleaseFile> {
        let mut files: Vec<&ReleaseFile> = self
            .files
            .iter()
            .filter(|file| file.platform == platform && platform.offered())
            .collect();
        files.sort_by_key(|file| file.kind);
        files
    }
}

/// What the request says about the visitor's machine: the user agent,
/// corrected by client hints where the browser sends them. What cannot be
/// told is said, never guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// The platform to offer first, if one can be named.
    pub platform: Option<Platform>,
    /// The architecture was read (client hints), not assumed.
    pub sure: bool,
    /// A phone or tablet. On Android `platform` names the test version, on an
    /// iPhone or iPad there is none.
    pub mobile: bool,
}

/// The machine from a request's `User-Agent` and its client hints
/// (`Sec-CH-UA-Platform`, `Sec-CH-UA-Arch`, `Sec-CH-UA-Bitness`), each as
/// sent (hints are quoted strings).
#[must_use]
pub fn machine(
    agent: &str,
    platform: Option<&str>,
    arch: Option<&str>,
    bitness: Option<&str>,
) -> Machine {
    let unquote =
        |value: Option<&str>| value.map(|v| v.trim().trim_matches('"').to_ascii_lowercase());
    let (hint_os, hint_arch, hint_bits) = (unquote(platform), unquote(arch), unquote(bitness));
    let ua = agent.to_ascii_lowercase();
    let android = match hint_os.as_deref() {
        Some(os) => os == "android",
        None => ua.contains("android"),
    };
    let mobile = android
        || ua.contains("android")
        || ua.contains("iphone")
        || ua.contains("ipad")
        || ua.contains("ipod");
    let os = match hint_os.as_deref() {
        Some("windows") => Some(Os::Windows),
        Some("macos") => Some(Os::Mac),
        Some("linux") => Some(Os::Linux),
        Some("android") => Some(Os::Android),
        Some("ios" | "chrome os" | "chromeos") => None,
        _ if android => Some(Os::Android),
        _ if mobile || ua.contains("cros") => None,
        _ if ua.contains("windows") => Some(Os::Windows),
        _ if ua.contains("mac os x") || ua.contains("macintosh") => Some(Os::Mac),
        _ if ua.contains("linux") || ua.contains("x11") => Some(Os::Linux),
        _ => None,
    };
    let hinted = match (hint_arch.as_deref(), hint_bits.as_deref()) {
        (Some("arm"), _) => Some(true),
        (Some("x86"), Some("64")) => Some(false),
        _ => None,
    };
    let ua_arm = ua.contains("arm64") || ua.contains("aarch64");
    let mobile = mobile || hint_os.as_deref() == Some("ios");
    let (platform, sure) = match (os, hinted) {
        (Some(Os::Windows), Some(arm)) => (
            Some(if arm {
                Platform::WindowsArm64
            } else {
                Platform::WindowsX64
            }),
            true,
        ),
        (Some(Os::Windows), None) => (
            Some(if ua_arm {
                Platform::WindowsArm64
            } else {
                Platform::WindowsX64
            }),
            false,
        ),
        (Some(Os::Mac), Some(arm)) => (
            Some(if arm {
                Platform::MacArm64
            } else {
                Platform::MacX64
            }),
            true,
        ),
        // Safari and Firefox say "Intel Mac OS X" on every Mac.
        (Some(Os::Mac), None) => (Some(Platform::MacArm64), false),
        (Some(Os::Linux), Some(arm)) => (
            Some(if arm {
                Platform::LinuxArm64
            } else {
                Platform::LinuxX64
            }),
            true,
        ),
        (Some(Os::Linux), None) => (
            Some(if ua_arm {
                Platform::LinuxArm64
            } else {
                Platform::LinuxX64
            }),
            ua.contains("x86_64") || ua_arm,
        ),
        // the one build there is; a browser seldom names the processor
        (Some(Os::Android), _) => (Some(Platform::AndroidArm64), false),
        (None, _) => (None, false),
    };
    Machine {
        platform: platform.filter(|platform| !mobile || platform.os() == Os::Android),
        sure,
        mobile,
    }
}

/// The card status of the newest release (Baylee's `sets.json` totals).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStats {
    /// Cards implemented and tested.
    pub implemented: u64,
    /// Cards implemented by the generator, not yet tested.
    pub generated: u64,
    /// Cards that work in part.
    pub partial: u64,
    /// Every card there is (the ledger's rows).
    pub total: u64,
}

/// Where the card status was read and of when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStatus {
    /// The numbers.
    pub stats: CardStats,
    /// The release tag the numbers belong to.
    pub tag: String,
    /// When Baylee's tool wrote them, `YYYY-MM-DD`.
    pub date: String,
    /// Every set, newest first, as far as the file said it plainly
    /// ([`SetCoverage::checked`]); empty where it said nothing.
    #[serde(default)]
    pub sets: Vec<SetCoverage>,
}

/// One release's changes as its notes on GitHub list them, for the
/// changelog (`/en/changelog`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseNote {
    /// The tag, `v0.3.3-beta.o1`.
    pub tag: String,
    /// Its page on GitHub, below Baylee's releases.
    pub page: String,
    /// When it was published, `YYYY-MM-DD`.
    pub date: String,
    /// What changed, in the notes' order.
    pub changes: Vec<Change>,
}

/// One change of a release: its title and the pull request that made it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// One line of text, as the notes title it.
    pub title: String,
    /// The pull request, `https://github.com/AceVik/baylee/pull/536`.
    pub link: Option<String>,
}

impl ReleaseNote {
    /// The releases the changelog lists, newest first.
    pub const MOST: usize = 12;
    /// The changes one release lists at most.
    pub const CHANGES: usize = 80;
}

/// One set's cards in the newest release (Baylee's `sets.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetCoverage {
    /// Its code, `lea`.
    pub code: String,
    /// Its name, `Limited Edition Alpha`.
    pub name: String,
    /// The day it was released, `YYYY-MM-DD`.
    pub released: String,
    /// Cards implemented and tested.
    pub implemented: u64,
    /// Cards the generator implemented.
    pub generated: u64,
    /// Cards that work in part.
    pub partial: u64,
    /// Cards that will never be built (ante, dexterity, subgames).
    pub never: u64,
    /// Every card of the set.
    pub total: u64,
}

impl SetCoverage {
    /// The most sets a file may name; more is not a list to show.
    pub const MOST: usize = 2_000;

    /// The cards that play, the partly implemented ones included.
    #[must_use]
    pub fn playable(&self) -> u64 {
        self.implemented
            .saturating_add(self.generated)
            .saturating_add(self.partial)
    }

    /// Whether every card of the set that can be built plays as printed.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.total > 0
            && self.partial == 0
            && self
                .implemented
                .saturating_add(self.generated)
                .saturating_add(self.never)
                >= self.total
    }

    /// The set as the page may show it: a short code of letters and
    /// digits, a name of one line of printable text, a date, and counts
    /// that add up within the total; anything else is not shown.
    #[must_use]
    pub fn checked(self) -> Option<SetCoverage> {
        let code_ok = !self.code.is_empty()
            && self.code.len() <= 12
            && self.code.bytes().all(|b| b.is_ascii_alphanumeric());
        let name_ok = !self.name.trim().is_empty()
            && self.name.chars().count() <= 120
            && !self.name.chars().any(char::is_control);
        let date_ok = self.released.len() == 10
            && self.released.bytes().enumerate().all(|(at, b)| match at {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            });
        let counted = self
            .playable()
            .checked_add(self.never)
            .is_some_and(|sum| sum <= self.total);
        (code_ok && name_ok && date_ok && counted).then_some(self)
    }
}

/// A gateway of Central's public directory, checked as `central-client`
/// checks it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gateway {
    /// Its canonical origin.
    pub origin: String,
    /// The name its operator gave it.
    pub name: String,
    /// The version it reports.
    pub version: String,
    /// Its website, on its own origin.
    pub website: String,
    /// A heartbeat arrived within the last 90 seconds.
    pub online: bool,
    /// The origin Central's API calls official (`Endpoint::is_official`):
    /// the server lists it first, and the pages do not mark it (owner,
    /// 12.11.2026: there are no official gateways).
    pub official: bool,
    /// What it says is happening on it right now, if it reports that
    /// (Central's public figures): absent for a gateway that does not.
    #[serde(default)]
    pub activity: Option<Activity>,
}

/// A gateway's own counts as Central passes them on: its claim, which
/// nobody can check, each bounded by Central (`GatewayActivity::MOST`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    /// Players connected.
    pub players: u32,
    /// Of those, the players seated in a running game.
    pub playing: u32,
    /// Tables open to join.
    pub tables: u32,
    /// Games running.
    pub games: u32,
}

/// The gateways' reports added up, for the start page's strip: players
/// connected, those of them in a game, open tables and games, in that
/// order. `None` while no online gateway reports anything (a number nobody
/// reported is not shown as zero).
#[must_use]
pub fn activity_of(gateways: &[Gateway]) -> Option<(u64, u64, u64, u64)> {
    let mut reported = gateways
        .iter()
        .filter(|gateway| gateway.online)
        .filter_map(|gateway| gateway.activity)
        .peekable();
    reported.peek()?;
    Some(reported.fold((0, 0, 0, 0), |sum, activity| {
        (
            sum.0 + u64::from(activity.players),
            sum.1 + u64::from(activity.playing),
            sum.2 + u64::from(activity.tables),
            sum.3 + u64::from(activity.games),
        )
    }))
}

/// How often the site's pages were opened: one number for all of them and
/// every visitor together, and the day the count began.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Views {
    /// The pages opened since `since`.
    pub count: u64,
    /// The day the count began, `YYYY-MM-DD`.
    pub since: String,
}

/// The places the developer is given to (Baylee `baylee:docs/legal.md`,
/// "Donations"), each under his developer name and not the project's: the
/// platform's own name and the address, in the order they are shown.
pub const GIVING: [(&str, &str); 3] = [
    ("GitHub Sponsors", "https://github.com/sponsors/AceVik"),
    ("Liberapay", "https://liberapay.com/AceVik"),
    ("Ko-fi", "https://ko-fi.com/acevik"),
];

/// What is given through one donation platform regularly: the amount a
/// month, in euro cents, and by how many. Nothing else of a platform's
/// answer is kept, and nothing in it names anybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Monthly {
    /// What is given a month, in euro cents (another currency converted).
    pub month: u64,
    /// How many people give.
    pub supporters: u64,
}

/// The donations given once, added up: each in euro cents at the rate of
/// the day it came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Once {
    /// Their sum, in euro cents.
    pub total: u64,
    /// How many there were.
    pub count: u64,
    /// The day the count began, `YYYY-MM-DD`.
    pub since: String,
}

impl Once {
    /// The day the count began, where [`Once::since`] is a date of the shape
    /// `YYYY-MM-DD`: a page shows nothing else of this text.
    #[must_use]
    pub fn day(&self) -> Option<&str> {
        let bytes = self.since.as_bytes();
        let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
        let shaped = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && digits(0..4)
            && digits(5..7)
            && digits(8..10);
        let part = |range: std::ops::Range<usize>| self.since[range].parse::<u8>().ok();
        (shaped
            && part(5..7).is_some_and(|month| (1..=12).contains(&month))
            && part(8..10).is_some_and(|day| (1..=31).contains(&day)))
        .then_some(self.since.as_str())
    }
}

/// How much of the monthly goal is covered, by platform, and what was
/// given once. A platform is absent until its figure is known: Liberapay
/// publishes one for anybody; GitHub Sponsors' needs a token and Ko-fi's a
/// webhook, which Baylee Central holds and this site never does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Funding {
    /// GitHub Sponsors: the estimated monthly income.
    #[serde(default)]
    pub github: Option<Monthly>,
    /// Liberapay: what is received a week, as a month's amount.
    #[serde(default)]
    pub liberapay: Option<Monthly>,
    /// Ko-fi: the memberships' payments of the last month.
    #[serde(default)]
    pub kofi: Option<Monthly>,
    /// The donations given once, on any platform.
    #[serde(default)]
    pub once: Option<Once>,
}

impl Funding {
    /// The goal the owner set on every platform (18.11.2026): what
    /// development and operation cost a month, in euro cents.
    pub const GOAL: u64 = 80_000;

    /// The three platforms in the order they are shown ([`GIVING`]'s),
    /// each with its key, its name and its figure if it is known.
    #[must_use]
    pub const fn platforms(&self) -> [(&'static str, &'static str, Option<Monthly>); 3] {
        [
            ("github", GIVING[0].0, self.github),
            ("liberapay", GIVING[1].0, self.liberapay),
            ("kofi", GIVING[2].0, self.kofi),
        ]
    }

    /// What is covered a month, in euro cents, and by how many people,
    /// over the platforms whose figure is known; `None` while none is.
    #[must_use]
    pub fn covered(&self) -> Option<(u64, u64)> {
        self.platforms()
            .into_iter()
            .filter_map(|(_, _, monthly)| monthly)
            .map(|monthly| (monthly.month, monthly.supporters))
            .reduce(|sum, part| (sum.0.saturating_add(part.0), sum.1.saturating_add(part.1)))
    }

    /// The share of the goal that `month` euro cents cover, in whole per
    /// cent, at most a hundred; anything given at all shows as one.
    #[must_use]
    pub const fn percent(month: u64) -> u64 {
        let percent = month.saturating_mul(100) / Self::GOAL;
        if percent > 100 {
            100
        } else if percent == 0 && month > 0 {
            1
        } else {
            percent
        }
    }
}

/// A page of the signed-in area (`/{lang}/account/…`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Section {
    /// `/account`: the handle and what needs the person.
    Home,
    /// `/account/chat`: the messenger's conversations.
    Chat,
    /// `/account/contacts`: the messenger's contacts.
    Contacts,
    /// `/account/profile`: the display name and the recovery code.
    Profile,
    /// `/account/security`: the sessions, signing out.
    Security,
    /// `/account/privacy`: the export and the deletion.
    Privacy,
    /// `/account/gateways`: registered gateways and their tokens.
    Gateways,
    /// `/account/notifications`: Web Push on this device.
    Notifications,
    /// `/account/admin`: an administrator makes a reset code for an
    /// account (`docs/accounts/account-reset.md`). In no navigation: the overview
    /// leads an administrator to it, and it shows nothing to anyone else.
    Admin,
    /// `/account/admin/overview`: the administration's counts, each leading
    /// to the page where the work is.
    AdminOverview,
    /// `/account/admin/users`: every account, newest first, and a search.
    AdminUsers,
    /// `/account/admin/users/<its id in hex>`: one account and its changes.
    /// An address with a part the visitor chooses: [`Section::slug`] gives
    /// its list's, and `Page::path` adds the id.
    AdminUser([u8; 16]),
    /// `/account/admin/games`: every finished ranked game of a period, by
    /// format and by who sat at the table (Central's
    /// `docs/administration.md` §"Ranked games (18 December 2026)").
    AdminGames,
    /// `/account/admin/stats`: counts of accounts, ranked games, leagues,
    /// hosts and activity over a period (Central's `docs/administration.md`
    /// §"Statistics (18 December 2026)").
    AdminStats,
    /// `/account/admin/gateways`: the registered gateways, their approval
    /// and their tokens.
    AdminGateways,
    /// `/account/admin/audit`: what administrators and the operator did.
    AdminAudit,
    /// `/account/admin/legacy`: what is left of the legacy store.
    AdminLegacy,
    /// `/account/admin/ai`: the AI players, the settings for every AI and
    /// the runner tokens (`docs/play/ai-players.md` §1, §2, §5).
    AdminAi,
    /// `/account/admin/ai/<its id in hex>`: one AI player with its decks,
    /// its ratings and its prompt (`docs/play/ai-setup.md` §11). Its address is
    /// read as [`Section::AdminUser`]'s.
    AdminAiPlayer([u8; 16]),
    /// `/account/admin/assistant`: the assistant's provider, key, tiers and
    /// limits (`docs/website/assistant-settings.md` §8).
    AdminAssistant,
    /// `/account/admin/pictures`: the reported profile pictures, an
    /// account's case and their moderation (`docs/accounts/profile-pictures.md`).
    AdminPictures,
    /// `/account/admin/feedback`: bug and crash reports, triaged
    /// (`docs/operations/reports.md`). As `Admin`: in no navigation, and nothing for
    /// anyone without the role.
    Feedback,
    /// `/account/admin/feedback-tokens`: the report tokens, their making and
    /// their revocation (`docs/operations/report-tokens.md` §"Report tokens").
    FeedbackTokens,
    /// `/account/admin/feedback/<id in hex>`: one report. Every report's
    /// address is this one page (`Page::from_slug`); the island reads the
    /// id from the address, so neither the page nor its cache holds one.
    /// Its own path is the list's.
    Report,
}

impl Section {
    /// Every section in the navigation, in its order. The administration
    /// is not among them: the navigation is the same for everyone.
    pub const ALL: [Section; 8] = [
        Section::Home,
        Section::Chat,
        Section::Contacts,
        Section::Profile,
        Section::Security,
        Section::Privacy,
        Section::Notifications,
        Section::Gateways,
    ];

    /// Every section with a fixed address: the navigation's and the
    /// administration's. One account's page (`AdminUser`) and one AI's
    /// (`AdminAiPlayer`) have an address per account and are read by
    /// [`Section::account_page`] apart.
    pub const ROUTED: [Section; 22] = [
        Section::Home,
        Section::Chat,
        Section::Contacts,
        Section::Profile,
        Section::Security,
        Section::Privacy,
        Section::Notifications,
        Section::Gateways,
        Section::Admin,
        Section::AdminOverview,
        Section::AdminUsers,
        Section::AdminGames,
        Section::AdminStats,
        Section::AdminGateways,
        Section::AdminAudit,
        Section::AdminLegacy,
        Section::AdminAi,
        Section::AdminAssistant,
        Section::AdminPictures,
        Section::Feedback,
        Section::FeedbackTokens,
        Section::Report,
    ];

    /// The path after `/{lang}/`; one account's or AI's page gives its
    /// list's.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Section::Home => "account",
            Section::Chat => "account/chat",
            Section::Contacts => "account/contacts",
            Section::Profile => "account/profile",
            Section::Security => "account/security",
            Section::Privacy => "account/privacy",
            Section::Gateways => "account/gateways",
            Section::Notifications => "account/notifications",
            Section::Admin => "account/admin",
            Section::AdminOverview => "account/admin/overview",
            Section::AdminUsers | Section::AdminUser(_) => "account/admin/users",
            Section::AdminGames => "account/admin/games",
            Section::AdminStats => "account/admin/stats",
            Section::AdminGateways => "account/admin/gateways",
            Section::AdminAudit => "account/admin/audit",
            Section::AdminLegacy => "account/admin/legacy",
            Section::AdminAi | Section::AdminAiPlayer(_) => "account/admin/ai",
            Section::AdminAssistant => "account/admin/assistant",
            Section::AdminPictures => "account/admin/pictures",
            Section::Feedback | Section::Report => "account/admin/feedback",
            Section::FeedbackTokens => "account/admin/feedback-tokens",
        }
    }

    /// Whether it is a page of the administration: for administrators
    /// only, which the island decides, since the server cannot know.
    #[must_use]
    pub const fn admin(self) -> bool {
        matches!(
            self,
            Section::Admin
                | Section::AdminOverview
                | Section::AdminUsers
                | Section::AdminUser(_)
                | Section::AdminGames
                | Section::AdminStats
                | Section::AdminGateways
                | Section::AdminAudit
                | Section::AdminLegacy
                | Section::AdminAi
                | Section::AdminAiPlayer(_)
                | Section::AdminAssistant
                | Section::AdminPictures
                | Section::FeedbackTokens
        )
    }

    /// Whether it is under `/{lang}/account/admin`: the administration's
    /// pages and the feedback's. Their island is the administration's
    /// (`Administration`), in a module of its own that no other page loads
    /// (`docs/decisions/website-moderation.md` §27).
    #[must_use]
    pub const fn administration(self) -> bool {
        self.admin() || matches!(self, Section::Feedback | Section::Report)
    }

    /// One account's or one AI player's page, at `slug` (after `/{lang}/`):
    /// the account's id as 32 lowercase hex digits after the list's path,
    /// and nothing else.
    #[must_use]
    pub fn account_page(slug: &str) -> Option<Section> {
        if let Some(hex) = slug.strip_prefix("account/admin/ai/") {
            return id_from_hex(hex).map(Section::AdminAiPlayer);
        }
        let hex = slug.strip_prefix("account/admin/users/")?;
        id_from_hex(hex).map(Section::AdminUser)
    }

    /// The page of the administration at `slug` (after `/{lang}/`), as the
    /// server routes it (`Page::from_slug`): one report, a page with a fixed
    /// address, or one account; `None` for every other address. The
    /// administration's island reads it when the address changes under it
    /// (`nav.js` keeps the island from page to page).
    #[must_use]
    pub fn administration_at(slug: &str) -> Option<Section> {
        if slug
            .strip_prefix("account/admin/feedback/")
            .is_some_and(|id| id_from_hex(id).is_some())
        {
            return Some(Section::Report);
        }
        Section::ROUTED
            .into_iter()
            .find(|section| {
                section.administration() && *section != Section::Report && section.slug() == slug
            })
            .or_else(|| Section::account_page(slug))
    }
}

/// An id as the addresses write it: 32 lowercase hex digits.
#[must_use]
pub fn id_hex(id: &[u8; 16]) -> String {
    use std::fmt::Write as _;
    id.iter().fold(String::with_capacity(32), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// The id that `text` writes as 32 lowercase hex digits, and only then: no
/// other length, case or character, so that one id has one address.
#[must_use]
pub fn id_from_hex(text: &str) -> Option<[u8; 16]> {
    let bytes = text.as_bytes();
    if bytes.len() != 32 || !bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut id = [0_u8; 16];
    for (at, pair) in bytes.as_chunks::<2>().0.iter().enumerate() {
        let digits = std::str::from_utf8(pair).ok()?;
        id[at] = u8::from_str_radix(digits, 16).ok()?;
    }
    Some(id)
}

/// The repository's state for the home page's status strip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repo {
    /// The newest run of the CI workflow on `main` passed, failed, or is unknown.
    pub ci: Option<bool>,
    /// The newest commit on `main`: its short id and date.
    pub commit: Option<(String, String)>,
    /// That commit's subject, its first line, at most 120 characters: text.
    #[serde(default)]
    pub subject: Option<String>,
    /// How many stars the repository has.
    #[serde(default)]
    pub stars: Option<u64>,
    /// How many issues are open.
    #[serde(default)]
    pub issues: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A funding file says each platform's month; a field it does not
    /// know is passed over, and a file of the first shape (a week's amount
    /// under other names) is no funding at all rather than a wrong figure.
    #[test]
    fn a_funding_file_of_another_shape_is_not_read_as_figures() {
        let now: Funding = serde_json::from_str(
            r#"{"liberapay":{"month":10010,"supporters":3,"later":true},"other":1}"#,
        )
        .expect("today's shape, with fields of a later one");
        assert_eq!(
            now.liberapay,
            Some(Monthly {
                month: 10_010,
                supporters: 3
            })
        );
        assert_eq!(now.covered(), Some((10_010, 3)));
        assert!(
            serde_json::from_str::<Funding>(r#"{"liberapay":{"week":2310,"patrons":3}}"#).is_err()
        );
        assert_eq!(
            serde_json::from_str::<Funding>("{}").expect("empty"),
            Funding::default()
        );
    }

    /// Of the one-time sum's date only a date is shown: four digits, two,
    /// two, a month and a day that exist on a calendar's face.
    #[test]
    fn the_one_time_sum_s_day_is_a_date_or_nothing() {
        let once = |since: &str| Once {
            total: 1,
            count: 1,
            since: since.to_owned(),
        };
        assert_eq!(once("2026-11-18").day(), Some("2026-11-18"));
        for other in [
            "",
            "2026-11-1",
            "2026-11-181",
            "2026/11/18",
            "2026-13-01",
            "2026-00-10",
            "2026-11-00",
            "2026-11-32",
            "20x6-11-18",
            "2026-11-18T00:00:00Z",
            "<b>2026</b>",
            "٢٠٢٦-١١-١٨",
            "2026-1é-18",
        ] {
            assert_eq!(once(other).day(), None, "{other:?}");
        }
    }

    /// One account's page has one address: 32 lowercase hex digits, read
    /// back to the same id; anything else is no page.
    #[test]
    fn an_account_page_has_one_address() {
        let id = [
            0x01, 0x9a, 0x2b, 0x3c, 0x4d, 0x5e, 0x70, 0x80, 0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0,
            0xf0, 0xff,
        ];
        let hex = id_hex(&id);
        assert_eq!(hex, "019a2b3c4d5e708090a0b0c0d0e0f0ff");
        assert_eq!(id_from_hex(&hex), Some(id));
        assert_eq!(
            Section::account_page(&format!("account/admin/users/{hex}")),
            Some(Section::AdminUser(id))
        );
        assert_eq!(
            Section::account_page(&format!("account/admin/ai/{hex}")),
            Some(Section::AdminAiPlayer(id))
        );
        for bad in [
            String::new(),
            hex.to_uppercase(),
            hex[..31].to_owned(),
            format!("{hex}0"),
            format!("{}g", &hex[..31]),
            format!("+{}", &hex[..31]),
            format!("{hex}/"),
            format!(" {}", &hex[..31]),
        ] {
            assert_eq!(id_from_hex(&bad), None, "{bad}");
            for list in ["users", "ai"] {
                let slug = format!("account/admin/{list}/{bad}");
                assert_eq!(Section::account_page(&slug), None, "{slug}");
            }
        }
        assert_eq!(
            Section::account_page(&format!("account/admin/user/{hex}")),
            None
        );
        assert_eq!(Section::account_page(&format!("account/users/{hex}")), None);
        // the administration's pages say so; the area's own do not
        let admin = Section::ROUTED.iter().filter(|s| s.admin()).count();
        assert_eq!(admin, 12);
        assert!(Section::AdminUser(id).admin());
        assert!(Section::ALL.iter().all(|s| !s.admin()));
        assert_eq!(Section::AdminUser(id).slug(), Section::AdminUsers.slug());
        assert!(Section::AdminAiPlayer(id).admin());
        assert_eq!(Section::AdminAiPlayer(id).slug(), Section::AdminAi.slug());
    }

    /// The administration's island reads its page from the address as the
    /// server routes it, and no page outside the administration.
    #[test]
    fn the_administration_is_read_from_its_address() {
        for section in Section::ROUTED {
            let read = Section::administration_at(section.slug());
            match section {
                // one report's address has its id; without one it is the list
                Section::Report => assert_eq!(read, Some(Section::Feedback)),
                section if section.administration() => assert_eq!(read, Some(section)),
                _ => assert_eq!(read, None, "{section:?}"),
            }
        }
        let hex = "0123456789abcdef0123456789abcdef";
        let id = id_from_hex(hex).expect("hex");
        assert_eq!(
            Section::administration_at(&format!("account/admin/users/{hex}")),
            Some(Section::AdminUser(id))
        );
        assert_eq!(
            Section::administration_at(&format!("account/admin/ai/{hex}")),
            Some(Section::AdminAiPlayer(id))
        );
        assert_eq!(
            Section::administration_at(&format!("account/admin/feedback/{hex}")),
            Some(Section::Report)
        );
        for other in [
            "",
            "account/admin/",
            "account/admin/feedback/",
            "account/admin/feedback/xyz",
            "account/admin/users/",
            "account/admin/nowhere",
            "gateways",
        ] {
            assert_eq!(Section::administration_at(other), None, "{other}");
        }
    }

    #[test]
    fn release_names() {
        let cases = [
            (
                "Baylee-Setup-0.1.1-beta.9b-x64.exe",
                Some((Platform::WindowsX64, Kind::Installer)),
            ),
            (
                "Baylee-0.2.0-aarch64.dmg",
                Some((Platform::MacArm64, Kind::Installer)),
            ),
            (
                "Baylee-0.2.0-x86_64.AppImage",
                Some((Platform::LinuxX64, Kind::Installer)),
            ),
            (
                "baylee_0.2.0-beta.o1_arm64.deb",
                Some((Platform::LinuxArm64, Kind::Deb)),
            ),
            (
                "baylee-client-0.2.0-x86_64-pc-windows-msvc.zip",
                Some((Platform::WindowsX64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-aarch64-unknown-linux-gnu.tar.gz",
                Some((Platform::LinuxArm64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-x86_64-pc-windows-msvc.zip.sha256",
                None,
            ),
            (
                "baylee-client-0.2.0-x86_64-unknown-linux-gnu.tar.gz",
                Some((Platform::LinuxX64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-beta.o1-x86_64-apple-darwin.zip",
                Some((Platform::MacX64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-aarch64-apple-darwin.zip",
                Some((Platform::MacArm64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-aarch64-pc-windows-msvc.zip",
                Some((Platform::WindowsArm64, Kind::Archive)),
            ),
            (
                "baylee-client-0.2.0-x86_64-pc-windows-msvc-v2.zip.sig",
                None,
            ),
            // the `-v2` copies for old updaters are not offered (the plain
            // archive is the same program), nor any other level or name
            ("baylee-client-0.2.0-x86_64-pc-windows-msvc-v2.zip", None),
            ("baylee-client-0.2.0-x86_64-apple-darwin-v2.zip", None),
            (
                "baylee-client-0.2.0-x86_64-unknown-linux-gnu-v2.tar.gz",
                None,
            ),
            ("baylee-client-0.2.0-x86_64-pc-windows-msvc-v3.zip", None),
            (
                "baylee-client-0.2.0-aarch64-unknown-linux-gnu-v2.tar.gz",
                None,
            ),
            ("baylee-client-0.2.0-aarch64-apple-darwin-v2.zip", None),
            ("Baylee-0.2.0-x86_64-v2.AppImage", None),
            ("baylee_0.2.0_amd64-v2.deb", None),
            ("Baylee-Setup-0.2.0-x64-v2.exe", None),
            (
                "Baylee-0.4.4-beta.o1-android-arm64-test.apk",
                Some((Platform::AndroidArm64, Kind::Installer)),
            ),
            ("Baylee-0.4.4-beta.o1-android-arm64-test.apk.sha256", None),
            ("Baylee-0.4.4-beta.o1-android-arm64-test.apk.sig", None),
            ("Baylee--android-arm64-test.apk", None),
            ("Baylee-0.4.4-android-arm64.apk", None),
            ("Baylee-0.4.4-android-x86_64-test.apk", None),
            ("Baylee-Setup--x64.exe", None),
            ("Baylee-Setup-1 2-x64.exe", None),
            ("evil-Baylee-0.2.0-aarch64.dmg", None),
        ];
        for (name, want) in cases {
            assert_eq!(classify(name), want, "{name}");
        }
    }

    #[test]
    fn machines() {
        let mac_safari = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
        assert_eq!(
            machine(mac_safari, None, None, None),
            Machine {
                platform: Some(Platform::MacArm64),
                sure: false,
                mobile: false
            }
        );
        assert_eq!(
            machine(
                mac_safari,
                Some("\"macOS\""),
                Some("\"x86\""),
                Some("\"64\"")
            )
            .platform,
            Some(Platform::MacX64)
        );
        let win = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
        assert_eq!(
            machine(win, Some("\"Windows\""), Some("\"arm\""), Some("\"64\"")),
            Machine {
                platform: Some(Platform::WindowsArm64),
                sure: true,
                mobile: false
            }
        );
        assert_eq!(
            machine(win, None, None, None).platform,
            Some(Platform::WindowsX64)
        );
        let android = "Mozilla/5.0 (Linux; Android 15; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36";
        let test_version = Machine {
            platform: Some(Platform::AndroidArm64),
            sure: false,
            mobile: true,
        };
        // a phone, a tablet (no "Mobile" in its agent), Firefox, and Chrome
        // asked for the desktop's site, whose hint still says what it is
        let tablet = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
        let firefox = "Mozilla/5.0 (Android 15; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0";
        for agent in [android, tablet, firefox] {
            assert_eq!(machine(agent, None, None, None), test_version, "{agent}");
        }
        assert_eq!(
            machine(android, Some("\"Android\""), Some("\"\""), None),
            test_version
        );
        assert_eq!(
            machine(
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36",
                Some("\"Android\""),
                None,
                None
            ),
            test_version
        );
        // an iPhone and an iPad are phones and tablets nothing is made for
        for agent in [
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (iPad; CPU OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.6 Mobile/15E148 Safari/604.1",
        ] {
            assert_eq!(
                machine(agent, None, None, None),
                Machine {
                    platform: None,
                    sure: false,
                    mobile: true
                },
                "{agent}"
            );
        }
        let linux = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
        assert_eq!(
            machine(linux, None, None, None),
            Machine {
                platform: Some(Platform::LinuxX64),
                sure: true,
                mobile: false
            }
        );
    }

    /// No release after 0.4.3 has a file for an Intel Mac, and the site
    /// offers none of an older release's either: such a Mac is led to the
    /// last release that runs there.
    #[test]
    fn an_intel_mac_is_offered_no_file() {
        let name = "Baylee-0.4.3-beta.o1-x86_64.dmg";
        let (platform, kind) = classify(name).expect("a file the counts know");
        assert_eq!(platform, Platform::MacX64);
        let release = Release {
            tag: LAST_INTEL_MAC.into(),
            page: String::new(),
            date: String::new(),
            prerelease: true,
            android_before: None,
            files: vec![ReleaseFile {
                name: name.into(),
                platform,
                kind,
                size: 1,
                url: String::new(),
                checksum: None,
                signature: None,
            }],
        };
        assert!(release.best(Platform::MacX64).is_none());
        assert_eq!(
            release.for_platform(Platform::MacX64),
            Vec::<&ReleaseFile>::new()
        );
        for platform in Platform::ALL {
            assert_eq!(platform.offered(), platform != Platform::MacX64);
            assert_eq!(Platform::ALL[platform.index()], platform);
        }
    }

    #[test]
    fn best_file_prefers_installers_and_leaves_the_v2_copy_out() {
        // as a release is read: a name that is no offered file is skipped
        let files = [
            "baylee-client-1-x86_64-unknown-linux-gnu-v2.tar.gz",
            "baylee-client-1-x86_64-unknown-linux-gnu.tar.gz",
            "baylee_1_amd64.deb",
            "Baylee-1-x86_64.AppImage",
        ]
        .into_iter()
        .filter_map(|name| {
            let (platform, kind) = classify(name)?;
            Some(ReleaseFile {
                name: name.into(),
                platform,
                kind,
                size: 1,
                url: String::new(),
                checksum: None,
                signature: None,
            })
        })
        .collect();
        let release = Release {
            tag: "v1".into(),
            page: String::new(),
            date: String::new(),
            prerelease: false,
            files,
            android_before: None,
        };
        assert_eq!(
            release.best(Platform::LinuxX64).map(|f| f.kind),
            Some(Kind::Installer)
        );
        let kinds: Vec<Kind> = release
            .for_platform(Platform::LinuxX64)
            .iter()
            .map(|f| f.kind)
            .collect();
        assert_eq!(kinds, [Kind::Installer, Kind::Deb, Kind::Archive]);
        assert!(release.best(Platform::MacArm64).is_none());
    }
}
