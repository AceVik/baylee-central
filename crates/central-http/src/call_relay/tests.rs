//! Two sides over real loopback sockets, and the WebSocket over a pipe.
use super::*;
use central_api::call::relay::{HEADER, Heard, MAX_PACKET, Side};
use central_identity::{CALL_RATE, CALL_WAITING, CallAsked, CallRelaySetting};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, ReadHalf, WriteHalf},
    sync::watch,
};

mod load;

const ONE: [u8; 16] = [1; 16];
const TWO: [u8; 16] = [2; 16];
const CALL: [u8; 16] = [9; 16];
/// How long a test waits for what does not come.
const QUIET: Duration = Duration::from_millis(100);
/// What a WebSocket has to join, here.
const JOIN: Duration = Duration::from_millis(300);

fn running(listen: &[&str]) -> Running {
    let relay = CallRelay::default();
    let setting = CallRelaySetting {
        listen: listen.iter().map(|text| text.parse().unwrap()).collect(),
        public: Vec::new(),
    };
    relay.begin(setting, Instant::now()).unwrap();
    Running::start(Arc::new(relay))
}

/// One side's client.
struct End {
    side: Side,
    socket: UdpSocket,
    to: SocketAddr,
}

fn side(relay: &CallRelay, [own, other]: [[u8; 16]; 2]) -> (Side, Vec<SocketAddr>) {
    let asked = CallAsked {
        own,
        other,
        call: CALL,
        session: [own[0]; 32],
        parted: relay.parted(),
    };
    let place = relay.ask(&asked, Instant::now()).unwrap().unwrap();
    (Side::new(&place), place.udp)
}

fn socket() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    socket
}

impl End {
    fn new(relay: &CallRelay, pair: [[u8; 16]; 2]) -> Self {
        let (side, told) = side(relay, pair);
        let to = told[0];
        let socket = socket();
        let mut end = Self { side, socket, to };
        end.join();
        end
    }

    fn join(&mut self) {
        let here = Some(self.socket.local_addr().unwrap());
        assert_eq!(self.hello(), (false, here));
        assert_eq!(self.hello(), (true, here));
    }

    fn hello(&mut self) -> (bool, Option<SocketAddr>) {
        let hello = self.side.hello();
        self.socket.send_to(&hello, self.to).unwrap();
        let mut room = [0; MAX_FRAME];
        let (length, from) = self.socket.recv_from(&mut room).unwrap();
        assert_eq!((length, from), (hello.len(), self.to));
        match self.side.read(&room[..length]).unwrap() {
            Heard::Joined { outside } => (true, outside),
            Heard::Again { outside } => (false, outside),
            Heard::Packet(_) => panic!("an answer"),
        }
    }

    fn send(&self, bytes: &[u8]) {
        let mut room = [0; MAX_FRAME];
        let frame = self.side.wrap(bytes, &mut room).unwrap();
        self.socket.send_to(frame, self.to).unwrap();
    }

    fn hears(&mut self) -> Vec<u8> {
        let mut room = [0; MAX_FRAME];
        let length = self.socket.recv(&mut room).unwrap();
        let Some(Heard::Packet(bytes)) = self.side.read(&room[..length]) else {
            panic!("a packet");
        };
        bytes.to_vec()
    }

    fn quiet(&self) {
        self.socket.set_read_timeout(Some(QUIET)).unwrap();
        assert!(self.socket.recv(&mut [0; 1]).is_err());
        self.socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
    }
}

