//! What the load asked and how it was answered: a count of each request's
//! answers and refusals, and each request's time, for the report the
//! training prints and the medians the measurement compares.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use central_api::{Error, wire::Request};
use serde_json::Value;

/// Requests without a session draw on the service's global budget of 32 a
/// second (`central-identity` `limits.rs`); the load stays below it.
const PUBLIC_SPACING: Duration = Duration::from_millis(36);

/// Waits for the next free place in the public budget.
pub fn pace() {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let wait = {
        let mut next = NEXT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = Instant::now();
        let slot = next.map_or(now, |at| at.max(now));
        *next = Some(slot + PUBLIC_SPACING);
        slot.saturating_duration_since(now)
    };
    std::thread::sleep(wait);
}

/// Whether `request` draws on the public budget although a session comes
/// with it: the ranked ladder's reads, which the service counts as public
/// whatever token they carry (`central-identity` `limits.rs`, `class`).
#[must_use]
pub fn public(request: &Request) -> bool {
    matches!(request, Request::Ranked { request } if request.is_public())
}

/// A request's name as the wire spells it, with the inner command where
/// there is one: `social/chat/send`, `ranked/board`, `login_start`.
#[must_use]
pub fn name(request: &Request) -> String {
    let Ok(Value::Object(fields)) = serde_json::to_value(request) else {
        return "unknown".into();
    };
    let mut name = fields
        .get("operation")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_owned();
    let mut inner = fields.get("request");
    while let Some(Value::Object(request)) = inner {
        let tag = ["action", "command", "kind", "operation"]
            .iter()
            .find_map(|key| request.get(*key).and_then(Value::as_str))
            .map(str::to_owned)
            .or_else(|| {
                (request.len() == 1)
                    .then(|| request.keys().next().cloned())
                    .flatten()
            });
        let Some(tag) = tag else { break };
        name.push('/');
        name.push_str(&tag);
        inner = request
            .get("request")
            .or_else(|| request.get(&tag).and_then(|v| v.get("request")));
    }
    name
}

#[derive(Default)]
struct Entry {
    answered: u64,
    refused: BTreeMap<&'static str, u64>,
    times: Vec<Duration>,
}

/// Every request's answers, refusals and times.
#[derive(Default)]
pub struct Tally {
    entries: Mutex<BTreeMap<String, Entry>>,
}

fn word(error: Error) -> &'static str {
    match error {
        Error::Busy => "busy",
        Error::Conflict => "conflict",
        Error::TermsRequired => "terms",
        Error::UpdateRequired => "update",
        Error::Unavailable => "unavailable",
        Error::Rejected => "rejected",
    }
}

impl Tally {
    /// Counts one request named `name`, begun at `started`, and its refusal if it was refused.
    pub fn timed(&self, name: &str, started: Instant, refused: Option<&Error>) {
        let took = started.elapsed();
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = entries.entry(name.to_owned()).or_default();
        match refused {
            None => {
                entry.answered += 1;
                entry.times.push(took);
            }
            Some(error) => *entry.refused.entry(word(*error)).or_default() += 1,
        }
    }

    /// Answered requests and refused ones, over all names.
    #[must_use]
    pub fn totals(&self) -> (u64, u64) {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        entries.values().fold((0, 0), |(ok, no), entry| {
            (
                ok + entry.answered,
                no + entry.refused.values().sum::<u64>(),
            )
        })
    }

    /// Refusals of `kind` (`busy`, `unavailable`, ...) over all names.
    #[must_use]
    pub fn refusals(&self, kind: &str) -> u64 {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        entries
            .values()
            .filter_map(|entry| entry.refused.get(kind))
            .sum()
    }

    /// One JSON line per name: answered, refused by kind, median and 90th
    /// percentile time in microseconds of the answered ones.
    #[must_use]
    pub fn report(&self) -> Vec<String> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        entries
            .iter_mut()
            .map(|(name, entry)| {
                entry.times.sort_unstable();
                let at = |q: usize| {
                    entry
                        .times
                        .get(entry.times.len() * q / 100)
                        .map_or(0, |t| u64::try_from(t.as_micros()).unwrap_or(u64::MAX))
                };
                serde_json::json!({
                    "request": name,
                    "answered": entry.answered,
                    "refused": entry.refused,
                    "median_us": at(50),
                    "p90_us": at(90),
                })
                .to_string()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::social::SocialRequest;

    #[test]
    fn names_carry_the_inner_command() {
        assert_eq!(name(&Request::Logout), "logout");
        let social = Request::Social {
            request: SocialRequest::Contacts,
        };
        assert_eq!(name(&social), "social/contacts");
        let ranked = Request::Ranked {
            request: central_api::ranked::Request::Status,
        };
        assert!(name(&ranked).starts_with("ranked"), "{}", name(&ranked));
    }

    #[test]
    fn the_ladder_is_public_with_a_session_too() {
        let seasons = Request::Ranked {
            request: central_api::ranked::Request::Seasons { before: None },
        };
        assert!(public(&seasons));
        let own = Request::Ranked {
            request: central_api::ranked::Request::OwnProfile { season: None },
        };
        assert!(!public(&own));
        assert!(!public(&Request::Logout));
    }

    #[test]
    fn counts_answers_and_refusals_apart() {
        let tally = Tally::default();
        tally.timed("a", Instant::now(), None);
        tally.timed("a", Instant::now(), Some(&Error::Busy));
        tally.timed("b", Instant::now(), Some(&Error::Rejected));
        assert_eq!(tally.totals(), (1, 2));
        assert_eq!(tally.refusals("busy"), 1);
        assert_eq!(tally.report().len(), 2);
    }
}
