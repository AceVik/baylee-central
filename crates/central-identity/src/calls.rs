//! Signals of calls that wait for the devices they are for
//! (`docs/accounts/calls.md`): in memory alone, for
//! [`KEPT_SECONDS`](central_api::call::KEPT_SECONDS), never stored, logged or
//! counted. A restart loses them, and the two programs send theirs again or
//! give the call up.
use super::{Error, IdentityService, Response, Surface, Token, live::news};
use central_api::call::{CallRequest, CallResponse, KEPT_SECONDS, PER_MINUTE, Signal, WAITING};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::PoisonError,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The most signals that wait for anybody at once: a few tens of MiB at the
/// very most.
const ALL: usize = 4_096;
/// The most of one device's places that one account's signals take.
const SHARE: usize = WAITING / 2;
/// The most accounts whose signals are counted at once.
const SENDERS: usize = 4_096;
const KEPT: Duration = Duration::from_secs(KEPT_SECONDS);
const MINUTE: Duration = Duration::from_mins(1);

struct Waiting {
    until: Instant,
    from: [u8; 16],
    signal: Signal,
}

/// What waits, by device.
pub(super) struct Calls {
    waiting: BTreeMap<String, VecDeque<Waiting>>,
    held: usize,
    sent: BTreeMap<[u8; 16], (Instant, u32)>,
    /// The number of the last signal. It begins at the clock's milliseconds,
    /// so that after a restart no device has seen a higher one.
    seq: u64,
}

impl Default for Calls {
    fn default() -> Self {
        let clock = SystemTime::now().duration_since(UNIX_EPOCH);
        let clock = clock.unwrap_or_default().as_millis();
        Self {
            waiting: BTreeMap::new(),
            held: 0,
            sent: BTreeMap::new(),
            seq: u64::try_from(clock).unwrap_or_default(),
        }
    }
}

impl Calls {
    /// One more signal of `from`, which the store has allowed.
    fn charge(&mut self, from: [u8; 16], now: Instant) -> Result<(), Error> {
        let over = |begun: Instant| now.saturating_duration_since(begun) >= MINUTE;
        if !self.sent.contains_key(&from) && self.sent.len() >= SENDERS {
            self.sent.retain(|_, (begun, _)| !over(*begun));
            if self.sent.len() >= SENDERS {
                return Err(Error::Busy);
            }
        }
        let (begun, count) = self.sent.entry(from).or_insert((now, 0));
        if over(*begun) {
            (*begun, *count) = (now, 0);
        }
        if *count >= PER_MINUTE {
            return Err(Error::Busy);
        }
        *count += 1;
        Ok(())
    }

    /// Nothing that is left out is told to the sender: it would show that
    /// the device has not asked for a while, and so that nobody is there.
    fn put(&mut self, device: String, from: [u8; 16], mut signal: Signal, now: Instant) {
        if self.held >= ALL {
            self.sweep(now);
            if self.held >= ALL {
                return;
            }
        }
        self.seq += 1;
        signal.seq = self.seq;
        let queue = self.waiting.entry(device).or_default();
        let before = queue.len();
        queue.retain(|waiting| waiting.until > now);
        let theirs = queue.iter().filter(|waiting| waiting.from == from).count();
        if theirs >= SHARE {
            // Their own oldest gives way, never somebody else's.
            let oldest = queue.iter().position(|waiting| waiting.from == from);
            oldest.map(|place| queue.remove(place));
        } else if queue.len() >= WAITING {
            queue.pop_front();
        }
        queue.push_back(Waiting {
            until: now + KEPT,
            from,
            signal,
        });
        self.held = self.held + queue.len() - before;
    }

    fn take(&mut self, device: &str, after: u64, now: Instant) -> Vec<Signal> {
        let Some(queue) = self.waiting.get_mut(device) else {
            return Vec::new();
        };
        let before = queue.len();
        queue.retain(|waiting| waiting.until > now && waiting.signal.seq > after);
        self.held -= before - queue.len();
        let signals = queue.iter().map(|waiting| waiting.signal.clone()).collect();
        if queue.is_empty() {
            self.waiting.remove(device);
        }
        signals
    }

    fn sweep(&mut self, now: Instant) {
        self.waiting.retain(|_, queue| {
            queue.retain(|waiting| waiting.until > now);
            !queue.is_empty()
        });
        self.held = self.waiting.values().map(VecDeque::len).sum();
    }
}

