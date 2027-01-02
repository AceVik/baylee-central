//! The frames in which two clients that cannot reach each other pass the
//! datagrams of their call through Central (`docs/accounts/calls.md`
//! §"The relay"). Client and server share this one definition; there is no
//! socket and no clock in it.
//!
//! Every frame is one datagram, or one binary message of the WebSocket, and
//! begins with its kind and the session number of the side that sends or
//! gets it:
//!
//! ```text
//! hello    c1 | number 8 | counter 8 | echo 8 | 19 zeros             | mac 16
//! answer   c2 | number 8 | counter 8 | echo 8 | state 1 | ip 16 port 2 | mac 16
//! packet   c3 | number 8 | what the other side is to get
//! ```
//!
//! Numbers are big-endian. A hello says where its side is. Its MAC proves the
//! side, and its `echo`, which only the last answer to that very address
//! holds, proves that the side reads what is sent there: nobody can point a
//! relay at somebody else. A hello and its answer are equally long, so the
//! relay never sends more than it got.
use crate::Token;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{
    net::{IpAddr, Ipv6Addr, SocketAddr},
    time::Duration,
};

/// The bytes in front of a packet.
pub const HEADER: usize = 9;
/// The length of a hello and of an answer.
pub const CONTROL: usize = 60;
/// The longest frame. No usual path carries a longer one in one piece.
pub const MAX_FRAME: usize = 1_500;
/// The longest datagram of a call that fits into a frame.
pub const MAX_PACKET: usize = MAX_FRAME - HEADER;
/// How often a side says hello until it has joined.
pub const HELLO_RETRY: Duration = Duration::from_millis(250);
/// How often a side says hello from then on. It keeps the way through a
/// router open and brings a side back that got another address unnoticed.
pub const HELLO_EVERY: Duration = Duration::from_secs(5);
/// A side that said no valid hello for so long gets nothing more until its
/// next one.
pub const SILENT: Duration = Duration::from_secs(30);

// Above everything STUN, DTLS and RTP begin with (RFC 7983), so that a client
// may use one socket for the relay and for the direct way.
const HELLO: u8 = 0xc1;
const ANSWER: u8 = 0xc2;
const PACKET: u8 = 0xc3;

const COUNTER: usize = HEADER;
const ECHO: usize = COUNTER + 8;
const STATE: usize = ECHO + ECHO_BYTES;
const IP: usize = STATE + 1;
const PORT: usize = IP + 16;
const MAC: usize = PORT + 2;
const MAC_BYTES: usize = 16;
const _: () = assert!(MAC + MAC_BYTES == CONTROL);

/// The length of an echo.
pub const ECHO_BYTES: usize = 8;

/// The path of the relay's WebSocket. It opens without a credential; its
/// first message must be a hello.
pub const SOCKET: &str = "/v1/call/relay";

/// A side's place at the relay, for one call and for nobody else.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// The relay's UDP addresses, of one or both IP versions.
    pub udp: Vec<SocketAddr>,
    /// The path of the same relay's WebSocket at Central's own address, for
    /// networks without UDP.
    pub socket: String,
    /// This side's session number. It stands in every frame and is no secret.
    pub number: u64,
    /// What this side's hellos are proven with.
    pub secret: Token,
    /// The place is given up unless the side joins within so many seconds.
    pub join_seconds: u64,
}

/// A side's secret, ready for use. Wiped when dropped, never printed.
pub struct Key(Hmac<Sha256>);

impl Key {
    /// The key of a side's secret.
    ///
    /// # Panics
    /// Never: HMAC takes a key of any length.
    #[must_use]
    pub fn new(secret: &Token) -> Self {
        let secret = secret.to_secret_bytes();
        Self(KeyInit::new_from_slice(secret.as_ref()).expect("HMAC takes any key"))
    }

    fn sign(&self, frame: &mut [u8; CONTROL]) {
        let mac = self.0.clone().chain_update(&frame[..MAC]).finalize();
        frame[MAC..].copy_from_slice(&mac.into_bytes()[..MAC_BYTES]);
    }

    /// What the relay, which alone has this key, wants to hear from whoever
    /// `words` name.
    #[must_use]
    pub fn echo(&self, words: &[u8]) -> [u8; ECHO_BYTES] {
        let mac = self.0.clone().chain_update(words).finalize().into_bytes();
        std::array::from_fn(|place| mac[place])
    }

