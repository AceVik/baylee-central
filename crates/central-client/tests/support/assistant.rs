//! The assistant over real native HTTP (`docs/assistant.md`), before any
//! settings are saved: nothing is offered, no job starts, and only a signed-in
//! person's session is answered at all.
use super::{
    Http,
    password::{OLD, moved, sign_in},
};
use central_api::{
    Token,
    assistant::{
        self as api, Ask, DeckAsk, DeckSource, Declined, Language, Offer, SearchAsk, Surface, Tier,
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