impl IdentityService {
    fn calls(&self) -> std::sync::MutexGuard<'_, Calls> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) async fn call_request(
        &self,
        request: CallRequest,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        // The website has no calls, and a page has none yet.
        let token = bearer
            .filter(|_| surface == Surface::Native)
            .ok_or(Error::Rejected)?;
        let response = match request {
            CallRequest::Send { conv, sealed } => {
                let sent = self.store.call_signal(token, &conv, sealed).await?;
                let now = Instant::now();
                {
                    let mut calls = self.calls();
                    calls.charge(sent.from, now)?;
                    for (device, signal) in sent.signals {
                        calls.put(device, sent.from, signal, now);
                    }
                }
                self.live.raise(&sent.to, news::CALL);
                CallResponse::Sent {}
            }
            CallRequest::Take { device, after } => {
                self.store.call_device(token, &device).await?;
                CallResponse::Signals {
                    signals: self.calls().take(&device, after, Instant::now()),
                }
            }
        };
        Ok(Response::Call { response })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::{
        chat::{DeviceKey, Sealed},
        social::Person,
    };

    const ONE: [u8; 16] = [1; 16];
    const TWO: [u8; 16] = [2; 16];

    fn signal(mark: &str) -> Signal {
        let empty = String::new;
        Signal {
            seq: 0,
            sender: Person {
                tag: 1,
                display_name: mark.into(),
            },
            device: DeviceKey {
                id: empty(),
                ik: empty(),
                dk: empty(),
                dsig: empty(),
                label: empty(),
                added_at: 0,
            },
            sealed: Sealed {
                hdr: empty(),
                n: empty(),
                ct: empty(),
                epk: empty(),
                sig: empty(),
                wraps: Vec::new(),
            },
        }
    }

    fn marks(signals: &[Signal]) -> Vec<&str> {
        let names = signals.iter().map(|signal| &signal.sender.display_name);
        names.map(String::as_str).collect()
    }

    #[test]
    fn a_signal_waits_until_the_device_has_it() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        calls.put("a".into(), ONE, signal("first"), now);
        calls.put("a".into(), ONE, signal("second"), now);
        calls.put("b".into(), ONE, signal("other"), now);
        let got = calls.take("a", 0, now);
        assert_eq!(marks(&got), ["first", "second"]);
        assert!(got[0].seq < got[1].seq);
        // An answer that never arrived is asked for again.
        assert_eq!(calls.take("a", 0, now).len(), 2);
        assert_eq!(marks(&calls.take("a", got[0].seq, now)), ["second"]);
        assert!(calls.take("a", got[1].seq, now).is_empty());
        assert_eq!(calls.held, 1);
    }

    #[test]
    fn a_signal_nobody_takes_is_dropped() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        calls.put("a".into(), ONE, signal("old"), now);
        calls.put("a".into(), ONE, signal("new"), now + KEPT / 2);
        assert_eq!(marks(&calls.take("a", 0, now + KEPT)), ["new"]);
        calls.sweep(now + KEPT * 2);
        assert_eq!((calls.held, calls.waiting.len()), (0, 0));
    }

    #[test]
    fn nobody_takes_all_the_places() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        calls.put("a".into(), TWO, signal("friend"), now);
        for number in 0..100 {
            calls.put("a".into(), ONE, signal(&number.to_string()), now);
        }
        let got = calls.take("a", 0, now);
        assert_eq!(got.len(), SHARE + 1);
        assert_eq!(marks(&got)[0], "friend");
        assert_eq!(marks(&got)[SHARE], "99");
        for number in 0..2 * ALL {
            calls.put(number.to_string(), ONE, signal("many"), now);
        }
        assert_eq!(calls.held, ALL);
        calls.put("late".into(), TWO, signal("later"), now + KEPT);
        assert_eq!(calls.held, 1);
    }

    #[test]
    fn an_account_sends_only_so_many_a_minute() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        for _ in 0..PER_MINUTE {
            assert!(calls.charge(ONE, now).is_ok());
        }
        assert!(matches!(calls.charge(ONE, now), Err(Error::Busy)));
        assert!(calls.charge(TWO, now).is_ok());
        assert!(calls.charge(ONE, now + MINUTE).is_ok());
    }
}
