//! Synchronous Telegram Bot API. Only the test binary can choose a destination.
//! Neither credentials, URLs nor provider diagnostics leave this boundary.
#![forbid(unsafe_code)]
use central_outbound::{Agent, Limits};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::time::Duration;
use zeroize::Zeroizing;

/// A bot credential. No formatting traits.
pub struct Token(Zeroizing<String>);

impl Token {
    /// Import the bot credential from private configuration.
    ///
    /// # Errors
    /// Rejects anything outside the numeric id and URL-safe secret alphabet.
    pub fn new(value: String) -> Result<Self, Error> {
        let value = Zeroizing::new(value);
        let (id, secret) = value.split_once(':').ok_or(Error::Invalid)?;
        if id.starts_with('0')
            || id.parse::<i64>().is_err()
            || !id.bytes().all(|b| b.is_ascii_digit())
            || !(32..=128).contains(&secret.len())
            || !secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(Error::Invalid);
        }
        Ok(Self(value))
    }
}

/// Safe to log, including on an invalid reply or a transport failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Invalid local input.
    Invalid,
    /// The chat is no longer available to this bot.
    Blocked,
    /// Telegram asks for silence for this many seconds.
    RetryAfter(u32),
    /// No usable acknowledgement. Back off.
    Unavailable,
}

/// Client for one bot. Use on a blocking worker.
pub struct Client {
    token: Token,
    agent: Agent,
    #[cfg(test)]
    origin: Option<String>,
}

fn limits(seconds: u64) -> Limits {
    Limits {
        port: Some(443),
        total: Duration::from_secs(seconds),
        connect: Duration::from_secs(4),
        pin: None,
    }
}

#[derive(Deserialize)]
struct Reply<T> {
    ok: bool,
    result: Option<T>,
    error_code: Option<u16>,
    parameters: Option<Parameters>,
}
#[derive(Deserialize)]
struct Parameters {
    retry_after: Option<u32>,
}
#[derive(Deserialize)]
struct Sent {
    message_id: i64,
    chat: Chat,
}
#[derive(Deserialize)]
struct Chat {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    username: Option<String>,
    #[serde(default)]
    active_usernames: Vec<String>,
    linked_chat_id: Option<i64>,
}

impl Client {
    /// No I/O until the first request.
    #[must_use]
    pub fn new(token: Token) -> Self {
        Self {
            token,
            agent: central_outbound::agent(limits(12)),
            #[cfg(test)]
            origin: None,
        }
    }

    fn call<T: DeserializeOwned>(&self, method: &str, data: &Value) -> Result<T, Error> {
        // ureq's trace logger can include the entire URI. Both callers use
        // fixed logging settings (no log facade logger). Fail closed before
        // constructing any URL if diagnostics are turned on.
        if log::max_level() != log::LevelFilter::Off {
            return Err(Error::Unavailable);
        }
        let origin = "https://api.telegram.org";
        #[cfg(test)]
        let origin = self.origin.as_deref().unwrap_or(origin);
        let url = Zeroizing::new(format!("{origin}/bot{}/{method}", self.token.0.as_str()));
        let mut response = self
            .agent
            .post(url.as_str())
            .header("Content-Type", "application/json")
            .send(data.to_string().as_bytes())
            .map_err(|_| Error::Unavailable)?;
        let status = response.status().as_u16();
        let body = Zeroizing::new(
            response
                .body_mut()
                .with_config()
                .limit(524_288)
                .read_to_vec()
                .map_err(|_| Error::Unavailable)?,
        );
        let reply: Reply<T> = serde_json::from_slice(&body).map_err(|_| Error::Unavailable)?;
        match (status, reply.ok, reply.error_code, reply.result) {
            (200, true, None, Some(answer)) if reply.parameters.is_none() => Ok(answer),
            (403, false, Some(403), None) => Err(Error::Blocked),
            (429, false, Some(429), None) => Err(Error::RetryAfter(
                reply
                    .parameters
                    .and_then(|p| p.retry_after)
                    .unwrap_or(60)
                    .clamp(1, 86_400),
            )),
            _ => Err(Error::Unavailable),
        }
    }

    /// Send plain text. No parse mode, preview or provider error text.
    ///
    /// # Errors
    /// Rejects an invalid chat, empty or overlong text and unconfirmed sends.
    pub fn send(&self, target: i64, text: &str) -> Result<(), Error> {
        if !valid_id(target) || text.trim().is_empty() || text.encode_utf16().count() > 4096 {
            return Err(Error::Invalid);
        }
        let sent: Sent = self.call(
            "sendMessage",
            &json!({
                "chat_id":target,"text":text,"link_preview_options":{"is_disabled":true},
                "protect_content":true
            }),
        )?;
        if sent.message_id <= 0 || sent.chat.id != target || sent.chat.kind != kind(target) {
            return Err(Error::Unavailable);
        }
        Ok(())
    }

