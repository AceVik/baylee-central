//! The training of `central-service` (step 2) and the measurement of its
//! profiled build: the service in its deployed mode (`--accounts-stdin`)
//! against an owned, throwaway PostgreSQL 18 reached over verified TLS, as
//! production reaches its own, and `central-load`'s synthetic players, the
//! official gateway and visitors against its two listeners, on loopback.
//!
//! Before the service starts, its secrets are made as an operator makes
//! them (`--generate-secrets`), the migrations applied under the migration
//! login (`--migrate-stdin`) and `ops/grants.sql` as the installer applies
//! it. The configuration turns off what would leave the machine: Liberapay
//! is not asked (`funding`), the official gateway's revocations go to a
//! closed loopback port (`official_address`), and no mailer, picture worker
//! or Tower is configured. Web Push has its key, and no browser subscribes.
//!
//! Every name, password, message and deck is `central-load`'s own, and the
//! database is removed with its container afterwards.

use std::collections::BTreeSet;
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{bin_path, free_loopback_port, graceful_stop, wait_ready_line};
use crate::fail::{Fail, OrFail, Result, after_cleanup};
use crate::postgres::Database;
use crate::{process, random, workspace};

/// What `central-service` prints once both listeners serve.
const READY: &str = "central: account listener at ";

/// The load the training puts on the service: players, their rounds, the
/// pause between two rounds, and visitors without a session.
pub(crate) const TRAINING: Load = Load {
    players: 16,
    rounds: 6,
    pause_ms: 3_000,
    visitors: 2,
};

/// One load's size; the measurement uses one of its own, the same for both builds.
#[derive(Clone, Copy)]
pub(crate) struct Load {
    pub(crate) players: usize,
    pub(crate) rounds: usize,
    pub(crate) pause_ms: u64,
    pub(crate) visitors: usize,
}

/// `central-load`, built with the release profile beside the workspace's
/// other binaries; it is never shipped and never instrumented.
pub(crate) fn load_driver(root: &Path) -> Result<PathBuf> {
    println!("PGO: building central-load, the service's synthetic players...");
    process::succeed(
        Command::new(workspace::cargo())
            .current_dir(root)
            .args(["build", "--locked", "--release", "-p", "central-load"])
            // Where it is looked for below, whatever the caller's environment.
            .arg("--target-dir")
            .arg(root.join("target"))
            .env("CARGO_TERM_COLOR", "never"),
        "central-load could not be built",
    )?;
    let driver = bin_path(&root.join("target/release"), "central-load");
    if driver.is_file() {
        Ok(driver)
    } else {
        Err(Fail::new("central-load is missing after its build"))
    }
}

/// The database a run of the service uses, migrated and granted, with the
/// service's secrets.
pub(crate) struct Rig {
    database: Database,
    secrets: Value,
}

impl Rig {
    /// An owned database, migrated by `binary` and granted what the file
    /// `grants` says, and secrets `binary` made; `profile_file` where `binary`
    /// is instrumented.
    pub(crate) fn new(grants: &Path, binary: &Path, profile_file: Option<&str>) -> Result<Self> {
        if !binary.is_file() {
            return Err(Fail::new(
                "The central-service binary to train or measure is missing",
            ));
        }
        Self::with_database(grants, binary, profile_file, Database::start()?)
    }

    pub(crate) fn with_database(
        grants: &Path,
        binary: &Path,
        profile_file: Option<&str>,
        database: Database,
    ) -> Result<Self> {
        match Self::prepare(grants, binary, profile_file, &database) {
            Ok(secrets) => Ok(Self { database, secrets }),
            Err(failure) => {
                let cleanup = database.clean();
                Err(after_cleanup(Err(failure), cleanup)
                    .err()
                    .unwrap_or_else(|| Fail::new("The service's database could not be prepared")))
            }
        }
    }

    fn prepare(
        grants: &Path,
        binary: &Path,
        profile_file: Option<&str>,
        database: &Database,
    ) -> Result<Value> {
        let secrets = generate_secrets(binary, profile_file)?;
        Self::migrate(grants, binary, profile_file, database)?;
        Ok(secrets)
    }

