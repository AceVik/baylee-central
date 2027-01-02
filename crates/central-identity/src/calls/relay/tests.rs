use super::super::outbox::Outgoing;
use super::*;
use central_api::call::relay::{HEADER, HELLO_EVERY, Heard, MAX_FRAME, MAX_PACKET, Side as Client};

const ONE: [u8; 16] = [1; 16];
const TWO: [u8; 16] = [2; 16];
const THREE: [u8; 16] = [3; 16];
const CALL: [u8; 16] = [9; 16];
const SECOND: Duration = Duration::from_secs(1);

fn address(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

fn udp(port: u16) -> Way {
    Way::Udp {
        at: 0,
        address: SocketAddr::from(([192, 0, 2, 1], port)),
    }
}

fn setting() -> CallRelaySetting {
    CallRelaySetting {
        listen: vec![address("198.51.100.1:3478")],
        public: vec![address("203.0.113.1:3478")],
    }
}

fn relay(now: Instant) -> CallRelay {
    let relay = CallRelay::default();
    relay.begin(setting(), now).unwrap();
    relay
}

fn place(relay: &CallRelay, [own, other]: [[u8; 16]; 2], call: [u8; 16], now: Instant) -> Place {
    asked(relay, [own, other], call, now).unwrap().unwrap()
}

fn asked(
    relay: &CallRelay,
    [own, other]: [[u8; 16]; 2],
    call: [u8; 16],
    now: Instant,
) -> Result<Option<Place>, Error> {
    let asked = Asked {
        own,
        other,
        call,
        session: [own[0]; 32],
        parted: relay.parted(),
    };
    relay.ask(&asked, now)
}

/// One side with its way, as a client is one.
struct End {
    client: Client,
    way: Way,
}

impl End {
    fn new(relay: &CallRelay, pair: [[u8; 16]; 2], way: Way, now: Instant) -> Self {
        let mut end = Self {
            client: Client::new(&place(relay, pair, CALL, now)),
            way,
        };
        assert!(end.join(relay, now));
        end
    }

    /// Hellos until it has joined, as a client says them.
    fn join(&mut self, relay: &CallRelay, now: Instant) -> bool {
        !matches!(self.hello(relay, now), Some(Heard::Joined { .. }))
            && matches!(self.hello(relay, now), Some(Heard::Joined { .. }))
    }

    fn hello(&mut self, relay: &CallRelay, now: Instant) -> Option<Heard<'static>> {
        let mut hello = self.client.hello();
        let Turn::Answer { frame, joined } = relay.take(&mut hello, &self.way, now) else {
            return None;
        };
        assert_eq!(frame.len(), hello.len());
        let heard = self.client.read(&frame).unwrap();
        assert_eq!(joined, matches!(heard, Heard::Joined { .. }));
        match heard {
            Heard::Joined { outside } => Some(Heard::Joined { outside }),
            Heard::Again { outside } => Some(Heard::Again { outside }),
            Heard::Packet(_) => panic!("an answer"),
        }
    }

    fn send(&self, relay: &CallRelay, bytes: &[u8], now: Instant) -> Option<(Vec<u8>, Way)> {
        let mut room = [0; MAX_FRAME];
        let length = self.client.wrap(bytes, &mut room).unwrap().len();
        match relay.take(&mut room[..length], &self.way, now) {
            Turn::Pass(way) => Some((room[..length].to_vec(), way)),
            Turn::Nothing => None,
            Turn::Answer { .. } => panic!("a packet has no answer"),
        }
    }

    /// Whether what `self` sends arrives at `other`, and nowhere else.
    fn reaches(&self, relay: &CallRelay, other: &mut Self, now: Instant) -> bool {
        let Some((frame, way)) = self.send(relay, b"voice", now) else {
            return false;
        };
        assert!(way == other.way);
        assert_eq!(other.client.read(&frame), Some(Heard::Packet(b"voice")));
        true
    }
}

