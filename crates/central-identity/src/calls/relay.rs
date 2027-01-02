//! The relay for calls whose two ends do not reach each other
//! (`docs/accounts/calls.md` §"The relay"): who has a place, from where each
//! side speaks, and where a datagram that came has to go. All of it is in
//! memory alone; nothing is stored, logged or counted for anybody.
//!
//! There is no socket here: `central-http`'s `call_relay.rs` receives and
//! sends, and asks [`CallRelay::take`] about every datagram. That takes one
//! short lock and allocates nothing.
use super::outbox::Outbox;
use central_api::{
    Error, Token,
    call::relay::{
        CONTROL, ECHO_BYTES, Frame, Hello, Key, Place, SILENT, SOCKET, answer, readdress,
    },
};
use std::{
    collections::{BTreeSet, HashMap},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

/// Calls through the relay at once. With both sides at [`RATE`] they take
/// 600 Mbit/s in and as much out.
pub const ROOMS: usize = 50;
/// The calls one account has a place in: the one it is in and the one it
/// changes to. For a further one it loses its oldest.
pub const ACCOUNT_ROOMS: usize = 2;
/// The bytes one side may send in a second: 6 Mbit/s, which carries a good
/// picture and its sound. What is more is dropped, and the two programs then
/// send less, as on any narrow line.
pub const RATE: u32 = 750_000;
/// The bytes one side may send at once: a large whole picture.
pub const BURST: u32 = 1_000_000;
/// How long a side's place outlasts its last valid hello; one that never
/// says hello loses it after the same time. A call with hellos may last as
/// long as it likes.
pub const KEPT: Duration = Duration::from_mins(1);
/// How often a hello from a new address is answered: a copy of one could
/// otherwise make the relay answer as often as somebody likes.
const AGAIN_EVERY: Duration = Duration::from_millis(100);
/// Such answers at once.
const AGAIN_BURST: Duration = Duration::from_secs(1);
/// What an address must echo changes so often, and holds for twice as long:
/// who no longer reads the answers there is soon sent nothing there.
const ECHO_LASTS: Duration = SILENT;
/// The relay's addresses, at most.
const ADDRESSES: usize = 4;

/// Where the relay listens, as the operator sets it.
#[derive(Clone, Debug, Default)]
pub struct CallRelaySetting {
    /// The UDP addresses it receives on, each of one interface, so that an
    /// answer leaves from the address that was asked.
    pub listen: Vec<SocketAddr>,
    /// The same as clients reach them, if that differs from `listen`.
    pub public: Vec<SocketAddr>,
}

impl CallRelaySetting {
    /// Whether the relay could run with it.
    #[must_use]
    pub fn valid(&self) -> bool {
        let count = 1..=ADDRESSES;
        // A port of 0 is any free one, and so never the same twice.
        let unique = |all: &[SocketAddr]| {
            let named = || all.iter().filter(|address| address.port() != 0);
            named().collect::<BTreeSet<_>>().len() == named().count()
        };
        // Clients are told `listen` when `public` is empty.
        let told = if self.public.is_empty() {
            &self.listen
        } else {
            &self.public
        };
        count.contains(&self.listen.len())
            && self.public.len() <= ADDRESSES
            && unique(&self.listen)
            && unique(&self.public)
            && self.public.iter().all(|address| address.port() != 0)
            && told.iter().all(|address| !address.ip().is_unspecified())
    }
}

/// From where a side speaks and where it is spoken to.
#[derive(Clone)]
pub enum Way {
    /// By UDP.
    Udp {
        /// Which of the relay's addresses.
        at: u8,
        /// The side's own, as it was seen.
        address: SocketAddr,
    },
    /// Over a WebSocket, whose outgoing frames wait here.
    Socket(Arc<Outbox>),
}

impl PartialEq for Way {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Udp { at, address }, Self::Udp { at: a, address: b }) => at == a && address == b,
            (Self::Socket(one), Self::Socket(other)) => Arc::ptr_eq(one, other),
            _ => false,
        }
    }
}

