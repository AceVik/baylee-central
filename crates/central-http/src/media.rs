//! Binary chat file transport on the installed client's listener only.
mod transfers;
pub(crate) use transfers::Transfers;

use super::{
    boundary::{REJECTED, UPLOAD_PACE, Unread, timed_out},
    browser::pictures::length,
    native::{Native, failure, single_headers},
};
use axum::{
    body::{Body, Bytes, HttpBody},
    extract::{Request, State},
    http::{StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use central_api::{
    Error, Token,
    chat_media::{self as api, Upload},
};
use central_identity::{Place, Presented};
use http_body_util::BodyExt;
use sha2::{Digest, Sha256};
use std::{
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncWriteExt, ReadBuf},
    time::Instant,
};
use zeroize::Zeroizing;

const BLOCK: usize = 64 * 1024;

fn frame(parts: &Parts, ty: &str) -> Result<usize, Error> {
    if parts.uri.query().is_some()
        || parts.headers.contains_key(header::COOKIE)
        || parts.headers.contains_key(header::CONTENT_ENCODING)
        || parts.headers.contains_key(header::TRANSFER_ENCODING)
    {
        return Err(Error::Rejected);
    }
    single_headers(&parts.headers, ty)?;
    length(&parts.headers).ok_or(Error::Rejected)
}

#[derive(Debug)]
enum ReceiveError {
    Failed(Error),
    Timeout,
}

impl From<Error> for ReceiveError {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

/// Consume exactly the prefix, keeping only the tail of the frame that completed it.
async fn prefix<const N: usize>(body: &mut Body) -> Result<([u8; N], Bytes), ReceiveError> {
    let until = Instant::now() + UPLOAD_PACE.window;
    let mut buffer = [0; N];
    let mut rest = buffer.as_mut_slice();
    while let Some(mut bytes) = next(body, until).await? {
        let take = rest.len().min(bytes.len());
        rest[..take].copy_from_slice(&bytes.split_to(take));
        rest = &mut rest[take..];
        if rest.is_empty() {
            return Ok((buffer, bytes));
        }
    }
    Err(Error::Rejected.into())
}

async fn next(body: &mut Body, until: Instant) -> Result<Option<Bytes>, ReceiveError> {
    if Instant::now() >= until && !body.is_end_stream() {
        return Err(ReceiveError::Timeout);
    }
    tokio::time::timeout_at(until, body.frame())
        .await
        .map_err(|_| ReceiveError::Timeout)?
        .map(|frame| {
            frame
                .map_err(|_| Error::Rejected)?
                .into_data()
                .map_err(|_| Error::Rejected)
        })
        .transpose()
        .map_err(ReceiveError::from)
}

struct Chunks<'a> {
    body: &'a mut Body,
    first: Option<Bytes>,
    until: Instant,
    received: usize,
}

impl<'a> Chunks<'a> {
    fn new(body: &'a mut Body, first: Bytes) -> Self {
        Self {
            body,
            first: Some(first),
            until: Instant::now() + UPLOAD_PACE.window,
            received: 0,
        }
    }

    async fn read(&mut self) -> Result<Option<Bytes>, ReceiveError> {
        loop {
            let frame = if let Some(first) = self.first.take() {
                Some(first)
            } else {
                match next(self.body, self.until).await {
                    Err(ReceiveError::Timeout) if self.received >= UPLOAD_PACE.bytes => {
                        self.received = 0;
                        self.until = Instant::now() + UPLOAD_PACE.window;
                        continue;
                    }
                    result => result?,
                }
            };
            if let Some(bytes) = &frame {
                self.received = self.received.saturating_add(bytes.len());
            }
            return Ok(frame);
        }
    }
}

async fn copy(
    body: &mut Body,
    first: Bytes,
    file: &Upload,
    writer: &mut File,
) -> Result<(), ReceiveError> {
    let mut left = usize::try_from(file.bytes).map_err(|_| Error::Rejected)?;
    let mut digest = Sha256::new();
    let mut chunks = Chunks::new(body, first);
    while let Some(bytes) = chunks.read().await? {
        left = left.checked_sub(bytes.len()).ok_or(Error::Rejected)?;
        for block in bytes.chunks(BLOCK) {
            digest.update(block);
            writer
                .write_all(block)
                .await
                .map_err(|_| Error::Unavailable)?;
        }
    }
    writer.flush().await.map_err(|_| Error::Unavailable)?;
    if left != 0 || <[u8; 32]>::from(digest.finalize()) != file.sha256 {
        return Err(Error::Rejected.into());
    }
    Ok(())
}

async fn sealed(
    native: &Native,
    presented: &Presented,
    place: Option<Place>,
    mut body: Body,
    size: usize,
) -> Result<Response, ReceiveError> {
    let (head, first) = prefix(&mut body).await?;
    let file = Upload::read(&head).ok_or(Error::Rejected)?;
    if !native
        .identity
        .media_limits()
        .is_some_and(|limits| limits.allows(&file))
        || size.checked_sub(api::PREFIX) != usize::try_from(file.bytes).ok()
    {
        return Err(Error::Rejected.into());
    }
    native.identity.admit_media(presented, place).await?;
    let (writing, writer) = native.identity.start_media(presented, file, size).await?;
    let mut writer = File::from_std(writer);
    let result = copy(&mut body, first, &file, &mut writer).await;
    drop(writer);
    if let Err(error) = result {
        writing.discard().await;
        return Err(error);
    }
    let stored = writing.publish(presented).await?;
    Ok((
        [(header::CONTENT_TYPE, "application/json")],
        central_api::encode(&stored)?,
    )
        .into_response())
}

async fn evidence(
    native: &Native,
    presented: &Presented,
    place: Option<Place>,
    mut body: Body,
    size: usize,
) -> Result<Response, ReceiveError> {
    let count = size
        .checked_sub(16)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=central_api::reports::MAX_CLIENT_RECORD_GZIP).contains(n))
        .ok_or(Error::Rejected)?;
    let account = native.identity.admit_media(presented, place).await?;
    let (report, first) = prefix(&mut body).await?;
    let part = native
        .identity
        .admit_evidence(presented, report, count)
        .await?;
    // Only a copy its report waits for takes one of the places.
    let _slot = native.transfers.evidence.take(account)?;
    // Only the report's opened copy enters the existing bounded report/worker path.
    let bytes = opened(&mut body, first, size - 16).await?;
    native
        .identity
        .attach_evidence(presented, part, bytes)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn opened(body: &mut Body, first: Bytes, length: usize) -> Result<Vec<u8>, ReceiveError> {
    let mut bytes = Vec::with_capacity(length);
    let mut chunks = Chunks::new(body, first);
    while let Some(data) = chunks.read().await? {
        if data.len() > length - bytes.len() {
            return Err(Error::Rejected.into());
        }
        bytes.extend_from_slice(&data);
    }
    if bytes.len() != length {
        return Err(Error::Rejected.into());
    }
    Ok(bytes)
}

