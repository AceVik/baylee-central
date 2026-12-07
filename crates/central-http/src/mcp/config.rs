use super::wire::single;
use axum::http::HeaderMap;
use central_api::Token;
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

/// Optional MCP section of the service's stdin configuration.
#[derive(Default, Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
pub struct McpConfig {
    /// Mount the anonymous, read-only tools on the native account listener.
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub(crate) account: Option<super::oauth::AccountConfig>,
    /// Optional dedicated local listener. Removing it revokes access at restart.
    #[serde(default)]
    pub(crate) operator: Option<Operator>,
}
#[derive(Deserialize, Zeroize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Operator {
    pub(crate) listen: String,
    pub(super) token_sha256: [u8; 32],
    pub(super) expires_at: Option<u64>,
}
impl McpConfig {
    /// Validate the operator listener as a numeric loopback socket.
    ///
    /// # Errors
    /// Invalid or non-loopback listen configuration.
    pub fn validate(&self) -> std::io::Result<()> {
        if let Some(account) = &self.account {
            account.validate()?;
        }
        self.operator
            .as_ref()
            .map(Operator::config)
            .transpose()
            .map(|_| ())
    }
}
impl McpConfig {
    /// Bind consent to the actual website listener and pass only its registration to it.
    ///
    /// # Errors
    /// Private MCP requires a configured browser listener.
    pub fn bind_consent(&mut self, site: Option<&crate::BrowserOrigin>) -> std::io::Result<Self> {
        if let Some(settings) = &mut self.account {
            site.ok_or_else(|| std::io::Error::other("private MCP requires the browser listener"))?
                .origin()
                .clone_into(&mut settings.website);
        }
        Ok(Self {
            account: self.account.clone(),
            ..Self::default()
        })
    }
}
impl Operator {
    pub(crate) fn config(&self) -> std::io::Result<central_policy::config::Config> {
        central_policy::config::Config::from_pairs([
            ("BAYLEE_CENTRAL_LISTEN", self.listen.as_str()),
            ("BAYLEE_CENTRAL_REQUEST_BYTES", "16384"),
            ("BAYLEE_CENTRAL_CONCURRENT_REQUESTS", "8"),
        ])
        .map_err(|_| std::io::Error::other("invalid local MCP operator configuration"))
    }
    pub(super) fn permits(&self, headers: &HeaderMap, now: SystemTime) -> bool {
        if self.expires_at.is_some_and(|expiry| {
            now.duration_since(UNIX_EPOCH)
                .map_or(true, |t| t.as_secs() >= expiry)
        }) {
            return false;
        }
        let Some(text) =
            single(headers, "authorization").and_then(|v| v.strip_prefix("Bearer bcm_"))
        else {
            return false;
        };
        Token::from_hex(text)
            .is_ok_and(|token| bool::from(token.digest().ct_eq(&self.token_sha256)))
    }
}
