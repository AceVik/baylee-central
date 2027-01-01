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
//! there is no way back, and why. It passes when the players are refused nothing
//! that they were not refused before the new release came.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use super::{Before, NO_RIGHTS};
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
    before: &std::result::Result<Before, String>,
    migrations: &[String],
    one_way: &[String],
) -> Result<std::result::Result<(), String>> {
    let source = std::env::var_os("CENTRAL_TRIAL_SOURCE").map(|path| root.join(path));
    if let Some(source) = &source {
        let commits = super::commits(source)?;
        let revision = commits.first().or_fail("missing previous revision")?;
        if !super::commits(root)?.contains(revision) || revision == commit {
            return Err(Fail::new("the fixture must come from an earlier commit"));
        }
        if let Ok(previous) = before
            && revision != &previous.manifest.commit
        {
            return Err(Fail::new(
                "the store tests are not from the signed release before",
            ));
        }
    }
    let driver = load_driver(root)?;
    let new = files.join("central-service");
    let previous = before
        .as_ref()
        .ok()
        .map(|b| b.files.clone())
        .or_else(|| source.as_ref().map(|s| s.join("target/debug")));
    let old = previous
        .as_ref()
        .map(|folder| folder.join("central-service"));
    let first = previous.as_deref().unwrap_or(files);
    let old_driver = source.as_deref().map(load_driver).transpose()?;
    let players = old_driver.as_deref().unwrap_or(&driver);
    let rig = Rig::new(
        &first.join("grants.sql"),
        &first.join("central-service"),
        None,
    )?;
    let outcome = (|| {
        let mut usual = BTreeSet::new();
        if let Some(old) = &old {
            usual = evening(players, &rig, old, None)?;
            rig.rights(
                b"DO $$ BEGIN IF NOT EXISTS (SELECT FROM central_identity.accounts)
                THEN RAISE EXCEPTION 'empty fixture'; END IF; END $$;",
            )?;
            println!("package: the release before ran on its own database");
        }
        rig.adopt(&files.join("grants.sql"), &new)?;
        evening(&driver, &rig, &new, Some(commit))?;
        println!("package: this release ran on it and answers as {commit}");
        let (before, old) = match (before, &old) {
            (Ok(before), Some(old)) => (before, old),
            (Err(why), _) => return Ok(Err(why.clone())),
            (Ok(_), None) => return Err(Fail::new("The release before has no program")),
        };
        if let Some(name) = one_way
            .iter()
            .find(|name| !before.manifest.migrations.contains(name))
        {
            return Ok(Err(format!("migration {name} is marked as having none")));
        }
        let added = migrations.len() - before.manifest.migrations.len().min(migrations.len());
        // As the server does it: the new package's own file.
        let mut rights = std::fs::read(files.join(NO_RIGHTS))
            .or_fail("The package's no-rights.sql is unreadable")?;
        rights.extend(
            std::fs::read(before.files.join("grants.sql"))
                .or_fail("The rights of the release before are unreadable")?,
        );
        let back = rig
            .rights(&rights)
            .and_then(|()| {
                rig.old_stores(
                    source
                        .as_deref()
                        .or_fail("no previous source for store tests")?,
                )
            })
            .and_then(|()| evening(players, &rig, old, None))
            .and_then(|refused| nothing_new(&usual, &refused));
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

/// The kinds of refusals an evening may have: which request, and with which word.
type Refusals = BTreeSet<(String, String)>;

/// Whether an evening went as the `usual` one. A table or a right the release
/// before misses shows in one kind of request, which may be few of all. A budget
/// that is used up (`busy`) hangs on the machine's speed and says nothing.
fn nothing_new(usual: &Refusals, refused: &Refusals) -> Result<()> {
    let new: Vec<String> = refused
        .difference(usual)
        .filter(|(_, word)| word != "busy")
        .map(|(request, word)| format!("{request} {word}"))
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    Err(Fail::new(format!(
        "its players were refused what they had before: {}",
        new.join(", ")
    )))
}

/// Starts `binary`, asks which commit it is where one is named, lets the
/// players play and stops it; what they were refused.
pub(super) fn evening(
    driver: &Path,
    rig: &Rig,
    binary: &Path,
    commit: Option<&str>,
) -> Result<Refusals> {
    let service = rig.start(binary, None)?;
    let played = commit
        .map_or(Ok(()), |commit| answers_as(service.native(), commit))
        .and_then(|()| {
            let prefix = format!("trial-{}", random::hex(3)?);
            let report = put(driver, rig, &service, EVENING, &prefix)?;
            if report.refused * 4 > report.answered {
                return Err(Fail::new("most of the players' requests were refused"));
            }
            Ok(report.kinds)
        });
    let stopped = service.stop();
    match played {
        Ok(refused) => stopped.map(|()| refused),
        Err(why) => Err(after_cleanup(Err(why), stopped)
            .err()
            .unwrap_or_else(|| Fail::new("The evening failed"))),
    }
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

#[cfg(test)]
mod tests {
    use super::{Refusals, nothing_new};

    #[test]
    #[ignore = "requires a built central-service and the PostgreSQL 18 fixture"]
    fn release_store_fixture() {
        let root = crate::workspace::root().unwrap();
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map_or_else(|| root.join("target"), std::path::PathBuf::from);
        let service = target.join("debug/central-service");
        let grants = root.join("ops/grants.sql");
        let rig = super::Rig::new(&grants, &service, None).unwrap();
        let result = rig.old_stores(&root);
        rig.clean().unwrap();
        result.unwrap();
    }

    #[test]
    fn one_request_that_was_answered_before_is_enough() {
        let refused = |kinds: &[(&str, &str)]| -> Refusals {
            let own = |(request, word): &(&str, &str)| ((*request).into(), (*word).into());
            kinds.iter().map(own).collect()
        };
        let usual = refused(&[("login", "rejected")]);
        nothing_new(&usual, &refused(&[])).unwrap();
        nothing_new(&usual, &refused(&[("login", "rejected"), ("chat", "busy")])).unwrap();
        for new in [("decks", "unavailable"), ("login", "unavailable")] {
            let why = nothing_new(&usual, &refused(&[new])).unwrap_err();
            assert!(why.to_string().contains(new.0), "{why}");
        }
    }
}
