//! Jobs and budgets (`docs/assistant.md` §5): who may start a job now, the
//! thread that runs it, and what a poll finds.
//!
//! Everything is in memory under one lock, held for bookkeeping only: the
//! provider is called on the job's own thread with the lock released. A job
//! keeps the configuration it began under, so a save changes only the jobs
//! after it.

use crate::model::{Call, Model, Transport};
use crate::prompt::Prompt;
use crate::provider::{self, Failure, Limits};
use crate::work::{Found, Work};
use central_api::admin::ai::draft::Reply;
use central_api::assistant::settings::{ProviderKey, Settings, Usage, said_secs};
use central_api::assistant::{
    self as api, Ask, Cause, Declined, Language, Offer, Task, Tier, TierOffer,
};
use central_identity::{AssistantConfiguration, AssistantDesk, AssistantDraftAsk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The tasks this desk answers. A deck is read out of pasted text only:
/// Central fetches no page (Baylee's `docs/legal.md`, 2 December 2026), so
/// [`Task::DeckLink`] is never offered.
const TASKS: [Task; 8] = [
    Task::Search,
    Task::Table,
    Task::Deck,
    Task::Room,
    Task::TableLoops,
    Task::GameLog,
    Task::BugReview,
    Task::RoomSteps,
];
/// The tasks that read the card catalogue, offered while there is one.
const CATALOG_TASKS: [Task; 2] = [Task::LogExplanation, Task::ZoneHelp];
/// Jobs held, running and finished, for everyone.
const JOBS_HELD: usize = 256;
/// How long a finished job waits for its poll.
const KEPT: Duration = Duration::from_secs(120);
/// How long nothing is offered after the provider refused or failed.
const REST: Duration = Duration::from_secs(60);
/// How long past its tier's time a running job is given up on: the call's
/// own limit ends it first, this only ends a job whose thread is stuck.
const GRACE: Duration = Duration::from_secs(5);

/// Where the desk reads the time: the job's age, and the UTC day the
/// budgets count.
pub(crate) trait Clock: Send + Sync + 'static {
    fn now(&self) -> Instant;
    /// Days since 1 January 1970, UTC.
    fn day(&self) -> u64;
}

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn day(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() / 86_400)
    }
}

/// A configuration the desk offers: switched on, with the key where one is
/// set (a server that wants none, such as LM Studio, is asked without).
struct Configured {
    settings: Settings,
    key: Option<ProviderKey>,
}

enum Stage {
    Running,
    Done(Found),
    Failed(Cause),
}

struct Job {
    account: [u8; 16],
    /// Drafts for an administrator, not a player's ask.
    drafts: bool,
    started: Instant,
    within: Duration,
    stage: Stage,
    finished: Option<Instant>,
}

#[derive(Default)]
struct State {
    revision: Option<i64>,
    configured: Option<Arc<Configured>>,
    jobs: HashMap<[u8; 16], Job>,
    /// The UTC day the counts are of.
    day: u64,
    spent: HashMap<[u8; 16], u16>,
    spent_all: u32,
    /// Calls out, cancelled ones included, until they return.
    out: u8,
    resting_until: Option<Instant>,
}

impl State {
    /// A new UTC day starts every count again.
    fn roll(&mut self, day: u64) {
        if day != self.day {
            self.day = day;
            self.spent.clear();
            self.spent_all = 0;
        }
    }

    /// Forgets finished jobs no one polled, and gives up on running ones
    /// past their time.
    fn prune(&mut self, now: Instant) {
        self.jobs.retain(|_, job| match job.finished {
            Some(at) => now.saturating_duration_since(at) < KEPT,
            None => true,
        });
        for job in self.jobs.values_mut() {
            if matches!(job.stage, Stage::Running)
                && now.saturating_duration_since(job.started) > job.within + GRACE
            {
                job.stage = Stage::Failed(Cause::Timeout);
                job.finished = Some(now);
            }
        }
    }

