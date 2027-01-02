//! The call relay's WebSocket, for networks that let no UDP through: one
//! binary message is one datagram, both ways. It opens without a credential,
//! as the datagrams do; who has said no hello that holds within
//! [`JOIN_TIME`] is let go. Its budgets are those of every socket of this
//! listener (`ws.rs`).
use super::Ports;
use crate::{
    in_flight::Client,
    native::failure,
    ws::{
        self,
        frame::{self, Code},
    },
};
use axum::{
    extract::Request,
    http::{StatusCode, header},
    response::{IntoResponse as _, Response},
};
use central_api::{Error, call::relay::MAX_FRAME};
use central_identity::{CALL_ROOMS, Outbox, Outgoing, Way};
use hyper_util::rt::TokioIo;
use std::{
    io,
    ops::Range,
    pin::pin,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    sync::{Semaphore, watch},
    time::timeout,
};

/// Both sides of every call, and some that only just dial or close. Each
/// holds its outbox's memory.
static SLOTS: Semaphore = Semaphore::const_new(2 * CALL_ROOMS + 28);
/// How long a new one has to take the upgrade, and then to join.
const JOIN_TIME: Duration = Duration::from_secs(3);
/// How long one write may take. The outbox drops what is late long before,
/// so this ends only a connection that is dead.
const WRITE_TIME: Duration = Duration::from_secs(10);
/// How long a close may take to be written.
const LINGER: Duration = Duration::from_secs(1);
/// What is read and written at once: some ten packets.
const ROOM: usize = 16 * 1024;
/// A message's head from a client: two bytes, a longer length and the mask.
const HEAD: usize = 2 + 2 + 4;
const _: () = assert!(HEAD + MAX_FRAME < ROOM);

const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xa;

/// `GET /v1/call/relay` from `from`; not found while the relay is off.
pub(crate) fn dial(ports: Option<Arc<Ports>>, from: Option<Client>, request: Request) -> Response {
    let Some(ports) = ports else {
        return (StatusCode::NOT_FOUND, "not found\n").into_response();
    };
    let headers = request.headers();
    if request.uri().query().is_some()
        || headers.contains_key(header::COOKIE)
        || headers.contains_key(header::AUTHORIZATION)
    {
        return (StatusCode::BAD_REQUEST, "invalid request\n").into_response();
    }
    let opening = match ws::Opening::admit(&request, from) {
        Ok(opening) => opening,
        Err(refusal) => return refusal.into_response(),
    };
    let Ok(slot) = SLOTS.try_acquire() else {
        return failure(Error::Busy);
    };
    opening.start(request, move |place, upgraded, stop| async move {
        let (_place, _slot) = (place, slot);
        if let Ok(Ok(upgraded)) = timeout(JOIN_TIME, upgraded).await {
            let (reader, writer) = tokio::io::split(TokioIo::new(upgraded));
            serve(&ports, (reader, writer), stop, JOIN_TIME).await;
        }
    })
}

/// One WebSocket, to its end; it has `time` to join.
pub(super) async fn serve(
    ports: &Ports,
    (reader, writer): (impl AsyncRead + Unpin, impl AsyncWrite + Unpin),
    mut stop: watch::Receiver<bool>,
    time: Duration,
) {
    let outbox = Outbox::new(Instant::now());
    let way = Way::Socket(Arc::clone(&outbox));
    let mut writing = pin!(write(&outbox, writer));
    let (code, written) = tokio::select! {
        code = read(ports, (&way, &outbox), reader, time) => (code, None),
        // The side is elsewhere, silent or gone; or nothing can be written.
        written = &mut writing => (Code::NORMAL, Some(written)),
        _ = stop.changed() => (Code::GOING_AWAY, None),
    };
    ports.relay.gone(&way);
    outbox.close();
    let _ = timeout(LINGER, async {
        // What is being written is finished first: a close in the middle of
        // a message would be none.
        let mut writer = match written {
            Some(written) => written?,
            None => writing.await?,
        };
        writer.write_all(&frame::close(code)).await?;
        writer.shutdown().await
    })
    .await;
}

