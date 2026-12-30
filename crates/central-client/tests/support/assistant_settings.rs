//! The assistant's settings over the website's real listener
//! (`docs/website/assistant-settings.md` §8): an administrator reads the defaults and saves
//! a key, which is sealed before the store sees it and never comes back;
//! the page learns only its host and time, and a seal that does not open
//! under this installation, or was made for another host, reads as
//! unreadable. The save hands the settings to the desk at once: a player
//! is offered the assistant, asks, and polls a checked answer, which the
//! fixture's development model writes without calling anyone; switched off
//! again, nothing is offered.
use super::{
    Http,
    browser::Browser,
    password::{OLD, browser_sign_in, close, context, moved},
};
use central_api::{
    Error, Token,
    admin::{
        AdminAnswer, AdminRequest, AiPlayerSettings,
        ai::draft::{Draft, Reply, Request as Step},
    },
    assistant::{
        Answer, Ask, DeckAsk, DeckSource, Language, Offer, SearchAsk, Surface, TableAsk,
        TableTemplate, Task, Tier,
        settings::{KeyChange, KeyState, ProviderKey, Settings},
    },
    ranked::ai::AiKind,
    wire::{Request, Response},
};
use central_client::{
    Session,
    assistant::{Polled, Started},
};
use central_postgres::appoint_admin;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use std::time::Duration;
use tokio::runtime::Runtime;

/// Synthetic, and never a provider's: the suite calls no model.
const KEY: &str = "fake-key-for-tests-only";

pub(crate) struct FixtureCatalog;

impl central_assistant::Catalog for FixtureCatalog {
    fn resolve(
        &self,
        card: &central_api::assistant::LogCard,
    ) -> Option<central_assistant::Printing<'_>> {
        (card.oracle_id == "00000000-0000-0000-0000-000000000001"
            && card.printing_id == "00000000-0000-0000-0000-000000000002"
            && card.finish == central_api::assistant::LogFinish::Etched)
            .then_some(central_assistant::Printing {
                name: "Synthetic Example",
                oracle_text: "Draw a card.",
                image: true,
            })
    }
}

/// `job`'s answer once the desk has it, checked against `ask` by the
/// client as it is read.
fn settled(http: &Http, player: &Session, job: [u8; 16], ask: &Ask) -> (Answer, u16) {
    for _ in 0..100 {
        match player.assistant_poll(http, job, ask).unwrap() {
            Polled::Pending { .. } => std::thread::sleep(Duration::from_millis(50)),
            Polled::Done { answer, left } => return (answer, left),
            Polled::Failed(_) | Polled::Gone => panic!("the job came to nothing"),
        }
    }
    panic!("the job never finished");
}

/// A player's search, table and deck, answered by the development model.
fn asked(http: &Http, player: &Session) {
    let offer = player.assistant_offer(http).unwrap();
    assert_eq!(
        offer.tasks,
        [
            Task::Search,
            Task::Table,
            Task::Deck,
            Task::Room,
            Task::TableLoops,
            Task::GameLog,
            Task::BugReview,
            Task::RoomSteps,
            Task::LogExplanation,
            Task::ZoneHelp,
        ]
    );
    assert_eq!(offer.tiers.len(), 3);
    assert_eq!(
        (offer.provider.as_str(), offer.left, offer.daily),
        ("DeepSeek", 30, 30)
    );
    let search = search_for("cheap red goblins");
    let Started::Job { job, within_secs } = player
        .assistant_ask(http, Tier::Low, Language::En, search.clone())
        .unwrap()
    else {
        panic!("no job started");
    };
    assert_eq!(within_secs, 20);
    let (Answer::Search(plan), left) = settled(http, player, job, &search) else {
        panic!("not a search");
    };
    assert_eq!((plan.query.as_str(), left), ("mv<=2 c:r t:goblin", 29));
    // an answer is read once
    assert!(matches!(
        player.assistant_poll(http, job, &search).unwrap(),
        Polled::Gone
    ));
    let table = Ask::Table(TableAsk {
        prompt: "Commander for 4. Schleifen unterbrechen.".into(),
        clocks: vec!["None".into()],
        levels: Vec::new(),
        loop_rules: true,
    });
    let Started::Job { job, .. } = player
        .assistant_ask(http, Tier::High, Language::De, table.clone())
        .unwrap()
    else {
        panic!("no job started");
    };
    let (Answer::Table(plan), left) = settled(http, player, job, &table) else {
        panic!("not a table");
    };
    assert_eq!(
        (plan.template, plan.players, left),
        (Some(TableTemplate::Commander), Some(4), 28)
    );
    assert_eq!(plan.loops, Some(central_api::assistant::TableLoops::Break));
    // a deck out of pasted text, with the time a deck is given
    let deck = Ask::Deck(DeckAsk {
        prompt: String::new(),
        source: DeckSource::Text {
            text: "Deck\n4 Lightning Bolt (2XM) 141\n20 Mountain".into(),
        },
    });
    let Started::Job { job, within_secs } = player
        .assistant_ask(http, Tier::Low, Language::En, deck.clone())
        .unwrap()
    else {
        panic!("no job started");
    };
    assert_eq!(within_secs, 60);
    let (Answer::Deck(plan), left) = settled(http, player, job, &deck) else {
        panic!("not a deck");
    };
    let read: Vec<_> = plan
        .rows
        .iter()
        .map(|row| (row.count, row.name.as_str(), row.set.as_deref()))
        .collect();
    assert_eq!(
        (read, left),
        (
            vec![(4, "Lightning Bolt", Some("2XM")), (20, "Mountain", None)],
            27
        )
    );
    room_proposal(http, player);
    game_log_advice(http, player);
    structured_log(http, player);
    room_steps(http, player);
    zone_help(http, player);
}