    /// The configuration players are offered now: none without one, while
    /// the provider rests, when today's requests are spent for everyone, or
    /// when no tier is offered.
    fn offered(&self, now: Instant) -> Option<Arc<Configured>> {
        let configured = self.configured.as_ref()?;
        let settings = &configured.settings;
        let resting = self.resting_until.is_some_and(|until| now < until);
        let tier = settings.tiers.iter().any(|tier| tier.offered);
        (!resting && tier && settings.daily_per_account > 0 && self.spent_all < settings.daily_all)
            .then(|| Arc::clone(configured))
    }

    /// Requests `account` has left today under `settings`.
    fn left(&self, account: &[u8; 16], settings: &Settings) -> u16 {
        settings
            .daily_per_account
            .saturating_sub(self.spent.get(account).copied().unwrap_or(0))
    }

    fn running(&self, account: &[u8; 16]) -> bool {
        self.jobs
            .values()
            .any(|job| job.account == *account && matches!(job.stage, Stage::Running))
    }

    /// Counts a job that starts.
    fn charge(&mut self, account: [u8; 16]) {
        *self.spent.entry(account).or_default() += 1;
        self.spent_all += 1;
        self.out += 1;
    }

    /// Gives back what [`Self::charge`] counted, for a job Central failed
    /// before the provider was called.
    fn refund(&mut self, account: &[u8; 16]) {
        if let Some(spent) = self.spent.get_mut(account) {
            *spent = spent.saturating_sub(1);
        }
        self.spent_all = self.spent_all.saturating_sub(1);
        self.out = self.out.saturating_sub(1);
    }
}

struct Shared<M> {
    catalog: Option<Arc<dyn crate::Catalog>>,
    model: M,
    clock: Box<dyn Clock>,
    /// Where a job's line goes: Central's log, or a test's list.
    log: Box<dyn Fn(&str) + Send + Sync>,
    state: Mutex<State>,
}

/// The desk: jobs and budgets in memory, calls to the provider through `M`.
pub struct Desk<M> {
    shared: Arc<Shared<M>>,
}

/// A job's id: 16 bytes from the operating system's generator.
fn id() -> Option<[u8; 16]> {
    let mut id = [0_u8; 16];
    getrandom::fill(&mut id).ok()?;
    Some(id)
}

const fn cause_word(cause: Cause) -> &'static str {
    match cause {
        Cause::Timeout => "timeout",
        Cause::Unreadable => "unreadable",
        Cause::Unavailable => "unavailable",
        Cause::NoDeck => "no_deck",
        _ => "other",
    }
}

/// A job's line in the log: its task, tier, outcome, duration and the
/// provider's token counts, and nothing a player or the model wrote
/// (`docs/assistant.md` §6).
fn line(task: &str, tier: Tier, outcome: &str, took: Duration, tokens: (u64, u64)) -> String {
    format!(
        "assistant job task={task} tier={} outcome={outcome} ms={} tokens_in={} tokens_out={}",
        tier.word(),
        took.as_millis(),
        tokens.0,
        tokens.1,
    )
}

impl<M: Model> Desk<M> {
    /// Activate structured explanations with a server-owned printing index.
    #[must_use]
    pub fn with_catalog(model: M, catalog: Arc<dyn crate::Catalog>) -> Self {
        let mut desk = Self::new(model);
        if let Some(shared) = Arc::get_mut(&mut desk.shared) {
            shared.catalog = Some(catalog);
        }
        desk
    }

    /// A desk that calls the provider through `model`, on the system's
    /// clock, logging to Central's log.
    #[must_use]
    pub fn new(model: M) -> Self {
        Self::with(
            model,
            Box::new(SystemClock),
            Box::new(|line| eprintln!("central: {line}")),
        )
    }

