//! The `PostgreSQL` integration fixture: a
//! pinned `PostgreSQL` 18 in an owned, read-only container on a loopback port,
//! serving TLS from a synthetic authority (`tls.rs`), with migration and
//! runtime roles under random passwords (`container.rs`); then the ignored
//! database tests of `central-postgres` and `central-client` against it
//! (`suite.rs`). Afterwards the container, its port and the TLS material
//! are removed and each removal is proved, also when a step failed.
//!
//! The passwords reach Docker and the tests only through environment
//! variables and standard input, never an argument, and are never printed.

mod cleanup;
mod container;
mod local;
mod roles;
mod suite;
mod tls;

use std::path::Path;

use crate::fail::{Fail, Result, after_cleanup};
use crate::owned::OwnedDir;
use crate::random;

/// Which independently bounded integration suite to exercise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The SDK transport suite and the complete store suite.
    All,
    /// Both suites from this run's workspace test build.
    Prebuilt,
    /// Schema, migration, account and authority regressions only.
    Store,
    /// Calendar imports, private collection rights, ranked and casual art.
    Advent,
    /// The focused expedition authority regression only.
    Tower,
    /// Only native Tower identity over the real SDK/HTTP/database boundary.
    TowerAccess,
    /// Verified permanent Tower receipt and account-projection storage only.
    TowerAwards,
    /// Codes and play sessions of a browser's sign-in at a gateway only.
    WebPlay,
    /// Signing in from Baylee's own page only.
    Page,
    /// Signing in with a device's own key only.
    Devices,
    /// AI players only: their life, runners, setup, ratings by hand, carousel.
    AiPlayers,
    /// Replicated ranked matches only: hosts, votes, recovery, one host alone.
    Replicas,
    /// What an administrator reads and orders only.
    Administration,
}

/// What the fixture owns, for its cleanup.
pub(super) struct Fixture {
    name: String,
    container: Option<String>,
    port: Option<u16>,
    tls: Option<OwnedDir>,
}

pub(crate) fn run(root: &Path, exercise_failure: bool, scope: Scope) -> Result<()> {
    let name = format!("central-test-{}", random::hex(8)?);
    println!("Owned PostgreSQL fixture: {name}");
    let mut fixture = Fixture {
        name,
        container: None,
        port: None,
        tls: None,
    };
    let outcome = exercise(&mut fixture, root, exercise_failure, scope);
    let cleanup = fixture.clean();
    after_cleanup(outcome, cleanup)?;
    println!("PostgreSQL fixture passed and its owned container/listener were removed.");
    Ok(())
}

fn exercise(
    fixture: &mut Fixture,
    root: &Path,
    exercise_failure: bool,
    scope: Scope,
) -> Result<()> {
    container::ensure_image()?;
    let tls = fixture.tls.insert(tls::authority()?);
    let secrets = roles::Secrets::new()?;
    let tls_path = tls.path().to_path_buf();
    fixture.create(&tls_path, &secrets)?;
    let port = fixture.start()?;
    if exercise_failure {
        return Err(Fail::new("Synthetic fixture failure"));
    }
    fixture.bootstrap(&secrets)?;
    suite::run(root, port, &secrets, &tls_path, scope)
}

/// The fixture for another task: `PostgreSQL` 18 as the integration suites
/// get it (pinned image, read-only container, TLS from a synthetic
/// authority, the migration and runtime logins under random passwords),
/// started and bootstrapped, for the caller to migrate and use. Used by the
/// PGO training of `central-service` (`pgo/service.rs`). [`Database::clean`]
/// removes it and proves each removal.
pub(crate) struct Database {
    local: Option<local::Cluster>,
    fixture: Fixture,
    secrets: roles::Secrets,
    port: u16,
}