impl Way {
    /// The address a side is told it has; none over a WebSocket.
    const fn outside(&self) -> Option<SocketAddr> {
        match self {
            Self::Udp { address, .. } => Some(*address),
            Self::Socket(_) => None,
        }
    }

    /// It in bytes, no two ways in the same.
    fn bytes(&self) -> [u8; 20] {
        let mut bytes = [0; 20];
        match self {
            Self::Udp { at, address } => {
                bytes[0] = 1;
                bytes[1] = *at;
                let ip = match address.ip() {
                    IpAddr::V4(ip) => ip.to_ipv6_mapped(),
                    IpAddr::V6(ip) => ip,
                };
                bytes[2..18].copy_from_slice(&ip.octets());
                bytes[18..].copy_from_slice(&address.port().to_be_bytes());
            }
            Self::Socket(outbox) => bytes[1..9].copy_from_slice(&outbox.number().to_be_bytes()),
        }
        bytes
    }
}

/// What a datagram leads to.
pub enum Turn {
    /// Nothing. Most of what is refused is not answered either.
    Nothing,
    /// An answer to where it came from, as long as what came.
    Answer {
        /// The answer.
        frame: [u8; CONTROL],
        /// Whether its side is now there.
        joined: bool,
    },
    /// The datagram, already addressed anew, goes on to the other side.
    Pass(Way),
}

/// An allowance that fills up again with time: when nothing of it will be
/// used any more.
struct Pace(Instant);

impl Pace {
    /// Uses `cost` of it, unless more than `most` would then be in use.
    fn spend(&mut self, cost: Duration, most: Duration, now: Instant) -> bool {
        let until = self.0.max(now) + cost;
        if until.saturating_duration_since(now) > most {
            return false;
        }
        self.0 = until;
        true
    }
}

/// How much of a side's allowance `bytes` take.
const fn cost(bytes: u32) -> Duration {
    Duration::from_nanos(bytes as u64 * 1_000_000_000 / RATE as u64)
}

struct Side {
    session: [u8; 32],
    number: u64,
    key: Key,
    /// The counter of its last hello that held.
    counter: u64,
    way: Option<Way>,
    asked: Instant,
    /// When it asked, or last said a hello that held.
    alive: Instant,
    pace: Pace,
    again: Pace,
}

/// One call of two accounts.
struct Room {
    call: [u8; 16],
    /// In order, so that both sides find the same room.
    accounts: [[u8; 16]; 2],
    sides: [Option<Side>; 2],
}

#[derive(Default)]
struct Rooms {
    /// At most [`ROOMS`]; a place that was given up is used again.
    all: Vec<Option<Room>>,
    /// The room and side of every session number.
    numbers: HashMap<u64, (usize, usize)>,
    /// The UDP addresses clients are told.
    told: Vec<SocketAddr>,
    /// Counts what ended friendships, accounts and sessions.
    parted: u64,
}

impl Rooms {
    /// Ends one side's place, and the room with its last side.
    fn leave(&mut self, (at, side): (usize, usize)) {
        let Some(room) = self.all.get_mut(at) else {
            return;
        };
        let Some(seats) = room.as_mut().map(|room| &mut room.sides) else {
            return;
        };
        if let Some(gone) = seats[side].take() {
            self.numbers.remove(&gone.number);
            close(gone.way.as_ref());
        }
        if seats.iter().all(Option::is_none) {
            *room = None;
        }
    }

    /// Ends the places that `over` names.
    fn end(&mut self, mut over: impl FnMut(&Room, &Side) -> bool) {
        let seats = self.seats();
        let ended: Vec<_> = seats
            .filter(|(_, _, room, seat)| over(room, seat))
            .map(|(at, side, _, _)| (at, side))
            .collect();
        for place in ended {
            self.leave(place);
        }
    }

