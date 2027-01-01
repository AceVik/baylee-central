//! The copy lives under root's private directory. Only the transient unit sees
//! its working folder, through a bind mount. It has its own loopback, OS user,
//! TLS identity and cluster. No service configuration or live login goes in.

use crate::command::{self, Input};
use crate::database::{Database, plain_sql};
use crate::fail::{During as _, Fail, Result};
use crate::server::Server;
use crate::settings::Settings;
use central_api::Deployment;
use central_package::manifest::{GRANTS, NO_RIGHTS, SERVICE};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::fd::AsFd as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::Path;
use std::time::Duration;

const UNIT: &str = "baylee-central-rehearsal.service";
const WORK: &str = "/run/central-rehearsal";
const PG: &str = "/usr/lib/postgresql/18/bin";
const MINUTE: Duration = Duration::from_mins(1);
const LONG: Duration = Duration::from_mins(30);
const MIGRATOR: &str = "central_migrator";
const ADMIN: &str = "rehearsal_admin";
const LOGINS: [&str; 3] = [MIGRATOR, "central_runtime", "central_legacy"];

pub fn clear(settings: &Settings) -> Result<()> {
    // A disconnected systemd-run does not itself stop the unit's children.
    let active = command::run(
        "systemctl",
        &["show", UNIT, "-p", "ActiveState", "--value"],
        Input::Nothing,
        MINUTE,
    )?;
    if !matches!(active.trim(), "inactive" | "failed") {
        command::run("systemctl", &["stop", UNIT], Input::Nothing, MINUTE)?;
    }
    for result in [
        fs::remove_file(settings.own.join("rehearsal.dump")),
        fs::remove_dir_all(settings.own.join("rehearsal")),
    ] {
        if let Err(error) = result
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error).during("removing the rehearsal");
        }
    }
    Ok(())
}

pub fn run(server: &Server<'_>, back: bool) -> Result<()> {
    let settings = server.settings;
    let folder = settings.own.join("rehearsal");
    let dump = settings.own.join("rehearsal.dump");
    if fs::metadata(&settings.own)
        .during("the private directory")?
        .mode()
        & 0o077
        != 0
    {
        return Err(Fail::new("the private directory must be mode 0700"));
    }
    fs::create_dir(&folder).during("creating the private copy")?;
    command::run(
        "chown",
        &[
            "central-rehearsal",
            folder.to_str().during("the copy's path")?,
        ],
        Input::Nothing,
        MINUTE,
    )?;
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&dump)
        .during("creating the rehearsal dump")?;
    Database(settings)
        .snapshot(file)
        .during("the rehearsal dump")?;
    let roles = Database(settings).roles().during("the roles")?;
    let executable = std::env::current_exe().during("the installer")?;
    let bin = settings.bin();
    let grants = settings.grants();
    let (unit, network) = (format!("--unit={UNIT}"), network()?);
    let input = format!("StandardInput=file:{}", dump.display());
    let paths = format!("BindPaths={}:{WORK}", folder.display());
    let mut args = vec![
        "--quiet",
        "--collect",
        "--wait",
        &unit,
        "-p",
        "User=central-rehearsal",
        "-p",
        "PrivateNetwork=yes",
        "-p",
        "InaccessiblePaths=-/run/postgresql -/run/docker.sock",
        "-p",
        "PrivateTmp=yes",
        "-p",
        "ProtectSystem=strict",
        "-p",
        "ProtectHome=yes",
        "-p",
        "NoNewPrivileges=yes",
        "-p",
        "UMask=0077",
        "-p",
        "LimitCORE=0",
        "-p",
        "Nice=19",
        "-p",
        "IOSchedulingClass=idle",
        "-p",
        "CPUQuota=100%",
        "-p",
        "RuntimeMaxSec=3600",
        "-p",
        "StandardError=null",
        "-p",
        "StandardOutput=journal",
        "-p",
        &input,
        "-p",
        &paths,
        executable.to_str().during("the installer's path")?,
        "try-copy",
        server.package.to_str().during("the package's path")?,
        if back {
            bin.to_str().during("the service's path")?
        } else {
            "-"
        },
        grants.to_str().during("the grants' path")?,
        &network,
        &roles,
    ];
    args.extend(saying(settings.deployment));
    command::run(
        "systemd-run",
        &args,
        Input::Nothing,
        Duration::from_mins(62),
    )
    .map(|_| ())
    .during("the private database trial")
}

