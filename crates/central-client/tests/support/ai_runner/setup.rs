//! An AI's setup from the website to its runner and back
//! (`docs/play/ai-setup.md` §11), at the largest sizes the wire takes: an
//! administrator adds a deck, the runner reads and checks it, and only then
//! may it offer the deck.
use super::{AdminAnswer, AdminRequest, AiRequest, AiResponse, Desk, Http, Response};
use central_api::{
    Error,
    admin::ai::{AiAdmin, AiAdminAnswer, DeckSource, NewDeck},
    assistant::{MAX_CARD_NAME_CHARS, MAX_DECK_ROWS, Section},
    ranked::{
        Format,
        ai::{
            list::DeckCard,
            setup::{
                DeckCheck, DeckOffer, MAX_TEMPLATES_A_REPORT, Setup, Template, TemplateSource,
                Verdict,
            },
        },
    },
    terms::TermsSubject,
};
use central_client::Session;

/// The longest list: every row full, each name another card.
fn cards() -> Vec<DeckCard> {
    (0..MAX_DECK_ROWS)
        .map(|n| DeckCard {
            count: 2,
            name: format!("{n:0>MAX_CARD_NAME_CHARS$}"),
            section: Section::Main,
        })
        .collect()
}

fn read(http: &Http, runner: &Session) -> Setup {
    let AiResponse::Setup { setup } = runner.ai(http, AiRequest::Setup).unwrap() else {
        panic!("the setup");
    };
    setup
}

pub(super) fn run(http: &Http, desk: &Desk<'_>, runner: &Session) {
    let status = runner.terms_status(http).unwrap();
    if let Some(current) = status.current.filter(|_| !status.accepted) {
        runner
            .accept_terms(http, TermsSubject::Central, &current)
            .unwrap();
    }
    let account = runner.identity().account;
    let empty = read(http, runner);
    assert!(!empty.decks_here && empty.decks.is_empty());
    desk.done(AdminRequest::Ai {
        request: AiAdmin::AddDeck {
            account,
            deck: NewDeck {
                format: Format::Standard,
                name: Some("Inseln".into()),
                source: DeckSource::List { cards: cards() },
            },
        },
    });
    let setup = read(http, runner);
    let [added] = setup.decks.as_slice() else {
        panic!("one deck");
    };
    assert!(setup.decks_here && setup.guidance.is_none());
    let asked = AiRequest::Deck {
        deck: added.id,
        version: added.version,
    };
    let AiResponse::Deck { list: Some(list) } = runner.ai(http, asked).unwrap() else {
        panic!("its cards");
    };
    assert_eq!(list.cards, cards());

    let offer = || AiRequest::OfferDecks {
        offers: vec![DeckOffer {
            format: Format::Standard,
            decks: vec![[7; 32]],
        }],
    };
    assert_eq!(runner.ai(http, offer()).err(), Some(Error::Conflict));
    let checked = AiRequest::Checked {
        checks: vec![DeckCheck {
            deck: added.id,
            version: added.version,
            verdict: Verdict::Passed {
                commitment: [7; 32],
            },
        }],
    };
    assert_eq!(runner.ai(http, checked), Ok(AiResponse::Noted));
    assert!(matches!(
        runner.ai(http, offer()),
        Ok(AiResponse::Offered { until: Some(_) })
    ));

    let templates = (0..MAX_TEMPLATES_A_REPORT)
        .map(|n| Template {
            source: TemplateSource::House,
            key: format!("deck-{n}"),
            format: Format::Standard,
            name: format!("Deck {n}"),
            cards: cards(),
        })
        .collect();
    assert_eq!(
        runner.ai(http, AiRequest::Templates { templates }),
        Ok(AiResponse::Noted)
    );
    let Ok(Response::Admin {
        answer:
            AdminAnswer::Ai {
                reply: AiAdminAnswer::Choices { templates, .. },
            },
    }) = desk.ask(AdminRequest::Ai {
        request: AiAdmin::Choices,
    })
    else {
        panic!("the choices");
    };
    assert_eq!(templates.len(), MAX_TEMPLATES_A_REPORT);

    // Without it the AI plays its runner's decks again.
    desk.done(AdminRequest::Ai {
        request: AiAdmin::RemoveDeck { deck: added.id },
    });
    assert!(!read(http, runner).decks_here);
}