#[test]
fn two_sides_talk_over_udp() {
    let running = running(&["127.0.0.1:0"]);
    let relay = &running.ports.relay;
    let mut one = End::new(relay, [ONE, TWO]);
    let mut two = End::new(relay, [TWO, ONE]);
    let longest = vec![7; MAX_PACKET];
    for bytes in [&b"hello"[..], &longest, b"x"] {
        one.send(bytes);
        assert_eq!(two.hears(), bytes);
        two.send(bytes);
        assert_eq!(one.hears(), bytes);
    }
    // one goes to another network
    one.socket = socket();
    one.send(b"too early");
    two.quiet();
    one.join();
    two.send(b"there you are");
    assert_eq!(one.hears(), b"there you are");
    one.send(b"yes");
    assert_eq!(two.hears(), b"yes");
    // strangers, and what is too long or nothing, are not answered
    let stranger = socket();
    let mut long = vec![0xc3; MAX_FRAME + 400];
    long[..HEADER].copy_from_slice(&one.side.header());
    for bytes in [&b""[..], b"\xc1", &[0xc1; 60], &long, &long[..50]] {
        stranger.send_to(bytes, one.to).unwrap();
    }
    one.socket.send_to(&long, one.to).unwrap();
    two.quiet();
    stranger
        .set_read_timeout(Some(QUIET))
        .and_then(|()| stranger.recv(&mut [0; 1]))
        .unwrap_err();
    // and with the friendship the call is over
    relay.part(ONE, TWO);
    one.send(b"nothing");
    two.quiet();
}

#[test]
fn the_two_may_use_different_addresses_of_the_relay() {
    let running = running(&["127.0.0.1:0", "127.0.0.1:0"]);
    let relay = &running.ports.relay;
    let mut one = End::new(relay, [ONE, TWO]);
    let (side, told) = side(relay, [TWO, ONE]);
    assert_eq!(told.len(), 2);
    assert_ne!(told[0], told[1]);
    let mut two = End {
        side,
        socket: socket(),
        to: told[1],
    };
    two.join();
    one.send(b"across");
    // `hello` and this both check that it came from the address asked.
    assert_eq!(two.hears(), b"across");
    two.send(b"back");
    assert_eq!(one.hears(), b"back");
}

#[tokio::test]
async fn the_addresses_are_free_after_the_end() {
    let running = running(&["127.0.0.1:0"]);
    let mut one = End::new(&running.ports.relay, [ONE, TWO]);
    let _ = one.hello();
    running.stop().await;
    assert!(UdpSocket::bind(one.to).is_ok());
}

#[test]
fn an_address_that_is_taken_is_had_later() {
    let taken = socket();
    let address = taken.local_addr().unwrap();
    let running = running(&[&address.to_string()]);
    let (_, told) = side(&running.ports.relay, [ONE, TWO]);
    assert!(told.is_empty(), "nobody is sent there yet");
    drop(taken);
    let end = Instant::now() + Duration::from_secs(10);
    while running.ports.sockets[0].get().is_none() {
        assert!(Instant::now() < end);
        // The thread tries again each time it is woken. Once may not do:
        // the address is free for everybody on this machine.
        running.threads[0].thread().unpark();
        thread::sleep(Duration::from_millis(5));
    }
    End::new(&running.ports.relay, [ONE, TWO]);
}

/// A client at the other end of a pipe.
struct Web {
    side: Side,
    reader: ReadHalf<DuplexStream>,
    writer: WriteHalf<DuplexStream>,
    stop: watch::Sender<bool>,
    served: tokio::task::JoinHandle<()>,
}

fn message(opcode: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | opcode];
    if bytes.len() <= 125 {
        out.push(0x80 + u8::try_from(bytes.len()).unwrap());
    } else {
        out.push(0xfe);
        out.extend(u16::try_from(bytes.len()).unwrap().to_be_bytes());
    }
    let mask = [1, 2, 3, 4];
    out.extend(mask);
    out.extend(bytes.iter().zip(mask.iter().cycle()).map(|(a, b)| a ^ b));
    out
}

impl Web {
    fn dial(running: &Running, pair: [[u8; 16]; 2], pipe: usize) -> Self {
        let (side, _) = side(&running.ports.relay, pair);
        let (near, far) = tokio::io::duplex(pipe);
        let (stop, stopped) = watch::channel(false);
        let ports = running.ports();
        let served = tokio::spawn(async move {
            let client = tokio::io::split(far);
            super::socket::serve(&ports, client, stopped, JOIN).await;
        });
        let (reader, writer) = tokio::io::split(near);
        Self {
            side,
            reader,
            writer,
            stop,
            served,
        }
    }

    async fn say(&mut self, opcode: u8, bytes: &[u8]) {
        let message = message(opcode, bytes);
        self.writer.write_all(&message).await.unwrap();
    }