pub(crate) async fn upload(State(native): State<Native>, request: Request) -> Response {
    let Some(limits) = native.identity.media_limits() else {
        return failure(Error::Rejected);
    };
    let (parts, body) = request.into_parts();
    let report = parts
        .headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == api::EVIDENCE);
    let Ok(size) = frame(&parts, if report { api::EVIDENCE } else { api::BINARY }) else {
        return failure(Error::Rejected);
    };
    let place = native.origin(&parts.extensions).map(Place::from);
    let presented = match native.bearer(&parts.headers, place) {
        Ok(presented @ Presented::Session(_)) => presented,
        Ok(_) => return failure(Error::Rejected),
        Err(err) => return failure(err),
    };
    let Some(unread) = parts.extensions.get::<Unread>() else {
        return failure(Error::Unavailable);
    };
    let Some(_slot) = unread.place(&parts) else {
        return failure(Error::Busy);
    };
    let work = async {
        if report {
            evidence(&native, &presented, place, body, size).await
        } else {
            sealed(&native, &presented, place, body, size).await
        }
    };
    let length = u32::try_from(size).unwrap_or(u32::MAX);
    match tokio::time::timeout(limits.patience(length), work).await {
        Ok(Ok(response)) => response,
        Ok(Err(ReceiveError::Failed(error))) => failure(error),
        Ok(Err(ReceiveError::Timeout)) | Err(_) => timed_out(),
    }
}

pub(crate) async fn download(State(native): State<Native>, request: Request) -> Response {
    if !native.identity.media_enabled() {
        return failure(Error::Rejected);
    }
    read(&native, request).await.unwrap_or_else(before_lookup)
}

fn before_lookup(error: Error) -> Response {
    match error {
        Error::Busy | Error::Unavailable => failure(error),
        _ => (StatusCode::FORBIDDEN, REJECTED).into_response(),
    }
}

