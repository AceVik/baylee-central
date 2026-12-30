//! Other programs: systemd's, git, and PostgreSQL's in the database's
//! container. Each gets a clean environment, a bound on its time and its
//! arguments one by one; none goes through a shell. What it says on standard
//! error goes to this program's own, the journal.

use crate::fail::{During as _, Fail, Result};
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
/// The most kept of a program's output.
const SAID: u64 = 1 << 20;

/// What a program reads.
pub enum Input {
    Nothing,
    Text(Vec<u8>),
    File(File),
}

/// Runs a program to its end; what it printed, at most a mebibyte of it.
///
/// # Errors
/// When it does not start or ends badly; when it takes longer than `limit`, a
/// [`Fail::passing`].
pub fn run(program: &str, args: &[&str], input: Input, limit: Duration) -> Result<String> {
    let (stdin, text) = match input {
        Input::Nothing => (Stdio::null(), None),
        Input::Text(text) => (Stdio::piped(), Some(text)),
        Input::File(file) => (file.into(), None),
    };
    let mut child = command(program, args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .spawn()
        .during(program)?;
    let writes = text.zip(child.stdin.take()).map(|(text, mut stdin)| {
        // A program that ends before it has read everything says so itself.
        std::thread::spawn(move || drop(stdin.write_all(&text)))
    });
    let reads = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = stdout.by_ref().take(SAID).read_to_end(&mut said);
            let _ = std::io::copy(&mut stdout, &mut std::io::sink());
            said
        })
    });
    let ended = wait(program, &mut child, limit);
    if let Some(writes) = writes {
        let _ = writes.join();
    }
    let said = reads.map_or_else(Vec::new, |reads| reads.join().unwrap_or_default());
    ended?;
    Ok(String::from_utf8_lossy(&said).into_owned())
}

/// Runs a program to its end with its output in `file`.
///
/// # Errors
/// As [`run`].
pub fn run_into(
    program: &str,
    args: &[&str],
    from: Option<File>,
    file: File,
    limit: Duration,
) -> Result<()> {
    let mut child = command(program, args)
        .stdin(from.map_or_else(Stdio::null, Stdio::from))
        .stdout(file)
        // Dump and restore errors can include the row that failed.
        .stderr(Stdio::null())
        .spawn()
        .during(program)?;
    wait(program, &mut child, limit)
}

fn command(program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .env("PATH", PATH)
        .env("LANG", "C.UTF-8")
        .current_dir("/");
    command
}

/// Waits for the end, or ends it when it takes too long.
fn wait(program: &str, child: &mut Child, limit: Duration) -> Result<()> {
    let began = Instant::now();
    loop {
        match child.try_wait().during(program)? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(Fail::new(format!("{program} ended with {status}"))),
            None if began.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                let took = limit.as_secs();
                return Err(Fail::passing(format!(
                    "{program} took longer than {took} s"
                )));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_secs(20);

    #[test]
    fn a_program_reads_prints_and_ends() {
        let text = vec![b'x'; 300_000];
        let said = run("cat", &[], Input::Text(text.clone()), SOON).unwrap();
        assert_eq!(said.into_bytes(), text);
        assert_eq!(run("true", &[], Input::Nothing, SOON).unwrap(), "");
        // more input than it reads, more output than is kept
        run("true", &[], Input::Text(vec![0; 1 << 20]), SOON).unwrap();
        let many = run(
            "head",
            &["-c", "3000000", "/dev/zero"],
            Input::Nothing,
            SOON,
        )
        .unwrap();
        assert_eq!(many.len() as u64, SAID);
    }

    #[test]
    fn a_bad_end_and_a_long_run_are_failures() {
        assert!(run("false", &[], Input::Nothing, SOON).is_err());
        assert!(run("/no/such/program", &[], Input::Nothing, SOON).is_err());
        let began = Instant::now();
        assert!(run("sleep", &["30"], Input::Nothing, Duration::from_millis(100)).is_err());
        assert!(began.elapsed() < SOON);
    }

    #[test]
    fn a_program_sees_no_environment_of_ours() {
        let said = run("env", &[], Input::Nothing, SOON).unwrap();
        let mut names: Vec<&str> = said
            .lines()
            .filter_map(|line| Some(line.split_once('=')?.0))
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["LANG", "PATH"]);
    }
}
