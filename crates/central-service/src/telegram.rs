//! One polling worker and one sender. A provider outage never stops Central.
//! On shutdown the sender finishes its bounded request in hand. The long poll
//! is left behind, because nothing it holds is lost.
use central_api::Token;
use central_postgres::{AccountStore, telegram::Outcome};
use central_telegram::{Action, Client, Error};
use serde::Deserialize;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    sync::{oneshot, watch},
    task::spawn_blocking,
};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    token: String,
    #[serde(default)]
    website: Option<String>,
}

pub(super) struct Bot {
    pub id: i64,
    api: Arc<Client>,
    website: Option<SocketAddr>,
}

impl Config {
    pub fn take(&mut self) -> Result<Bot, ()> {
        let id = self
            .token
            .split_once(':')
            .ok_or(())?
            .0
            .parse()
            .map_err(|_| ())?;
        let token =
            central_telegram::Token::new(std::mem::take(&mut self.token)).map_err(|_| ())?;
        let website = self
            .website
            .as_deref()
            .map(str::parse::<SocketAddr>)
            .transpose()
            .map_err(|_| ())?;
        if website.is_some_and(|a| !a.ip().is_loopback() || a.port() == 0) {
            return Err(());
        }
        Ok(Bot {
            id,
            api: Arc::new(Client::new(token)),
            website,
        })
    }
}

type Stop = watch::Receiver<bool>;
async fn wait(stop: &mut Stop, seconds: u64) {
    tokio::select! {
        _=stop.wait_for(|b|*b)=>(),
        ()=tokio::time::sleep(Duration::from_secs(seconds))=>(),
    }
}

pub(super) async fn run(
    store: AccountStore,
    bot: Option<Bot>,
    stop: Stop,
    identity: &central_identity::IdentityService,
) {
    let Some(bot) = bot else { return };
    tokio::join!(
        poll(&store, &bot, stop.clone(), identity),
        send(&store, &bot, stop.clone(), identity),
        maintenance(&store, bot.website, stop)
    );
}

async fn process(store: &AccountStore, bot: &Bot, action: Action) -> Result<(), Error> {
    match action {
        Action::Unlink(chat) => store
            .telegram_blocked(chat)
            .await
            .map_err(|_| Error::Unavailable)?,
        Action::Link(chat, value) => {
            let Ok(code) = Token::from_hex(&value) else {
                return Ok(());
            };
            if chat < 0 {
                if !store
                    .telegram_candidate(&code)
                    .await
                    .map_err(|_| Error::Unavailable)?
                {
                    return Ok(());
                }
                let api = bot.api.clone();
                match spawn_blocking(move || api.check_channel(chat))
                    .await
                    .map_err(|_| Error::Unavailable)?
                {
                    Err(Error::Blocked) => return Ok(()),
                    other => other?,
                }
            }
            store
                .telegram_link(chat, &code)
                .await
                .map_err(|_| Error::Unavailable)?;
        }
    }
    Ok(())
}

/// `work` on a thread of its own, until `stop`. The runtime waits for its
/// blocking pool, so a long poll there would keep Central from stopping.
async fn until<T: Send + 'static>(
    stop: &mut Stop,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Option<Result<T, Error>> {
    let (done, answer) = oneshot::channel();
    let thread = std::thread::Builder::new().spawn(move || {
        let _ = done.send(work());
    });
    if thread.is_err() {
        return Some(Err(Error::Unavailable));
    }
    tokio::select! {
        _=stop.wait_for(|b|*b)=>None,
        answer=answer=>Some(answer.unwrap_or(Err(Error::Unavailable))),
    }
}

async fn next(store: &AccountStore, bot: &Bot, offset: i64, stop: &mut Stop) -> Result<i64, Error> {
    let api = bot.api.clone();
    let Some(update) = until(stop, move || api.poll(offset)).await else {
        return Ok(offset);
    };
    let Some(update) = update? else {
        // All up to here is confirmed. The next number may be any, also a
        // lower one, so ask for whatever comes first.
        return Ok(0);
    };
    if let Some(action) = update.action {
        process(store, bot, action).await?;
    }
    Ok(update.next)
}

async fn poll(
    store: &AccountStore,
    bot: &Bot,
    mut stop: Stop,
    identity: &central_identity::IdentityService,
) {
    // Telegram confirms through offset-1. Replaying a post after a restart
    // cannot reuse a consumed code.
    let mut offset = 0;
    let mut delay = 1;
    let mut refresh = 0_u8;
    let mut answered = true;
    while !*stop.borrow() {
        if refresh == 0 {
            let api = bot.api.clone();
            match spawn_blocking(move || api.username()).await {
                Ok(Ok(name)) if store.telegram_username(&name).await.is_ok() => {
                    refresh = 100;
                    answered = true;
                }
                Ok(Err(Error::RetryAfter(s))) => {
                    wait(&mut stop, s.into()).await;
                    continue;
                }
                _ => {
                    if answered {
                        identity.warning(central_identity::ServiceEvent::TelegramUnavailable);
                        eprintln!("central: the Telegram bot does not answer; trying on");
                    }
                    answered = false;
                    wait(&mut stop, 30).await;
                    continue;
                }
            }
        }
        refresh -= 1;
        match next(store, bot, offset, &mut stop).await {
            Ok(id) => {
                delay = 1;
                offset = id;
            }
            Err(Error::RetryAfter(s)) => wait(&mut stop, s.into()).await,
            Err(_) => {
                delay = (delay * 2).min(60);
                wait(&mut stop, delay).await;
            }
        }
    }
}

