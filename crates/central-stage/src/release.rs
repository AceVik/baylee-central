//! The programs of a made-up release. What it does stands behind the
//! program's own bytes: the same program with another text is another release.
//!
//! It is as strict as the real service where the installer could go wrong: it
//! runs as `central`, starts only on a database that has its migrations, and
//! only with exactly its own rights. One of the real service's ([`Release::real`])
//! hands everything but its start on to that one.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

/// What stands before the release's text at the end of a program.
const MARK: &[u8] = b"\n--release--\n";

/// What is wrong with a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    None,
    /// It does not take the server's configuration.
    Configuration,
    /// Its migration does not go through.
    Migration,
    LiveMigration,
    LostRow,
    /// It gives a right to a role this server does not have.
    Role,
    NoRoom,
    Interrupted,
    /// Its service does not stay up.
    Start,
    /// Its website does not.
    Website,
    /// Its installer does not run here.
    Installer,
}

/// The real service, as every user here may run it.
pub const REAL: &str = "/usr/local/lib/central-service";

/// How a release behaves.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub commit: String,
    /// How many migrations it knows; each makes a table `kept_<n>`.
    pub migrations: u32,
    pub fault: Fault,
    /// How many seconds its migration takes.
    pub slow: u64,
    /// How many its service takes until it answers.
    pub late: u64,
    /// It is the real service on the real tables. With a fault, a stand-in that
    /// adds a table, a schema and a right to them and does not start.
    pub real: bool,
}

impl Release {
    /// Its rights, as `ops/grants.sql` would give them: one table each
    /// migration, all to read, so another release's are never its own. A real
    /// one's are what is in `ops`, and one more for the table it adds.
    pub fn grants(&self, ops: &Path) -> String {
        if self.real {
            let mut sql = fs::read_to_string(ops.join("grants.sql")).expect("the real grants");
            if self.fault != Fault::None {
                let _ = writeln!(sql, "GRANT SELECT ON {} TO central_runtime;", self.added());
            }
            return sql;
        }
        let mut sql = String::from("GRANT USAGE ON SCHEMA central_identity TO central_runtime;\n");
        for at in 1..=self.migrations {
            let _ = writeln!(
                sql,
                "GRANT SELECT ON central_identity.kept_{at} TO central_runtime;"
            );
        }
        if self.fault == Fault::Role {
            sql.push_str("GRANT USAGE ON SCHEMA central_identity TO central_bughunter_importer;\n");
        }
        sql
    }

    /// The table a stand-in for the real service adds.
    fn added(&self) -> String {
        let digit = &self.commit[..1];
        format!("central_identity.added_{digit}")
    }

    /// `program` as this release's.
    pub fn stamp(&self, program: &[u8]) -> Vec<u8> {
        let text = serde_json::to_vec(self).expect("a release is JSON");
        [program, MARK, &text].concat()
    }

    /// The release this very program is of.
    fn own() -> Option<Self> {
        let program = fs::read("/proc/self/exe").ok()?;
        let at = program
            .windows(MARK.len())
            .rposition(|window| window == MARK)?;
        serde_json::from_slice(&program[at + MARK.len()..]).ok()
    }
}