    fn with(model: M, clock: Box<dyn Clock>, log: Box<dyn Fn(&str) + Send + Sync>) -> Self {
        Self {
            shared: Arc::new(Shared {
                catalog: None,
                model,
                clock,
                log,
                state: Mutex::new(State::default()),
            }),
        }
    }
}

impl<M> Shared<M> {
    fn lock(&self) -> MutexGuard<'_, State> {
        // The state is counts and a map, each whole after every change: a
        // panic elsewhere leaves nothing half-written to refuse.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state as of now: the day's counts and the jobs pruned.
    fn current(&self) -> (MutexGuard<'_, State>, Instant) {
        let now = self.clock.now();
        let day = self.clock.day();
        let mut state = self.lock();
        state.roll(day);
        state.prune(now);
        (state, now)
    }
}

impl<M: Model> Shared<M> {
    /// The job's thread: one call, its answer read and checked, the
    /// outcome kept for the poll and one line logged.
    fn run(
        &self,
        job: [u8; 16],
        configured: &Arc<Configured>,
        tier: Tier,
        work: &Work,
        prompt: &Prompt,
    ) {
        let started = self.clock.now();
        let settings = &configured.settings;
        let task = work.task();
        let within = Duration::from_secs(Limits::of(settings, tier, task).within_secs.into());
        let url = provider::url(settings);
        let body = provider::body(settings, tier, task, prompt);
        let dialect = provider::dialect(settings);
        let call = Call {
            url: &url,
            dialect,
            key: configured.key.as_ref(),
            body: &body,
            within,
        };
        let outcome = match self.model.call(&call) {
            Err(Transport::Timeout) => Err(Failure::of(Cause::Timeout, false)),
            Err(Transport::Failed) => Err(Failure::of(Cause::Unavailable, true)),
            Ok(reply) => provider::read(dialect, reply.status, &reply.body).and_then(|content| {
                let tokens = (content.tokens_in, content.tokens_out);
                work.read(&content.text, self.catalog.as_deref())
                    .map(|found| (found, tokens))
                    .ok_or_else(|| Failure {
                        cause: work.why(&content.text),
                        trip: false,
                        tokens,
                    })
            }),
        };
        let now = self.clock.now();
        let (came, tokens) = match &outcome {
            Ok((_, tokens)) => ("done", *tokens),
            Err(failure) => (cause_word(failure.cause), failure.tokens),
        };
        let mut state = self.lock();
        state.out = state.out.saturating_sub(1);
        // A provider that refused or failed rests, unless a save has
        // replaced the configuration it was called under.
        if outcome.as_ref().is_err_and(|failure| failure.trip)
            && state
                .configured
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, configured))
        {
            state.resting_until = Some(now + REST);
        }
        let kept = match state.jobs.get_mut(&job) {
            Some(entry) if matches!(entry.stage, Stage::Running) => {
                entry.stage = match outcome {
                    Ok((found, _)) => Stage::Done(found),
                    Err(failure) => Stage::Failed(failure.cause),
                };
                entry.finished = Some(now);
                true
            }
            _ => false,
        };
        drop(state);
        let mut line = line(
            work.word(),
            tier,
            came,
            now.saturating_duration_since(started),
            tokens,
        );
        if !kept {
            line.push_str(" dropped");
        }
        (self.log)(&line);
    }
}

/// What a poll finds of one kind of job.
enum Polled {
    Gone,
    Pending(u16),
    Done(Found, u16),
    Failed(Cause),
}

