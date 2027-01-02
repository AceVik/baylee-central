//! What waits to be written to one WebSocket of the call relay: a fixed ring
//! of frames. A reader that is too slow loses the oldest, for late sound and
//! pictures are worth nothing, and neither the other side nor Central's
//! memory notices.
use central_api::call::relay::MAX_FRAME;
use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

/// The frames that wait: about 0.3 seconds at the relay's full speed, in
/// less than 300 KiB.
pub const WAITING: usize = 192;
/// What waited longer is not written any more. A call hides no longer gap.
pub const LATE: Duration = Duration::from_millis(300);

/// The number of the last one made, so that no two are alike.
static LAST: AtomicU64 = AtomicU64::new(0);

/// The frames for one WebSocket, filled by whoever has one for it.
pub struct Outbox {
    number: u64,
    ring: Mutex<Ring>,
    bell: Notify,
}

struct Ring {
    slots: Box<[Slot]>,
    first: usize,
    count: usize,
    closed: bool,
}

#[derive(Clone)]
struct Slot {
    at: Instant,
    pong: bool,
    length: usize,
    bytes: [u8; MAX_FRAME],
}

/// One frame to write.
#[derive(Debug, PartialEq, Eq)]
pub enum Outgoing<'a> {
    /// A binary message.
    Frame(&'a [u8]),
    /// The WebSocket's own answer to a ping.
    Pong(&'a [u8]),
}

impl Outbox {
    /// An empty one. All the memory it will ever take is taken here.
    #[must_use]
    pub fn new(now: Instant) -> Arc<Self> {
        let slot = Slot {
            at: now,
            pong: false,
            length: 0,
            bytes: [0; MAX_FRAME],
        };
        Arc::new(Self {
            number: LAST.fetch_add(1, Ordering::Relaxed),
            ring: Mutex::new(Ring {
                slots: vec![slot; WAITING].into(),
                first: 0,
                count: 0,
                closed: false,
            }),
            bell: Notify::new(),
        })
    }

    pub(super) const fn number(&self) -> u64 {
        self.number
    }

    fn ring(&self) -> MutexGuard<'_, Ring> {
        self.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One more frame waits; the oldest gives way if there are too many. One
    /// longer than [`MAX_FRAME`] is left out.
    pub fn put(&self, frame: &Outgoing<'_>, now: Instant) {
        let (Outgoing::Frame(bytes) | Outgoing::Pong(bytes)) = frame;
        let mut ring = self.ring();
        if ring.closed || bytes.len() > MAX_FRAME {
            return;
        }
        if ring.count == WAITING {
            ring.first = (ring.first + 1) % WAITING;
            ring.count -= 1;
        }
        let last = (ring.first + ring.count) % WAITING;
        ring.count += 1;
        let slot = &mut ring.slots[last];
        slot.at = now;
        slot.pong = matches!(frame, Outgoing::Pong(_));
        slot.length = bytes.len();
        slot.bytes[..bytes.len()].copy_from_slice(bytes);
        drop(ring);
        self.bell.notify_one();
    }

    /// Hands `write` the frames that wait, the oldest first and without those
    /// that are late, until it takes no more. Whether the WebSocket is still
    /// wanted.
    pub fn drain(&self, now: Instant, mut write: impl FnMut(Outgoing<'_>) -> bool) -> bool {
        let mut ring = self.ring();
        while ring.count > 0 {
            let slot = &ring.slots[ring.first];
            let bytes = &slot.bytes[..slot.length];
            let frame = if slot.pong {
                Outgoing::Pong(bytes)
            } else {
                Outgoing::Frame(bytes)
            };
            let late = now.saturating_duration_since(slot.at) > LATE;
            if !late && !write(frame) {
                break;
            }
            ring.first = (ring.first + 1) % WAITING;
            ring.count -= 1;
        }
        !ring.closed
    }

    /// Waits until something was put or the WebSocket is not wanted any more.
    pub async fn rung(&self) {
        self.bell.notified().await;
    }

    /// The WebSocket is not wanted any more: its side is gone or elsewhere.
    pub fn close(&self) {
        self.ring().closed = true;
        self.bell.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(outbox: &Outbox, now: Instant) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        outbox.drain(now, |frame| {
            let (Outgoing::Frame(bytes) | Outgoing::Pong(bytes)) = frame;
            all.push(bytes.to_vec());
            true
        });
        all
    }

    #[test]
    fn the_oldest_gives_way() {
        let now = Instant::now();
        let outbox = Outbox::new(now);
        for number in 0..1_000_u16 {
            outbox.put(&Outgoing::Frame(&number.to_be_bytes()), now);
        }
        let left = all(&outbox, now);
        let first = 1_000 - u16::try_from(WAITING).unwrap();
        let wanted: Vec<_> = (first..1_000).map(|n| n.to_be_bytes().to_vec()).collect();
        assert_eq!(left, wanted);
        assert_eq!(all(&outbox, now), [[0; 0]; 0]);
    }

    #[test]
    fn what_is_late_is_not_written() {
        let now = Instant::now();
        let outbox = Outbox::new(now);
        outbox.put(&Outgoing::Frame(b"late"), now);
        outbox.put(&Outgoing::Frame(b"in time"), now + LATE / 2);
        outbox.put(&Outgoing::Frame(&[0; MAX_FRAME + 1]), now + LATE / 2);
        let then = now + LATE + Duration::from_millis(1);
        assert_eq!(all(&outbox, then), [b"in time"]);
    }

    #[test]
    fn what_did_not_fit_stays() {
        let now = Instant::now();
        let outbox = Outbox::new(now);
        outbox.put(&Outgoing::Frame(b"one"), now);
        outbox.put(&Outgoing::Pong(b"two"), now);
        let mut seen = 0;
        assert!(outbox.drain(now, |frame| {
            seen += 1;
            frame == Outgoing::Frame(b"one")
        }));
        assert_eq!(seen, 2);
        assert!(outbox.drain(now, |frame| frame == Outgoing::Pong(b"two")));
        assert_eq!(all(&outbox, now), [[0; 0]; 0]);
        outbox.close();
        outbox.put(&Outgoing::Frame(b"three"), now);
        assert!(!outbox.drain(now, |_| panic!("nothing more")));
    }
}
