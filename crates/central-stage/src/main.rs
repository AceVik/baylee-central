//! The server `central-deploy` is tried on, inside a throwaway container that
//! `cargo xtask deploy-test` starts. The installer there is the shipped
//! program with the shipped units; what is played around it is this one:
//!
//! - as `init`: the container's first process, which becomes systemd;
//! - as `play`: puts releases up, starts the update and looks at what became of
//!   the server, one accident after the other ([`play`]);
//! - as `central-service`, `central-web` and `central-picture-worker`: the
//!   programs of made-up releases ([`release`]). What a release does is appended
//!   to its programs, so that each has another hash;
//! - as `docker`: `docker exec` into the database's container, which here is the
//!   PostgreSQL beside it ([`docker`]).
//!
//! It is never shipped, holds no secret and reaches nothing outside the
//! container.
#![forbid(unsafe_code)]

mod docker;
mod play;
mod release;
mod site;
mod world;

use std::os::unix::process::CommandExt as _;
use std::process::{Command, ExitCode};

/// Becomes the container's systemd. Docker shows a container its part of the
/// control groups read-only; systemd writes there, and nowhere above it.
fn init() -> ExitCode {
    let mounted = Command::new("mount")
        .args(["-o", "remount,rw", "/sys/fs/cgroup"])
        .status();
    if !mounted.is_ok_and(|status| status.success()) {
        eprintln!("central-stage: the control groups stay read-only");
        return ExitCode::FAILURE;
    }
    let failed = Command::new("/usr/lib/systemd/systemd").exec();
    eprintln!("central-stage: {failed}");
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let name = args.first().map_or("", String::as_str);
    let name = name.rsplit('/').next().unwrap_or_default().to_owned();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    match (name.as_str(), &rest[..]) {
        ("df", _) => {
            println!("Available\n1");
            ExitCode::SUCCESS
        }
        ("docker", rest) => docker::run(rest),
        ("pg_dump", rest) => docker::cut_dump(rest),
        ("central-service" | "central-web" | "central-picture-worker", rest) => {
            release::run(&name, rest)
        }
        (_, ["init"]) => init(),
        (_, ["play", installer, ops, part]) => play::run(installer, ops, part),
        _ => {
            eprintln!("usage: central-stage play <central-deploy> <ops folder> <part of a name>");
            ExitCode::from(2)
        }
    }
}