impl<M: Model> Desk<M> {
    /// Starts `work` for `account` within its budgets: the job's id and the
    /// longest it takes. Without a `tier` it takes the most careful one
    /// offered.
    fn start(
        &self,
        account: [u8; 16],
        tier: Option<Tier>,
        work: Work,
    ) -> Result<([u8; 16], u16), Declined> {
        // Drawn before the lock; failing here costs the account nothing.
        let job = id().ok_or(Declined::Busy)?;
        let prompt = work
            .prompt(self.shared.catalog.as_deref())
            .ok_or(Declined::NotOffered)?;
        let (mut state, now) = self.shared.current();
        let configured = state.offered(now).ok_or(Declined::NotOffered)?;
        let settings = &configured.settings;
        let tier = tier
            .or_else(|| {
                let offered = |tier: &Tier| settings.tier(*tier).offered;
                Tier::ALL.into_iter().rev().find(offered)
            })
            .filter(|tier| settings.tier(*tier).offered)
            .ok_or(Declined::NotOffered)?;
        if state.running(&account) {
            return Err(Declined::Running);
        }
        if state.left(&account, settings) == 0 {
            return Err(Declined::Exhausted);
        }
        // Today's requests spent for everyone is no offer at all (above).
        if state.out >= settings.running
            || state.jobs.len() >= JOBS_HELD
            || state.jobs.contains_key(&job)
        {
            return Err(Declined::Busy);
        }
        let within_secs = Limits::of(settings, tier, work.task()).within_secs;
        state.charge(account);
        state.jobs.insert(
            job,
            Job {
                account,
                drafts: matches!(work, Work::Drafts(_)),
                started: now,
                within: Duration::from_secs(within_secs.into()),
                stage: Stage::Running,
                finished: None,
            },
        );
        drop(state);
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("assistant-job".into())
            .spawn(move || shared.run(job, &configured, tier, &work, &prompt));
        if spawned.is_err() {
            let mut state = self.shared.lock();
            state.jobs.remove(&job);
            state.refund(&account);
            return Err(Declined::Busy);
        }
        Ok((job, said_secs(within_secs)))
    }

    /// The cards of an ask for help with a zone that the catalogue does not
    /// have, by their place in it. None while the task is not offered, so that
    /// an ask hears that first.
    fn unlisted(&self, ask: &Ask) -> Vec<u8> {
        let Ask::ZoneHelp(ask) = ask else {
            return Vec::new();
        };
        let (state, now) = self.shared.current();
        let offered = state.offered(now).is_some();
        drop(state);
        self.shared
            .catalog
            .as_deref()
            .filter(|catalog| offered && catalog.ready())
            .map_or_else(Vec::new, |catalog| crate::zone::unlisted(ask, catalog))
    }

    /// How `account`'s `job` stands, of drafts or of a player's asks; a
    /// finished one is handed out once.
    fn take(&self, account: [u8; 16], job: [u8; 16], drafts: bool) -> Polled {
        let (mut state, now) = self.shared.current();
        let Some(entry) = state
            .jobs
            .get(&job)
            .filter(|entry| entry.account == account && entry.drafts == drafts)
        else {
            return Polled::Gone;
        };
        if matches!(entry.stage, Stage::Running) {
            let secs = now.saturating_duration_since(entry.started).as_secs();
            return Polled::Pending(u16::try_from(secs).unwrap_or(u16::MAX));
        }
        match state.jobs.remove(&job).map(|entry| entry.stage) {
            Some(Stage::Done(found)) => {
                let left = state
                    .configured
                    .as_ref()
                    .map_or(0, |configured| state.left(&account, &configured.settings));
                Polled::Done(found, left)
            }
            Some(Stage::Failed(cause)) => Polled::Failed(cause),
            Some(Stage::Running) | None => Polled::Gone,
        }
    }
}

impl<M: Model> AssistantDesk for Desk<M> {
    fn offer(&self, account: [u8; 16]) -> Offer {
        let (state, now) = self.shared.current();
        let Some(configured) = state.offered(now) else {
            return Offer::none();
        };
        let settings = &configured.settings;
        let tiers = Tier::ALL
            .into_iter()
            .filter(|tier| settings.tier(*tier).offered)
            .map(|tier| TierOffer {
                tier,
                // a tier set longer than clients take is said as the longest
                // they do; its jobs still have all of their time
                within_secs: said_secs(settings.tier(tier).within_secs),
            })
            .collect();
        Offer {
            tasks: TASKS
                .iter()
                .copied()
                .chain(
                    self.shared
                        .catalog
                        .as_ref()
                        .filter(|c| c.ready())
                        .map_or(&[][..], |_| &CATALOG_TASKS)
                        .iter()
                        .copied(),
                )
                .collect(),
            tiers,
            provider: settings.provider.clone(),
            left: state.left(&account, settings),
            daily: settings.daily_per_account,
        }
    }