    fn seats(&self) -> impl Iterator<Item = (usize, usize, &Room, &Side)> {
        let rooms = self.all.iter().enumerate();
        rooms
            .filter_map(|(at, room)| Some((at, room.as_ref()?)))
            .flat_map(|(at, room)| {
                let sides = room.sides.iter().enumerate();
                sides.filter_map(move |(side, seat)| Some((at, side, room, seat.as_ref()?)))
            })
    }

    /// Ends `own`'s oldest places in other calls until it may have one in
    /// this.
    fn make_way(&mut self, own: [u8; 16], call: [u8; 16], accounts: [[u8; 16]; 2]) {
        let mut others: Vec<_> = self
            .seats()
            .filter(|(_, side, room, _)| {
                room.accounts[*side] == own && (room.call, room.accounts) != (call, accounts)
            })
            .map(|(at, side, _, seat)| (seat.asked, (at, side)))
            .collect();
        others.sort_unstable();
        let most = others.len().saturating_sub(ACCOUNT_ROOMS - 1);
        for (_, place) in others.drain(..most) {
            self.leave(place);
        }
    }

    /// The room of this call, made if there is none yet.
    fn room(&mut self, call: [u8; 16], accounts: [[u8; 16]; 2]) -> Result<usize, Error> {
        let same = |room: &Room| room.call == call && room.accounts == accounts;
        let found = |room: &Option<Room>| room.as_ref().is_some_and(same);
        if let Some(at) = self.all.iter().position(found) {
            return Ok(at);
        }
        let at = match self.all.iter().position(Option::is_none) {
            Some(at) => at,
            None if self.all.len() < ROOMS => {
                self.all.push(None);
                self.all.len() - 1
            }
            None => return Err(Error::Busy),
        };
        self.all[at] = Some(Room {
            call,
            accounts,
            sides: [None, None],
        });
        Ok(at)
    }
}

/// Tells a WebSocket that it is no longer a side's way.
fn close(way: Option<&Way>) {
    if let Some(Way::Socket(outbox)) = way {
        outbox.close();
    }
}

/// Who asks for a place, and for which call. The store has allowed it.
pub struct Asked {
    /// The account that asks.
    pub own: [u8; 16],
    /// Its friend's.
    pub other: [u8; 16],
    /// The call's `UUIDv7`.
    pub call: [u8; 16],
    /// The digest of the session that asks.
    pub session: [u8; 32],
    /// What [`CallRelay::parted`] said before the store was asked.
    pub parted: u64,
}

struct On {
    setting: CallRelaySetting,
    /// Makes the echoes; it never leaves here.
    echoes: Key,
    begun: Instant,
}

/// The relay, off until it is given its setting.
#[derive(Default)]
pub struct CallRelay {
    on: OnceLock<On>,
    rooms: Mutex<Rooms>,
}

impl CallRelay {
    fn rooms(&self) -> MutexGuard<'_, Rooms> {
        self.rooms.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Turns it on, once.
    ///
    /// # Errors
    /// `Rejected` for addresses no relay can use, `Conflict` if it is on,
    /// `Unavailable` without randomness.
    pub fn begin(&self, setting: CallRelaySetting, now: Instant) -> Result<(), Error> {
        if !setting.valid() {
            return Err(Error::Rejected);
        }
        let public = setting.public.clone();
        let on = On {
            setting,
            echoes: Key::new(&Token::generate()?),
            begun: now,
        };
        self.on.set(on).map_err(|_| Error::Conflict)?;
        self.rooms().told = public;
        Ok(())
    }

    pub(crate) fn is_on(&self) -> bool {
        self.on.get().is_some()
    }

    /// The UDP addresses to receive on.
    #[must_use]
    pub fn listen(&self) -> &[SocketAddr] {
        self.on.get().map_or(&[], |on| &on.setting.listen)
    }

    /// The relay now receives at `address`, which clients are told unless
    /// the operator named the ones to tell them.
    pub fn bound(&self, address: SocketAddr) {
        let named = self
            .on
            .get()
            .is_some_and(|on| !on.setting.public.is_empty());
        let mut rooms = self.rooms();
        if !named && !rooms.told.contains(&address) {
            rooms.told.push(address);
        }
    }

