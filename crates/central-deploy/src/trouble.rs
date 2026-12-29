//! Runs that get nowhere: a setting that is not understood, a folder that is
//! not root's, a signature that does not fit, GitHub out of reach. Each changes
//! nothing and is tried again ten minutes later, and most pass. One that stays
//! would leave Central on an old release with nobody the wiser, so a person is
//! told once. This has a file of its own: `state.json` may be what does not
//! read.

use crate::fail::{Fail, Result};
use crate::settings::Settings;
use crate::source::directory;
use crate::state::{State, replace};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// How many runs in a row, and how long where it may pass by itself. An
/// installation that was cut off and cannot be ended is told at once: Central
/// may be standing still.
const OFTEN: u32 = 3;
const LONG: u64 = 24 * 60 * 60;

/// The runs in a row that got nowhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Trouble {
    /// Since when, in seconds of the Unix clock.
    since: u64,
    times: u32,
    told: bool,
}

impl Trouble {
    /// One more; whether a person hears of it now.
    fn again(&mut self, now: u64, passing: bool, cut_off: bool) -> bool {
        if self.times == 0 {
            self.since = now;
        }
        self.times = self.times.saturating_add(1);
        let stays = (!passing && self.times >= OFTEN) || now.saturating_sub(self.since) >= LONG;
        let tell = (stays || cut_off) && !self.told;
        self.told |= tell;
        tell
    }
}

fn file(settings: &Settings) -> PathBuf {
    settings.own.join("trouble.json")
}

/// A run got through: what was in the way is over.
pub fn over() {
    if let Ok(settings) = Settings::load() {
        let _ = fs::remove_file(file(&settings));
    }
}

/// A run ended with `why` before it changed anything.
///
/// # Errors
/// When it cannot be counted or nobody can be told; the log has it all the same.
pub fn again(why: &Fail, now: u64) -> Result<()> {
    let settings = Settings::load().ok().or_else(Settings::for_a_mail);
    let settings = settings.ok_or_else(|| Fail::new("the settings name nobody to tell"))?;
    directory(&settings.own, 0o700)?;
    let read = fs::read(file(&settings)).ok();
    let mut trouble: Trouble = read
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default();
    let cut_off = State::load(&settings.own).is_ok_and(|state| state.under.is_some());
    let tell = trouble.again(now, why.passing, cut_off);
    let text = serde_json::to_vec(&trouble).unwrap_or_default();
    // Counted first: what cannot be counted would be told every ten minutes.
    replace(&file(&settings), &text, 0o600)?;
    if !tell {
        return Ok(());
    }
    crate::mail::send(
        &settings,
        "Central's updates are stuck",
        &format!(
            "{}\nWhy: {why}.\n\
             It is tried again every ten minutes; this is the only mail about it until a run gets \
             through. `central-deploy status` says more.\n",
            if cut_off {
                "An installation was cut off and cannot be ended: Central may be standing still."
            } else {
                "Nothing was changed and Central runs as before."
            }
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::Trouble;

    fn told(passing: impl Fn(u64) -> bool) -> Vec<u64> {
        let mut trouble = Trouble::default();
        (1..=400)
            .filter(|run| trouble.again(1_000_000 + run * 600, passing(*run), false))
            .collect()
    }

    #[test]
    fn a_person_is_told_once() {
        assert_eq!(told(|_| false), [3]);
        // Ten minutes apart, a day is 144 runs after the first.
        assert_eq!(told(|_| true), [145]);
        assert_eq!(told(|run| run < 10), [10]);
        // Central may be down: at once, and still once.
        let mut trouble = Trouble::default();
        assert!(trouble.again(1_000_000, true, true));
        assert!(!trouble.again(1_000_600, false, true));
    }
}