fn structured_log(http: &Http, player: &Session) {
    use central_api::assistant::{ExplanationAsk, ExplanationLine, LogCard, LogFinish};
    let card = LogCard {
        oracle_id: "00000000-0000-0000-0000-000000000001".into(),
        printing_id: "00000000-0000-0000-0000-000000000002".into(),
        finish: LogFinish::Etched,
    };
    let ask = Ask::LogExplanation(ExplanationAsk {
        prompt: "Why did this happen?".into(),
        turns: 3,
        cards: vec![card.clone()],
        lines: vec![ExplanationLine {
            turn: 3,
            phase: "Main".into(),
            text: "P1 drew a card.".into(),
            cards: vec![card.clone()],
        }],
    });
    let Started::Job { job, .. } = player
        .assistant_ask(http, Tier::Low, Language::En, ask.clone())
        .unwrap()
    else {
        panic!("no structured log job started")
    };
    let (Answer::LogExplanation(plan), 23) = settled(http, player, job, &ask) else {
        panic!("missing structured answer or incorrect quota")
    };
    assert!(plan.art == [card]);
    assert_eq!((plan.marks[0].first, plan.marks[0].last), (1, 1));
}

fn game_log_advice(http: &Http, player: &Session) {
    use central_api::assistant::LogAsk;
    let log = LogAsk {
        prompt: "test-warning".into(),
        lines: vec!["P1 passed".into()],
    };
    for (ask, remaining) in [(Ask::GameLog(log.clone()), 25), (Ask::BugReview(log), 24)] {
        let Started::Job { job, .. } = player
            .assistant_ask(http, Tier::Low, Language::De, ask.clone())
            .unwrap()
        else {
            panic!("no log job started")
        };
        let (answer, left) = settled(http, player, job, &ask);
        assert_eq!(left, remaining);
        assert!(answer.check(&ask).is_ok());
        let (Answer::GameLog(plan) | Answer::BugReview(plan)) = answer else {
            panic!("not log advice")
        };
        assert_eq!(plan.misunderstanding, remaining == 24);
    }
}

fn room_proposal(http: &Http, player: &Session) {
    use central_api::assistant::room::{Exchange, RoomAsk, RoomPlan};
    let ask = Ask::Room(RoomAsk {
        prompt: "Swap the starting positions of P1 and P2".into(),
        chairs: 4,
    });
    let Started::Job { job, .. } = player
        .assistant_ask(http, Tier::Low, Language::En, ask.clone())
        .unwrap()
    else {
        panic!("no room job started");
    };
    assert!(matches!(
        settled(http, player, job, &ask),
        (
            Answer::Room(RoomPlan::Move {
                from: 1,
                to: 2,
                operation: Exchange::SwapSetup
            }),
            26
        )
    ));
}