    /// Migrates `database` with `binary` and grants what `grants` says.
    fn migrate(
        grants: &Path,
        binary: &Path,
        profile_file: Option<&str>,
        database: &Database,
    ) -> Result<()> {
        let migration =
            json!({ "database": login(database, "central_migrator", database.migrator())? });
        let migrated = run_with_stdin(
            binary,
            "--migrate-stdin",
            &migration.to_string(),
            profile_file,
            "central-service could not migrate the training's database",
        )?;
        if !migrated.contains("central: migrations applied") {
            return Err(Fail::new("central-service did not apply the migrations"));
        }
        let grants = std::fs::read(grants).or_fail("The grants are unreadable")?;
        database.apply_as_migrator(
            &grants,
            "The grants could not be applied (diagnostics withheld)",
        )
    }

    /// Migrates the database on with a newer `binary` and gives its rights.
    pub(crate) fn adopt(&self, grants: &Path, binary: &Path) -> Result<()> {
        Self::migrate(grants, binary, None, &self.database)
    }

    /// Runs the rights in `sql` under the migration login.
    pub(crate) fn rights(&self, sql: &[u8]) -> Result<()> {
        self.database.apply_as_migrator(
            sql,
            "The rights could not be applied (diagnostics withheld)",
        )
    }

    /// The release before owns the test code, this rig owns the database.
    pub(crate) fn old_stores(&self, source: &Path) -> Result<()> {
        self.database.old_stores(source)
    }

    /// Removes the database and proves it.
    pub(crate) fn clean(self) -> Result<()> {
        self.database.clean()
    }

    /// Starts `binary` as the deployed service on two free loopback ports.
    pub(crate) fn start(&self, binary: &Path, profile_file: Option<&str>) -> Result<Service> {
        let native = SocketAddr::from(([127, 0, 0, 1], free_loopback_port()?));
        let browser = SocketAddr::from(([127, 0, 0, 1], free_loopback_port()?));
        // Nothing listens there once the probe's socket is closed: the
        // official gateway's revocations are refused at once.
        let official = SocketAddr::from(([127, 0, 0, 1], free_loopback_port()?));
        let mut config = json!({
            "listen": native.to_string(),
            "browser": { "listen": browser.to_string() },
            "database": login(&self.database, "central_runtime", self.database.runtime())?,
            "official_address": official.to_string(),
            "funding": { "liberapay": false },
        });
        for key in ["opaque_setup", "bridge", "token_keys", "push"] {
            config[key] = self
                .secrets
                .get(key)
                .cloned()
                .or_fail("The service's secrets are incomplete")?;
        }
        let mut cmd = Command::new(binary);
        cmd.arg("--accounts-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(file) = profile_file {
            cmd.env("LLVM_PROFILE_FILE", file);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        let mut child = cmd.spawn().or_fail("Cannot start central-service")?;
        let wrote = child
            .stdin
            .take()
            .map(|mut stdin| stdin.write_all(config.to_string().as_bytes()));
        drop(config);
        if !matches!(wrote, Some(Ok(()))) {
            let _ = process::stop_tree(&mut child);
            return Err(Fail::new("Failed writing central-service's configuration"));
        }
        if let Err(failure) = wait_ready_line(&mut child, READY, "central-service") {
            let _ = process::stop_tree(&mut child);
            return Err(failure);
        }
        Ok(Service {
            child,
            native,
            browser,
        })
    }

    /// The bridge credential, which `central-load`'s official gateway presents.
    fn bridge(&self) -> Result<Value> {
        self.secrets
            .get("bridge")
            .cloned()
            .or_fail("The service's secrets have no bridge")
    }
}

/// A running service: its process and its two listeners.
pub(crate) struct Service {
    child: Child,
    native: SocketAddr,
    browser: SocketAddr,
}

impl Service {
    /// The listener the players' clients use.
    pub(crate) fn native(&self) -> SocketAddr {
        self.native
    }