    /// Counts what ended friendships, accounts and sessions so far.
    #[must_use]
    pub fn parted(&self) -> u64 {
        self.rooms().parted
    }

    /// A new place for the side that asks; none while the relay is off. The
    /// one it had in this call ends. Only for whom the store has allowed it.
    ///
    /// # Errors
    /// `Conflict` if the store's answer may be out of date, since the end of a
    /// friendship finds only what is here; `Busy` if there are too many
    /// calls; `Unavailable` without randomness.
    pub fn ask(&self, asked: &Asked, now: Instant) -> Result<Option<Place>, Error> {
        if !self.is_on() {
            return Ok(None);
        }
        let Asked { own, other, .. } = *asked;
        let accounts = [own.min(other), own.max(other)];
        let side = usize::from(accounts[1] == own);
        let secret = Token::generate()?;
        let mut rooms = self.rooms();
        if rooms.parted != asked.parted {
            return Err(Error::Conflict);
        }
        let number = loop {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes).map_err(|_| Error::Unavailable)?;
            let number = u64::from_be_bytes(bytes);
            if !rooms.numbers.contains_key(&number) {
                break number;
            }
        };
        rooms.make_way(own, asked.call, accounts);
        let at = rooms.room(asked.call, accounts)?;
        let seat = Side {
            session: asked.session,
            number,
            key: Key::new(&secret),
            counter: 0,
            way: None,
            asked: now,
            alive: now,
            pace: Pace(now),
            again: Pace(now),
        };
        let place = rooms.all[at].as_mut().map(|room| &mut room.sides[side]);
        if let Some(before) = place.and_then(|place| place.replace(seat)) {
            rooms.numbers.remove(&before.number);
            close(before.way.as_ref());
        }
        rooms.numbers.insert(number, (at, side));
        Ok(Some(Place {
            udp: rooms.told.clone(),
            socket: SOCKET.into(),
            number,
            secret,
            join_seconds: KEPT.as_secs(),
        }))
    }

    /// What to do with a datagram that came by `from`. One for the other side
    /// is addressed anew in place. Nothing of a datagram is trusted, and
    /// nothing is answered to who has not proven to be a side.
    pub fn take(&self, frame: &mut [u8], from: &Way, now: Instant) -> Turn {
        let (number, hello) = match Frame::read(frame) {
            Some(Frame::Hello(number, hello)) => (number, Some(hello)),
            Some(Frame::Packet(number)) => (number, None),
            None => return Turn::Nothing,
        };
        let mut rooms = self.rooms();
        let Some(&(at, side)) = rooms.numbers.get(&number) else {
            return Turn::Nothing;
        };
        let Some(Some(room)) = rooms.all.get_mut(at) else {
            return Turn::Nothing;
        };
        let [one, other] = &mut room.sides;
        let (mine, other) = if side == 0 {
            (one, other)
        } else {
            (other, one)
        };
        let Some(mine) = mine else {
            return Turn::Nothing;
        };
        if let Some(hello) = hello {
            return self.hear(mine, &hello, from, now);
        }
        let bytes = u32::try_from(frame.len()).unwrap_or(u32::MAX);
        if mine.way.as_ref() != Some(from) || !mine.pace.spend(cost(bytes), cost(BURST), now) {
            return Turn::Nothing;
        }
        let Some((to, way)) = other
            .as_ref()
            .and_then(|other| Some((other.number, other.way.clone()?)))
        else {
            return Turn::Nothing;
        };
        drop(rooms);
        readdress(frame, to);
        Turn::Pass(way)
    }

    /// A hello of `side`, if it is one.
    fn hear(&self, side: &mut Side, hello: &Hello<'_>, from: &Way, now: Instant) -> Turn {
        let Some(said) = hello.proven(&side.key) else {
            return Turn::Nothing;
        };
        // One that held already is somebody's copy.
        let Some(on) = self.on.get().filter(|_| said.counter > side.counter) else {
            return Turn::Nothing;
        };
        let [echo, before] = on.echoes_of(side.number, from, now);
        let joined = said.echo == echo || said.echo == before;
        if joined {
            side.counter = said.counter;
            side.alive = now;
            if side.way.as_ref() != Some(from) {
                close(side.way.replace(from.clone()).as_ref());
            }
        } else if !side.again.spend(AGAIN_EVERY, AGAIN_BURST, now) {
            // The counter is not taken: a copy that was faster must not take
            // the hello itself its turn.
            return Turn::Nothing;
        }
        let told = (joined, from.outside());
        Turn::Answer {
            frame: answer(&side.key, side.number, said, told, echo),
            joined,
        }
    }

    /// A WebSocket is gone; its side may come back by any way.
    pub fn gone(&self, way: &Way) {
        for room in self.rooms().all.iter_mut().flatten() {
            for side in room.sides.iter_mut().flatten() {
                if side.way.as_ref() == Some(way) {
                    side.way = None;
                }
            }
        }
    }

    /// Forgets where silent sides were, and who was silent for longer. To be
    /// called about once a second.
    pub fn tidy(&self, now: Instant) {
        let mut rooms = self.rooms();
        let silent = |side: &Side| now.saturating_duration_since(side.alive);
        rooms.end(|_, side| silent(side) >= KEPT);
        for room in rooms.all.iter_mut().flatten() {
            for side in room.sides.iter_mut().flatten() {
                if silent(side) >= SILENT {
                    close(side.way.take().as_ref());
                }
            }
        }
    }

    /// Two accounts are friends no more, so their calls end.
    pub fn part(&self, one: [u8; 16], other: [u8; 16]) {
        let pair = [one.min(other), one.max(other)];
        self.cut(|room, _| room.accounts == pair);
    }

    /// An account is gone, and all its calls with it.
    pub(crate) fn deleted(&self, account: &[u8; 16]) {
        self.cut(|room, _| room.accounts.contains(account));
    }

    /// Sessions ended: what was given to them ends.
    pub(crate) fn ended(&self, over: impl Fn(&[u8; 32]) -> bool) {
        self.cut(|_, side| over(&side.session));
    }

    fn cut(&self, over: impl FnMut(&Room, &Side) -> bool) {
        let mut rooms = self.rooms();
        rooms.parted += 1;
        rooms.end(over);
    }

    /// A session goes on under another digest.
    pub(crate) fn rotated(&self, old: &[u8; 32], new: [u8; 32]) {
        for room in self.rooms().all.iter_mut().flatten() {
            for side in room.sides.iter_mut().flatten() {
                if side.session == *old {
                    side.session = new;
                }
            }
        }
    }

    /// The sessions with a place, all of them or only one account's.
    pub(crate) fn sessions(&self, account: Option<&[u8; 16]>) -> BTreeSet<[u8; 32]> {
        let rooms = self.rooms();
        let asked =
            |room: &Room, side: usize| account.is_none_or(|one| room.accounts[side] == *one);
        rooms
            .seats()
            .filter(|(_, side, room, _)| asked(room, *side))
            .map(|(_, _, _, seat)| seat.session)
            .collect()
    }
}

impl On {
    /// What side `number` must echo from `way` now, and what it was before.
    fn echoes_of(&self, number: u64, way: &Way, now: Instant) -> [[u8; ECHO_BYTES]; 2] {
        let turn = now.saturating_duration_since(self.begun).as_secs() / ECHO_LASTS.as_secs();
        [turn + 1, turn].map(|turn| {
            let mut words = [0; 36];
            words[..8].copy_from_slice(&number.to_be_bytes());
            words[8..16].copy_from_slice(&turn.to_be_bytes());
            words[16..].copy_from_slice(&way.bytes());
            self.echoes.echo(&words)
        })
    }
}

#[cfg(test)]
mod tests;
