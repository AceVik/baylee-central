//! The real server: systemd, the files, the database and the two locks.

use crate::command::{Input, run};
use crate::database::{Database, NO_RIGHTS as REVOKES, SESSION, plain_sql};
use crate::fail::{During as _, Fail, Result};
use crate::http;
use crate::settings::{Settings, is_roots};
use crate::source::{MANIFEST, directory};
use crate::state::{State, replace, synced};
use crate::update::{Machine, Which};
use central_package::Manifest;
use central_package::manifest::{GRANTS, INSTALLER, NO_RIGHTS, SERVICE, SITE, WEB, WORKER};
use std::fs::{self, File, TryLockError};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SOON: Duration = Duration::from_mins(2);
/// How long one migration or check of a configuration may take.
const ONCE: Duration = Duration::from_mins(20);
/// How long a program may take until it answers, whatever becomes of it: one
/// that dies is started again by systemd, and may do better then.
const START: Duration = Duration::from_secs(30);
/// How long it may take as long as it lives. The end of this decides whether
/// Central goes back or stands still, so it is no measure of its speed.
const LONGEST: Duration = Duration::from_mins(15);
/// How long it has to go on answering.
const STAYS: Duration = Duration::from_secs(3);
/// How long a Central that systemd calls up may be silent before it counts as
/// standing still.
const SILENT: Duration = Duration::from_mins(1);
/// The unit the service's migration and checks run in: one name, so that a run
/// finds what another one that was killed left there.
const STEP: &str = "baylee-central-step.service";
/// How long a lock somebody else has is asked for.
const LOCK: Duration = Duration::from_mins(1);
/// Only the service writes below this directory. The installer never descends into it.
fn media_directory(settings: &Settings) -> Result<()> {
    let parent = settings.central.join("state");
    crate::settings::roots_alone(&parent)?;
    let path = parent.join("chat-media");
    let name = path.to_str().during("the chat file directory")?;
    if let Err(error) = fs::symlink_metadata(&path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error).during("the chat file directory");
        }
        run(
            "install",
            &["-d", "-m", "0700", "-o", USER, "-g", USER, "--", name],
            Input::Nothing,
            SOON,
        )?;
    }
    let data = fs::symlink_metadata(&path).during("the chat file directory")?;
    let owner = run("id", &["-u", USER], Input::Nothing, SOON)?;
    if !data.is_dir() || data.mode() & 0o7777 != 0o700 || data.uid().to_string() != owner.trim() {
        return Err(Fail::new(
            "chat file directory requires service ownership and mode 0700",
        ));
    }
    Ok(())
}

/// The user the service, its check and its migration run as.
const USER: &str = "central";
/// How long a dump is kept.
const DUMPS: Duration = Duration::from_hours(7 * 24);
/// A dump's SQL while it is put back.
const RESTORE: &str = "restore.sql";
/// Which commit the kept programs are.
const COMMIT: &str = "commit";

pub struct Server<'a> {
    pub settings: &'a Settings,
    /// Where the package is unpacked.
    pub package: PathBuf,
}

/// What systemd says about a unit.
#[derive(Debug, PartialEq, Eq)]
struct Unit {
    /// `inactive` or `failed`: nobody starts it again.
    stands: bool,
    /// Its process, or 0.
    process: u32,
}

/// Both locks, as far as the other program is there.
pub struct Held {
    _gateway: Lock,
    _backup: Lock,
}