    /// Whether `frame` was signed with this key, in constant time.
    fn signed(&self, frame: &[u8; CONTROL]) -> bool {
        let mac = self.0.clone().chain_update(&frame[..MAC]);
        mac.verify_truncated_left(&frame[MAC..]).is_ok()
    }
}

fn control(kind: u8, number: u64, counter: u64, echo: [u8; ECHO_BYTES]) -> [u8; CONTROL] {
    let mut frame = [0; CONTROL];
    frame[..HEADER].copy_from_slice(&header(kind, number));
    frame[COUNTER..ECHO].copy_from_slice(&counter.to_be_bytes());
    frame[ECHO..STATE].copy_from_slice(&echo);
    frame
}

fn header(kind: u8, number: u64) -> [u8; HEADER] {
    let mut header = [kind; HEADER];
    header[1..].copy_from_slice(&number.to_be_bytes());
    header
}

fn part<const N: usize>(frame: &[u8; CONTROL], at: usize) -> [u8; N] {
    std::array::from_fn(|place| frame[at + place])
}

/// The client's half: one side of a call at the relay.
///
/// Send [`Self::hello`] every [`HELLO_RETRY`] until [`Self::read`] gives
/// [`Heard::Joined`], from then on every [`HELLO_EVERY`], and at once when the
/// device's network changed or nothing came for a second. From wherever the
/// last hello went out, packets come and go; so a side changes from UDP to the
/// WebSocket, or back, by saying hello there.
pub struct Side {
    number: u64,
    key: Key,
    /// The counters of the last hello, of the last one that joined and of the
    /// last one that was asked for again.
    said: u64,
    joined: u64,
    again: u64,
    echo: [u8; ECHO_BYTES],
}

/// What a frame from the relay says.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard<'a> {
    /// A datagram of the other side.
    Packet(&'a [u8]),
    /// Packets now come to where the hello went out from, and are taken from
    /// there.
    Joined {
        /// The client's own address as the relay sees it; none over the
        /// WebSocket.
        outside: Option<SocketAddr>,
    },
    /// The relay has not seen this address before: say hello once more, at
    /// once.
    Again {
        /// As in [`Heard::Joined`].
        outside: Option<SocketAddr>,
    },
}

impl Side {
    /// The side that `place` was given to.
    #[must_use]
    pub fn new(place: &Place) -> Self {
        Self {
            number: place.number,
            key: Key::new(&place.secret),
            said: 0,
            joined: 0,
            again: 0,
            echo: [0; ECHO_BYTES],
        }
    }

    /// The next hello. Each is good once: never send one twice.
    pub fn hello(&mut self) -> [u8; CONTROL] {
        self.said += 1;
        let mut frame = control(HELLO, self.number, self.said, self.echo);
        self.key.sign(&mut frame);
        frame
    }

    /// What goes in front of every datagram for the other side. It stays the
    /// same for the whole call.
    #[must_use]
    pub fn header(&self) -> [u8; HEADER] {
        header(PACKET, self.number)
    }

    /// The frame with `datagram` for the other side, written into `room`.
    /// None if it does not fit, or is empty or longer than [`MAX_PACKET`].
    #[must_use]
    pub fn wrap<'a>(&self, datagram: &[u8], room: &'a mut [u8]) -> Option<&'a [u8]> {
        if datagram.is_empty() || datagram.len() > MAX_PACKET {
            return None;
        }
        let frame = room.get_mut(..HEADER + datagram.len())?;
        frame[..HEADER].copy_from_slice(&self.header());
        frame[HEADER..].copy_from_slice(datagram);
        Some(frame)
    }

    /// Reads what came from the relay. None for anything that is not for this
    /// side, is forged, or answers an older hello than one already answered.
    pub fn read<'a>(&mut self, frame: &'a [u8]) -> Option<Heard<'a>> {
        let (kind, number) = address(frame)?;
        if number != self.number {
            return None;
        }
        if kind == PACKET {
            return packet(frame).map(Heard::Packet);
        }
        let frame: &[u8; CONTROL] = frame.try_into().ok()?;
        let counter = u64::from_be_bytes(part(frame, COUNTER));
        let joined = frame[STATE] & JOINED != 0;
        // Somebody on the way could have sent a copy of a hello from another
        // address first. What they were answered must not hide the answer to
        // the hello itself.
        let last = if joined {
            self.joined
        } else {
            self.joined.max(self.again)
        };
        let news = kind == ANSWER && counter > last && counter <= self.said;
        if !news || !self.key.signed(frame) {
            return None;
        }
        self.echo = part(frame, ECHO);
        let ip = IpAddr::V6(Ipv6Addr::from(part::<16>(frame, IP))).to_canonical();
        let port = u16::from_be_bytes(part(frame, PORT));
        let outside = (port != 0).then_some(SocketAddr::new(ip, port));
        Some(if joined {
            self.joined = counter;
            Heard::Joined { outside }
        } else {
            self.again = counter;
            Heard::Again { outside }
        })
    }
}

