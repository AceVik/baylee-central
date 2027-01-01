//! The operator's settings, `/etc/baylee-central/deploy-hook.env`: root's, one
//! `KEY=VALUE` a line. The shell hook this program replaced read the same file,
//! so its settings go on; the ones about compiling are passed over.
//!
//! A line this program does not understand stops it. A misspelt
//! `AUTO_UPDATE=off` that was passed over would leave the updates on.

use crate::fail::{During as _, Fail, Result};
use central_api::Deployment;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

/// Where the settings are.
pub const FILE: &str = "/etc/baylee-central/deploy-hook.env";

/// Whether releases are installed without a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auto {
    On,
    Off,
    /// The setting says something else, which counts as off.
    Unclear(String),
}

/// Where everything is and what it is called.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Which deployment this machine has: the names its programs answer to, and
    /// what the rehearsal's documents say. Central's own document says it too;
    /// this program never reads that one, for it holds secrets. Where the two
    /// disagree Central refuses the name it is asked by and the installation
    /// goes back.
    pub deployment: Deployment,
    pub auto: Auto,
    /// GitHub's list of the releases.
    pub releases: String,
    /// Where a release's files are, below its tag.
    pub downloads: String,
    /// The public keys a package may be signed with.
    pub keys: PathBuf,
    /// Central's directory: its programs, its packages, its recorded commit.
    pub central: PathBuf,
    /// This program's own: its state and the dumps, root's alone.
    pub own: PathBuf,
    /// The service's configuration and the migration's.
    pub config: PathBuf,
    pub migrate: PathBuf,
    pub unit: String,
    pub listen: SocketAddr,
    pub web_bin: PathBuf,
    pub site: PathBuf,
    pub web_unit: String,
    pub web_listen: SocketAddr,
    /// Where Central listens for the website.
    pub browser_listen: SocketAddr,
    pub container: String,
    pub grantor: String,
    pub database: String,
    /// The gateway's sources, which name the revision of Central it links, and
    /// the user they belong to.
    pub baylee: PathBuf,
    pub baylee_user: String,
    /// The gateway deploy's lock and record, and the backup's lock.
    pub gateway_lock: PathBuf,
    pub gateway_record: PathBuf,
    pub backup_lock: PathBuf,
    /// Who is told of a failure; absent, only the log is.
    pub mail: Option<Mail>,
}

/// Who is told of a failure, and by which mailer.
#[derive(Clone, Debug)]
pub struct Mail {
    pub to: String,
    /// The mailer on this machine. Its port is the operator's to say.
    pub mailer: SocketAddr,
    /// The file with this program's token for it.
    pub token: PathBuf,
}

/// Settings of the shell hook that built Central here. Nothing is built any
/// more; a file that still has them is not wrong.
const BUILDING: [&str; 5] = [
    "TARGET_CPU",
    "PGO",
    "PGO_MINUTES",
    "PROFILE_WAIT_MINUTES",
    "PROFILES",
];

impl Settings {
    /// Reads the settings, or the defaults where the file is absent.
    ///
    /// # Errors
    /// When somebody but root may write it, or a line is not understood.
    pub fn load() -> Result<Self> {
        let path = Path::new(FILE);
        if !path.exists() {
            return Self::parse("");
        }
        roots_alone(path)?;
        Self::parse(&std::fs::read_to_string(path).during(FILE)?)
    }

