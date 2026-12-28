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

/// Everything the services' roles hold, taken away: what a newer release was
/// given on top would keep the release before from starting, whose check wants
/// exactly its own rights. Revoking on a table takes the columns' rights along.
const NOTHING: &str = "\
DO $before$
DECLARE
  one record;
BEGIN
  FOR one IN
    SELECT s.nspname AS place, r.rolname AS role
      FROM pg_catalog.pg_namespace s, pg_catalog.pg_roles r
     WHERE s.nspname IN ('central_identity', 'central_legacy')
       AND r.rolname IN ('central_runtime', 'central_legacy')
  LOOP
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL TABLES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL SEQUENCES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON ALL ROUTINES IN SCHEMA %I FROM %I', one.place, one.role);
    EXECUTE pg_catalog.format('REVOKE ALL ON SCHEMA %I FROM %I', one.place, one.role);
  END LOOP;
END
$before$;
";

/// Everything of Central's in the database, taken out before a dump goes in.
const EMPTIED: &str = "\
DROP SCHEMA IF EXISTS central_identity CASCADE;
DROP SCHEMA IF EXISTS central_legacy CASCADE;
DROP TABLE IF EXISTS public.seaql_migrations;
";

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

    /// How many ranked matches are being played or about to be.
    ///
    /// # Errors
    /// When it does not say.
    pub fn matches(&self) -> Result<u64> {
        self.count(
            "SELECT count(*) FROM central_identity.ranked_matches WHERE state IN ('reserved', 'playing')",
        )
    }

    /// Asks the running Central to pair nobody for `seconds`, or to go on with
    /// 0. A database from before the migration that brought it has no such
    /// table, and then nothing is asked.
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
                "INSERT INTO {TABLE} (paused_until) VALUES (pg_catalog.now() + interval '{seconds} seconds')
                 ON CONFLICT (one) DO UPDATE SET paused_until = excluded.paused_until"
            )
        };
        self.change(Input::Text(sql.into_bytes()), SOON)
    }

    /// Gives the rights in `grants`; with `alone`, instead of all there are.
    ///
    /// # Errors
    /// When the file is no plain SQL or the database refuses; then no right
    /// has changed.
    pub fn rights(&self, grants: &Path, alone: bool) -> Result<()> {
        let mut sql = if alone {
            NOTHING.as_bytes().to_vec()
        } else {
            vec![]
        };
        sql.extend(plain_sql(grants)?);
        self.change(Input::Text(sql), SOON)
    }

    /// Writes a dump into `file`.
    ///
    /// # Errors
    /// When it cannot be made.
    pub fn dump(&self, file: File) -> Result<()> {
        run_into("docker", &self.args("pg_dump", &["-Fc"]), None, file, LONG)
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
        sql.write_all(EMPTIED.as_bytes()).during(write)?;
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
