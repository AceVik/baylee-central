use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEW: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// A power cut.
struct Cut;

/// A server that is as strict as the real one: a service starts only on the
/// rights of its own release, and the old one only on a database it knows.
struct Fake {
    now: u64,
    running: Option<Which>,
    placed: Which,
    rights: Which,
    website: Which,
    history: u64,
    deployed: &'static str,
    /// How many migrations the package brings, and whether the old release
    /// runs on them.
    brings: u64,
    old_runs_on_new: bool,
    matches: Vec<u64>,
    busy: Option<&'static str>,
    paused: u64,
    kept: bool,
    dumps: u64,
    steps: u64,
    /// The step that fails, for good or once, and the one the power goes at.
    breaks: Option<&'static str>,
    /// What fails only once the power has gone.
    later: Option<&'static str>,
    cut: Vec<u64>,
    saved: State,
    mails: Vec<String>,
    log: Vec<String>,
}

impl Fake {
    fn new() -> Self {
        Self {
            now: 1_000_000,
            running: Some(Which::Before),
            placed: Which::Before,
            rights: Which::Before,
            website: Which::Before,
            history: 79,
            deployed: OLD,
            brings: 2,
            old_runs_on_new: true,
            matches: vec![],
            busy: None,
            paused: 0,
            kept: false,
            dumps: 0,
            steps: 0,
            breaks: None,
            later: None,
            cut: vec![],
            saved: State::default(),
            mails: vec![],
            log: vec![],
        }
    }

    fn boot(&mut self) {
        let known = self.placed == Which::New || self.history == 79 || self.old_runs_on_new;
        self.running = (self.rights == self.placed && known).then_some(self.placed);
    }

    /// Every step that changes something comes by here.
    fn step(&mut self, name: &'static str) -> Result<()> {
        self.steps += 1;
        if self.cut.contains(&self.steps) {
            resume_unwind(Box::new(Cut));
        }
        self.log.push(name.into());
        if self.breaks == Some(name) {
            return Err(Fail::new(format!("{name} broke")));
        }
        Ok(())
    }
}

impl Machine for Fake {
    type Held = ();

    fn say(&mut self, _: &str) {}

    fn now(&self) -> u64 {
        self.now
    }

    fn save(&mut self, state: &State) -> Result<()> {
        self.step("save")?;
        self.saved = state.clone();
        Ok(())
    }

    fn mail(&mut self, subject: &str, _: &str) {
        self.mails.push(subject.into());
    }

    fn up(&mut self) -> bool {
        self.running.is_some()
    }

    fn matches(&mut self) -> Result<u64> {
        Ok(self.matches.pop().unwrap_or(0))
    }

    fn history(&mut self) -> Result<u64> {
        if self.breaks == Some("history") {
            return Err(Fail::new("the database does not answer"));
        }
        Ok(self.history)
    }

    fn hold(&mut self) -> Result<std::result::Result<(), String>> {
        Ok(self.busy.map_or(Ok(()), |who| Err(who.into())))
    }

    fn pairing(&mut self, seconds: u64) -> Result<()> {
        if self.breaks == Some("pairing") {
            return Err(Fail::new("the lock is somebody else's"));
        }
        self.paused = seconds;
        Ok(())
    }

    fn keep(&mut self, installed: &str) -> Result<()> {
        assert_eq!(installed, OLD);
        self.step("keep")?;
        assert_eq!(self.placed, Which::Before, "kept the wrong programs");
        self.kept = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        self.step("stop")?;
        self.running = None;
        Ok(())
    }

    fn start(&mut self) -> Result<()> {
        self.step("start")?;
        self.boot();
        Ok(())
    }

    fn dump(&mut self) -> Result<()> {
        assert_eq!(self.running, None, "dumped a database in use");
        self.step("dump")?;
        self.dumps += 1;
        Ok(())
    }

