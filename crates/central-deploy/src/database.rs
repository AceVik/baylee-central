//! The database, through `psql` and `pg_dump` in its container and under the
//! migration's login: it owns the tables, so it may read, dump and grant, and
//! it is no superuser. No password passes through here.

use crate::command::{Input, run, run_into};
use crate::fail::{During as _, Fail, Result};
use crate::settings::Settings;
use std::fs::File;
use std::io::{Seek as _, Write as _};
use std::path::Path;
use std::time::Duration;

const SOON: Duration = Duration::from_mins(1);
const LONG: Duration = Duration::from_mins(30);

/// Everything the services' roles hold, taken away, for a database a dump was
/// just put into. To go back from a release its own copy is used
/// ([`central_package::manifest::NO_RIGHTS`]).
pub const NO_RIGHTS: &str = include_str!("../../../ops/no-rights.sql");

/// Everything of Central's in the database, taken out before a dump goes in.
const NO_CENTRAL: &str = include_str!("../../../ops/no-central.sql");

/// What the sessions of a migration this program starts are called.
pub const SESSION: &str = "central-deploy";

pub struct Database<'a>(pub &'a Settings);

impl Database<'_> {
    /// `docker exec` of a program of PostgreSQL's, as the migration's login.
    fn args<'b>(&'b self, program: &'b str, rest: &[&'b str]) -> Vec<&'b str> {
        let Settings {
            container,
            grantor,
            database,
            ..
        } = self.0;
        [
            &[
                "exec", "-i", container, program, "-w", "-U", grantor, "-d", database,
            ][..],
            rest,
        ]
        .concat()
    }

    /// Runs SQL as one transaction, stopping at the first error.
    fn change(&self, sql: Input, limit: Duration) -> Result<()> {
        let args = self.args(
            "psql",
            &[
                "-X",
                "-q",
                "-v",
                "ON_ERROR_STOP=1",
                "--single-transaction",
                "-f",
                "-",
            ],
        );
        run("docker", &args, sql, limit).map(|_| ())
    }

    /// One value.
    fn ask(&self, sql: &str) -> Result<String> {
        let args = self.args(
            "psql",
            &["-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-c", sql],
        );
        Ok(run("docker", &args, Input::Nothing, SOON)?
            .trim()
            .to_owned())
    }

    fn count(&self, sql: &str) -> Result<u64> {
        self.ask(sql)?.parse().during("the database's answer")
    }

    /// Whether the login reaches the database and is no superuser.
    ///
    /// # Errors
    /// When not.
    pub fn ready(&self) -> Result<()> {
        let sql = "SELECT rolsuper FROM pg_catalog.pg_roles WHERE rolname = current_user";
        match self.ask(sql).during("the database")?.as_str() {
            "f" => Ok(()),
            _ => Err(Fail::new("the migration's login is a superuser")),
        }
    }

    /// How large it is, in bytes.
    ///
    /// # Errors
    /// When it does not say.
    pub fn size(&self) -> Result<u64> {
        self.count("SELECT pg_catalog.pg_database_size(pg_catalog.current_database())")
    }

    /// Whether this table is there.
    fn has(&self, table: &str) -> Result<bool> {
        let sql = format!("SELECT pg_catalog.to_regclass('{table}') IS NOT NULL");
        Ok(self.ask(&sql)? == "t")
    }

    /// How many migrations it has.
    ///
    /// # Errors
    /// When it does not say.
    pub fn history(&self) -> Result<u64> {
        if self.has("public.seaql_migrations")? {
            self.count("SELECT count(*) FROM public.seaql_migrations")
        } else {
            Ok(0)
        }
    }

    /// A push can cross branches, but never undo or exchange a migration.
    pub fn compatible(&self, migrations: &[String]) -> Result<()> {
        if self.count("SHOW server_version_num")? < 180_000 {
            return Err(Fail::new("staging needs PostgreSQL 18 or newer"));
        }
        if self.has("public.seaql_migrations")? {
            let history =
                self.ask("SELECT version FROM public.seaql_migrations ORDER BY version")?;
            compatible(&history, migrations)?;
        }
        Ok(())
    }

    /// How many ranked matches are being played or about to be.
    ///
    /// # Errors
    /// When it does not say.
    pub fn matches(&self) -> Result<u64> {
        self.count(
            "SELECT count(*) FROM central_identity.ranked_matches WHERE state IN ('reserved', 'playing')",
        )
    }

    /// Asks the running Central to make no new match for `seconds`, or to go on
    /// with 0. The lock waits for every match that is being made, whose
    /// transaction holds a host, so that one is counted by [`Self::matches`]
    /// afterwards and none comes later. A database from before migration 000083
    /// has no such table, and then nothing is asked.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn pairing(&self, seconds: u64) -> Result<()> {
        const TABLE: &str = "central_identity.ranked_pause";
        if !self.has(TABLE)? {
            return Ok(());
        }
        let sql = if seconds == 0 {
            format!("DELETE FROM {TABLE}")
        } else {
            format!(
                "SET LOCAL lock_timeout = '10s';
                 LOCK TABLE central_identity.ranked_hosts IN EXCLUSIVE MODE;
                 INSERT INTO {TABLE} (paused_until) VALUES (pg_catalog.now() + interval '{seconds} seconds')
                 ON CONFLICT (one) DO UPDATE SET paused_until = excluded.paused_until"
            )
        };
        self.change(Input::Text(sql.into_bytes()), SOON)
    }

    /// Gives the rights in `grants`, after `first`, which may take some away.
    ///
    /// # Errors
    /// When the file is no plain SQL or the database refuses; then no right
    /// has changed.
    pub fn rights(&self, mut first: Vec<u8>, grants: &Path) -> Result<()> {
        first.extend(plain_sql(grants)?);
        self.change(Input::Text(first), SOON)
    }

    /// Ends what a migration this program started and that was killed still does
    /// here, and no other session of the login: one a person started goes on.
    /// PostgreSQL finishes a statement before it notices that nobody listens,
    /// and until then its locks keep everybody else out.
    ///
    /// # Errors
    /// When one does not end.
    pub fn settle(&self) -> Result<()> {
        // CASE, because the conditions of a WHERE have no order: nobody else's
        // session may be ended before it is looked at.
        let left = self.count(&format!(
            "SELECT count(*) FILTER (WHERE NOT ended) FROM (
               SELECT CASE WHEN usename = current_user AND application_name = '{SESSION}'
                             AND datname = pg_catalog.current_database()
                      THEN pg_catalog.pg_terminate_backend(pid, 30000) ELSE true END AS ended
                 FROM pg_catalog.pg_stat_activity)",
        ))?;
        if left == 0 {
            return Ok(());
        }
        Err(Fail::passing("a killed migration does not end"))
    }

    /// One low-priority reader, with a bound on waiting behind DDL.
    pub fn snapshot(&self, file: File) -> Result<()> {
        let mut args = self.args("pg_dump", &["-Fc", "--lock-wait-timeout=5s"]);
        args.splice(3..3, ["nice", "-n", "19", "ionice", "-c", "3"]);
        run_into("docker", &args, None, file, LONG)
    }

    /// Writes a dump into `file`.
    ///
    /// # Errors
    /// When it cannot be made.
    pub fn dump(&self, file: File) -> Result<()> {
        run_into("docker", &self.args("pg_dump", &["-Fc"]), None, file, LONG)
    }

    /// Whether a dump reads to its end. Nothing is written.
    ///
    /// # Errors
    /// When it is cut short or damaged.
    pub fn reads(&self, dump: File) -> Result<()> {
        let container = self.0.container.as_str();
        let args = ["exec", "-i", container, "pg_restore", "-f", "/dev/null"];
        run("docker", &args, Input::File(dump), LONG)
            .map(|_| ())
            .during("the dump does not read")
    }

    /// Central's roles on this server, separated by commas.
    ///
    /// # Errors
    /// When it does not say.
    pub fn roles(&self) -> Result<String> {
        self.ask(
            "SELECT pg_catalog.string_agg(rolname::text, ',') FROM pg_catalog.pg_roles
              WHERE pg_catalog.starts_with(rolname::text, 'central_')",
        )
    }

    /// Puts a dump in the place of what is there, all of it or nothing. The SQL
    /// is written whole to `sql`, a file of root's own, before anything is taken
    /// out.
    ///
    /// # Errors
    /// When the dump does not read or the database refuses; it is then as it
    /// was.
    pub fn restore(&self, dump: File, mut sql: File) -> Result<()> {
        let write = "writing the dump's SQL";
        sql.write_all(NO_CENTRAL.as_bytes()).during(write)?;
        let container = self.0.container.as_str();
        let args = ["exec", "-i", container, "pg_restore", "-f", "-"];
        let into = sql.try_clone().during(write)?;
        run_into("docker", &args, Some(dump), into, LONG)?;
        sql.rewind().during(write)?;
        self.change(Input::File(sql), LONG)
    }
}