async fn read(native: &Native, request: Request) -> Result<Response, Error> {
    let (parts, body) = request.into_parts();
    if frame(&parts, api::BINARY)? != 48 {
        return Err(Error::Rejected);
    }
    let place = native.origin(&parts.extensions).map(Place::from);
    let presented = native.bearer(&parts.headers, place)?;
    let account = native.identity.admit_media(&presented, place).await?;
    let unread = parts.extensions.get::<Unread>().ok_or(Error::Unavailable)?;
    let (bytes, _place) = unread.read(&parts, body, 48).await.map_err(|(status, _)| {
        if status == StatusCode::TOO_MANY_REQUESTS {
            Error::Busy
        } else {
            Error::Rejected
        }
    })?;
    if bytes.len() != 48 {
        return Err(Error::Rejected);
    }
    let id = bytes[..16].try_into().map_err(|_| Error::Rejected)?;
    let secret = Token::from_secret_bytes(Zeroizing::new(
        bytes[16..].try_into().map_err(|_| Error::Rejected)?,
    ));
    let pending = native.transfers.begin(account)?;
    let found = native
        .identity
        .read_media(&presented, api::Download { id, secret })
        .await;
    let (file, count) = match found {
        Ok(found) => found,
        // The lookup itself failed, whatever it was for.
        Err(error @ (Error::Busy | Error::Unavailable)) => return Err(error),
        Err(_) => return Ok((StatusCode::NOT_FOUND, REJECTED).into_response()),
    };
    let slot = pending.stream(count)?;
    if let Some(progress) = parts.extensions.get::<super::server::Progress>() {
        progress.start(slot.clone());
    }
    let stream = Stream {
        _slot: slot,
        reader: File::from_std(file),
        left: usize::try_from(count).map_err(|_| Error::Unavailable)?,
    };
    Ok((
        [
            (header::CONTENT_TYPE, api::BINARY.to_owned()),
            (header::CONTENT_LENGTH, count.to_string()),
            (header::CONTENT_DISPOSITION, "attachment".to_owned()),
        ],
        Body::new(stream),
    )
        .into_response())
}

/// One bounded disk read at a time, driven by the receiving connection.
struct Stream {
    _slot: Arc<super::slots::Slot>,
    reader: File,
    left: usize,
}
impl HttpBody for Stream {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<io::Result<hyper::body::Frame<Bytes>>>> {
        if self.left == 0 {
            return Poll::Ready(None);
        }
        let mut bytes = vec![0; BLOCK.min(self.left)];
        let mut buf = ReadBuf::new(&mut bytes);
        std::task::ready!(Pin::new(&mut self.reader).poll_read(cx, &mut buf))?;
        let n = buf.filled().len();
        if n == 0 {
            return Poll::Ready(Some(Err(io::ErrorKind::UnexpectedEof.into())));
        }
        self.left -= n;
        bytes.truncate(n);
        Poll::Ready(Some(Ok(hyper::body::Frame::data(bytes.into()))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::chat_media::Kind;

    #[test]
    fn download_admission_uses_the_native_retry_statuses() {
        for (error, code) in [
            (Error::Busy, 429),
            (Error::TermsRequired, 403),
            (Error::Rejected, 403),
            (Error::Unavailable, 503),
        ] {
            assert_eq!(before_lookup(error).status(), code);
        }
    }

    #[test]
    fn evidence_headers_never_offer_a_player() {
        for kind in [Kind::Picture, Kind::Voice, Kind::Video] {
            let answer = crate::browser::evidence_response(kind, vec![0]);
            let headers = answer.headers();
            assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
            assert_eq!(headers[header::CACHE_CONTROL], "no-store");
            if kind == Kind::Picture {
                assert_eq!(headers[header::CONTENT_TYPE], "image/png");
            } else {
                assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
                assert!(
                    headers[header::CONTENT_DISPOSITION]
                        .to_str()
                        .unwrap()
                        .starts_with("attachment;")
                );
            }
        }
    }

    #[tokio::test]
    async fn a_broken_body_and_extra_bytes_fail_the_stream_check() {
        let path = std::env::temp_dir().join(format!("chat-stream-{}", std::process::id()));
        let mut writer = File::create_new(&path).await.unwrap();
        let file = Upload {
            kind: Kind::Picture,
            bytes: 3,
            sha256: Sha256::digest(b"abc").into(),
            access: [0; 32],
        };
        for (data, ok) in [
            ("abc", true),
            ("ab", false),
            ("abcd", false),
            ("abd", false),
        ] {
            let mut body = Body::from(data);
            let (start, tail) = prefix::<1>(&mut body).await.unwrap();
            assert_eq!(start, [b'a']);
            let mut body = Body::from(tail);
            assert_eq!(
                copy(&mut body, Bytes::from_static(b"a"), &file, &mut writer)
                    .await
                    .is_ok(),
                ok
            );
        }
        drop(writer);
        tokio::fs::remove_file(path).await.unwrap();
    }
}