    fn place(&mut self, which: Which) -> Result<()> {
        assert_eq!(self.running, None, "changed a running program");
        self.step(match which {
            Which::New => "place new",
            Which::Before => "place before",
        })?;
        assert!(self.kept, "nothing to go back to");
        self.placed = which;
        Ok(())
    }

    fn migrate(&mut self) -> Result<()> {
        assert_eq!(self.running, None, "migrated a database in use");
        assert!(self.dumps > 0, "migrated without a dump");
        self.step("migrate")?;
        self.history = 79 + self.brings;
        self.step("migrated")
    }

    fn rights(&mut self, which: Which) -> Result<()> {
        self.step(match which {
            Which::New => "rights new",
            Which::Before => "rights before",
        })?;
        self.rights = which;
        Ok(())
    }

    fn healthy(&mut self, commit: Option<&str>) -> Result<()> {
        self.step(match commit {
            Some(_) => "healthy new",
            None => "healthy before",
        })?;
        assert!(commit.is_none_or(|commit| commit == NEW));
        self.running.map(|_| ()).ok_or(Fail::new("it is not up"))
    }

    fn record(&mut self, which: Which) -> Result<()> {
        self.step(match which {
            Which::New => "record new",
            Which::Before => "record before",
        })?;
        self.deployed = match which {
            Which::New => NEW,
            Which::Before => OLD,
        };
        Ok(())
    }

    fn website(&mut self, which: Which) -> Result<()> {
        self.website = which;
        self.step(match which {
            Which::New => "website new",
            Which::Before => "website before",
        })
    }

    fn tidy(&mut self) -> Result<()> {
        self.step("tidy")
    }
}

fn next(back_to: Option<&str>) -> Next {
    Next {
        tag: "v1".into(),
        commit: NEW.into(),
        back_to: back_to.map(str::to_owned),
        installed: OLD.into(),
    }
}

/// Runs one installation; after a power cut the next run ends it, and that one
/// may be cut off as well.
fn run(m: &mut Fake, next: &Next) -> Result<Ended> {
    loop {
        let mut state = m.saved.clone();
        let ended = catch_unwind(AssertUnwindSafe(|| {
            if state.under.is_some() {
                resume(m, &mut state, next)
            } else {
                install(m, &mut state, next)
            }
        }));
        match ended {
            Ok(ended) => return ended,
            Err(cut) => assert!(cut.is::<Cut>(), "a check of the server failed"),
        }
        m.breaks = m.later.take().or(m.breaks);
        // The boot starts whatever is in place, which may refuse. A release
        // that is through is not installed a second time.
        m.boot();
        if m.saved.under.is_none() && m.deployed == NEW {
            return Ok(Ended::Installed);
        }
    }
}

/// What has to be true however an installation went.
fn whole(m: &Fake, ended: &Result<Ended>, case: &str) {
    assert_eq!(m.saved.under, None, "{case}: left under way");
    match ended {
        Ok(Ended::Installed) => {
            assert_eq!(m.running, Some(Which::New), "{case}");
            assert_eq!(m.deployed, NEW, "{case}");
            assert_eq!(m.website, Which::New, "{case}");
            assert_eq!(m.saved.failed, None, "{case}");
            assert_eq!(m.saved.history, Some(m.history), "{case}");
            assert!(m.mails.is_empty(), "{case}");
        }
        Ok(Ended::Failed(_)) => {
            assert_eq!(m.mails.len(), 1, "{case}: {:?}", m.mails);
            if m.deployed == NEW {
                assert_eq!(m.running, Some(Which::New), "{case}");
                assert_eq!(m.website, Which::Before, "{case}");
            } else {
                let failed = m.saved.failed.as_ref().unwrap();
                assert_eq!(failed.commit, NEW, "{case}");
                let running = (!failed.down).then_some(Which::Before);
                assert_eq!(m.running, running, "{case}");
                assert_eq!(m.website, Which::Before, "{case}");
            }
        }
        Ok(Ended::Waits(_)) | Err(_) => {
            assert_eq!(m.running, Some(Which::Before), "{case}");
            assert_eq!(m.placed, Which::Before, "{case}");
            assert_eq!(m.history, 79, "{case}");
        }
    }
}

