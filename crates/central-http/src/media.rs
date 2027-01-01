//! Binary chat file transport on the installed client's listener only.
use super::{
    boundary::{REJECTED, Unread, timed_out},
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
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncWriteExt, ReadBuf},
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

/// Consume exactly the prefix, keeping only the tail of the frame that completed it.
async fn prefix<const N: usize>(body: &mut Body) -> Result<([u8; N], Bytes), Error> {
    let mut buffer = [0; N];
    let mut rest = buffer.as_mut_slice();
    while let Some(mut bytes) = next(body).await? {
        let take = rest.len().min(bytes.len());
        rest[..take].copy_from_slice(&bytes.split_to(take));
        rest = &mut rest[take..];
        if rest.is_empty() {
            return Ok((buffer, bytes));
        }
    }
    Err(Error::Rejected)
}

async fn next(body: &mut Body) -> Result<Option<Bytes>, Error> {
    body.frame()
        .await
        .map(|frame| {
            frame
                .map_err(|_| Error::Rejected)?
                .into_data()
                .map_err(|_| Error::Rejected)
        })
        .transpose()
}

async fn copy(
    body: &mut Body,
    first: Bytes,
    file: &Upload,
    writer: &mut File,
) -> Result<(), Error> {
    let mut left = usize::try_from(file.bytes).map_err(|_| Error::Rejected)?;
    let mut digest = Sha256::new();
    let mut chunk = Some(first);
    while let Some(bytes) = chunk {
        left = left.checked_sub(bytes.len()).ok_or(Error::Rejected)?;
        for block in bytes.chunks(BLOCK) {
            digest.update(block);
            writer
                .write_all(block)
                .await
                .map_err(|_| Error::Unavailable)?;
        }
        chunk = next(body).await?;
    }
    writer.flush().await.map_err(|_| Error::Unavailable)?;
    if left != 0 || <[u8; 32]>::from(digest.finalize()) != file.sha256 {
        return Err(Error::Rejected);
    }
    Ok(())
}

async fn sealed(
    native: &Native,
    presented: &Presented,
    mut body: Body,
    size: usize,
) -> Result<Response, Error> {
    let (head, first) = prefix(&mut body).await?;
    let file = Upload::read(&head).ok_or(Error::Rejected)?;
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
    mut body: Body,
    size: usize,
) -> Result<Response, Error> {
    let count = size
        .checked_sub(16)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=central_api::reports::MAX_CLIENT_RECORD_GZIP).contains(n))
        .ok_or(Error::Rejected)?;
    let (report, first) = prefix(&mut body).await?;
    let part = native
        .identity
        .admit_evidence(presented, report, count)
        .await?;
    // Only the report's opened copy enters the existing bounded report/worker path.
    let mut bytes = Vec::with_capacity(size - 16);
    let mut chunk = Some(first);
    while let Some(data) = chunk {
        if data.len() > size - 16 - bytes.len() {
            return Err(Error::Rejected);
        }
        bytes.extend_from_slice(&data);
        chunk = next(&mut body).await?;
    }
    if bytes.len() != size - 16 {
        return Err(Error::Rejected);
    }
    native
        .identity
        .attach_evidence(presented, part, bytes)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(crate) async fn upload(State(native): State<Native>, request: Request) -> Response {
    if !native.identity.media_enabled() {
        return failure(Error::Rejected);
    }
    let (parts, body) = request.into_parts();
    let report = parts
        .headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == api::EVIDENCE);
    let Ok(size) = frame(&parts, if report { api::EVIDENCE } else { api::BINARY }) else {
        return failure(Error::Rejected);
    };
    let place = native.origin(&parts.extensions).map(Place::from);
    let Ok(presented) = native.bearer(&parts.headers, place) else {
        return failure(Error::Rejected);
    };
    let limits = match native.identity.admit_media(&presented, place).await {
        Ok(limits) => limits,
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
            evidence(&native, &presented, body, size).await
        } else {
            sealed(&native, &presented, body, size).await
        }
    };
    match tokio::time::timeout(Duration::from_secs(u64::from(limits.seconds)), work).await {
        Ok(result) => result.unwrap_or_else(failure),
        Err(_) => timed_out(),
    }
}

pub(crate) async fn download(State(native): State<Native>, request: Request) -> Response {
    if !native.identity.media_enabled() {
        return failure(Error::Rejected);
    }
    match read(&native, request).await {
        Ok(file) => file,
        Err(_) => (StatusCode::NOT_FOUND, REJECTED).into_response(),
    }
}

async fn read(native: &Native, request: Request) -> Result<Response, Error> {
    let (parts, body) = request.into_parts();
    if frame(&parts, api::BINARY)? != 48 {
        return Err(Error::Rejected);
    }
    let place = native.origin(&parts.extensions).map(Place::from);
    let presented = native.bearer(&parts.headers, place)?;
    native.identity.admit_media(&presented, place).await?;
    let unread = parts.extensions.get::<Unread>().ok_or(Error::Unavailable)?;
    let (bytes, _place) = unread
        .read(&parts, body, 48)
        .await
        .map_err(|_| Error::Rejected)?;
    if bytes.len() != 48 {
        return Err(Error::Rejected);
    }
    let id = bytes[..16].try_into().map_err(|_| Error::Rejected)?;
    let secret = Token::from_secret_bytes(Zeroizing::new(
        bytes[16..].try_into().map_err(|_| Error::Rejected)?,
    ));
    let (file, count) = native
        .identity
        .read_media(&presented, api::Download { id, secret })
        .await?;
    let stream = Stream {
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
