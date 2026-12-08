//! Registered public client, S256 code flow and RFC 9728/8414 discovery.
//! Only the browser listener hosts the user's consent and withdrawal forms.
mod consent;
mod form;
#[cfg(test)]
mod tests;

use super::{Telemetry, wire::single};
use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use central_api::{Error, Token};
use central_identity::{
    IdentityService,
    mcp_oauth::{Registration, SelfView},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;
use url::Url;
use zeroize::Zeroize;

const RESOURCE: &str = "/mcp/account";
const METADATA: &str = "/.well-known/oauth-protected-resource/mcp/account";
const SCOPE: &str = "account.self.read";
const CONSENT: &str = "/api/oauth/authorize";
const WITHDRAW: &str = "/api/oauth/grants";
const TOKEN: &str = "/oauth/token";
const REVOKE: &str = "/oauth/revoke";

#[derive(Clone, Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AccountConfig {
    client_id: String,
    client_name: String,
    redirect_uri: String,
    #[serde(skip)]
    pub(crate) website: String,
}
impl AccountConfig {
    pub(crate) fn validate(&self) -> io::Result<()> {
        let invalid = || io::Error::other("invalid private MCP public client registration");
        let url = Url::parse(&self.redirect_uri).map_err(|_| invalid())?;
        let secure = url.scheme() == "https"
            || (url.scheme() == "http"
                && match url.host() {
                    Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                    Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                    _ => false,
                });
        if !secure
            || url.host().is_none()
            || url.as_str() != self.redirect_uri
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || self.redirect_uri.len() > 2048
            || !(1..=128).contains(&self.client_id.len())
            || !self.client_id.bytes().all(form::unreserved)
            || !(1..=80).contains(&self.client_name.len())
            || !self
                .client_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b'.'))
        {
            return Err(invalid());
        }
        Ok(())
    }
}
pub(super) struct Server {
    config: AccountConfig,
    identity: Arc<IdentityService>,
    resource: String,
    slots: Semaphore,
    budget: Mutex<crate::browser::Book<Option<crate::in_flight::Client>>>,
}
impl Server {
    fn new(config: AccountConfig, identity: Arc<IdentityService>) -> Arc<Self> {
        Arc::new(Self {
            resource: format!("{}{RESOURCE}", identity.issuer_origin()),
            config,
            identity,
            slots: Semaphore::new(8),
            budget: Mutex::default(),
        })
    }
    fn registration(&self) -> Registration<'_> {
        Registration {
            resource: &self.resource,
            client_id: &self.config.client_id,
            redirect_uri: &self.config.redirect_uri,
        }
    }
    pub(super) fn challenge(&self) -> String {
        format!(
            "Bearer resource_metadata=\"{}{METADATA}\", scope=\"{SCOPE}\"",
            self.identity.issuer_origin()
        )
    }
    pub(super) async fn authenticate(
        &self,
        headers: &axum::http::HeaderMap,
    ) -> Result<SelfView, Error> {
        let token = single(headers, "authorization")
            .and_then(|v| v.strip_prefix("Bearer bcu_"))
            .and_then(|v| Token::from_hex(v).ok())
            .ok_or(Error::Rejected)?;
        self.identity
            .mcp_grants()
            .read(self.registration(), &token)
            .await
    }
    fn permit(&self, req: &Request) -> Option<tokio::sync::SemaphorePermit<'_>> {
        let origin = crate::native::origin(req.extensions(), None).or_else(|| {
            req.extensions()
                .get::<crate::browser::Peer>()
                .filter(|p| p.0.ip().is_loopback())
                .and_then(|_| crate::in_flight::forwarded(req.headers()))
        });
        if !self
            .budget
            .lock()
            .is_ok_and(|mut b| b.charge(origin, Instant::now(), 120, crate::browser::MINUTE))
        {
            return None;
        }
        self.slots.try_acquire().ok()
    }
}
pub(crate) fn native(
    config: AccountConfig,
    identity: Arc<IdentityService>,
    stats: Telemetry,
) -> Router {
    let server = Server::new(config, identity);
    Router::new()
        .route(METADATA, get(resource_metadata))
        .route(
            "/.well-known/oauth-authorization-server",
            get(issuer_metadata),
        )
        .route(TOKEN, post(exchange))
        .route(REVOKE, post(revoke))
        .with_state(server.clone())
        .merge(super::account(server, stats))
}
pub(crate) fn browser(config: AccountConfig, identity: Arc<IdentityService>) -> Router {
    Router::new()
        .route(CONSENT, get(consent::prompt).post(consent::decide))
        .route(WITHDRAW, get(consent::manage).post(consent::withdraw))
        .with_state(Server::new(config, identity))
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(5),
        ))
        .layer(axum::middleware::from_fn(crate::boundary::headers))
}
fn busy() -> Response {
    fault(StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable")
}
fn json(status: StatusCode, value: &Value) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        value.to_string(),
    )
        .into_response()
}
fn fault(status: StatusCode, code: &'static str) -> Response {
    json(status, &json!({"error":code}))
}
fn invalid() -> Response {
    fault(StatusCode::BAD_REQUEST, "invalid_request")
}
fn failure(error: Error) -> Response {
    if error == Error::Rejected {
        fault(StatusCode::BAD_REQUEST, "invalid_grant")
    } else {
        fault(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable")
    }
}
async fn resource_metadata(State(s): State<Arc<Server>>) -> Response {
    json(
        StatusCode::OK,
        &json!({"resource":s.resource,"authorization_servers":[s.identity.issuer_origin()],"scopes_supported":[SCOPE],"bearer_methods_supported":["header"]}),
    )
}
async fn issuer_metadata(State(s): State<Arc<Server>>) -> Response {
    let origin = s.identity.issuer_origin();
    json(
        StatusCode::OK,
        &json!({"issuer":origin,"authorization_endpoint":format!("{}{CONSENT}",s.config.website),"token_endpoint":format!("{origin}{TOKEN}"),"revocation_endpoint":format!("{origin}{REVOKE}"),"response_types_supported":["code"],"grant_types_supported":["authorization_code"],"token_endpoint_auth_methods_supported":["none"],"revocation_endpoint_auth_methods_supported":["none"],"code_challenge_methods_supported":["S256"],"scopes_supported":[SCOPE],"authorization_response_iss_parameter_supported":true}),
    )
}
async fn exchange(State(s): State<Arc<Server>>, req: Request) -> Response {
    let Some(_slot) = s.permit(&req) else {
        return busy();
    };
    let Some(mut f) = form::body(req, false).await else {
        return invalid();
    };
    if !f.take_eq("client_id", &s.config.client_id)
        || !f.take_eq("redirect_uri", &s.config.redirect_uri)
        || !f.take_eq("resource", &s.resource)
        || !f.take_eq("grant_type", "authorization_code")
    {
        return invalid();
    }
    let (Some(code), Some(proof)) = (
        f.secret("code", "bcc_"),
        f.take("code_verifier").and_then(|v| form::proof(&v)),
    ) else {
        return invalid();
    };
    if !f.empty() {
        return invalid();
    }
    let access = match Token::generate() {
        Ok(v) => v,
        Err(e) => return failure(e),
    };
    match s
        .identity
        .mcp_grants()
        .exchange(s.registration(), &code, proof, &access)
        .await
    {
        Ok(seconds) => json(
            StatusCode::OK,
            &json!({"access_token":format!("bcu_{}",access.hex().as_str()),"token_type":"Bearer","expires_in":seconds,"scope":SCOPE}),
        ),
        Err(e) => failure(e),
    }
}
async fn revoke(State(s): State<Arc<Server>>, req: Request) -> Response {
    let Some(_slot) = s.permit(&req) else {
        return busy();
    };
    let Some(mut f) = form::body(req, false).await else {
        return invalid();
    };
    if !f.take_eq("client_id", &s.config.client_id) {
        return invalid();
    }
    let _hint = f.take("token_type_hint");
    let Some(raw) = f.take("token") else {
        return invalid();
    };
    if !f.empty() {
        return invalid();
    }
    if let Some(token) = raw
        .strip_prefix("bcu_")
        .and_then(|v| Token::from_hex(v).ok())
        && let Err(e) = s
            .identity
            .mcp_grants()
            .revoke(s.registration(), &token)
            .await
    {
        return failure(e);
    }
    StatusCode::OK.into_response()
}
