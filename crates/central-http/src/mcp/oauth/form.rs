use super::single;
use axum::{extract::Request, http::header};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use central_api::Token;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use zeroize::Zeroizing;
pub(super) fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}
pub(super) fn proof(v: &str) -> Option<[u8; 32]> {
    ((43..=128).contains(&v.len()) && v.bytes().all(unreserved))
        .then(|| Sha256::digest(v.as_bytes()).into())
}
pub(super) fn challenge(v: &str) -> Option<[u8; 32]> {
    let bytes: [u8; 32] = URL_SAFE_NO_PAD.decode(v).ok()?.try_into().ok()?;
    (URL_SAFE_NO_PAD.encode(bytes) == v).then_some(bytes)
}
pub(super) struct Form(BTreeMap<String, Zeroizing<String>>);
impl Form {
    pub(super) fn parse(b: &[u8]) -> Option<Self> {
        if b.is_empty() || b.len() > 8192 || !b.is_ascii() {
            return None;
        }
        let mut map = BTreeMap::new();
        for (k, v) in url::form_urlencoded::parse(b) {
            if k.is_empty()
                || k.len() > 64
                || !k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                || !v.is_ascii()
                || v.len() > 2048
                || map.len() >= 12
                || map
                    .insert(k.into_owned(), Zeroizing::new(v.into_owned()))
                    .is_some()
            {
                return None;
            }
        }
        Some(Self(map))
    }
    pub(super) fn take(&mut self, k: &str) -> Option<Zeroizing<String>> {
        self.0.remove(k)
    }
    pub(super) fn take_eq(&mut self, k: &str, v: &str) -> bool {
        self.take(k).is_some_and(|s| s.as_str() == v)
    }
    pub(super) fn secret(&mut self, k: &str, prefix: &str) -> Option<Token> {
        self.take(k)
            .and_then(|s| s.strip_prefix(prefix).and_then(|v| Token::from_hex(v).ok()))
    }
    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }
}
pub(super) async fn body(req: Request, browser: bool) -> Option<Form> {
    if req.uri().query().is_some()
        || req.headers().contains_key(header::AUTHORIZATION)
        || (!browser && req.headers().contains_key(header::COOKIE))
        || single(req.headers(), "content-type") != Some("application/x-www-form-urlencoded")
    {
        return None;
    }
    Form::parse(&axum::body::to_bytes(req.into_body(), 8192).await.ok()?)
}
