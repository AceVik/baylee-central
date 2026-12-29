//! The programs of a made-up release. What it does stands behind the
//! program's own bytes: the same program with another text is another release.
//!
//! It is as strict as the real service where the installer could go wrong: it
//! runs as `central`, starts only on a database that has its migrations, and
//! only with exactly its own rights.

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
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
    /// Its service does not stay up.
    Start,
    /// Its website does not.
    Website,
}

/// How a release behaves.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub commit: String,
    /// How many migrations it knows; each makes a table `kept_<n>`.
    pub migrations: u32,
    pub fault: Fault,
    /// How long its migration takes.
    pub slow: u64,
}

impl Release {
    /// Its rights, as `ops/grants.sql` would give them: one table each
    /// migration, all to read, so another release's are never its own.
    pub fn grants(&self) -> String {
        let mut sql = String::from("GRANT USAGE ON SCHEMA central_identity TO central_runtime;\n");
        for at in 1..=self.migrations {
            let _ = writeln!(
                sql,
                "GRANT SELECT ON central_identity.kept_{at} TO central_runtime;"
            );
        }
        sql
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
    if name == "central-service" && user != b"central\n" {
        eprintln!("{name}: not as its user");
        return ExitCode::FAILURE;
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
        (_, ["--migrate-stdin"]) => migrate(&release),
        (_, ["--after-restore-stdin"]) => {
            sql("INSERT INTO central_identity.played VALUES ('after restore')").is_ok()
        }
        (_, ["--accounts-stdin"]) => {
            let fits = fits(&release);
            if !fits {
                eprintln!("{name}: not its migrations or not its rights");
            }
            fits && release.fault != Fault::Start && serve(28790, &release)
        }
        _ => false,
    };
    if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Runs SQL as the migration's login; what it answers.
pub fn sql(sql: &str) -> Result<String, String> {
    let mut child = Command::new("psql")
        .args(["-X", "-q", "-A", "-t", "-w", "-v", "ON_ERROR_STOP=1"])
        .args(["--single-transaction", "-U", "central_migrator"])
        .args(["-d", "baylee_central", "-f", "-"])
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
fn migrate(release: &Release) -> bool {
    let mut change = String::from(
        "CREATE SCHEMA IF NOT EXISTS central_identity;
         CREATE TABLE IF NOT EXISTS public.seaql_migrations
           (version varchar NOT NULL PRIMARY KEY, applied_at bigint NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_matches (state text NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_hosts (host int);
         CREATE TABLE IF NOT EXISTS central_identity.ranked_pause
           (one boolean PRIMARY KEY DEFAULT true CHECK (one), paused_until timestamptz NOT NULL);
         CREATE TABLE IF NOT EXISTS central_identity.played (what text NOT NULL);\n",
    );
    for at in 1..=release.migrations {
        let _ = writeln!(
            change,
            "CREATE TABLE IF NOT EXISTS central_identity.kept_{at} (what text);
             INSERT INTO public.seaql_migrations VALUES ('m{at:06}', 0) ON CONFLICT DO NOTHING;"
        );
    }
    if release.slow > 0 {
        std::thread::sleep(Duration::from_secs(release.slow));
    }
    if release.fault == Fault::Migration {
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
