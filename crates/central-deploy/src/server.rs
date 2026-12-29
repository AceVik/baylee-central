//! The real server: systemd, the files, the database and the two locks.

use crate::command::{Input, run};
use crate::database::{Database, plain_sql};
use crate::fail::{During as _, Fail, Result};
use crate::http;
use crate::settings::Settings;
use crate::source::{MANIFEST, directory};
use crate::state::{State, replace, synced};
use crate::update::{Machine, Which};
use central_package::Manifest;
use central_package::manifest::{GRANTS, INSTALLER, SERVICE, SITE, WEB, WORKER};
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SOON: Duration = Duration::from_mins(2);
/// How long one migration or check of a configuration may take.
const ONCE: Duration = Duration::from_mins(20);
/// How long a program may take until it answers.
const START: Duration = Duration::from_secs(30);
/// How long it has to go on answering.
const STAYS: Duration = Duration::from_secs(3);
/// How long a lock somebody else has is asked for.
const LOCK: Duration = Duration::from_mins(1);
/// The user the service, its check and its migration run as.
const USER: &str = "central";
/// The names the listeners answer to.
const HOST: &str = "central.baylee.app";
const WEB_HOST: &str = "baylee.app";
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

    /// Asks everything that can be asked while Central still runs, so that a
    /// refusal changes nothing: whether the new installer and the new service
    /// run here at all, whether the service takes its configuration, whether
    /// the rights are plain SQL, their login works, and a dump has room.
    ///
    /// # Errors
    /// The first no.
    pub fn check(&self) -> Result<()> {
        let installer = self.package.join(INSTALLER);
        let installer = installer.to_str().during("the package's path")?;
        run(installer, &["check-cpu"], Input::Nothing, SOON)?;
        plain_sql(&self.package.join(GRANTS))?;
        Self::once(
            &self.package,
            &self.settings.config,
            "--check-accounts-stdin",
        )
        .during("the new release does not take the configuration")?;
        let database = self.database();
        database.ready()?;
        let needs = database.size()? + (1 << 30);
        let own = self.settings.own.to_str().during("the state's path")?;
        let free = run("df", &["--output=avail", "-B1", own], Input::Nothing, SOON)?;
        let free: u64 = free
            .lines()
            .last()
            .and_then(|line| line.trim().parse().ok())
            .during("df's answer")?;
        if free < needs {
            return Err(Fail::new(format!(
                "a dump needs {needs} free bytes and there are {free}"
            )));
        }
        Ok(())
    }

    /// One mode of the service in `folder`, as the service's user, with a
    /// configuration systemd opens: this program never reads it.
    fn once(folder: &Path, config: &Path, mode: &str) -> Result<()> {
        let program = folder.join(SERVICE);
        let limit = format!("RuntimeMaxSec={}", ONCE.as_secs());
        let input = format!("StandardInput=file:{}", config.display());
        let user = format!("User={USER}");
        let group = format!("Group={USER}");
        let args = [
            "--wait",
            "--collect",
            "--quiet",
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

    /// Asks until `answers` does, and again a little later: a program that
    /// starts, answers and dies is not up.
    fn until(answers: impl Fn() -> Result<()>) -> Result<()> {
        let began = Instant::now();
        loop {
            let last = answers();
            if last.is_ok() {
                std::thread::sleep(STAYS);
                return answers();
            }
            if began.elapsed() > START {
                return last;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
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
        if let Err(why) = crate::mail::send(self.settings, subject, text) {
            self.say(&format!("the mail was not sent: {why}"));
        }
    }

    fn up(&mut self) -> bool {
        Self::unit("is-active", &self.settings.unit).is_ok()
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

    fn pairing(&mut self, seconds: u64) {
        if let Err(why) = self.database().pairing(seconds) {
            self.say(&format!("the pairing's pause: {why}"));
        }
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

    fn dump(&mut self) -> Result<()> {
        let dumps = self.settings.dumps();
        directory(&dumps, 0o700)?;
        let from = fs::read_to_string(self.settings.before().join(COMMIT)).during("the commit")?;
        let to = dumps.join(format!("{}-{}.dump", from.trim(), now()));
        self.dump_to(&to)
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
        self.database()
            .rights(&grants, which == Which::Before)
            .during("the rights")
    }

    fn healthy(&mut self, commit: Option<&str>) -> Result<()> {
        let listen = self.settings.listen;
        Self::until(|| {
            http::get(listen, HOST, "/health/live")?;
            let Some(commit) = commit else { return Ok(()) };
            let runs = http::get(listen, HOST, "/health/release")?;
            if runs.trim() == commit {
                return Ok(());
            }
            Err(Fail::new(format!(
                "/health/release says {:?}",
                runs.trim().chars().take(60).collect::<String>()
            )))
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
            self.say("the website's unit is not installed; its files are in place");
            return Ok(());
        }
        let _ = Self::unit("reset-failed", web_unit);
        Self::unit("restart", web_unit)?;
        // Its robots.txt, which it writes itself: that needs neither Central
        // nor GitHub.
        Self::until(|| http::get(*web_listen, WEB_HOST, "/robots.txt").map(|_| ()))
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
    fn dump_to(&self, to: &Path) -> Result<()> {
        use std::os::unix::fs::OpenOptionsExt as _;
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
        self.stop()?;
        let now = format!("instead-{}.dump", now());
        self.dump_to(&self.settings.dumps().join(now))?;
        let sql = self.settings.own.join(RESTORE);
        let _ = fs::remove_file(&sql);
        let into = {
            use std::os::unix::fs::OpenOptionsExt as _;
            fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&sql)
                .during("writing the dump's SQL")?
        };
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

/// Copies one plain file with its permissions, onto the disk.
fn copy(from: &Path, to: &Path) -> Result<()> {
    let name = from.display().to_string();
    if !fs::symlink_metadata(from).during(&name)?.is_file() {
        return Err(Fail::new(format!("{name} is no plain file")));
    }
    match fs::remove_file(to) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(error).during(&name);
        }
        _ => {}
    }
    fs::copy(from, to)
        .and_then(|_| File::open(to)?.sync_all())
        .during(&name)
}

/// Copies a directory of plain files and directories.
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let name = from.display().to_string();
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
