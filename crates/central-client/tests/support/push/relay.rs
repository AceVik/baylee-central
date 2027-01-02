//! Two friends' programs that do not reach each other, one on UDP and one on
//! the WebSocket, over the real listener and relay.
use super::{
    Browser, ContactAction, Error, Heard as Event, Http, Player, Request, Response, Socket, Token,
    dial_with, handshake, masked,
};
use central_api::call::{
    CallRequest, CallResponse,
    relay::{Heard, MAX_FRAME, Place, SOCKET, Side},
};
use std::{
    io::Read,
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

const CALL: &str = "019a3d70-0000-7000-8000-00000000ca11";
const WAIT: Duration = Duration::from_secs(5);

fn request(conv: &str, call: &str) -> Request {
    Request::Call {
        request: CallRequest::Relay {
            conv: conv.into(),
            call: call.into(),
        },
    }
}

fn place(http: &Http, player: &Player, conv: &str) -> Result<Place, Error> {
    match player.ask(http, &request(conv, CALL))? {
        Response::Call {
            response: CallResponse::Relay { place: Some(place) },
        } => Ok(place),
        _ => panic!("a place"),
    }
}

/// One side by UDP.
struct Udp {
    side: Side,
    socket: UdpSocket,
    to: SocketAddr,
}

impl Udp {
    fn new(place: &Place) -> Self {
        let [to] = place.udp[..] else {
            panic!("the relay's one address");
        };
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut udp = Self {
            side: Side::new(place),
            socket,
            to,
        };
        let outside = udp.socket.local_addr().unwrap();
        assert_eq!(udp.hello(WAIT), Some((false, Some(outside))));
        assert_eq!(udp.hello(WAIT), Some((true, Some(outside))));
        udp
    }

    fn hello(&mut self, wait: Duration) -> Option<(bool, Option<SocketAddr>)> {
        let hello = self.side.hello();
        self.socket.send_to(&hello, self.to).unwrap();
        self.socket.set_read_timeout(Some(wait)).unwrap();
        let mut room = [0; MAX_FRAME];
        let length = self.socket.recv(&mut room).ok()?;
        match self.side.read(&room[..length]).unwrap() {
            Heard::Joined { outside } => Some((true, outside)),
            Heard::Again { outside } => Some((false, outside)),
            Heard::Packet(_) => panic!("an answer"),
        }
    }

    fn send(&self, bytes: &[u8]) {
        let mut room = [0; MAX_FRAME];
        let frame = self.side.wrap(bytes, &mut room).unwrap();
        self.socket.send_to(frame, self.to).unwrap();
    }

    fn hears(&mut self, bytes: &[u8]) {
        self.socket.set_read_timeout(Some(WAIT)).unwrap();
        let mut room = [0; MAX_FRAME];
        let length = self.socket.recv(&mut room).unwrap();
        assert_eq!(self.side.read(&room[..length]), Some(Heard::Packet(bytes)));
    }

    /// The relay knows it no more, soon after what ended its place.
    fn ends(&mut self) {
        let end = Instant::now() + WAIT;
        while self.hello(Duration::from_millis(100)).is_some() {
            assert!(Instant::now() < end, "its place is still there");
        }
    }
}

/// One side on the WebSocket.
struct Web {
    side: Side,
    socket: Socket,
}

fn dial(http: &Http, place: &Place, extra: &str) -> Result<Web, u16> {
    assert_eq!(place.socket, SOCKET);
    let line = format!("GET {} HTTP/1.1", place.socket);
    let socket = dial_with(http.address, &line, &handshake(None, extra), b"");
    Ok(Web {
        side: Side::new(place),
        socket: socket.map_err(|refused| refused.status)?,
    })
}

impl Web {
    fn hello(&mut self) -> bool {
        let hello = self.side.hello();
        self.socket.send(&masked(0x82, &hello));
        let answer = self.message();
        match self.side.read(&answer).unwrap() {
            Heard::Joined { outside: None } => true,
            Heard::Again { outside: None } => false,
            heard => panic!("{heard:?}"),
        }
    }

    fn message(&mut self) -> Vec<u8> {
        self.socket.stream.set_read_timeout(Some(WAIT)).unwrap();
        let mut head = [0; 2];
        self.socket.stream.read_exact(&mut head).unwrap();
        assert_eq!(head[0], 0x82);
        assert!(head[1] <= 125, "short ones here");
        let mut bytes = vec![0; usize::from(head[1])];
        self.socket.stream.read_exact(&mut bytes).unwrap();
        bytes
    }

    fn send(&mut self, bytes: &[u8]) {
        let mut room = [0; MAX_FRAME];
        let frame = self.side.wrap(bytes, &mut room).unwrap();
        self.socket.send(&masked(0x82, frame));
    }

    fn hears(&mut self, bytes: &[u8]) {
        let frame = self.message();
        assert_eq!(self.side.read(&frame), Some(Heard::Packet(bytes)));
    }
}

pub(super) fn run(http: &Http, home: &Browser, cookie: &Token, [a, b, c]: [&mut Player; 3]) {
    let (low, high) = (a.tag.min(b.tag), a.tag.max(b.tag));
    let conv = format!("dm:{low:04x}:{high:04x}");
    // only friends, from the installed client, and for a call
    assert_eq!(place(http, a, &conv).err(), Some(Error::Rejected));
    a.contact(http, b, ContactAction::Request);
    b.contact(http, a, ContactAction::Accept);
    assert_eq!(place(http, c, &conv).err(), Some(Error::Rejected));
    assert!(home.answer(&request(&conv, CALL), Some(cookie)).is_err());
    let wrong = a.ask(http, &request(&conv, "019a3d70"));
    assert_eq!(wrong.err(), Some(Error::Rejected));

    let first = place(http, a, &conv).unwrap();
    let mut alice = Udp::new(&first);
    let second = place(http, b, &conv).unwrap();
    assert_ne!(first.number, second.number);
    assert_ne!(first.secret.digest(), second.secret.digest());
    assert_eq!(dial(http, &second, "Cookie: a=b\r\n").err(), Some(400));
    let bearer = format!("Authorization: {}\r\n", b.bearer());
    assert_eq!(dial(http, &second, &bearer).err(), Some(400));
    let mut bob = dial(http, &second, "").unwrap();
    assert!(!bob.hello());
    assert!(bob.hello());
    alice.send(b"hello bob");
    bob.hears(b"hello bob");
    bob.send(b"hello alice");
    alice.hears(b"hello alice");

    // A new sign-in ends what the session before it had, and only that.
    a.again(http);
    alice.ends();
    assert!(bob.hello());
    let mut alice = Udp::new(&place(http, a, &conv).unwrap());
    bob.send(b"there again");
    alice.hears(b"there again");

    // With the friendship the call is over for both.
    a.contact(http, b, ContactAction::Remove);
    alice.ends();
    assert_eq!(bob.socket.hear(WAIT), Event::Close(1000));
    assert_eq!(place(http, a, &conv).err(), Some(Error::Rejected));
}