fn tool(program: &str, args: &[&str]) -> Result<()> {
    command::run(program, args, Input::Nothing, MINUTE).map(|_| ())
}

/// What the worker is told of the deployment, after everything else: nothing live,
/// so that its command is the one it has always been.
fn saying(deployment: Deployment) -> Option<&'static str> {
    (deployment != Deployment::Live).then(|| deployment.name())
}

/// What the worker was told ([`saying`]).
fn said(more: &[&str]) -> Result<Deployment> {
    match more {
        [] => Ok(Deployment::Live),
        ["staging"] => Ok(Deployment::Staging),
        _ => Err(Fail::new(
            "the rehearsal was told of no deployment there is",
        )),
    }
}

/// What a mode of the service reads, with the one word a staging database needs
/// beside it ([`saying`]).
fn document(mut input: serde_json::Value, deployment: Deployment) -> serde_json::Value {
    if let (Some(name), Some(fields)) = (saying(deployment), input.as_object_mut()) {
        fields.insert("deployment".into(), name.into());
    }
    input
}

/// The archive is the worker's stdin. The unit kills the entire control group
/// on exit, even if PostgreSQL cannot shut down normally.
pub fn worker(
    package: &Path,
    bin: &Path,
    grants: &Path,
    outside: &str,
    roles: &str,
    more: &[&str],
) -> Result<()> {
    let deployment = said(more)?;
    if network()? == outside {
        return Err(Fail::new("systemd did not isolate the rehearsal network"));
    }
    println!("central-deploy: starting the private database");
    let trial = Trial::start(roles, deployment)?;
    let result = trial.check(package, bin, grants);
    let stopped = tool(
        &format!("{PG}/pg_ctl"),
        &["-D", &format!("{WORK}/data"), "-m", "fast", "-w", "stop"],
    );
    result.and(stopped)
}

struct Trial {
    deployment: Deployment,
    name: String,
    password: String,
    certificate: String,
}

fn network() -> Result<String> {
    Ok(fs::metadata("/proc/self/ns/net")
        .during("the network namespace")?
        .ino()
        .to_string())
}

fn random() -> Result<String> {
    let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid").during("the private name")?;
    let hex = uuid.trim().replace('-', "");
    if hex.len() != 32 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Fail::new("invalid random name"));
    }
    Ok(hex)
}

impl Trial {
    fn start(roles: &str, deployment: Deployment) -> Result<Self> {
        let data = format!("{WORK}/data");
        tool(
            &format!("{PG}/initdb"),
            &[
                "-D",
                &data,
                "-U",
                ADMIN,
                "-A",
                "trust",
                "--no-sync",
                "--locale=C.UTF-8",
            ],
        )?;
        let ca = Self::tls(&data)?;
        // Only this unit sees either socket. Even its TCP clients must use TLS.
        fs::write(
            format!("{data}/pg_hba.conf"),
            "local all all trust\nhostssl all all 127.0.0.1/32 scram-sha-256\n",
        )
        .during("the private login rules")?;
        fs::write(format!("{data}/postgresql.auto.conf"), format!(
            "listen_addresses='127.0.0.1'\nunix_socket_directories='{WORK}'\nssl=on\nmax_parallel_workers=0\nmax_parallel_maintenance_workers=0\nautovacuum=off\n"
        )).during("the rehearsal configuration")?;
        tool(
            &format!("{PG}/pg_ctl"),
            &["-D", &data, "-l", "/dev/null", "-w", "start"],
        )?;
        let trial = Self {
            deployment,
            name: format!("trial_{}", random()?),
            password: random()?,
            certificate: fs::read_to_string(ca).during("the private certificate")?,
        };
        Self::sql(
            ADMIN,
            "postgres",
            &format!(
                "{0}CREATE DATABASE {1} OWNER central_migrator;
             REVOKE CREATE, TEMP ON DATABASE {1} FROM PUBLIC;",
                create_roles(roles, &trial.password)?,
                trial.name
            ),
        )?;
        Ok(trial)
    }

