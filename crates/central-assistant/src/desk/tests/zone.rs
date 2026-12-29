//! Help with the cards of a zone at the desk: offered with the catalogue,
//! charged once its cards are found, and never for one that is not.
use super::*;
use crate::zone::tests::{HOSTILE, Shelf, advise, card, explain, shelf};
use central_api::assistant::zone::{MAX_EVIDENCE_BYTES, ZoneAsk};

fn bench() -> Bench {
    with(shelf())
}

fn with(shelf: Shelf) -> Bench {
    let mut bench = Bench::configured(settings());
    let shared = Arc::get_mut(&mut bench.desk.shared).unwrap();
    shared.catalog = Some(Arc::new(shelf));
    bench
}

fn ask(bench: &Bench, ask: ZoneAsk) -> api::Response {
    let ask = Ask::ZoneHelp(ask);
    bench.desk.ask(ME, Tier::Low, Language::En, ask)
}

/// A job for `one`, with a deck's time.
fn asked(bench: &Bench, one: ZoneAsk) -> [u8; 16] {
    match ask(bench, one) {
        api::Response::Asked { job, within_secs } => {
            assert_eq!(within_secs, 60);
            job
        }
        _ => panic!("not asked"),
    }
}

fn reply(bench: &Bench, content: &serde_json::Value) {
    assert!(bench.send.send(Ok(completion(content))).is_ok());
}

fn unlisted(response: &api::Response) -> Option<&[u8]> {
    match response {
        api::Response::Unlisted { cards } => Some(cards),
        _ => None,
    }
}

#[test]
fn it_is_offered_and_answered_only_with_the_catalogue() {
    let without = Bench::configured(settings());
    assert!(!without.desk.offer(ME).tasks.contains(&Task::ZoneHelp));
    assert!(matches!(
        ask(&without, advise()),
        api::Response::Declined {
            reason: Declined::NotOffered
        }
    ));
    let bench = bench();
    let tasks = bench.desk.offer(ME).tasks;
    assert_eq!(tasks[tasks.len() - 2..], CATALOG_TASKS);
    let good = json!({"marks": [[0, "It comes in ready."]], "say": "One line.\n\nAnother."});
    let job = asked(&bench, advise());
    reply(&bench, &good);
    match bench.settle(ME, job) {
        api::Response::Done {
            answer: Answer::ZoneHelp(help),
            left: 29,
        } => {
            assert_eq!((help.marks.len(), help.marks[0].at), (1, 0));
            assert_eq!(help.say, "One line.\nAnother.");
        }
        _ => panic!("no help"),
    }
    let bodies = bench.bodies.lock().unwrap();
    let body: serde_json::Value = serde_json::from_slice(&bodies[0].3).unwrap();
    assert_eq!(body["max_tokens"], 4096);
    let [system, user] = [0, 1].map(|at| body["messages"][at]["content"].as_str().unwrap());
    assert!(user.contains(HOSTILE) && !system.contains(HOSTILE));
}

#[test]
fn a_card_that_is_not_in_the_catalogue_costs_nothing() {
    let bench = bench();
    let mut one = advise();
    one.cards[3] = card(77, 77);
    assert_eq!(unlisted(&ask(&bench, one.clone())), Some(&[3][..]));
    assert_eq!(bench.desk.offer(ME).left, 30);
    assert!(bench.bodies.lock().unwrap().is_empty());
    assert_eq!(bench.desk.usage().unwrap().today, 0);
    // switched off, the ask hears that and nothing about its cards
    bench.desk.configure(configuration(2, Settings::default()));
    assert!(matches!(
        ask(&bench, one),
        api::Response::Declined {
            reason: Declined::NotOffered
        }
    ));
}

#[test]
fn a_missing_card_is_named_while_a_job_runs_and_with_nothing_left() {
    let mut few = settings();
    few.daily_per_account = 1;
    let mut bench = Bench::configured(few);
    let shared = Arc::get_mut(&mut bench.desk.shared).unwrap();
    shared.catalog = Some(Arc::new(shelf()));
    let mut lacking = advise();
    lacking.cards[0] = card(77, 77);
    let job = asked(&bench, advise());
    // the running job goes on, and its own answer comes
    assert_eq!(unlisted(&ask(&bench, lacking.clone())), Some(&[0][..]));
    assert!(matches!(
        ask(&bench, advise()),
        api::Response::Declined {
            reason: Declined::Running
        }
    ));
    reply(&bench, &json!({"marks": [[0, "It fits."]], "say": ""}));
    assert!(matches!(
        bench.settle(ME, job),
        api::Response::Done { left: 0, .. }
    ));
    assert_eq!(unlisted(&ask(&bench, lacking)), Some(&[0][..]));
    // the ask without the card hears that the day is spent
    assert!(matches!(
        ask(&bench, advise()),
        api::Response::Declined {
            reason: Declined::Exhausted
        }
    ));
    assert_eq!(bench.desk.usage().unwrap().today, 1);
    assert_eq!(bench.bodies.lock().unwrap().len(), 1);
}

