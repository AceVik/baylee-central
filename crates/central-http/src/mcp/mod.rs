//! Read-only MCP endpoints. The operator listener has its own loopback
//! authority and credential and shares only aggregate counters with public MCP.
mod authority;
mod body;
mod config;
mod dispatch;
pub(crate) mod oauth;
mod object;
mod stats;
#[cfg(test)]
mod tests;
mod tools;
mod wire;

use crate::{addresses::Budgets, native::origin, unplaced::Unplaced};
use axum::{
    Router,
    body::Bytes,
    extract::Request,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use central_api::{
    Error,
    wire::{Request as NativeRequest, Response as NativeResponse},
};
use central_identity::{IdentityService, Place};
use serde_json::Value;
use stats::{Outcome, Stats};
use std::{
    future::Future,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::sync::Semaphore;
use tools::Tool;
use wire::{Fault, Rpc};

pub(crate) const REQUEST_BYTES: usize = 16_384;
const RESPONSE_BYTES: usize = 524_288;
const CONCURRENT: usize = 8;
const REQUESTS_PER_MINUTE: u32 = 300;

pub use config::McpConfig;
use config::Operator;

pub(crate) trait PublicRead: Send + Sync + 'static {
    fn read(
        &self,
        request: NativeRequest,
        from: Option<crate::in_flight::Client>,
    ) -> impl Future<Output = Result<NativeResponse, Error>> + Send;
}
pub(crate) struct Public {
    pub identity: Arc<IdentityService>,
    pub budgets: Arc<Mutex<Budgets>>,
}
impl PublicRead for Public {
    async fn read(
        &self,
        request: NativeRequest,
        from: Option<crate::in_flight::Client>,
    ) -> Result<NativeResponse, Error> {
        crate::addresses::charge(&self.budgets, &request, from)?;
        self.identity
            .handle_from(request, None, from.map(Place::from))
            .await
    }
}
#[derive(Default, Clone)]
pub(crate) struct Telemetry(Arc<Stats>);
pub(crate) use stats::HandoffEvent;
impl Telemetry {
    pub(crate) fn handoff(&self, event: HandoffEvent) {
        self.0.handoff(event);
    }
}
enum Audience<R> {
    Public(R),
    Operator(Operator),
    Account(Arc<oauth::Server>),
}

struct Endpoint<R> {
    budget: Mutex<crate::browser::Book<Option<crate::in_flight::Client>>>,
    audience: Audience<R>,
    telemetry: Telemetry,
    slots: Semaphore,
    unplaced: Option<Arc<Unplaced>>,
}
pub(crate) fn public<R: PublicRead>(
    reads: R,
    stats: Telemetry,
    unplaced: Option<Arc<Unplaced>>,
) -> Router {
    endpoint(Audience::Public(reads), stats, unplaced)
}
pub(crate) fn operator(settings: Operator, stats: Telemetry) -> Router {
    endpoint(Audience::<Public>::Operator(settings), stats, None)
}
fn account(server: Arc<oauth::Server>, stats: Telemetry) -> Router {
    endpoint(Audience::<Public>::Account(server), stats, None)
}
fn endpoint<R: PublicRead>(
    audience: Audience<R>,
    telemetry: Telemetry,
    unplaced: Option<Arc<Unplaced>>,
) -> Router {
    let path = match &audience {
        Audience::Public(_) => "/mcp",
        Audience::Operator(_) => "/mcp/operator",
        Audience::Account(_) => "/mcp/account",
    };
    let state = Arc::new(Endpoint {
        audience,
        budget: Mutex::default(),
        slots: Semaphore::new(CONCURRENT),
        telemetry,
        unplaced,
    });
    Router::new().route(
        path,
        post(move |request: Request| handle(Arc::clone(&state), request)),
    )
}

struct Reply {
    status: StatusCode,
    bytes: Vec<u8>,
    outcome: Outcome,
    tool: Option<Tool>,
}
impl Reply {
    fn status(status: StatusCode, outcome: Outcome) -> Self {
        Self {
            status,
            bytes: Vec::new(),
            outcome,
            tool: None,
        }
    }
    fn json(status: StatusCode, value: &Value, outcome: Outcome, tool: Option<Tool>) -> Self {
        match serde_json::to_vec(value) {
            Ok(bytes) if bytes.len() <= RESPONSE_BYTES => Self {
                status,
                bytes,
                outcome,
                tool,
            },
            _ => Self::status(StatusCode::SERVICE_UNAVAILABLE, Outcome::Unavailable),
        }
    }
    fn fault(Fault(status, value): Fault) -> Self {
        Self::json(status, &value, Outcome::Invalid, None)
    }
}
fn check_headers(parts: &axum::http::request::Parts) -> Result<(), Reply> {
    if crate::native::single_headers(&parts.headers, "application/json").is_err() {
        return Err(Reply::status(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Outcome::Invalid,
        ));
    }
    let accepts = |mime| {
        parts
            .headers
            .get_all(header::ACCEPT)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|part| part.trim() == mime)
    };
    if !accepts("application/json") || !accepts("text/event-stream") {
        return Err(Reply::status(StatusCode::NOT_ACCEPTABLE, Outcome::Invalid));
    }

    Ok(())
}
async fn handle<R: PublicRead>(state: Arc<Endpoint<R>>, request: Request) -> Response {
    let start = Instant::now();
    let (parts, body) = request.into_parts();
    let mut input = 0;
    let from = origin(&parts.extensions, state.unplaced.as_deref());
    let reply = async {
        if !state.budget.lock().is_ok_and(|mut budget| {
            budget.charge(from, start, REQUESTS_PER_MINUTE, crate::browser::MINUTE)
        }) {
            return Reply::status(StatusCode::TOO_MANY_REQUESTS, Outcome::Busy);
        }
        let Ok(_slot) = state.slots.try_acquire() else {
            return Reply::status(StatusCode::TOO_MANY_REQUESTS, Outcome::Busy);
        };
        let mut view = match state.audience.authorize(&parts).await {
            Ok(view) => view,
            Err(reply) => return reply,
        };
        if let Err(reply) = check_headers(&parts) {
            return reply;
        }
        let (body, _permit, waited) = match body::read(&parts, body).await {
            Ok(body) => body,
            Err(reply) => return reply,
        };
        input = body.len();
        if waited {
            // A grant can expire or be withdrawn while an admitted body is arriving.
            view = match state.audience.authorize(&parts).await {
                Ok(view) => view,
                Err(reply) => return reply,
            };
        }
        if body
            .iter()
            .find(|byte| !byte.is_ascii_whitespace())
            .is_some_and(|b| *b == b'[')
        {
            return Reply::fault(wire::error(
                StatusCode::BAD_REQUEST,
                -32600,
                "Expected one JSON-RPC object",
                &Value::Null,
            ));
        }
        let rpc: Rpc = match serde_json::from_slice(&body) {
            Ok(rpc) => rpc,
            Err(error) => {
                let (code, message) = if error.is_data() {
                    (-32600, "Invalid request")
                } else {
                    (-32700, "Parse error")
                };
                return Reply::fault(wire::error(
                    StatusCode::BAD_REQUEST,
                    code,
                    message,
                    &Value::Null,
                ));
            }
        };
        let modern = match rpc.era(&parts.headers) {
            Ok(v) => v,
            Err(e) => return Reply::fault(e),
        };
        if !modern && rpc.method == "notifications/initialized" && rpc.id.is_null() {
            return Reply::status(StatusCode::ACCEPTED, Outcome::Success);
        }
        if rpc.id.is_null() {
            return Reply::fault(rpc.fault(-32600, "Request ID required"));
        }
        state.dispatch(rpc, modern, from, view).await
    }
    .await;
    state.telemetry.0.observe(
        &state.audience,
        reply.outcome,
        reply.tool,
        start.elapsed(),
        input,
        reply.bytes.len(),
    );
    if reply.status == StatusCode::UNAUTHORIZED
        && let Audience::Account(server) = &state.audience
    {
        return (
            reply.status,
            [(header::WWW_AUTHENTICATE, server.challenge())],
        )
            .into_response();
    }
    if reply.bytes.is_empty() {
        return reply.status.into_response();
    }
    (
        reply.status,
        [(header::CONTENT_TYPE, "application/json")],
        Bytes::from(reply.bytes),
    )
        .into_response()
}