#[test]
fn a_release_goes_in_in_this_order() {
    let mut m = Fake::new();
    let ended = run(&mut m, &next(None));
    whole(&m, &ended, "plain");
    assert_eq!(ended, Ok(Ended::Installed));
    assert_eq!(
        m.log,
        [
            "keep",
            "save",
            "stop",
            "dump",
            "save",
            "stop",
            "place new",
            "migrate",
            "migrated",
            "rights new",
            "start",
            "healthy new",
            "record new",
            "save",
            "website new",
            "tidy",
            "save"
        ]
    );
    assert_eq!(m.paused, 0);
    assert_eq!(m.saved.history, Some(81));
}

#[test]
fn every_step_may_fail_and_central_ends_whole() {
    for (step, runs) in [
        ("keep", true),
        ("dump", true),
        ("place new", true),
        ("migrate", true),
        ("migrated", true),
        ("rights new", true),
        ("healthy new", true),
        ("record new", true),
        ("website new", true),
        ("tidy", true),
        // and what is needed for the way back itself
        ("start", false),
        ("history", false),
    ] {
        for back_to in [Some(OLD), None, Some(NEW)] {
            for brings in [0, 2] {
                let case = format!("{step}, back to {back_to:?}, {brings} migrations");
                let mut m = Fake::new();
                m.breaks = Some(step);
                m.brings = brings;
                let ended = run(&mut m, &next(back_to));
                whole(&m, &ended, &case);
                let down = m.saved.failed.as_ref().is_some_and(|failed| failed.down);
                let migrated = m.history != 79;
                let tried = back_to == Some(OLD);
                let gone_back = matches!(ended, Ok(Ended::Failed(_))) && m.deployed == OLD;
                if gone_back && runs {
                    assert_eq!(down, migrated && !tried, "{case}");
                }
            }
        }
    }
}

#[test]
fn the_power_may_go_at_every_step_and_central_ends_whole() {
    for back_to in [Some(OLD), None] {
        for (breaks, later) in [
            (None, None),
            (Some("healthy new"), None),
            (Some("website new"), None),
            (None, Some("place new")),
            (None, Some("healthy new")),
        ] {
            for (at, again) in (1..40).flat_map(|at| (0..20).map(move |again| (at, again))) {
                let case = format!(
                    "cut at {at} and {again} later, {breaks:?} breaks, then {later:?}, back to {back_to:?}"
                );
                let mut m = Fake::new();
                m.breaks = breaks;
                m.later = later;
                m.cut = vec![at, at + again];
                let ended = run(&mut m, &next(back_to));
                whole(&m, &ended, &case);
                assert!(!matches!(ended, Ok(Ended::Waits(_)) | Err(_)), "{case}");
            }
        }
    }
}

#[test]
fn a_release_the_old_one_was_not_tried_with_stops_and_the_next_one_goes_in() {
    let mut m = Fake::new();
    m.old_runs_on_new = false;
    m.breaks = Some("healthy new");
    let ended = run(&mut m, &next(None));
    whole(&m, &ended, "down");
    assert_eq!(m.running, None);
    assert_eq!(m.mails, ["Central stands still"]);

    // Matches left in the database do not keep the corrected release out, and
    // the way back is still the release that ran, not the one that failed.
    m.breaks = None;
    m.matches = vec![3, 3, 3];
    m.kept = true;
    m.log.clear();
    let mut state = m.saved.clone();
    assert_eq!(
        install(&mut m, &mut state, &next(None)),
        Ok(Ended::Installed)
    );
    assert!(!m.log.contains(&"keep".to_owned()));
    assert_eq!(m.saved.before.as_deref(), Some(OLD));
    assert_eq!(m.saved.failed, None);
}