/// A room's words with its numbered picture, answered as closed steps; and a
/// picture that names somebody the words do not is no ask at all.
fn room_steps(http: &Http, player: &Session) {
    use central_api::assistant::steps::{Chair, GameKind, Picture, Step, StepsAsk, Who};
    let chair = |who, team| Chair {
        who,
        called: None,
        team,
        fixed: false,
        ready: false,
        deck: false,
        level: None,
        life: None,
        cards: 0,
    };
    let room = StepsAsk {
        prompt: "Spread the teams evenly and start the game".into(),
        room: Picture {
            chairs: vec![
                chair(Who::Host, 1),
                chair(Who::Person, 1),
                chair(Who::Person, 2),
                chair(Who::Person, 2),
            ],
            game: GameKind::Commander,
            life: 40,
            mulligans: 1,
            loops: None,
            ban_list: false,
            levels: vec!["novice".into()],
            decks: Vec::new(),
            ban_lists: Vec::new(),
            models: Vec::new(),
        },
        earlier: None,
    };
    let mut named = room.clone();
    named.room.chairs[1].called = Some("Somebody else".into());
    assert!(
        player
            .assistant_ask(http, Tier::Low, Language::En, Ask::RoomSteps(named))
            .is_err()
    );
    let ask = Ask::RoomSteps(room);
    let Started::Job { job, within_secs } = player
        .assistant_ask(http, Tier::Low, Language::En, ask.clone())
        .unwrap()
    else {
        panic!("no job of steps started");
    };
    assert_eq!(within_secs, 60);
    let (Answer::RoomSteps(plan), 22) = settled(http, player, job, &ask) else {
        panic!("no steps, or the wrong quota")
    };
    assert!(matches!(
        plan.steps.as_slice(),
        [Step::SpreadTeams {}, Step::Begin {}]
    ));
}

/// Words about an open zone, to explain and to advise; and a card the
/// catalogue lacks, which starts nothing, costs nothing and is named.
fn zone_help(http: &Http, player: &Session) {
    use central_api::assistant::{
        LogCard, LogFinish,
        zone::{Board, Offered, Phase, Question, Seat, Want, ZoneAsk},
    };
    let listed = LogCard {
        oracle_id: "00000000-0000-0000-0000-000000000001".into(),
        printing_id: "00000000-0000-0000-0000-000000000002".into(),
        finish: LogFinish::Etched,
    };
    let seat = |me| Seat {
        me,
        life: 20,
        permanents: Vec::new(),
        graveyard: 0,
        exile: 0,
        library: 60,
        hand: 7,
    };
    let row = |legal| Offered {
        card: 0,
        copies: 1,
        legal,
    };
    let explain = ZoneAsk {
        want: Want::Explain,
        prompt: "What is asked here?".into(),
        question: Question::Search,
        min: 0,
        max: 1,
        sum: None,
        cards: vec![listed.clone()],
        source: Some(0),
        focus: Vec::new(),
        unlisted: 0,
    };
    let advise = ZoneAsk {
        want: Want::Advise(Board {
            offered: vec![row(false), row(true)],
            hand: Vec::new(),
            seats: vec![seat(true), seat(false)],
            turn: 3,
            phase: Phase::FirstMain,
            my_turn: true,
        }),
        ..explain.clone()
    };
    let start = |ask: &ZoneAsk| {
        let ask = Ask::ZoneHelp(ask.clone());
        player.assistant_ask(http, Tier::Low, Language::De, ask)
    };
    let mut lacking = explain.clone();
    lacking.cards.push(LogCard {
        finish: LogFinish::Foil,
        ..listed
    });
    // a card nobody names never leaves the client
    assert!(start(&lacking).is_err());
    lacking.focus = vec![1];
    assert_eq!(start(&lacking).unwrap(), Started::Unlisted(vec![1]));
    for (ask, at, remaining) in [(explain, 0, 21), (advise, 1, 20)] {
        let Started::Job { job, within_secs } = start(&ask).unwrap() else {
            panic!("no job for a zone started");
        };
        assert_eq!(within_secs, 60);
        let (Answer::ZoneHelp(help), left) = settled(http, player, job, &Ask::ZoneHelp(ask)) else {
            panic!("no help with a zone")
        };
        assert_eq!(left, remaining);
        assert_eq!(help.marks.len(), 1);
        assert_eq!(help.marks[0].at, at);
        assert_ne!(help.say, "");
    }
}

