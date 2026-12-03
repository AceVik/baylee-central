//! The assistant's settings as an administrator sets them on the website
//! (`docs/assistant.md` §8): the provider, its key, the tiers and the
//! budgets. Both the page and Central hold them to [`Settings::check`].
//!
//! The provider's key travels in one request only, as a [`ProviderKey`]:
//! checked for its shape when it is read, zeroed when dropped, redacted in
//! `Debug`. No answer carries it or any part of it.
use super::{Fault, MAX_PROVIDER_CHARS, MAX_WITHIN_SECS, Tier, dns_name, link_shaped, one_line};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// The longest base URL, in characters.
pub const MAX_BASE_URL_CHARS: usize = 200;
/// The longest model name, in characters.
pub const MAX_MODEL_CHARS: usize = 100;
/// The shortest key, in characters.
pub const MIN_KEY_CHARS: usize = 20;
/// The longest key, in characters.
pub const MAX_KEY_CHARS: usize = 255;
/// The smallest token cap of a tier.
pub const MIN_TOKENS: u32 = 256;
/// The largest token cap of a tier.
pub const MAX_TOKENS: u32 = 32_768;
/// The shortest time of a tier, in seconds.
pub const MIN_WITHIN_SECS: u16 = 5;
/// The most requests an account may make a UTC day.
pub const MAX_DAILY_PER_ACCOUNT: u16 = 500;
/// The most requests running at once for everyone.
pub const MAX_RUNNING: u8 = 32;
/// The most requests everyone together may make a UTC day.
pub const MAX_DAILY_ALL: u32 = 100_000;

/// The kind of API: all speak the chat-completions dialect `OpenAI` made, and the
/// kind decides only what differs between their endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiKind {
    /// `DeepSeek`'s API.
    DeepSeek,
    /// Google's Gemini API, through its OpenAI-compatible endpoint.
    Gemini,
    /// `OpenAI`'s API.
    OpenAi,
    /// Another endpoint of the same dialect.
    Compatible,
}

impl ApiKind {
    /// Every kind, as the page lists them.
    pub const ALL: [Self; 4] = [Self::DeepSeek, Self::Gemini, Self::OpenAi, Self::Compatible];

    /// The wire word, which the database stores too.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::DeepSeek => "deep_seek",
            Self::Gemini => "gemini",
            Self::OpenAi => "open_ai",
            Self::Compatible => "compatible",
        }
    }

    /// The kind a stored word names.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// The base URL the page fills in when the kind is chosen.
    #[must_use]
    pub const fn preset_url(self) -> Option<&'static str> {
        match self {
            Self::DeepSeek => Some("https://api.deepseek.com/v1"),
            Self::Gemini => Some("https://generativelanguage.googleapis.com/v1beta/openai"),
            Self::OpenAi => Some("https://api.openai.com/v1"),
            Self::Compatible => None,
        }
    }

    /// The display name the page fills in when the kind is chosen.
    #[must_use]
    pub const fn preset_name(self) -> Option<&'static str> {
        match self {
            Self::DeepSeek => Some("DeepSeek"),
            Self::Gemini => Some("Google Gemini"),
            Self::OpenAi => Some("OpenAI"),
            Self::Compatible => None,
        }
    }

    /// Whether the endpoint takes the token cap as `max_completion_tokens`
    /// (`OpenAI`'s own, which refuses `max_tokens` for its current models)
    /// rather than `max_tokens` (every other kind).
    #[must_use]
    pub const fn completion_tokens(self) -> bool {
        matches!(self, Self::OpenAi)
    }
}

/// How much a tier lets the model reason, sent as `reasoning_effort`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    /// Little.
    Low,
    /// Some.
    Medium,
    /// Much.
    High,
}

impl Effort {
    /// Every effort, least first.
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    /// The word the endpoint and the database take.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// The effort a stored word names.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effort| effort.word() == word)
    }
}

/// One tier's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierSettings {
    /// Whether players are offered it.
    pub offered: bool,
    /// The reasoning effort sent, or none sent.
    pub effort: Option<Effort>,
    /// The most tokens the model may write, [`MIN_TOKENS`] to [`MAX_TOKENS`].
    pub max_tokens: u32,
    /// The longest a call takes before it fails, [`MIN_WITHIN_SECS`] to
    /// [`MAX_WITHIN_SECS`] seconds.
    pub within_secs: u16,
}

/// The assistant's settings, without the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Whether anything is offered. On needs a key and an offered tier.
    pub enabled: bool,
    /// The kind of API.
    pub api: ApiKind,
    /// `https://`, a DNS name, a path; no user, port, query, fragment or
    /// trailing `/` ([`base_url_shape`]).
    pub base_url: String,
    /// The model's name at the provider.
    pub model: String,
    /// The provider's name as players read it.
    pub provider: String,
    /// The tiers: `low`, `medium`, `high`, in that order.
    pub tiers: [TierSettings; 3],
    /// Requests an account may make a UTC day, 0 to
    /// [`MAX_DAILY_PER_ACCOUNT`].
    pub daily_per_account: u16,
    /// Requests running at once for everyone, 1 to [`MAX_RUNNING`].
    pub running: u8,
    /// Requests everyone together may make a UTC day, 0 to
    /// [`MAX_DAILY_ALL`].
    pub daily_all: u32,
}

