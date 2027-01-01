//! The assistant's settings as an administrator sets them on the website
//! (`docs/website/assistant-settings.md` §8): the provider, its key, the tiers and the
//! budgets. Both the page and Central hold them to [`Settings::check`].
//!
//! The provider's key travels in one request only, as a [`ProviderKey`]:
//! checked for its shape when it is read, zeroed when dropped, redacted in
//! `Debug`. No answer carries it or any part of it.
use super::{Fault, MAX_PROVIDER_CHARS, MAX_WITHIN_SECS, Tier, dns_name, link_marked, one_line};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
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
/// The largest token cap of a tier: 2¹⁷, as much as the largest models
/// write in one answer.
pub const MAX_TOKENS: u32 = 131_072;
/// The shortest time of a tier, in seconds.
pub const MIN_WITHIN_SECS: u16 = 5;
/// The longest time of a tier, in seconds: 2¹⁰, for a slow model on the
/// operator's own machine. An offer and a started job say at most
/// [`MAX_WITHIN_SECS`] of it ([`said_secs`]).
pub const MAX_TIER_SECS: u16 = 1_024;
/// The most requests an account may make a UTC day: 2¹⁴.
pub const MAX_DAILY_PER_ACCOUNT: u16 = 16_384;
/// The most requests running at once for everyone: 2⁷.
pub const MAX_RUNNING: u8 = 128;
/// The most requests everyone together may make a UTC day: 2²⁰.
pub const MAX_DAILY_ALL: u32 = 1_048_576;

/// The kind of API: Anthropic's speaks its own Messages API, every other kind the
/// chat-completions dialect `OpenAI` made; the kind decides the dialect and
/// what differs between the endpoints of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiKind {
    /// `DeepSeek`'s API.
    DeepSeek,
    /// Google's Gemini API, through its OpenAI-compatible endpoint.
    Gemini,
    /// `OpenAI`'s API.
    OpenAi,
    /// Anthropic's Messages API (owner, 4.12.2026).
    Anthropic,
    /// Another endpoint of the chat-completions dialect.
    Compatible,
}

impl ApiKind {
    /// Every kind, as the page lists them.
    pub const ALL: [Self; 5] = [
        Self::DeepSeek,
        Self::Gemini,
        Self::OpenAi,
        Self::Anthropic,
        Self::Compatible,
    ];

    /// The wire word, which the database stores too.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::DeepSeek => "deep_seek",
            Self::Gemini => "gemini",
            Self::OpenAi => "open_ai",
            Self::Anthropic => "anthropic",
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
            Self::Anthropic => Some("https://api.anthropic.com/v1"),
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
            Self::Anthropic => Some("Anthropic"),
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

    /// Whether the endpoint speaks Anthropic's Messages API rather than chat
    /// completions.
    #[must_use]
    pub const fn messages(self) -> bool {
        matches!(self, Self::Anthropic)
    }
}

/// How much a tier lets the model reason, sent as `reasoning_effort`, or as
/// `output_config.effort` to the Messages API.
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
    /// [`MAX_TIER_SECS`] seconds.
    pub within_secs: u16,
}

/// The time `within_secs` as an offer and a started job say it: at most
/// [`MAX_WITHIN_SECS`]. Clients read the time to show how far a job is and
/// take no longer one for a plausible answer (`central-client`), while the
/// job itself may run for all of `within_secs`: a client keeps asking how
/// its job stands until Central says it ended.
#[must_use]
pub const fn said_secs(within_secs: u16) -> u16 {
    if within_secs > MAX_WITHIN_SECS {
        MAX_WITHIN_SECS
    } else {
        within_secs
    }
}

