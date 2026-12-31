//! `cargo xtask deploy-test`: the installer of releases (`central-deploy`)
//! on a server of its own, a container with systemd and `PostgreSQL` 18. What is
//! played there is `crates/central-stage`; this starts it and clears up.
//!
//! One scene is played with the real `central-service`, whose build for tests
//! is enough: what counts there is what it does, not how fast.
//!
//! The container has no network, publishes nothing and gets this repository's
//! `ops/` and the programs read-only. It is not privileged: systemd needs
//! `CAP_SYS_ADMIN` and the mounts Docker's `AppArmor` profile forbids, to give
//! each unit the view of the file system its unit file asks for. The isolated
//! rehearsal loopback also requires `CAP_NET_ADMIN`.

use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::fail::{Fail, OrFail, Result};
use crate::owned::OwnedDir;
use crate::{process, random, workspace};

/// The image's name: kept after a run, so that the next one starts at once.
const IMAGE: &str = "baylee-central-stage";
const CONTAINERFILE: &str = include_str!("../../central-stage/Containerfile");
const PROGRAMS: [&str; 2] = ["central-deploy", "central-stage"];
const SERVICE: &str = "central-service";
/// The commit the real service says it is. The play makes other releases of it
/// by writing another one over it.
const COMMIT: &str = "1111111111111111111111111111111111111111";

/// The running server; gone when this is.
struct Server(String);

impl Drop for Server {
    fn drop(&mut self) {
        let gone = Command::new("docker")
            .args(["rm", "--force", "--volumes", &self.0])
            .stdout(Stdio::null())
            .status();
        if !gone.is_ok_and(|status| status.success()) {
            eprintln!("The container {} could not be removed", self.0);
        }
    }
}

impl Server {
    fn start(programs: &Path, ops: &Path) -> Result<Self> {
        let bind =
            |from: &Path, to: &str| format!("type=bind,src={},dst={to},readonly", from.display());
        let server = Self(format!("{IMAGE}-{}", random::hex(8)?));
        process::succeed(
            Command::new("docker")
                .args(["run", "--detach", "--name", &server.0])
                .args(["--network", "none", "--cgroupns", "private"])
                .args(["--cap-add", "SYS_ADMIN", "--cap-add", "NET_ADMIN"])
                .args(["--security-opt", "apparmor=unconfined"])
                .args(["--memory", "2g", "--cpus", "4", "--pids-limit", "1024"])
                .args(["--tmpfs", "/run", "--tmpfs", "/run/lock", "--tmpfs", "/tmp"])
                .args(["--mount", &bind(programs, "/stage/bin")])
                .args(["--mount", &bind(ops, "/stage/ops")])
                .args([IMAGE, "/stage/bin/central-stage", "init"])
                .stdout(Stdio::null()),
            "The throwaway server could not be started",
        )?;
        Ok(server)
    }

    fn exec(&self, args: &[&str]) -> Command {
        let mut command = Command::new("docker");
        command.arg("exec").arg(&self.0).args(args);
        command
    }

    /// Waits until its systemd takes orders.
    fn up(&self) -> Result<()> {
        for _ in 0..60 {
            let mut ask = self.exec(&["systemctl", "is-system-running"]);
            let said = process::capture(&mut ask, "Docker did not answer")?;
            let said = String::from_utf8_lossy(&said.stdout).trim().to_owned();
            // `degraded`: a unit of the image's own failed, none of ours.
            if ["running", "degraded"].contains(&said.as_str()) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(500));
        }
        let _ = Command::new("docker").args(["logs", &self.0]).status();
        Err(Fail::new("The throwaway server's systemd did not start"))
    }
}

/// Builds `programs` and puts them into `to`.
fn build(root: &Path, programs: &[&str], how: &[&str], to: &Path) -> Result<()> {
    let mut build = Command::new(workspace::cargo());
    build
        .args(["build", "--locked", "--message-format=json"])
        .args(how)
        .env("CENTRAL_COMMIT", COMMIT)
        .stderr(Stdio::inherit())
        .current_dir(root);
    for program in programs {
        build.args(["-p", program]);
    }
    let failure = "The programs of the play could not be built";
    let made = process::capture(&mut build, failure)?;
    if !made.status.success() {
        return Err(Fail::new(failure));
    }
    for program in programs {
        let from = executable(&made.stdout, program).or_fail(failure)?;
        std::fs::copy(from, to.join(program)).or_fail(failure)?;
    }
    Ok(())
}

pub(crate) fn run(root: &Path, part: Option<&str>) -> Result<()> {
    let programs = OwnedDir::new("central-stage-")?;
    if part.is_some() {
        build(root, &PROGRAMS, &["--release"], programs.path())?;
        build(root, &[SERVICE], &[], programs.path())?;
    } else {
        for name in PROGRAMS.into_iter().chain([SERVICE]) {
            std::fs::copy(
                root.join("target/release").join(name),
                programs.path().join(name),
            )
            .or_fail("Missing program from the release build")?;
        }
    }
    // Each release of the play has a copy; without its symbols it is a tenth.
    process::succeed(
        Command::new("strip").arg(programs.path().join(SERVICE)),
        "The service's symbols could not be taken off",
    )?;

    let image = process::feed(
        Command::new("docker").args(["build", "--quiet", "--tag", IMAGE, "-"]),
        CONTAINERFILE.as_bytes(),
        "Docker did not answer",
    )?;
    if !image.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&image.stderr));
        return Err(Fail::new("The throwaway server's image could not be built"));
    }

    if let Some(filter) = part {
        play(programs.path(), root, filter)?;
    } else {
        // Each server owns its systemd, PostgreSQL and network. Wait for
        // all four, including cleanup, even when one reports a failure.
        let dir = programs.path();
        thread::scope(|threads| {
            let servers = ["--a", "--b", "--c", "--d"]
                .map(|part| threads.spawn(move || play(dir, root, part)));
            let results =
                servers.map(|server| server.join().or_fail("The throwaway server panicked"));
            for result in results {
                result??;
            }
            Ok::<_, Fail>(())
        })?;
    }
    programs.remove()
}

fn play(programs: &Path, root: &Path, part: &str) -> Result<()> {
    let server = Server::start(programs, &root.join("ops"))?;
    server.up()?;
    let play = [
        "/stage/bin/central-stage",
        "play",
        "/stage/bin/central-deploy",
        "/stage/ops",
        part,
    ];
    process::succeed(
        &mut server.exec(&play),
        "The installer did not do what it should",
    )
}

/// Where cargo put `program`, from its own messages: the target directory may
/// be anywhere.
fn executable(messages: &[u8], program: &str) -> Option<String> {
    String::from_utf8_lossy(messages).lines().find_map(|line| {
        let message: serde_json::Value = serde_json::from_str(line).ok()?;
        (message["target"]["name"] == program).then_some(())?;
        Some(message["executable"].as_str()?.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::executable;

    #[test]
    fn a_program_is_found_where_cargo_says() {
        let messages = br#"{"reason":"compiler-artifact","target":{"name":"central-deploy"},"executable":null}
{"reason":"compiler-artifact","target":{"name":"central-stage"},"executable":"/t/central-stage"}
no message
{"reason":"compiler-artifact","target":{"name":"central-deploy"},"executable":"/t/central-deploy"}"#;
        assert_eq!(
            executable(messages, "central-deploy").as_deref(),
            Some("/t/central-deploy")
        );
        assert_eq!(executable(messages, "central-service"), None);
    }
}
