//! The ignored database tests of `central-postgres` and `central-client`
//! against the fixture, with no ambient database credential, for at most
//! five minutes per suite, and each suite required to have run. Each suite's
//! program is built before its time starts: with a new compiler nothing is
//! cached, and the build alone can take minutes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::{Scope, roles::Secrets};
use crate::fail::{Fail, OrFail, Result};
use crate::process::Watched;
use crate::workspace;

const PASSED: &str = "test result: ok. 1 passed; 0 failed";

/// The store's own suites. The last two are the replicated ranked matches, whose
/// many hosts and players ask the database so often that each part needs the
/// time of a suite on a busy machine.
const STORE: [&str; 3] = [
    "migrations_ids_roles_rollback_and_locking",
    "replicated_matches",
    "one_host_left",
];

const ACCESS: &str = "tower_access::scoped_identity";
const DELIVERY: &str = "tower_awards::scoped_delivery";

const CLIENT: [&str; 5] = [
    "real_native_login_restore_migration_and_adversarial_paths",
    ACCESS,
    DELIVERY,
    "page_sign_in",
    "device_sign_in",
];

type Tests = &'static [&'static str];

fn selected(scope: Scope) -> (Tests, Tests) {
    match scope {
        Scope::All | Scope::Prebuilt => (&STORE, &CLIENT),
        Scope::Store => (&STORE, &[]),
        Scope::Replicas => (&STORE[1..], &[]),
        Scope::TowerAwards => (&["tower_awards"], &[DELIVERY]),
        Scope::TowerAccess => (&[], &[ACCESS]),
        Scope::Page => (&["page_sign_in"], &["page_sign_in"]),
        Scope::Devices => (&["device_sign_in"], &["device_sign_in"]),
        Scope::Advent => (&["advent_staging_login_rolls_back_and_retries"], &[]),
        Scope::Tower => (&["tower_authority"], &[]),
        Scope::WebPlay => (&["web_play"], &[]),
        Scope::AiPlayers => (&["ai_players"], &[]),
        Scope::Administration => (&["administration"], &[]),
    }
}

pub(super) fn run(
    root: &Path,
    port: u16,
    secrets: &Secrets,
    tls: &Path,
    scope: Scope,
) -> Result<()> {
    let (store, client) = selected(scope);
    let suite = |package: &str, tests: Tests| {
        if tests.is_empty() {
            return Ok(());
        }
        let program = if scope == Scope::Prebuilt {
            root.join("target/fixture").join(package)
        } else {
            build(root, package)?
        };
        tests.iter().try_for_each(|name| {
            run_suite(
                &root.join("crates").join(package),
                port,
                secrets,
                tls,
                &program,
                name,
            )
        })
    };
    // Only the two databases are independent. In each, keep the same
    // order, roles and rows between tests. Join both before cleanup, even
    // when the first one fails.
    std::thread::scope(|threads| {
        let native = threads.spawn(|| suite("central-client", client));
        let database = suite("central-postgres", store);
        native
            .join()
            .or_fail("Native integration suite panicked")??;
        database
    })
}

fn run_suite(
    directory: &Path,
    port: u16,
    secrets: &Secrets,
    tls: &Path,
    program: &Path,
    name: &str,
) -> Result<()> {
    println!("Running PostgreSQL integration test {name}.");
    let mut command = Command::new(program);
    command
        .args(["--ignored", "--test-threads=1", "--exact", name])
        .current_dir(directory)
        .env_remove("POSTGRES_PASSWORD")
        .env_remove("PGPASSWORD")
        .env_remove("DATABASE_URL")
        .env("CENTRAL_TEST_FIXTURE", "isolated-v1")
        .env("CENTRAL_TEST_PORT", port.to_string())
        .env("CENTRAL_TEST_MIGRATOR_PASSWORD", &secrets.migrator)
        .env("CENTRAL_TEST_RUNTIME_PASSWORD", &secrets.runtime)
        .env(
            "CENTRAL_TEST_ADVENT_IMPORT_PASSWORD",
            &secrets.advent_importer,
        )
        .env(
            "CENTRAL_TEST_BUGHUNTER_IMPORT_PASSWORD",
            &secrets.bughunter_importer,
        )
        .env("CENTRAL_TEST_LEGACY_PASSWORD", &secrets.legacy)
        .env("CENTRAL_TEST_CA_PEM", tls.join("ca.pem"))
        .env("CENTRAL_TEST_WRONG_CA_PEM", tls.join("wrong.pem"));
    let tests = Watched::start(&mut command, "PostgreSQL integration tests failed")?;
    let (status, stdout, stderr) = tests.finish(
        Duration::from_mins(5),
        "PostgreSQL integration tests timed out",
    )?;
    let stdout = String::from_utf8_lossy(&stdout);
    println!("{stdout}");
    if !status.success() {
        println!("{}", String::from_utf8_lossy(&stderr));
        return Err(Fail::new("PostgreSQL integration tests failed"));
    }
    if stdout.matches(PASSED).count() != 1 {
        return Err(Fail::new(
            "Expected PostgreSQL integration suite did not run",
        ));
    }
    Ok(())
}

/// Builds the suite's program with a limit of its own. It gets no fixture and
/// no password: a build script has no use for them.
fn build(root: &Path, package: &str) -> Result<PathBuf> {
    let mut command = Command::new(workspace::cargo());
    command
        .args(["test", "--locked", "-p", package, "--test", "postgres"])
        .args(["--no-run", "--message-format=json-render-diagnostics"])
        .current_dir(root)
        .env_remove("POSTGRES_PASSWORD")
        .env_remove("PGPASSWORD")
        .env_remove("DATABASE_URL");
    let (status, stdout, stderr) =
        Watched::start(&mut command, "PostgreSQL integration tests did not build")?.finish(
            Duration::from_mins(15),
            "Building the PostgreSQL integration tests timed out",
        )?;
    if !status.success() {
        println!("{}", String::from_utf8_lossy(&stderr));
        return Err(Fail::new("PostgreSQL integration tests did not build"));
    }
    let mut binaries = stdout.split(|byte| *byte == b'\n').filter_map(|line| {
        let message = serde_json::from_slice::<serde_json::Value>(line).ok()?;
        (message["target"]["name"] == "postgres" && message["target"]["kind"][0] == "test")
            .then_some(())?;
        Some(PathBuf::from(message["executable"].as_str()?))
    });
    let binary = binaries.next().or_fail("Missing PostgreSQL test program")?;
    if binaries.next().is_some() {
        return Err(Fail::new("Ambiguous PostgreSQL test program"));
    }
    Ok(binary)
}
