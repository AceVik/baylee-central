//! Signals of calls that wait for the devices they are for
//! (`docs/accounts/calls.md`): in memory alone, for
//! [`KEPT_SECONDS`](central_api::call::KEPT_SECONDS), never stored, logged or
//! counted. A restart loses them, and the two programs send theirs again or
//! give the call up.
mod outbox;
mod relay;

use super::{Error, IdentityService, Response, Surface, Token, live::news};
use central_api::call::{
    CallRequest, CallResponse, KEPT_SECONDS, PER_MINUTE, Signal, WAITING, call_id, relay::Place,
};
pub use outbox::{LATE as CALL_LATE, Outbox, Outgoing, WAITING as CALL_WAITING};
pub use relay::{
    Asked as CallAsked, CallRelay, CallRelaySetting, KEPT as CALL_KEPT, RATE as CALL_RATE,
    ROOMS as CALL_ROOMS, Turn, Way,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, PoisonError},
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
/// How often the store is asked about a place at the relay, if friendships
/// or sessions end while it answers.
const ASKED: usize = 3;
const MINUTE: Duration = Duration::from_mins(1);

struct Waiting {
    until: Instant,
    from: [u8; 16],
    to: [u8; 16],
    signal: Signal,
}

/// What waits, by device.
pub(super) struct Calls {
    waiting: BTreeMap<String, VecDeque<Waiting>>,
    held: usize,
    sent: BTreeMap<[u8; 16], (Instant, u32)>,
    /// Sessions that sent too much, and until when the store is not even
    /// asked about what else they send.
    spent: BTreeMap<[u8; 32], Instant>,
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
            spent: BTreeMap::new(),
            seq: u64::try_from(clock).unwrap_or_default(),
        }
    }
}

impl Calls {
    /// Whether `session` may send at all now. Only sessions that the store
    /// knows are ever refused here.
    fn may_send(&self, session: &[u8; 32], now: Instant) -> Result<(), Error> {
        if self.spent.get(session).is_some_and(|until| *until > now) {
            return Err(Error::Busy);
        }
        Ok(())
    }