/// The bit of an answer's state that says that the side has joined; the
/// others are kept for later and not read.
const JOINED: u8 = 1;

fn address(frame: &[u8]) -> Option<(u8, u64)> {
    let (header, _) = frame.split_first_chunk::<HEADER>()?;
    let (kind, number) = header.split_first()?;
    Some((*kind, u64::from_be_bytes(number.try_into().ok()?)))
}

fn packet(frame: &[u8]) -> Option<&[u8]> {
    let datagram = frame.get(HEADER..)?;
    (!datagram.is_empty() && frame.len() <= MAX_FRAME).then_some(datagram)
}

/// What the relay gets, before anything of it is believed.
#[derive(Debug, PartialEq, Eq)]
pub enum Frame<'a> {
    /// A hello that says it is from this session number.
    Hello(u64, Hello<'a>),
    /// A packet that says it is from this session number.
    Packet(u64),
}

/// A hello whose MAC was not checked yet.
#[derive(Debug, PartialEq, Eq)]
pub struct Hello<'a>(&'a [u8; CONTROL]);

/// A hello that its side has signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    /// Rises with every hello of a side.
    pub counter: u64,
    /// The echo of the last answer it has read.
    pub echo: [u8; ECHO_BYTES],
}

impl<'a> Frame<'a> {
    /// Sorts what came; none for everything that is no frame for the relay.
    #[must_use]
    pub fn read(frame: &'a [u8]) -> Option<Self> {
        let (kind, number) = address(frame)?;
        match kind {
            HELLO => Some(Self::Hello(number, Hello(frame.try_into().ok()?))),
            PACKET => packet(frame).map(|_| Self::Packet(number)),
            _ => None,
        }
    }
}

impl Hello<'_> {
    /// What it says, if it was signed with `key`.
    #[must_use]
    pub fn proven(&self, key: &Key) -> Option<Said> {
        key.signed(self.0).then(|| Said {
            counter: u64::from_be_bytes(part(self.0, COUNTER)),
            echo: part(self.0, ECHO),
        })
    }
}

/// The relay's answer to the hello `said` of side `number`, which came from
/// `outside`. `echo` is what the next hello from there must hold.
#[must_use]
pub fn answer(
    key: &Key,
    number: u64,
    said: Said,
    (joined, outside): (bool, Option<SocketAddr>),
    echo: [u8; ECHO_BYTES],
) -> [u8; CONTROL] {
    let mut frame = control(ANSWER, number, said.counter, echo);
    frame[STATE] = if joined { JOINED } else { 0 };
    if let Some(outside) = outside {
        let ip = match outside.ip() {
            IpAddr::V4(ip) => ip.to_ipv6_mapped(),
            IpAddr::V6(ip) => ip,
        };
        frame[IP..PORT].copy_from_slice(&ip.octets());
        frame[PORT..MAC].copy_from_slice(&outside.port().to_be_bytes());
    }
    key.sign(&mut frame);
    frame
}

/// Turns a packet's frame of one side into one for the other, whose session
/// number is `to`.
pub fn readdress(frame: &mut [u8], to: u64) {
    if let Some(header) = frame.first_chunk_mut::<HEADER>() {
        *header = self::header(PACKET, to);
    }
}

#[cfg(test)]
mod tests;