fn two(relay: &CallRelay, now: Instant) -> [End; 2] {
    [
        End::new(relay, [ONE, TWO], udp(1), now),
        End::new(relay, [TWO, ONE], udp(2), now),
    ]
}

#[test]
fn two_sides_hear_each_other_and_nobody_else() {
    let now = Instant::now();
    let relay = relay(now);
    let given = place(&relay, [ONE, TWO], CALL, now);
    assert_eq!(given.udp, setting().public);
    assert_eq!(given.join_seconds, 60);
    let mut one = End {
        client: Client::new(&given),
        way: udp(1),
    };
    let outside = Some(address("192.0.2.1:1"));
    assert_eq!(one.hello(&relay, now), Some(Heard::Again { outside }));
    assert_eq!(one.hello(&relay, now), Some(Heard::Joined { outside }));
    // nobody is there yet
    assert!(one.send(&relay, b"voice", now).is_none());
    let mut two = End::new(&relay, [TWO, ONE], udp(2), now);
    assert!(one.reaches(&relay, &mut two, now));
    assert!(two.reaches(&relay, &mut one, now));
    // another call of the same two is another room
    let other = place(&relay, [ONE, TWO], [8; 16], now);
    let mut other = End {
        client: Client::new(&other),
        way: udp(3),
    };
    assert!(other.join(&relay, now));
    assert!(other.send(&relay, b"voice", now).is_none());
    assert!(one.reaches(&relay, &mut two, now));
}

#[test]
fn packets_count_only_from_where_the_side_is() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, mut two] = two(&relay, now);
    let here = std::mem::replace(&mut one.way, udp(3));
    assert!(one.send(&relay, b"voice", now).is_none());
    one.way = Way::Udp {
        at: 1,
        address: address("192.0.2.1:1"),
    };
    assert!(one.send(&relay, b"voice", now).is_none());
    one.way = here;
    assert!(one.reaches(&relay, &mut two, now));
}

#[test]
fn a_side_that_changes_its_address_goes_on() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, mut two] = two(&relay, now);
    one.way = udp(7);
    // the first hello from there moves nothing yet
    assert!(matches!(one.hello(&relay, now), Some(Heard::Again { .. })));
    let (_, way) = two.send(&relay, b"voice", now).unwrap();
    assert!(way == udp(1));
    assert!(matches!(one.hello(&relay, now), Some(Heard::Joined { .. })));
    assert!(two.reaches(&relay, &mut one, now));
    assert!(one.reaches(&relay, &mut two, now));
    // and to the WebSocket and back
    let outbox = Outbox::new(now);
    one.way = Way::Socket(Arc::clone(&outbox));
    assert_eq!(one.hello(&relay, now), Some(Heard::Again { outside: None }));
    assert_eq!(
        one.hello(&relay, now),
        Some(Heard::Joined { outside: None })
    );
    assert!(two.reaches(&relay, &mut one, now));
    assert!(outbox.drain(now, |_| true));
    one.way = udp(8);
    assert!(one.join(&relay, now));
    assert!(two.reaches(&relay, &mut one, now));
    assert!(!outbox.drain(now, |_| true), "the old one is not wanted");
}

/// Whoever sees a hello may send a copy from elsewhere, also faster than the
/// hello itself, and passes on whatever is answered.
#[test]
fn a_copy_of_a_hello_moves_nothing() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, two] = two(&relay, now);
    let hello = one.client.hello();
    let Turn::Answer { frame, joined } = relay.take(&mut hello.clone(), &udp(66), now) else {
        panic!("an answer that asks for more");
    };
    assert!(!joined);
    assert!(two.reaches(&relay, &mut one, now));
    // it did not take the real one its turn
    let Turn::Answer {
        frame: real,
        joined,
    } = relay.take(&mut hello.clone(), &one.way, now)
    else {
        panic!("an answer");
    };
    assert!(joined);
    one.client.read(&frame).unwrap();
    one.client.read(&real).unwrap();
    // what the copier was told is no use to the side, nor to them
    assert!(matches!(one.hello(&relay, now), Some(Heard::Joined { .. })));
    for way in [udp(66), one.way.clone()] {
        let turn = relay.take(&mut hello.clone(), &way, now);
        assert!(matches!(turn, Turn::Nothing));
    }
    assert!(two.reaches(&relay, &mut one, now));
}

