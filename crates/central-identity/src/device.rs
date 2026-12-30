//! Signing in with a device's own key
//! (`docs/accounts/device-sign-in.md`): the enrolment, the nonces, and
//! the check of what the device signed.
//!
//! Whoever asks without the device's secret learns one thing, that this did not
//! sign them in. A challenge is answered for every id and reads nothing; a login
//! that fails is `Rejected` in the same words whatever was wrong, after the same
//! check of a signature; and the failures of an id are counted alike whether a
//! device has it or not.
//!
//! Nonces and failures are kept in memory only and never logged, both tables are
//! bounded, and a restart forgets them: the client then asks for another nonce.
use super::{Error, IdentityService, Request, Response, Surface, Token, limits};
use central_api::device::{self as rules, DevicePlatform};
use central_crypto::device::{DeviceHalf, login_ok, public_key_ok};
use central_crypto::sealed::SealKey;
use central_postgres::Enrolment;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// What a device's half is sealed under in the database, bound to the account,
/// the epoch and the device's key.
const HALF_PURPOSE: &[u8] = b"baylee-central/device-half/v1";
/// How long a nonce may be answered.
const NONCE: Duration = Duration::from_secs(rules::CHALLENGE_SECONDS as u64);
/// Nonces waiting at once: more than the budget of requests without a session
/// gives out in the time one lives, so a flood meets the budget first and turns
/// nobody's sign-in away.
const NONCES: usize = limits::PENDING;
const _: () = assert!(
    NONCES as u64 > limits::PUBLIC_PER_SECOND as u64 * rules::CHALLENGE_SECONDS as u64,
    "a full table would refuse a sign-in"
);
/// Failed logins of one device id an hour.
const FAILURES: u32 = 5;
const HOUR: Duration = Duration::from_secs(3_600);
/// Ids whose failures are counted at once.
const COUNTED: usize = 16_384;

struct Nonce {
    device: [u8; 16],
    until: Instant,
}

/// The logins of one id in its hour that did not sign in, or not yet.
struct Failures {
    since: Instant,
    count: u32,
}

/// The nonces given out and the failures counted.
#[derive(Default)]
pub(super) struct Devices {
    nonces: BTreeMap<[u8; 32], Nonce>,
    failures: BTreeMap<[u8; 16], Failures>,
}

fn digest(nonce: &[u8; 32]) -> [u8; 32] {
    Sha256::digest(nonce).into()
}

impl Devices {
    /// Keep `nonce` for `device`, forgetting the ones that are over.
    fn give(&mut self, nonce: &[u8; 32], device: [u8; 16], now: Instant) -> Result<(), Error> {
        self.nonces.retain(|_, nonce| nonce.until > now);
        if self.nonces.len() >= NONCES {
            return Err(Error::Busy);
        }
        let until = now.checked_add(NONCE).ok_or(Error::Unavailable)?;
        self.nonces.insert(digest(nonce), Nonce { device, until });
        Ok(())
    }

    /// Spend `nonce`: whether it was given to `device` and is not over. Whatever
    /// the answer, it is gone.
    fn take(&mut self, nonce: &[u8; 32], device: [u8; 16], now: Instant) -> bool {
        self.nonces
            .remove(&digest(nonce))
            .is_some_and(|nonce| nonce.device == device && nonce.until > now)
    }

    /// Count a login of `device` before it is looked at, so that no number of
    /// them at once is tried on one budget.
    fn count(&mut self, device: [u8; 16], now: Instant) -> Result<Instant, Error> {
        let over = |failures: &Failures| now.saturating_duration_since(failures.since) >= HOUR;
        if self.failures.get(&device).is_some_and(over) {
            self.failures.remove(&device);
        }
        if !self.failures.contains_key(&device) && self.failures.len() >= COUNTED {
            self.failures.retain(|_, failures| !over(failures));
            // Full of ids that failed within the hour: the one with the fewest
            // makes room, the oldest of those, as in `guesses.rs`.
            if self.failures.len() >= COUNTED {
                let least = self
                    .failures
                    .iter()
                    .min_by_key(|(_, failures)| (failures.count, failures.since))
                    .map(|(device, _)| *device);
                if let Some(least) = least {
                    self.failures.remove(&least);
                }
            }
        }
        let failures = self.failures.entry(device).or_insert(Failures {
            since: now,
            count: 0,
        });
        if failures.count >= FAILURES {
            return Err(Error::Busy);
        }
        failures.count += 1;
        Ok(failures.since)
    }

    /// The login counted in the hour that began at `since` was no failure of the
    /// device's.
    fn give_back(&mut self, device: [u8; 16], since: Instant) {
        if let Some(failures) = self.failures.get_mut(&device)
            && failures.since == since
        {
            failures.count = failures.count.saturating_sub(1);
            if failures.count == 0 {
                self.failures.remove(&device);
            }
        }
    }
}

