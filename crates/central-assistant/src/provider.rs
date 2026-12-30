//! The provider's dialect (`docs/website/assistant-settings.md` §2): `OpenAI`'s chat
//! completions, which `DeepSeek`, Google's Gemini API and others accept, or
//! Anthropic's Messages API. One request per job, asking for one JSON
//! object, with no tools; and the reading of what comes back, which says
//! what failed and never why in words a provider wrote.

use crate::model::Dialect;
use crate::prompt::Prompt;
use central_api::assistant::settings::{MAX_TIER_SECS, MAX_TOKENS, Settings};
use central_api::assistant::{Cause, Task, Tier};
use serde_json::{Value, json};

/// The most of a provider's answer Central reads.
pub(crate) const BODY_LIMIT: u64 = 1 << 20;

/// A deck's rows are longer to write than a filter or a form, and a tier
/// set for those would cut a Commander list off: a deck job may write at
/// least this many tokens. A structured log explanation gets the same
/// floor: up to 1200 characters, eight printings of two UUIDs each and
/// eight marks, read from an excerpt of up to 128 KiB, which a quick tier's
/// cap and time would cut off and still charge. So do a waiting room's
/// changes, 24 steps of eight seats each, and help with a zone's cards, which
/// is read from as much as an excerpt.
const DECK_TOKENS: u32 = 4_096;
/// And it may take at least this many seconds.
const DECK_SECS: u16 = 60;
// `clamp` panics when its floor is over its ceiling.
const _: () = assert!(DECK_TOKENS <= MAX_TOKENS && DECK_SECS <= MAX_TIER_SECS);

/// What one job may spend: its tier's settings, raised for a deck, a
/// structured log explanation, a waiting room's changes or help with a zone's
/// cards to [`DECK_TOKENS`] and [`DECK_SECS`] within the settings' own bounds.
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
        if matches!(
            task,
            Task::Deck | Task::LogExplanation | Task::RoomSteps | Task::ZoneHelp
        ) {
            limits.tokens = limits.tokens.clamp(DECK_TOKENS, MAX_TOKENS);
            limits.within_secs = limits.within_secs.clamp(DECK_SECS, MAX_TIER_SECS);
        }
        limits
    }
}

/// The dialect the settings' kind of API speaks.
pub(crate) const fn dialect(settings: &Settings) -> Dialect {
    if settings.api.messages() {
        Dialect::Messages
    } else {
        Dialect::Chat
    }
}

/// Where a call goes: `{base}/chat/completions`, or `{base}/messages` for
/// the Messages API.
pub(crate) fn url(settings: &Settings) -> String {
    match dialect(settings) {
        Dialect::Chat => format!("{}/chat/completions", settings.base_url),
        Dialect::Messages => format!("{}/messages", settings.base_url),
    }
}

