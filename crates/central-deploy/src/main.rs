//! Installs Central on its server from the signed package of a release, and
//! nothing else does (`docs/operations.md` §"Updates from signed packages").
//!
//! systemd's timer runs `central-deploy run` as root every ten minutes. It
//! looks for a release with a package that holds what is installed, checks the
//! signature before anything of the package is read, waits until no ranked
//! match is played and neither a gateway deploy nor a backup is under way,
//! dumps the database, installs, and goes back when the new Central does not
//! answer. The gateway's deploy asks `central-deploy hook` whether Central has
//! the revision the gateway links; it never installs anything itself.
#![forbid(unsafe_code)]

mod alert;
mod bootstrap;
mod command;
mod database;
mod fail;
mod front;
mod http;
mod linked;
mod mail;
mod rehearsal;
mod server;
mod settings;
mod source;
mod state;
mod trouble;
mod update;

use crate::fail::{During as _, Fail, Result};
use crate::server::{Server, dumps, forget, now};
use crate::settings::{Auto, Settings, roots_alone};
use crate::source::{Source, directory};
use crate::state::State;
use crate::update::{Ended, Machine as _, Next, install, resume};
use central_package::manifest::{glibc, lacks};
use central_package::{Keys, Manifest, Signed, Step};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: central-deploy run | alert <test|backup|mailer> | status | install <tag> | install --from <folder> \
| list <tag> | list --from <folder> | retry | restore <dump> | check-cpu | check [github] | front | hook <file> <phase> <baylee commit>";

/// The unit the timer and the hook start.
const UNIT: &str = "baylee-central-update.service";
/// GitHub answers an address without a key 60 times an hour, and the website
/// asks it as well: the hook, which is called every minute, asks this often.
const ASKS: u64 = 5 * 60;

/// Not now, or somebody else's turn (`EX_TEMPFAIL`).
const LATER: u8 = 75;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["run"] => run_by_itself(),
        ["alert", "test"] => alert::operator(
            "Central alert test",
            "This is a test of the operator's alerts.",
        ),
        ["alert", "backup"] => alert::operator(
            "Baylee backup failed",
            "Check journalctl -u baylee-backup.service on the server.",
        ),
        ["alert", "mailer"] => alert::operator(
            "Baylee mailer failed",
            "Check journalctl -u baylee-mailer.service on the server.",
        ),
        [
            "try-copy",
            package,
            bin,
            grants,
            network,
            roles,
            ref more @ ..,
        ] => rehearsal::worker(
            Path::new(package),
            Path::new(bin),
            Path::new(grants),
            network,
            roles,
            more,
        )
        .map(|()| ExitCode::SUCCESS)
        .inspect_err(|why| println!("central-deploy: rehearsal failed: {why}")),
        ["install", "--from", folder] => by_hand(&Source::Folder(folder.into())),
        ["install", tag] => by_hand(&Source::Tag(tag.into())),
        ["list", "--from", folder] => list(&Source::Folder(folder.into())),
        ["list", tag] => list(&Source::Tag(tag.into())),
        ["status"] => status(),
        ["retry"] => retry(),
        ["restore", dump] => restore(dump),
        ["check-cpu"] => check_cpu().map(|()| {
            say("this machine runs code built for x86-64-v3");
            ExitCode::SUCCESS
        }),
        ["check"] => check(false),
        ["check", "github"] => check(true),
        ["front"] => front::ask().map(|()| {
            say("what stands before the website passes on what /authorize needs");
            ExitCode::SUCCESS
        }),
        ["hook", _, "prepare", commit] => hook(commit),
        // Nothing of Central's happens while the gateway is switched.
        ["hook", _, "before-switch" | "after-switch", _] => Ok(ExitCode::SUCCESS),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    done.unwrap_or_else(|why| {
        eprintln!("central-deploy: {why}");
        if why.passing {
            ExitCode::from(LATER)
        } else {
            ExitCode::FAILURE
        }
    })
}

fn say(line: &str) {
    println!("central-deploy: {line}");
}

/// The settings, and this program's own turn: two runs never overlap. `None`
/// when another one is under way.
fn begin() -> Result<Option<(Settings, State, fs::File)>> {
    let settings = Settings::load()?;
    ours(&settings)?;
    directory(&settings.own, 0o700)?;
    let turn = fs::File::create(settings.own.join("lock")).during("this program's lock")?;
    if turn.try_lock().is_err() {
        return Ok(None);
    }
    let state = State::load(&settings.own)?;
    if settings.deployment == central_api::Deployment::Live {
        refuse_quick(&settings.own.join("installed.json"))?;
        if state.under.is_some() {
            refuse_quick(&settings.before().join(source::MANIFEST))?;
        }
    }
    Ok(Some((settings, state, turn)))
}

