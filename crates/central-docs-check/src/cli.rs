//! The command line, the same in both repositories.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use std::{fs, thread};

use crate::check::{Check, Checked};
use crate::finding::{Finding, Kind, Pass, Repair};
use crate::fix;
use crate::flat::Syntax;
use crate::known::{self, KNOWN, Known};
use crate::repository::Repository;
use crate::rules;
use crate::{Fault, Outcome};

/// How the check is called.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// What the caller typed before the task, for messages: `cargo tools docs`.
    pub command: &'a str,
    /// The checkout to work on.
    pub root: &'a Path,
    /// A checkout of the other repository. Without one the references to its
    /// pages are counted and not checked.
    pub other: Option<&'a Path>,
    /// What follows the command.
    pub args: &'a [String],
}

const TASKS: &str = "  check                 every page and section named in documents and code
                        exists; stops at what docs/check-known.txt does not know
      --all             every finding, known ones and advice too
      --kind <kind>     every finding of one kind
      --strict          for the gate: no list, or no way to see that it did not
                        grow, is a failure
      --since <commit>  compare the list with that commit's, not with where the
                        branch left origin/main
  fix                   rewrite what names an old place of docs/moved.toml
      --exact           and give sections named by a part their whole title
      --mark            and mark the other repository's pages as such
      --lines           and turn line numbers into the section they stood in
      --dry-run         say what would change, and change nothing
  known                 strike from docs/check-known.txt what is gone
      --first           write that file for the first time
for all of them:
      --under <path>    only files whose path starts like this
      --other <path>    the checkout of the other repository

kinds that stop: ";

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    all: bool,
    kind: Option<Kind>,
    strict: bool,
    since: Option<String>,
    under: String,
    other: Option<PathBuf>,
    passes: Vec<Pass>,
    dry_run: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Task {
    Help,
    Check(Options),
    Fix(Options),
    Known(Options),
    /// `known --first`.
    First(Options),
}

fn usage(command: &str) -> String {
    let kinds = |stops: bool| {
        let names: Vec<&str> = Kind::ALL
            .iter()
            .filter(|kind| kind.stops() == stops)
            .map(|kind| kind.name())
            .collect();
        names.join(", ")
    };
    format!(
        "usage: {command} <task>\n\n{TASKS}{}\nadvice: {}",
        kinds(true),
        kinds(false)
    )
}

fn parse(args: &[String]) -> Option<Task> {
    let (task, flags) = args.split_first()?;
    if ["help", "--help", "-h"].contains(&task.as_str()) {
        return Some(Task::Help);
    }
    let mut options = Options {
        passes: vec![Pass::Moved],
        ..Options::default()
    };
    let mut first = false;
    let mut flags = flags.iter().map(String::as_str);
    while let Some(flag) = flags.next() {
        match (task.as_str(), flag) {
            (_, "--under") => flags.next()?.clone_into(&mut options.under),
            (_, "--other") => options.other = Some(flags.next()?.into()),
            ("check", "--all") => options.all = true,
            ("check", "--kind") => {
                let name = flags.next()?;
                options.kind = Some(*Kind::ALL.iter().find(|kind| kind.name() == name)?);
            }
            ("check", "--strict") => options.strict = true,
            ("check", "--since") => options.since = Some(flags.next()?.to_owned()),
            ("fix", "--exact") => options.passes.push(Pass::Exact),
            ("fix", "--mark") => options.passes.push(Pass::Mark),
            ("fix", "--lines") => options.passes.push(Pass::Lines),
            ("fix", "--dry-run") => options.dry_run = true,
            ("known", "--first") => first = true,
            _ => return None,
        }
    }
    Some(match task.as_str() {
        "check" => Task::Check(options),
        "fix" => Task::Fix(options),
        "known" if first => Task::First(options),
        "known" => Task::Known(options),
        _ => return None,
    })
}

/// Runs the task `call` names and prints what it found.
///
/// # Errors
/// A new finding, a wrong command line, or a repository that cannot be read.
pub fn run(call: &Call) -> Result<(), Fault> {
    match parse(call.args) {
        None => Err(Fault::new(usage(call.command))),
        Some(Task::Help) => {
            println!("{}", usage(call.command));
            Ok(())
        }
        Some(Task::Check(options)) => check(call, &options),
        Some(Task::Fix(options)) => fix(call, &options),
        Some(Task::Known(options)) => strike(call, &options, false),
        Some(Task::First(options)) => strike(call, &options, true),
    }
}

/// Everything there is to say about a repository.
struct Report {
    here: Repository,
    /// In the order of files and lines.
    findings: Vec<Finding>,
    references: usize,
    unchecked: usize,
}

impl Report {
    fn of(call: &Call, options: &Options) -> Outcome<Self> {
        let here = Repository::load(call.root, true)?;
        let other = options
            .other
            .as_deref()
            .or(call.other)
            .map(|root| Repository::load(root, false))
            .transpose()?;
        Ok(Self::build(here, other.as_ref()))
    }