impl Default for Settings {
    /// Off, `DeepSeek`'s endpoint, and the budgets of `docs/assistant.md` §5.
    fn default() -> Self {
        let tier = |effort, max_tokens, within_secs| TierSettings {
            offered: true,
            effort: Some(effort),
            max_tokens,
            within_secs,
        };
        Self {
            enabled: false,
            api: ApiKind::DeepSeek,
            base_url: "https://api.deepseek.com/v1".into(),
            model: "deepseek-flash".into(),
            provider: "DeepSeek".into(),
            tiers: [
                tier(Effort::Low, 2_048, 20),
                tier(Effort::Medium, 4_096, 45),
                tier(Effort::High, 8_192, 90),
            ],
            daily_per_account: 30,
            running: 8,
            daily_all: 2_000,
        }
    }
}

impl Settings {
    /// `tier`'s settings.
    #[must_use]
    pub const fn tier(&self, tier: Tier) -> &TierSettings {
        match tier {
            Tier::Low => &self.tiers[0],
            Tier::Medium => &self.tiers[1],
            Tier::High => &self.tiers[2],
        }
    }

    /// The host of the base URL, which a key is bound to.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        base_url_host(&self.base_url)
    }

    /// Holds every setting to its range. Whether a key is set is the
    /// store's to check, since this type carries none.
    ///
    /// # Errors
    /// The first setting out of its range.
    pub fn check(&self) -> Result<(), Fault> {
        if !base_url_shape(&self.base_url) {
            return Err(Fault::Url);
        }
        if !model_shape(&self.model) {
            return Err(Fault::Line("model"));
        }
        if !one_line(&self.provider, MAX_PROVIDER_CHARS) {
            return Err(Fault::Line("provider"));
        }
        if link_shaped(&self.provider) {
            return Err(Fault::Link);
        }
        for tier in &self.tiers {
            if !(MIN_TOKENS..=MAX_TOKENS).contains(&tier.max_tokens) {
                return Err(Fault::Range("max_tokens"));
            }
            if !(MIN_WITHIN_SECS..=MAX_WITHIN_SECS).contains(&tier.within_secs) {
                return Err(Fault::Range("within_secs"));
            }
        }
        if self.enabled && !self.tiers.iter().any(|tier| tier.offered) {
            return Err(Fault::List("tiers"));
        }
        if self.daily_per_account > MAX_DAILY_PER_ACCOUNT {
            return Err(Fault::Range("daily_per_account"));
        }
        if !(1..=MAX_RUNNING).contains(&self.running) {
            return Err(Fault::Range("running"));
        }
        if self.daily_all > MAX_DAILY_ALL {
            return Err(Fault::Range("daily_all"));
        }
        Ok(())
    }
}

/// Whether `url` is a base URL Central calls: `https://`, a lower-case DNS
/// name ([`dns_name`]), then nothing or a path of `A-Z a-z 0-9 . _ ~ - /`
/// without an empty or `..` segment, no trailing `/`, at most
/// [`MAX_BASE_URL_CHARS`] characters. Where it resolves is checked at the
/// call: public addresses on port 443 only.
#[must_use]
pub fn base_url_shape(url: &str) -> bool {
    if url.len() > MAX_BASE_URL_CHARS {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    dns_name(host)
        && (path.is_empty()
            || path.split('/').all(|segment| {
                !segment.is_empty()
                    && segment != ".."
                    && segment != "."
                    && segment.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-')
                    })
            }))
}

/// The host of a base URL of the right shape.
#[must_use]
pub fn base_url_host(url: &str) -> Option<&str> {
    if !base_url_shape(url) {
        return None;
    }
    url.strip_prefix("https://")?.split('/').next()
}

/// Whether `model` is 1 to [`MAX_MODEL_CHARS`] of `A-Z a-z 0-9 . _ : / -`.
#[must_use]
pub fn model_shape(model: &str) -> bool {
    (1..=MAX_MODEL_CHARS).contains(&model.len())
        && model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-'))
}

/// A provider's API key: [`MIN_KEY_CHARS`] to [`MAX_KEY_CHARS`] visible
/// ASCII characters. Not clonable, zeroed when dropped, redacted in `Debug`.
#[derive(Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
pub struct ProviderKey(String);

impl fmt::Debug for ProviderKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProviderKey(<redacted>)")
    }
}

impl ProviderKey {
    /// A key of the right shape.
    ///
    /// # Errors
    /// [`Fault::Line`] for any other; the value is zeroed either way.
    pub fn new(key: String) -> Result<Self, Fault> {
        let key = Zeroizing::new(key);
        if !(MIN_KEY_CHARS..=MAX_KEY_CHARS).contains(&key.len())
            || !key.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Fault::Line("key"));
        }
        Ok(Self(key.as_str().to_owned()))
    }

    /// The key, for the one header it goes into and the seal it is kept in.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Serialize for ProviderKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ProviderKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Zeroizing::new(String::deserialize(deserializer)?);
        Self::new(text.as_str().to_owned()).map_err(|_| de::Error::custom("invalid provider key"))
    }
}

/// What a save does with the key.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeyChange {
    /// Keep the key; refused when the base URL's host changes.
    Keep,
    /// Seal this key for the base URL's host.
    Set {
        /// The key.
        value: ProviderKey,
    },
    /// Remove the key; only with the assistant switched off.
    Remove,
}

/// What the page learns about the key; by default, that none is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyState {
    /// The host the key is bound to; none without a key.
    pub host: Option<String>,
    /// When it was set, in Unix seconds; none without a key.
    pub set_at: Option<i64>,
    /// A key is stored but does not open under this service's secret (a
    /// database restored under another installation's): enter it again.
    pub unreadable: bool,
}

#[cfg(test)]
mod tests;