/// Kept programs can also be installed by recovery, without a new download.
fn refuse_quick(path: &Path) -> Result<()> {
    if path.try_exists().during("the saved manifest")? {
        let bytes = fs::read(path).during("the saved manifest")?;
        let manifest: Manifest = serde_json::from_slice(&bytes).during("the saved manifest")?;
        if manifest.quick() {
            return Err(Fail::new(
                "a live server refuses a quick build, including during recovery",
            ));
        }
    }
    Ok(())
}

/// Everything here runs as root, so nobody else may put a program or a link into
/// a folder it takes from or writes to.
fn ours(settings: &Settings) -> Result<()> {
    settings
        .folders()
        .iter()
        .try_for_each(|folder| roots_alone(folder))
}

/// The installed commit, or nothing on a server without Central.
fn installed(settings: &Settings) -> Result<Option<String>> {
    match fs::read_to_string(settings.deployed()) {
        Ok(commit) if central_package::is_commit(commit.trim()) => Ok(Some(commit.trim().into())),
        Ok(_) => Err(Fail::new("the installed commit is recorded wrongly")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if settings.bin().join("central-service").exists() {
                let deployed = settings.deployed().display().to_string();
                return Err(Fail::new(format!(
                    "Central is installed and {deployed} does not name its commit"
                )));
            }
            Ok(None)
        }
        Err(error) => Err(error).during("the installed commit"),
    }
}

/// The timer's run. One that gets nowhere is counted, and a person is told when
/// it stays so.
fn run_by_itself() -> Result<ExitCode> {
    let done = look();
    match &done {
        Ok(_) => trouble::over(),
        Err(why) => {
            if let Err(also) = trouble::again(why, now()) {
                say(&format!("nobody was told: {also}"));
            }
        }
    }
    done
}

/// Ends what was cut off, else looks for a release.
fn look() -> Result<ExitCode> {
    let Some((settings, mut state, _turn)) = begin()? else {
        say("another run is under way");
        return Ok(ExitCode::SUCCESS);
    };
    if state.under.is_some() {
        return end_cut_off(&settings, &mut state);
    }
    // With the updates off too. While Central stands still, the dump may be the
    // way back.
    if !state.failed.as_ref().is_some_and(|failed| failed.down) {
        forget(&settings)?;
    }
    match &settings.auto {
        Auto::On => {}
        Auto::Off => {
            say("updates are switched off (AUTO_UPDATE=off)");
            return Ok(ExitCode::SUCCESS);
        }
        Auto::Unclear(said) => {
            return Err(Fail::new(format!(
                "AUTO_UPDATE is {said:?}, neither on nor off; nothing is installed"
            )));
        }
    }
    let Some(installed) = installed(&settings)? else {
        say("Central is not installed here; the first installation is by hand");
        return Ok(ExitCode::SUCCESS);
    };
    if settings.mail.is_none() {
        return Err(Fail::new(mail::NOBODY));
    }
    state.asked = now();
    state.save(&settings.own)?;
    let tag = match source::newest(&settings) {
        Ok(Some(tag)) => tag,
        Ok(None) => {
            say("no release has a package");
            return Ok(ExitCode::SUCCESS);
        }
        // It is asked again in ten minutes, and nothing here is broken.
        Err(why) => return Err(Fail::passing(format!("GitHub was not reached: {why}"))),
    };
    if Server::installed(&settings).is_some_and(|m| m.tag == tag && m.commit == installed) {
        say(&format!("{tag} is installed and the newest"));
        return Ok(ExitCode::SUCCESS);
    }
    look_at(&settings, &mut state, &tag, &installed).map_err(|why| {
        let said = format!("{tag}: {why}");
        if why.passing {
            Fail::passing(said)
        } else {
            Fail::new(said)
        }
    })
}