#[test]
fn copies_are_not_answered_without_end() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, _] = two(&relay, now);
    let hello = one.client.hello();
    let answers = (100..1_100).filter(|port| {
        let turn = relay.take(&mut hello.clone(), &udp(*port), now);
        !matches!(turn, Turn::Nothing)
    });
    // One of ten was used when the side joined.
    assert_eq!(answers.count(), 9);
    let later = now + SECOND;
    let turn = relay.take(&mut hello.clone(), &udp(5), later);
    assert!(matches!(turn, Turn::Answer { joined: false, .. }));
    // who is where it was is never counted
    for _ in 0..100 {
        assert!(matches!(
            one.hello(&relay, later),
            Some(Heard::Joined { .. })
        ));
    }
}

/// Somebody who can forge an address, but reads nothing there, gets nothing
/// sent there, not even by being there first.
#[test]
fn an_address_that_does_not_answer_gets_nothing() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, two] = two(&relay, now);
    let mut later = now;
    one.way = udp(99);
    for _ in 0..20 {
        // It knows what it was told at its own address and has no other echo.
        let mut hello = one.client.hello();
        let turn = relay.take(&mut hello, &one.way, later);
        assert!(matches!(
            turn,
            Turn::Answer { joined: false, .. } | Turn::Nothing
        ));
        let (_, way) = two.send(&relay, b"voice", later).unwrap();
        assert!(way == udp(1));
        later += Duration::from_millis(100);
    }
    // And who was there and left cannot hold the address for long: the last
    // echo from there is good for a minute at most.
    let mut one = End::new(&relay, [ONE, TWO], udp(99), now);
    let mut said = 0;
    let mut when = now;
    while when < now + 3 * KEPT {
        when += SECOND;
        let mut hello = one.client.hello();
        said += i32::from(matches!(
            relay.take(&mut hello, &one.way, when),
            Turn::Answer { joined: true, .. }
        ));
        relay.tidy(when);
    }
    assert!((30..=60).contains(&said), "{said}");
    assert!(two.send(&relay, b"voice", when).is_none());
}

#[test]
fn a_call_lasts_as_long_as_its_hellos() {
    let mut now = Instant::now();
    let relay = relay(now);
    let [mut one, mut two] = two(&relay, now);
    for _ in 0..(5 * 3_600 / HELLO_EVERY.as_secs()) {
        now += HELLO_EVERY;
        assert!(matches!(one.hello(&relay, now), Some(Heard::Joined { .. })));
        assert!(matches!(two.hello(&relay, now), Some(Heard::Joined { .. })));
        relay.tidy(now);
        assert!(one.reaches(&relay, &mut two, now));
    }
    // One falls silent: after a while nothing is sent to it any more.
    for _ in 0..SILENT.as_secs() {
        assert!(two.send(&relay, b"voice", now).is_some());
        now += SECOND;
        two.hello(&relay, now).unwrap();
        relay.tidy(now);
    }
    assert!(two.send(&relay, b"voice", now).is_none());
    // It comes back with what it has,
    now += Duration::from_secs(20);
    two.hello(&relay, now).unwrap();
    relay.tidy(now);
    assert!(one.hello(&relay, now).is_some());
    assert!(one.hello(&relay, now).is_some());
    assert!(two.reaches(&relay, &mut one, now));
    // and has to ask anew after a minute.
    for _ in 0..KEPT.as_secs() {
        now += SECOND;
        two.hello(&relay, now).unwrap();
        relay.tidy(now);
    }
    assert_eq!(one.hello(&relay, now), None);
    assert_eq!(relay.sessions(None).len(), 1);
    let mut one = End::new(&relay, [ONE, TWO], udp(1), now);
    assert!(two.reaches(&relay, &mut one, now));
    // With both gone the room is.
    now += KEPT;
    relay.tidy(now);
    assert!(relay.sessions(None).is_empty());
    let rooms = relay.rooms();
    assert!(rooms.numbers.is_empty() && rooms.all.iter().all(Option::is_none));
}