    /// Get this bot's public username for a deep link.
    ///
    /// # Errors
    /// Refuses a non-bot, an invalid name or an identity other than the token's.
    pub fn username(&self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Me {
            id: i64,
            is_bot: bool,
            username: String,
        }
        let me: Me = self.call("getMe", &json!({}))?;
        if !me.is_bot
            || !self.token.0.starts_with(&format!("{}:", me.id))
            || !(5..=32).contains(&me.username.len())
            || !me
                .username
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(Error::Unavailable);
        }
        Ok(me.username)
    }

    /// Check that the channel is still private and the bot can publish.
    ///
    /// # Errors
    /// Fails closed for public channels, lost rights or a broken reply.
    pub fn check_channel(&self, id: i64) -> Result<(), Error> {
        #[derive(Deserialize)]
        struct Member {
            user: User,
            status: String,
            can_post_messages: Option<bool>,
        }
        #[derive(Deserialize)]
        struct User {
            id: i64,
            is_bot: bool,
        }
        if !valid_id(id) || id >= 0 {
            return Err(Error::Invalid);
        }
        let chat: Chat = self.call("getChat", &json!({"chat_id":id}))?;
        if chat.id != id
            || chat.kind != "channel"
            || chat.username.is_some()
            || !chat.active_usernames.is_empty()
            || chat.linked_chat_id.is_some()
        {
            return Err(Error::Blocked);
        }
        let bot = self
            .token
            .0
            .split_once(':')
            .and_then(|(id, _)| id.parse::<i64>().ok())
            .ok_or(Error::Invalid)?;
        let member: Member = self.call("getChatMember", &json!({"chat_id":id,"user_id":bot}))?;
        if member.user.id != bot
            || !member.user.is_bot
            || member.status != "administrator"
            || member.can_post_messages != Some(true)
        {
            return Err(Error::Blocked);
        }
        Ok(())
    }

    /// Long poll for one update. Unrelated material is discarded immediately.
    ///
    /// # Errors
    /// Refuses malformed replies and an update without a valid id.
    pub fn poll(&self, offset: i64) -> Result<Option<Update>, Error> {
        let mut batch: Vec<Value> = self.call(
            "getUpdates",
            &json!({
                "timeout":5,"offset":offset,"limit":1,
                "allowed_updates":["message","channel_post","my_chat_member"]
            }),
        )?;
        if batch.len() > 1 {
            return Err(Error::Unavailable);
        }
        let Some(item) = batch.pop() else {
            return Ok(None);
        };
        // Not compared with the offset: after a week without updates Telegram
        // goes on from a random number.
        let id = item
            .get("update_id")
            .and_then(Value::as_i64)
            .filter(|id| (0..i64::from(i32::MAX)).contains(id))
            .ok_or(Error::Unavailable)?;
        // One of another shape says nothing to us. It is passed over, or it
        // would come back forever and hide every one behind it.
        let action = serde_json::from_value::<Incoming>(item)
            .ok()
            .and_then(|incoming| incoming.action());
        Ok(Some(Update {
            next: id + 1,
            action,
        }))
    }
}

fn valid_id(id: i64) -> bool {
    id != 0 && id.unsigned_abs() < (1 << 52)
}
fn kind(id: i64) -> &'static str {
    if id < 0 { "channel" } else { "private" }
}

/// Advance the cursor only after handling the action.
pub struct Update {
    /// Offset for the next poll.
    pub next: i64,
    /// None for everything unrelated.
    pub action: Option<Action>,
}

/// Only these fields cross the transport boundary.
pub enum Action {
    /// A private start or channel post carrying a candidate one-time code.
    Link(i64, Zeroizing<String>),
    /// This bot was blocked or removed.
    Unlink(i64),
}

#[derive(Deserialize)]
struct Incoming {
    message: Option<Post>,
    channel_post: Option<Post>,
    my_chat_member: Option<Membership>,
}
#[derive(Deserialize)]
struct Post {
    chat: Chat,
    text: Option<String>,
    forward_origin: Option<serde::de::IgnoredAny>,
}
#[derive(Deserialize)]
struct Membership {
    chat: Chat,
    new_chat_member: Status,
}
#[derive(Deserialize)]
struct Status {
    status: String,
}

impl Incoming {
    fn action(&self) -> Option<Action> {
        let (chat, code) = match (&self.message, &self.channel_post, &self.my_chat_member) {
            (Some(p), None, None) if p.chat.id > 0 && p.forward_origin.is_none() => {
                (&p.chat, p.text.as_deref()?.strip_prefix("/start ")?)
            }
            (None, Some(p), None)
                if p.chat.id < 0 && p.chat.username.is_none() && p.forward_origin.is_none() =>
            {
                (&p.chat, p.text.as_deref()?)
            }
            (None, None, Some(m))
                if valid_id(m.chat.id)
                    && m.chat.kind == kind(m.chat.id)
                    && matches!(m.new_chat_member.status.as_str(), "kicked" | "left") =>
            {
                return Some(Action::Unlink(m.chat.id));
            }
            _ => return None,
        };
        (chat.kind == kind(chat.id)
            && valid_id(chat.id)
            && code.len() == 64
            && code
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
        .then(|| Action::Link(chat.id, Zeroizing::new(code.to_owned())))
    }
}

#[cfg(test)]
mod tests;