/// The assistant's settings, without the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Whether anything is offered. On needs an offered tier; the key is
    /// optional (a server that wants none is asked without).
    pub enabled: bool,
    /// The kind of API.
    pub api: ApiKind,
    /// `https://` and a DNS name, or `http://` and a local host, then an
    /// optional port and a path; no user, query, fragment or trailing `/`
    /// ([`BaseUrl::parse`]).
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
    /// Off, `DeepSeek`'s endpoint, and the budgets of `docs/website/assistant-settings.md` §5.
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

    /// The host of the base URL, with its port where one is named, which a
    /// key is bound to.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        base_url_host(&self.base_url)
    }

    /// Whether the base URL is a local one: `http://` to Central's own
    /// machine or a network it reaches privately ([`local_host`]).
    #[must_use]
    pub fn local(&self) -> bool {
        base_url_local(&self.base_url)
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
        // Stored settings are held to this again when they are read, and an
        // operator's name may well be "z.example/model": no domain is looked
        // for, or an update would switch the assistant off.
        if link_marked(&self.provider) {
            return Err(Fault::Link);
        }
        for tier in &self.tiers {
            if !(MIN_TOKENS..=MAX_TOKENS).contains(&tier.max_tokens) {
                return Err(Fault::Range("max_tokens"));
            }
            if !(MIN_WITHIN_SECS..=MAX_TIER_SECS).contains(&tier.within_secs) {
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

/// Whether `url` is a base URL Central may call ([`BaseUrl::parse`]).
#[must_use]
pub fn base_url_shape(url: &str) -> bool {
    BaseUrl::parse(url).is_some()
}

/// The host of a base URL of the right shape, with its port where one is
/// named: what a key is bound to.
#[must_use]
pub fn base_url_host(url: &str) -> Option<&str> {
    BaseUrl::parse(url).map(|base| base.authority)
}

/// Whether a base URL of the right shape is a local one (`http://`).
#[must_use]
pub fn base_url_local(url: &str) -> bool {
    BaseUrl::parse(url).is_some_and(|base| base.local)
}

/// A base URL Central calls, taken apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseUrl<'a> {
    /// `http://` to Central's own machine or a network it reaches privately,
    /// not `https://` to a public name.
    pub local: bool,
    /// The host, with `:port` where one is named.
    pub authority: &'a str,
}

impl<'a> BaseUrl<'a> {
    /// Takes `url` apart if it is a base URL Central may call, at most
    /// [`MAX_BASE_URL_CHARS`] characters:
    ///
    /// - `https://` and a lower-case DNS name ([`dns_name`]), or
    /// - `http://` and a local host ([`local_host`]): `localhost`, or a
    ///   numeric loopback, private or VPN address as Rust prints it, an
    ///   IPv6 one in brackets (a model server on Central's own machine, or
    ///   one it reaches over a private network or a VPN);
    ///
    /// then an optional port (1 to 65535, no leading zero), then nothing or
    /// a path of `A-Z a-z 0-9 . _ ~ - /` without an empty, `.` or `..`
    /// segment, no trailing `/`. No user, query or fragment. Where it
    /// resolves is checked again at the call (`central-outbound`): only a
    /// public address for `https`, only a local one for `http`.
    #[must_use]
    pub fn parse(url: &'a str) -> Option<Self> {
        if url.len() > MAX_BASE_URL_CHARS {
            return None;
        }
        let (local, rest) = match url.strip_prefix("https://") {
            Some(rest) => (false, rest),
            None => (true, url.strip_prefix("http://")?),
        };
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = without_port(authority)?;
        let host_ok = if local {
            local_host(host)
        } else {
            dns_name(host)
        };
        (host_ok && plain_path(path)).then_some(Self { local, authority })
    }
}

/// `authority`'s host, when what follows it is nothing or `:` and a port of
/// 1 to 65535 without a leading zero.
fn without_port(authority: &str) -> Option<&str> {
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')? + 1;
        let (host, rest) = authority.split_at(end);
        if rest.is_empty() {
            return Some(host);
        }
        (host, rest.strip_prefix(':')?)
    } else {
        match authority.split_once(':') {
            Some(parts) => parts,
            None => return Some(authority),
        }
    };
    let digits = (1..=5).contains(&port.len())
        && port.bytes().all(|b| b.is_ascii_digit())
        && !port.starts_with('0');
    (digits && port.parse::<u16>().is_ok()).then_some(host)
}

/// Whether `host` names this machine or a network it reaches privately:
/// `localhost`, a loopback or private IPv4 address (`127/8`, `10/8`,
/// `172.16/12`, `192.168/16`) or one of the shared space VPNs number their
/// peers in (`100.64/10`), or in brackets the IPv6 loopback or a unique
/// local one (`fc00::/7`), each written as Rust prints it. Never link-local
/// (where a cloud host answers about itself), unspecified, mapped or public.
#[must_use]
pub fn local_host(host: &str) -> bool {
    if host == "localhost" {
        return true;
    }
    if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return inner
            .parse::<Ipv6Addr>()
            .is_ok_and(|ip| ip.to_string() == inner && local_ipv6(ip));
    }
    host.parse::<Ipv4Addr>()
        .is_ok_and(|ip| ip.to_string() == host && local_ipv4(ip))
}

/// Loopback, private, or the shared space `100.64/10`.
#[must_use]
pub fn local_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_loopback() || ip.is_private() || (a == 100 && (64..=127).contains(&b))
}

/// Loopback, or unique local (`fc00::/7`).
#[must_use]
pub fn local_ipv6(ip: Ipv6Addr) -> bool {
    ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00
}

/// Nothing, or segments of `A-Z a-z 0-9 . _ ~ -` that are neither empty nor
/// `.` nor `..`.
fn plain_path(path: &str) -> bool {
    path.is_empty()
        || path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != ".."
                && segment != "."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-'))
        })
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
#[derive(Clone, Zeroize, ZeroizeOnDrop, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeyChange {
    /// Keep the key; refused when the base URL's host changes.
    Keep,
    /// Seal this key for the base URL's host.
    Set {
        /// The key.
        value: ProviderKey,
    },
    /// Remove the key; the server is then asked without one.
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

/// What the assistant did since the UTC day began, as the running service
/// counts it in memory: a restart starts the counts again, as it starts the
/// budgets they are held against (`docs/website/assistant-settings.md` §5). Counts only: no
/// account, no ask and no answer is in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    /// Whether players are offered the assistant now: it is on with a key,
    /// the provider does not rest, and today's requests are not spent.
    pub offered: bool,
    /// The provider refused or failed and rests; nothing is offered until
    /// it is tried again or the settings are saved.
    pub resting: bool,
    /// Requests started today, by everyone.
    pub today: u32,
    /// Accounts that started at least one today.
    pub accounts: u32,
    /// Calls out at the provider now.
    pub running: u8,
}

#[cfg(test)]
mod tests;
