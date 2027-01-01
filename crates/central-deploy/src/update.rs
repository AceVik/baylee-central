//! The order of an installation, and the way back.
//!
//! ```text
//! wait: no ranked match, no gateway deploy, no backup
//! rehearse on a private copy while Central serves, then check matches again
//! stop Central  →  dump  →  new programs  →  migrate  →  rights  →  start  →  healthy?
//!                                                                       │ no
//!        old programs  ←  old rights  ←  is there a way back?  ─────────┘
//! ```
//!
//! What is done to the server is behind [`Machine`], so that every place an
//! installation can break off in is tried in this file's tests. `server.rs`
//! is the real one; `cargo xtask deploy-test` drives that one in a container.

use crate::fail::{Fail, Result};
use crate::state::{Failed, Phase, State, Under, Waiting};

/// Which programs: the package's, or the ones that were there before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    New,
    Before,
}

/// The server, as an installation sees it.
pub trait Machine {
    /// Holds the gateway's deploy and the backup off while it lives.
    type Held;

    /// Only the operator's settings can select staging.
    fn staging(&self) -> bool;

    /// A line for the log.
    fn say(&mut self, line: &str);
    /// Seconds of the Unix clock.
    fn now(&self) -> u64;
    /// Remembers.
    ///
    /// # Errors
    /// When it cannot be written; nothing further is done then.
    fn save(&mut self, state: &State) -> Result<()>;
    /// Tells the operator. A mail that cannot be sent is a line in the log.
    fn mail(&mut self, subject: &str, text: &str);

    /// What the service says it is, or nothing when it stands still. A release
    /// from before `/health/release` says an empty line.
    ///
    /// # Errors
    /// When systemd does not say. That is no "stands still": a Central that may
    /// be running is not stopped on it.
    fn serves(&mut self) -> Result<Option<String>>;
    /// How many ranked matches are being played or about to be.
    fn matches(&mut self) -> Result<u64>;
    /// How many migrations the database has.
    fn history(&mut self) -> Result<u64>;
    /// The locks, or who has one.
    fn hold(&mut self) -> Result<std::result::Result<Self::Held, String>>;
    /// Asks Central to pair nobody for so many seconds, or to go on at once.
    fn pairing(&mut self, seconds: u64) -> Result<()>;

    /// Ends what a run that was killed left behind: a migration goes on in its
    /// own unit, and could still change the database under the old programs.
    fn settle(&mut self) -> Result<()>;
    /// Tries this package on a copy, including the way back when claimed.
    fn rehearse(&mut self, back: bool) -> Result<()>;
    /// Ends only the private copy, including after a cut.
    fn clear_copy(&mut self) -> Result<()>;
    /// Copies what is installed, programs, rights and website, to go back to.
    fn keep(&mut self, installed: &str) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
    fn start(&mut self) -> Result<()>;
    /// Dumps the database, which nobody writes to now. `of` is the release
    /// whose tables it has: only that one can use the dump again.
    fn dump(&mut self, of: &str) -> Result<()>;
    /// Puts the service's programs in place.
    fn place(&mut self, which: Which) -> Result<()>;
    fn migrate(&mut self) -> Result<()>;
    /// Gives the rights: the new ones on top; the old ones instead of all.
    fn rights(&mut self, which: Which) -> Result<()>;
    /// Waits until the service answers, and as this commit if one is named.
    fn healthy(&mut self, commit: Option<&str>) -> Result<()>;
    /// Records what is installed now, for other programs and the next run.
    fn record(&mut self, which: Which) -> Result<()>;
    /// Puts the website in place, restarts it and waits until it answers.
    fn website(&mut self, which: Which) -> Result<()>;
    /// Takes the package's own installer and clears away old packages.
    fn tidy(&mut self) -> Result<()>;
}

/// The package being installed, as far as the order depends on it.
#[derive(Clone, Debug)]
pub struct Next {
    pub tag: String,
    pub commit: String,
    /// The release it was tried to go back to.
    pub back_to: Option<String>,
    /// The installed commit.
    pub installed: String,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Not now; the next run asks again.
    Waits(String),
    /// Central runs the package.
    Installed,
    /// Central runs what it did before, or stands still; the mail says which.
    Failed(String),
}

/// How long a match may keep an installation waiting before Central is asked
/// to pair nobody, and before it may pair again and a person is told.
const HOLD_AFTER: u64 = 30 * 60;
const HOLD_UNTIL: u64 = 3 * 60 * 60;
/// Both begin again a day later.
const DAY: u64 = 24 * 60 * 60;
/// How long one request to pair nobody lasts: until the next run renews it.
const HOLD: u64 = 15 * 60;
/// And while Central stops: it ends by itself should this program die.
const LAST_HOLD: u64 = 5 * 60;

