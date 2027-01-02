use super::*;
use zeroize::Zeroizing;

const NUMBER: u64 = 0x0102_0304_0506_0708;

fn place() -> Place {
    Place {
        udp: vec!["192.0.2.1:3478".parse().unwrap()],
        socket: "/v1/call/relay".into(),
        number: NUMBER,
        secret: Token::from_secret_bytes(Zeroizing::new([7; 32])),
        join_seconds: 60,
    }
}

fn key() -> Key {
    Key::new(&place().secret)
}

fn said(frame: &[u8]) -> Said {
    let Some(Frame::Hello(NUMBER, hello)) = Frame::read(frame) else {
        panic!("a hello");
    };
    hello.proven(&key()).unwrap()
}

fn seen(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

/// Numbers that are the same in every run.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end as u64).unwrap()
    }
}

/// Both halves are built at different times, so the bytes may not change.
#[test]
fn the_frames_stay_as_they_are() {
    let mut side = Side::new(&place());
    let hello = side.hello();
    assert_eq!(hello[..HEADER], [0xc1, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(
        hello[HEADER..MAC - 1],
        [0, 0, 0, 0, 0, 0, 0, 1]
            .into_iter()
            .chain([0; 26])
            .collect::<Vec<u8>>()[..]
    );
    let mac = Hmac::<Sha256>::new_from_slice(&[7; 32]).unwrap();
    let mac = mac.chain_update(&hello[..44]).finalize().into_bytes();
    assert_eq!(hello[44..], mac[..16]);
    let reply = answer(
        &key(),
        NUMBER,
        said(&hello),
        (true, Some(seen("192.0.2.7:513"))),
        [9; 8],
    );
    assert_eq!(reply[..HEADER], [0xc2, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(
        reply[9..26],
        [0, 0, 0, 0, 0, 0, 0, 1, 9, 9, 9, 9, 9, 9, 9, 9, 1]
    );
    assert_eq!(
        reply[26..44],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 192, 0, 2, 7, 2, 1]
    );
    assert_eq!(hello.len(), reply.len());
    let mut room = [0; MAX_FRAME];
    let frame = side.wrap(b"voice", &mut room).unwrap();
    assert_eq!(frame, b"\xc3\x01\x02\x03\x04\x05\x06\x07\x08voice");
}

#[test]
fn a_side_joins_once_it_has_echoed_the_answer() {
    let mut side = Side::new(&place());
    let first = said(&side.hello());
    assert_eq!((first.counter, first.echo), (1, [0; 8]));
    let outside = Some(seen("[2001:db8::7]:40000"));
    let reply = answer(&key(), NUMBER, first, (false, outside), [5; 8]);
    assert_eq!(side.read(&reply), Some(Heard::Again { outside }));
    let second = said(&side.hello());
    assert_eq!((second.counter, second.echo), (2, [5; 8]));
    let reply = answer(&key(), NUMBER, second, (true, outside), [6; 8]);
    assert_eq!(side.read(&reply), Some(Heard::Joined { outside }));
    assert_eq!(said(&side.hello()).echo, [6; 8]);
    // Over the WebSocket there is no outside address.
    let third = Said {
        counter: 3,
        ..second
    };
    let reply = answer(&key(), NUMBER, third, (true, None), [6; 8]);
    assert_eq!(side.read(&reply), Some(Heard::Joined { outside: None }));
}

#[test]
fn an_answer_is_heard_once_and_only_to_a_hello() {
    let mut side = Side::new(&place());
    let (one, two) = (said(&side.hello()), said(&side.hello()));
    let reply = |said, joined, echo| answer(&key(), NUMBER, said, (joined, None), [echo; 8]);
    assert!(side.read(&reply(two, true, 2)).is_some());
    assert_eq!(side.read(&reply(two, true, 2)), None);
    assert_eq!(side.read(&reply(one, true, 1)), None);
    assert_eq!(side.read(&reply(one, false, 1)), None);
    let later = Said { counter: 3, ..two };
    assert_eq!(side.read(&reply(later, true, 3)), None);
    assert_eq!(said(&side.hello()).echo, [2; 8]);
}

/// Somebody on the way was faster with a copy of the hello and passes on what
/// they were answered.
#[test]
fn an_answer_to_a_copy_does_not_hide_the_real_one() {
    let mut side = Side::new(&place());
    let hello = said(&side.hello());
    let theirs = answer(&key(), NUMBER, hello, (false, None), [1; 8]);
    assert!(matches!(side.read(&theirs), Some(Heard::Again { .. })));
    assert_eq!(side.read(&theirs), None);
    let ours = answer(&key(), NUMBER, hello, (true, None), [2; 8]);
    assert!(matches!(side.read(&ours), Some(Heard::Joined { .. })));
    assert_eq!(said(&side.hello()).echo, [2; 8]);
}

#[test]
fn a_packet_arrives_as_it_was_sent() {
    let mut side = Side::new(&place());
    let mut room = [0; MAX_FRAME + 1];
    let longest = vec![3; MAX_PACKET];
    for datagram in [&b"x"[..], b"voice", &longest] {
        let mut frame = side.wrap(datagram, &mut room).unwrap().to_vec();
        assert_eq!(frame[..HEADER], side.header());
        assert_eq!(Frame::read(&frame), Some(Frame::Packet(NUMBER)));
        readdress(&mut frame, 9);
        assert_eq!(Frame::read(&frame), Some(Frame::Packet(9)));
        // That one is the other side's.
        assert_eq!(side.read(&frame), None);
        readdress(&mut frame, NUMBER);
        assert_eq!(side.read(&frame), Some(Heard::Packet(datagram)));
    }
    assert_eq!(side.wrap(b"", &mut room), None);
    assert_eq!(side.wrap(&vec![3; MAX_PACKET + 1], &mut room), None);
    assert_eq!(side.wrap(b"voice", &mut [0; HEADER + 4]), None);
    assert_eq!(side.read(&[PACKET; MAX_FRAME + 1]), None);
    let empty = side.header();
    assert_eq!(side.read(&empty), None);
    assert_eq!(Frame::read(&empty), None);
}

#[test]
fn a_client_may_use_one_socket_for_everything() {
    // What STUN, ZRTP, DTLS, TURN and RTP begin with (RFC 7983).
    for first in (0..=3).chain(16..=79).chain(128..=191) {
        assert!(![HELLO, ANSWER, PACKET].contains(&first));
    }
}

#[test]
fn nothing_forged_cut_or_changed_is_believed() {
    let mut side = Side::new(&place());
    let hello = side.hello();
    let reply = answer(
        &key(),
        NUMBER,
        said(&hello),
        (true, Some(seen("192.0.2.7:9"))),
        [9; 8],
    );
    let other = Key::new(&Token::from_secret_bytes(Zeroizing::new([8; 32])));
    let Some(Frame::Hello(_, read)) = Frame::read(&hello) else {
        panic!("a hello");
    };
    assert_eq!(read.proven(&other), None);
    for bit in 0..CONTROL * 8 {
        let turn = |frame: &[u8; CONTROL]| {
            let mut frame = *frame;
            frame[bit / 8] ^= 1 << (bit % 8);
            frame
        };
        let changed = turn(&hello);
        if let Some(Frame::Hello(_, read)) = Frame::read(&changed) {
            assert_eq!(read.proven(&key()), None, "{bit}");
        }
        let changed = turn(&reply);
        assert!(
            !matches!(
                side.read(&changed),
                Some(Heard::Joined { .. } | Heard::Again { .. })
            ),
            "{bit}"
        );
    }
    for length in 0..CONTROL {
        assert_eq!(Frame::read(&hello[..length]), None);
        assert_eq!(side.read(&reply[..length]), None);
    }
    let longer = [&hello[..], &[0]].concat();
    assert_eq!(Frame::read(&longer), None);
    // Neither kind passes for the other, although one key signs both.
    assert_eq!(side.read(&hello), None);
    assert_eq!(Frame::read(&reply), None);
    assert!(side.read(&reply).is_some());
}

#[test]
fn random_datagrams_are_nothing() {
    let (mut side, key, mut draw) = (Side::new(&place()), key(), Draw(0x2545_f491_4f6c_dd1d));
    let _ = side.hello();
    let mut room = [0; MAX_FRAME + 64];
    for turn in 0..300_000_u32 {
        let length = match turn % 4 {
            0 => draw.below(room.len()),
            1 => draw.below(CONTROL + 2),
            _ => CONTROL,
        };
        for bytes in room[..length].chunks_mut(8) {
            let word = draw.next().to_be_bytes();
            bytes.copy_from_slice(&word[..bytes.len()]);
        }
        // Most begin as a frame of this side does, or nothing would be read.
        if length >= HEADER && turn % 8 != 0 {
            let kind = [HELLO, ANSWER, PACKET][draw.below(3)];
            room[..HEADER].copy_from_slice(&header(kind, NUMBER));
        }
        let datagram = &room[..length];
        if let Some(Frame::Hello(_, hello)) = Frame::read(datagram) {
            assert_eq!(hello.proven(&key), None);
        }
        match side.read(datagram) {
            None => {}
            Some(Heard::Packet(packet)) => assert_eq!(packet, &datagram[HEADER..]),
            Some(heard) => panic!("{heard:?}"),
        }
    }
}

#[test]
fn a_place_keeps_its_secret_to_itself() {
    let place = place();
    assert!(format!("{place:?}").contains("Token([REDACTED])"));
    let text = crate::encode(&place).unwrap();
    let read: Place = crate::decode(&text).unwrap();
    assert_eq!(read.udp, place.udp);
    assert_eq!(read.secret.digest(), place.secret.digest());
    let wide = Place {
        number: u64::MAX,
        ..read
    };
    let text = crate::encode(&wide).unwrap();
    assert_eq!(crate::decode::<Place>(&text).unwrap().number, u64::MAX);
}