    /// One more signal of `from`, or one more place at the relay, which the
    /// store has allowed.
    fn charge(&mut self, session: [u8; 32], from: [u8; 16], now: Instant) -> Result<(), Error> {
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
            let until = *begun + MINUTE;
            self.spent.retain(|_, until| *until > now);
            if self.spent.len() < SENDERS {
                self.spent.insert(session, until);
            }
            return Err(Error::Busy);
        }
        *count += 1;
        Ok(())
    }

    /// Nothing that is left out is told to the sender: it would show that
    /// the device has not asked for a while, and so that nobody is there.
    fn put(&mut self, device: String, [from, to]: [[u8; 16]; 2], mut signal: Signal, now: Instant) {
        if self.held >= ALL {
            self.sweep(now);
            if self.held >= ALL {
                self.make_room();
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
            to,
            signal,
        });
        self.held = self.held + queue.len() - before;
    }

    /// Whoever has the most waiting loses their oldest, so that no account
    /// takes the places of all others.
    fn make_room(&mut self) {
        let mut shares = BTreeMap::<[u8; 16], usize>::new();
        for waiting in self.waiting.values().flatten() {
            *shares.entry(waiting.from).or_default() += 1;
        }
        let Some((most, _)) = shares.into_iter().max_by_key(|(_, count)| *count) else {
            return;
        };
        let theirs = self.waiting.iter().filter_map(|(device, queue)| {
            let place = queue.iter().position(|waiting| waiting.from == most)?;
            Some((queue[place].signal.seq, device.clone(), place))
        });
        let Some((_, device, place)) = theirs.min() else {
            return;
        };
        if let Some(queue) = self.waiting.get_mut(&device) {
            queue.remove(place);
            if queue.is_empty() {
                self.waiting.remove(&device);
            }
            self.held -= 1;
        }
    }

    /// Drops what two accounts sent each other.
    fn part(&mut self, one: [u8; 16], other: [u8; 16]) {
        self.waiting.retain(|_, queue| {
            queue.retain(|waiting| {
                let pair = [waiting.from, waiting.to];
                pair != [one, other] && pair != [other, one]
            });
            !queue.is_empty()
        });
        self.held = self.waiting.values().map(VecDeque::len).sum();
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

    /// Two accounts are friends no more: what waits between them is dropped.
    pub(super) fn part_calls(&self, one: [u8; 16], other: [u8; 16]) {
        self.calls().part(one, other);
        self.live.relay().part(one, other);
    }

    /// Turns on the relay for calls whose two ends do not reach each other.
    ///
    /// # Errors
    /// Addresses no relay can use.
    pub fn with_call_relay(self, setting: Option<CallRelaySetting>) -> Result<Self, Error> {
        if let Some(setting) = setting {
            self.live.relay().begin(setting, Instant::now())?;
        }
        Ok(self)
    }

    /// The relay for the listener that receives and sends for it; none while
    /// it is off.
    #[must_use]
    pub fn call_relay(&self) -> Option<Arc<CallRelay>> {
        let relay = self.live.relay();
        relay.is_on().then(|| Arc::clone(relay))
    }

    /// A place at the relay for who asks, if the store allows the two a call.
    async fn relay_place(
        &self,
        token: &Token,
        conv: &str,
        call: [u8; 16],
    ) -> Result<Option<Place>, Error> {
        let (relay, session) = (self.live.relay(), token.digest());
        let mut counted = false;
        for _ in 0..ASKED {
            let parted = relay.parted();
            let [own, other] = self.store.call_pair(token, conv).await?;
            let now = Instant::now();
            if !counted {
                self.calls().charge(session, own, now)?;
                counted = true;
            }
            let asked = CallAsked {
                own,
                other,
                call,
                session,
                parted,
            };
            match relay.ask(&asked, now) {
                Err(Error::Conflict) => {}
                place => return place,
            }
        }
        Err(Error::Busy)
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
                let session = token.digest();
                self.calls().may_send(&session, Instant::now())?;
                let sent = self.store.call_signal(token, &conv, sealed).await?;
                let now = Instant::now();
                {
                    let mut calls = self.calls();
                    calls.charge(session, sent.from, now)?;
                    for (device, signal) in sent.signals {
                        calls.put(device, [sent.from, sent.to], signal, now);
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
            CallRequest::Relay { conv, call } => {
                let call = call_id(&call).ok_or(Error::Rejected)?;
                let session = token.digest();
                self.calls().may_send(&session, Instant::now())?;
                CallResponse::Relay {
                    place: self.relay_place(token, &conv, call).await?,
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
    const THREE: [u8; 16] = [3; 16];
    const FROM_ONE: [[u8; 16]; 2] = [ONE, TWO];
    const FROM_TWO: [[u8; 16]; 2] = [TWO, ONE];
    const SESSION: [u8; 32] = [1; 32];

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
        calls.put("a".into(), FROM_ONE, signal("first"), now);
        calls.put("a".into(), FROM_ONE, signal("second"), now);
        calls.put("b".into(), FROM_ONE, signal("other"), now);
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
        calls.put("a".into(), FROM_ONE, signal("old"), now);
        calls.put("a".into(), FROM_ONE, signal("new"), now + KEPT / 2);
        assert_eq!(marks(&calls.take("a", 0, now + KEPT)), ["new"]);
        calls.sweep(now + KEPT * 2);
        assert_eq!((calls.held, calls.waiting.len()), (0, 0));
    }

    #[test]
    fn nobody_takes_all_the_places() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        calls.put("a".into(), FROM_TWO, signal("friend"), now);
        for number in 0..100 {
            calls.put("a".into(), FROM_ONE, signal(&number.to_string()), now);
        }
        let got = calls.take("a", 0, now);
        assert_eq!(got.len(), SHARE + 1);
        assert_eq!(marks(&got)[0], "friend");
        assert_eq!(marks(&got)[SHARE], "99");
        for number in 0..2 * ALL {
            calls.put(number.to_string(), FROM_ONE, signal("many"), now);
        }
        assert_eq!(calls.held, ALL);
        // There is a place for everybody else all the same, and nobody but
        // the one who has the most gives way.
        calls.put("late".into(), FROM_TWO, signal("later"), now);
        assert_eq!(calls.held, ALL);
        assert_eq!(marks(&calls.take("late", 0, now)), ["later"]);
        assert_eq!(marks(&calls.take("a", 0, now)), ["friend"]);
        calls.put("late".into(), FROM_TWO, signal("later"), now + KEPT);
        assert_eq!(calls.held, 1);
    }

    #[test]
    fn who_is_no_friend_any_more_gets_nothing_that_waited() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        calls.put("a".into(), FROM_ONE, signal("gone"), now);
        calls.put("a".into(), [THREE, TWO], signal("kept"), now);
        calls.put("b".into(), FROM_TWO, signal("gone too"), now);
        calls.part(TWO, ONE);
        assert_eq!(marks(&calls.take("a", 0, now)), ["kept"]);
        assert!(calls.take("b", 0, now).is_empty());
        assert_eq!(calls.held, 1);
    }

    #[test]
    fn an_account_sends_only_so_many_a_minute() {
        let (mut calls, now) = (Calls::default(), Instant::now());
        for _ in 0..PER_MINUTE {
            assert!(calls.charge(SESSION, ONE, now).is_ok());
        }
        assert!(calls.may_send(&SESSION, now).is_ok());
        assert!(matches!(calls.charge(SESSION, ONE, now), Err(Error::Busy)));
        // From here on the store is not asked.
        assert!(matches!(calls.may_send(&SESSION, now), Err(Error::Busy)));
        assert!(calls.may_send(&[2; 32], now).is_ok());
        assert!(calls.charge([2; 32], TWO, now).is_ok());
        assert!(calls.may_send(&SESSION, now + MINUTE).is_ok());
        assert!(calls.charge(SESSION, ONE, now + MINUTE).is_ok());
    }
}