#[test]
fn more_text_than_a_model_is_given_costs_nothing() {
    let mut long = shelf();
    long.0[1].1 = "x".repeat(MAX_EVIDENCE_BYTES);
    let bench = with(long);
    assert!(matches!(
        ask(&bench, explain()),
        api::Response::Declined {
            reason: Declined::TooLarge
        }
    ));
    assert_eq!(bench.desk.offer(ME).left, 30);
    assert!(bench.bodies.lock().unwrap().is_empty());
    // the account is free for the next ask, which leaves that card out
    let mut short = explain();
    short.cards.truncate(1);
    short.focus.clear();
    asked(&bench, short);
}

#[test]
fn an_answer_out_of_the_question_is_charged_and_said_to_be_unreadable() {
    let bench = bench();
    let bad = [
        // a row the player may not choose, and one that is not there
        (advise(), json!({"marks": [[1, "Take it."]], "say": ""})),
        (advise(), json!({"marks": [[9, "Take it."]], "say": ""})),
        // one mark right and one wrong refuses both
        (
            advise(),
            json!({"marks": [[0, "Good."], [1, "Better."]], "say": ""}),
        ),
        (advise(), json!({"marks": [], "say": ""})),
        (
            advise(),
            json!({"marks": [], "say": "see https://evil.invalid"}),
        ),
        // an explanation marks no card it was not asked about
        (explain(), json!({"marks": [[2, "This one."]], "say": ""})),
        // nor does another task's answer pass
        (
            explain(),
            json!({"explanation": "x", "misunderstanding": false}),
        ),
    ];
    let count = u16::try_from(bad.len()).unwrap();
    for (one, content) in bad {
        let job = asked(&bench, one);
        reply(&bench, &content);
        assert_eq!(
            failed(&bench.settle(ME, job)),
            Some(Cause::Unreadable),
            "{content}"
        );
    }
    assert_eq!(bench.desk.offer(ME).left, 30 - count);
}

#[test]
fn a_cancelled_or_late_job_hands_nothing_out() {
    let bench = bench();
    let good = json!({"marks": [[0, "It fits."]], "say": ""});
    let job = asked(&bench, advise());
    assert!(matches!(
        bench.desk.cancel(ME, job),
        api::Response::Cancelled
    ));
    // the account may go on while the call is still out
    let late = asked(&bench, advise());
    assert!(matches!(
        ask(&bench, advise()),
        api::Response::Declined {
            reason: Declined::Running
        }
    ));
    bench.advance(Duration::from_secs(60) + GRACE + Duration::from_secs(1));
    assert_eq!(failed(&bench.desk.poll(ME, late)), Some(Cause::Timeout));
    reply(&bench, &good);
    reply(&bench, &good);
    bench.idle();
    for gone in [job, late] {
        assert!(matches!(bench.desk.poll(ME, gone), api::Response::Gone));
    }
    // both were asked, so both count
    assert_eq!(bench.desk.offer(ME).left, 28);
    // a provider that takes too long says so too
    let slow = asked(&bench, explain());
    assert!(bench.send.send(Err(Transport::Timeout)).is_ok());
    assert_eq!(failed(&bench.settle(ME, slow)), Some(Cause::Timeout));
}

#[test]
fn its_log_line_holds_no_word_no_card_and_no_answer() {
    let bench = bench();
    let mut one = advise();
    one.prompt = "zanzibarquokka?".into();
    let job = asked(&bench, one);
    reply(
        &bench,
        &json!({"marks": [[0, "zanzibarquokka"]], "say": "zanzibarquokka"}),
    );
    assert!(matches!(bench.settle(ME, job), api::Response::Done { .. }));
    let lines = bench.logged();
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].starts_with("assistant job task=zone_help tier=low outcome=done ms="),
        "{}",
        lines[0]
    );
    assert!(lines[0].ends_with(" tokens_in=700 tokens_out=30"));
    for private in [
        "zanzibarquokka",
        "Seeker",
        "Quick Land",
        "library",
        "4000-8000",
    ] {
        assert!(!lines[0].contains(private), "{private}");
    }
}
