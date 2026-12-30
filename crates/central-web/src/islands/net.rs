//! Requests from the browser to this origin: same-origin, without a
//! referrer, never following a redirect, never cached; only Central's
//! account requests carry the session cookie.

/// Whether a request carries the session cookie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Credentials {
    /// No cookie: public endpoints (the contact form, the Impressum).
    Omit,
    /// The `__Host-central` cookie: Central's browser surface.
    SameOrigin,
}

/// An answer: its status and its body as text.
pub type Answer = (u16, String);

/// The browser could not send the request or read its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsent;

/// Sends a request; `body`, when given, is JSON. `Err` when the browser
/// could not send it or read the answer (no network, a redirect).
#[cfg(target_arch = "wasm32")]
pub async fn request(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, &str)],
    credentials: Credentials,
) -> Result<Answer, Unsent> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        ReferrerPolicy, RequestCache, RequestCredentials, RequestInit, RequestRedirect, Response,
    };

    let init = RequestInit::new();
    init.set_method(method);
    init.set_credentials(match credentials {
        Credentials::Omit => RequestCredentials::Omit,
        Credentials::SameOrigin => RequestCredentials::SameOrigin,
    });
    init.set_redirect(RequestRedirect::Error);
    init.set_referrer_policy(ReferrerPolicy::NoReferrer);
    init.set_cache(RequestCache::NoStore);
    if let Some(body) = body {
        init.set_body(&JsValue::from_str(body));
    }
    let request = web_sys::Request::new_with_str_and_init(url, &init).map_err(|_| Unsent)?;
    if body.is_some() {
        request
            .headers()
            .set("Content-Type", "application/json")
            .map_err(|_| Unsent)?;
    }
    for (name, value) in headers {
        request.headers().set(name, value).map_err(|_| Unsent)?;
    }
    let window = web_sys::window().ok_or(Unsent)?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| Unsent)?
        .dyn_into()
        .map_err(|_| Unsent)?;
    let text = JsFuture::from(response.text().map_err(|_| Unsent)?)
        .await
        .map_err(|_| Unsent)?;
    Ok((response.status(), text.as_string().unwrap_or_default()))
}

/// Sends a picture (`docs/accounts/profile-pictures.md`): `PUT` of `blob` with its
/// media type, on this origin, with the session cookie and
/// `X-Baylee-Central: 1`. `Err` when the browser could not send it or read
/// the answer.
#[cfg(target_arch = "wasm32")]
pub async fn put_blob(url: &str, blob: &web_sys::Blob, kind: &str) -> Result<Answer, Unsent> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        ReferrerPolicy, RequestCache, RequestCredentials, RequestInit, RequestRedirect, Response,
    };

    let init = RequestInit::new();
    init.set_method("PUT");
    init.set_credentials(RequestCredentials::SameOrigin);
    init.set_redirect(RequestRedirect::Error);
    init.set_referrer_policy(ReferrerPolicy::NoReferrer);
    init.set_cache(RequestCache::NoStore);
    init.set_body(blob);
    let request = web_sys::Request::new_with_str_and_init(url, &init).map_err(|_| Unsent)?;
    request
        .headers()
        .set("Content-Type", kind)
        .map_err(|_| Unsent)?;
    request
        .headers()
        .set("X-Baylee-Central", "1")
        .map_err(|_| Unsent)?;
    let window = web_sys::window().ok_or(Unsent)?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| Unsent)?
        .dyn_into()
        .map_err(|_| Unsent)?;
    let text = JsFuture::from(response.text().map_err(|_| Unsent)?)
        .await
        .map_err(|_| Unsent)?;
    Ok((response.status(), text.as_string().unwrap_or_default()))
}

/// On the server nothing is ever sent: islands only send from the browser.
#[cfg(not(target_arch = "wasm32"))]
pub fn request(
    _method: &str,
    _url: &str,
    _body: Option<&str>,
    _headers: &[(&str, &str)],
    _credentials: Credentials,
) -> std::future::Ready<Result<Answer, Unsent>> {
    std::future::ready(Err(Unsent))
}
