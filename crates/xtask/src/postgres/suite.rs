//! The ignored database tests of `central-postgres` and `central-client`
//! against the fixture, with no ambient database credential, for at most
//! five minutes per suite, and each suite required to have run. Each suite's
//! program is built before its time starts: with a new compiler nothing is
//! cached, and the build alone can take minutes.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{Scope, roles::Secrets};
use crate::fail::{Fail, Result};
use crate::process::Watched;
use crate::workspace;

const PASSED: &str = "test result: ok. 1 passed; 0 failed";

pub(super) fn run(
    root: &Path,
    port: u16,
    secrets: &Secrets,
    tls: &Path,
    scope: Scope,
) -> Result<()> {
    if scope == Scope::TowerAwards {
        run_suite(
            root,
            port,
            secrets,
            tls,
            "central-postgres",
            Some("tower_awards"),
        )?;
        return run_suite(
            root,
            port,
            secrets,
            tls,
            "central-client",
            Some("tower_awards::scoped_delivery"),
        );
    }
    if scope == Scope::TowerAccess {
        return run_suite(
            root,
            port,
            secrets,
            tls,
            "central-client",
            Some("tower_access::scoped_identity"),
        );
    }
    if scope == Scope::Page {
        run_suite(
            root,
            port,
            secrets,
            tls,
            "central-postgres",
            Some("page_sign_in"),
        )?;
        return run_suite(
            root,
            port,
            secrets,
            tls,
            "central-client",
            Some("page_sign_in"),
        );
    }
    if scope == Scope::Store {
        return store(root, port, secrets, tls);
    }
    if scope != Scope::All {
        return run_suite(
            root,
            port,
            secrets,
            tls,
            "central-postgres",
            Some(match scope {
                Scope::Advent => "advent_staging_login_rolls_back_and_retries",
                Scope::Tower => "tower_authority",
                Scope::TowerAwards => "tower_awards",
                Scope::WebPlay => "web_play",
                Scope::AiPlayers => "ai_players",
                _ => "replicated_matches",
            }),
        );
    }
    run_suite(
        root,
        port,
        secrets,
        tls,
        "central-client",
        Some("real_native_login_restore_migration_and_adversarial_paths"),
    )?;
    store(root, port, secrets, tls)?;
    run_suite(
        root,
        port,
        secrets,
        tls,
        "central-client",
        Some("tower_access::scoped_identity"),
    )?;
    run_suite(
        root,
        port,
        secrets,
        tls,
        "central-client",
        Some("tower_awards::scoped_delivery"),
    )?;
    run_suite(
        root,
        port,
        secrets,
        tls,
        "central-client",
        Some("page_sign_in"),
    )?;
    Ok(())
}

/// The store's own tests, in two suites: the replicated ranked matches take
/// about as long as a third of everything else.
fn store(root: &Path, port: u16, secrets: &Secrets, tls: &Path) -> Result<()> {
    for filter in [
        "migrations_ids_roles_rollback_and_locking",
        "replicated_matches",
    ] {
        run_suite(root, port, secrets, tls, "central-postgres", Some(filter))?;
    }
    Ok(())
}

fn run_suite(
    root: &Path,
    port: u16,
    secrets: &Secrets,
    tls: &Path,
    package: &str,
    filter: Option<&str>,
) -> Result<()> {
    build(root, package)?;
    println!("Running {package}'s PostgreSQL integration suite.");
    let mut command = Command::new(workspace::cargo());
    command
        .args(["test", "--locked", "-p", package, "--test", "postgres"])
        .args(["--", "--ignored", "--test-threads=1"])
        .current_dir(root)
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
    if let Some(filter) = filter {
        command.arg(filter);
    }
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
fn build(root: &Path, package: &str) -> Result<()> {
    let mut command = Command::new(workspace::cargo());
    command
        .args(["test", "--locked", "-p", package, "--test", "postgres"])
        .arg("--no-run")
        .current_dir(root)
        .env_remove("POSTGRES_PASSWORD")
        .env_remove("PGPASSWORD")
        .env_remove("DATABASE_URL");
    let (status, _, stderr) =
        Watched::start(&mut command, "PostgreSQL integration tests did not build")?.finish(
            Duration::from_mins(15),
            "Building the PostgreSQL integration tests timed out",
        )?;
    if !status.success() {
        println!("{}", String::from_utf8_lossy(&stderr));
        return Err(Fail::new("PostgreSQL integration tests did not build"));
    }
    Ok(())
}