pub fn run(name: &str, args: &[&str]) -> ExitCode {
    let Some(release) = Release::own() else {
        eprintln!("{name}: no release");
        return ExitCode::FAILURE;
    };
    let user = Command::new("id").arg("-un").output();
    let user = user.map_or_else(|_| Vec::new(), |said| said.stdout);
    if name == "central-service" && user != b"central\n" && user != b"central-rehearsal\n" {
        eprintln!("{name}: not as its user");
        return ExitCode::FAILURE;
    }
    // Only the isolated unit has a private socket here.
    let trial = user == b"central-rehearsal\n";
    // The real one reads the configuration itself.
    if release.real && name == "central-service" && args != ["--accounts-stdin"] {
        return real(&release, args);
    }
    let mut config = String::new();
    let _ = std::io::stdin().take(4096).read_to_string(&mut config);
    let done = match (name, args) {
        ("central-web", ["--config-stdin"]) => {
            release.fault != Fault::Website && serve(28794, &release)
        }
        (_, ["--check-accounts-stdin"]) => {
            config.trim() == "{}" && release.fault != Fault::Configuration
        }
        (_, ["--migrations"]) => {
            println!(r#"{{"row_changes":{{}}}}"#);
            true
        }
        (_, ["--check-database"]) => trial && fits(&release),
        (_, ["--migrate-stdin"]) => migrate(&release, trial),
        (_, ["--after-restore-stdin"]) => {
            sql("INSERT INTO central_identity.played VALUES ('after restore')").is_ok()
        }
        (_, ["--accounts-stdin"]) => {
            let fits = fits(&release);
            if !fits {
                eprintln!("{name}: not its migrations or not its rights");
            }
            let starts = fits && release.fault != Fault::Start;
            if starts {
                std::thread::sleep(Duration::from_secs(release.late));
            }
            starts && serve(28790, &release)
        }
        _ => false,
    };
    if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The real service does what is asked; after its migrations comes one more.
fn real(release: &Release, args: &[&str]) -> ExitCode {
    let went = Command::new(REAL).args(args).status();
    let mut went = went.is_ok_and(|status| status.success());
    if went && args == ["--migrate-stdin"] {
        let digit = &release.commit[..1];
        went = sql(&format!(
            "CREATE TABLE IF NOT EXISTS {} (what text);
             CREATE SCHEMA IF NOT EXISTS central_more_{digit};
             CREATE TABLE IF NOT EXISTS central_more_{digit}.things (what text);
             INSERT INTO public.seaql_migrations VALUES ('m999999_added_{digit}', 0)
               ON CONFLICT DO NOTHING;",
            release.added()
        ))
        .is_ok();
    }
    if went {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Runs SQL as the migration's login; what it answers.
pub fn sql(sql: &str) -> Result<String, String> {
    const NAME: &str = "PGAPPNAME";
    let socket = "/run/central-rehearsal";
    let mut connect = Command::new("psql");
    let mut database = "baylee_central".to_owned();
    if Path::new(socket).join("name").exists() {
        connect.args(["-h", socket]);
        database =
            fs::read_to_string(format!("{socket}/name")).map_err(|error| error.to_string())?;
    }
    let mut child = connect
        // As the real service calls itself.
        .env(NAME, std::env::var(NAME).unwrap_or("baylee-central".into()))
        .args(["-X", "-q", "-A", "-t", "-w", "-v", "ON_ERROR_STOP=1"])
        .args(["--single-transaction", "-U", "central_migrator"])
        .args(["-d", &database, "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(sql.as_bytes());
    }
    let said = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if said.status.success() {
        Ok(String::from_utf8_lossy(&said.stdout).trim().to_owned())
    } else {
        Err(format!("psql: {}", said.status))
    }
}

/// All pending migrations as one transaction, as the real one does it.
fn migrate(release: &Release, trial: bool) -> bool {
    let mut change = String::from(
        "CREATE SCHEMA IF NOT EXISTS central_identity;
         CREATE TABLE IF NOT EXISTS public.seaql_migrations
           (version varchar NOT NULL PRIMARY KEY, applied_at bigint NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_matches (state text NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_hosts (host int);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_pause
           (one boolean PRIMARY KEY DEFAULT true CHECK (one), paused_until timestamptz NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.migrated (what text NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.played (what text NOT NULL);\n",
    );
    for at in 1..=release.migrations {
        let _ = writeln!(
            change,
            "CREATE TABLE IF NOT EXISTS central_identity.kept_{at} (what text);
             CREATE SCHEMA IF NOT EXISTS central_more_{at};
             INSERT INTO public.seaql_migrations VALUES ('m{at:06}', 0) ON CONFLICT DO NOTHING;"
        );
    }
    if trial && release.fault == Fault::Interrupted {
        change.push_str("SELECT pg_sleep(60);\n");
    }
    if release.fault == Fault::LostRow {
        change.push_str("DELETE FROM central_identity.played;\n");
    }
    if !trial {
        let (slow, commit) = (release.slow, &release.commit);
        let _ = writeln!(
            change,
            "SELECT pg_sleep({slow});
         INSERT INTO central_identity.migrated VALUES ('{commit}');"
        );
    }
    if release.fault == Fault::Migration || (!trial && release.fault == Fault::LiveMigration) {
        change.push_str("SELECT 1 / 0;\n");
    }
    sql(&change).is_ok()
}

/// Whether the database has at least its migrations, and the runtime exactly
/// its rights.
fn fits(release: &Release) -> bool {
    let has = sql("SELECT count(*) FROM public.seaql_migrations");
    let rights = sql("SELECT count(*) FROM information_schema.role_table_grants
         WHERE grantee = 'central_runtime' AND table_schema = 'central_identity'");
    let number = |said: Result<String, String>| said.ok()?.parse::<u32>().ok();
    number(has).is_some_and(|has| has >= release.migrations)
        && number(rights) == Some(release.migrations)
}

/// Answers on loopback until it is stopped.
fn serve(port: u16, release: &Release) -> bool {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) else {
        return false;
    };
    for stream in listener.incoming().flatten() {
        let _ = answer(stream, release);
    }
    true
}

fn answer(mut stream: TcpStream, release: &Release) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut asked = [0; 1024];
    let read = stream.read(&mut asked)?;
    let asked = String::from_utf8_lossy(&asked[..read]);
    let path = asked.split(' ').nth(1).unwrap_or_default();
    let body = match path {
        "/health/live" => "alive\n".to_owned(),
        "/health/release" | "/robots.txt" => format!("{}\n", release.commit),
        _ => return stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n"),
    };
    stream.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}").as_bytes())
}
