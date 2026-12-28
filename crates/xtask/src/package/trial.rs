//! The trial of a release on the database of the one before it, and of the
//! way back: what the server's installer does (`crates/central-deploy`), on a
//! throwaway PostgreSQL with `central-load`'s synthetic players.
//!
//! ```text
//! before: migrate, grant, start, an evening of players, stop
//! new:    migrate, grant, start, answers as its commit, players, stop
//! before: no rights, its own rights, start, players, stop
//! ```
//!
//! The first two have to pass. When the last does not, the package says that
//! there is no way back, and why.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use super::Before;
use crate::fail::{Fail, OrFail, Result, after_cleanup};
use crate::pgo::service::{Load, Rig, load_driver, put};
use crate::random;

/// Enough players to write into most tables, in about a minute.
const EVENING: Load = Load {
    players: 6,
    rounds: 2,
    pause_ms: 1_000,
    visitors: 1,
};

/// `Ok` inside when the release before runs again after the new one, else why
/// not.
pub(super) fn run(
    root: &Path,
    files: &Path,
    commit: &str,
    before: Option<&Before>,
    migrations: &[String],
    one_way: &[String],
) -> Result<std::result::Result<(), String>> {
    let driver = load_driver(root)?;
    let new = files.join("central-service");
    let old = before.map(|before| before.files.join("central-service"));
    let first = before.map_or(files, |before| &before.files);
    let rig = Rig::new(
        &first.join("grants.sql"),
        &first.join("central-service"),
        None,
    )?;
    let outcome = (|| {
        if let Some(old) = &old {
            evening(&driver, &rig, old, None)?;
            println!("package: the release before ran on its own database");
        }
        rig.adopt(&files.join("grants.sql"), &new)?;
        evening(&driver, &rig, &new, Some(commit))?;
        println!("package: this release ran on it and answers as {commit}");
        let (Some(before), Some(old)) = (before, &old) else {
            return Ok(Err("there is no release before with a package".to_owned()));
        };
        if let Some(name) = one_way
            .iter()
            .find(|name| !before.manifest.migrations.contains(name))
        {
            return Ok(Err(format!("migration {name} is marked as having none")));
        }
        let added = migrations.len() - before.manifest.migrations.len().min(migrations.len());
        let mut rights = std::fs::read(root.join("ops/no-rights.sql"))
            .or_fail("ops/no-rights.sql is unreadable")?;
        rights.extend(
            std::fs::read(before.files.join("grants.sql"))
                .or_fail("The rights of the release before are unreadable")?,
        );
        let back = rig
            .rights(&rights)
            .and_then(|()| evening(&driver, &rig, old, None));
        Ok(match back {
            Ok(()) => {
                println!("package: the release before runs again after {added} new migrations");
                Ok(())
            }
            Err(why) => Err(format!(
                "{} does not run after {added} new migrations ({why})",
                before.manifest.tag
            )),
        })
    })();
    let cleanup = rig.clean();
    match outcome {
        Ok(back) => cleanup.map(|()| back),
        Err(why) => Err(after_cleanup(Err(why), cleanup)
            .err()
            .unwrap_or_else(|| Fail::new("The trial failed"))),
    }
}

/// Starts `binary`, asks which commit it is where one is named, lets the
/// players play and stops it.
fn evening(driver: &Path, rig: &Rig, binary: &Path, commit: Option<&str>) -> Result<()> {
    let service = rig.start(binary, None)?;
    let played = commit
        .map_or(Ok(()), |commit| answers_as(service.native(), commit))
        .and_then(|()| {
            let prefix = format!("trial-{}", random::hex(3)?);
            let report = put(driver, rig, &service, EVENING, &prefix)?;
            if report.refused * 4 > report.answered {
                return Err(Fail::new("most of the players' requests were refused"));
            }
            Ok(())
        });
    let stopped = service.stop();
    after_cleanup(played, stopped)
}

/// Whether `GET /health/release` names `commit`.
fn answers_as(address: SocketAddr, commit: &str) -> Result<()> {
    let failure = "central-service does not answer /health/release";
    let wait = Some(Duration::from_secs(5));
    let mut stream = TcpStream::connect(address).or_fail(failure)?;
    stream.set_read_timeout(wait).or_fail(failure)?;
    stream
        .write_all(
            b"GET /health/release HTTP/1.1\r\nHost: central.baylee.app\r\nConnection: close\r\n\r\n",
        )
        .or_fail(failure)?;
    let mut answer = String::new();
    stream
        .take(4096)
        .read_to_string(&mut answer)
        .or_fail(failure)?;
    let body = answer.split_once("\r\n\r\n").or_fail(failure)?.1;
    if answer.starts_with("HTTP/1.1 200 ") && body.trim() == commit {
        return Ok(());
    }
    Err(Fail::new(
        "central-service was not built as this commit (CENTRAL_COMMIT)",
    ))
}
