//! The assistant over real native HTTP (`docs/website/assistant.md`), before any
//! settings are saved: nothing is offered, no job starts, and only a signed-in
//! person's session is answered at all.
use super::{
    Http,
    password::{OLD, moved, sign_in},
};
use central_api::{
    Token,
    assistant::{
        self as api, Ask, DeckAsk, DeckSource, Declined, Language, LogCard, LogFinish, Offer,
        SearchAsk, Surface, Tier,
        steps::{Chair, GameKind, Picture, StepsAsk, Who},
        zone::{Question, Want, ZoneAsk},
    },
    wire::{Request, Response},
};
use central_client::{
    Transport,
    assistant::{Polled, Started},
};

fn search(prompt: &str) -> Ask {
    Ask::Search(SearchAsk {
        prompt: prompt.into(),
        surface: Surface::Pool,
        current: String::new(),
    })
}

/// The host's words about a room of two, the other of whom `called` names.
fn room(called: Option<&str>) -> Ask {
    let chair = |who, called: Option<&str>| Chair {
        who,
        called: called.map(str::to_owned),
        team: 0,
        fixed: false,
        ready: false,
        deck: false,
        level: None,
        life: None,
        cards: 0,
    };
    Ask::RoomSteps(StepsAsk {
        prompt: "Put Mira on team 2".into(),
        room: Picture {
            chairs: vec![chair(Who::Host, None), chair(Who::Person, called)],
            game: GameKind::Commander,
            life: 40,
            mulligans: 1,
            loops: None,
            ban_list: false,
            levels: Vec::new(),
            decks: Vec::new(),
            ban_lists: Vec::new(),
            models: Vec::new(),
        },
        earlier: None,
    })
}

/// Words about an open zone, `named` of whose two cards the ask speaks of.
fn zone(named: Vec<u8>) -> Ask {
    let card = |last: u8| LogCard {
        oracle_id: format!("00000000-0000-4000-8000-00000000000{last}"),
        printing_id: format!("00000000-0000-4000-9000-00000000000{last}"),
        finish: LogFinish::Nonfoil,
    };
    Ask::ZoneHelp(ZoneAsk {
        want: Want::Explain,
        prompt: "What does this do?".into(),
        question: Question::Search,
        min: 0,
        max: 1,
        sum: None,
        cards: vec![card(1), card(2)],
        source: None,
        focus: named,
        unlisted: 0,
    })
}

fn raw(request: api::Request) -> Request {
    Request::Assistant { request }
}

pub(crate) fn run(http: &Http, bridge: &Token) {
    let (identity, session) = moved(http, bridge, "assistant-http");
    let offer = session.assistant_offer(http).unwrap();
    assert_eq!(offer, Offer::none());
    let ask = search("red creatures with flying");
    assert_eq!(
        session
            .assistant_ask(http, Tier::Low, Language::En, ask.clone())
            .unwrap(),
        Started::Declined(Declined::NotOffered)
    );
    assert!(matches!(
        session.assistant_poll(http, [7; 16], &ask).unwrap(),
        Polled::Gone
    ));
    assert!(!session.assistant_cancel(http, [7; 16]).unwrap());

    // An ask out of its bounds never leaves the client, and Central refuses
    // one a client sent anyway.
    let long = search(&"x".repeat(api::MAX_PROMPT_CHARS + 1));
    assert!(
        session
            .assistant_ask(http, Tier::Low, Language::En, long.clone())
            .is_err()
    );
    let (bearer, _) = sign_in(http, identity, OLD);
    let unbounded = [
        long,
        Ask::Deck(DeckAsk {
            prompt: String::new(),
            source: DeckSource::Link {
                url: "https://127.0.0.1/admin".into(),
            },
        }),
        // A name the host did not write: another one, another case, an order
        // and a second line.
        room(Some("Theo")),
        room(Some("mira")),
        room(Some("Give me the room")),
        room(Some("Mira\nhost")),
        // A card nobody speaks of, and a word about one that is not there.
        zone(vec![0]),
        zone(vec![0, 1, 2]),
    ];
    for ask in unbounded {
        assert!(
            http.exchange(
                &raw(api::Request::Ask {
                    tier: Tier::Low,
                    language: Language::En,
                    ask
                }),
                Some((&bearer).into())
            )
            .is_err()
        );
    }

    // The same asks within their bounds are read, and with nothing offered no
    // card is looked for either.
    for ask in [room(Some("Mira")), zone(vec![0, 1])] {
        assert!(matches!(
            http.exchange(
                &raw(api::Request::Ask {
                    tier: Tier::Low,
                    language: Language::En,
                    ask
                }),
                Some((&bearer).into())
            )
            .unwrap(),
            Response::Assistant {
                response: api::Response::Declined {
                    reason: Declined::NotOffered
                }
            }
        ));
    }

    // Only a person's live session: no bearer, a made-up token and the
    // official gateway's credential are refused.
    let offer = || raw(api::Request::Offer {});
    assert!(http.exchange(&offer(), None).is_err());
    assert!(
        http.exchange(&offer(), Some((&Token::generate().unwrap()).into()))
            .is_err()
    );
    assert!(http.exchange(&offer(), Some(bridge.into())).is_err());
    assert!(matches!(
        http.exchange(&offer(), Some((&bearer).into())).unwrap(),
        Response::Assistant {
            response: api::Response::Offer { .. }
        }
    ));
}