/// Looks at the newest release and installs it if it may be.
fn look_at(settings: &Settings, state: &mut State, tag: &str, installed: &str) -> Result<ExitCode> {
    let source = Source::Tag(tag.to_owned());
    let signed = source::open(settings, &source)?;
    match signed.manifest.step_from(installed) {
        Step::Newer => {}
        Step::Same => {
            say(&format!("{tag} is installed and the newest"));
            return Ok(ExitCode::SUCCESS);
        }
        Step::NotAfter => {
            say(&format!(
                "the newest release {tag} does not hold what is installed ({installed}); nothing to do"
            ));
            return Ok(ExitCode::SUCCESS);
        }
    }
    let commit = &signed.manifest.commit;
    if let Some(failed) = state
        .refused
        .iter()
        .chain(&state.failed)
        .find(|f| f.commit == *commit)
        && !failed.again
    {
        say(&format!(
            "{tag} failed before ({}); waiting for a newer release or `central-deploy retry`",
            failed.why
        ));
        return Ok(ExitCode::SUCCESS);
    }
    mail::ready(settings)?;
    go(settings, state, &source, &signed, installed)
}

/// `install`: this package now, whatever the switch says and whether it failed
/// before. A staging push can move between branches.
fn by_hand(source: &Source) -> Result<ExitCode> {
    let Some((settings, mut state, _turn)) = begin()? else {
        return Err(Fail::new("another run is under way"));
    };
    if state.under.is_some() {
        return end_cut_off(&settings, &mut state);
    }
    let installed = installed(&settings)?;
    let signed = source::open(&settings, source)?;
    if let Some(installed) = &installed {
        match signed.manifest.step_from(installed) {
            _ if settings.deployment == central_api::Deployment::Staging
                && signed.manifest.quick() => {}
            Step::Newer => {}
            // Once, a server moves from a Central compiled on it to the
            // package of the very same commit.
            Step::Same if Server::installed(&settings).is_none_or(|m| m.quick()) => {}
            Step::Same => {
                say("it is installed");
                return Ok(ExitCode::SUCCESS);
            }
            Step::NotAfter => {
                return Err(Fail::new(format!(
                    "{} does not hold the installed {installed}: Central never goes back to an older release",
                    signed.manifest.tag
                )));
            }
        }
    }
    let installed = installed.unwrap_or_default();
    go(&settings, &mut state, source, &signed, &installed)
}

/// Unpacks a package that may be installed, asks what can be asked, and
/// installs it.
fn go(
    settings: &Settings,
    state: &mut State,
    source: &Source,
    signed: &Signed,
    installed: &str,
) -> Result<ExitCode> {
    let manifest = &signed.manifest;
    manifest
        .runs_on(&this_glibc()?, &cpu_flags()?)
        .during("the package does not run here")?;
    if settings.deployment == central_api::Deployment::Staging && manifest.quick() {
        database::Database(settings).compatible(&manifest.migrations)?;
    }
    let first = installed.is_empty()
        && manifest.quick()
        && !settings
            .bin()
            .join(central_package::manifest::INSTALLER)
            .try_exists()
            .during("the installer")?;
    let setup = first.then(|| bootstrap::check(settings)).transpose()?;
    let package = source::unpack(settings, source, signed)?;
    let mut server = Server { settings, package };
    server.check(matches!(source, Source::Tag(_)))?;
    let mut apply = || install(&mut server, state, &next(manifest, installed));
    let ended = if let Some(files) = setup {
        bootstrap::install(&files, apply)?
    } else {
        apply()?
    };
    Ok(told(&ended))
}

/// Ends an installation that a power cut or a reboot cut off.
fn end_cut_off(settings: &Settings, state: &mut State) -> Result<ExitCode> {
    let under = state.under.as_ref().during("nothing was cut off")?;
    if under.phase == state::Phase::Rehearsing {
        let next = Next {
            tag: under.tag.clone(),
            commit: under.commit.clone(),
            back_to: None,
            installed: String::new(),
        };
        let mut server = Server {
            settings,
            package: PathBuf::new(),
        };
        return resume(&mut server, state, &next).map(|end| told(&end));
    }
    let package = settings.packages().join(&under.commit);
    let manifest = source::retained(settings, &package, &under.tag, &under.commit)?;
    let mut server = Server { settings, package };
    let ended = resume(&mut server, state, &next(&manifest, ""))?;
    Ok(told(&ended))
}

fn next(manifest: &Manifest, installed: &str) -> Next {
    Next {
        tag: manifest.tag.clone(),
        commit: manifest.commit.clone(),
        back_to: manifest.back_to.clone(),
        installed: installed.to_owned(),
    }
}

