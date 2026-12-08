use super::{CONSENT, SCOPE, Server, WITHDRAW, failure, form, invalid, single};
use axum::{
    extract::{Request, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use central_api::{Error, Token};
use std::sync::Arc;
use url::Url;

fn allowed(req: &Request, s: &Server, post: bool) -> bool {
    let site = &s.config.website;
    req.extensions()
        .get::<crate::browser::Peer>()
        .is_some_and(|p| p.0.ip().is_loopback())
        && req.uri().scheme().is_none()
        && req.uri().authority().is_none()
        && single(req.headers(), "host") == site.split_once("://").map(|(_, h)| h)
        && !req.headers().contains_key(header::AUTHORIZATION)
        && (!post
            || (single(req.headers(), "origin") == Some(site.as_str())
                && (!req.headers().contains_key("sec-fetch-site")
                    || single(req.headers(), "sec-fetch-site") == Some("same-origin"))))
}
fn blocked() -> Response {
    StatusCode::FORBIDDEN.into_response()
}
fn page(title: &str, body: &str) -> Response {
    Html(format!("<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width, initial-scale=1'><title>{title} · Baylee Central</title><main><h1>{title}</h1>{body}</main></html>")).into_response()
}
fn sign_in() -> Response {
    page(
        "Sign in to Baylee Central",
        "<p><a href='/account' target='_blank' rel='noopener noreferrer'>Open your Baylee account</a> and sign in. Then return to this tab and <a href=''>reload this request</a>.</p>",
    )
}
pub(super) async fn prompt(State(s): State<Arc<Server>>, req: Request) -> Response {
    if !allowed(&req, &s, false) {
        return blocked();
    }
    let Some(_slot) = s.permit(&req) else {
        return super::busy();
    };
    let Some(mut f) = req
        .uri()
        .query()
        .and_then(|q| form::Form::parse(q.as_bytes()))
    else {
        return invalid();
    };
    if !f.take_eq("client_id", &s.config.client_id)
        || !f.take_eq("redirect_uri", &s.config.redirect_uri)
        || !f.take_eq("scope", SCOPE)
        || !f.take_eq("response_type", "code")
        || !f.take_eq("resource", &s.resource)
        || !f.take_eq("code_challenge_method", "S256")
    {
        return invalid();
    }
    let Some(challenge) = f.take("code_challenge").and_then(|v| form::challenge(&v)) else {
        return invalid();
    };
    let state = f.take("state");
    if !f.empty()
        || state.as_ref().is_some_and(|s| {
            s.is_empty() || s.len() > 256 || !s.bytes().all(|b| b.is_ascii_graphic())
        })
    {
        return invalid();
    }
    let Some(browser) = crate::browser::cookie(req.headers()) else {
        return sign_in();
    };
    let pending = match Token::generate() {
        Ok(t) => t,
        Err(e) => return failure(e),
    };
    match s
        .identity
        .mcp_grants()
        .begin(
            s.registration(),
            &browser,
            &pending,
            challenge,
            state.as_ref().map(|s| s.as_str()),
        )
        .await
    {
        Ok(()) => page(
            "Allow account access?",
            &format!(
                "<p><strong>{}</strong> wants to read your Baylee display name, player tag, and the date you set your display name. Access expires within ten minutes. You can withdraw it on the <a href='{WITHDRAW}'>connected app page</a>.</p><form method=post action='{CONSENT}'><input type=hidden name=prompt value='bcp_{}'><button name=decision value=deny>Deny</button> <button name=decision value=allow>Allow read access</button></form>",
                s.config.client_name,
                pending.hex().as_str()
            ),
        ),
        Err(Error::Rejected) => sign_in(),
        Err(e) => failure(e),
    }
}
pub(super) async fn decide(State(s): State<Arc<Server>>, req: Request) -> Response {
    if !allowed(&req, &s, true) {
        return blocked();
    }
    let Some(_slot) = s.permit(&req) else {
        return super::busy();
    };
    let Some(browser) = crate::browser::cookie(req.headers()) else {
        return blocked();
    };
    let Some(mut f) = form::body(req, true).await else {
        return invalid();
    };
    let Some(pending) = f.secret("prompt", "bcp_") else {
        return invalid();
    };
    let code = match f.take("decision").as_ref().map(|s| s.as_str()) {
        Some("allow") => match Token::generate() {
            Ok(t) => Some(t),
            Err(e) => return failure(e),
        },
        Some("deny") => None,
        _ => return invalid(),
    };
    if !f.empty() {
        return invalid();
    }
    let state = match s
        .identity
        .mcp_grants()
        .decide(s.registration(), &browser, &pending, code.as_ref())
        .await
    {
        Ok(v) => v,
        Err(e) => return failure(e),
    };
    let Ok(mut location) = Url::parse(&s.config.redirect_uri) else {
        return invalid();
    };
    {
        let mut q = location.query_pairs_mut();
        q.append_pair("iss", s.identity.issuer_origin());
        if let Some(state) = state {
            q.append_pair("state", &state);
        }
        if let Some(code) = code {
            q.append_pair("code", &format!("bcc_{}", code.hex().as_str()));
        } else {
            q.append_pair("error", "access_denied");
        }
    }
    (
        StatusCode::SEE_OTHER,
        [(header::LOCATION, location.as_str())],
    )
        .into_response()
}
pub(super) async fn manage(State(s): State<Arc<Server>>, req: Request) -> Response {
    if !allowed(&req, &s, false) || req.uri().query().is_some() {
        return blocked();
    }
    if crate::browser::cookie(req.headers()).is_none() {
        return sign_in();
    }
    page(
        "Connected app",
        &format!(
            "<p>Withdraw all pending or active account read permissions for {}.</p><form method=post action='{WITHDRAW}'><button name=decision value=withdraw>Withdraw access</button></form>",
            s.config.client_name
        ),
    )
}
pub(super) async fn withdraw(State(s): State<Arc<Server>>, req: Request) -> Response {
    if !allowed(&req, &s, true) {
        return blocked();
    }
    let Some(_slot) = s.permit(&req) else {
        return super::busy();
    };
    let Some(browser) = crate::browser::cookie(req.headers()) else {
        return blocked();
    };
    let Some(mut f) = form::body(req, true).await else {
        return invalid();
    };
    if !f.take_eq("decision", "withdraw") || !f.empty() {
        return invalid();
    }
    match s
        .identity
        .mcp_grants()
        .withdraw(s.registration(), &browser)
        .await
    {
        Ok(()) => page(
            "Access withdrawn",
            "<p>This app needs your approval before it can read your account again.</p>",
        ),
        Err(Error::Rejected) => sign_in(),
        Err(e) => failure(e),
    }
}