impl Server<'_> {
    fn database(&self) -> Database<'_> {
        Database(self.settings)
    }

    fn from(&self, which: Which) -> PathBuf {
        match which {
            Which::New => self.package.clone(),
            Which::Before => self.settings.before(),
        }
    }

    /// Prepares the private state directory and checks the package while
    /// Central still runs. Checks whether the new installer gets as far here as a
    /// run of it has to (the next one is its), with `github` as far as the list of
    /// releases; whether the service takes its configuration, whether the rights
    /// are plain SQL, their login works, and a dump has room.
    ///
    /// # Errors
    /// The first no.
    pub fn check(&self, github: bool) -> Result<()> {
        let installer = self.package.join(INSTALLER);
        let installer = installer.to_str().during("the package's path")?;
        let ask = if github {
            &["check", "github"][..]
        } else {
            &["check"]
        };
        run(installer, ask, Input::Nothing, SOON).during("the new installer")?;
        media_directory(self.settings)?;
        plain_sql(&self.package.join(GRANTS))?;
        plain_sql(&self.package.join(NO_RIGHTS))?;
        Self::once(
            &self.package,
            &self.settings.config,
            "--check-accounts-stdin",
        )
        .during("the new release does not take the configuration")?;
        let database = self.database();
        database.ready()?;
        Ok(())
    }

    fn room(&self) -> Result<()> {
        let path = self.settings.central.join("state/chat-media");
        let available = run(
            "df",
            &[
                "--output=avail",
                "-B1",
                "--",
                path.to_str().during("the chat file directory")?,
            ],
            Input::Nothing,
            SOON,
        )?;
        let bytes: u64 = available
            .lines()
            .last()
            .and_then(|line| line.trim().parse().ok())
            .during("chat file disk space")?;
        eprintln!("central-deploy: chat file disk has {bytes} bytes available");
        // One archive and a private cluster including indexes, WAL and rewrite space.
        let needs = self
            .database()
            .size()?
            .saturating_mul(4)
            .saturating_add(1 << 30);
        let own = self.settings.own.to_str().during("the state's path")?;
        let free = run("df", &["--output=avail", "-B1", own], Input::Nothing, SOON)?;
        let free: u64 = free
            .lines()
            .last()
            .and_then(|line| line.trim().parse().ok())
            .during("df's answer")?;
        if free < needs {
            return Err(Fail::new(format!(
                "no room for rehearsal: need {needs} free bytes and there are {free}"
            )));
        }
        Ok(())
    }

    /// One mode of the service in `folder`, as the service's user, with a
    /// configuration systemd opens: this program never reads it.
    fn once(folder: &Path, config: &Path, mode: &str) -> Result<()> {
        Self::end_step()?;
        let program = folder.join(SERVICE);
        let limit = format!("RuntimeMaxSec={}", ONCE.as_secs());
        let input = format!("StandardInput=file:{}", config.display());
        let user = format!("User={USER}");
        let group = format!("Group={USER}");
        let unit = format!("--unit={STEP}");
        let session = format!("--setenv=PGAPPNAME={SESSION}");
        let args = [
            "--wait",
            "--collect",
            "--quiet",
            &unit,
            &session,
            "-p",
            &user,
            "-p",
            &group,
            "-p",
            &input,
            "-p",
            &limit,
            program.to_str().during("the program's path")?,
            mode,
        ];
        run("systemd-run", &args, Input::Nothing, ONCE + SOON).map(|_| ())
    }

    /// Whether systemd knows a unit.
    fn knows(unit: &str) -> bool {
        run("systemctl", &["cat", unit], Input::Nothing, SOON).is_ok()
    }

    fn unit(does: &str, unit: &str) -> Result<()> {
        run("systemctl", &[does, unit], Input::Nothing, SOON).map(|_| ())
    }

    /// Puts one program in place: beside, onto the disk, and over.
    fn program(from: &Path, name: &str, bin: &Path) -> Result<()> {
        let to = bin.join(name);
        let beside = bin.join(format!("{name}.new"));
        copy(&from.join(name), &beside)?;
        fs::rename(&beside, &to)
            .and_then(|()| synced(&to))
            .during(name)
    }

    /// How a unit is. One systemd does not know stands still.
    fn ask(unit: &str) -> Result<Unit> {
        let args = ["show", "--property=ActiveState,MainPID", unit];
        let said = run("systemctl", &args, Input::Nothing, SOON)?;
        Unit::read(&said)
    }

    /// Asks `unit`'s program until it answers, and again a little later: one that
    /// starts, answers and dies is not up. It gives up when nobody starts the
    /// program any more; after [`START`] when it died or gives a wrong answer;
    /// and after [`LONGEST`] in any case. Until then a program that lives is
    /// waited for, however long its start takes.
    fn until(unit: &str, answers: impl Fn() -> Result<Answer>) -> Result<()> {
        let began = Instant::now();
        let mut lives = None;
        loop {
            let mut last = answers();
            if matches!(last, Ok(Answer::Right)) {
                std::thread::sleep(STAYS);
                last = answers();
            }
            let (why, wrong) = match last {
                Ok(Answer::Right) => return Ok(()),
                Ok(Answer::Wrong(why)) => (Fail::new(why), true),
                Err(why) => (why, false),
            };
            // A systemd that does not say is no reason to give up.
            let is = Self::ask(unit).ok();
            let took = began.elapsed();
            let stands = is.as_ref().is_some_and(|is| is.stands);
            let died = took > START
                && is.is_some_and(|is| {
                    is.process == 0 || *lives.get_or_insert(is.process) != is.process
                });
            if stands || died || (wrong && took > START) || took > LONGEST {
                return Err(why);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// The name the service answers to. One that runs as the other deployment
    /// refuses it, so it is never healthy here.
    fn host(&self) -> &'static str {
        bare(self.settings.deployment.central())
    }

    /// What the service says it is: a release from before `/health/release`
    /// says nothing.
    fn commit(&self) -> String {
        let said =
            http::get(self.settings.listen, self.host(), "/health/release").unwrap_or_default();
        said.trim().chars().take(60).collect()
    }

    /// Ends the unit of a step that a killed run left behind.
    fn end_step() -> Result<()> {
        if Self::ask(STEP)?.stands {
            return Ok(());
        }
        Self::unit("stop", STEP)
    }

    /// What takes the runtime's rights before the ones of the release before are
    /// given. The newer release knows what it gave; without one there is only
    /// what a dump brought.
    fn revokes(&self) -> Result<Vec<u8>> {
        if self.package.as_os_str().is_empty() {
            return Ok(REVOKES.as_bytes().to_vec());
        }
        plain_sql(&self.package.join(NO_RIGHTS))
    }

    /// The manifest of what is installed, once a package was.
    #[must_use]
    pub fn installed(settings: &Settings) -> Option<Manifest> {
        let text = fs::read(settings.own.join("installed.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }
}

impl Machine for Server<'_> {
    type Held = Held;

    fn staging(&self) -> bool {
        self.settings.deployment == central_api::Deployment::Staging
    }

    fn say(&mut self, line: &str) {
        println!("central-deploy: {line}");
    }

    fn now(&self) -> u64 {
        now()
    }

    fn save(&mut self, state: &State) -> Result<()> {
        state.save(&self.settings.own)
    }

    fn mail(&mut self, subject: &str, text: &str) {
        self.say(&format!("{subject}. {}", text.replace('\n', " ")));
        if let Err(why) = crate::alert::send(self.settings, subject, text) {
            self.say(&format!("alert delivery: {why}"));
        }
    }

    fn serves(&mut self) -> Result<Option<String>> {
        let began = Instant::now();
        loop {
            if Self::ask(&self.settings.unit)?.stands {
                return Ok(None);
            }
            // Between two starts, or slow to answer: that is no "stands still".
            if http::get(self.settings.listen, self.host(), "/health/live").is_ok() {
                return Ok(Some(self.commit()));
            }
            if began.elapsed() > SILENT {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn matches(&mut self) -> Result<u64> {
        self.database().matches()
    }

    fn history(&mut self) -> Result<u64> {
        self.database().history()
    }

    fn hold(&mut self) -> Result<std::result::Result<Held, String>> {
        // In the order everybody takes them: the deploy's, then the backup's.
        let gateway = lock(&self.settings.gateway_lock)?;
        if matches!(gateway, Lock::Theirs) {
            return Ok(Err("a gateway deploy".into()));
        }
        // The lock is let go between two runs of one deploy; its record is not.
        // Up to `prepare` nothing of the gateway has changed, and it may be
        // this very update it asks for.
        let record = fs::read_to_string(&self.settings.gateway_record).unwrap_or_default();
        let phase = record.lines().find_map(|line| line.strip_prefix("phase="));
        if phase.is_some_and(|phase| !matches!(phase.trim(), "" | "prepare")) {
            return Ok(Err("a gateway deploy".into()));
        }
        let backup = lock(&self.settings.backup_lock)?;
        if matches!(backup, Lock::Theirs) {
            return Ok(Err("a backup".into()));
        }
        Ok(Ok(Held {
            _gateway: gateway,
            _backup: backup,
        }))
    }

    fn pairing(&mut self, seconds: u64) -> Result<()> {
        self.database().pairing(seconds)
    }

    fn settle(&mut self) -> Result<()> {
        Self::end_step()?;
        self.database().settle()
    }

    fn rehearse(&mut self, back: bool) -> Result<()> {
        self.room()?;
        crate::rehearsal::run(self, back)
    }

    fn clear_copy(&mut self) -> Result<()> {
        crate::rehearsal::clear(self.settings)
    }

    fn keep(&mut self, installed: &str) -> Result<()> {
        let before = self.settings.before();
        let beside = before.with_extension("new");
        emptied(&beside)?;
        directory(&beside, 0o755)?;
        let bin = self.settings.bin();
        for (from, name) in [
            (bin.join(SERVICE), SERVICE),
            (bin.join(WORKER), WORKER),
            // For a person, should the next one turn out not to run.
            (bin.join(INSTALLER), INSTALLER),
            (self.settings.web_bin.join(WEB), WEB),
            (self.settings.grants(), GRANTS),
            (self.settings.own.join("installed.json"), MANIFEST),
        ] {
            if from.exists() {
                copy(&from, &beside.join(name))?;
            }
        }
        if self.settings.site.is_dir() {
            copy_tree(&self.settings.site, &beside.join(SITE))?;
        }
        replace(&beside.join(COMMIT), installed.as_bytes(), 0o644)?;
        emptied(&before)?;
        fs::rename(&beside, &before)
            .and_then(|()| synced(&before))
            .during("keeping what is installed")
    }

    fn stop(&mut self) -> Result<()> {
        Self::unit("stop", &self.settings.unit)
    }

    fn start(&mut self) -> Result<()> {
        // A unit that failed too often in a row is not started again without.
        let _ = Self::unit("reset-failed", &self.settings.unit);
        Self::unit("start", &self.settings.unit)
    }

    fn dump(&mut self, of: &str) -> Result<()> {
        let of = if of.is_empty() { "nothing" } else { of };
        self.dump_to(&format!("{of}-{}.dump", now()))
    }

    fn place(&mut self, which: Which) -> Result<()> {
        let bin = self.settings.bin();
        directory(&bin, 0o755)?;
        let from = self.from(which);
        Self::program(&from, SERVICE, &bin)?;
        // systemd starts a fresh worker for each picture: the next is this one.
        // A Central from before the worker has none to go back to.
        if which == Which::New || from.join(WORKER).exists() {
            Self::program(&from, WORKER, &bin)?;
        }
        Ok(())
    }

    fn migrate(&mut self) -> Result<()> {
        let bin = self.settings.bin();
        Self::once(&bin, &self.settings.migrate, "--migrate-stdin").during("the migration")
    }

    fn rights(&mut self, which: Which) -> Result<()> {
        let grants = self.from(which).join(GRANTS);
        let first = match which {
            Which::New => vec![],
            Which::Before => self.revokes()?,
        };
        self.database().rights(first, &grants).during("the rights")
    }

    fn healthy(&mut self, commit: Option<&str>) -> Result<()> {
        Self::until(&self.settings.unit, || {
            http::get(self.settings.listen, self.host(), "/health/live")?;
            let runs = self.commit();
            Ok(match commit {
                Some(commit) if runs != commit => {
                    Answer::Wrong(format!("/health/release says {runs:?}"))
                }
                _ => Answer::Right,
            })
        })
        .during("Central")
    }

    fn record(&mut self, which: Which) -> Result<()> {
        let from = self.from(which);
        let commit = match which {
            Which::New => {
                let name = self.package.file_name().and_then(|name| name.to_str());
                name.during("the package's path")?.to_owned()
            }
            Which::Before => fs::read_to_string(from.join(COMMIT)).during("the commit")?,
        };
        let grants = self.settings.grants();
        for path in [&grants, &self.settings.deployed()] {
            directory(path.parent().during("a path")?, 0o755)?;
        }
        let read = |name: &str| fs::read(from.join(name)).during(name);
        replace(&grants, &read(GRANTS)?, 0o644)?;
        let manifest = self.settings.own.join("installed.json");
        // What was compiled on this server had no manifest.
        if from.join(MANIFEST).exists() {
            replace(&manifest, &read(MANIFEST)?, 0o600)?;
        } else {
            let _ = fs::remove_file(&manifest);
        }
        let commit = format!("{}\n", commit.trim());
        replace(&self.settings.deployed(), commit.as_bytes(), 0o644)
    }

    fn website(&mut self, which: Which) -> Result<()> {
        let from = self.from(which);
        let Settings {
            deployment,
            site,
            web_bin,
            web_unit,
            web_listen,
            ..
        } = self.settings;
        directory(web_bin, 0o755)?;
        directory(site.parent().during("the site's path")?, 0o755)?;
        let (new, old) = (site.with_extension("new"), site.with_extension("old"));
        emptied(&new)?;
        copy_tree(&from.join(SITE), &new)?;
        Self::program(&from, WEB, web_bin)?;
        emptied(&old)?;
        if site.exists() {
            fs::rename(site, &old).during("the site")?;
        }
        fs::rename(&new, site)
            .and_then(|()| synced(site))
            .during("the site")?;
        emptied(&old)?;
        if !Self::knows(web_unit) {
            if self.staging() {
                return Err(Fail::new("the website unit is missing on staging"));
            }
            self.say("the website's unit is not installed; its files are in place");
            return Ok(());
        }
        let _ = Self::unit("reset-failed", web_unit);
        Self::unit("restart", web_unit)?;
        // Its robots.txt, which it writes itself: that needs neither Central
        // nor GitHub.
        Self::until(web_unit, || {
            http::get(*web_listen, bare(deployment.site()), "/robots.txt").map(|_| Answer::Right)
        })
    }

    fn tidy(&mut self) -> Result<()> {
        // This program last: the next run is the new one's.
        Self::program(&self.package, INSTALLER, &self.settings.bin())?;
        for entry in fs::read_dir(self.settings.packages()).during("the packages")? {
            let path = entry.during("the packages")?.path();
            if path != self.package {
                emptied(&path)?;
            }
        }
        Ok(())
    }
}

impl Server<'_> {
    fn dump_to(&self, name: &str) -> Result<()> {
        let dumps = self.settings.dumps();
        directory(&dumps, 0o700)?;
        let to = &dumps.join(name);
        let beside = to.with_extension("part");
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&beside)
            .during("the dump")?;
        let keeps = file.try_clone().during("the dump")?;
        let done = self
            .database()
            .dump(file)
            .and_then(|()| keeps.sync_all().during("the dump"))
            // It may be the only way back: a dump nobody can read is none.
            .and_then(|()| File::open(&beside).during("the dump"))
            .and_then(|dump| self.database().reads(dump))
            .and_then(|()| {
                fs::rename(&beside, to)
                    .and_then(|()| synced(to))
                    .during("the dump")
            });
        if done.is_err() {
            // What there is of it may be what filled the disk.
            let _ = fs::remove_file(&beside);
        }
        done
    }

    /// Puts a dump back, with the release that ran on it: by hand only. What
    /// is in the database now is dumped first.
    ///
    /// # Errors
    /// At the first step that fails; Central then stands still.
    pub fn restore(&mut self, dump: &Path) -> Result<()> {
        self.settle()?;
        self.stop()?;
        self.dump_to(&format!("instead-{}.dump", now()))?;
        let sql = self.settings.own.join(RESTORE);
        let _ = fs::remove_file(&sql);
        let into = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&sql)
            .during("writing the dump's SQL")?;
        let from = File::open(dump).during("the dump")?;
        let restored = self.database().restore(from, into);
        let _ = fs::remove_file(&sql);
        restored.during("the dump does not go in; the database is as it was")?;
        self.place(Which::Before)?;
        self.rights(Which::Before)?;
        let bin = self.settings.bin();
        Self::once(&bin, &self.settings.migrate, "--after-restore-stdin")
            .during("after the restore")?;
        self.record(Which::Before)?;
        self.start()?;
        self.healthy(None)?;
        self.website(Which::Before).during("the website")
    }
}

/// What a program that is asked says.
enum Answer {
    Right,
    /// It answers, and not as the one that was started.
    Wrong(String),
}

impl Unit {
    /// `systemctl show`'s lines.
    fn read(said: &str) -> Result<Self> {
        let of = |key: &str| {
            let mut lines = said.lines();
            lines.find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        let state = of("ActiveState").during("systemd does not say how a unit is")?;
        Ok(Self {
            stands: matches!(state, "inactive" | "failed"),
            process: of("MainPID")
                .and_then(|id| id.parse().ok())
                .unwrap_or_default(),
        })
    }
}

/// A compiled origin as the name a listener answers to.
pub fn bare(origin: &'static str) -> &'static str {
    origin.trim_start_matches("https://")
}

/// The dumps, the newest first.
///
/// # Errors
/// When the folder does not read.
pub fn dumps(settings: &Settings) -> Result<Vec<(PathBuf, SystemTime)>> {
    let folder = settings.dumps();
    if !folder.is_dir() {
        return Ok(vec![]);
    }
    let mut found = vec![];
    for entry in fs::read_dir(folder).during("the dumps")? {
        let entry = entry.during("the dumps")?;
        let taken = entry.metadata().and_then(|about| about.modified());
        if entry.path().extension().is_some_and(|end| end == "dump") {
            found.push((entry.path(), taken.during("the dumps")?));
        }
    }
    found.sort_by_key(|(_, taken)| std::cmp::Reverse(*taken));
    Ok(found)
}

/// Removes the copies of the database that nobody would go back to any more: a
/// dump holds what people have deleted since. A run that was cut off may have
/// left half a dump or the SQL of one.
///
/// # Errors
/// When one cannot be removed.
pub fn forget(settings: &Settings) -> Result<()> {
    let _ = fs::remove_file(settings.own.join(RESTORE));
    let folder = settings.dumps();
    if !folder.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(folder).during("the dumps")? {
        let entry = entry.during("the dumps")?;
        let taken = entry.metadata().and_then(|about| about.modified());
        let age = taken.during("the dumps")?.elapsed();
        if age.is_ok_and(|age| age > DUMPS) {
            fs::remove_file(entry.path()).during("an old dump")?;
        }
    }
    Ok(())
}

/// Seconds of the Unix clock.
#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Whose a lock is.
enum Lock {
    /// Ours, until the file is closed.
    Ours { _open: File },
    /// There is no such file, and so nobody who could have it.
    Nobodys,
    /// Somebody else has had it for longer than a minute.
    Theirs,
}

/// Takes the lock in a file another program made.
fn lock(path: &Path) -> Result<Lock> {
    let name = path.display().to_string();
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Lock::Nobodys),
        Err(error) => return Err(error).during(&name),
    };
    let began = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Lock::Ours { _open: file }),
            Err(TryLockError::WouldBlock) if began.elapsed() < LOCK => {
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(TryLockError::WouldBlock) => return Ok(Lock::Theirs),
            Err(TryLockError::Error(error)) => return Err(error).during(&name),
        }
    }
}

/// Removes a directory if it is there.
fn emptied(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).during(&path.display().to_string())
        }
        _ => Ok(()),
    }
}