    fn tls(data: &str) -> Result<String> {
        let ca = format!("{WORK}/ca.pem");
        let key = format!("{WORK}/ca.key");
        let server = format!("{data}/server");
        tool(
            "openssl",
            &[
                "req",
                "-x509",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=Rehearsal",
                "-keyout",
                &key,
                "-out",
                &ca,
            ],
        )?;
        tool(
            "openssl",
            &[
                "req",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-nodes",
                "-subj",
                "/CN=localhost",
                "-keyout",
                &format!("{server}.key"),
                "-out",
                &format!("{server}.csr"),
            ],
        )?;
        let extensions = format!("{WORK}/extensions");
        fs::write(
            &extensions,
            "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n",
        )
        .during("the rehearsal certificate")?;
        tool(
            "openssl",
            &[
                "x509",
                "-req",
                "-days",
                "1",
                "-CA",
                &ca,
                "-CAkey",
                &key,
                "-CAcreateserial",
                "-in",
                &format!("{server}.csr"),
                "-extfile",
                &extensions,
                "-out",
                &format!("{server}.crt"),
            ],
        )?;
        Ok(ca)
    }

    fn sql(user: &str, database: &str, sql: &str) -> Result<String> {
        let answer = command::run(
            &format!("{PG}/psql"),
            &[
                "-X",
                "-qAtw",
                "-v",
                "ON_ERROR_STOP=1",
                "-h",
                WORK,
                "-U",
                user,
                "-d",
                database,
                "-f",
                "-",
            ],
            Input::Text(sql.as_bytes().to_vec()),
            LONG,
        )?;
        if answer.len() >= 1 << 20 {
            return Err(Fail::new("the copy's answer was too large"));
        }
        Ok(answer)
    }

    fn ask(&self, sql: &str) -> Result<String> {
        Self::sql(MIGRATOR, &self.name, sql)
    }

    fn service(&self, folder: &Path, mode: &str) -> Result<String> {
        let login = |user: &str| {
            serde_json::json!({
                "host": "127.0.0.1", "port": 5432, "name": self.name, "user": user,
                "password": self.password, "ca_certificate": self.certificate,
            })
        };
        let input = match mode {
            "--migrate-stdin" => serde_json::json!({"database":login(MIGRATOR)}),
            "--check-database" => {
                serde_json::json!({"database":login("central_runtime"),"legacy":login("central_legacy")})
            }
            _ => serde_json::Value::Null,
        };
        let input = document(input, self.deployment);
        println!("central-deploy: rehearsal {mode}");
        let program = folder.join(SERVICE);
        command::run(
            program.to_str().during("the service's path")?,
            &[mode],
            Input::Text(input.to_string().into_bytes()),
            LONG,
        )
    }

    fn rights(&self, mut first: Vec<u8>, grants: &Path) -> Result<()> {
        first.extend(plain_sql(grants)?);
        let sql = String::from_utf8(first).during("the grants")?;
        self.ask(&format!("BEGIN;\n{sql}\nCOMMIT;")).map(|_| ())
    }

    fn counts(&self) -> Result<Counts> {
        let rows = self.ask(r"SELECT pg_catalog.format(
            'SELECT pg_catalog.json_build_array(%L, count(*)) FROM %I.%I',
            pg_catalog.format('%I.%I', n.nspname, c.relname), n.nspname, c.relname)
            FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace
            WHERE c.relkind IN ('r','p') AND n.nspname !~ '^pg_' AND n.nspname <> 'information_schema'
            ORDER BY n.nspname, c.relname
            \gexec")?;
        rows.lines()
            .map(|line| serde_json::from_str(line).during("a row count"))
            .collect()
    }

