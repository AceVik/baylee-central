//! `docker exec -i <container> <program> <arguments…>`: the program itself, as
//! PostgreSQL's own user, on the socket of the PostgreSQL beside it. Everything
//! else Docker can do is refused, so that the installer needs nothing more.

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
