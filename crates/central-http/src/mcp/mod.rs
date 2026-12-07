//! Read-only MCP endpoints. The operator listener has its own loopback
//! authority and credential and shares only aggregate counters with public MCP.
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
    time::{Instant, SystemTime},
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
struct Endpoint<R> {
    budget: Mutex<crate::browser::Book<Option<crate::in_flight::Client>>>,
    public: Option<R>,
    operator: Option<Operator>,
    account: Option<Arc<oauth::Server>>,
    telemetry: Telemetry,
    slots: Semaphore,
    unplaced: Option<Arc<Unplaced>>,
}
pub(crate) fn public<R: PublicRead>(
    reads: R,
    stats: Telemetry,
    unplaced: Option<Arc<Unplaced>>,
) -> Router {
    endpoint(
        "/mcp",
        Endpoint {
            budget: Mutex::default(),
            public: Some(reads),
            operator: None,
            account: None,
            telemetry: stats,
            slots: Semaphore::new(CONCURRENT),
            unplaced,
        },
    )
}
pub(crate) fn operator(settings: Operator, stats: Telemetry) -> Router {
    endpoint(
        "/mcp/operator",
        Endpoint::<Public> {
            budget: Mutex::default(),
            public: None,
            operator: Some(settings),
            account: None,
            telemetry: stats,
            slots: Semaphore::new(CONCURRENT),
            unplaced: None,
        },
    )
}
fn account(server: Arc<oauth::Server>, stats: Telemetry) -> Router {
    endpoint(
        "/mcp/account",
        Endpoint::<Public> {
            budget: Mutex::default(),
            public: None,
            operator: None,
            account: Some(server),
            telemetry: stats,
            slots: Semaphore::new(CONCURRENT),
            unplaced: None,
        },
    )
}
fn endpoint<R: PublicRead>(path: &str, state: Endpoint<R>) -> Router {
    let state = Arc::new(state);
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
fn check_headers(
    operator: Option<&Operator>,
    account: bool,
    parts: &axum::http::request::Parts,
) -> Result<(), Reply> {
    if parts.uri.query().is_some() || parts.headers.contains_key(header::COOKIE) {
        return Err(Reply::status(StatusCode::FORBIDDEN, Outcome::Denied));
    }
    if let Some(auth) = operator {
        if [
            "forwarded",
            "x-forwarded-for",
            "x-forwarded-host",
            "x-forwarded-proto",
        ]
        .iter()
        .any(|key| parts.headers.contains_key(*key))
        {
            return Err(Reply::status(StatusCode::FORBIDDEN, Outcome::Denied));
        }
        if !auth.permits(&parts.headers, SystemTime::now()) {
            return Err(Reply::status(StatusCode::UNAUTHORIZED, Outcome::Denied));
        }
    } else if !account && parts.headers.contains_key(header::AUTHORIZATION) {
        return Err(Reply::status(StatusCode::FORBIDDEN, Outcome::Denied));
    }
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
    let operator = state.operator.is_some();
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
        let view = match state.private_view(&parts).await {
            Ok(view) => view,
            Err(reply) => return reply,
        };
        if let Err(reply) = check_headers(state.operator.as_ref(), state.account.is_some(), &parts)
        {
            return reply;
        }
        let Ok(body) = axum::body::to_bytes(body, REQUEST_BYTES).await else {
            return Reply::status(StatusCode::PAYLOAD_TOO_LARGE, Outcome::Invalid);
        };
        input = body.len();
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
        if state.account.is_some() {
            2
        } else {
            usize::from(operator)
        },
        reply.outcome,
        reply.tool,
        start.elapsed(),
        input,
        reply.bytes.len(),
    );
    if reply.status == StatusCode::UNAUTHORIZED
        && let Some(server) = &state.account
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
impl<R> Endpoint<R> {
    async fn private_view(
        &self,
        parts: &axum::http::request::Parts,
    ) -> Result<Option<central_identity::mcp_oauth::SelfView>, Reply> {
        let Some(server) = &self.account else {
            return Ok(None);
        };
        if parts.uri.query().is_some() || parts.headers.contains_key(header::COOKIE) {
            return Err(Reply::status(StatusCode::FORBIDDEN, Outcome::Denied));
        }
        server
            .authenticate(&parts.headers)
            .await
            .map(Some)
            .map_err(|error| match error {
                Error::Rejected => Reply::status(StatusCode::UNAUTHORIZED, Outcome::Denied),
                _ => Reply::status(StatusCode::SERVICE_UNAVAILABLE, Outcome::Unavailable),
            })
    }
}
