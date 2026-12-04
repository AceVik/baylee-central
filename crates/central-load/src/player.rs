//! One synthetic player's evening, as the website and the Baylee client
//! make it: registered on the website (the proof of work at the service's
//! own price, OPAQUE enrollment, the recovery wrapper), signed in there and
//! the terms accepted; then the client's sign-in (discovery, OPAQUE, the
//! document restored), its push socket, contacts, chat, presence, the
//! session's upkeep, a gateway's token, ranked, the challenges and the
//! advent calendar, round after round as its polling makes them; signed
//! out at the end and signed in once more, as a client restarted is.

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::{Arc, Barrier, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use central_api::{
    Error, OFFICIAL_ORIGIN, Token, challenges as challenge_api,
    chat::ChatRequest,
    notifications::NotificationRequest,
    presence::{Activity, Choice},
    ranked::{self as ranked_api, Format, League, Track, replica::SeatRequest},
    social::{ContactAction, SocialRequest, SocialResponse},
    terms::TermsSubject,
    wire::{Discovery, GatewayPurpose, Identity, Request, Response},
};
use central_client::{Session, chat::Chat};
use central_crypto::{
    Context,
    opaque::{Enrollment, Login},
    proof::{Work, solve},
    vault::{MasterKey, ObjectContext, RecoveryCode},
};

use crate::http::{Browser, Native, place};
use crate::socket::Socket;
use crate::tally::Tally;

/// What every player thread shares: where the listeners are, the run's
/// names, the players' public tags once drawn, and the points at which they
/// wait for each other (all registered, all asked, all answered).
pub struct Table {
    pub native: SocketAddr,
    pub browser: SocketAddr,
    pub prefix: String,
    pub players: usize,
    pub rounds: usize,
    pub pause: Duration,
    pub tally: Arc<Tally>,
    pub tags: Mutex<Vec<Option<u32>>>,
    pub barrier: Barrier,
}

/// A step that failed: the training is then not what it claims to be.
pub type Step = Result<(), String>;

/// The points every player meets the others at: registered, asked, answered.
const BARRIERS: u8 = 3;

fn failed(step: &'static str) -> impl Fn(Error) -> String {
    move |error| format!("{step}: {error:?}")
}

fn copy(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

/// A random lower-case hex string of `bytes` bytes.
pub fn hex(bytes: usize) -> String {
    let mut raw = vec![0_u8; bytes];
    let _ = getrandom::fill(&mut raw);
    raw.iter()
        .fold(String::with_capacity(bytes * 2), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// A version 7 UUID (RFC 9562): the queue's operation keys must be one.
fn uuid_v7() -> [u8; 16] {
    let mut id = [0_u8; 16];
    let _ = getrandom::fill(&mut id);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let ms = u64::try_from(ms).unwrap_or(0).to_be_bytes();
    id[..6].copy_from_slice(&ms[2..]);
    id[6] = 0x70 | (id[6] & 0x0f);
    id[8] = 0x80 | (id[8] & 0x3f);
    id
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// The account document a client keeps: its settings, decks' names and
/// the like, a few KiB of JSON. Central sees only its ciphertext.
fn document(index: usize, revision: usize) -> Vec<u8> {
    let decks: Vec<String> = (0..12)
        .map(|n| {
            format!(r#"{{"name":"Deck {n} of player {index}","format":"standard","cards":60}}"#)
        })
        .collect();
    format!(
        r#"{{"version":1,"revision":{revision},"settings":{{"language":"de","volume":0.7,"animations":true}},"decks":[{}]}}"#,
        decks.join(",")
    )
    .into_bytes()
}

/// What a person's registration leaves.
struct Registered {
    identity: Identity,
    context: Context,
}

/// Registration as the website makes it: the challenge, the proof, the
/// reservation, OPAQUE enrollment with the recovery wrapper and the first
/// document.
fn register(
    web: &Browser<'_>,
    username: &str,
    display: &str,
    password: &str,
) -> Result<Registered, String> {
    let Response::RegisterWork {
        nonce,
        parts,
        difficulty,
        memory,
        passes,
        ..
    } = web
        .answer(&Request::RegisterChallengeFor { signals: 0 }, None)
        .map_err(failed("registration challenge"))?
    else {
        return Err("registration challenge: registration is closed".into());
    };
    let work = Work {
        memory,
        passes,
        parts,
        difficulty,
    };
    let counters = solve(&nonce, work).map_err(|_| "registration proof unsolved".to_owned())?;
    // The service takes no solution sooner than three seconds after the
    // challenge; a page takes that long as well.
    thread::sleep(Duration::from_millis(3100));
    let Response::Enrollment { identity, ticket } = web
        .answer(
            &Request::Register {
                username: username.into(),
                display_name: Some(display.into()),
                nonce,
                counters,
                invite_code: None,
            },
            None,
        )
        .map_err(failed("register"))?
    else {
        return Err("register: no enrollment".into());
    };
    let endpoint = central_api::Endpoint::live();
    let context = Context::new(endpoint.issuer(), identity.account, identity.epoch)
        .map_err(|_| "enrollment context".to_owned())?;
    let (enrollment, message) =
        Enrollment::start(password.into(), context).map_err(|_| "enrollment start".to_owned())?;
    let Response::EnrollmentChallenge { message } = web
        .answer(
            &Request::EnrollmentStart {
                ticket: copy(&ticket),
                message,
            },
            None,
        )
        .map_err(failed("enrollment start"))?
    else {
        return Err("enrollment start: no challenge".into());
    };
    let result = enrollment
        .finish(&message)
        .map_err(|_| "enrollment finish".to_owned())?;
    let master = MasterKey::generate().map_err(|_| "master key".to_owned())?;
    let code = RecoveryCode::generate().map_err(|_| "recovery code".to_owned())?;
    let recovery = code
        .wrap(context, &master)
        .map_err(|_| "recovery wrapper".to_owned())?;
    let object =
        ObjectContext::new(context, identity.account, 1).map_err(|_| "object".to_owned())?;
    let sealed = master
        .seal_object(object, &document(0, 1))
        .map_err(|_| "document".to_owned())?;
    let wrapped = result
        .wrapping_key
        .wrap(&master)
        .map_err(|_| "wrapping".to_owned())?;
    let done = web
        .answer(
            &Request::EnrollmentFinish {
                ticket,
                record: result.upload,
                wrapped_master: wrapped.as_bytes().to_vec(),
                document: sealed,
                recovery: Some(recovery.as_bytes().to_vec()),
            },
            None,
        )
        .map_err(failed("enrollment finish"))?;
    if !matches!(done, Response::Done) {
        return Err("enrollment finish: not done".into());
    }
    Ok(Registered { identity, context })
}

/// The website's sign-in: OPAQUE over the browser listener, the session in a cookie.
fn web_sign_in(
    web: &Browser<'_>,
    registered: &Registered,
    password: &str,
) -> Result<Token, String> {
    let (login, message) = Login::start(password.into(), registered.context)
        .map_err(|_| "web login start".to_owned())?;
    let Response::LoginChallenge { attempt, message } = web
        .answer(
            &Request::LoginStart {
                identity: registered.identity,
                message,
            },
            None,
        )
        .map_err(failed("web login start"))?
    else {
        return Err("web login start: no challenge".into());
    };
    let result = login
        .finish(&message)
        .map_err(|_| "web login finish".to_owned())?;
    web.call(
        &Request::LoginFinish {
            attempt,
            message: result.finalization,
        },
        None,
    )
    .map_err(failed("web login finish"))?
    .session
    .ok_or_else(|| "web login finish: no cookie".to_owned())
}

/// The account area as the website's pages ask for it after a sign-in.
fn web_pages(web: &Browser<'_>, cookie: &Token) -> Result<Option<u32>, String> {
    let status = web
        .answer(&Request::TermsStatus, Some(cookie))
        .map_err(failed("web terms status"))?;
    if let Response::TermsStatus {
        current: Some(current),
        accepted: false,
    } = status
    {
        web.answer(
            &Request::AcceptTerms {
                subject: TermsSubject::Central,
                version: current.version,
                digest: current.digest,
            },
            Some(cookie),
        )
        .map_err(failed("web accept terms"))?;
    }
    let Response::AccountSummary { tag, .. } = web
        .answer(&Request::AccountSummary, Some(cookie))
        .map_err(failed("web account summary"))?
    else {
        return Err("web account summary: another answer".into());
    };
    let _ = web.answer(
        &Request::Notifications {
            request: NotificationRequest::Read { endpoint: None },
        },
        Some(cookie),
    );
    let _ = web.answer(
        &Request::Challenges {
            request: challenge_api::Request::Progress,
        },
        Some(cookie),
    );
    let _ = web.answer(
        &Request::Social {
            request: SocialRequest::Contacts,
        },
        Some(cookie),
    );
    let _ = web.answer(&Request::Presence, Some(cookie));
    Ok(tag)
}

/// The client's sign-in: discovery, OPAQUE, the document restored and confirmed.
fn client_sign_in(client: &Native<'_>, username: &str, password: &str) -> Result<Session, String> {
    let Discovery::Central { identity } =
        central_client::discover(client, username.into()).map_err(failed("discover"))?
    else {
        return Err("discover: not a Central account".into());
    };
    let mut session =
        central_client::login(client, identity, password.into()).map_err(failed("login"))?;
    session
        .confirm_restored(client)
        .map_err(failed("confirm restore"))?;
    Ok(session)
}

/// The tags of the players `index` asks to be friends with: the next two.
fn asked(index: usize, players: usize) -> impl Iterator<Item = usize> {
    (1..=2)
        .filter(move |step| *step < players)
        .map(move |step| (index + step) % players)
}

/// The players that asked `index`: the two before it.
fn asking(index: usize, players: usize) -> impl Iterator<Item = usize> {
    (1..=2)
        .filter(move |step| *step < players)
        .map(move |step| (index + players - step) % players)
}

/// Where in `pause` player `index` of `players` begins its rounds.
fn stagger(index: usize, players: usize, pause: Duration) -> Duration {
    let at = u32::try_from(index).unwrap_or(u32::MAX);
    let of = u32::try_from(players.max(1)).unwrap_or(u32::MAX);
    pause / of * at.min(of)
}

fn dm(a: u32, b: u32) -> String {
    let (low, high) = if a < b { (a, b) } else { (b, a) };
    format!("dm:{low:04x}:{high:04x}")
}

/// Runs player `index` and answers the step that failed, if one did.
pub fn run(index: usize, table: &Table) -> Step {
    let tally = &*table.tally;
    let place = place(index);
    let web = Browser::new(table.browser, place.clone(), tally);
    let client = Native::new(table.native, place.clone(), tally);
    let username = format!("{}-p{index}", table.prefix);
    let display = format!("Trainer{index}");
    let password = hex(16);
    let passed = std::cell::Cell::new(0_u8);
    let meet = || {
        table.barrier.wait();
        passed.set(passed.get() + 1);
    };
    let outcome = (|| -> Step {
        let registered = register(&web, &username, &display, &password)?;
        let cookie = web_sign_in(&web, &registered, &password)?;
        let tag = web_pages(&web, &cookie)?.ok_or("account summary: no tag")?;
        table.tags.lock().unwrap_or_else(PoisonError::into_inner)[index] = Some(tag);
        let session = client_sign_in(&client, &username, &password)?;
        let chat = Chat::new(
            session.chat_identity().map_err(failed("chat identity"))?,
            tag,
        )
        .map_err(failed("chat"))?;
        let registration = chat.registration().map_err(failed("chat registration"))?;
        session
            .social(
                &client,
                SocialRequest::Chat {
                    request: ChatRequest::Register {
                        device: registration,
                    },
                },
            )
            .map_err(failed("chat register"))?;
        let friends = befriend(index, table, &client, &session, &meet)?;
        let bearer = client.bearer().ok_or("no session bearer")?;
        let socket = Socket::open(table.native, &place, &bearer, Arc::clone(&table.tally))
            .map_err(failed("push socket"))?;
        let mut seat = Seat {
            index,
            tag,
            friends,
            client: &client,
            session,
            chat,
            cursor: 0,
            queued: None,
        };
        // Players do not sit down in step: each begins its rounds at its own
        // point of the first pause, as people who came in at different times.
        thread::sleep(stagger(index, table.players, table.pause));
        for round in 0..table.rounds {
            seat.evening(round);
            web_round(&web, &cookie, round);
            thread::sleep(table.pause);
        }
        seat.leave();
        socket.close();
        seat.session.logout(&client).map_err(failed("logout"))?;
        let _ = web.answer(&Request::Logout, Some(&cookie));
        // A client started again later: the same sign-in, a shorter visit.
        let again = client_sign_in(&client, &username, &password)?;
        let _ = again.check_active(&client);
        let _ = again.contacts(&client);
        let _ = again.ranked(&client, ranked_api::Request::OwnProfile { season: None });
        again.logout(&client).map_err(failed("second logout"))?;
        Ok(())
    })();
    // A player that failed still meets the others at every barrier it
    // missed, or they would wait for it forever.
    for _ in passed.get()..BARRIERS {
        table.barrier.wait();
    }
    outcome
}

/// The friendships: every player asks the next two, once all are
/// registered, and accepts the two before it, once all have asked. Answers
/// the friends' tags.
fn befriend(
    index: usize,
    table: &Table,
    client: &Native<'_>,
    session: &Session,
    meet: &dyn Fn(),
) -> Result<Vec<u32>, String> {
    // Everyone registered: the tags are known.
    meet();
    let tags: Vec<u32> = table
        .tags
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|t| t.unwrap_or(0))
        .collect();
    for other in asked(index, table.players) {
        let _ = session.contact_lookup(client, tags[other]);
        session
            .contact_change(client, tags[other], ContactAction::Request)
            .map_err(failed("contact request"))?;
    }
    meet();
    for other in asking(index, table.players) {
        session
            .contact_change(client, tags[other], ContactAction::Accept)
            .map_err(failed("contact accept"))?;
    }
    meet();
    Ok(asked(index, table.players)
        .chain(asking(index, table.players))
        .map(|other| tags[other])
        .collect())
}

/// A signed-in client's state between its rounds.
struct Seat<'a> {
    index: usize,
    tag: u32,
    friends: Vec<u32>,
    client: &'a Native<'a>,
    session: Session,
    chat: Chat,
    /// The inbox's cursor: the last delivery read.
    cursor: u64,
    /// The ranked search begun last round, to end in the next.
    queued: Option<[u8; 16]>,
}

impl Seat<'_> {
    /// One round of the client's polling and the player's doing.
    fn evening(&mut self, round: usize) {
        self.social(round);
        self.upkeep(round);
        self.play(round);
    }

    /// Presence, contacts, the chat directory, a message and the inbox.
    fn social(&mut self, round: usize) {
        let (client, session) = (self.client, &self.session);
        // Presence: the client reports what it does at every dial and change.
        let choice = if round % 4 == 3 {
            Choice::Afk
        } else {
            Choice::Online
        };
        // A choice is sent when it changes and read back at a dial: the
        // session has ten of both a minute (`central-identity` `live.rs`).
        if matches!(round % 4, 0 | 3) {
            let _ = session.set_presence(client, choice);
        }
        let activity = (!round.is_multiple_of(2)).then_some(Activity::Playing);
        let _ = session.report_presence(client, activity, false, None);
        if round.is_multiple_of(2) {
            let _ = session.presence_choice(client);
        }
        // Contacts and the chat directory, as the membership refresh reads them.
        let _ = session.contacts(client);
        let mut directory = vec![self.tag];
        directory.extend_from_slice(&self.friends);
        if let Ok(SocialResponse::Chat {
            response: central_api::chat::ChatResponse::Keys { keys },
        }) = session.social(
            client,
            SocialRequest::Chat {
                request: ChatRequest::Keys { tags: directory },
            },
        ) {
            for account in keys {
                let _ = self.chat.observe(account);
            }
        }
        // A message to one friend a round, then the inbox read to its end.
        if let Some(&friend) = self.friends.get(round % self.friends.len().max(1)) {
            let conv = dm(self.tag, friend);
            let text = format!("Runde {round}: gg von Trainer{}, noch eine?", self.index);
            if let Ok(sealed) = self
                .chat
                .seal(&conv, text, false, &[self.tag, friend], now_ms())
            {
                let _ = session.social(
                    client,
                    SocialRequest::Chat {
                        request: ChatRequest::Send { conv, sealed },
                    },
                );
            }
        }
        for _ in 0..4 {
            let Ok(SocialResponse::Chat {
                response: central_api::chat::ChatResponse::Inbox { messages, more },
            }) = session.social(
                client,
                SocialRequest::Chat {
                    request: ChatRequest::Inbox {
                        device: self.chat.device().to_owned(),
                        after: self.cursor,
                    },
                },
            )
            else {
                break;
            };
            for delivery in &messages {
                self.cursor = self.cursor.max(delivery.seq);
                let _ = self.chat.open(delivery);
            }
            if !more {
                break;
            }
        }
    }

    /// The session's upkeep and a game's admission at the official gateway.
    fn upkeep(&mut self, round: usize) {
        let client = self.client;
        let _ = self.session.check_active(client);
        if round.is_multiple_of(3) {
            let _ = self.session.renew(client);
        }
        if round.is_multiple_of(2) {
            let _ = self.session.save(client, &document(self.index, round + 2));
            let _ = self.session.refresh(client);
        }
        let _ = self
            .session
            .gateway_token(client, OFFICIAL_ORIGIN.into(), GatewayPurpose::Admit);
    }

    /// Ranked (the own standing, a deck's preview, a search begun or
    /// ended, a ladder), the daily and weekly tasks and the advent calendar.
    fn play(&mut self, round: usize) {
        let (client, session, index) = (self.client, &self.session, self.index);
        let _ = session.ranked(client, ranked_api::Request::OwnProfile { season: None });
        let _ = session.ranked(client, ranked_api::Request::Status);
        if round.is_multiple_of(2) {
            let pool = vec![ranked_api::PoolEntry {
                card: [u8::try_from(index % 200).unwrap_or(0); 32],
                copies: 60,
            }];
            let _ = session.preview_ranked_deck(client, Format::Standard, pool);
        }
        if let Some(key) = self.queued.take() {
            let _ = session.ranked(client, ranked_api::Request::Cancel { key });
        } else {
            let key = uuid_v7();
            let format = [Format::Standard, Format::Highlander, Format::Commander][index % 3];
            let mut deck = [0_u8; 32];
            let _ = getrandom::fill(&mut deck);
            let joined = session.replica(
                client,
                SeatRequest::Join {
                    key,
                    format,
                    deck,
                    ai: ranked_api::ai::AiOpponents::None,
                },
            );
            if joined.is_ok() {
                self.queued = Some(key);
            }
        }
        let _ = central_client::ranked::read(
            client,
            ranked_api::Request::Board {
                season: None,
                format: Format::Standard,
                track: if round.is_multiple_of(2) {
                    Track::Player
                } else {
                    Track::Deck
                },
                league: League::Gold,
                division: None,
                after: None,
                players: ranked_api::ai::BoardPlayers::Everyone,
            },
        );
        let _ = session.challenges(client, challenge_api::Request::Progress);
        let _ = session.advent(client, central_api::advent::Request::CurrentCalendar {});
        if !round.is_multiple_of(2) {
            let _ = session.advent(
                client,
                central_api::advent::Request::Collection { after: None },
            );
        }
    }

    /// Ends the search left open, if one is.
    fn leave(&mut self) {
        if let Some(key) = self.queued.take() {
            let _ = self
                .session
                .ranked(self.client, ranked_api::Request::Cancel { key });
        }
    }
}

/// The website's pages a signed-in visitor opens again in a round.
fn web_round(web: &Browser<'_>, cookie: &Token, round: usize) {
    let _ = web.answer(&Request::AccountSummary, Some(cookie));
    if round.is_multiple_of(2) {
        let _ = web.answer(
            &Request::Social {
                request: SocialRequest::Contacts,
            },
            Some(cookie),
        );
        // The website's ranked page reads the public ladder; the account's own
        // ranked data is the game client's (`browser_operation`).
        let _ = web.answer(
            &Request::Ranked {
                request: ranked_api::Request::Seasons { before: None },
            },
            Some(cookie),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_begin_spread_over_the_pause() {
        let pause = Duration::from_millis(1600);
        assert_eq!(stagger(0, 16, pause), Duration::ZERO);
        assert_eq!(stagger(4, 16, pause), Duration::from_millis(400));
        assert_eq!(stagger(15, 16, pause), Duration::from_millis(1500));
        assert_eq!(stagger(3, 0, pause), pause);
    }

    #[test]
    fn friendships_pair_up_both_ways() {
        let players = 6;
        for index in 0..players {
            for other in asked(index, players) {
                assert!(asking(other, players).any(|back| back == index));
            }
        }
        assert_eq!(asked(0, 2).collect::<Vec<_>>(), [1]);
        assert_eq!(dm(9, 7), "dm:0007:0009");
    }

    #[test]
    fn queue_keys_are_version_seven() {
        let id = uuid_v7();
        assert_eq!(id[6] >> 4, 7);
        assert_eq!(id[8] >> 6, 2);
    }
}
