//! Which listener takes the operations of events, ladders, tasks and the Tower, whether
//! they act on a cookie, and which of them wait for the terms.

use super::*;
use central_api::{
    advent, challenges,
    ranked::{self, replica},
    tower,
};

const ID: [u8; 16] = [1; 16];

const FENCE: replica::Fence = replica::Fence {
    match_id: ID,
    generation: 1,
};

fn ranked(request: ranked::Request) -> Request {
    Request::Ranked { request }
}

fn seat(request: replica::SeatRequest) -> Request {
    ranked(ranked::Request::Replicate { request })
}

fn task(request: challenges::Request) -> Request {
    Request::Challenges { request }
}

fn climb(request: tower::Request) -> Request {
    task(challenges::Request::Tower { request })
}

fn approval() -> replica::HostApproval {
    replica::HostApproval {
        epoch: 0,
        host_id: ID,
        origin: "https://play.example".into(),
        terms: None,
    }
}

/// Ladder reads that name no account of the caller's.
fn public_ladder() -> Vec<Request> {
    vec![
        ranked(ranked::Request::Board {
            season: None,
            format: ranked::Format::Standard,
            track: ranked::Track::Player,
            league: ranked::League::Gold,
            division: None,
            after: None,
            players: ranked::ai::BoardPlayers::Everyone,
        }),
        ranked(ranked::Request::Profile {
            target: ranked::ProfileTarget::Account(ID),
            season: None,
        }),
        ranked(ranked::Request::Seasons { before: None }),
        ranked(ranked::Request::BoardPictures { accounts: vec![ID] }),
    ]
}

/// Ladder operations of one player, which the game client alone makes.
fn own_ladder() -> Vec<Request> {
    vec![
        ranked(ranked::Request::OwnProfile { season: None }),
        ranked(ranked::Request::PreviewDeck {
            format: ranked::Format::Standard,
            pool: vec![],
        }),
        ranked(ranked::Request::Cancel { key: ID }),
        ranked(ranked::Request::Status),
        ranked(ranked::Request::Barred),
        seat(replica::SeatRequest::Status { match_id: ID }),
        seat(replica::SeatRequest::Hosts { match_id: ID }),
        seat(replica::SeatRequest::Participants { match_id: ID }),
        seat(replica::SeatRequest::TableDecks {
            placement_credit: true,
            match_id: ID,
            title: None,
        }),
        seat(replica::SeatRequest::RelayRoute { fence: FENCE }),
        seat(replica::SeatRequest::Presence {
            fence: FENCE,
            connected: true,
        }),
        seat(replica::SeatRequest::Relay {
            fence: FENCE,
            call: replica::relay::Call::Admit {},
        }),
        // Saying no to an operator never waits for a document.
        seat(replica::SeatRequest::DeclineHost {
            fence: FENCE,
            host: approval(),
        }),
    ]
}

/// The account's own ranked rows, for its download: every dataset and a
/// continuation of each.
fn own_export() -> Vec<Request> {
    ranked::export::Table::ALL
        .into_iter()
        .flat_map(|table| {
            let key = match table {
                ranked::export::Table::Decks => ranked::export::Key::Deck([1; 32]),
                ranked::export::Table::Cosmetics => ranked::export::Key::Step {
                    league: 1,
                    division: 3,
                },
                _ => ranked::export::Key::Id(ID),
            };
            [None, Some(key)].map(|after| ranked(ranked::Request::Export { table, after }))
        })
        .collect()
}

/// Ladder operations that begin or continue playing.
fn playing_ladder() -> Vec<Request> {
    vec![
        ranked(ranked::Request::Join {
            key: ID,
            format: ranked::Format::Standard,
            deck: [1; 32],
        }),
        seat(replica::SeatRequest::Join {
            key: ID,
            format: ranked::Format::Standard,
            deck: [1; 32],
            ai: ranked::ai::AiOpponents::Local,
        }),
        seat(replica::SeatRequest::ApproveHosts {
            fence: FENCE,
            hosts: vec![approval()],
        }),
        seat(replica::SeatRequest::Submit {
            fence: FENCE,
            expected: replica::Head {
                position: 0,
                chain: [0; 32],
            },
            command_id: ID,
            body: replica::CommandBytes::new(vec![1]).unwrap(),
        }),
        // Shows the opponent a text of this player's; reading alone
        // (`own_ladder`) stays open.
        seat(replica::SeatRequest::TableDecks {
            placement_credit: true,
            match_id: ID,
            title: Some("Moon".into()),
        }),
    ]
}