fn told(ended: &Ended) -> ExitCode {
    match ended {
        Ended::Installed => ExitCode::SUCCESS,
        Ended::Waits(_) => ExitCode::from(LATER),
        Ended::Failed(_) => ExitCode::FAILURE,
    }
}

/// `list`: what a package holds, after its signature passed.
fn list(source: &Source) -> Result<ExitCode> {
    let signed = source::open(&Settings::load()?, source)?;
    let manifest = signed.manifest;
    println!("{} {}", manifest.tag, manifest.commit);
    let back = manifest.back_to.as_deref().unwrap_or("no way back");
    println!("back to: {back}\nmigrations: {}", manifest.migrations.len());
    for file in &manifest.files {
        let run = if file.run { 'x' } else { '-' };
        println!("{run} {:>10} {} {}", file.size, file.sha256, file.path);
    }
    Ok(ExitCode::SUCCESS)
}

fn status() -> Result<ExitCode> {
    let settings = Settings::load()?;
    let state = State::load(&settings.own)?;
    match installed(&settings)? {
        Some(commit) => {
            let tag = Server::installed(&settings).map_or("compiled here".into(), |m| m.tag);
            println!("installed: {commit} ({tag})");
        }
        None => println!("installed: nothing"),
    }
    let running = http::get(
        settings.listen,
        server::bare(settings.deployment.central()),
        "/health/release",
    )
    .ok()
    .filter(|s| central_package::is_commit(s.trim()));
    println!(
        "running: {}",
        running.as_deref().map_or("no answer", str::trim)
    );
    println!(
        "updates: {}",
        match &settings.auto {
            Auto::On => "on".to_owned(),
            Auto::Off => "off".to_owned(),
            Auto::Unclear(said) => format!("off, AUTO_UPDATE is {said:?}"),
        }
    );
    if let Some(under) = &state.under {
        println!("under way: {} ({:?})", under.tag, under.phase);
    }
    if settings.mail.is_none() {
        println!("mail: nobody; {}", mail::NOBODY);
    }
    if let Some(waiting) = state
        .waiting
        .as_ref()
        .filter(|waiting| waiting.goes_on(now()))
    {
        let minutes = now().saturating_sub(waiting.since) / 60;
        println!("waiting for {minutes} min: {}", waiting.why);
    }
    if let Some(failed) = &state.failed {
        let then = if failed.down {
            ", Central stands still"
        } else {
            ""
        };
        println!("failed: {}{then}: {}", failed.tag, failed.why);
    }
    if let Some(refused) = &state.refused {
        println!("rehearsal failed: {}: {}", refused.tag, refused.why);
    }
    for (dump, _) in dumps(&settings)? {
        let fits = if is_of(&dump, state.before.as_deref()) {
            ", for `restore`"
        } else {
            ""
        };
        println!("dump: {}{fits}", dump.display());
    }
    Ok(ExitCode::SUCCESS)
}

/// Whether a dump has the tables of the release that is kept to go back to: it
/// is named after the one whose tables it has.
fn is_of(dump: &Path, kept: Option<&str>) -> bool {
    let name = dump.file_name().map(|name| name.to_string_lossy());
    name.zip(kept.filter(|kept| !kept.is_empty()))
        .is_some_and(|(name, kept)| name.starts_with(&format!("{kept}-")))
}

/// `retry`: a release that failed may be tried again.
fn retry() -> Result<ExitCode> {
    let Some((settings, mut state, _turn)) = begin()? else {
        return Err(Fail::new("another run is under way"));
    };
    let Some(failed) = state.refused.as_mut().or(state.failed.as_mut()) else {
        say("no release failed");
        return Ok(ExitCode::SUCCESS);
    };
    failed.again = true;
    say(&format!("{} is tried again with the next run", failed.tag));
    state.save(&settings.own)?;
    Ok(ExitCode::SUCCESS)
}

