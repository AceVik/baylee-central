//! How much one thread of the relay carries and how long a datagram takes
//! through it. Not a check but a measurement, for a quiet Linux machine:
//!
//! ```sh
//! cargo test --release -p central-http --lib call_relay::tests::load -- --ignored --nocapture
//! ```
use super::*;
use std::sync::Barrier;

/// A picture's datagram, and how many of them a side may send in a second.
const SIZE: usize = 1_200;
const A_SECOND: u32 = CALL_RATE / 1_200;
/// Sides send what they have every so often, as a client paces a picture.
const BEAT: Duration = Duration::from_millis(5);
const LENGTH: Duration = Duration::from_secs(10);

/// One call's two sockets, told where to send and what goes in front.
type Pair = [(UdpSocket, SocketAddr, [u8; HEADER]); 2];

/// The delays in microseconds: half are below the first, 99 of 100 below the
/// second, and the longest.
fn summary(mut delays: Vec<u64>) -> String {
    delays.sort_unstable();
    let at = |part: usize| {
        let place = (delays.len() * part / 1_000).min(delays.len() - 1);
        f64::from(u32::try_from(delays[place]).unwrap_or(u32::MAX)) / 1_000.0
    };
    format!(
        "{} datagrams, p50 {:.1} µs, p99 {:.1} µs, p99.9 {:.1} µs, longest {:.1} µs",
        delays.len(),
        at(500),
        at(990),
        at(999),
        at(1_000)
    )
}

fn nanos(begun: Instant) -> u64 {
    u64::try_from(begun.elapsed().as_nanos()).unwrap()
}

/// Both sides of every pair send at the full rate; the delay of each datagram
/// that arrived, and how many were sent.
fn talk(pairs: Vec<Pair>) -> (Vec<u64>, usize) {
    let begun = Instant::now();
    let sides = pairs.len() * 2;
    let start = Arc::new(Barrier::new(sides));
    let mut sending = Vec::new();
    let mut hearing = Vec::new();
    for (place, (socket, to, header)) in pairs.into_iter().flatten().enumerate() {
        let ear = socket.try_clone().unwrap();
        ear.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        hearing.push(thread::spawn(move || {
            let mut room = [0; MAX_FRAME];
            let mut delays = Vec::new();
            while ear.recv(&mut room).is_ok() {
                let sent = u64::from_be_bytes(room[HEADER..HEADER + 8].try_into().unwrap());
                delays.push(nanos(begun) - sent);
            }
            delays
        }));
        let start = Arc::clone(&start);
        sending.push(thread::spawn(move || {
            let mut frame = [0; SIZE];
            frame[..HEADER].copy_from_slice(&header);
            start.wait();
            // Not all in the same moment.
            thread::sleep(BEAT * u32::try_from(place).unwrap() / u32::try_from(sides).unwrap());
            let first = Instant::now();
            let mut sent = 0;
            while first.elapsed() < LENGTH {
                while sent < first.elapsed().as_millis() * u128::from(A_SECOND) / 1_000 {
                    frame[HEADER..HEADER + 8].copy_from_slice(&nanos(begun).to_be_bytes());
                    socket.send_to(&frame, to).unwrap();
                    sent += 1;
                }
                thread::sleep(BEAT);
            }
            usize::try_from(sent).unwrap()
        }));
    }
    let sent = sending.into_iter().map(|side| side.join().unwrap()).sum();
    let delays = hearing.into_iter().flat_map(|side| side.join().unwrap());
    (delays.collect(), sent)
}

/// How long the relay's thread has worked and how long it was ready but had no
/// core, in nanoseconds.
fn worked() -> [u64; 2] {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap();
    let relay = tasks.map(|task| task.unwrap().path()).find(|task| {
        std::fs::read_to_string(task.join("comm")).is_ok_and(|name| name == "call-relay-0\n")
    });
    let times = std::fs::read_to_string(relay.unwrap().join("schedstat")).unwrap();
    let mut times = times.split(' ').map(|time| time.parse().unwrap());
    [times.next().unwrap(), times.next().unwrap()]
}