#[test]
fn a_place_nobody_takes_is_given_up() {
    let now = Instant::now();
    let relay = relay(now);
    let given = place(&relay, [ONE, TWO], CALL, now);
    relay.tidy(now + KEPT.checked_sub(SECOND).unwrap());
    assert_eq!(relay.sessions(None).len(), 1);
    relay.tidy(now + KEPT);
    assert!(relay.sessions(None).is_empty());
    let hello = &mut Client::new(&given).hello();
    assert!(matches!(relay.take(hello, &udp(1), now), Turn::Nothing));
}

#[test]
fn a_side_sends_so_much_and_no_more() {
    let mut now = Instant::now();
    let relay = relay(now);
    let [one, two] = two(&relay, now);
    let packet = [0; 1_191];
    let size = packet.len() + HEADER;
    let through = |end: &End, now| {
        let sent = (0..5_000).filter(|_| end.send(&relay, &packet, now).is_some());
        sent.count() * size
    };
    let burst = BURST as usize;
    // A large picture passes at once, and what is more does not.
    let sent = through(&one, now);
    assert!((burst - size..=burst).contains(&sent), "{sent}");
    // The other side has its own allowance.
    assert!(through(&two, now) > burst - 2 * size);
    // From then on it is the rate, however it is asked for.
    let mut sent = 0;
    for _ in 0..1_000 {
        now += Duration::from_millis(10);
        for _ in 0..20 {
            sent += usize::from(one.send(&relay, &packet, now).is_some()) * size;
        }
    }
    let rate = 10 * RATE as usize;
    assert!(
        (rate - 2 * size..=rate + 2 * size).contains(&sent),
        "{sent}"
    );
    // A pause does not save up more than one burst.
    let sent = through(&one, now + 100 * SECOND);
    assert!(sent <= burst, "{sent}");
}

#[test]
fn an_account_has_few_places_and_the_relay_not_many() {
    let now = Instant::now();
    let relay = relay(now);
    for call in 0..5 {
        let when = now + SECOND * u32::from(call);
        let _ = place(&relay, [ONE, TWO], [call; 16], when);
    }
    let calls = |relay: &CallRelay| {
        let rooms = relay.rooms();
        rooms
            .all
            .iter()
            .flatten()
            .map(|room| room.call[0])
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(calls(&relay), BTreeSet::from([3, 4]));
    // To ask again for a call one is in ends no other.
    let _ = place(&relay, [ONE, TWO], [3; 16], now);
    assert_eq!(calls(&relay), BTreeSet::from([3, 4]));
    // A friend's many calls cost one nothing.
    let mut mine = End::new(&relay, [THREE, TWO], udp(9), now);
    for call in 20..30 {
        let _ = place(&relay, [ONE, THREE], [call; 16], now);
    }
    assert!(matches!(
        mine.hello(&relay, now),
        Some(Heard::Joined { .. })
    ));
    for account in 100..100 + u8::try_from(ROOMS - 3).unwrap() {
        let _ = place(&relay, [[account; 16], ONE], CALL, now);
    }
    let over = asked(&relay, [[99; 16], ONE], CALL, now);
    assert_eq!(over.err(), Some(Error::Busy));
    // The other side of a call that is there still finds it.
    assert!(asked(&relay, [TWO, THREE], CALL, now).is_ok());
    assert_eq!(relay.rooms().all.len(), ROOMS);
    relay.tidy(now + 2 * KEPT);
    assert!(asked(&relay, [[99; 16], ONE], CALL, now).is_ok());
    assert_eq!(relay.rooms().all.len(), ROOMS);
}

#[test]
fn to_ask_again_ends_the_earlier_place() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, mut two] = two(&relay, now);
    let outbox = Outbox::new(now);
    one.way = Way::Socket(Arc::clone(&outbox));
    assert!(one.join(&relay, now));
    let mut again = End::new(&relay, [ONE, TWO], udp(5), now);
    assert!(!outbox.drain(now, |_| true));
    assert_eq!(one.hello(&relay, now), None);
    assert!(one.send(&relay, b"voice", now).is_none());
    assert!(two.reaches(&relay, &mut again, now));
    assert!(again.reaches(&relay, &mut two, now));
    assert_eq!(relay.rooms().numbers.len(), 2);
}

