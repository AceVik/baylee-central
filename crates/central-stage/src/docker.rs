//! `docker exec -i <container> <program> <arguments…>`: the program itself, as
//! PostgreSQL's own user, on the socket of the PostgreSQL beside it. Everything
//! else Docker can do is refused, so that the installer needs nothing more.

use std::io::Write as _;
use std::os::unix::process::CommandExt as _;
use std::process::{Command, ExitCode};

/// What the installer calls the database's container by default.
pub const CONTAINER: &str = "baylee-postgres-1";

pub fn run(args: &[&str]) -> ExitCode {
    let args = match args {
        [
            "exec",
            "-i",
            CONTAINER,
            "nice",
            "-n",
            "19",
            "ionice",
            "-c",
            "3",
            "pg_dump",
            ..,
        ] => {
            let failed = Command::new("runuser")
                .args(["-u", "postgres", "--"])
                .args(&args[3..])
                .exec();
            eprintln!("docker: {failed}");
            return ExitCode::from(126);
        }
        other => other,
    };
    let [
        "exec",
        "-i",
        CONTAINER,
        program @ ("psql" | "pg_dump" | "pg_restore"),
        rest @ ..,
    ] = args
    else {
        eprintln!("docker: not in this play: {args:?}");
        return ExitCode::from(125);
    };
    let failed = Command::new("runuser")
        .args(["-u", "postgres", "--", program])
        .args(rest)
        .exec();
    eprintln!("docker: {failed}");
    ExitCode::from(126)
}

/// `pg_dump` where this program stands in its place: the rehearsal's dump is
/// whole, and of the one to go back to only the first half is there.
pub fn cut_dump(args: &[&str]) -> ExitCode {
    let said = Command::new("/usr/lib/postgresql/18/bin/pg_dump")
        .args(args)
        .output();
    let Ok(said) = said else {
        return ExitCode::FAILURE;
    };
    let whole = args
        .iter()
        .any(|arg| arg.starts_with("--lock-wait-timeout"));
    let to = said.stdout.len() / if whole { 1 } else { 2 };
    let wrote = std::io::stdout().write_all(&said.stdout[..to]);
    if said.status.success() && wrote.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