/// What binds a sealed half to its row: the device has no id before it is stored,
/// so its key stands for it.
fn bound(identity: &super::Identity, public_key: &[u8; 32]) -> [u8; 56] {
    let mut bound = [0; 56];
    bound[..16].copy_from_slice(&identity.account);
    bound[16..24].copy_from_slice(&identity.epoch.to_be_bytes());
    bound[24..].copy_from_slice(public_key);
    bound
}

impl IdentityService {
    /// The three requests of this feature, on the native listener alone.
    pub(super) async fn device_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        if surface != Surface::Native {
            return Err(Error::Rejected);
        }
        match request {
            Request::DeviceEnroll {
                public_key,
                label,
                platform,
            } => {
                let client = bearer.ok_or(Error::Rejected)?;
                self.enrol_device(client, &public_key, &label, platform)
                    .await
            }
            Request::DeviceChallenge { device } => self.device_challenge(device),
            Request::DeviceLogin {
                device,
                nonce,
                signature,
            } => self.device_login(device, &nonce, &signature).await,
            _ => Err(Error::Rejected),
        }
    }

    async fn enrol_device(
        &self,
        client: &Token,
        public_key: &[u8],
        label: &str,
        platform: DevicePlatform,
    ) -> Result<Response, Error> {
        let public_key: [u8; 32] = public_key.try_into().map_err(|_| Error::Rejected)?;
        if !public_key_ok(&public_key) {
            return Err(Error::Rejected);
        }
        let label = rules::label(label)?;
        let half = DeviceHalf::generate().map_err(|_| Error::Unavailable)?;
        let key = self.device_half_key()?;
        let added = self
            .store
            .enrol_device(client, &public_key, label, platform, |identity| {
                key.seal(half.as_bytes(), &bound(&identity, &public_key))
                    .map_err(|_| Error::Unavailable)
            })
            .await?;
        Ok(match added {
            Enrolment::Added {
                device,
                identity,
                when,
                told,
            } => {
                self.mails
                    .notice(told, identity.account, |to, account, lang| {
                        central_mail::Mail::device_added(to, account, lang, label, when)
                    });
                Response::DeviceEnrolled {
                    device,
                    identity,
                    half: half.as_bytes().to_vec(),
                }
            }
            Enrolment::ProveAgain => Response::ProveAgain {},
        })
    }

    /// Something to sign, for whoever asks: whether a device has the id is not
    /// looked up, so nothing here can say it.
    fn device_challenge(&self, device: [u8; 16]) -> Result<Response, Error> {
        let mut nonce = [0; 32];
        getrandom::fill(&mut nonce).map_err(|_| Error::Unavailable)?;
        self.devices.lock().map_err(|_| Error::Unavailable)?.give(
            &nonce,
            device,
            Instant::now(),
        )?;
        Ok(Response::DeviceChallenge {
            nonce: nonce.to_vec(),
        })
    }

    async fn device_login(
        &self,
        device: [u8; 16],
        nonce: &[u8],
        signature: &[u8],
    ) -> Result<Response, Error> {
        let since = self
            .devices
            .lock()
            .map_err(|_| Error::Unavailable)?
            .count(device, Instant::now())?;
        let answer = self.device_session(device, nonce, signature).await;
        // A refusal stays counted; a sign-in and a fault of Central's do not.
        if !matches!(answer, Err(Error::Rejected))
            && let Ok(mut devices) = self.devices.lock()
        {
            devices.give_back(device, since);
        }
        answer
    }

    /// Every refusal here is `Rejected`, and nothing says which it was.
    async fn device_session(
        &self,
        device: [u8; 16],
        nonce: &[u8],
        signature: &[u8],
    ) -> Result<Response, Error> {
        let nonce: [u8; 32] = nonce.try_into().map_err(|_| Error::Rejected)?;
        // The nonce first, and for good: what follows is tried once.
        let given = self.devices.lock().map_err(|_| Error::Unavailable)?.take(
            &nonce,
            device,
            Instant::now(),
        );
        let signature: [u8; 64] = signature.try_into().map_err(|_| Error::Rejected)?;
        if !given {
            return Err(Error::Rejected);
        }
        let known = self.store.device_key(device).await?;
        let holder = known
            .as_ref()
            .map(|known| (&known.public_key, &known.account));
        if !login_ok(holder, &self.origin, &device, &nonce, &signature) {
            return Err(Error::Rejected);
        }
        let known = known.ok_or(Error::Rejected)?;
        let token = Token::generate()?;
        let made = self
            .store
            .issue_device_session(device, &known, &token)
            .await?;
        // Vouched for here, where its capability is at hand (`limits.rs`).
        self.issued(&token);
        // It replaced the account's native session.
        self.sessions_changed(&made.identity.account);
        let half = self
            .device_half_key()?
            .open(&made.half, &bound(&made.identity, &made.public_key))
            .map_err(|_| Error::Unavailable)?;
        Ok(Response::DeviceSession {
            token: self.central_token(&token, made.identity.account)?,
            identity: made.identity,
            username: made.username,
            display_name: made.display_name,
            tag: made.tag,
            half: half.to_vec(),
            expires_at: made.expires_at,
        })
    }

    fn device_half_key(&self) -> Result<SealKey, Error> {
        SealKey::derive(&self.keys, HALF_PURPOSE).map_err(|_| Error::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 16] = [1; 16];
    const B: [u8; 16] = [2; 16];

    fn id(number: usize) -> [u8; 16] {
        let mut id = [0xff; 16];
        id[..8].copy_from_slice(&(number as u64).to_be_bytes());
        id
    }

    #[test]
    fn a_nonce_is_good_once_for_its_device_and_for_a_minute() {
        let (mut devices, now) = (Devices::default(), Instant::now());
        devices.give(&[1; 32], A, now).unwrap();
        assert!(devices.take(&[1; 32], A, now));
        assert!(!devices.take(&[1; 32], A, now), "a second time");
        // another device's, and then it is gone for its own as well
        devices.give(&[2; 32], A, now).unwrap();
        assert!(!devices.take(&[2; 32], B, now));
        assert!(!devices.take(&[2; 32], A, now));
        // up to its end and not at it
        for (after, good) in [(59, true), (60, false), (61, false)] {
            devices.give(&[3; 32], A, now).unwrap();
            assert_eq!(
                devices.take(&[3; 32], A, now + Duration::from_secs(after)),
                good,
                "{after}"
            );
        }
        assert!(!devices.take(&[4; 32], A, now), "one nobody was given");
        assert!(devices.nonces.is_empty());
    }

    #[test]
    fn nonces_are_bounded_and_the_ones_that_are_over_make_room() {
        let (mut devices, now) = (Devices::default(), Instant::now());
        let nonce = |number: usize| {
            let mut nonce = [0; 32];
            nonce[..8].copy_from_slice(&(number as u64).to_be_bytes());
            nonce
        };
        for number in 0..NONCES {
            devices.give(&nonce(number), id(number), now).unwrap();
        }
        assert_eq!(devices.give(&[9; 32], A, now), Err(Error::Busy));
        // a full table spends nobody's nonce
        assert!(devices.take(&nonce(0), id(0), now));
        assert_eq!(devices.give(&[9; 32], A, now + NONCE), Ok(()));
        assert_eq!(devices.nonces.len(), 1);
    }

    #[test]
    fn an_id_fails_five_times_an_hour_and_a_sign_in_costs_nothing() {
        let (mut devices, now) = (Devices::default(), Instant::now());
        for _ in 0..FAILURES {
            devices.count(A, now).unwrap();
        }
        assert_eq!(devices.count(A, now), Err(Error::Busy));
        assert!(devices.count(B, now).is_ok(), "another id's is its own");
        let last = now + Duration::from_secs(3_599);
        assert_eq!(devices.count(A, last), Err(Error::Busy));
        let next = now + HOUR;
        let since = devices.count(A, next).unwrap();
        // one that signed in comes back; one of an hour before does not
        devices.give_back(A, since);
        assert!(!devices.failures.contains_key(&A));
        for _ in 0..FAILURES {
            devices.count(A, next).unwrap();
        }
        devices.give_back(A, now);
        assert_eq!(devices.count(A, next), Err(Error::Busy));
        for _ in 0..100 {
            let since = devices.count(id(7), next).unwrap();
            devices.give_back(id(7), since);
        }
    }

    #[test]
    fn a_full_table_keeps_the_id_that_failed_most() {
        let (mut devices, now) = (Devices::default(), Instant::now());
        for _ in 0..FAILURES {
            devices.count(A, now).unwrap();
        }
        for number in 0..COUNTED + 10 {
            devices.count(id(number), now).unwrap();
        }
        assert_eq!(devices.failures.len(), COUNTED);
        assert_eq!(devices.count(A, now), Err(Error::Busy));
        // and once their hour is over they all make room
        devices.count(B, now + HOUR).unwrap();
        assert_eq!(devices.failures.len(), 1);
    }

    #[test]
    fn a_half_is_bound_to_its_account_epoch_and_key() {
        let identity = |account, epoch| super::super::Identity { account, epoch };
        let one = bound(&identity(A, 1), &[3; 32]);
        assert_ne!(one, bound(&identity(B, 1), &[3; 32]));
        assert_ne!(one, bound(&identity(A, 2), &[3; 32]));
        assert_ne!(one, bound(&identity(A, 1), &[4; 32]));
    }
}
