//! The provider's dialect (`docs/assistant.md` §2): `OpenAI`'s chat
//! completions, which `DeepSeek`, Google's Gemini API and others accept.
//! One request per job, asking for one JSON object, with no tools; and the
//! reading of what comes back, which says what failed and never why in
//! words a provider wrote.

use crate::prompt::Prompt;
use central_api::assistant::settings::{MAX_TOKENS, Settings};
use central_api::assistant::{Cause, MAX_WITHIN_SECS, Task, Tier};
use serde_json::{Value, json};

/// The most of a provider's answer Central reads.
pub(crate) const BODY_LIMIT: u64 = 1 << 20;

/// A deck's rows are longer to write than a filter or a form, and a tier
/// set for those would cut a Commander list off: a deck job may write at
/// least this many tokens.
const DECK_TOKENS: u32 = 4_096;
/// And it may take at least this many seconds.
const DECK_SECS: u16 = 60;
// `clamp` panics when its floor is over its ceiling.
const _: () = assert!(DECK_TOKENS <= MAX_TOKENS && DECK_SECS <= MAX_WITHIN_SECS);

/// What one job may spend: its tier's settings, raised for a deck to
/// [`DECK_TOKENS`] and [`DECK_SECS`] within the settings' own bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// The most tokens the model may write.
    pub(crate) tokens: u32,
    /// The longest the call may take.
    pub(crate) within_secs: u16,
}

impl Limits {
    pub(crate) fn of(settings: &Settings, tier: Tier, task: Task) -> Self {
        let tier = settings.tier(tier);
        let mut limits = Self {
            tokens: tier.max_tokens,
            within_secs: tier.within_secs,
        };
        if task == Task::Deck {
            limits.tokens = limits.tokens.clamp(DECK_TOKENS, MAX_TOKENS);
            limits.within_secs = limits.within_secs.clamp(DECK_SECS, MAX_WITHIN_SECS);
        }
        limits
    }
}

/// Where a call goes: `{base}/chat/completions`.
pub(crate) fn url(settings: &Settings) -> String {
    format!("{}/chat/completions", settings.base_url)
}

/// The request's body for a job of `task` at `tier`. The token cap
/// ([`Limits`]) is `max_completion_tokens` for `OpenAI`'s own API and
/// `max_tokens` elsewhere; `reasoning_effort` is sent only where the tier
/// sets an effort. No `user`, no metadata: the provider learns no one.
pub(crate) fn body(settings: &Settings, tier: Tier, task: Task, prompt: &Prompt) -> Vec<u8> {
    let limits = Limits::of(settings, tier, task);
    let tier = settings.tier(tier);
    let mut body = json!({
        "model": settings.model,
        "messages": [
            {"role": "system", "content": prompt.system},
            {"role": "user", "content": prompt.user},
        ],
        "response_format": {"type": "json_object"},
        "stream": false,
    });
    let cap = if settings.api.completion_tokens() {
        "max_completion_tokens"
    } else {
        "max_tokens"
    };
    body[cap] = json!(limits.tokens);
    if let Some(effort) = tier.effort {
        body["reasoning_effort"] = json!(effort.word());
    }
    // A `Value` of strings and numbers always serializes.
    serde_json::to_vec(&body).unwrap_or_default()
}

/// The text the model answered, and what it cost.
pub(crate) struct Content {
    /// The message's content, trimmed. Not printed anywhere.
    pub(crate) text: String,
    /// Tokens the provider counted in, as it says.
    pub(crate) tokens_in: u64,
    /// Tokens it counted out.
    pub(crate) tokens_out: u64,
}

/// Why a call came to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What the player is told.
    pub(crate) cause: Cause,
    /// Whether the provider should rest a minute (`docs/assistant.md` §2): it
    /// refused the key, limited Central, or failed on its side.
    pub(crate) trip: bool,
    /// What it cost, where the provider said.
    pub(crate) tokens: (u64, u64),
}

impl Failure {
    pub(crate) const fn of(cause: Cause, trip: bool) -> Self {
        Self {
            cause,
            trip,
            tokens: (0, 0),
        }
    }
}