    fn history(&self, counts: &Counts) -> Result<BTreeSet<String>> {
        if !counts.contains_key(HISTORY) {
            return Ok(BTreeSet::new());
        }
        Ok(self
            .ask("SELECT version FROM public.seaql_migrations;")?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    fn check(&self, package: &Path, bin: &Path, grants: &Path) -> Result<()> {
        println!("central-deploy: restoring the private dump");
        let dump = fs::File::from(
            std::io::stdin()
                .as_fd()
                .try_clone_to_owned()
                .during("the private archive")?,
        );
        fs::write(format!("{WORK}/name"), &self.name).during("the copy name")?;
        command::run(
            &format!("{PG}/pg_restore"),
            &[
                "-w",
                "-e",
                "--no-owner",
                "-h",
                WORK,
                "-U",
                MIGRATOR,
                "-d",
                &self.name,
            ],
            Input::File(dump),
            LONG,
        )?;
        println!("central-deploy: counting the restored tables");
        let before = self.counts()?;
        let had = self.history(&before)?;
        let changes: Changes =
            serde_json::from_str(&self.service(package, "--migrations")?).during("row changes")?;
        self.service(package, "--migrate-stdin")?;
        self.rights(Vec::new(), &package.join(GRANTS))?;
        Self::sql(
            ADMIN,
            &self.name,
            "ALTER ROLE central_runtime SET default_transaction_read_only=on;
            ALTER ROLE central_legacy SET default_transaction_read_only=on;",
        )?;
        self.service(package, "--check-database")?;
        let after = self.counts()?;
        let has = self.history(&after)?;
        changes.verify(&before, &after, &had, &has)?;
        if bin != Path::new("-") {
            self.rights(plain_sql(&package.join(NO_RIGHTS))?, grants)?;
            self.service(bin, "--check-database")?;
        }
        Ok(())
    }
}

/// The roles of the live database and no other: a release that gives rights to
/// one the server lacks has to fail here and not there.
fn create_roles(names: &str, password: &str) -> Result<String> {
    names
        .split(',')
        .map(|name| {
            let plain =
                |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
            if !name.starts_with("central_") || !name.bytes().all(plain) {
                return Err(Fail::new("a role's name is not Central's"));
            }
            Ok(if LOGINS.contains(&name) {
                format!("CREATE ROLE {name} LOGIN PASSWORD '{password}';\n")
            } else {
                format!("CREATE ROLE {name};\n")
            })
        })
        .collect()
}

type Counts = BTreeMap<String, u64>;
const HISTORY: &str = "public.seaql_migrations";

#[derive(Deserialize)]
struct Changes {
    row_changes: BTreeMap<String, Vec<String>>,
}

impl Changes {
    fn verify(
        &self,
        before: &Counts,
        after: &Counts,
        had: &BTreeSet<String>,
        has: &BTreeSet<String>,
    ) -> Result<()> {
        let changed: BTreeSet<_> = has
            .difference(had)
            .filter_map(|migration| self.row_changes.get(migration))
            .flatten()
            .collect();
        if !had.is_subset(has)
            || before.iter().any(|(table, count)| {
                table != HISTORY && !changed.contains(table) && after.get(table) != Some(count)
            })
        {
            return Err(Fail::new("a migration changed an undeclared row count"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The service of a release from before there were two deployments refuses a
    /// key it does not know, and live's rehearsal may run one (`back`).
    #[test]
    fn live_s_rehearsal_says_what_it_always_has_and_staging_s_one_word_more() {
        let input = serde_json::json!({"database": {"user": "central_migrator"}});
        assert_eq!(document(input.clone(), Deployment::Live), input);
        assert_eq!(
            document(input, Deployment::Staging),
            serde_json::json!({
                "database": {"user": "central_migrator"}, "deployment": "staging"
            })
        );
        let none = serde_json::Value::Null;
        assert_eq!(document(none.clone(), Deployment::Staging), none);
        for deployment in Deployment::ALL {
            let told: Vec<&str> = saying(deployment).into_iter().collect();
            assert_eq!(said(&told).unwrap(), deployment);
        }
        assert!(saying(Deployment::Live).is_none());
        assert!(said(&["live"]).is_err() && said(&["staging", "staging"]).is_err());
    }

    #[test]
    fn the_copy_has_the_live_roles_and_no_other_word_gets_into_its_sql() {
        assert_eq!(
            create_roles("central_importer_2,central_runtime", "secret").unwrap(),
            "CREATE ROLE central_importer_2;\nCREATE ROLE central_runtime LOGIN PASSWORD 'secret';\n"
        );
        for bad in [
            "",
            "postgres",
            "central_a;",
            "central_a,",
            "central_A b",
            "central_\"x",
        ] {
            assert!(create_roles(bad, "secret").is_err(), "{bad}");
        }
    }

    #[test]
    fn only_a_newly_applied_migration_can_explain_a_changed_or_missing_table() {
        let changes = Changes {
            row_changes: BTreeMap::from([("added".into(), vec!["a.changed".into()])]),
        };
        let before = Counts::from([
            ("a.changed".into(), 5),
            ("b.changed".into(), 5),
            (HISTORY.into(), 1),
        ]);
        let mut after = Counts::from([
            ("b.changed".into(), 5),
            (HISTORY.into(), 2),
            ("a.new".into(), 7),
        ]);
        let had = BTreeSet::from(["old".into()]);
        let has = BTreeSet::from(["old".into(), "added".into()]);
        changes.verify(&before, &after, &had, &has).unwrap();
        assert!(changes.verify(&before, &after, &has, &has).is_err());
        assert!(changes.verify(&before, &before, &has, &had).is_err());
        after.insert("b.changed".into(), 4);
        assert!(changes.verify(&before, &after, &had, &has).is_err());
    }
}