/// Installs `next`, or waits, or goes back.
///
/// # Errors
/// When something fails before Central is stopped: then nothing has changed.
/// After that every failure is [`Ended::Failed`].
pub fn install<M: Machine>(m: &mut M, state: &mut State, next: &Next) -> Result<Ended> {
    // A Central that stands still plays no match: whatever is in the database
    // is left over, and waiting for it would keep it down for good.
    let up = !m.staging() && m.serves()?.is_some();
    if up && let Some(why) = playing(m)? {
        return wait(m, state, next, why, true);
    }
    let held = match m.hold()? {
        Ok(held) => held,
        Err(who) => return wait(m, state, next, format!("{who} is under way"), false),
    };
    if m.staging() {
        state.refused = None;
        m.say("staging: no wait for matches, database rehearsal or dump");
    } else {
        phase(m, state, next, Phase::Rehearsing, "")?;
        let back = next.back_to.as_ref() == Some(&next.installed);
        let tried = m.rehearse(back);
        m.clear_copy()?;
        if let Err(why) = tried {
            return refused(m, state, next, &why.to_string());
        }
        state.under = None;
        state.refused = None;
        m.save(state)?;
        // A service that was down may have restarted during the copy.
        if (up || m.serves()?.is_some())
            && let Some((why, matches)) = last_look(m)?
        {
            drop(held);
            return wait(m, state, next, why, matches);
        }
    }

    // What a failed release left of the way back stays: its programs are not
    // what one would go back to. The tables are its own, though, and the
    // release before cannot use a dump of them.
    let down = state.failed.as_ref().filter(|failed| failed.down);
    let tables = down
        .map_or(&next.installed, |failed| &failed.commit)
        .clone();
    if down.is_none() {
        m.keep(&next.installed)?;
        state.before = Some(next.installed.clone());
        state.history = Some(m.history()?);
    }
    m.say(&format!("installing {} ({})", next.tag, next.commit));
    state.waiting = None;
    phase(m, state, next, Phase::Dumping, "")?;
    let dumped = m
        .stop()
        .and_then(|()| if m.staging() { Ok(()) } else { m.dump(&tables) })
        .and_then(|()| phase(m, state, next, Phase::Changing, ""));
    if let Err(why) = dumped {
        return Ok(as_it_was(m, state, next, &why.to_string()));
    }
    let ended = change(m, state, next);
    drop(held);
    ended
}

/// Ends an installation that was cut off, before anything else is looked at.
/// After a reboot Central may be up again and matches may be played: it is
/// stopped only where it has to be, and not while one is.
///
/// # Errors
/// When what was left behind cannot be ended, or the state cannot be written;
/// the next run tries again.
pub fn resume<M: Machine>(m: &mut M, state: &mut State, next: &Next) -> Result<Ended> {
    let Some(under) = state.under.clone() else {
        return Err(Fail::new("nothing was cut off"));
    };
    if under.phase == Phase::Rehearsing {
        m.clear_copy()?;
        return refused(m, state, next, "the rehearsal was cut off");
    }
    let held = match m.hold()? {
        Ok(held) => held,
        Err(who) => return Ok(Ended::Waits(format!("{who} is under way"))),
    };
    m.say(&format!(
        "the installation of {} was cut off; ending it",
        under.tag
    ));
    m.settle()?;
    let stops = matches!(under.phase, Phase::Changing | Phase::Back);
    let serves = if stops { m.serves()? } else { None };
    // It starts only on its own tables and rights, so it is all there.
    let through = under.phase == Phase::Changing && serves.as_ref() == Some(&next.commit);
    if serves.is_some()
        && !m.staging()
        && !through
        && let Some((why, matches)) = last_look(m)?
    {
        drop(held);
        return wait(m, state, next, why, matches);
    }
    let ended = match under.phase {
        Phase::Rehearsing => unreachable!("ended before touching the live database"),
        Phase::Dumping => {
            let why = "it was cut off before anything changed";
            Ok(as_it_was(m, state, next, why))
        }
        Phase::Changing if through => runs(m, state, next),
        Phase::Changing => change(m, state, next),
        Phase::Back => Ok(back(m, state, next, Phase::Back, &under.why)),
        Phase::Website => website(m, state, next),
    };
    drop(held);
    ended
}

