//! Authentication and declared tools follow the route's single credential audience.
use super::{Audience, Error, Outcome, Reply, Tool};
use axum::http::{StatusCode, header, request::Parts};
use central_identity::mcp_oauth::SelfView;
use std::time::SystemTime;

impl<R> Audience<R> {
    pub(super) fn tools(&self) -> &'static [Tool] {
        match self {
            Self::Public(_) => &Tool::PUBLIC,
            Self::Operator(_) => &[Tool::Stats],
            Self::Account(_) => &[Tool::Account],
        }
    }

    pub(super) async fn authorize(&self, parts: &Parts) -> Result<Option<SelfView>, Reply> {
        let denied = |code| Reply::status(code, Outcome::Denied);
        if parts.uri.query().is_some() || parts.headers.contains_key(header::COOKIE) {
            return Err(denied(StatusCode::FORBIDDEN));
        }
        let headers = &parts.headers;
        match self {
            Self::Public(_) if headers.contains_key(header::AUTHORIZATION) => {
                Err(denied(StatusCode::FORBIDDEN))
            }
            Self::Public(_) => Ok(None),
            Self::Operator(auth) => {
                if [
                    "forwarded",
                    "x-forwarded-for",
                    "x-forwarded-host",
                    "x-forwarded-proto",
                ]
                .iter()
                .any(|key| headers.contains_key(*key))
                {
                    return Err(denied(StatusCode::FORBIDDEN));
                }
                auth.permits(headers, SystemTime::now())
                    .then_some(None)
                    .ok_or_else(|| denied(StatusCode::UNAUTHORIZED))
            }
            Self::Account(server) => {
                server
                    .authenticate(headers)
                    .await
                    .map(Some)
                    .map_err(|error| match error {
                        Error::Rejected => denied(StatusCode::UNAUTHORIZED),
                        _ => Reply::status(StatusCode::SERVICE_UNAVAILABLE, Outcome::Unavailable),
                    })
            }
        }
    }
}