    /// The CPU time the process has used so far (user and system, all its
    /// threads), where the system says it (`/proc`, Linux).
    pub(crate) fn cpu(&self) -> Option<Duration> {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", self.child.id())).ok()?;
        cpu_of(&stat)
    }

    /// Stops it with `SIGINT`, so an instrumented build writes its counts.
    pub(crate) fn stop(mut self) -> Result<()> {
        graceful_stop(&mut self.child, "central-service")?;
        if !crate::socket::refused(self.native.port())
            || !crate::socket::refused(self.browser.port())
        {
            return Err(Fail::new(
                "could not verify central-service listener closure",
            ));
        }
        Ok(())
    }
}

/// `utime` and `stime` of `/proc/<pid>/stat`, in the kernel's fixed
/// hundredths of a second (`USER_HZ`).
fn cpu_of(stat: &str) -> Option<Duration> {
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ticks: u64 = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    Some(Duration::from_millis(ticks * 10))
}

/// What one load reported: its requests answered and refused, and its time.
pub(crate) struct Report {
    pub(crate) answered: u64,
    pub(crate) refused: u64,
    pub(crate) busy: u64,
    pub(crate) took: Duration,
    /// Each request kind's median time, by name.
    pub(crate) medians: Vec<(String, u64)>,
    /// Each refused request kind with its refusals by word (`busy: 3`), most first.
    pub(crate) refusals: Vec<(u64, String)>,
    /// Every kind of refusal there was: the request and the word.
    pub(crate) kinds: BTreeSet<(String, String)>,
}

/// Puts `load` on `service` with `driver`, the run's accounts named `prefix`.
pub(crate) fn put(
    driver: &Path,
    rig: &Rig,
    service: &Service,
    load: Load,
    prefix: &str,
) -> Result<Report> {
    let plan = json!({
        "native": service.native.to_string(),
        "browser": service.browser.to_string(),
        "bridge": rig.bridge()?,
        "prefix": prefix,
        "players": load.players,
        "rounds": load.rounds,
        "pause_ms": load.pause_ms,
        "visitors": load.visitors,
    })
    .to_string();
    let started = Instant::now();
    let output = process::feed(
        Command::new(driver).stdin(Stdio::piped()),
        plan.as_bytes(),
        "central-load could not run",
    )?;
    let took = started.elapsed();
    let text = String::from_utf8_lossy(&output.stdout);
    let mut report = Report {
        answered: 0,
        refused: 0,
        busy: 0,
        took,
        medians: Vec::new(),
        refusals: Vec::new(),
        kinds: BTreeSet::new(),
    };
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(total) = value.get("total") {
            report.answered = total["answered"].as_u64().unwrap_or(0);
            report.refused = total["refused"].as_u64().unwrap_or(0);
            report.busy = total["busy"].as_u64().unwrap_or(0);
        } else if let Some(name) = value["request"].as_str() {
            if let Some(median) = value["median_us"].as_u64() {
                report.medians.push((name.to_owned(), median));
            }
            let words = value["refused"].as_object().into_iter().flatten();
            report
                .kinds
                .extend(words.map(|(word, _)| (name.to_owned(), word.clone())));
            if let Some(refused) = refusals(name, &value["refused"]) {
                report.refusals.push(refused);
            }
        }
    }
    report.refusals.sort_unstable_by(|a, b| b.cmp(a));
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        for line in why.lines().take(8) {
            println!("  {line}");
        }
        return Err(Fail::new(
            "central-load's players could not finish their evening",
        ));
    }
    if report.answered == 0 {
        return Err(Fail::new("central-load reported no answered request"));
    }
    Ok(report)
}