/// Operations under a credential that is no account's: a host's or the Tower's.
fn services() -> Vec<Request> {
    vec![
        Request::RankedHost {
            request: ranked::HostRequest::Ready { capacity: 1 },
        },
        Request::RankedWatch(ranked::WatchRequest {
            match_id: ID,
            game: ID,
            player: ranked::SeatProof::from_bytes(ID),
            viewer: None,
        }),
        Request::ChallengeHost {
            request: challenges::HostRequest::Status { attempt: ID },
        },
        Request::ChallengeHost {
            request: challenges::HostRequest::Inventory { from: 0, until: 1 },
        },
        Request::AdventHost {
            request: advent::table::HostRequest::Closed { game: ID },
        },
        Request::TowerIdentity {},
    ]
}

/// What the game client alone asks for, of events and for credentials.
fn client_only() -> Vec<Request> {
    let year = 2026;
    let mut all = vec![
        Request::TowerToken {},
        Request::RankedToken {
            gateway: "https://play.example".into(),
            fence: FENCE,
        },
    ];
    all.extend(
        [
            advent::Request::CurrentCalendar {},
            advent::Request::Calendar { year },
            advent::Request::Puzzle { year, door: 1 },
            advent::Request::Claim { year, door: 1 },
            advent::Request::Inventory { after: None },
            advent::Request::Collection { after: None },
        ]
        .map(|request| Request::Advent { request }),
    );
    all
}

/// Task operations that only read, end or hide something.
fn task_reads() -> Vec<Request> {
    vec![
        task(challenges::Request::Catalogue { before: None }),
        task(challenges::Request::Detail {
            challenge: ID,
            board: challenges::Board::FirstWin,
            offset: 0,
        }),
        task(challenges::Request::Progress),
        task(challenges::Request::Personal { challenge: ID }),
        task(challenges::Request::Export {
            table: challenges::ExportTable::Attempts,
            after: None,
        }),
        task(challenges::Request::Attempt { attempt: ID }),
        task(challenges::Request::Abandon { attempt: ID }),
        task(challenges::Request::Visibility {
            challenge: ID,
            listed: false,
        }),
        climb(tower::Request::Read {
            season: None,
            board: tower::Board::Ascent,
            offset: 0,
        }),
        climb(tower::Request::Run { run: ID }),
        climb(tower::Request::Locate { game: ID }),
        climb(tower::Request::Abandon {
            run: ID,
            revision: 1,
        }),
        climb(tower::Request::Visibility {
            season: ID,
            listed: false,
        }),
        climb(tower::Request::Export {
            table: tower::ExportTable::Runs,
            after: None,
        }),
        Request::TowerProgress {},
        Request::TowerAwardExport { after: None },
    ]
}

/// Task operations that begin, continue or publish something.
fn task_uses() -> Vec<Request> {
    vec![
        task(challenges::Request::Begin {
            challenge: ID,
            request_id: ID,
            listed: false,
        }),
        task(challenges::Request::Hint {
            challenge: ID,
            level: 1,
        }),
        task(challenges::Request::Visibility {
            challenge: ID,
            listed: true,
        }),
        climb(tower::Request::Begin {
            season: ID,
            request_id: ID,
            listed: false,
        }),
        climb(tower::Request::Start {
            run: ID,
            revision: 1,
            request_id: ID,
        }),
        climb(tower::Request::Choose {
            run: ID,
            revision: 1,
            track: tower::Track::Assault,
            request_id: ID,
        }),
        climb(tower::Request::Visibility {
            season: ID,
            listed: true,
        }),
    ]
}

fn name(request: &Request) -> String {
    String::from_utf8(central_api::encode(request).unwrap()).unwrap()
}

#[test]
fn the_website_reads_the_public_ladder_and_takes_no_seat() {
    for request in public_ladder() {
        assert!(browser_operation(&request), "{}", name(&request));
        // Nothing of the visitor's account goes into a public answer.
        assert!(!uses_session(&request), "{}", name(&request));
        assert!(!browser_only(&request), "{}", name(&request));
        assert!(!terms::needs_acceptance(&request), "{}", name(&request));
    }
    for request in own_ladder().into_iter().chain(playing_ladder()) {
        assert!(!browser_operation(&request), "{}", name(&request));
        assert!(!browser_only(&request), "{}", name(&request));
    }
}

#[test]
fn the_ranked_export_is_the_signed_in_account_s_on_both_listeners_without_the_terms() {
    for request in own_export() {
        assert!(browser_operation(&request), "{}", name(&request));
        // The account comes from the session, never from the request.
        assert!(uses_session(&request), "{}", name(&request));
        assert!(!browser_only(&request), "{}", name(&request));
        assert!(!terms::needs_acceptance(&request), "{}", name(&request));
        let Request::Ranked { request } = &request else {
            unreachable!()
        };
        assert!(!request.is_public());
    }
}