/// Do not start, stop, change pairing or overwrite an earlier recovery point.
fn refused<M: Machine>(m: &mut M, state: &mut State, next: &Next, why: &str) -> Result<Ended> {
    state.under = None;
    state.waiting = None;
    state.refused = Some(Failed {
        tag: next.tag.clone(),
        commit: next.commit.clone(),
        why: why.into(),
        down: false,
        again: false,
    });
    m.save(state)?;
    m.mail(
        &format!("Central {} failed its rehearsal", next.tag),
        &format!("Nothing changed on the live service or database. {why}.\nThis release waits for a newer one or central-deploy retry.\n"),
    );
    Ok(Ended::Failed(why.into()))
}

/// The last look before a Central that serves is stopped, and whether matches
/// are what is in the way. Nobody is paired from here on, so the answer holds
/// until the stop; without the pause a match could begin after it was counted.
fn last_look<M: Machine>(m: &mut M) -> Result<Option<(String, bool)>> {
    if let Err(why) = m.pairing(LAST_HOLD) {
        let why = format!("Central could not be asked to pair nobody ({why})");
        return Ok(Some((why, false)));
    }
    Ok(playing(m)?.map(|why| (why, true)))
}

/// The matches being played, as a reason to wait.
fn playing<M: Machine>(m: &mut M) -> Result<Option<String>> {
    Ok(match m.matches()? {
        0 => None,
        1 => Some("a ranked match is being played".into()),
        more => Some(format!("{more} ranked matches are being played")),
    })
}

/// Remembers how far it is.
fn phase<M: Machine>(
    m: &mut M,
    state: &mut State,
    next: &Next,
    phase: Phase,
    why: &str,
) -> Result<()> {
    state.under = Some(Under {
        tag: next.tag.clone(),
        commit: next.commit.clone(),
        phase,
        why: why.into(),
    });
    m.save(state)
}

/// Where nothing hangs on it: the next run asks again, and a pause ends by itself.
fn ask_pairing<M: Machine>(m: &mut M, seconds: u64) {
    if let Err(why) = m.pairing(seconds) {
        m.say(&format!("the pairing's pause: {why}"));
    }
}

/// Not now. When only matches are in the way for long, Central is asked to pair
/// nobody for a while; when that does not help either, a person is told once a
/// day and people are paired again.
fn wait<M: Machine>(
    m: &mut M,
    state: &mut State,
    next: &Next,
    why: String,
    matches: bool,
) -> Result<Ended> {
    let now = m.now();
    state.waiting = state.waiting.take().filter(|waiting| waiting.goes_on(now));
    let waiting = state.waiting.get_or_insert_with(|| Waiting {
        since: now,
        last: now,
        why: String::new(),
        told: 0,
    });
    waiting.last = now;
    waiting.why.clone_from(&why);
    let waited = now.saturating_sub(waiting.since);
    let days = (waited + DAY - HOLD_UNTIL) / DAY;
    let tell = days > waiting.told;
    waiting.told = days;
    let today = waited % DAY;
    if matches && (HOLD_AFTER..HOLD_UNTIL).contains(&today) {
        ask_pairing(m, HOLD);
    } else {
        ask_pairing(m, 0);
    }
    m.say(&format!("{} waits: {why}", next.tag));
    if tell {
        m.mail(
            &format!("Central's update to {} is still waiting", next.tag),
            &format!(
                "The update has been waiting for {} hours: {why}.\n\
                 It goes on waiting and is installed as soon as it can be. Central runs as before.\n",
                waited / 3600
            ),
        );
    }
    m.save(state)?;
    Ok(Ended::Waits(why))
}

/// From the new programs to a Central that answers. Every step may be done
/// twice, since a run that was cut off here starts here again.
fn change<M: Machine>(m: &mut M, state: &mut State, next: &Next) -> Result<Ended> {
    let done = m
        .stop()
        .and_then(|()| m.place(Which::New))
        .and_then(|()| m.migrate())
        .and_then(|()| m.rights(Which::New))
        .and_then(|()| m.start())
        .and_then(|()| m.healthy(Some(&next.commit)));
    match done {
        Ok(()) => runs(m, state, next),
        Err(why) => Ok(back(m, state, next, Phase::Changing, &why.to_string())),
    }
}

/// The new Central answers: it is the installed one, and its website follows.
fn runs<M: Machine>(m: &mut M, state: &mut State, next: &Next) -> Result<Ended> {
    if let Err(why) = m.record(Which::New) {
        return Ok(back(m, state, next, Phase::Changing, &why.to_string()));
    }
    ask_pairing(m, 0);
    state.failed = None;
    // Not known is not "as before": the next run asks the database again.
    state.history = m.history().ok();
    phase(m, state, next, Phase::Website, "")?;
    website(m, state, next)
}