/// `restore`: the database of a dump and the release that ran on it.
fn restore(dump: &str) -> Result<ExitCode> {
    let Some((settings, mut state, _turn)) = begin()? else {
        return Err(Fail::new("another run is under way"));
    };
    if matches!(
        state.under.as_ref().map(|u| u.phase),
        Some(state::Phase::Rehearsing)
    ) {
        return end_cut_off(&settings, &mut state);
    }
    if settings.deployment == central_api::Deployment::Live {
        refuse_quick(&settings.before().join(source::MANIFEST))?;
    }
    let dump = PathBuf::from(dump);
    let known = dumps(&settings)?.into_iter().any(|(path, _)| path == dump);
    let before = state.before.clone().filter(|before| !before.is_empty());
    let before = before.during("no release is kept")?;
    if !known || !is_of(&dump, Some(&before)) {
        return Err(Fail::new(format!(
            "not a dump of the release that is kept ({before}); `central-deploy status` names them"
        )));
    }
    let mut server = Server {
        settings: &settings,
        package: PathBuf::new(),
    };
    let _held = match server.hold()? {
        Ok(held) => held,
        Err(who) => return Err(Fail::new(format!("{who} is under way"))),
    };
    let restored = server.restore(&dump);
    if restored.is_ok() {
        state.under = None;
        state.history = server.history().ok();
        if let Some(failed) = &mut state.failed {
            failed.down = false;
        }
        state.save(&settings.own)?;
        say(&format!("Central is back at {before} with the dump's data"));
    }
    restored.map(|()| ExitCode::SUCCESS)
}

/// The gateway's deploy asks whether Central has the revision the gateway
/// links. If not, the update is started and the deploy asks again later.
fn hook(baylee: &str) -> Result<ExitCode> {
    let settings = Settings::load()?;
    let linked = linked::linked(&settings, baylee)?;
    let installed = installed(&settings)?;
    let holds = Server::installed(&settings).is_some_and(|m| m.holds(&linked));
    if holds || installed.as_ref() == Some(&linked) {
        say(&format!("the installed Central has {linked}"));
        return Ok(ExitCode::SUCCESS);
    }
    say(&format!("the installed Central does not have {linked} yet"));
    let state = State::load(&settings.own)?;
    if let Some(waiting) = state
        .waiting
        .as_ref()
        .filter(|waiting| waiting.goes_on(now()))
    {
        say(&format!("its update waits: {}", waiting.why));
    }
    if let Some(failed) = state.refused.as_ref().or(state.failed.as_ref()) {
        say(&format!(
            "the update to {} failed: {}",
            failed.tag, failed.why
        ));
    }
    if settings.auto != Auto::On {
        say("updates are switched off: `central-deploy install <tag>`");
    } else if settings.mail.is_none() {
        say(&format!("{}: `central-deploy install <tag>`", mail::NOBODY));
    } else if now().saturating_sub(state.asked) >= ASKS {
        // In a unit of its own: this program is ended with the hook.
        let start = ["start", "--no-block", UNIT];
        let minute = Duration::from_mins(1);
        if let Err(why) = command::run("systemctl", &start, command::Input::Nothing, minute) {
            say(&format!(
                "the update was not started, the timer does it: {why}"
            ));
        }
    }
    Ok(ExitCode::from(LATER))
}

/// `check`: everything a run asks before it looks at a release. The installer of
/// a new release is asked this by the one before it, while that one could still
/// do something about a no.
fn check(github: bool) -> Result<ExitCode> {
    check_cpu()?;
    this_glibc()?;
    let settings = Settings::load()?;
    ours(&settings)?;
    State::load(&settings.own)?;
    installed(&settings)?;
    roots_alone(&settings.keys)?;
    let keys = fs::read_to_string(&settings.keys).during("the trusted keys")?;
    Keys::parse(&keys).during("the trusted keys")?;
    database::Database(&settings).ready()?;
    if github {
        source::newest(&settings).during("GitHub was not reached")?;
    }
    if let Some(told) = front::check(&settings)? {
        eprintln!("central-deploy: {told}");
    }
    say("this installer runs here");
    Ok(ExitCode::SUCCESS)
}

fn check_cpu() -> Result<()> {
    match lacks(&cpu_flags()?) {
        None => Ok(()),
        Some(flag) => Err(Fail::new(format!("this processor lacks {flag}"))),
    }
}

/// The first processor's flags.
fn cpu_flags() -> Result<String> {
    let about = fs::read_to_string("/proc/cpuinfo").during("/proc/cpuinfo")?;
    about
        .lines()
        .find_map(|line| line.strip_prefix("flags")?.split_once(':'))
        .map(|(_, flags)| flags.to_owned())
        .during("/proc/cpuinfo names no flags")
}

/// This machine's C library.
fn this_glibc() -> Result<String> {
    let args = ["GNU_LIBC_VERSION"];
    let said = command::run(
        "getconf",
        &args,
        command::Input::Nothing,
        Duration::from_mins(1),
    )?;
    glibc(&said).during("getconf names no glibc")?;
    Ok(said)
}