#[test]
fn a_service_credential_s_operation_never_comes_from_a_cookie() {
    for request in services() {
        assert!(credential_operation(&request));
        assert!(!page_operation(&request));
    }
    for request in services().into_iter().chain(client_only()) {
        assert!(!browser_operation(&request), "{}", name(&request));
        assert!(!uses_session(&request), "{}", name(&request));
        // The native listener takes them; their credential decides there.
        assert!(!browser_only(&request), "{}", name(&request));
    }
}

#[test]
fn tasks_belong_to_the_signed_in_account_on_both_listeners() {
    for request in task_reads().into_iter().chain(task_uses()) {
        assert!(browser_operation(&request), "{}", name(&request));
        assert!(uses_session(&request), "{}", name(&request));
        assert!(!browser_only(&request), "{}", name(&request));
    }
}

#[test]
fn playing_waits_for_the_terms_and_seeing_or_leaving_does_not() {
    let waits = playing_ladder()
        .into_iter()
        .chain(task_uses())
        .chain(client_only());
    for request in waits {
        assert!(terms::needs_acceptance(&request), "{}", name(&request));
    }
    let open = own_ladder()
        .into_iter()
        .chain(task_reads())
        .chain(services());
    for request in open {
        assert!(!terms::needs_acceptance(&request), "{}", name(&request));
    }
}

/// What [`IdentityService::with_table_decks`] switches is the seat operation
/// that shows a deck, asked with a title or without, and nothing beside it.
#[test]
fn the_switch_for_the_decks_at_a_table_names_that_operation_alone() {
    let decks = |title: Option<&str>| {
        seat(replica::SeatRequest::TableDecks {
            placement_credit: true,
            match_id: ID,
            title: title.map(Into::into),
        })
    };
    assert!(super::ranked::table_decks(&decks(None)));
    assert!(super::ranked::table_decks(&decks(Some("Moon"))));
    let others = public_ladder()
        .into_iter()
        .chain(own_ladder())
        .chain(own_export())
        .chain(playing_ladder())
        .chain(services())
        .chain(client_only())
        .filter(|request| !name(request).contains("table_decks"));
    for request in others {
        assert!(!super::ranked::table_decks(&request), "{}", name(&request));
    }
}

/// What a language model's runner says beside its match: how the ways to its
/// model stand, the names it proposed and who finishes a match for it.
#[test]
fn an_ai_session_speaks_of_its_model() {
    use ranked::ai::Request as Ask;
    for request in [
        Ask::Paths { paths: vec![] },
        Ask::Names { names: vec![] },
        Ask::HouseTook {
            match_id: ID,
            profile: "house:expert".into(),
        },
    ] {
        let request = ranked(ranked::Request::Ai { request });
        assert_eq!(ai_gate::ForAi::of(&request), ai_gate::ForAi::Allowed);
    }
}

