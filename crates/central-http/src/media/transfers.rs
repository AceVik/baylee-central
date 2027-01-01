//! Short-lived account counts only. No file names or access secrets.
use crate::slots::{Slot, Slots};
use central_api::{Error, chat_media::MAX_FILE};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

type Account = [u8; 16];
const HOUR: Duration = Duration::from_secs(3600);
const STARTS: u32 = 2048;
const BYTES: u32 = 2 << 30;
const ACCOUNTS: usize = 65_536;

pub(crate) struct Transfers {
    downloads: Slots,
    pub(super) evidence: Slots,
    hours: Mutex<Hours>,
}

impl Default for Transfers {
    fn default() -> Self {
        Self {
            downloads: Slots::new(24, 2),
            evidence: Slots::new(4, 1),
            hours: Mutex::default(),
        }
    }
}

struct Hour {
    start: Instant,
    starts: u32,
    bytes: u32,
}

#[derive(Default)]
struct Hours {
    usage: BTreeMap<Account, Hour>,
    order: VecDeque<Account>,
}

impl Hours {
    fn reserve(&mut self, account: Account, now: Instant) -> Result<Instant, Error> {
        while let Some(&first) = self.order.front() {
            if now.duration_since(self.usage[&first].start) < HOUR {
                break;
            }
            self.order.pop_front();
            self.usage.remove(&first);
        }
        if self.usage.len() >= ACCOUNTS && !self.usage.contains_key(&account) {
            return Err(Error::Busy);
        }
        let hour = self.usage.entry(account).or_insert_with(|| {
            self.order.push_back(account);
            Hour {
                start: now,
                starts: 0,
                bytes: 0,
            }
        });
        if hour.starts >= STARTS || hour.bytes > BYTES - MAX_FILE {
            return Err(Error::Busy);
        }
        hour.starts += 1;
        hour.bytes += MAX_FILE;
        Ok(hour.start)
    }

    fn settle(&mut self, account: Account, start: Instant, bytes: u32) {
        if let Some(hour) = self.usage.get_mut(&account)
            && hour.start == start
        {
            hour.bytes -= MAX_FILE - bytes;
        }
    }
}

/// Reserve the largest supported file before lookup. Even after a change
/// of settings a reader can still retrieve an older file.
pub(super) struct Pending<'a> {
    hours: &'a Mutex<Hours>,
    account: Account,
    start: Instant,
    slot: Option<Slot>,
}

impl Transfers {
    pub(super) fn begin(&self, account: Account) -> Result<Pending<'_>, Error> {
        let slot = self.downloads.take(account)?;
        let mut hours = self.hours.lock().map_err(|_| Error::Unavailable)?;
        let start = hours.reserve(account, Instant::now())?;
        Ok(Pending {
            hours: &self.hours,
            account,
            start,
            slot: Some(slot),
        })
    }
}

impl Pending<'_> {
    pub(super) fn stream(mut self, bytes: u32) -> Result<Arc<Slot>, Error> {
        if bytes > MAX_FILE {
            return Err(Error::Unavailable);
        }
        self.hours
            .lock()
            .map_err(|_| Error::Unavailable)?
            .settle(self.account, self.start, bytes);
        Ok(Arc::new(self.slot.take().ok_or(Error::Unavailable)?))
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if self.slot.is_some() {
            self.hours
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .settle(self.account, self.start, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservations_share_a_window_and_refund_only_their_own_bytes() {
        let mut hours = Hours::default();
        let now = Instant::now();
        let a = [1; 16];
        for _ in 0..BYTES / MAX_FILE {
            hours.reserve(a, now).unwrap();
        }
        assert_eq!(hours.reserve(a, now), Err(Error::Busy));
        hours.settle(a, now, 1);
        assert_eq!(hours.reserve(a, now), Err(Error::Busy));
        hours.settle(a, now, MAX_FILE - 1);
        hours.reserve(a, now).unwrap();
        assert_eq!(hours.usage[&a].bytes, BYTES);
        let later = now + HOUR;
        hours.reserve(a, later).unwrap();
        hours.settle(a, now, 0);
        assert_eq!(hours.usage[&a].bytes, MAX_FILE);
        assert_eq!(hours.usage[&a].starts, 1);
    }

    #[test]
    fn a_cancelled_lookup_releases_the_slot_and_bytes_but_spends_a_start() {
        let transfers = Transfers::default();
        for _ in 0..STARTS {
            drop(transfers.begin([1; 16]).unwrap());
        }
        assert_eq!(transfers.begin([1; 16]).err(), Some(Error::Busy));
        assert_eq!(transfers.downloads.held(), 0);
        let slot = transfers.begin([2; 16]).unwrap().stream(5120).unwrap();
        drop(slot);
        assert_eq!(transfers.hours.lock().unwrap().usage[&[2; 16]].bytes, 5120);
    }

    #[test]
    fn each_account_has_two_downloads_and_one_evidence_place() {
        let transfers = Transfers::default();
        let mut readers = Vec::new();
        for n in 1..=12 {
            for _ in 0..2 {
                readers.push(transfers.begin([n; 16]).unwrap().stream(MAX_FILE).unwrap());
            }
            assert_eq!(transfers.begin([n; 16]).err(), Some(Error::Busy));
        }
        assert_eq!(transfers.begin([13; 16]).err(), Some(Error::Busy));
        readers.pop();
        assert!(transfers.begin([13; 16]).is_ok());
        let upload = transfers.evidence.take([1; 16]).unwrap();
        assert_eq!(transfers.evidence.take([1; 16]).err(), Some(Error::Busy));
        drop(upload);
        assert!(transfers.evidence.take([1; 16]).is_ok());
    }
}
