//! A bound synthetic gateway implementing only the three HTTP replies needed
//! for an already allocated seat and one parked WebSocket. The public frame
//! proves a ticket opened a real data path before its issuer is withdrawn.
use base64::Engine as _;
use central_api::Token;
use sha1::{Digest as _, Sha1};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

pub(in crate::support) struct Gateway {
    pub origin: String,
    stop: Arc<AtomicBool>,
    sockets: Arc<AtomicUsize>,
    refusal: Arc<Mutex<Option<&'static str>>>,
    place: Arc<AtomicUsize>,
    job: Option<thread::JoinHandle<()>>,
}

impl Gateway {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let sockets = Arc::new(AtomicUsize::new(0));
        let running = Arc::clone(&stop);
        let opened = Arc::clone(&sockets);
        let refusal = Arc::new(Mutex::new(None));
        let refused = Arc::clone(&refusal);
        let place = Arc::new(AtomicUsize::new(0));
        let sits = Arc::clone(&place);
        let job = thread::spawn(move || {
            let bearer = Token::generate().unwrap().hex();
            let seat = Token::generate().unwrap().hex();
            let ticket = Token::generate().unwrap().hex();
            let mut parked = None;
            while !running.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((socket, peer)) => {
                        assert!(peer.ip().is_loopback());
                        let seat = refused.lock().unwrap().map_or(Ok(seat.as_str()), Err);
                        let seat = seat.map(|seat| (seat, sits.load(Ordering::Acquire)));
                        if let Some(client) = answer(socket, &bearer, seat, &ticket, &opened) {
                            assert!(parked.replace(client).is_none());
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("fixture accept failed: {error}"),
                }
            }
        });
        Self {
            origin,
            stop,
            sockets,
            refusal,
            place,
            job: Some(job),
        }
    }
    /// What a call for the seat is refused with instead of getting one.
    pub fn refuse(&self, body: Option<&'static str>) {
        *self.refusal.lock().unwrap() = body;
    }
    /// Which of the table's two seats the player has; the first unless said.
    pub fn seats(&self, seat: u8) {
        self.place.store(usize::from(seat), Ordering::Release);
    }
    pub fn sockets(&self) -> usize {
        self.sockets.load(Ordering::Acquire)
    }
}

impl Drop for Gateway {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(job) = self.job.take() {
            let result = job.join();
            if !thread::panicking() {
                assert!(result.is_ok());
            }
        }
    }
}

fn answer(
    mut socket: TcpStream,
    bearer: &str,
    seat: Result<(&str, usize), &str>,
    ticket: &str,
    sockets: &AtomicUsize,
) -> Option<TcpStream> {
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&socket);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut length = 0;
    let mut auth = None;
    let mut key = String::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).unwrap();
        if h.is_empty() || h == "\r\n" {
            break;
        }
        let (name, value) = h.trim_end().split_once(':').unwrap();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().unwrap();
        }
        if name.eq_ignore_ascii_case("authorization") {
            auth = Some(value.trim().to_owned());
        }
        if name.eq_ignore_ascii_case("sec-websocket-key") {
            value.trim().clone_into(&mut key);
        }
    }
    assert!(length <= 16_384);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let authorized =
        |expected| auth.as_deref().and_then(|v| v.strip_prefix("Bearer ")) == Some(expected);
    let reply = if line.starts_with("POST /auth/ranked/login ") {
        assert!(auth.is_none(), "unexpected forwarded credential");
        serde_json::json!({"token":bearer,"renew_in":60})
    } else if line.starts_with("POST /ranked/") {
        assert!(authorized(bearer));
        let (seat, place) = match seat {
            Ok(seat) => seat,
            Err(body) => {
                write!(
                    socket,
                    "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                return None;
            }
        };
        let received: serde_json::Value = serde_json::from_slice(&body).unwrap();
        serde_json::json!({"game_id":received["game"],"seat":place,"seat_token":seat})
    } else if line.starts_with("POST /ws-ticket ") {
        assert!(seat.is_ok_and(|(seat, _)| authorized(seat)));
        serde_json::json!({"ticket":ticket,"expires_in":15})
    } else {
        assert!(
            line.starts_with("GET /games/")
                && line.ends_with(&format!("?ticket={ticket}&protocol=70 HTTP/1.1\r\n"))
        );
        assert!(auth.is_none(), "unexpected forwarded credential");
        let challenge = Sha1::new()
            .chain_update(key.as_bytes())
            .chain_update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11")
            .finalize();
        let accept = base64::engine::general_purpose::STANDARD.encode(challenge);
        write!(socket,"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").unwrap();
        socket.write_all(b"\x82\x04seat").unwrap();
        sockets.fetch_add(1, Ordering::Release);
        // Keep this verified data path open while the control plane issues or
        // revokes another ticket. Central closes its upstream at revocation.
        return Some(socket);
    };
    let bytes = serde_json::to_vec(&reply).unwrap();
    write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
    socket.write_all(&bytes).unwrap();
    None
}
