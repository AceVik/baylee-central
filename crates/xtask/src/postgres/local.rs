//! The package trial on a builder without Docker. The private socket is
//! inside the new cluster. TCP uses the fixture's TLS and random passwords.
use super::{Database, Fixture, roles, tls};
use crate::fail::{Fail, OrFail, Result, after_cleanup};
use crate::{process, socket};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub(super) struct Cluster {
    child: Child,
    data: PathBuf,
    port: u16,
}

impl Database {
    pub(crate) fn quick() -> Result<Option<Self>> {
        if Command::new("docker")
            .arg("info")
            .output()
            .is_ok_and(|out| out.status.success())
        {
            return Self::start().map(Some);
        }
        let present = |name| {
            Command::new(name)
                .arg("--version")
                .output()
                .is_ok_and(|out| {
                    out.status.success()
                        && String::from_utf8_lossy(&out.stdout).contains("PostgreSQL) 18.")
                })
        };
        if !["postgres", "initdb", "pg_ctl", "psql"]
            .into_iter()
            .all(present)
        {
            return Ok(None);
        }
        Self::local().map(Some)
    }

    fn local() -> Result<Self> {
        let failure = "cannot start the trial's PostgreSQL 18";
        let secrets = roles::Secrets::new()?;
        let tls = tls::authority()?;
        let data = tls.path().join("data");
        process::succeed(
            Command::new("initdb")
                .arg("-D")
                .arg(&data)
                .args([
                    "--no-sync",
                    "--no-locale",
                    "--encoding=UTF8",
                    "--auth-local=trust",
                    "--auth-host=scram-sha-256",
                    "-U",
                    "postgres",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
            failure,
        )?;
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|s| s.local_addr())
            .or_fail(failure)?
            .port();
        let child = Command::new("postgres")
            .arg("-D")
            .arg(&data)
            .arg("-k")
            .arg(&data)
            .args([
                "-p",
                &port.to_string(),
                "-h",
                "127.0.0.1",
                "-c",
                "ssl=on",
                "-c",
                "ssl_cert_file=../server.crt",
                "-c",
                "ssl_key_file=../server.key",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_fail(failure)?;
        let mut cluster = Cluster { child, data, port };
        if let Err(why) = cluster.bootstrap(&secrets) {
            let cleanup = cluster.stop();
            return after_cleanup(Err(why), cleanup).and(Err(Fail::new(failure)));
        }
        Ok(Self {
            local: Some(cluster),
            secrets,
            port,
            fixture: Fixture {
                name: String::new(),
                container: None,
                port: Some(port),
                tls: Some(tls),
            },
        })
    }
}

impl Cluster {
    fn bootstrap(&mut self, secrets: &roles::Secrets) -> Result<()> {
        let failure = "the trial's PostgreSQL 18 did not start";
        for _ in 0..150 {
            if self.child.try_wait().or_fail(failure)?.is_some() {
                break;
            }
            if self
                .apply("postgres", "postgres", b"SELECT 1", failure)
                .is_ok()
            {
                return self.apply(
                    "postgres",
                    "postgres",
                    roles::bootstrap_sql(secrets).as_bytes(),
                    "trial role bootstrap failed (diagnostics withheld)",
                );
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(Fail::new(failure))
    }

    pub(super) fn apply(
        &self,
        user: &str,
        database: &str,
        sql: &[u8],
        failure: &str,
    ) -> Result<()> {
        let result = process::feed(
            Command::new("psql").arg("-h").arg(&self.data).args([
                "-p",
                &self.port.to_string(),
                "-Xqw",
                "-v",
                "ON_ERROR_STOP=1",
                "-U",
                user,
                "-d",
                database,
            ]),
            sql,
            failure,
        )?;
        if result.status.success() {
            Ok(())
        } else {
            Err(Fail::new(failure))
        }
    }

    pub(super) fn stop(&mut self) -> Result<()> {
        let failure = "the trial's PostgreSQL did not stop cleanly";
        if self.child.try_wait().or_fail(failure)?.is_none() {
            let stop = Command::new("pg_ctl")
                .arg("-D")
                .arg(&self.data)
                .args(["stop", "-m", "fast", "-w", "-t", "15"])
                .output();
            if !stop.is_ok_and(|out| out.status.success()) {
                let _ = self.child.kill();
            }
        }
        let status = self.child.wait().or_fail(failure)?;
        if !socket::refused(self.port) || !status.success() {
            return Err(Fail::new(failure));
        }
        Ok(())
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.stop();
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "needs local PostgreSQL 18 and OpenSSL"]
fn owned_cluster() {
    let database = Database::local().unwrap();
    let result = database.apply_as_migrator(b"SELECT 1", "no access");
    database.clean().unwrap();
    result.unwrap();
}