/// Writes what the outbox holds until it is closed.
async fn write<W: AsyncWrite + Unpin>(outbox: &Outbox, mut writer: W) -> io::Result<W> {
    let mut out = Vec::with_capacity(ROOM);
    loop {
        out.clear();
        let wanted = outbox.drain(Instant::now(), |waiting| {
            let (opcode, bytes) = match waiting {
                Outgoing::Frame(bytes) => (BINARY, bytes),
                Outgoing::Pong(bytes) => (PONG, bytes),
            };
            let fits = out.len() + 4 + bytes.len() <= ROOM;
            if fits {
                message(opcode, bytes, &mut out);
            }
            fits
        });
        if !out.is_empty() {
            timeout(WRITE_TIME, writer.write_all(&out)).await??;
        } else if wanted {
            outbox.rung().await;
        } else {
            return Ok(writer);
        }
    }
}

/// One whole message, unmasked as a server's are.
fn message(opcode: u8, bytes: &[u8], out: &mut Vec<u8>) {
    out.push(0x80 | opcode);
    if let Ok(short @ 0..=125) = u8::try_from(bytes.len()) {
        out.push(short);
    } else {
        out.push(126);
        let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&length.to_be_bytes());
    }
    out.extend_from_slice(bytes);
}

/// Hands on what the client sends, until it closes or sends what it may not.
async fn read(
    ports: &Ports,
    (way, outbox): (&Way, &Outbox),
    mut from: impl AsyncRead + Unpin,
    time: Duration,
) -> Code {
    let mut reader = Reader::new();
    let mut join = pin!(tokio::time::sleep(time));
    let mut joined = false;
    loop {
        let read = tokio::select! {
            biased;
            () = &mut join, if !joined => return Code::POLICY,
            read = reader.next(&mut from) => read,
        };
        let (opcode, bytes) = match read {
            Ok(read) => read,
            Err(code) => return code,
        };
        let bytes = &mut reader.room[bytes];
        match opcode {
            BINARY => joined |= ports.take(bytes, way, Instant::now()),
            PING => outbox.put(&Outgoing::Pong(bytes), Instant::now()),
            CLOSE => return Code::NORMAL,
            _ => {}
        }
    }
}

/// Reads a client's messages into one fixed room.
struct Reader {
    room: Box<[u8; ROOM]>,
    start: usize,
    end: usize,
}

impl Reader {
    fn new() -> Self {
        Self {
            room: Box::new([0; ROOM]),
            start: 0,
            end: 0,
        }
    }

    /// The next message: its opcode, and where in the room it is, unmasked.
    async fn next(
        &mut self,
        from: &mut (impl AsyncRead + Unpin),
    ) -> Result<(u8, Range<usize>), Code> {
        loop {
            if let Some(message) = self.parse()? {
                return Ok(message);
            }
            if ROOM - self.start < HEAD + MAX_FRAME {
                self.room.copy_within(self.start..self.end, 0);
                self.end -= self.start;
                self.start = 0;
            }
            match from.read(&mut self.room[self.end..]).await {
                Ok(read @ 1..) => self.end += read,
                _ => return Err(Code::GOING_AWAY),
            }
        }
    }

    /// The message at the front, if it is whole. What may not be is refused
    /// as soon as its head shows it.
    fn parse(&mut self) -> Result<Option<(u8, Range<usize>)>, Code> {
        let held = &mut self.room[self.start..self.end];
        let [first, second, more @ ..] = held else {
            return Ok(None);
        };
        let opcode = *first & 0x0f;
        // No extension was agreed, and a client masks everything.
        if *first & 0x70 != 0 || *second & 0x80 == 0 {
            return Err(Code::PROTOCOL);
        }
        // One message is one datagram, so none comes in pieces.
        if *first & 0x80 == 0 || !matches!(opcode, BINARY | CLOSE | PING | PONG) {
            return Err(Code::UNSUPPORTED);
        }
        let (length, mask_at) = match *second & 0x7f {
            126 if opcode == BINARY => {
                let [high, low, ..] = more else {
                    return Ok(None);
                };
                let length = usize::from(u16::from_be_bytes([*high, *low]));
                if length > MAX_FRAME {
                    return Err(Code::POLICY);
                }
                (length, 4)
            }
            short @ 0..=125 => (usize::from(short), 2),
            _ => return Err(Code::POLICY),
        };
        let body = mask_at + 4;
        let Some(message) = held.get_mut(mask_at..body + length) else {
            return Ok(None);
        };
        let (mask, bytes) = message.split_at_mut(4);
        for (place, byte) in bytes.iter_mut().enumerate() {
            *byte ^= mask[place % 4];
        }
        let start = self.start + body;
        self.start = start + length;
        Ok(Some((opcode, start..self.start)))
    }
}