/// Reads a provider's answer: its status and body.
///
/// # Errors
/// 401, 403, 429 and 5xx are `Unavailable` and trip the rest; any other
/// status is `Unavailable` alone; a 200 that is not a completion, was cut off
/// by the token cap (`finish_reason: length`) or holds no text is
/// `Unreadable`.
pub(crate) fn read(status: u16, body: &[u8]) -> Result<Content, Failure> {
    match status {
        200 => {}
        401 | 403 | 429 | 500..=599 => return Err(Failure::of(Cause::Unavailable, true)),
        _ => return Err(Failure::of(Cause::Unavailable, false)),
    }
    let unreadable = Failure::of(Cause::Unreadable, false);
    let body: Value = serde_json::from_slice(body).map_err(|_| unreadable)?;
    let count = |key: &str| {
        body.get("usage")
            .and_then(|usage| usage.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let tokens = (count("prompt_tokens"), count("completion_tokens"));
    let failed = Failure {
        tokens,
        ..unreadable
    };
    let choice = body
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or(failed)?;
    if choice.get("finish_reason").and_then(Value::as_str) == Some("length") {
        return Err(failed);
    }
    let text = choice
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or(failed)?;
    Ok(Content {
        text: text.to_owned(),
        tokens_in: tokens.0,
        tokens_out: tokens.1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::assistant::settings::{ApiKind, Effort};

    fn prompt() -> Prompt {
        Prompt {
            system: "rules".into(),
            user: "words".into(),
        }
    }

    #[test]
    fn the_body_asks_for_one_object_with_the_tier_s_cap_and_effort() {
        let mut settings = Settings::default();
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Medium, Task::Search, &prompt()))
                .unwrap();
        assert_eq!(
            sent,
            json!({
                "model": "deepseek-flash",
                "messages": [
                    {"role": "system", "content": "rules"},
                    {"role": "user", "content": "words"},
                ],
                "response_format": {"type": "json_object"},
                "stream": false,
                "max_tokens": 4096,
                "reasoning_effort": "medium",
            })
        );
        settings.api = ApiKind::OpenAi;
        settings.tiers[0].effort = None;
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Low, Task::Search, &prompt())).unwrap();
        assert_eq!(sent["max_completion_tokens"], json!(2048));
        assert!(sent.get("max_tokens").is_none());
        assert!(sent.get("reasoning_effort").is_none());
        settings.tiers[2].effort = Some(Effort::Low);
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::High, Task::Search, &prompt())).unwrap();
        assert_eq!(sent["reasoning_effort"], json!("low"));
        assert_eq!(
            url(&settings),
            "https://api.deepseek.com/v1/chat/completions"
        );
    }

    #[test]
    fn a_deck_job_may_write_and_take_more_than_its_tier_within_the_bounds() {
        let mut settings = Settings::default();
        let low = Limits::of(&settings, Tier::Low, Task::Search);
        assert_eq!((low.tokens, low.within_secs), (2048, 20));
        let deck = Limits::of(&settings, Tier::Low, Task::Deck);
        assert_eq!((deck.tokens, deck.within_secs), (DECK_TOKENS, DECK_SECS));
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Low, Task::Deck, &prompt())).unwrap();
        assert_eq!(sent["max_tokens"], json!(DECK_TOKENS));
        // a tier set higher keeps its own
        let high = Limits::of(&settings, Tier::High, Task::Deck);
        assert_eq!((high.tokens, high.within_secs), (8192, 90));
        settings.tiers[2].within_secs = MAX_WITHIN_SECS;
        settings.tiers[2].max_tokens = MAX_TOKENS;
        let most = Limits::of(&settings, Tier::High, Task::Deck);
        assert_eq!(
            (most.tokens, most.within_secs),
            (MAX_TOKENS, MAX_WITHIN_SECS)
        );
    }

    #[test]
    fn a_completion_is_read_and_everything_else_said_by_its_kind() {
        let done = json!({
            "choices": [{"message": {"content": "  {\"query\": \"t:goblin\"}\n"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 812, "completion_tokens": 21},
        });
        let content = read(200, done.to_string().as_bytes()).ok().unwrap();
        assert_eq!(content.text, "{\"query\": \"t:goblin\"}");
        assert_eq!((content.tokens_in, content.tokens_out), (812, 21));
        let cut = json!({
            "choices": [{"message": {"content": "{\"query\": \"t:gob"}, "finish_reason": "length"}],
            "usage": {"prompt_tokens": 812, "completion_tokens": 2048},
        });
        let failed = read(200, cut.to_string().as_bytes()).err().unwrap();
        assert_eq!(failed.cause, Cause::Unreadable);
        assert_eq!(failed.tokens, (812, 2048));
        assert!(!failed.trip);
        for body in [
            &b"not json"[..],
            b"{}",
            br#"{"choices": [{"message": {"content": "  "}}]}"#,
        ] {
            assert_eq!(
                read(200, body).err().map(|f| f.cause),
                Some(Cause::Unreadable)
            );
        }
        for status in [401, 403, 429, 500, 503] {
            assert_eq!(
                read(status, b"{}").err(),
                Some(Failure::of(Cause::Unavailable, true))
            );
        }
        for status in [400, 404, 302] {
            assert_eq!(
                read(status, b"{}").err(),
                Some(Failure::of(Cause::Unavailable, false))
            );
        }
    }
}
