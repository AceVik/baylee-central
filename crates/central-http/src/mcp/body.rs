//! Bound privileged request bodies after authentication, preserving the
//! listener's per-peer admission and timeout. Public bodies are already admitted.
use super::{Outcome, REQUEST_BYTES, Reply};
use crate::{boundary::Unread, in_flight::Permit};
use axum::{
    body::{Body, Bytes},
    http::{StatusCode, request::Parts},
};
use std::future::{Future, poll_fn};

pub(super) async fn read(
    parts: &Parts,
    body: Body,
) -> Result<(Bytes, Option<Permit<'_>>, bool), Reply> {
    let refusal = |status| {
        Reply::status(
            status,
            if status == StatusCode::TOO_MANY_REQUESTS {
                Outcome::Busy
            } else {
                Outcome::Invalid
            },
        )
    };
    let Some(unread) = parts.extensions.get::<Unread>() else {
        return crate::boundary::read(&parts.headers, body, REQUEST_BYTES)
            .await
            .map(|bytes| (bytes, None, false))
            .map_err(refusal);
    };
    let mut reading = std::pin::pin!(unread.read(parts, body, REQUEST_BYTES));
    let mut waited = false;
    let (bytes, permit) = poll_fn(|cx| {
        let result = reading.as_mut().poll(cx);
        waited |= result.is_pending();
        result
    })
    .await
    .map_err(|(status, _)| refusal(status))?;
    Ok((bytes, permit, waited))
}