/// Copies one plain file of root's with its permissions, onto the disk. What is
/// copied is the file that was looked at, and `to` is always a new one: no link
/// is followed on either side.
fn copy(from: &Path, to: &Path) -> Result<()> {
    let name = from.display().to_string();
    let seen = fs::symlink_metadata(from).during(&name)?;
    let mut read = File::open(from).during(&name)?;
    let opened = read.metadata().during(&name)?;
    let same = (seen.dev(), seen.ino()) == (opened.dev(), opened.ino());
    if !seen.is_file() || !same || !is_roots(&seen) {
        return Err(Fail::new(format!(
            "{name} is no plain file of root's alone"
        )));
    }
    match fs::remove_file(to) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(error).during(&name);
        }
        _ => {}
    }
    let mut write = || {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(to)?;
        std::io::copy(&mut read, &mut file)?;
        file.set_permissions(fs::Permissions::from_mode(opened.mode() & 0o755))?;
        file.sync_all()
    };
    write().during(&name)
}

/// Copies a directory of plain files and directories, all root's alone.
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let name = from.display().to_string();
    let seen = fs::symlink_metadata(from).during(&name)?;
    if !seen.is_dir() || !is_roots(&seen) {
        return Err(Fail::new(format!("{name} is no folder of root's alone")));
    }
    directory(to, 0o755)?;
    for entry in fs::read_dir(from).during(&name)? {
        let entry = entry.during(&name)?;
        let to = to.join(entry.file_name());
        if entry.file_type().during(&name)?.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else {
            copy(&entry.path(), &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Unit;

    #[test]
    fn a_unit_stands_still_only_when_systemd_says_so() {
        let read = |state: &str, process: u32| {
            Unit::read(&format!("MainPID={process}\nActiveState={state}\n")).unwrap()
        };
        assert_eq!(
            read("active", 7),
            Unit {
                stands: false,
                process: 7
            }
        );
        for between in ["activating", "deactivating", "reloading"] {
            assert!(!read(between, 0).stands, "{between}");
        }
        for still in ["inactive", "failed"] {
            assert!(read(still, 0).stands, "{still}");
        }
        assert!(Unit::read("").is_err());
        assert!(Unit::read("MainPID=1\n").is_err());
    }
}
