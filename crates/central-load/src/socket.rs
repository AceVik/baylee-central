//! The native push socket (`GET /v1/ws`, `docs/website/push-socket.md`) as the
//! Baylee client holds it: opened with the session's bearer, every server
//! frame read (`ready`, `presence`, `table`, `social`, `chat`), the server's
//! pings answered, and closed with 1000 when the player leaves.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use base64::Engine as _;
use central_api::Error;
use sha1::Digest as _;

use crate::http::NATIVE_HOST;
use crate::tally::Tally;

/// RFC 6455's GUID for the accept key.
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const TEXT: u8 = 0x1;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;

/// An open socket's reader, and the flag that asks it to close.
pub struct Socket {
    stop: Arc<AtomicBool>,
    reader: JoinHandle<()>,
}

impl Socket {
    /// Dials the socket as `place` with `bearer` and reads it on a thread of
    /// its own until [`Socket::close`].
    ///
    /// # Errors
    /// `Unavailable` when the listener cannot be reached, `Rejected` when it
    /// refuses the upgrade.
    pub fn open(
        address: SocketAddr,
        place: &str,
        bearer: &str,
        tally: Arc<Tally>,
    ) -> Result<Self, Error> {
        let started = Instant::now();
        let opened = handshake(address, place, bearer);
        tally.timed("ws/open", started, opened.as_ref().err());
        let (stream, rest) = opened?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let reader = thread::spawn(move || read(stream, rest, &flag, &tally));
        Ok(Self { stop, reader })
    }

    /// Closes the socket with 1000 and waits for its reader.
    pub fn close(self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.reader.join();
    }
}

fn handshake(
    address: SocketAddr,
    place: &str,
    bearer: &str,
) -> Result<(TcpStream, Vec<u8>), Error> {
    let mut nonce = [0_u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| Error::Unavailable)?;
    let engine = base64::engine::general_purpose::STANDARD;
    let key = engine.encode(nonce);
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|_| Error::Unavailable)?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let head = format!(
        "GET /v1/ws HTTP/1.1\r\nHost: {NATIVE_HOST}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: {bearer}\r\nX-Forwarded-For: {place}\r\n\r\n"
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|_| Error::Unavailable)?;
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 2048];
    let end = loop {
        if let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break end;
        }
        if buffer.len() > 8192 {
            return Err(Error::Rejected);
        }
        let n = stream.read(&mut chunk).map_err(|_| Error::Unavailable)?;
        if n == 0 {
            return Err(Error::Unavailable);
        }
        buffer.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buffer[..end]).into_owned();
    let status = head.split_whitespace().nth(1).unwrap_or_default();
    if status != "101" {
        return Err(match status {
            "429" => Error::Busy,
            "403" => Error::TermsRequired,
            "503" => Error::Unavailable,
            _ => Error::Rejected,
        });
    }
    let expected = engine.encode(
        sha1::Sha1::new()
            .chain_update(key)
            .chain_update(GUID)
            .finalize(),
    );
    let accepted = head.lines().any(|line| {
        line.split_once(':').is_some_and(|(name, value)| {
            name.eq_ignore_ascii_case("sec-websocket-accept") && value.trim() == expected
        })
    });
    if !accepted {
        return Err(Error::Rejected);
    }
    Ok((stream, buffer.split_off(end + 4)))
}

/// A client frame: always masked (RFC 6455 §5.3), short payloads only.
fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut mask = [0_u8; 4];
    let _ = getrandom::fill(&mut mask);
    let len = u8::try_from(payload.len()).unwrap_or(125).min(125);
    let mut out = Vec::with_capacity(6 + payload.len());
    out.push(0x80 | opcode);
    out.push(0x80 | len);
    out.extend_from_slice(&mask);
    out.extend(
        payload
            .iter()
            .take(usize::from(len))
            .enumerate()
            .map(|(i, b)| b ^ mask[i % 4]),
    );
    out
}

/// One whole server frame at the start of `buffer`: its opcode, its payload
/// and its length in the buffer, or `None` until it has arrived.
fn parse(buffer: &[u8]) -> Option<(u8, Vec<u8>, usize)> {
    let (&first, &second) = (buffer.first()?, buffer.get(1)?);
    let short = usize::from(second & 0x7f);
    let (len, start): (usize, usize) = match short {
        126 => (
            usize::from(u16::from_be_bytes([*buffer.get(2)?, *buffer.get(3)?])),
            4,
        ),
        127 => {
            let bytes: [u8; 8] = buffer.get(2..10)?.try_into().ok()?;
            (usize::try_from(u64::from_be_bytes(bytes)).ok()?, 10)
        }
        n => (n, 2),
    };
    let payload = buffer.get(start..start.checked_add(len)?)?;
    Some((first & 0x0f, payload.to_vec(), start + len))
}

/// The event a text frame names (`{"event":"presence",...}`).
fn event(payload: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(payload)
        .ok()
        .and_then(|v| v.get("event").and_then(|e| e.as_str()).map(str::to_owned))
        .unwrap_or_else(|| "unknown".into())
}

fn read(mut stream: TcpStream, mut buffer: Vec<u8>, stop: &AtomicBool, tally: &Tally) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut closing: Option<Instant> = None;
    let mut chunk = [0_u8; 4096];
    loop {
        while let Some((opcode, payload, used)) = parse(&buffer) {
            buffer.drain(..used);
            match opcode {
                TEXT => tally.timed(&format!("ws/{}", event(&payload)), Instant::now(), None),
                PING => {
                    let _ = stream.write_all(&frame(PONG, &payload));
                }
                CLOSE => {
                    if closing.is_none() {
                        let _ = stream.write_all(&frame(CLOSE, &payload));
                    }
                    return;
                }
                _ => {}
            }
        }
        if stop.load(Ordering::Acquire) && closing.is_none() {
            let _ = stream.write_all(&frame(CLOSE, &1000_u16.to_be_bytes()));
            closing = Some(Instant::now());
        }
        if closing.is_some_and(|at| at.elapsed() > Duration::from_secs(5)) {
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_frames_are_masked_and_server_frames_read_whole() {
        let out = frame(PONG, b"abc");
        assert_eq!(out[0], 0x80 | PONG);
        assert_eq!(out[1], 0x80 | 3);
        let mask = &out[2..6];
        let clear: Vec<u8> = out[6..]
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ mask[i % 4])
            .collect();
        assert_eq!(clear, b"abc");
        let server = [0x81, 5, b'h', b'e', b'l', b'l', b'o', 0x89];
        assert_eq!(parse(&server), Some((TEXT, b"hello".to_vec(), 7)));
        assert_eq!(parse(&server[..4]), None);
        let mut long = vec![0x81, 126, 0x01, 0x00];
        long.extend(std::iter::repeat_n(b'x', 256));
        assert_eq!(parse(&long).map(|(_, p, n)| (p.len(), n)), Some((256, 260)));
        assert_eq!(event(br#"{"event":"ready","tables":true}"#), "ready");
    }
}