/// The bytes of a file that is SQL and nothing else: `psql` takes a backslash
/// for a command of its own (to run a program, to connect elsewhere), and the
/// grants need none.
///
/// # Errors
/// When it is empty, has a backslash or does not read.
pub fn plain_sql(path: &Path) -> Result<Vec<u8>> {
    let name = path.display().to_string();
    let sql = std::fs::read(path).during(&name)?;
    if sql.is_empty() || sql.contains(&b'\\') {
        return Err(Fail::new(format!("{name} is empty or holds a backslash")));
    }
    Ok(sql)
}

fn compatible(history: &str, migrations: &[String]) -> Result<()> {
    for (index, applied) in history.lines().enumerate() {
        if migrations.get(index).map(String::as_str) != Some(applied) {
            return Err(Fail::new(format!(
                "cannot push this commit: migration {} already applied is missing or different; staging never rolls migrations back",
                index + 1
            )));
        }
    }
    Ok(())
}

#[test]
fn only_the_exact_history_can_be_continued() {
    let candidate = ["m1".into(), "m2".into()];
    for history in ["", "m1", "m1\nm2"] {
        compatible(history, &candidate).unwrap();
    }
    for history in ["m2", "m1\nm3", "m1\nm2\nm3"] {
        assert!(
            compatible(history, &candidate)
                .unwrap_err()
                .to_string()
                .contains("migration")
        );
    }
}