/// The website, once Central is through. One that does not answer is put back
/// alone: the new Central serves the old website as well.
fn website<M: Machine>(m: &mut M, state: &mut State, next: &Next) -> Result<Ended> {
    let failed = m.website(Which::New).err().map(|why| {
        let again = match m.website(Which::Before) {
            Ok(()) => "The website before is back and answers.".to_owned(),
            Err(still) => format!("The website before does not answer either: {still}."),
        };
        format!("the website of {}: {why}. {again}", next.tag)
    });
    if let Err(why) = m.tidy() {
        if m.staging() {
            return Err(why);
        }
        m.say(&format!("clearing up: {why}"));
    }
    state.under = None;
    m.save(state)?;
    let Some(why) = failed else {
        m.say(&format!("{} is installed", next.tag));
        return Ok(Ended::Installed);
    };
    m.mail(
        &format!("Central {} runs, its website does not", next.tag),
        &format!("Central itself is updated and answers.\nBut {why}\n"),
    );
    Ok(Ended::Failed(why))
}

/// Nothing was changed yet, so Central goes on as it is, and one that serves is
/// not stopped once more for it.
fn as_it_was<M: Machine>(m: &mut M, state: &mut State, next: &Next, why: &str) -> Ended {
    let serves =
        matches!(m.serves(), Ok(Some(_))) || m.start().and_then(|()| m.healthy(None)).is_ok();
    if !serves {
        return back(m, state, next, Phase::Dumping, why);
    }
    m.say(&format!("{} failed: {why}", next.tag));
    as_before(m, state, next, why)
}

/// Back to what ran before, unless a migration made that impossible. Nothing
/// here gives up early: Central is down until the last line, and a state that
/// cannot be written (a full disk) is no reason to leave it so.
fn back<M: Machine>(m: &mut M, state: &mut State, next: &Next, from: Phase, why: &str) -> Ended {
    m.say(&format!("{} failed: {why}", next.tag));
    // Told from the database, not from the step that failed: a migration can
    // commit and its program still end badly. A database that does not say
    // counts as migrated, except where nothing could have been.
    let migrated = from != Phase::Dumping && m.history().ok() != state.history;
    let tried = next.back_to.is_some() && next.back_to == state.before;
    if migrated && !tried {
        let why =
            format!("{why}; the database is migrated and the release before was not tried on it");
        return stand_still(m, state, next, &why);
    }
    if let Err(unsaved) = phase(m, state, next, Phase::Back, why) {
        m.say(&unsaved.to_string());
    }
    let returned = m
        .stop()
        .and_then(|()| m.place(Which::Before))
        .and_then(|()| m.rights(Which::Before))
        .and_then(|()| m.record(Which::Before))
        .and_then(|()| m.start())
        .and_then(|()| m.healthy(None));
    if let Err(also) = returned {
        let why = format!("{why}; and the release before does not start either: {also}");
        return stand_still(m, state, next, &why);
    }
    as_before(m, state, next, why)
}

/// The release before runs, and a person hears why the new one does not.
fn as_before<M: Machine>(m: &mut M, state: &mut State, next: &Next, why: &str) -> Ended {
    ask_pairing(m, 0);
    failed(m, state, next, why, false);
    m.mail(
        &format!("Central {} was not installed", next.tag),
        &format!(
            "Central runs the release before again.\n\
             Why: {why}.\n\
             This release is not tried again by itself. A newer one is, and `central-deploy retry` tries this one.\n"
        ),
    );
    Ended::Failed(why.into())
}

/// No way on and none back: Central stops and a person decides.
fn stand_still<M: Machine>(m: &mut M, state: &mut State, next: &Next, why: &str) -> Ended {
    // The record goes back in any case: a release that was through before the
    // power went is not the installed one while it does not start.
    for done in [m.stop(), m.record(Which::Before)] {
        if let Err(why) = done {
            m.say(&why.to_string());
        }
    }
    failed(m, state, next, why, true);
    m.mail(
        "Central stands still",
        &format!(
            "The update to {} failed and there is no way back by itself. Central is stopped.\n\
             Why: {why}.\n\
             Either publish a corrected release, which is installed by itself, or go back to the dump \
             taken just before: `central-deploy status` names it, `central-deploy restore <dump>` does it \
             (docs/operations.md, \"When Central stands still\").\n",
            next.tag
        ),
    );
    Ended::Failed(why.into())
}

/// Remembers a release that did not make it.
fn failed<M: Machine>(m: &mut M, state: &mut State, next: &Next, why: &str, down: bool) {
    state.under = None;
    state.failed = Some(Failed {
        tag: next.tag.clone(),
        commit: next.commit.clone(),
        why: why.into(),
        down,
        again: false,
    });
    if let Err(unsaved) = m.save(state) {
        m.say(&unsaved.to_string());
    }
}

#[cfg(test)]
mod tests;