    async fn hear(&mut self) -> (u8, Vec<u8>) {
        let first = self.reader.read_u8().await.unwrap();
        let length = match self.reader.read_u8().await.unwrap() {
            126 => usize::from(self.reader.read_u16().await.unwrap()),
            short => usize::from(short),
        };
        let mut bytes = vec![0; length];
        self.reader.read_exact(&mut bytes).await.unwrap();
        (first, bytes)
    }

    async fn hello(&mut self) -> bool {
        let hello = self.side.hello();
        self.say(2, &hello).await;
        let (opcode, answer) = self.hear().await;
        assert_eq!((opcode, answer.len()), (0x82, hello.len()));
        match self.side.read(&answer).unwrap() {
            Heard::Joined { outside: None } => true,
            Heard::Again { outside: None } => false,
            heard => panic!("{heard:?}"),
        }
    }

    async fn join(&mut self) {
        assert!(!self.hello().await);
        assert!(self.hello().await);
    }

    async fn send(&mut self, bytes: &[u8]) {
        let mut room = [0; MAX_FRAME];
        let frame = self.side.wrap(bytes, &mut room).unwrap().to_vec();
        self.say(2, &frame).await;
    }

    async fn packet(&mut self) -> Vec<u8> {
        let (opcode, frame) = self.hear().await;
        assert_eq!(opcode, 0x82);
        let Some(Heard::Packet(bytes)) = self.side.read(&frame) else {
            panic!("a packet");
        };
        bytes.to_vec()
    }