#[test]
fn a_way_back_that_does_not_start_is_said() {
    let mut m = Fake::new();
    // tried and yet not true
    m.old_runs_on_new = false;
    m.breaks = Some("healthy new");
    let ended = run(&mut m, &next(Some(OLD)));
    whole(&m, &ended, "back fails");
    assert_eq!(m.running, None);
    assert!(m.saved.failed.unwrap().down);
}

#[test]
fn a_full_disk_leaves_central_running() {
    let mut m = Fake::new();
    let mut state = State::default();
    m.breaks = Some("save");
    // The first save is before the stop: nothing happens at all.
    assert!(install(&mut m, &mut state, &next(None)).is_err());
    assert_eq!(m.running, Some(Which::Before));
    // Full from the dump on: back, though nothing can be written down.
    let mut state = State {
        history: Some(79),
        before: Some(OLD.into()),
        ..State::default()
    };
    m.kept = true;
    m.running = None;
    let ended = back(&mut m, &mut state, &next(None), Phase::Dumping, "full");
    assert_eq!(ended, Ended::Failed("full".into()));
    assert_eq!(m.running, Some(Which::Before));
}

#[test]
fn it_waits_for_matches_deploys_and_backups() {
    let mut m = Fake::new();
    m.matches = vec![2];
    let ended = run(&mut m, &next(None));
    whole(&m, &ended, "matches");
    assert_eq!(
        ended,
        Ok(Ended::Waits("2 ranked matches are being played".into()))
    );
    // one that begins between the first look and the locks
    let mut m = Fake::new();
    m.matches = vec![1, 0];
    let ended = run(&mut m, &next(None));
    whole(&m, &ended, "a match in between");
    assert_eq!(
        ended,
        Ok(Ended::Waits("a ranked match is being played".into()))
    );
    assert_eq!(m.paused, 0, "people are paired again at once");

    let mut m = Fake::new();
    m.busy = Some("a gateway deploy");
    let ended = run(&mut m, &next(None));
    whole(&m, &ended, "busy");
    assert_eq!(
        ended,
        Ok(Ended::Waits("a gateway deploy is under way".into()))
    );
}

/// A match that begins after the count would be cut off.
#[test]
fn a_central_that_cannot_be_asked_to_pair_nobody_is_not_stopped() {
    let mut m = Fake::new();
    m.breaks = Some("pairing");
    let mut state = State::default();
    let ended = install(&mut m, &mut state, &next(None)).unwrap();
    assert!(matches!(ended, Ended::Waits(_)), "{ended:?}");
    assert_eq!((m.running, m.dumps), (Some(Which::Before), 0));
    assert!(state.waiting.is_some() && m.saved.waiting.is_some());
    m.breaks = None;
    let ended = install(&mut m, &mut state, &next(None)).unwrap();
    assert!(matches!(ended, Ended::Installed), "{ended:?}");
}

#[test]
fn a_day_without_a_gap_pauses_the_pairing_once_and_tells_a_person_once() {
    let mut m = Fake::new();
    let mut paused = vec![];
    for run_at in 0..=(2 * DAY / 600) {
        m.now = 1_000_000 + run_at * 600;
        m.matches = vec![1];
        let mut state = m.saved.clone();
        let ended = install(&mut m, &mut state, &next(None)).unwrap();
        assert!(matches!(ended, Ended::Waits(_)));
        if m.paused > 0 {
            paused.push(run_at * 600);
        }
    }
    assert_eq!(m.mails.len(), 2);
    assert_eq!(paused.first(), Some(&HOLD_AFTER));
    let first_day = paused.iter().filter(|at| **at < DAY).count() as u64;
    assert_eq!(first_day, (HOLD_UNTIL - HOLD_AFTER) / 600);
    // A gap ends the wait and forgets it.
    m.matches = vec![];
    let mut state = m.saved.clone();
    assert_eq!(
        install(&mut m, &mut state, &next(None)),
        Ok(Ended::Installed)
    );
    assert_eq!(m.saved.waiting, None);
}