#[test]
fn a_call_ends_with_the_friendship_the_account_and_the_session() {
    let now = Instant::now();
    let relay = relay(now);
    let gone = |end: &mut End| end.hello(&relay, now).is_none();
    let [mut one, mut two] = self::two(&relay, now);
    let mut third = End::new(&relay, [THREE, TWO], udp(3), now);
    relay.part(TWO, ONE);
    assert!(gone(&mut one) && gone(&mut two) && !gone(&mut third));
    assert!(one.send(&relay, b"voice", now).is_none());

    let [mut one, mut two] = self::two(&relay, now);
    relay.deleted(&ONE);
    assert!(gone(&mut one) && gone(&mut two) && !gone(&mut third));

    let [mut one, mut two] = self::two(&relay, now);
    assert_eq!(
        relay.sessions(None),
        BTreeSet::from([[1; 32], [2; 32], [3; 32]])
    );
    assert_eq!(relay.sessions(Some(&ONE)), BTreeSet::from([[1; 32]]));
    relay.rotated(&[1; 32], [4; 32]);
    relay.ended(|session| *session == [1; 32]);
    assert!(!gone(&mut one));
    relay.ended(|session| *session == [4; 32]);
    // Only whose session it was has to ask anew.
    assert!(gone(&mut one) && !gone(&mut two));
    let mut one = End::new(&relay, [ONE, TWO], udp(1), now);
    assert!(two.reaches(&relay, &mut one, now));
}

/// The store said yes, and before the place was made the two were friends no
/// more.
#[test]
fn a_late_answer_of_the_store_makes_no_place() {
    let now = Instant::now();
    let relay = relay(now);
    let asked = Asked {
        own: ONE,
        other: TWO,
        call: CALL,
        session: [1; 32],
        parted: relay.parted(),
    };
    relay.part(ONE, TWO);
    assert_eq!(relay.ask(&asked, now).err(), Some(Error::Conflict));
    assert!(relay.sessions(None).is_empty());
}

#[test]
fn a_websocket_that_closes_leaves_its_side_free_to_return() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, two] = two(&relay, now);
    let outbox = Outbox::new(now);
    one.way = Way::Socket(Arc::clone(&outbox));
    assert!(one.join(&relay, now));
    let (frame, way) = two.send(&relay, b"voice", now).unwrap();
    let Way::Socket(to) = way else {
        panic!("the WebSocket");
    };
    to.put(&Outgoing::Frame(&frame), now);
    assert!(outbox.drain(now, |waiting| waiting == Outgoing::Frame(&frame)));
    relay.gone(&one.way);
    assert!(two.send(&relay, b"voice", now).is_none());
    one.way = udp(4);
    assert!(one.join(&relay, now));
    assert!(two.reaches(&relay, &mut one, now));
    // A silent side's WebSocket is closed, too.
    one.way = Way::Socket(Arc::clone(&outbox));
    assert!(one.join(&relay, now));
    relay.tidy(now + SILENT);
    assert!(!outbox.drain(now, |_| true));
}