    /// One bad setting must not silence an independent alert route.
    pub fn for_alerts() -> Result<Self> {
        if let Ok(settings) = Self::load() {
            return Ok(settings);
        }
        let path = Path::new(FILE);
        let text = roots_alone(path)
            .ok()
            .and_then(|()| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        Self::alert_lines(&text)
    }

    fn alert_lines(text: &str) -> Result<Self> {
        let subset = |keys: &[&str]| {
            let lines: Vec<&str> = text
                .lines()
                .filter(|line| keys.iter().any(|key| line.trim().starts_with(key)))
                .collect();
            Self::parse(&lines.join("\n"))
        };
        let mut settings = Self::parse("")?;
        if let Ok(central) = subset(&["CONFIG="]) {
            settings.config = central.config;
        }
        if let Ok(mail) = subset(&["MAIL_TO=", "MAILER=", "MAILER_TOKEN="]) {
            settings.mail = mail.mail;
        }
        if let Ok(state) = subset(&["UPDATE_STATE="]) {
            settings.own = state.own;
        }
        Ok(settings)
    }

    /// The settings of a file's text.
    ///
    /// # Errors
    /// When a line is not understood.
    pub fn parse(text: &str) -> Result<Self> {
        let mut said = lines(text)?;
        let deployment = deployment(said.remove("DEPLOYMENT").as_deref())?;
        let mut take = |key: &str, default: &str| said.remove(key).unwrap_or(default.to_owned());
        let auto = match take("AUTO_UPDATE", "on").as_str() {
            "on" => Auto::On,
            "off" => Auto::Off,
            other => Auto::Unclear(other.to_owned()),
        };
        let mut path = |key: &str, default: &str| {
            let path = PathBuf::from(take(key, default));
            // Joined with a relative path, a rename could land anywhere.
            if path.is_absolute() {
                Ok(path)
            } else {
                Err(Fail::new(format!("{key} is not an absolute path")))
            }
        };
        let central = path("CENTRAL_ROOT", "/opt/baylee-central")?;
        let own = path("UPDATE_STATE", "/var/lib/baylee-central-deploy")?;
        let keys = path("RELEASE_KEYS", "/etc/baylee-central/release-keys")?;
        let config = path("CONFIG", "/etc/baylee-central/central.json")?;
        let migrate = path("MIGRATE_CONFIG", "/etc/baylee-central/migrate.json")?;
        let web_bin = path("WEB_BIN", "/opt/baylee-app/bin")?;
        let site = path("SITE_ROOT", "/opt/baylee-app/site")?;
        let baylee = path("BAYLEE_SRC", "/opt/baylee/src")?;
        let gateway_lock = path("GATEWAY_LOCK", "/opt/baylee/state/lock")?;
        let gateway_record = path("GATEWAY_RECORD", "/opt/baylee/state/transaction")?;
        let backup_lock = path("BACKUP_LOCK", "/run/baylee-backup/run.lock")?;
        let mailer_token = path("MAILER_TOKEN", "/etc/baylee-central/deploy-mailer.token")?;
        let mail_to = Some(take("MAIL_TO", "")).filter(|to| !to.is_empty());
        let mut address = |key: &str, default: &str| {
            let address: SocketAddr = take(key, default).parse().during(key)?;
            if address.ip().is_loopback() {
                Ok(address)
            } else {
                Err(Fail::new(format!("{key} is not on this machine")))
            }
        };
        let listen = address("LISTEN", "127.0.0.1:28790")?;
        let web_listen = address("WEB_LISTEN", "127.0.0.1:28794")?;
        let browser_listen = address("BROWSER_LISTEN", "127.0.0.1:28791")?;
        let mail = match mail_to {
            Some(to) => Some(Mail {
                to,
                mailer: address("MAILER", "127.0.0.1:28795")?,
                token: mailer_token,
            }),
            None => None,
        };
        let mut name = |key: &str, default: &str| {
            let name = take(key, default);
            // Each becomes one argument of a program: never one of its options.
            let plain = name.starts_with(|first: char| first.is_ascii_alphanumeric())
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-@".contains(&byte));
            if plain {
                Ok(name)
            } else {
                Err(Fail::new(format!("{key} is not a plain name")))
            }
        };
        let settings = Self {
            deployment,
            auto,
            unit: name("UNIT", "baylee-central")?,
            web_unit: name("WEB_UNIT", "baylee-app-web")?,
            container: name("DB_CONTAINER", "baylee-postgres-1")?,
            grantor: name("DB_GRANTOR", "central_migrator")?,
            database: name("DB_NAME", "baylee_central")?,
            baylee_user: name("BUILD_USER", "deploy")?,
            releases: take(
                "RELEASES",
                "https://api.github.com/repos/AceVik/baylee-central/releases?per_page=30",
            ),
            downloads: take(
                "DOWNLOADS",
                "https://github.com/AceVik/baylee-central/releases/download",
            ),
            keys,
            central,
            own,
            config,
            migrate,
            listen,
            web_bin,
            site,
            web_listen,
            browser_listen,
            baylee,
            gateway_lock,
            gateway_record,
            backup_lock,
            mail,
        };
        for key in BUILDING.into_iter().chain(["MAILER"]) {
            said.remove(key);
        }
        match said.into_keys().next() {
            Some(key) => Err(Fail::new(format!("{FILE}: {key} is no setting"))),
            None => Ok(settings),
        }
    }

    /// Central's programs.
    #[must_use]
    pub fn bin(&self) -> PathBuf {
        self.central.join("bin")
    }

    /// The commit of Central that is installed, which other programs on the
    /// server read too.
    #[must_use]
    pub fn deployed(&self) -> PathBuf {
        self.central.join("state/deployed")
    }

    /// The unpacked packages. Everybody may read them: they are public, and
    /// the service's user runs a new one's check from here.
    #[must_use]
    pub fn packages(&self) -> PathBuf {
        self.central.join("packages")
    }

    /// The rights of what is installed, which the backup reads too.
    #[must_use]
    pub fn grants(&self) -> PathBuf {
        self.central.join("staged/grants.sql")
    }

    /// Every folder this program writes to or takes a program from.
    #[must_use]
    pub fn folders(&self) -> Vec<PathBuf> {
        let above = |path: PathBuf| path.parent().map(Path::to_owned);
        let mut all = vec![
            self.own.clone(),
            self.central.clone(),
            self.bin(),
            self.packages(),
            self.before(),
            self.web_bin.clone(),
            self.site.clone(),
        ];
        all.extend(
            [self.deployed(), self.grants()]
                .into_iter()
                .filter_map(above),
        );
        all
    }

    /// The copy of what was installed before.
    #[must_use]
    pub fn before(&self) -> PathBuf {
        self.central.join("before")
    }

    /// The dumps taken before an update.
    #[must_use]
    pub fn dumps(&self) -> PathBuf {
        self.own.join("dumps")
    }
}

/// What `DEPLOYMENT` says: nothing is live, and staging has the one word.
fn deployment(said: Option<&str>) -> Result<Deployment> {
    match said {
        None => Ok(Deployment::unsaid()),
        Some("staging") => Ok(Deployment::Staging),
        Some(_) => Err(Fail::new("DEPLOYMENT is staging or is left out")),
    }
}

/// `KEY=VALUE` lines: comments and blank lines skipped, a value plain or in one
/// pair of quotes. What a shell would read as anything but itself is refused.
fn lines(text: &str) -> Result<BTreeMap<String, String>> {
    let mut said = BTreeMap::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let wrong = || Fail::new(format!("{FILE}: line {} is not KEY=VALUE", at + 1));
        let (key, value) = line.split_once('=').ok_or_else(wrong)?;
        let value = ['"', '\'']
            .into_iter()
            .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
            .unwrap_or(value);
        let named = !key.is_empty() && key.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
        let odd = |c: char| c.is_control() || c.is_whitespace() || "\"'`$\\;&|<>()#".contains(c);
        if !named || value.contains(odd) || said.insert(key.to_owned(), value.to_owned()).is_some()
        {
            return Err(wrong());
        }
    }
    Ok(said)
}

