//! A word to the operator, through the mailer on this machine.

use crate::fail::{During as _, Fail, Result};
use crate::http::loopback;
use crate::settings::{Mail, Settings};
use std::fs;
use std::net::TcpStream;
use std::os::unix::fs::MetadataExt as _;
use std::time::Duration;

/// Whether somebody would hear of a failure: nothing is installed by itself
/// where nobody would. No mail is sent for it.
///
/// # Errors
/// When no address is set, the token does not read or no mailer listens.
pub fn ready(settings: &Settings) -> Result<()> {
    let mail = settings.mail.as_ref().during(NOBODY)?;
    token(mail)?;
    TcpStream::connect_timeout(&mail.mailer, Duration::from_secs(5))
        .map(|_| ())
        .during("the mailer")
}

/// What it says where no address is set.
pub const NOBODY: &str =
    "MAIL_TO is not set, so nobody would hear of a failure: nothing is installed by itself";

/// Hands one mail to the mailer; without one configured, the log is all.
///
/// # Errors
/// When the token does not read or the mailer does not take it.
pub fn send(settings: &Settings, subject: &str, text: &str) -> Result<()> {
    let Some(mail) = &settings.mail else {
        return Ok(());
    };
    let token = token(mail)?;
    let body = serde_json::json!({ "to": mail.to, "subject": subject, "text": text }).to_string();
    let head = format!(
        "POST /v1/send HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n",
        mail.mailer,
        body.len()
    );
    match loopback(mail.mailer, &head, &body)?.0 {
        200 | 202 => Ok(()),
        status => Err(Fail::new(format!("the mailer answers {status}"))),
    }
}

/// This program's token for the mailer.
fn token(mail: &Mail) -> Result<String> {
    let about = fs::metadata(&mail.token).during("the mailer's token")?;
    if about.uid() != 0 || about.mode() & 0o077 != 0 {
        return Err(Fail::new("the mailer's token is not root's alone"));
    }
    let token = fs::read_to_string(&mail.token).during("the mailer's token")?;
    let token = token.trim();
    let plain = (32..=256).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/=".contains(&byte));
    if plain {
        Ok(token.to_owned())
    } else {
        Err(Fail::new("the mailer's token is malformed"))
    }
}