/// A runner session's ranked requests (`ai_gate.rs`, `docs/play/ai-players.md`
/// §2): the reads, its own AI requests and what a seat needs to play its
/// match. A person's search, a deck preview, the ranked export, a
/// replicated seat's move, tasks, Tower and events are refused; a host's
/// and Tower's credentials act on no session.
#[test]
fn an_ai_session_plays_its_seats_and_nothing_else() {
    use ai_gate::ForAi;
    let runner = public_ladder().into_iter().chain([
        ranked(ranked::Request::OwnProfile { season: None }),
        ranked(ranked::Request::Status),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::Work,
        }),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::Offer { offers: vec![] },
        }),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::OfferDecks { offers: vec![] },
        }),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::Setup,
        }),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::ChangeDeck {
                deck: ID,
                base: 1,
                cards: vec![],
                note: "n".into(),
                banned: vec![],
            },
        }),
        ranked(ranked::Request::Ai {
            request: ranked::ai::Request::Carousel {
                format: ranked::Format::Standard,
            },
        }),
        seat(replica::SeatRequest::Status { match_id: ID }),
        seat(replica::SeatRequest::Hosts { match_id: ID }),
        seat(replica::SeatRequest::Participants { match_id: ID }),
        seat(replica::SeatRequest::TableDecks {
            placement_credit: true,
            match_id: ID,
            title: Some("Moon".into()),
        }),
        seat(replica::SeatRequest::RelayRoute { fence: FENCE }),
        seat(replica::SeatRequest::Relay {
            fence: FENCE,
            call: replica::relay::Call::Admit {},
        }),
        seat(replica::SeatRequest::Presence {
            fence: FENCE,
            connected: true,
        }),
        seat(replica::SeatRequest::ApproveHosts {
            fence: FENCE,
            hosts: vec![approval()],
        }),
        seat(replica::SeatRequest::DeclineHost {
            fence: FENCE,
            host: approval(),
        }),
        Request::RankedToken {
            gateway: "https://play.example".into(),
            fence: FENCE,
        },
    ]);
    for request in runner {
        assert_eq!(ForAi::of(&request), ForAi::Allowed, "{}", name(&request));
    }
    let refused = own_export()
        .into_iter()
        .chain(task_reads())
        .chain(task_uses())
        .chain(
            client_only()
                .into_iter()
                .filter(|request| !matches!(request, Request::RankedToken { .. })),
        )
        .chain(playing_ladder().into_iter().filter(|request| {
            !matches!(
                request,
                Request::Ranked {
                    request: ranked::Request::Replicate {
                        request: replica::SeatRequest::ApproveHosts { .. }
                            | replica::SeatRequest::TableDecks { .. }
                    }
                }
            )
        }))
        .chain([
            ranked(ranked::Request::PreviewDeck {
                format: ranked::Format::Standard,
                pool: vec![],
            }),
            ranked(ranked::Request::Cancel { key: ID }),
        ]);
    for request in refused {
        assert_eq!(ForAi::of(&request), ForAi::Refused, "{}", name(&request));
    }
    for request in services() {
        assert_eq!(ForAi::of(&request), ForAi::NoSession, "{}", name(&request));
    }
}

/// What makes a match or stands for one waits for the terms, as a person's
/// Join does; the work and the setup are read without them.
#[test]
fn an_ai_s_offers_wait_for_the_terms() {
    let ai = |request| ranked(ranked::Request::Ai { request });
    for request in [
        ranked::ai::Request::OfferDecks { offers: vec![] },
        ranked::ai::Request::Offer { offers: vec![] },
        ranked::ai::Request::Carousel {
            format: ranked::Format::Commander,
        },
    ] {
        assert!(terms::needs_acceptance(&ai(request.clone())), "{request:?}");
    }
    for request in [ranked::ai::Request::Work, ranked::ai::Request::Setup] {
        assert!(!terms::needs_acceptance(&ai(request)));
    }
}

/// The assistant's operations (`docs/website/assistant.md`).
fn assistant() -> Vec<Request> {
    use central_api::assistant as desk;
    [
        desk::Request::Offer {},
        desk::Request::Ask {
            tier: desk::Tier::Low,
            language: desk::Language::De,
            ask: desk::Ask::Search(desk::SearchAsk {
                prompt: "red fliers".into(),
                surface: desk::Surface::Pool,
                current: String::new(),
            }),
        },
        desk::Request::Poll { job: ID },
        desk::Request::Cancel { job: ID },
    ]
    .into_iter()
    .map(|request| Request::Assistant { request })
    .collect()
}

#[test]
fn the_assistant_is_a_person_s_game_client_s_after_the_terms() {
    use ai_gate::ForAi;
    for request in assistant() {
        // Never the website's, and never with a cookie.
        assert!(!browser_operation(&request), "{}", name(&request));
        assert!(!uses_session(&request), "{}", name(&request));
        assert!(!browser_only(&request), "{}", name(&request));
        // A session's, not a gateway's or Tower's credential's.
        assert!(!credential_operation(&request), "{}", name(&request));
        // What a player types goes to a third party only under the terms.
        assert!(terms::needs_acceptance(&request), "{}", name(&request));
        // An AI account's runner has no use for it.
        assert_eq!(ForAi::of(&request), ForAi::Refused, "{}", name(&request));
    }
}

/// An account's own picture is read and removed on both listeners, by a
/// person alone; the reports it filed are in the website's download.
#[test]
fn one_s_own_picture_is_a_person_s_on_both_listeners() {
    use central_api::picture::PictureRequest;
    let picture = |request| Request::Picture { request };
    for request in [
        picture(PictureRequest::Mine),
        picture(PictureRequest::Remove),
        picture(PictureRequest::Reports),
    ] {
        assert!(browser_operation(&request) && uses_session(&request));
        assert_eq!(ai_gate::ForAi::of(&request), ai_gate::ForAi::Refused);
        assert_eq!(
            browser_only(&request),
            matches!(
                request,
                Request::Picture {
                    request: PictureRequest::Reports
                }
            )
        );
    }
}