/// The request's body for a job of `task` at `tier`. In chat completions
/// the token cap ([`Limits`]) is `max_completion_tokens` for `OpenAI`'s own
/// API and `max_tokens` elsewhere, and `reasoning_effort` is sent only where
/// the tier sets an effort; the Messages API takes the cap as `max_tokens`
/// (the model's thinking counts against it) and the effort as
/// `output_config.effort`, and has no JSON mode, so the prompt alone asks
/// for the object. No `user`, no metadata: the provider learns no one.
pub(crate) fn body(settings: &Settings, tier: Tier, task: Task, prompt: &Prompt) -> Vec<u8> {
    let limits = Limits::of(settings, tier, task);
    let tier = settings.tier(tier);
    if dialect(settings) == Dialect::Messages {
        let mut body = json!({
            "model": settings.model,
            "max_tokens": limits.tokens,
            "system": prompt.system,
            "messages": [{"role": "user", "content": prompt.user}],
        });
        if let Some(effort) = tier.effort {
            body["output_config"] = json!({"effort": effort.word()});
        }
        // A `Value` of strings and numbers always serializes.
        return serde_json::to_vec(&body).unwrap_or_default();
    }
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
    /// Whether the provider should rest a minute (`docs/website/assistant-settings.md` §2): it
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

/// Reads a provider's answer in `dialect`: its status and body.
///
/// # Errors
/// 401, 403, 429 and 5xx (Anthropic's 529 among them) are `Unavailable`
/// and trip the rest; any other status is `Unavailable` alone; a 200 that
/// is not a completion or a message, was cut off by the token cap, was
/// refused by the model or holds no text is `Unreadable`.
pub(crate) fn read(dialect: Dialect, status: u16, body: &[u8]) -> Result<Content, Failure> {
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
    let tokens = match dialect {
        Dialect::Chat => (count("prompt_tokens"), count("completion_tokens")),
        Dialect::Messages => (count("input_tokens"), count("output_tokens")),
    };
    let failed = Failure {
        tokens,
        ..unreadable
    };
    let text = match dialect {
        Dialect::Chat => completion_text(&body).map(str::to_owned),
        Dialect::Messages => message_text(&body),
    };
    let text = text
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    Ok(Content {
        text: text.ok_or(failed)?,
        tokens_in: tokens.0,
        tokens_out: tokens.1,
    })
}

/// The content of a completion's first choice, unless the token cap cut it
/// off (`finish_reason: length`).
fn completion_text(body: &Value) -> Option<&str> {
    let choice = body.get("choices")?.as_array()?.first()?;
    if choice.get("finish_reason").and_then(Value::as_str) == Some("length") {
        return None;
    }
    choice.get("message")?.get("content")?.as_str()
}

/// A message's text: its text blocks one after another, its thinking passed
/// over; unless it ended other than by itself (`stop_reason: end_turn`) or
/// at a stop sequence: cut off by the token cap (`max_tokens`), refused
/// (`refusal`) or anything else.
fn message_text(body: &Value) -> Option<String> {
    let stop = body.get("stop_reason").and_then(Value::as_str);
    if !matches!(stop, None | Some("end_turn" | "stop_sequence")) {
        return None;
    }
    let text = body
        .get("content")?
        .as_array()?
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    Some(text)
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
        // a structured explanation, a room's changes and help with a zone share
        // the floor; the plain log tasks keep their tier's
        for long in [Task::LogExplanation, Task::RoomSteps, Task::ZoneHelp] {
            assert_eq!(Limits::of(&settings, Tier::Low, long), deck);
        }
        for plain in [Task::GameLog, Task::BugReview] {
            assert_eq!(Limits::of(&settings, Tier::Low, plain), low);
        }
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Low, Task::Deck, &prompt())).unwrap();
        assert_eq!(sent["max_tokens"], json!(DECK_TOKENS));
        // a tier set higher keeps its own
        let high = Limits::of(&settings, Tier::High, Task::Deck);
        assert_eq!((high.tokens, high.within_secs), (8192, 90));
        settings.tiers[2].within_secs = MAX_TIER_SECS;
        settings.tiers[2].max_tokens = MAX_TOKENS;
        let most = Limits::of(&settings, Tier::High, Task::Deck);
        assert_eq!((most.tokens, most.within_secs), (MAX_TOKENS, MAX_TIER_SECS));
    }

    #[test]
    fn a_completion_is_read_and_everything_else_said_by_its_kind() {
        let done = json!({
            "choices": [{"message": {"content": "  {\"query\": \"t:goblin\"}\n"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 812, "completion_tokens": 21},
        });
        let content = read(Dialect::Chat, 200, done.to_string().as_bytes())
            .ok()
            .unwrap();
        assert_eq!(content.text, "{\"query\": \"t:goblin\"}");
        assert_eq!((content.tokens_in, content.tokens_out), (812, 21));
        let cut = json!({
            "choices": [{"message": {"content": "{\"query\": \"t:gob"}, "finish_reason": "length"}],
            "usage": {"prompt_tokens": 812, "completion_tokens": 2048},
        });
        let failed = read(Dialect::Chat, 200, cut.to_string().as_bytes())
            .err()
            .unwrap();
        assert_eq!(failed.cause, Cause::Unreadable);
        assert_eq!(failed.tokens, (812, 2048));
        assert!(!failed.trip);
        for body in [
            &b"not json"[..],
            b"{}",
            br#"{"choices": [{"message": {"content": "  "}}]}"#,
        ] {
            assert_eq!(
                read(Dialect::Chat, 200, body).err().map(|f| f.cause),
                Some(Cause::Unreadable)
            );
        }
        for status in [401, 403, 429, 500, 503] {
            assert_eq!(
                read(Dialect::Chat, status, b"{}").err(),
                Some(Failure::of(Cause::Unavailable, true))
            );
        }
        for status in [400, 404, 302] {
            assert_eq!(
                read(Dialect::Chat, status, b"{}").err(),
                Some(Failure::of(Cause::Unavailable, false))
            );
        }
    }

    #[test]
    fn the_messages_api_is_asked_in_its_own_shape() {
        let mut settings = Settings {
            api: ApiKind::Anthropic,
            base_url: "https://api.anthropic.com/v1".into(),
            model: "claude-sonnet-5-5".into(),
            ..Settings::default()
        };
        assert_eq!(dialect(&settings), Dialect::Messages);
        assert_eq!(url(&settings), "https://api.anthropic.com/v1/messages");
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Medium, Task::Search, &prompt()))
                .unwrap();
        // No JSON mode, no temperature, no prefill: the prompt asks for the object.
        assert_eq!(
            sent,
            json!({
                "model": "claude-sonnet-5-5",
                "max_tokens": 4096,
                "system": "rules",
                "messages": [{"role": "user", "content": "words"}],
                "output_config": {"effort": "medium"},
            })
        );
        settings.tiers[0].effort = None;
        let sent: Value =
            serde_json::from_slice(&body(&settings, Tier::Low, Task::Deck, &prompt())).unwrap();
        assert_eq!(sent["max_tokens"], json!(DECK_TOKENS));
        assert!(sent.get("output_config").is_none());
        // Every other kind keeps chat completions.
        for kind in [
            ApiKind::DeepSeek,
            ApiKind::Gemini,
            ApiKind::OpenAi,
            ApiKind::Compatible,
        ] {
            settings.api = kind;
            assert_eq!(dialect(&settings), Dialect::Chat);
            assert!(url(&settings).ends_with("/chat/completions"));
        }
    }

    #[test]
    fn a_message_is_read_by_its_text_blocks_and_its_stop() {
        let done = json!({
            "type": "message",
            "role": "assistant",
            "content": [
                {"type": "thinking", "thinking": "", "signature": "x"},
                {"type": "text", "text": "  {\"query\": \"t:goblin\"}\n"},
            ],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 812, "output_tokens": 340, "cache_read_input_tokens": 0},
        });
        let content = read(Dialect::Messages, 200, done.to_string().as_bytes())
            .ok()
            .unwrap();
        assert_eq!(content.text, "{\"query\": \"t:goblin\"}");
        assert_eq!((content.tokens_in, content.tokens_out), (812, 340));
        // Cut off by the cap, refused, or with no text: unreadable, at its cost.
        for (stop, content) in [
            (
                "max_tokens",
                json!([{"type": "text", "text": "{\"query\": \"t:gob"}]),
            ),
            ("refusal", json!([])),
            ("end_turn", json!([{"type": "thinking", "thinking": ""}])),
            ("end_turn", json!([{"type": "text", "text": " \n"}])),
        ] {
            let body = json!({
                "content": content,
                "stop_reason": stop,
                "usage": {"input_tokens": 812, "output_tokens": 2048},
            });
            let failed = read(Dialect::Messages, 200, body.to_string().as_bytes())
                .err()
                .unwrap();
            assert_eq!(failed.cause, Cause::Unreadable, "{stop}");
            assert_eq!(failed.tokens, (812, 2048));
            assert!(!failed.trip);
        }
        // A completion is not a message, nor the other way round.
        let completion = json!({"choices": [{"message": {"content": "{}"}}]});
        assert_eq!(
            read(Dialect::Messages, 200, completion.to_string().as_bytes())
                .err()
                .map(|f| f.cause),
            Some(Cause::Unreadable)
        );
        assert_eq!(
            read(Dialect::Chat, 200, done.to_string().as_bytes())
                .err()
                .map(|f| f.cause),
            Some(Cause::Unreadable)
        );
        // Anthropic's "overloaded" rests the provider like any 5xx.
        assert_eq!(
            read(Dialect::Messages, 529, b"{}").err(),
            Some(Failure::of(Cause::Unavailable, true))
        );
    }
}