#[test]
fn random_datagrams_change_nothing() {
    let now = Instant::now();
    let relay = relay(now);
    let [mut one, mut two] = two(&relay, now);
    let mut word = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        word ^= word << 13;
        word ^= word >> 7;
        word ^= word << 17;
        word
    };
    let header = one.client.header();
    let mut room = [0; MAX_FRAME + 1];
    for turn in 0..100_000_u32 {
        let length = match turn % 3 {
            0 => usize::try_from(next()).unwrap_or(usize::MAX) % (room.len() + 1),
            _ => CONTROL,
        };
        for bytes in room[..length].chunks_mut(8) {
            bytes.copy_from_slice(&next().to_be_bytes()[..bytes.len()]);
        }
        if length >= HEADER && turn % 8 != 0 {
            room[..HEADER].copy_from_slice(&header);
            room[0] = 0xc1 + u8::try_from(turn % 3).unwrap();
        }
        // from a stranger, who knows the side's number all the same
        let turn = relay.take(&mut room[..length], &udp(666), now);
        assert!(matches!(turn, Turn::Nothing));
        // and from its own address, where a forged hello is still none
        room[0] = 0xc1;
        let turn = relay.take(&mut room[..length], &one.way, now);
        assert!(matches!(turn, Turn::Nothing));
    }
    assert!(one.reaches(&relay, &mut two, now));
    assert!(two.reaches(&relay, &mut one, now));
    let mut long = [0xc3; MAX_FRAME + 1];
    long[..HEADER].copy_from_slice(&header);
    assert!(matches!(
        relay.take(&mut long, &one.way, now),
        Turn::Nothing
    ));
    let longest = one.send(&relay, &[1; MAX_PACKET], now).unwrap();
    assert_eq!(longest.0.len(), MAX_FRAME);
}

#[test]
fn the_relay_is_off_until_it_has_its_addresses() {
    let now = Instant::now();
    let relay = CallRelay::default();
    assert!(!relay.is_on() && relay.listen().is_empty());
    assert!(asked(&relay, [ONE, TWO], CALL, now).unwrap().is_none());
    let wrong = |listen: &[&str], public: &[&str]| {
        let all = |texts: &[&str]| texts.iter().map(|text| address(text)).collect();
        let setting = CallRelaySetting {
            listen: all(listen),
            public: all(public),
        };
        assert!(!setting.valid(), "{setting:?}");
        assert_eq!(relay.begin(setting, now), Err(Error::Rejected));
    };
    wrong(&[], &[]);
    wrong(&[], &["203.0.113.1:3478"]);
    wrong(&["0.0.0.0:3478"], &[]);
    wrong(&["[::]:3478"], &["[::]:3478"]);
    wrong(&["0.0.0.0:3478"], &["203.0.113.1:0"]);
    wrong(&["192.0.2.1:1", "192.0.2.1:1"], &[]);
    wrong(
        &[
            "192.0.2.1:1",
            "192.0.2.1:2",
            "192.0.2.1:3",
            "192.0.2.1:4",
            "192.0.2.1:5",
        ],
        &[],
    );
    // Without the operator's word clients are told where it listens.
    let listen = vec![address("127.0.0.1:0")];
    let open = CallRelaySetting {
        listen,
        public: Vec::new(),
    };
    relay.begin(open.clone(), now).unwrap();
    assert_eq!(relay.begin(open, now), Err(Error::Conflict));
    assert_eq!(relay.begin(setting(), now), Err(Error::Conflict));
    relay.bound(address("127.0.0.1:4000"));
    relay.bound(address("127.0.0.1:4000"));
    let given = place(&relay, [ONE, TWO], CALL, now);
    assert_eq!(given.udp, [address("127.0.0.1:4000")]);
}
