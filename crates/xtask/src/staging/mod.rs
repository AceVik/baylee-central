//! Two ssh destinations, one queue. Only a signed package reaches the
//! staging machine. The builder keeps the checkout and the signing key.
mod commits;
mod hosts;
mod install;
mod queue;
mod remote;

use crate::fail::{Fail, OrFail, Result, after_cleanup};
use hosts::Hosts;
use queue::Turn;
use std::fmt::Write as _;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const TOOL: &str = "target/quick/xtask";
const NOTE: &str = "last-push";

pub(super) fn run(root: &Path, which: &str) -> Result<()> {
    let hosts = Hosts::read()?;
    if which == "status" {
        return status(&hosts);
    }
    let started = Instant::now();
    let head = commits::head(root)?;
    let builder = Builder::new(&hosts)?;
    if which == "key" {
        let _turn = Turn::take(&hosts.builder, &hosts.dir)?;
        builder.checkout(root, &head)?;
        builder.work(
            &[
                "cargo",
                "build",
                "--locked",
                "-q",
                "--profile",
                "quick",
                "-p",
                "xtask",
            ],
            "building the packer failed",
        )?;
        return builder.work(
            &[TOOL, "staging-public", &hosts.key],
            "cannot read the staging key",
        );
    }
    let mut steps = Steps::default();
    let turn = steps.run("waiting for the builder", || {
        Turn::push(&hosts.builder, &hosts.dir, &head)
    })?;
    let Some(mut turn) = turn else { return Ok(()) };
    let outcome = push(&builder, root, &head, &mut turn, &mut steps);
    steps.add("in all", started);
    let summary = format!("{head}\n{}\n{}", steps.outcome, steps.table());
    print!("{summary}");
    let record = turn.held().and_then(|()| {
        hosts.builder.note(
            &format!("{}/{NOTE}", hosts.dir),
            &format!("{}\n{summary}", now()),
        )
    });
    after_cleanup(outcome, record)
}

struct Builder<'a> {
    hosts: &'a Hosts,
    src: String,
    lock: String,
    home: String,
    path: String,
}

impl<'a> Builder<'a> {
    fn new(hosts: &'a Hosts) -> Result<Self> {
        let src = format!("{}/src", hosts.dir);
        hosts.builder.run(
            &["mkdir", "-p", "--", &src],
            "the builder needs its own writable central_build_dir",
        )?;
        let home = hosts
            .builder
            .need(&["printenv", "HOME"], "no builder home directory")?;
        Ok(Self {
            hosts,
            src,
            lock: format!("{}/work.lock", hosts.dir),
            home: format!("HOME={home}"),
            path: format!(
                "PATH={home}/.cargo/bin:/usr/lib/postgresql/18/bin:/usr/local/bin:/usr/bin:/bin"
            ),
        })
    }

