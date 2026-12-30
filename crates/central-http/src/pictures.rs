//! `PUT /v1/picture` on the native listener and `POST /v1/page/picture` on the
//! page's: a signed-in client's own profile picture
//! (`docs/accounts/profile-pictures.md` §"From the game client"), beside the
//! website's `PUT /api/v1/picture` and with the same bounds, budget, block and
//! conversion.
//!
//! The headers alone decide first: the protocol (`native.rs`), one media type
//! Central takes, one bearer that is a live session of a person, and a
//! `Content-Length` within the format's bound. Then the account is admitted
//! (terms, block, budget) and the address takes a place for a large body, and
//! only then the body is read, within [`BODY_TIME`] and at a pace, to its
//! announced length exactly.
use super::{
    boundary::{UPLOAD_PACE, Unread, paced, timed_out},
    browser::pictures::{BODY_TIME, format, length},
    native::{Native, failure, single_headers},
};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use central_api::{Error, picture::PictureUpload};
use central_identity::{Place, UploadRefusal};
use central_picture::Format;
use std::time::Duration;

/// An upload from its headers to its answer, as on the website.
pub(crate) const UPLOAD_TIME: Duration = super::browser::pictures::UPLOAD_TIME;

/// The format and the length an upload announces, or the answer that refuses
/// it; nothing of its body is read for that.
pub(crate) fn announced(headers: &HeaderMap) -> Result<(Format, usize), Box<Response>> {
    let refused = |status: StatusCode| Box::new((status, "request rejected\n").into_response());
    let Some(format) = format(headers) else {
        return Err(refused(StatusCode::UNSUPPORTED_MEDIA_TYPE));
    };
    if single_headers(headers, format.content_type()).is_err() {
        return Err(refused(StatusCode::BAD_REQUEST));
    }
    let Some(length) = length(headers) else {
        return Err(refused(StatusCode::LENGTH_REQUIRED));
    };
    if length > format.max_bytes() {
        return Err(refused(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok((format, length))
}

/// What became of an upload: an answer about the picture is a `200`, every
/// other refusal the native route's own.
fn said(outcome: Result<PictureUpload, UploadRefusal>) -> Response {
    match outcome.or_else(UploadRefusal::native) {
        Ok(answer) => match central_api::encode(&answer) {
            Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
            Err(error) => failure(error),
        },
        Err(error) => failure(error),
    }
}

pub(crate) async fn upload(State(native): State<Native>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let (format, length) = match announced(&parts.headers) {
        Ok(announced) => announced,
        Err(response) => return *response,
    };
    let place = native.origin(&parts.extensions).map(Place::from);
    let presented = match native.bearer(&parts.headers, place) {
        Ok(presented) => presented,
        Err(error) => return failure(error),
    };
    let admitted = match native
        .identity
        .admit_client_picture(native.client, Some(&presented), place)
        .await
    {
        Ok(admitted) => admitted,
        Err(refusal) => return said(Err(refusal)),
    };
    let Some(unread) = parts.extensions.get::<Unread>() else {
        return failure(Error::Unavailable);
    };
    let Some(_place) = unread.place(&parts) else {
        return failure(Error::Busy);
    };
    let bytes = match tokio::time::timeout(BODY_TIME, paced(body, length, UPLOAD_PACE)).await {
        Ok(Ok(bytes)) if bytes.len() == length => bytes.to_vec(),
        Ok(Ok(_)) => return (StatusCode::BAD_REQUEST, "request rejected\n").into_response(),
        Ok(Err(status)) => return (status, "request rejected\n").into_response(),
        Err(_) => return timed_out(),
    };
    said(
        native
            .identity
            .store_client_picture(native.client, admitted, &presented, format, bytes)
            .await,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use central_api::picture::{MAX_UPLOAD_BYTES, UPLOAD_PATH, media_type};

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.append(*name, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    /// Every refusal that needs no account is made on the headers alone.
    #[test]
    fn an_upload_is_announced_by_its_headers() {
        let announced =
            |pairs: &[(&'static str, &str)]| announced(&headers(pairs)).map_err(|r| r.status());
        let png = ("content-type", "image/png");
        assert_eq!(
            announced(&[png, ("content-length", "4096")]),
            Ok((Format::Png, 4096))
        );
        assert_eq!(announced(&[png]), Err(StatusCode::LENGTH_REQUIRED));
        assert_eq!(
            announced(&[png, ("content-length", "8388609")]),
            Err(StatusCode::PAYLOAD_TOO_LARGE)
        );
        for kind in ["text/html", "application/json", "image/png; q=1"] {
            assert_eq!(
                announced(&[("content-type", kind), ("content-length", "10")]),
                Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
                "{kind}"
            );
        }
        assert_eq!(
            announced(&[
                png,
                ("content-length", "10"),
                ("authorization", "Bearer a"),
                ("authorization", "Bearer b"),
            ]),
            Err(StatusCode::BAD_REQUEST)
        );
    }

    /// A refused picture and a block are answers; the account's refusals keep
    /// the native route's statuses, and no `401` is ever about a picture.
    #[test]
    fn what_became_of_an_upload() {
        let status = |outcome| said(outcome).status();
        assert_eq!(status(Err(UploadRefusal::Blocked)), StatusCode::OK);
        for refusal in central_picture::Refusal::ALL {
            let answer = UploadRefusal::Picture(refusal).native().unwrap();
            let PictureUpload::Refused { reason } = answer else {
                panic!("{refusal:?}");
            };
            // The website and the client read the same names.
            assert_eq!(
                serde_json::to_string(&reason).unwrap(),
                format!("\"{}\"", refusal.as_str())
            );
        }
        for (error, expected) in [
            (Error::Rejected, StatusCode::UNAUTHORIZED),
            (Error::Busy, StatusCode::TOO_MANY_REQUESTS),
            (Error::TermsRequired, StatusCode::FORBIDDEN),
            (Error::Conflict, StatusCode::CONFLICT),
            (Error::Unavailable, StatusCode::SERVICE_UNAVAILABLE),
        ] {
            assert_eq!(status(Err(UploadRefusal::Account(error))), expected);
        }
    }

    /// What a client names a file is what Central finds it to be.
    #[test]
    fn the_client_s_media_type_is_central_s_format() {
        let mut webp = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        webp.resize(64, 0);
        let mut avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec();
        avif.resize(64, 0);
        let mut bmp = b"BM".to_vec();
        bmp.resize(64, 0);
        for file in [
            b"\x89PNG\r\n\x1a\n".to_vec(),
            vec![0xff, 0xd8, 0xff, 0xe0],
            b"GIF89a".to_vec(),
            webp,
            avif,
            bmp,
        ] {
            let kind = media_type(&file).unwrap();
            assert_eq!(
                Format::sniff(&file).map(Format::content_type),
                Some(kind),
                "{kind}"
            );
        }
        for other in [&b""[..], b"<svg xmlns", b"%PDF-1.7", b"MZ"] {
            assert_eq!(media_type(other), None);
        }
        assert_eq!(MAX_UPLOAD_BYTES, central_picture::MAX_UPLOAD);
        assert_eq!(UPLOAD_PATH, "/v1/picture");
    }
}
