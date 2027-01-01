//! A successful file response keeps its slot until the socket finishes
//! writing, including bytes buffered after the last body frame.
use crate::slots::Slot;
use std::{
    io::{self, IoSlice},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    sync::watch,
    time::{Instant, sleep_until},
};

/// A socket takes its next bytes only once a good part of its buffer has
/// gone out, which a slow reader needs this long for.
const IDLE: Duration = Duration::from_secs(45);
const LIFETIME: Duration = Duration::from_secs(600);

struct Transfer {
    _slot: Arc<Slot>,
    started: Instant,
    last: Instant,
}

#[derive(Clone)]
pub(crate) struct Progress(watch::Sender<Option<Transfer>>);

impl Progress {
    pub(super) fn new() -> Self {
        Self(watch::Sender::new(None))
    }

    pub(crate) fn start(&self, slot: Arc<Slot>) {
        let now = Instant::now();
        self.0.send_replace(Some(Transfer {
            _slot: slot,
            started: now,
            last: now,
        }));
    }

    fn written(&self, result: Poll<io::Result<usize>>) -> Poll<io::Result<usize>> {
        if matches!(result, Poll::Ready(Ok(n)) if n > 0) && self.0.borrow().is_some() {
            self.0.send_modify(|current| {
                if let Some(transfer) = current {
                    transfer.last = Instant::now();
                }
            });
        }
        result
    }

    async fn deadline(&self, ordinary: Duration, idle: Duration, lifetime: Duration) {
        let mut changes = self.0.subscribe();
        let initial = Instant::now() + ordinary;
        loop {
            let end = changes
                .borrow_and_update()
                .as_ref()
                .map_or(initial, |t| (t.last + idle).min(t.started + lifetime));
            tokio::select! {
                biased;
                () = sleep_until(end) => return,
                _ = changes.changed() => {}
            }
        }
    }

    pub(super) async fn expired(&self, ordinary: Duration) {
        self.deadline(ordinary, IDLE, LIFETIME).await;
    }
}

pub(super) struct Observed<T>(pub(super) T, pub(super) Progress);

impl<T: AsyncRead + Unpin> AsyncRead for Observed<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Observed<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.0).poll_write(cx, bytes);
        self.1.written(result)
    }

    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.0).poll_write_vectored(cx, bufs);
        self.1.written(result)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slots::Slots;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        time::timeout,
    };

    #[tokio::test]
    async fn a_stalled_write_ends_while_the_stream_slot_is_held() {
        let progress = Progress::new();
        let slots = Slots::new(1, 1);
        let (writer, _peer) = tokio::io::duplex(1);
        let mut socket = Observed(writer, progress.clone());
        progress.start(Arc::new(slots.take([1; 16]).unwrap()));
        let idle = Duration::from_millis(20);
        let result = timeout(Duration::from_secs(1), async {
            tokio::select! {
                () = progress.deadline(LIFETIME,idle,LIFETIME) => {}
                _ = socket.write_all(b"abc") => panic!(),
            }
        })
        .await;
        assert!(result.is_ok());
        assert_eq!(slots.held(), 1);
        drop(socket);
        drop(progress);
        assert_eq!(slots.held(), 0);
    }

    #[tokio::test]
    async fn progress_extends_only_a_started_download_up_to_its_lifetime() {
        let progress = Progress::new();
        let ordinary = Duration::from_millis(5);
        let idle = Duration::from_millis(150);
        let lifetime = Duration::from_millis(300);
        let (writer, mut peer) = tokio::io::duplex(1);
        let mut socket = Observed(writer, progress.clone());
        let slots = Slots::new(1, 1);
        let started = Instant::now();
        let moving = async {
            progress.start(Arc::new(slots.take([1; 16]).unwrap()));
            loop {
                socket.write_all(b"x").await.unwrap();
                peer.read_u8().await.unwrap();
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::select! {
            () = progress.deadline(ordinary,idle,lifetime) => {}
            () = moving => panic!(),
        }
        assert!(started.elapsed() >= lifetime);
        assert!(started.elapsed() < Duration::from_secs(2));
        let ordinary_only = Progress::new();
        timeout(idle, ordinary_only.deadline(ordinary, idle, lifetime))
            .await
            .unwrap();
        assert!(LIFETIME > crate::boundary::UPLOAD_TIME + super::super::CONNECTION);
    }
}