impl Database {
    /// Starts an owned fixture; whatever was made before a failure is removed.
    pub(crate) fn start() -> Result<Self> {
        let name = format!("central-pgo-{}", random::hex(8)?);
        println!("Owned PostgreSQL fixture: {name}");
        let mut fixture = Fixture {
            name,
            container: None,
            port: None,
            tls: None,
        };
        let started = (|| -> Result<(roles::Secrets, u16)> {
            container::ensure_image()?;
            let tls = fixture.tls.insert(tls::authority()?);
            let tls_path = tls.path().to_path_buf();
            let secrets = roles::Secrets::new()?;
            fixture.create(&tls_path, &secrets)?;
            let port = fixture.start()?;
            fixture.bootstrap(&secrets)?;
            Ok((secrets, port))
        })();
        match started {
            Ok((secrets, port)) => Ok(Self {
                local: None,
                fixture,
                secrets,
                port,
            }),
            Err(failure) => {
                let cleanup = fixture.clean();
                Err(after_cleanup(Err(failure), cleanup)
                    .err()
                    .unwrap_or_else(|| Fail::new("PostgreSQL fixture failed")))
            }
        }
    }

    /// The database the logins own: the native suites' own.
    pub(crate) const NAME: &'static str = "central_native_test";

    /// Its port on IPv4 loopback.
    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// The certificate authority its server certificate is signed by, as PEM.
    pub(crate) fn authority(&self) -> Result<String> {
        let dir = self
            .fixture
            .tls
            .as_ref()
            .ok_or_else(|| Fail::new("The fixture's TLS material is gone"))?;
        std::fs::read_to_string(dir.path().join("ca.pem"))
            .map_err(|_| Fail::new("The fixture's certificate authority is unreadable"))
    }

    /// The password of `central_migrator`, which owns the tables.
    pub(crate) fn migrator(&self) -> &str {
        &self.secrets.migrator
    }

    /// The password of `central_runtime`, the service's login.
    pub(crate) fn runtime(&self) -> &str {
        &self.secrets.runtime
    }

    /// Runs `sql` as `central_migrator` on [`Self::NAME`] through `psql` in
    /// the container, as the installer applies the grants; what `psql`
    /// says is withheld.
    pub(crate) fn apply_as_migrator(&self, sql: &[u8], failure: &str) -> Result<()> {
        if let Some(cluster) = &self.local {
            return cluster.apply("central_migrator", Self::NAME, sql, failure);
        }
        let id = self
            .fixture
            .container
            .as_deref()
            .ok_or_else(|| Fail::new(failure))?;
        let output = crate::process::feed(
            container::docker().args([
                "exec",
                "-i",
                id,
                "psql",
                "-X",
                "-q",
                "-v",
                "ON_ERROR_STOP=1",
                "-h",
                "/var/run/postgresql",
                "-U",
                "central_migrator",
                "-d",
                Self::NAME,
            ]),
            sql,
            failure,
        )?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Fail::new(failure))
        }
    }

    /// Run the old store tests in place. The normal integration suite would
    /// start from an empty schema and try to run its own migration list.
    pub(crate) fn old_stores(&self, source: &Path) -> Result<()> {
        let failure = "the previous release's store tests did not pass";
        let result = crate::process::capture(
            std::process::Command::new(crate::workspace::cargo())
                .current_dir(source)
                .args([
                    "test",
                    "--locked",
                    "-p",
                    "central-postgres",
                    "--test",
                    "release",
                    "--",
                    "--ignored",
                    "--test-threads=1",
                ])
                .env_remove("DATABASE_URL")
                .env_remove("PGPASSWORD")
                .env("CENTRAL_TEST_FIXTURE", "release-v1")
                .env("CENTRAL_TEST_PORT", self.port.to_string())
                .env("CENTRAL_TEST_RUNTIME_PASSWORD", &self.secrets.runtime)
                .env("CENTRAL_TEST_LEGACY_PASSWORD", &self.secrets.legacy),
            failure,
        )?;
        let output = String::from_utf8_lossy(&result.stdout);
        if !result.status.success() || !output.lines().any(|line| line.ends_with(" ... ok")) {
            return Err(Fail::new(failure));
        }
        Ok(())
    }

    /// Removes the container, its port and the TLS material, and proves it.
    pub(crate) fn clean(mut self) -> Result<()> {
        if let Some(mut cluster) = self.local.take() {
            let stopped = cluster.stop();
            let removed = self.fixture.tls.take().map_or(Ok(()), OwnedDir::remove);
            return after_cleanup(stopped, removed);
        }
        self.fixture.clean()
    }
}
