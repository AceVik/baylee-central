//! The page's listener (`docs/accounts/page-sign-in.md` §"The page's listener"):
//! Baylee's own page, the whole client in a browser, at the one origin the
//! operator configured.
//!
//! A listener of its own on loopback, behind the proxy that sends it
//! `/v1/page` and what is under it. It serves the installed client's requests,
//! picture, push socket and ranked relay to page sessions, and those only: the
//! service refuses every operation outside the page's list, and neither of the
//! other two listeners finds a page session.
//!
//! What a browser adds is here: every request and every socket names its
//! `Origin`, once and exactly the configured one, or is refused before anything
//! else of it is read; cookies are refused, or with a socket dropped unread; and
//! every answer to that origin, a refusal too, carries the permission without
//! which the page could not read it.
//! `Origin` says where a page came from only for browsers, so nothing is granted
//! for it.
use super::{
    native::{self, Native, call},
    ws,
};
use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use central_api::page::{PATH, PICTURE_PATH, RANKED_SOCKET_PATH, SOCKET_PATH};
use central_identity::IdentityService;
use std::sync::Arc;

/// The headers a page may send, as the browser asks for them.
const ALLOWED: &str = "authorization, content-type, baylee-central-protocol, baylee-mat-framing";
/// How long a browser may keep the permission: two hours, the most any keeps.
const KEPT: &str = "7200";

/// The page listener's routes. `deployed` as in [`native::router`].
pub(crate) fn router(identity: Arc<IdentityService>, deployed: bool) -> Router {
    Router::new()
        .route(PATH, post(call))
        // The installed client's upload is a `PUT`; the page has one method.
        .route(PICTURE_PATH, post(super::pictures::upload))
        .layer(middleware::from_fn(native::protocol))
        // A browser sends no header of its own with a socket: its ticket is the
        // first message.
        .route(SOCKET_PATH, get(socket))
        .route(RANKED_SOCKET_PATH, get(ranked_socket))
        .with_state(Native::page(identity, deployed))
}

async fn socket(State(native): State<Native>, request: Request) -> Response {
    let from = native.origin(request.extensions());
    ws::dial_page(Arc::clone(&native.identity), from, without_cookies(request))
}

async fn ranked_socket(native: State<Native>, request: Request) -> Response {
    native::ranked_socket(native, without_cookies(request)).await
}

/// A socket's handshake without the cookies the browser put into it. It adds
/// what it has for the host, a neighbour's of the same site too, and the page
/// can neither see nor stop that. Nobody reads them: the `Origin` and the ticket
/// in the first message decide.
fn without_cookies(mut request: Request) -> Request {
    request.headers_mut().remove(header::COOKIE);
    request
}

/// Whether `path` is one of the two sockets.
fn is_socket(path: &str) -> bool {
    matches!(path, SOCKET_PATH | RANKED_SOCKET_PATH)
}

/// Whether a request comes from the page: its `Origin` once, byte for byte.
fn asks_from(headers: &HeaderMap, page: &HeaderValue) -> bool {
    let mut origins = headers.get_all(header::ORIGIN).iter();
    origins.next() == Some(page) && origins.next().is_none()
}

/// The page's own checks of a request, made where the native listener refuses
/// every browser (`boundary.rs`): the answer that ends it here, or none.
pub(crate) fn ends_here(request: &Request, page: &HeaderValue) -> Option<Response> {
    let headers = request.headers();
    let cookie = headers.contains_key(header::COOKIE) && !is_socket(request.uri().path());
    if !asks_from(headers, page) || cookie {
        return Some((StatusCode::FORBIDDEN, "request not permitted\n").into_response());
    }
    (request.method() == Method::OPTIONS).then(|| preflight(request))
}

/// The browser's question before a request with headers of its own. It carries
/// no credential, and none is looked for.
fn preflight(request: &Request) -> Response {
    if !matches!(request.uri().path(), PATH | PICTURE_PATH) {
        return (StatusCode::NOT_FOUND, "not found\n").into_response();
    }
    (
        StatusCode::NO_CONTENT,
        [
            (header::ACCESS_CONTROL_ALLOW_METHODS, "POST"),
            (header::ACCESS_CONTROL_ALLOW_HEADERS, ALLOWED),
            (header::ACCESS_CONTROL_MAX_AGE, KEPT),
        ],
    )
        .into_response()
}

/// Outside every other layer: each answer to the page says that the page may
/// read it, whatever refused it. Credentials are never allowed: the page's
/// bearer is a header it sets itself.
pub(crate) async fn permission(
    State(page): State<HeaderValue>,
    request: Request,
    next: Next,
) -> Response {
    let ours = asks_from(request.headers(), &page);
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    let mut say = |name: HeaderName, value: HeaderValue| {
        headers.insert(name, value);
    };
    say(header::VARY, HeaderValue::from_static("Origin"));
    if ours {
        say(header::ACCESS_CONTROL_ALLOW_ORIGIN, page);
        say(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            HeaderValue::from_static("Date"),
        );
    }
    response
}

#[cfg(test)]
mod tests;
