//! Root's two delivery paths. The channel file is the operator's link, so a
//! stopped service or an unavailable database cannot hide an alarm.

use crate::fail::{During as _, Fail, Result};
use crate::settings::{Settings, roots_alone};
use central_telegram::{Client, Token};
use serde::Deserialize;
use std::fs;
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use zeroize::Zeroizing;

const CHANNEL: &str = "/etc/baylee-central/telegram-channel";
const INVALID: &str = "the private Telegram configuration is invalid";

/// Fixed notices for systemd and the operator. They need no running service.
pub fn operator(subject: &str, body: &str) -> Result<std::process::ExitCode> {
    let settings = Settings::for_alerts()?;
    send(&settings, subject, body)?;
    settings.mail.as_ref().during(crate::mail::NOBODY)?;
    println!("central-deploy: alert accepted by the mailer and any configured channel");
    Ok(std::process::ExitCode::SUCCESS)
}

/// Report the event to both destinations even when one fails. Only the
/// installer's own short subject leaves the machine through the bot.
pub fn send(settings: &Settings, subject: &str, body: &str) -> Result<()> {
    both(
        || crate::mail::send(settings, subject, body),
        || telegram(settings, subject),
    )
}

fn both(mail: impl FnOnce() -> Result<()>, channel: impl FnOnce() -> Result<()>) -> Result<()> {
    match (mail(), channel()) {
        (Err(_), Err(_)) => Err(Fail::new("both mail and Telegram failed")),
        (Err(why), _) | (_, Err(why)) => Err(why),
        _ => Ok(()),
    }
}

fn private(path: &Path, limit: u64) -> Result<Zeroizing<Vec<u8>>> {
    roots_alone(path)?;
    let about = fs::symlink_metadata(path).during(INVALID)?;
    if !about.is_file() || about.mode() & 0o077 != 0 || about.len() > limit {
        return Err(Fail::new(INVALID));
    }
    let capacity = usize::try_from(limit + 1).map_err(|_| Fail::new(INVALID))?;
    let mut bytes = Zeroizing::new(Vec::with_capacity(capacity));
    fs::File::open(path)
        .during(INVALID)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .during(INVALID)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(Fail::new(INVALID));
    }
    Ok(bytes)
}

fn channel_id(bytes: &[u8]) -> Result<i64> {
    let line = std::str::from_utf8(bytes).map_err(|_| Fail::new(INVALID))?;
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.parse::<i64>()
        .ok()
        .filter(|id| *id < 0 && id.to_string() == line)
        .during(INVALID)
}

#[derive(Deserialize)]
struct Configuration {
    telegram: Bot,
}

#[derive(Deserialize)]
struct Bot {
    token: String,
}

fn client(bytes: &[u8]) -> Result<Client> {
    let config: Configuration = serde_json::from_slice(bytes).map_err(|_| Fail::new(INVALID))?;
    Token::new(config.telegram.token)
        .map(Client::new)
        .map_err(|_| Fail::new(INVALID))
}

fn telegram(settings: &Settings, subject: &str) -> Result<()> {
    let path = Path::new(CHANNEL);
    match fs::symlink_metadata(path) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => {
            result.during(INVALID)?;
        }
    }
    let id = channel_id(&private(path, 32)?)?;
    let bot = client(&private(&settings.config, 131_072)?)?;
    bot.check_channel(id)
        .and_then(|()| bot.send(id, subject))
        .map_err(|_| Fail::new("Telegram did not accept the alert"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_failed_delivery_does_not_skip_the_other() {
        for first in [true, false] {
            for second in [true, false] {
                let attempts = Cell::new(0);
                let deliver = |success: bool| {
                    attempts.set(attempts.get() + 1);
                    success.then_some(()).during("unavailable")
                };
                assert_eq!(
                    both(|| deliver(first), || deliver(second)).is_ok(),
                    first && second
                );
                assert_eq!(attempts.get(), 2);
            }
        }
    }

    #[test]
    fn only_a_single_channel_and_no_private_diagnostics() {
        assert_eq!(channel_id(b"-123\n").unwrap(), -123);
        for bad in ["0", "1", "-0", "-01", "-1\n-2", "-1 ", "PRIVATE_CANARY"] {
            assert_eq!(channel_id(bad.as_bytes()).unwrap_err().to_string(), INVALID);
        }
        let invalid = br#"{"telegram":{"token":"PRIVATE_CANARY"}}"#;
        assert_eq!(client(invalid).err().unwrap().to_string(), INVALID);
    }
}