/// Step 2 for `central-service`: the instrumented service in `bin_dir`
/// under the load, its counts going to `profile_file`.
pub(crate) fn train(root: &Path, bin_dir: &Path, profile_file: &str) -> Result<()> {
    let driver = load_driver(root)?;
    let binary = bin_path(bin_dir, "central-service");
    let rig = Rig::new(&root.join("ops/grants.sql"), &binary, Some(profile_file))?;
    let outcome = (|| -> Result<()> {
        let service = rig.start(&binary, Some(profile_file))?;
        let prefix = format!("pgo-{}", random::hex(3)?);
        let loaded = put(&driver, &rig, &service, TRAINING, &prefix);
        let stopped = service.stop();
        let report = loaded?;
        stopped?;
        println!(
            "PGO: central-service trained with {} answered and {} refused requests ({} over a budget) in {:.1} s",
            report.answered,
            report.refused,
            report.busy,
            report.took.as_secs_f64()
        );
        for (_, line) in report.refusals.iter().take(6) {
            println!("  refused: {line}");
        }
        // A load that met mostly refusals trained the refusals.
        if report.refused * 4 > report.answered {
            return Err(Fail::new(
                "central-service's training was refused more than a fifth of the time",
            ));
        }
        Ok(())
    })();
    let cleanup = rig.clean();
    after_cleanup(outcome, cleanup)
}

/// A request's refusals from its report line (`{"busy": 3, "rejected": 1}`):
/// their total and `name busy 3, rejected 1`, or `None` when it had none.
fn refusals(name: &str, refused: &Value) -> Option<(u64, String)> {
    let kinds = refused.as_object()?;
    let total: u64 = kinds.values().filter_map(Value::as_u64).sum();
    let words: Vec<String> = kinds
        .iter()
        .filter_map(|(kind, count)| Some(format!("{kind} {}", count.as_u64()?)))
        .collect();
    (total > 0).then(|| (total, format!("{name} {}", words.join(", "))))
}

/// `--generate-secrets` as an operator runs it, into a pipe.
fn generate_secrets(binary: &Path, profile_file: Option<&str>) -> Result<Value> {
    let mut cmd = Command::new(binary);
    cmd.arg("--generate-secrets");
    if let Some(file) = profile_file {
        cmd.env("LLVM_PROFILE_FILE", file);
    }
    let output = process::capture(&mut cmd, "central-service could not generate its secrets")?;
    if !output.status.success() {
        return Err(Fail::new("central-service could not generate its secrets"));
    }
    serde_json::from_slice(&output.stdout).or_fail("central-service's secrets are not JSON")
}

/// Runs `binary mode` with `input` on standard input and answers its
/// standard output; the input is a login's document, never an argument.
fn run_with_stdin(
    binary: &Path,
    mode: &str,
    input: &str,
    profile_file: Option<&str>,
    failure: &str,
) -> Result<String> {
    let mut cmd = Command::new(binary);
    cmd.arg(mode);
    if let Some(file) = profile_file {
        cmd.env("LLVM_PROFILE_FILE", file);
    }
    let output = process::feed(&mut cmd, input.as_bytes(), failure)?;
    if !output.status.success() {
        return Err(Fail::new(failure));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A database login of the deployed configuration (`production.rs`
/// `Database`): the fixture on loopback, verified against its authority.
fn login(database: &Database, user: &str, password: &str) -> Result<Value> {
    Ok(json!({
        "host": "127.0.0.1",
        "port": database.port(),
        "name": Database::NAME,
        "user": user,
        "password": password,
        "ca_certificate": database.authority()?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_cpu_time_of_a_process() {
        let stat = "1234 (central-service) S 1 1234 1234 0 -1 4194560 2000 0 0 0 250 75 0 0 20 0 9 0 100 0 0";
        assert_eq!(cpu_of(stat), Some(Duration::from_millis(3250)));
        let odd = "1 (a) b) S 1 1 1 0 -1 0 0 0 0 0 7 3 0 0";
        assert_eq!(cpu_of(odd), Some(Duration::from_millis(100)));
        assert_eq!(cpu_of("garbage"), None);
    }

    #[test]
    fn names_a_requests_refusals() {
        let refused = json!({ "busy": 3, "rejected": 1 });
        assert_eq!(
            refusals("social/chat/send", &refused),
            Some((4, "social/chat/send busy 3, rejected 1".to_owned()))
        );
        assert_eq!(refusals("health", &json!({})), None);
        assert_eq!(refusals("health", &Value::Null), None);
    }
}