    fn build(here: Repository, other: Option<&Repository>) -> Self {
        let check = Check { here: &here, other };
        let mut report = (0, 0);
        let mut findings = Vec::new();
        let mut led = BTreeSet::new();
        for (source, checked) in here.sources.iter().zip(files(check)) {
            findings.extend(checked.findings);
            report.0 += checked.references;
            report.1 += checked.unchecked;
            if source.syntax == Syntax::Markdown {
                led.extend(
                    checked
                        .leads
                        .into_iter()
                        .filter(|page| *page != source.path),
                );
            }
        }
        findings.extend(rules::pages(&here, &led));
        findings.extend(rules::files(&here));
        findings.sort_by(|a, b| (&a.file, a.line, a.kind).cmp(&(&b.file, b.line, b.kind)));
        Self {
            here,
            findings,
            references: report.0,
            unchecked: report.1,
        }
    }

    /// One line on what was looked at.
    fn head(&self, started: Instant) {
        println!(
            "{} files read, {} name {} pages and sections ({:.1} s)",
            self.here.read,
            self.here.sources.len(),
            self.references,
            started.elapsed().as_secs_f64()
        );
        if self.unchecked > 0 {
            let other = self.here.config.other.as_ref();
            println!(
                "{} are in {}, whose checkout is not at hand: not checked",
                self.unchecked,
                other.map_or("another repository", |other| other.name.as_str())
            );
        }
    }

    /// How many of each kind there are among those asked for.
    fn counts(&self, stops: bool, asked: impl Fn(&&Finding) -> bool) {
        let mut counts: BTreeMap<Kind, usize> = BTreeMap::new();
        for finding in self.findings.iter().filter(asked) {
            *counts.entry(finding.kind).or_default() += 1;
        }
        for (kind, count) in counts {
            if kind.stops() == stops {
                println!("{count:>6}  {:<8} {}", kind.name(), kind.about());
            }
        }
    }
}