/// The drafts for AI players over the website's listener: the administrator
/// asks, the development model answers from what Central holds, and nothing
/// has changed when the draft arrives (`docs/website/assistant.md` §"Drafts for AI
/// players").
fn drafted(desk: &Desk<'_>) {
    let step = |request: Step| {
        let request = AdminRequest::AiDrafts { request };
        match desk.ask(request) {
            Ok(Response::Admin {
                answer: AdminAnswer::AiDrafts { reply },
            }) => reply,
            _ => panic!("no answer about drafts"),
        }
    };
    let settings = AiPlayerSettings {
        kind: AiKind::House,
        profile: "house:expert".into(),
        label: "Haus-KI".into(),
        max_games: 1,
        daily_games: None,
        display_name: "Entwurfsfreund".into(),
    };
    let created = desk.ask(AdminRequest::CreateAiPlayer {
        settings,
        tag: None,
    });
    let Ok(Response::Admin {
        answer: AdminAnswer::AiPlayerCreated { account, .. },
    }) = created
    else {
        panic!("no AI player");
    };
    let players = || match desk.ask(AdminRequest::AiPlayers) {
        Ok(Response::Admin {
            answer: AdminAnswer::AiPlayers { players },
        }) => players,
        _ => panic!("no AI players"),
    };
    let before = players();
    let Reply::Offer { provider, left } = step(Step::Offer) else {
        panic!("no offer");
    };
    assert_eq!((provider.as_str(), left), ("DeepSeek", 30));
    let Reply::Asked { job, .. } = step(Step::Ask {
        about: Some(account),
        words: "Switch the first one off.\nThank you.".into(),
    }) else {
        panic!("no job started");
    };
    let answer = (0..100).find_map(|_| match step(Step::Poll { job }) {
        Reply::Pending { .. } => {
            std::thread::sleep(Duration::from_millis(50));
            None
        }
        reply => Some(reply),
    });
    let Some(Reply::Done { drafts, left: 29 }) = answer else {
        panic!("no drafts");
    };
    let [Draft::Switch { enabled: false, .. }] = drafts.drafts[..] else {
        panic!("another draft");
    };
    assert_eq!(players(), before);
    assert_eq!(step(Step::Poll { job }), Reply::Gone);
    // out of its bounds, nothing is asked and nothing counted
    let empty = desk.ask(AdminRequest::AiDrafts {
        request: Step::Ask {
            about: None,
            words: " ".into(),
        },
    });
    assert_eq!(empty.err(), Some(Error::Rejected));
    assert!(matches!(
        desk.ask(AdminRequest::RemoveAiPlayer { account }),
        Ok(Response::Done)
    ));
}

/// The administrator's website session.
struct Desk<'a> {
    browser: &'a Browser,
    cookie: Token,
}

impl Desk<'_> {
    fn ask(&self, request: AdminRequest) -> Result<Response, Error> {
        self.browser
            .answer(&Request::Admin { request }, Some(&self.cookie))
    }

    /// The row as the page reads it, after holding the whole answer to
    /// never carrying the key.
    fn read(&self) -> (Settings, KeyState, Option<i64>) {
        let answer = self.ask(AdminRequest::AssistantSettings).unwrap();
        let encoded = central_api::encode(&answer).unwrap();
        assert!(
            !encoded.windows(KEY.len()).any(|at| at == KEY.as_bytes()),
            "an answer carried the key"
        );
        let Response::Admin {
            answer:
                AdminAnswer::AssistantSettings {
                    settings,
                    key,
                    changed_at,
                    ..
                },
        } = answer
        else {
            panic!("the assistant's settings");
        };
        (settings, key, changed_at)
    }

    fn save(&self, settings: Settings, key: KeyChange) -> Result<Response, Error> {
        self.ask(AdminRequest::SetAssistantSettings { settings, key })
    }
}

fn on() -> Settings {
    Settings {
        enabled: true,
        ..Settings::default()
    }
}

fn exec(runtime: &Runtime, operator: &DatabaseConnection, sql: &str) {
    // Fixed synthetic statements, never user input.
    runtime.block_on(operator.execute_unprepared(sql)).unwrap();
}