/// Refuses a file or folder that somebody but root may write, or put another one
/// in the place of: every folder above it counts as well. Nor may a link be on
/// the way, whose end nobody looked at. What is not there yet is no fault.
///
/// # Errors
/// Then, naming the first that is not root's.
pub fn roots_alone(path: &Path) -> Result<()> {
    for part in path.ancestors() {
        match std::fs::symlink_metadata(part) {
            Ok(about) if is_roots(&about) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(about) if about.is_symlink() => {
                return Err(Fail::new(format!("{} is a link", part.display())));
            }
            Ok(_) => {
                let part = part.display();
                return Err(Fail::new(format!("{part} is not root's alone")));
            }
            Err(error) => return Err(error).during(&part.display().to_string()),
        }
    }
    Ok(())
}

/// Whether it is no link, and nobody but root may write it.
#[must_use]
pub fn is_roots(about: &std::fs::Metadata) -> bool {
    !about.is_symlink() && about.uid() == 0 && about.mode() & 0o022 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_mailer_does_not_hide_the_bot_configuration() {
        let settings = Settings::alert_lines(
            "CONFIG=/etc/private.json\nMAIL_TO=test@example.invalid\nMAILER=bad",
        )
        .unwrap();
        assert!(settings.mail.is_none());
        assert_eq!(settings.config, Path::new("/etc/private.json"));
        let settings = Settings::alert_lines("CONFIG=bad\nMAIL_TO=test@example.invalid").unwrap();
        assert!(settings.mail.is_some());
    }

    #[test]
    fn only_the_operator_address_is_needed_with_the_local_mailer() {
        let settings = Settings::parse("MAIL_TO=operator@example.invalid").unwrap();
        let mail = settings.mail.unwrap();
        assert_eq!(mail.mailer.to_string(), "127.0.0.1:28795");
        assert_eq!(
            mail.token,
            Path::new("/etc/baylee-central/deploy-mailer.token")
        );
    }

    #[test]
    fn nothing_said_is_the_servers_own_layout() {
        let settings = Settings::parse("\n# nothing\n").unwrap();
        assert_eq!(settings.auto, Auto::On);
        assert_eq!(settings.bin(), Path::new("/opt/baylee-central/bin"));
        assert_eq!(settings.listen.port(), 28790);
        assert_eq!(settings.browser_listen.port(), 28791);
        assert!(settings.mail.is_none());
        assert_eq!(settings.deployment, Deployment::Live);
    }

    #[test]
    fn staging_says_so_in_its_one_word() {
        let settings = Settings::parse("DEPLOYMENT=staging\n").unwrap();
        assert_eq!(settings.deployment, Deployment::Staging);
    }

    #[test]
    fn the_hooks_settings_go_on() {
        let settings = Settings::parse(
            "PGO=manual\nTARGET_CPU=x86-64-v3\nDB_CONTAINER=\"other-pg\"\nUNIT='central'\nMAIL_TO=a@example.invalid\nMAILER=127.0.0.1:9\n",
        )
        .unwrap();
        assert_eq!(settings.container, "other-pg");
        assert_eq!(settings.unit, "central");
        let mail = settings.mail.unwrap();
        assert_eq!(
            (mail.to.as_str(), mail.mailer.port()),
            ("a@example.invalid", 9)
        );
    }

    #[test]
    fn the_switch_is_on_off_or_unclear_and_then_off() {
        let auto = |text: &str| Settings::parse(text).unwrap().auto;
        assert_eq!(auto("AUTO_UPDATE=on"), Auto::On);
        assert_eq!(auto("AUTO_UPDATE=off"), Auto::Off);
        assert_eq!(auto("AUTO_UPDATE=Off"), Auto::Unclear("Off".into()));
        assert_eq!(auto("AUTO_UPDATE="), Auto::Unclear(String::new()));
    }

    #[test]
    fn what_is_not_understood_stops_it() {
        for text in [
            "AUTO_UPDATES=off",
            "AUTO_UPDATE off",
            "export AUTO_UPDATE=off",
            "AUTO_UPDATE=off\nAUTO_UPDATE=on",
            "UNIT=$(id)",
            "UNIT=--now",
            "UNIT=a b",
            "SITE_ROOT=site",
            "LISTEN=0.0.0.0:28790",
            "MAIL_TO=a@example.invalid\nMAILER=invalid",
            "MAIL_TO=a@example.invalid\nMAILER=192.0.2.1:80",
            "LISTEN=localhost:1",
            "DB_NAME=a;b",
            "DEPLOYMENT=live",
            "DEPLOYMENT=Staging",
            "DEPLOYMENT=",
            "DEPLOYMENT=staging\nDEPLOYMENT=staging",
        ] {
            assert!(Settings::parse(text).is_err(), "{text}");
        }
    }
}