async fn deliver(
    store: &AccountStore,
    bot: &Bot,
    batch: &central_postgres::telegram::Batch,
) -> Result<(), Error> {
    let chat = batch.chat;
    if chat < 0 {
        let api = bot.api.clone();
        spawn_blocking(move || api.check_channel(chat))
            .await
            .map_err(|_| Error::Unavailable)??;
    }
    if !store
        .telegram_current(batch)
        .await
        .map_err(|_| Error::Unavailable)?
    {
        return Err(Error::Unavailable);
    }
    let api = bot.api.clone();
    let text = batch.text.clone();
    spawn_blocking(move || api.send(chat, &text))
        .await
        .map_err(|_| Error::Unavailable)?
}

async fn send(
    store: &AccountStore,
    bot: &Bot,
    mut stop: Stop,
    identity: &central_identity::IdentityService,
) {
    while !*stop.borrow() {
        if let Ok(Some(batch)) = store.claim_telegram().await {
            let result = match deliver(store, bot, &batch).await {
                Ok(()) => Outcome::Sent,
                Err(Error::Blocked) => Outcome::Blocked,
                Err(Error::RetryAfter(s)) => Outcome::Retry(Some(s)),
                Err(_) => Outcome::Retry(None),
            };
            if store.finish_telegram(&batch, result).await.is_err() {
                identity.warning(central_identity::ServiceEvent::TelegramReceipt);
                eprintln!("central: notification acknowledgement unavailable");
            }
        }
        wait(&mut stop, 1).await;
    }
}

// Read the public tag from the local website only. The bot credential never
// enters this client. No remote URL from the website is followed.
fn client_tag(website: SocketAddr) -> Option<String> {
    let agent = central_outbound::local_agent(central_outbound::Limits {
        port: Some(website.port()),
        connect: Duration::from_secs(2),
        total: Duration::from_secs(4),
        pin: None,
    });
    let mut response = agent
        .get(format!("http://{website}/client-release.txt"))
        .call()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(64)
        .read_to_vec()
        .ok()?;
    let tag = String::from_utf8(bytes).ok()?;
    (tag.starts_with('v')
        && tag.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_')))
    .then_some(tag)
}

async fn maintenance(store: &AccountStore, website: Option<SocketAddr>, mut stop: Stop) {
    while !*stop.borrow() {
        let _ = store.telegram_sweep().await;
        let _ = store.telegram_gateway_release().await;
        if let Some(site) = website
            && let Ok(Some(tag)) = spawn_blocking(move || client_tag(site)).await
        {
            let _ = store.telegram_client_release(&tag).await;
        }
        wait(&mut stop, 60).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_loopback_site_and_a_plain_credential() {
        for site in [
            "127.0.0.1:0",
            "192.0.2.1:42",
            "localhost:8080",
            "127.0.0.1:80/path",
        ] {
            let mut cfg = Config {
                token: format!("12345:{}", "synthetic".repeat(4)),
                website: Some(site.into()),
            };
            assert!(cfg.take().is_err());
            assert_eq!(cfg.token.len(), 0);
        }
    }
    #[tokio::test]
    async fn a_long_poll_does_not_hold_the_stop() {
        let (stop, mut stopped) = watch::channel(false);
        assert_eq!(until(&mut stopped, || Ok(7)).await, Some(Ok(7)));
        let (release, held) = std::sync::mpsc::channel::<()>();
        let polling = tokio::spawn(async move {
            until(&mut stopped, move || {
                let _ = held.recv();
                Ok(())
            })
            .await
        });
        stop.send(true).unwrap();
        let left = tokio::time::timeout(Duration::from_secs(5), polling);
        assert_eq!(left.await.unwrap().unwrap(), None);
        drop(release);
    }
    #[test]
    fn local_website_tag_is_bounded_and_plain() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        for (body, valid) in [
            ("v1.0-beta", true),
            ("v3\nsecret", false),
            ("<h1>", false),
            (&"v1".repeat(40), false),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    let (mut socket, _) = listener.accept().unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(3)))
                        .unwrap();
                    let mut request = [0; 4096];
                    let n = socket.read(&mut request).unwrap();
                    assert!(request[..n].starts_with(b"GET /client-release.txt "));
                    let _ = write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                });
                assert_eq!(client_tag(addr).is_some(), valid);
            });
        }
    }
}