    /// The close it is told, and that nothing of it is left.
    async fn closed(mut self) -> u16 {
        let (opcode, code) = self.hear().await;
        assert_eq!(opcode, 0x88);
        assert_eq!(self.reader.read(&mut [0; 1]).await.unwrap(), 0);
        self.served.await.unwrap();
        u16::from_be_bytes(code.try_into().unwrap())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_side_may_be_on_udp_and_the_other_on_the_websocket() {
    let running = running(&["127.0.0.1:0"]);
    let mut web = Web::dial(&running, [ONE, TWO], 1 << 16);
    web.join().await;
    let mut udp = End::new(&running.ports.relay, [TWO, ONE]);
    for bytes in [&b"voice"[..], &[5; MAX_PACKET], &[6; 117], &[6; 116]] {
        web.send(bytes).await;
        assert_eq!(udp.hears(), bytes);
        udp.send(bytes);
        assert_eq!(web.packet().await, bytes);
    }
    web.say(9, b"there?").await;
    assert_eq!(web.hear().await, (0x8a, b"there?".to_vec()));
    // Both on the WebSocket.
    let (side, _) = side(&running.ports.relay, [TWO, ONE]);
    let mut other = Web::dial(&running, [TWO, ONE], 1 << 16);
    drop(side);
    other.join().await;
    web.send(b"both").await;
    assert_eq!(other.packet().await, b"both");
    // It closes, and its side goes on by UDP.
    web.say(8, &1000_u16.to_be_bytes()).await;
    let Web { side, .. } = {
        let (opcode, _) = web.hear().await;
        assert_eq!(opcode, 0x88);
        web
    };
    let mut one = End {
        side,
        socket: socket(),
        to: udp.to,
    };
    one.hello();
    assert!(one.hello().0);
    other.send(b"still there").await;
    assert_eq!(one.hears(), b"still there");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_side_that_goes_elsewhere_leaves_its_websocket() {
    let running = running(&["127.0.0.1:0"]);
    let mut web = Web::dial(&running, [ONE, TWO], 1 << 16);
    web.join().await;
    let again = Web::dial(&running, [ONE, TWO], 1 << 16);
    assert_eq!(web.closed().await, 1000);
    again.stop.send(true).unwrap();
    assert_eq!(again.closed().await, 1001);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn who_does_not_join_or_speaks_wrongly_is_let_go() {
    let running = running(&["127.0.0.1:0"]);
    let web = Web::dial(&running, [ONE, TWO], 1 << 16);
    assert_eq!(web.closed().await, 1008);
    // packets and forged hellos are no hello that holds
    let mut web = Web::dial(&running, [ONE, TWO], 1 << 16);
    web.send(b"voice").await;
    web.say(2, &[0xc1; 60]).await;
    web.say(2, b"").await;
    assert_eq!(web.closed().await, 1008);
    let long = message(2, &[0xc3; MAX_FRAME + 1]);
    let (text, piece) = (message(1, b"text"), [&[0x02, 0x81][..], &[0; 5]].concat());
    let (bare, longer) = (
        [0x82, 1, 7].to_vec(),
        [&[0x82, 0xff][..], &[0; 12]].concat(),
    );
    for (wrong, code) in [
        (long, 1008),
        (longer, 1008),
        (text, 1003),
        (piece, 1003),
        (bare, 1002),
        (vec![0xc2, 0x80], 1002),
        (vec![0x89, 0xfe, 0, 0], 1008),
    ] {
        let mut web = Web::dial(&running, [ONE, TWO], 1 << 16);
        web.writer.write_all(&wrong).await.unwrap();
        assert_eq!(web.closed().await, code, "{wrong:?}");
    }
    // one that hangs up without a word is gone as well
    let web = Web::dial(&running, [ONE, TWO], 1 << 16);
    let Web { served, .. } = web;
    served.await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_in_pieces_and_in_a_row_are_read() {
    let running = running(&["127.0.0.1:0"]);
    let mut web = Web::dial(&running, [ONE, TWO], 1 << 20);
    web.join().await;
    let mut udp = End::new(&running.ports.relay, [TWO, ONE]);
    let mut room = [0; MAX_FRAME];
    let mut all = Vec::new();
    for number in 0..100_u8 {
        let bytes = vec![number; 1 + usize::from(number) * 14];
        all.extend(message(2, web.side.wrap(&bytes, &mut room).unwrap()));
    }
    let mut left = &all[..];
    for step in [1, 2, 3, 5, 700, 1, 1, 4_096].into_iter().cycle() {
        let (now, later) = left.split_at(step.min(left.len()));
        web.writer.write_all(now).await.unwrap();
        tokio::task::yield_now().await;
        left = later;
        if left.is_empty() {
            break;
        }
    }
    for number in 0..100_u8 {
        assert_eq!(udp.hears(), vec![number; 1 + usize::from(number) * 14]);
    }
}

/// The reader takes nothing for a while: the other side notices nothing, no
/// more than the outbox's frames wait, and what comes then is the newest.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_websocket_loses_the_oldest() {
    let running = running(&["127.0.0.1:0"]);
    let mut web = Web::dial(&running, [ONE, TWO], 4_096);
    web.join().await;
    let mut other = Web::dial(&running, [TWO, ONE], 1 << 16);
    other.join().await;
    for number in 0..1_000_u16 {
        other
            .send(&[&number.to_be_bytes()[..], &[0; 500]].concat())
            .await;
    }
    assert!(other.hello().await);
    let mut got = Vec::new();
    while got.last() != Some(&999) {
        let packet = tokio::time::timeout(Duration::from_secs(5), web.packet());
        let packet = packet.await.unwrap();
        got.push(u16::from_be_bytes([packet[0], packet[1]]));
    }
    assert!(got.is_sorted());
    // the outbox's, what was being written and what was in the pipe
    let most = CALL_WAITING + 2 * (1 << 14) / 500 + 4_096 / 500;
    assert!(got.len() <= most, "{}", got.len());
    assert!(web.hello().await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_sends_more_than_the_limit() {
    let running = running(&["127.0.0.1:0"]);
    let mut web = Web::dial(&running, [ONE, TWO], 1 << 20);
    web.join().await;
    let udp = End::new(&running.ports.relay, [TWO, ONE]);
    // Three seconds' worth at once; the receiver counts what comes of it.
    let packet = [0; 1_191];
    let sent = 3 * CALL_RATE as usize / 1_200;
    let begun = Instant::now();
    let counting = thread::spawn(move || {
        udp.socket
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let mut count = 0;
        while udp.socket.recv(&mut [0; MAX_FRAME]).is_ok() {
            count += 1;
        }
        count
    });
    for _ in 0..sent {
        web.send(&packet).await;
    }
    web.hello().await;
    let over = usize::try_from(begun.elapsed().as_millis()).unwrap();
    let count: usize = counting.join().unwrap();
    let most = (1_000_000 + over * CALL_RATE as usize / 1_000) / 1_200 + 1;
    assert!(count <= most, "{count} of {most}");
    assert!(count >= 400, "{count}");
}