    fn ask(&self, account: [u8; 16], tier: Tier, language: Language, ask: Ask) -> api::Response {
        if !TASKS.contains(&ask.task()) && !CATALOG_TASKS.contains(&ask.task()) {
            return api::Response::Declined {
                reason: Declined::NotOffered,
            };
        }
        let cards = self.unlisted(&ask);
        if !cards.is_empty() {
            return api::Response::Unlisted { cards };
        }
        match self.start(account, Some(tier), Work::Player(ask, language)) {
            Ok((job, within_secs)) => api::Response::Asked { job, within_secs },
            Err(reason) => api::Response::Declined { reason },
        }
    }

    fn poll(&self, account: [u8; 16], job: [u8; 16]) -> api::Response {
        match self.take(account, job, false) {
            Polled::Pending(secs) => api::Response::Pending { secs },
            Polled::Done(Found::Answer(answer), left) => api::Response::Done { answer, left },
            Polled::Failed(cause) => api::Response::Failed { cause },
            // a player's job never holds drafts
            Polled::Done(Found::Drafts(_), _) | Polled::Gone => api::Response::Gone,
        }
    }

    fn draft(&self, account: [u8; 16], ask: AssistantDraftAsk) -> Reply {
        match self.start(account, None, Work::Drafts(Box::new(ask))) {
            Ok((job, within_secs)) => Reply::Asked { job, within_secs },
            Err(reason) => Reply::Declined { reason },
        }
    }

    fn poll_drafts(&self, account: [u8; 16], job: [u8; 16]) -> Reply {
        match self.take(account, job, true) {
            Polled::Pending(secs) => Reply::Pending { secs },
            Polled::Done(Found::Drafts(drafts), left) => Reply::Done { drafts, left },
            Polled::Failed(cause) => Reply::Failed { cause },
            // a job of drafts never holds a player's answer
            Polled::Done(Found::Answer(_), _) | Polled::Gone => Reply::Gone,
        }
    }

    fn cancel(&self, account: [u8; 16], job: [u8; 16]) -> api::Response {
        let (mut state, _) = self.shared.current();
        if state
            .jobs
            .get(&job)
            .is_some_and(|entry| entry.account == account)
        {
            state.jobs.remove(&job);
            api::Response::Cancelled
        } else {
            api::Response::Gone
        }
    }

    fn revision(&self) -> Option<i64> {
        self.shared.lock().revision
    }

    fn configure(&self, configuration: AssistantConfiguration) {
        let AssistantConfiguration {
            revision,
            settings,
            key,
        } = configuration;
        let mut state = self.shared.lock();
        if state.revision.is_some_and(|held| held >= revision) {
            return;
        }
        state.revision = Some(revision);
        state.configured = (settings.enabled && settings.check().is_ok())
            .then(|| Arc::new(Configured { settings, key }));
        // A save is the administrator's answer to a provider that refused:
        // offer again at once.
        state.resting_until = None;
    }

    fn usage(&self) -> Option<Usage> {
        let (state, now) = self.shared.current();
        Some(Usage {
            offered: state.offered(now).is_some(),
            resting: state.resting_until.is_some_and(|until| now < until),
            today: state.spent_all,
            // one entry an account that asked today; more than `u32::MAX`
            // of them do not fit a day
            accounts: u32::try_from(state.spent.len()).unwrap_or(u32::MAX),
            running: state.out,
        })
    }
}

#[cfg(test)]
mod tests;