pub(crate) fn run(
    http: &Http,
    browser: &Browser,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let browser = Browser {
        address: browser.address,
        client: "198.51.100.47",
    };
    let (admin, session) = moved(http, bridge, "assistant-settings-web");
    close(http, bridge, "assistant-settings-web", admin);
    drop(session);
    // Before the role, neither a read nor a save.
    let cookie = browser_sign_in(&browser, admin, context(http, admin), OLD);
    let early = Desk {
        browser: &browser,
        cookie,
    };
    for request in [
        AdminRequest::AssistantSettings,
        AdminRequest::AiDrafts {
            request: Step::Offer,
        },
    ] {
        assert_eq!(early.ask(request).err(), Some(Error::Rejected));
    }
    runtime
        .block_on(appoint_admin(operator, "assistant-settings-web"))
        .unwrap();
    let desk = Desk {
        cookie: browser_sign_in(&browser, admin, context(http, admin), OLD),
        browser: &browser,
    };

    let (settings, key, changed_at) = desk.read();
    assert_eq!(settings, Settings::default());
    assert_eq!(key, KeyState::default());
    assert_eq!(changed_at, None);
    // On without a key: the key is optional (a server that wants none, such
    // as LM Studio, is asked without one), so it saves and nothing is held.
    assert!(matches!(
        desk.save(on(), KeyChange::Keep),
        Ok(Response::Done)
    ));
    let (settings, key, changed_at) = desk.read();
    assert_eq!(settings, on());
    assert_eq!(key, KeyState::default());
    assert!(changed_at.is_some());

    // A key goes in once; the page learns its host and when.
    let value = ProviderKey::new(KEY.to_owned()).unwrap();
    assert!(matches!(
        desk.save(on(), KeyChange::Set { value }),
        Ok(Response::Done)
    ));
    let (settings, key, changed_at) = desk.read();
    assert_eq!(settings, on());
    assert_eq!(key.host.as_deref(), Some("api.deepseek.com"));
    assert!(key.set_at.is_some() && changed_at.is_some());
    assert!(!key.unreadable);
    // What the database holds is the seal: version, nonce, ciphertext, tag,
    // and nowhere the key.
    let sealed: Vec<u8> = runtime
        .block_on(operator.query_one_raw(sea_orm::Statement::from_string(
            sea_orm::DbBackend::Postgres,
            "SELECT key_sealed FROM central_identity.assistant_settings".to_owned(),
        )))
        .unwrap()
        .unwrap()
        .try_get("", "key_sealed")
        .unwrap();
    assert_eq!(sealed.len(), 1 + 24 + KEY.len() + 16);
    assert_eq!(sealed[0], 1);
    assert!(!sealed.windows(KEY.len()).any(|at| at == KEY.as_bytes()));

    // The save configured the desk: a player is offered it and asks.
    let (_, player) = moved(http, bridge, "assistant-player");
    asked(http, &player);
    // An administrator asks it for drafts about the AI players.
    drafted(&desk);

    // The seal moved to another host by hand does not open there.
    exec(
        runtime,
        operator,
        "UPDATE central_identity.assistant_settings
         SET base_url = 'https://api.openai.com/v1', key_host = 'api.openai.com'",
    );
    let (_, key, _) = desk.read();
    assert_eq!(key.host.as_deref(), Some("api.openai.com"));
    assert!(key.unreadable);
    // Nor does one from another installation, as after a restore elsewhere.
    exec(
        runtime,
        operator,
        "UPDATE central_identity.assistant_settings
         SET base_url = 'https://api.deepseek.com/v1', key_host = 'api.deepseek.com',
             key_sealed = '\\x01' || pg_catalog.decode(repeat('5a', 63), 'hex')",
    );
    assert!(desk.read().1.unreadable);

    // Removed, and off with it: back to the defaults, no key, nothing to
    // show but the time of the save.
    assert!(matches!(
        desk.save(Settings::default(), KeyChange::Remove),
        Ok(Response::Done)
    ));
    let (settings, key, changed_at) = desk.read();
    assert_eq!(settings, Settings::default());
    assert_eq!(key, KeyState::default());
    assert!(changed_at.is_some());
    // and the desk with it: nothing is offered.
    assert_eq!(player.assistant_offer(http).unwrap(), Offer::none());
    assert_eq!(
        player
            .assistant_ask(http, Tier::Low, Language::En, search_for("goblins"))
            .ok()
            .and_then(|started| match started {
                Started::Declined(reason) => Some(reason),
                Started::Job { .. } | Started::Unlisted(_) => None,
            }),
        Some(central_api::assistant::Declined::NotOffered)
    );
}

fn search_for(prompt: &str) -> Ask {
    Ask::Search(SearchAsk {
        prompt: prompt.into(),
        surface: Surface::Pool,
        current: String::new(),
    })
}