/// Checks every file, on as many threads as the machine has.
fn files(check: Check) -> Vec<Checked> {
    let sources = &check.here.sources;
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism()
        .map_or(4, usize::from)
        .min(16);
    let mut done: Vec<(usize, Checked)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let at = next.fetch_add(1, Ordering::Relaxed);
                        let Some(source) = sources.get(at) else {
                            return mine;
                        };
                        mine.push((at, check.file(source)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| match worker.join() {
                Ok(mine) => mine,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, checked)| checked).collect()
}

fn check(call: &Call, options: &Options) -> Outcome<()> {
    let started = Instant::now();
    let report = Report::of(call, options)?;
    report.head(started);
    let asked = |finding: &&Finding| {
        finding.file.starts_with(&options.under)
            && options.kind.is_none_or(|kind| kind == finding.kind)
    };
    if options.all || options.kind.is_some() {
        for finding in report.findings.iter().filter(asked) {
            println!("{finding}");
        }
        report.counts(true, asked);
        report.counts(false, asked);
        return Ok(());
    }
    let Some(known) = Known::read(call.root)? else {
        if options.strict {
            return Err(Fault::new(format!(
                "{KNOWN} is missing, and without it nothing would stop"
            )));
        }
        report.counts(true, asked);
        println!("advice:");
        report.counts(false, asked);
        println!(
            "This is a report: without {KNOWN} nothing stops. `{} check --all` names every place.",
            call.command
        );
        return Ok(());
    };
    let split = known.split(&report.findings);
    let new: Vec<_> = split.new.iter().filter(|finding| asked(finding)).collect();
    for finding in &new {
        println!("{finding}");
    }
    println!(
        "{} new, {} known{}",
        new.len(),
        split.known,
        match split.gone {
            0 => String::new(),
            gone => format!(
                "; {KNOWN} names {gone} that are gone, `{} known` strikes them",
                call.command
            ),
        }
    );
    match known::before(call.root, options.since.as_deref()) {
        Ok(None) => {}
        Ok(Some(earlier)) => {
            let added = known.added(&earlier);
            if let Some(first) = added.first() {
                return Err(Fault::new(format!(
                    "{KNOWN} has more in it than before: {} new, the first {}, {}. It only gets \
                     shorter: put the fault right instead",
                    added.len(),
                    first.file,
                    first.what
                )));
            }
        }
        Err(why) if options.strict => {
            return Err(Fault::new(format!(
                "nobody can say whether {KNOWN} grew ({why}): fetch origin/main, or name a commit \
                 with --since"
            )));
        }
        Err(why) => println!("{KNOWN} was not compared with an earlier one: {why}"),
    }
    if new.is_empty() {
        return Ok(());
    }
    let moved = new
        .iter()
        .any(|finding| finding.kind == Kind::Moved && finding.repair.is_some());
    Err(Fault::new(format!(
        "{} new.{} What is made up as an example says \
         `docs-check: example` on the line above it",
        new.len(),
        if moved {
            format!(" `{} fix` rewrites what moved.", call.command)
        } else {
            String::new()
        }
    )))
}

fn strike(call: &Call, options: &Options, first: bool) -> Outcome<()> {
    let report = Report::of(call, options)?;
    let known = Known::read(call.root)?;
    let list = match (&known, first) {
        (None, true) => Known::from(&report.findings),
        (None, false) => {
            return Err(Fault::new(format!(
                "{KNOWN} does not exist; `{} known --first` writes it",
                call.command
            )));
        }
        (Some(_), true) => {
            return Err(Fault::new(format!("{KNOWN} exists: it only gets shorter")));
        }
        (Some(known), false) => known.struck(&report.findings),
    };
    write(&call.root.join(KNOWN), &list.text())?;
    let before = known.map_or(0, |known| known.len());
    println!("{KNOWN}: {} faults, {before} before", list.len());
    Ok(())
}

fn write(path: &Path, text: &str) -> Outcome<()> {
    fs::write(path, text).map_err(|error| Fault::new(format!("{}: {error}", path.display())))
}

fn fix(call: &Call, options: &Options) -> Outcome<()> {
    let mut changed: BTreeMap<String, usize> = BTreeMap::new();
    // A reference that moved may only then be seen to name a part of a title.
    for _ in 0..4 {
        let mut report = Report::of(call, options)?;
        if options.passes.contains(&Pass::Lines) {
            fix::lines(&report.here, &mut report.findings);
        }
        let round = repairs(&report, options);
        for (file, rewritten) in &round {
            *changed.entry(file.clone()).or_default() += rewritten.references;
            if !options.dry_run {
                write(&call.root.join(file), &rewritten.text)?;
            }
        }
        if round.is_empty() || options.dry_run {
            left(&report, options);
            break;
        }
    }
    for (file, count) in &changed {
        println!("{count:>5}  {file}");
    }
    println!(
        "{} {} references in {} files",
        if options.dry_run {
            "would rewrite"
        } else {
            "rewrote"
        },
        changed.values().sum::<usize>(),
        changed.len()
    );
    Ok(())
}

/// The new text of every file with something to repair.
fn repairs(report: &Report, options: &Options) -> Vec<(String, fix::Rewritten)> {
    let mut by_file: BTreeMap<&str, Vec<&Repair>> = BTreeMap::new();
    for finding in &report.findings {
        if let Some(repair) = &finding.repair
            && options.passes.contains(&repair.pass)
            && finding.file.starts_with(&options.under)
            && !report.here.is_generated(&finding.file)
        {
            by_file.entry(&finding.file).or_default().push(repair);
        }
    }
    let mut out = Vec::new();
    for source in &report.here.sources {
        if let Some(repairs) = by_file.get(source.path.as_str()) {
            let rewritten = fix::rewrite(&source.text, source.syntax, repairs);
            if rewritten.text != source.text {
                out.push((source.path.clone(), rewritten));
            }
        }
    }
    out
}

/// Names what moved and has to be changed by hand, or by a generator.
fn left(report: &Report, options: &Options) {
    let mut generated = 0;
    for finding in &report.findings {
        let moved = finding.lost || matches!(finding.kind, Kind::Moved | Kind::Waiting);
        if !moved || !finding.file.starts_with(&options.under) {
            continue;
        }
        if report.here.is_generated(&finding.file) {
            generated += 1;
        } else if finding.repair.is_none() {
            println!("by hand: {finding}");
        }
    }
    if generated > 0 {
        println!("{generated} stand in generated files and change only through their generator");
    }
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line_is_read_or_refused() {
        assert_eq!(
            parse(&args("fix --exact --dry-run --under docs/a")),
            Some(Task::Fix(Options {
                passes: vec![Pass::Moved, Pass::Exact],
                dry_run: true,
                under: "docs/a".to_owned(),
                ..Options::default()
            }))
        );
        assert_eq!(
            parse(&args("check --kind link --other ../b")),
            Some(Task::Check(Options {
                passes: vec![Pass::Moved],
                kind: Some(Kind::Link),
                other: Some("../b".into()),
                ..Options::default()
            }))
        );
        assert_eq!(parse(&args("--help")), Some(Task::Help));
        assert_eq!(
            parse(&args("check --strict --since HEAD^1")),
            Some(Task::Check(Options {
                passes: vec![Pass::Moved],
                strict: true,
                since: Some("HEAD^1".to_owned()),
                ..Options::default()
            }))
        );
        for wrong in [
            "",
            "look",
            "check --exact",
            "fix --first",
            "check --kind lnk",
            "check --under",
        ] {
            assert_eq!(parse(&args(wrong)), None, "{wrong}");
        }
        let usage = usage("cargo tools docs");
        assert!(usage.starts_with("usage: cargo tools docs <task>"));
        assert!(
            usage.contains("kinds that stop: link, anchor") && usage.contains("advice: waiting")
        );
    }
}