fn relayed(relay: &CallRelay, calls: u8) -> Vec<Pair> {
    let call = |number: u8| {
        let pair = [[number * 2; 16], [number * 2 + 1; 16]];
        let sides = [End::new(relay, pair), End::new(relay, [pair[1], pair[0]])];
        sides.map(|end| (end.socket, end.to, end.side.header()))
    };
    (0..calls).map(call).collect()
}

fn direct(calls: u8) -> Vec<Pair> {
    let call = |_| {
        let (one, two) = (socket(), socket());
        let to = [two.local_addr().unwrap(), one.local_addr().unwrap()];
        [(one, to[0], [0; HEADER]), (two, to[1], [0; HEADER])]
    };
    (0..calls).map(call).collect()
}

#[test]
#[ignore = "a measurement"]
fn udp() {
    for calls in [1, 10, 50] {
        let (delays, _) = talk(direct(calls));
        println!("{calls} calls, no relay: {}", summary(delays));
        let running = running(&["127.0.0.1:0"]);
        let pairs = relayed(&running.ports.relay, calls);
        let before = worked();
        let (delays, sent) = talk(pairs);
        let (after, lost) = (worked(), sent - delays.len());
        let [worked, waited] = [0, 1].map(|time| after[time] - before[time]);
        let each = worked / u64::try_from(sent).unwrap();
        println!("{calls} calls, relayed: {}, {lost} lost", summary(delays));
        println!(
            "  the thread worked {} ms of {} ms, and waited {} ms for a core: {each} ns a datagram, {} a second on one core",
            worked / 1_000_000,
            LENGTH.as_millis(),
            waited / 1_000_000,
            1_000_000_000 / each
        );
    }
}

/// The same from UDP to a WebSocket, over TCP as behind the proxy.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a measurement"]
async fn websocket() {
    let running = running(&["127.0.0.1:0"]);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let near = tokio::net::TcpStream::connect(address).await.unwrap();
    let (far, _) = listener.accept().await.unwrap();
    near.set_nodelay(true).unwrap();
    far.set_nodelay(true).unwrap();
    let (_stop, stopped) = watch::channel(false);
    let ports = running.ports();
    tokio::spawn(async move {
        super::super::socket::serve(&ports, far.into_split(), stopped, JOIN).await;
    });
    let (mut side, _) = side(&running.ports.relay, [ONE, TWO]);
    let (reader, mut writer) = near.into_split();
    let mut reader = tokio::io::BufReader::with_capacity(1 << 16, reader);
    let mut room = [0; MAX_FRAME];
    for _ in 0..2 {
        let hello = message(2, &side.hello());
        writer.write_all(&hello).await.unwrap();
        reader.read_exact(&mut room[..62]).await.unwrap();
        side.read(&room[2..62]).unwrap();
    }
    let udp = End::new(&running.ports.relay, [TWO, ONE]);
    let begun = Instant::now();
    let header = udp.side.header();
    let sending = thread::spawn(move || {
        let mut frame = [0; SIZE];
        frame[..HEADER].copy_from_slice(&header);
        while begun.elapsed() < LENGTH {
            for _ in 0..3 {
                frame[HEADER..HEADER + 8].copy_from_slice(&nanos(begun).to_be_bytes());
                udp.socket.send_to(&frame, udp.to).unwrap();
            }
            thread::sleep(BEAT);
        }
    });
    let mut delays = Vec::new();
    let whole = 4 + SIZE;
    let wait = Duration::from_secs(1);
    while let Ok(read) = tokio::time::timeout(wait, reader.read_exact(&mut room[..whole])).await {
        read.unwrap();
        let sent = room[4 + HEADER..][..8].try_into().unwrap();
        delays.push(nanos(begun) - u64::from_be_bytes(sent));
    }
    sending.join().unwrap();
    println!("1 call, UDP to WebSocket: {}", summary(delays));
}
