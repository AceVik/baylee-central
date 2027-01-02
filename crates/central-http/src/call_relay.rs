//! The sockets of the call relay (`docs/accounts/calls.md` §"The relay").
//! What a datagram leads to is decided by `central-identity`'s
//! `calls/relay.rs`; here it is received and sent.
//!
//! Each UDP address has a thread of its own, which waits for datagrams and
//! does nothing else, so that no request and no database makes a voice wait.
//! A network without UDP uses the WebSocket (`socket.rs`), which carries the
//! same frames. Nothing that arrives is logged, whatever it is.
mod socket;

pub(crate) use socket::dial;

use central_api::call::relay::MAX_FRAME;
use central_identity::{CallRelay, Outgoing, Turn, Way};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    io::{self, ErrorKind},
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// What the system may keep of datagrams that came while the thread was
/// busy, if it allows as much (`docs/operations.md` §"The call relay"): two
/// large pictures with the system's own overhead.
const BUFFER: usize = 4 * 1024 * 1024;
/// How often a thread that hears nothing looks whether it is to stop.
const WAKE: Duration = Duration::from_millis(250);
/// The longest a datagram waits for the network card. Then it is dropped, for
/// the next ones are more worth.
const SEND: Duration = Duration::from_millis(1);
/// How long a thread waits after an error, and before it tries again to get
/// an address that is not there yet.
const PAUSE: Duration = Duration::from_millis(10);
const RETRY: Duration = Duration::from_secs(10);

/// What the UDP threads and the WebSocket connections share.
pub(crate) struct Ports {
    relay: Arc<CallRelay>,
    /// One for each address, once it is there.
    sockets: Box<[OnceLock<UdpSocket>]>,
    stop: AtomicBool,
}

/// The threads; they stop when this is dropped.
pub(crate) struct Running {
    ports: Arc<Ports>,
    threads: Vec<JoinHandle<()>>,
}

impl Running {
    /// Receive on the relay's addresses. One that cannot be had is asked for
    /// again and again, while the WebSocket serves alone.
    pub(crate) fn start(relay: Arc<CallRelay>) -> Self {
        let listen = relay.listen().to_vec();
        let ports = Arc::new(Ports {
            relay,
            sockets: listen.iter().map(|_| OnceLock::new()).collect(),
            stop: AtomicBool::new(false),
        });
        let threads = (0..).zip(listen).filter_map(|(at, address)| {
            // Tried here first, so that the first answer already names it.
            let there = ports.open(at, address);
            if !there {
                eprintln!("central: a UDP address of the call relay is not available yet");
            }
            let ports = Arc::clone(&ports);
            let run = move || ports.receive(at, address);
            let thread = thread::Builder::new().name(format!("call-relay-{at}"));
            let thread = thread.spawn(run);
            if thread.is_err() {
                eprintln!("central: the call relay could not start a thread");
            }
            thread.ok()
        });
        let threads = threads.collect();
        Self { ports, threads }
    }

    pub(crate) fn ports(&self) -> Arc<Ports> {
        Arc::clone(&self.ports)
    }

    /// Stops the threads and waits for them, so that the addresses are free.
    pub(crate) async fn stop(mut self) {
        let threads = std::mem::take(&mut self.threads);
        drop(self);
        let ended = move || {
            for thread in threads {
                thread.thread().unpark();
                let _ = thread.join();
            }
        };
        let _ = tokio::task::spawn_blocking(ended).await;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.ports.stop.store(true, Ordering::Relaxed);
        for thread in &self.threads {
            thread.thread().unpark();
        }
    }
}

fn open(address: SocketAddr) -> io::Result<UdpSocket> {
    let socket = Socket::new(
        Domain::for_address(address),
        Type::DGRAM,
        Some(Protocol::UDP),
    )?;
    if address.is_ipv6() {
        socket.set_only_v6(true)?;
    }
    // The system cuts both to what it allows; less is no reason to stop.
    let _ = socket.set_recv_buffer_size(BUFFER);
    let _ = socket.set_send_buffer_size(BUFFER);
    socket.bind(&address.into())?;
    let socket = UdpSocket::from(socket);
    socket.set_read_timeout(Some(WAKE))?;
    socket.set_write_timeout(Some(SEND))?;
    Ok(socket)
}

impl Ports {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Whether the address is there now.
    fn open(&self, at: u8, address: SocketAddr) -> bool {
        let Ok(socket) = open(address) else {
            return false;
        };
        if let Ok(address) = socket.local_addr() {
            self.relay.bound(address);
        }
        self.sockets[usize::from(at)].set(socket).is_ok()
    }

    /// One address's thread.
    fn receive(&self, at: u8, address: SocketAddr) {
        let socket = loop {
            if self.stopped() {
                return;
            }
            if let Some(socket) = self.sockets[usize::from(at)].get() {
                break socket;
            }
            thread::park_timeout(RETRY);
            self.open(at, address);
        };
        // One byte more than any frame has, so that a longer one shows.
        let mut room = [0; MAX_FRAME + 1];
        while !self.stopped() {
            match socket.recv_from(&mut room) {
                Ok((length, address)) => {
                    let from = Way::Udp { at, address };
                    self.take(&mut room[..length], &from, Instant::now());
                }
                Err(error) => match error.kind() {
                    // Nothing came; or Windows tells of a datagram that did
                    // not arrive or was too long for the room.
                    ErrorKind::WouldBlock
                    | ErrorKind::TimedOut
                    | ErrorKind::Interrupted
                    | ErrorKind::ConnectionReset => {}
                    _ => thread::sleep(PAUSE),
                },
            }
        }
    }

    /// Hands on or answers what came by `from`. Whether its side is there
    /// now, if it was a hello.
    fn take(&self, frame: &mut [u8], from: &Way, now: Instant) -> bool {
        match self.relay.take(frame, from, now) {
            Turn::Nothing => false,
            Turn::Answer { frame, joined } => {
                self.send(from, &frame, now);
                joined
            }
            Turn::Pass(way) => {
                self.send(&way, frame, now);
                false
            }
        }
    }

    /// Sent or lost, as datagrams are.
    fn send(&self, way: &Way, frame: &[u8], now: Instant) {
        match way {
            Way::Udp { at, address } => {
                if let Some(socket) = self.sockets[usize::from(*at)].get() {
                    let _ = socket.send_to(frame, address);
                }
            }
            Way::Socket(outbox) => outbox.put(&Outgoing::Frame(frame), now),
        }
    }
}

#[cfg(test)]
mod tests;