    /// The work lock outlives a broken connection while cargo is still
    /// writing. No profile settings or development endpoints are inherited.
    fn words<'b>(&'b self, args: &[&'b str]) -> Vec<&'b str> {
        let mut command = vec![
            "flock",
            &self.lock,
            "nice",
            "-n",
            "10",
            "env",
            "-i",
            "-C",
            &self.src,
            &self.home,
            &self.path,
            "LANG=C.UTF-8",
            "CARGO_TARGET_DIR=target",
        ];
        command.extend_from_slice(args);
        command
    }

    fn work(&self, args: &[&str], why: &str) -> Result<()> {
        self.hosts.builder.run(&self.words(args), why)
    }

    fn checkout(&self, root: &Path, head: &str) -> Result<()> {
        commits::bring(root, &self.hosts.builder, &self.src, head)?;
        self.work(
            &["git", "checkout", "-qf", "--detach", head],
            "checkout failed",
        )?;
        self.work(
            &["git", "clean", "-qfdx", "-e", "/target/"],
            "cleaning the checkout failed",
        )
    }

    fn tool(&self, args: &[&str], failure: &str) -> Result<String> {
        let output = self
            .hosts
            .builder
            .command(&self.words(args))
            .stderr(std::process::Stdio::inherit())
            .output()
            .or_fail(failure)?;
        if !output.status.success() {
            return Err(Fail::new(failure));
        }
        String::from_utf8(output.stdout).or_fail(failure)
    }
}

fn push(
    builder: &Builder<'_>,
    root: &Path,
    head: &str,
    turn: &mut Turn,
    steps: &mut Steps,
) -> Result<()> {
    let hosts = builder.hosts;
    steps.outcome = "stopped before the build".into();
    let first = steps.run("checking the staging machine", || {
        install::first(&hosts.machine)
    })?;
    steps.run("commits and checkout", || builder.checkout(root, head))?;
    steps.outcome = "build failed".into();
    let commit = format!("CENTRAL_COMMIT={head}");
    turn.held()?;
    steps.run("server programs and packer", || {
        builder.work(
            &[
                "env",
                &commit,
                "cargo",
                "build",
                "-q",
                "--locked",
                "--profile",
                "quick",
                "-p",
                "central-service",
                "-p",
                "central-web-server",
                "-p",
                "central-picture-codec",
                "-p",
                "central-deploy",
                "-p",
                "central-load",
                "-p",
                "xtask",
            ],
            "the quick build failed",
        )
    })?;
    eprintln!("staging: website files, packing and signing");
    let said = builder.tool(
        &[TOOL, "staging-pack", head, &hosts.key],
        "packing or signing failed",
    )?;
    steps.hear(&said);
    turn.held()?;
    std::thread::scope(|scope| {
        let trial = scope.spawn(|| {
            let at = Instant::now();
            let result = builder.tool(
                &[TOOL, "staging-trial", head],
                "the PostgreSQL trial FAILED",
            );
            (result, at.elapsed().as_secs_f64())
        });
        let installed = install::send(builder, head, first, steps);
        let result = trial
            .join()
            .map_err(|_| Fail::new("trial thread failed"))
            .and_then(|(said, seconds)| {
                steps.times.push(("trial (in parallel)".into(), seconds));
                said
            });
        finish(steps, installed, result)
    })
}

fn finish(steps: &mut Steps, installed: Result<()>, trial: Result<String>) -> Result<()> {
    let trial = trial.and_then(|said| {
        if said
            .lines()
            .any(|line| line == "trial passed" || line.starts_with("SKIPPED:"))
        {
            Ok(said)
        } else {
            Err(Fail::new("the PostgreSQL trial gave no result"))
        }
    });
    let deployment = if installed.is_ok() {
        "installed and answering"
    } else {
        "deployment failed"
    };
    let test = match trial.as_deref() {
        Ok(text) if text.lines().any(|line| line.starts_with("SKIPPED:")) => {
            eprintln!("staging: trial SKIPPED: no Docker or local PostgreSQL 18");
            "trial SKIPPED"
        }
        Ok(_) => "trial passed",
        Err(_) => {
            eprintln!("staging: POSTGRESQL TRIAL FAILED; {deployment}");
            "trial FAILED"
        }
    };
    steps.outcome = format!("{deployment}, {test}");
    after_cleanup(installed, trial.map(|_| ()))
}

#[derive(Default)]
struct Steps {
    times: Vec<(String, f64)>,
    outcome: String,
}

impl Steps {
    fn run<T>(&mut self, name: &str, step: impl FnOnce() -> Result<T>) -> Result<T> {
        eprintln!("staging: {name}");
        let at = Instant::now();
        let done = step();
        self.add(name, at);
        done
    }

    fn add(&mut self, name: &str, at: Instant) {
        self.times.push((name.into(), at.elapsed().as_secs_f64()));
    }

    fn hear(&mut self, said: &str) {
        for line in said.lines() {
            if let Some((name, seconds)) =
                line.strip_prefix("STEP ").and_then(|s| s.rsplit_once(' '))
                && let Ok(seconds) = seconds.parse()
            {
                self.times.push((name.into(), seconds));
            }
        }
    }

    fn table(&self) -> String {
        let mut table = String::new();
        for (name, seconds) in &self.times {
            let _ = writeln!(table, "{seconds:>7.1} s  {name}");
        }
        table
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn shown(note: &str, now: u64) -> String {
    let Some((at, rest)) = note.split_once('\n') else {
        return "last push: none".into();
    };
    let minutes = now.saturating_sub(at.parse().unwrap_or(now)) / 60;
    let age = match minutes {
        0..120 => format!("{minutes} min"),
        120..2880 => format!("{} h", minutes / 60),
        _ => format!("{} days", minutes / 1440),
    };
    format!("last push, {age} ago:\n{}", rest.trim_end())
}

fn status(hosts: &Hosts) -> Result<()> {
    let machine = install::status(&hosts.machine);
    let note = hosts
        .builder
        .ask(&["cat", &format!("{}/{NOTE}", hosts.dir)])?;
    println!("{}", shown(&note.unwrap_or_default(), now()));
    machine
}

#[test]
fn the_trial_cannot_hide_a_failure_or_be_hidden_by_a_success() {
    let mut steps = Steps::default();
    steps.hear("STEP pack and sign 1.2\nSTEP bad\n");
    assert_eq!(steps.table(), "    1.2 s  pack and sign\n");
    let fails = || Fail::new("failed");
    assert!(finish(&mut steps, Ok(()), Err(fails())).is_err());
    assert_eq!(steps.outcome, "installed and answering, trial FAILED");
    assert!(finish(&mut steps, Ok(()), Ok(String::new())).is_err());
    assert!(finish(&mut steps, Err(fails()), Ok("trial passed".into())).is_err());
    finish(&mut steps, Ok(()), Ok("trial passed".into())).unwrap();
    assert!(steps.outcome.contains("trial passed"));
    assert!(finish(&mut steps, Err(fails()), Err(fails())).is_err());
    finish(&mut steps, Ok(()), Ok("SKIPPED: no Docker".into())).unwrap();
    assert!(steps.outcome.contains("SKIPPED"));
    assert_eq!(
        shown("10\ninstalled", 310),
        "last push, 5 min ago:\ninstalled"
    );
    assert_eq!(shown("", 1), "last push: none");
}
