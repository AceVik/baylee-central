use super::*;
use crate::assistant::{Answer, Ask, LogFinish, Task};
use serde_json::json;

fn card(number: usize) -> LogCard {
    LogCard {
        oracle_id: format!("00000000-0000-4000-8000-{number:012x}"),
        printing_id: format!("00000000-0000-4000-9000-{number:012x}"),
        finish: LogFinish::Nonfoil,
    }
}

fn cards(count: usize) -> Vec<LogCard> {
    (0..count).map(card).collect()
}

fn seat(me: bool) -> Seat {
    Seat {
        me,
        life: 20,
        permanents: Vec::new(),
        graveyard: 0,
        exile: 0,
        library: 60,
        hand: 7,
    }
}

/// A search asked by card 0, with card 1 in focus.
fn explain() -> ZoneAsk {
    ZoneAsk {
        want: Want::Explain,
        prompt: "What does this do?".into(),
        question: Question::Search,
        min: 0,
        max: 1,
        sum: None,
        cards: cards(2),
        source: Some(0),
        focus: vec![1],
        unlisted: 0,
    }
}

/// The same with three rows, the second of which may not be chosen.
fn advise() -> ZoneAsk {
    let row = |card, legal| Offered {
        card,
        copies: 1,
        legal,
    };
    ZoneAsk {
        want: Want::Advise(Board {
            offered: vec![row(1, true), row(2, false), row(3, true)],
            hand: vec![4, 4],
            seats: vec![seat(true), seat(false)],
            turn: 6,
            phase: Phase::FirstMain,
            my_turn: true,
        }),
        cards: cards(5),
        ..explain()
    }
}

fn board(ask: &mut ZoneAsk) -> &mut Board {
    match &mut ask.want {
        Want::Advise(board) => board,
        Want::Explain => panic!("no board"),
    }
}

/// `advise` with `change` made to its board.
fn with(change: impl FnOnce(&mut Board)) -> Result<(), Fault> {
    let mut ask = advise();
    change(board(&mut ask));
    ask.check()
}

fn mark(at: u8, why: &str) -> Mark {
    Mark {
        at,
        why: why.into(),
    }
}

fn answer(marks: &[u8], say: &str) -> ZoneAnswer {
    ZoneAnswer {
        marks: marks.iter().map(|at| mark(*at, "It fits.")).collect(),
        say: say.into(),
    }
}

/// What the documentation shows a client's author, held to the types.
const EXAMPLE_ASK: &str = r#"{"kind":"zone_help","want":{"advise":{"offered":[[1,2,true],[2,1,false]],"hand":[3],"seats":[{"me":true,"life":17,"permanents":[[3,true],[3,false]],"graveyard":4,"exile":0,"library":48,"hand":1},{"me":false,"life":20,"permanents":[],"graveyard":2,"exile":1,"library":50,"hand":5}],"turn":7,"phase":"first_main","my_turn":true}},"prompt":"Was würdest du nehmen und warum?","question":"search","min":0,"max":1,"cards":[{"oracle_id":"00000000-0000-4000-8000-000000000000","printing_id":"00000000-0000-4000-9000-000000000000","finish":"nonfoil"},{"oracle_id":"00000000-0000-4000-8000-000000000001","printing_id":"00000000-0000-4000-9000-000000000001","finish":"nonfoil"},{"oracle_id":"00000000-0000-4000-8000-000000000002","printing_id":"00000000-0000-4000-9000-000000000002","finish":"nonfoil"},{"oracle_id":"00000000-0000-4000-8000-000000000003","printing_id":"00000000-0000-4000-9000-000000000003","finish":"nonfoil"}],"source":0,"unlisted":1}"#;
const EXAMPLE_ANSWER: &str = r#"{"kind":"zone_help","marks":[[0,"Sie kommt ungetappt und gibt dir die zweite Farbe."]],"say":"Dir fehlt Mana.\nMit ihr wirkst du deine Hand im nächsten Zug."}"#;

#[test]
fn the_wire_is_the_documented_one_and_closed() {
    let ask: Ask = serde_json::from_str(EXAMPLE_ASK).unwrap();
    assert_eq!(ask.task(), Task::ZoneHelp);
    assert_eq!(ask.check(), Ok(()));
    assert_eq!(serde_json::to_string(&ask).unwrap(), EXAMPLE_ASK);
    let answer: Answer = serde_json::from_str(EXAMPLE_ANSWER).unwrap();
    assert_eq!(answer.check(&ask), Ok(()));
    assert_eq!(serde_json::to_string(&answer).unwrap(), EXAMPLE_ANSWER);
    // explaining sends no more than the question, its source and the focus
    let ask = Ask::ZoneHelp(explain());
    let wire = serde_json::to_value(&ask).unwrap();
    assert_eq!(wire["want"], json!("explain"));
    for absent in ["offered", "hand", "seats", "turn", "phase", "my_turn"] {
        assert!(wire.get(absent).is_none(), "{absent}");
    }
    assert!(serde_json::from_value::<Ask>(wire.clone()).unwrap() == ask);
    // and has no place for a board, as a value or beside it
    let given = serde_json::to_value(Ask::ZoneHelp(advise())).unwrap();
    let mut smuggled = wire.clone();
    smuggled["want"] = json!({"explain": given["want"]["advise"]});
    assert!(serde_json::from_value::<Ask>(smuggled).is_err());
    let mut bare = wire.clone();
    bare["want"] = json!("advise");
    assert!(serde_json::from_value::<Ask>(bare).is_err());
    for field in [
        "offered", "hand", "seats", "chat", "log", "name", "game_id", "handle", "library", "deck",
    ] {
        let mut more = wire.clone();
        more[field] = json!([]);
        assert!(serde_json::from_value::<Ask>(more).is_err(), "{field}");
        let mut more = given.clone();
        more["want"]["advise"][field] = json!("x");
        assert!(serde_json::from_value::<Ask>(more).is_err(), "{field}");
        let mut more = given.clone();
        more["want"]["advise"]["seats"][0][field] = json!("x");
        assert!(serde_json::from_value::<Ask>(more).is_err(), "{field}");
        let mut more = given.clone();
        more["cards"][0][field] = json!("x");
        assert!(serde_json::from_value::<Ask>(more).is_err(), "{field}");
    }
}

#[test]
fn a_word_a_row_or_a_mark_of_another_shape_is_none() {
    let given = serde_json::to_value(Ask::ZoneHelp(advise())).unwrap();
    let changed = |path: &str, value: serde_json::Value| {
        let mut one = given.clone();
        *one.pointer_mut(path).unwrap() = value;
        serde_json::from_value::<Ask>(one).is_ok()
    };
    assert!(changed("/question", json!("sacrifice")));
    assert!(!changed("/question", json!("steal")));
    assert!(!changed("/question", json!({"search": 1})));
    assert!(changed("/want/advise/phase", json!("ending")));
    assert!(!changed("/want/advise/phase", json!("upkeep")));
    assert!(!changed("/cards/0/finish", json!("gilded")));
    assert!(changed("/want/advise/offered/0", json!([1, 2, false])));
    for row in [
        json!([1, 2]),
        json!([1, 2, true, 4]),
        json!([1, 2, 1]),
        json!([-1, 2, true]),
        json!([256, 2, true]),
        json!({"card": 1, "copies": 2, "legal": true}),
    ] {
        assert!(!changed("/want/advise/offered/0", row.clone()), "{row}");
    }
    let read = |text: &str| serde_json::from_str::<ZoneAnswer>(text).is_ok();
    assert!(read(r#"{"marks":[[0,"Why."]],"say":""}"#));
    assert!(read(r#"{"say":"Only words."}"#));
    assert!(read(r#"{"marks":[[0,"Why."]]}"#));
    for bad in [
        r#"{"marks":[[0,"Why.","more"]],"say":""}"#,
        r#"{"marks":[["0","Why."]],"say":""}"#,
        r#"{"marks":[[0]],"say":""}"#,
        r#"{"marks":[{"at":0,"why":"Why."}],"say":""}"#,
        r#"{"marks":[],"say":null}"#,
        r#"{"marks":[],"say":"x","choose":[1]}"#,
        r#"{"marks":[],"marks":[],"say":"x"}"#,
    ] {
        assert!(!read(bad), "{bad}");
    }
}

#[test]
fn the_words_and_the_question_keep_their_bounds() {
    let mut ask = explain();
    for (words, right) in [
        ("🔥".repeat(MAX_PROMPT_CHARS), true),
        ("🔥".repeat(MAX_PROMPT_CHARS + 1), false),
        ("?".into(), true),
        (String::new(), false),
        ("  ".into(), false),
        ("two\nlines".into(), false),
        ("two\u{2028}lines".into(), false),
        ("a\u{0}b".into(), false),
    ] {
        ask.prompt = words;
        assert_eq!(ask.check().is_ok(), right);
    }
    for (min, max, right) in [
        (0, 0, true),
        (MAX_CHOSEN, MAX_CHOSEN, true),
        (0, MAX_CHOSEN + 1, false),
        (2, 1, false),
    ] {
        let ask = ZoneAsk {
            min,
            max,
            ..explain()
        };
        assert_eq!(ask.check().is_ok(), right, "{min} to {max}");
    }
    for (unlisted, right) in [(MAX_UNLISTED, true), (MAX_UNLISTED + 1, false)] {
        let ask = ZoneAsk {
            unlisted,
            ..explain()
        };
        assert_eq!(ask.check().is_ok(), right, "{unlisted}");
    }
    for sum in [Sum::ManaValue, Sum::Power, Sum::Count] {
        for (least, right) in [(0, true), (MAX_SUM, true), (MAX_SUM + 1, false)] {
            let ask = ZoneAsk {
                sum: Some(sum(least)),
                ..explain()
            };
            assert_eq!(ask.check().is_ok(), right, "{least}");
        }
    }
    assert_eq!(
        serde_json::to_value(Sum::ManaValue(8)).unwrap(),
        json!({"mana_value": 8})
    );
    // a question without a card is one too
    let bare = ZoneAsk {
        cards: Vec::new(),
        source: None,
        focus: Vec::new(),
        ..explain()
    };
    assert_eq!(bare.check(), Ok(()));
}

#[test]
fn a_card_is_an_entry_once_and_somebody_names_it() {
    let mut twice = explain();
    twice.cards[1] = twice.cards[0].clone();
    assert_eq!(twice.check(), Err(Fault::List("cards")));
    // another finish is another entry
    twice.cards[1].finish = LogFinish::Foil;
    assert_eq!(twice.check(), Ok(()));
    for id in [
        "",
        "Lightning Bolt",
        "https://example.invalid",
        "00000000-0000-0000-0000-000000000000",
        "00000000-0000-4000-8000-00000000000F",
    ] {
        for oracle in [true, false] {
            let mut ask = explain();
            let field = if oracle {
                &mut ask.cards[1].oracle_id
            } else {
                &mut ask.cards[1].printing_id
            };
            *field = id.into();
            assert_eq!(ask.check(), Err(Fault::Printing), "{id}");
        }
    }
    // a card nobody speaks of is not sent, and nobody speaks of one that is not
    let mut idle = explain();
    idle.cards.push(card(2));
    assert_eq!(idle.check(), Err(Fault::List("cards")));
    let mut idle = advise();
    idle.cards.push(card(5));
    assert_eq!(idle.check(), Err(Fault::List("cards")));
    for past in [2, u8::MAX] {
        let mut ask = explain();
        ask.source = Some(past);
        assert_eq!(ask.check(), Err(Fault::Range("card")));
        let mut ask = explain();
        ask.focus.push(past);
        assert_eq!(ask.check(), Err(Fault::Range("card")));
    }
    assert_eq!(with(|board| board.offered[0].card = 5), {
        Err(Fault::Range("card"))
    });
    assert_eq!(with(|board| board.hand[0] = 5), Err(Fault::Range("card")));
    assert_eq!(
        with(|board| board.seats[1].permanents.push(Permanent {
            card: 5,
            tapped: false
        })),
        Err(Fault::Range("card"))
    );
}

#[test]
fn the_lists_keep_their_bounds() {
    // the focus, each card once
    let focused = |count: usize| ZoneAsk {
        cards: cards(count),
        source: None,
        focus: (0..count).map(|at| u8::try_from(at).unwrap()).collect(),
        ..explain()
    };
    assert_eq!(focused(MAX_FOCUS).check(), Ok(()));
    assert_eq!(focused(MAX_FOCUS + 1).check(), Err(Fault::List("focus")));
    let mut twice = explain();
    twice.focus = vec![1, 1];
    assert_eq!(twice.check(), Err(Fault::List("focus")));
    // so an explanation reaches no further than nine cards
    let mut nine = focused(MAX_FOCUS);
    nine.source = Some(8);
    nine.cards = cards(9);
    assert_eq!(nine.check(), Ok(()));

    // the cards, all of them on the board
    let full = |count: usize| {
        let mut ask = advise();
        ask.cards = cards(count);
        ask.source = None;
        ask.focus = Vec::new();
        let all: Vec<u8> = (0..count)
            .map(|at| u8::try_from(at % MAX_CARDS).unwrap())
            .collect();
        let board = board(&mut ask);
        board.hand = Vec::new();
        board.offered = Vec::new();
        let permanent = |card: &u8| Permanent {
            card: *card,
            tapped: true,
        };
        board.seats = all
            .chunks(MAX_PERMANENTS)
            .map(|some| Seat {
                permanents: some.iter().map(permanent).collect(),
                ..seat(false)
            })
            .collect();
        board.seats[0].me = true;
        ask
    };
    assert_eq!(full(MAX_CARDS).check(), Ok(()));
    assert_eq!(full(MAX_CARDS + 1).check(), Err(Fault::List("cards")));

    let row = |copies| Offered {
        card: 1,
        copies,
        legal: true,
    };
    let rows = |count| {
        with(|board| {
            let rest = board.offered.split_off(1);
            board.offered = vec![row(1); count - rest.len()];
            board.offered.extend(rest);
        })
    };
    assert_eq!(rows(MAX_OFFERED), Ok(()));
    assert_eq!(rows(MAX_OFFERED + 1), Err(Fault::List("offered")));
    for (copies, right) in [
        (0, false),
        (1, true),
        (MAX_COPIES, true),
        (MAX_COPIES + 1, false),
    ] {
        assert_eq!(
            with(|board| board.offered[0] = row(copies)).is_ok(),
            right,
            "{copies}"
        );
    }
    assert_eq!(with(|board| board.hand = vec![4; MAX_HAND]), Ok(()));
    assert_eq!(
        with(|board| board.hand = vec![4; MAX_HAND + 1]),
        Err(Fault::List("hand"))
    );
    let permanent = Permanent {
        card: 4,
        tapped: false,
    };
    assert_eq!(
        with(|board| board.seats[1].permanents = vec![permanent; MAX_PERMANENTS]),
        Ok(())
    );
    assert_eq!(
        with(|board| board.seats[1].permanents = vec![permanent; MAX_PERMANENTS + 1]),
        Err(Fault::List("permanents"))
    );
}

#[test]
fn the_seats_and_the_turn_keep_their_bounds() {
    let seats = |own: usize, others: usize| {
        with(|board| {
            board.seats = vec![seat(true); own];
            board.seats.extend(vec![seat(false); others]);
        })
    };
    assert_eq!(seats(1, 0), Ok(()));
    assert_eq!(seats(1, MAX_SEATS - 1), Ok(()));
    for (own, others) in [(1, MAX_SEATS), (0, 2), (2, 1), (0, 0)] {
        assert_eq!(seats(own, others), Err(Fault::List("seats")));
    }
    for (life, right) in [
        (-999, true),
        (9_999, true),
        (-1_000, false),
        (10_000, false),
    ] {
        let set = with(|board| board.seats[1].life = life);
        assert_eq!(set.is_ok(), right, "{life}");
    }
    let piles: [fn(&mut Seat) -> &mut u16; 4] = [
        |seat| &mut seat.graveyard,
        |seat| &mut seat.exile,
        |seat| &mut seat.library,
        |seat| &mut seat.hand,
    ];
    for pile in piles {
        for (count, right) in [(MAX_PILE, true), (MAX_PILE + 1, false)] {
            let set = with(|board| *pile(&mut board.seats[1]) = count);
            assert_eq!(set.is_ok(), right, "{count}");
        }
    }
    for (turn, right) in [
        (0, false),
        (1, true),
        (MAX_TURN, true),
        (MAX_TURN + 1, false),
    ] {
        assert_eq!(with(|board| board.turn = turn).is_ok(), right, "{turn}");
    }
}

#[test]
fn a_mark_stands_only_on_what_the_ask_puts_up() {
    // advice: a row that may be chosen, each once
    let ask = advise();
    for (marks, right) in [
        (&[0][..], true),
        (&[2, 0], true),
        (&[1], false),
        (&[0, 1], false),
        (&[3], false),
        (&[u8::MAX], false),
        (&[0, 0], false),
    ] {
        assert_eq!(
            answer(marks, "").check(&ask).is_ok(),
            right,
            "advice: {marks:?}"
        );
    }
    // an explanation: the source or a card in focus, by its place in `cards`
    let ask = explain();
    for (marks, right) in [
        (&[0][..], true),
        (&[1], true),
        (&[1, 0], true),
        (&[2], false),
        (&[1, 1], false),
    ] {
        assert_eq!(
            answer(marks, "").check(&ask).is_ok(),
            right,
            "explained: {marks:?}"
        );
    }
    // three of four rows, not all four
    let mut four = advise();
    board(&mut four).offered = vec![
        Offered {
            card: 1,
            copies: 1,
            legal: true,
        };
        4
    ];
    four.cards = cards(3);
    board(&mut four).hand = vec![2];
    assert_eq!(answer(&[3, 1, 0], "").check(&four), Ok(()));
    assert_eq!(
        answer(&[3, 2, 1, 0], "").check(&four),
        Err(Fault::List("marks"))
    );
    // with no row to choose only words are left
    board(&mut four)
        .offered
        .iter_mut()
        .for_each(|row| row.legal = false);
    assert!(answer(&[0], "").check(&four).is_err());
    assert_eq!(answer(&[], "Nothing fits.").check(&four), Ok(()));
}

#[test]
fn an_answer_is_a_little_plain_text() {
    for ask in [advise(), explain()] {
        assert!(answer(&[], "").check(&ask).is_err());
        for (say, right) in [
            ("🔥".repeat(MAX_SAY_CHARS), true),
            ("🔥".repeat(MAX_SAY_CHARS + 1), false),
            ("one\ntwo\nthree\nfour".into(), true),
            ("one\ntwo\nthree\nfour\nfive".into(), false),
            ("one\n\ntwo".into(), false),
            ("one\n".into(), false),
            (" ".into(), false),
        ] {
            assert_eq!(answer(&[], &say).check(&ask).is_ok(), right, "{say:?}");
        }
        for (why, right) in [
            ("🔥".repeat(MAX_WHY_CHARS), true),
            ("🔥".repeat(MAX_WHY_CHARS + 1), false),
            (String::new(), false),
            ("two\nlines".into(), false),
        ] {
            let said = ZoneAnswer {
                marks: vec![mark(0, &why)],
                say: "Fine.".into(),
            };
            assert_eq!(said.check(&ask).is_ok(), right, "{why:?}");
        }
        for hostile in [
            "see https://example.invalid",
            "go to WWW.example.invalid",
            "write to me@example.invalid",
            "<b>best</b>",
            "power > 3",
            "a\u{202e}b",
            "a\u{2067}b",
            "a\u{200f}b",
            "a\u{61c}b",
            "a\u{200b}b",
            "a\u{ad}b",
            "a\u{e0041}b",
            "w\u{200d}ww.example.invalid",
            "example.invalid/deck",
            "[here](x)",
            "a\u{7}b",
            "a\tb",
            "a\u{2029}b",
            "a\rb",
        ] {
            assert!(answer(&[], hostile).check(&ask).is_err(), "{hostile:?}");
            let marked = ZoneAnswer {
                marks: vec![mark(0, hostile)],
                say: String::new(),
            };
            assert!(marked.check(&ask).is_err(), "{hostile:?}");
        }
    }
}

#[test]
fn an_answer_belongs_to_its_own_question() {
    let said = Answer::ZoneHelp(answer(&[0], ""));
    assert_eq!(said.check(&Ask::ZoneHelp(advise())), Ok(()));
    let room = Ask::Room(crate::assistant::room::RoomAsk {
        prompt: "Which card?".into(),
        chairs: 2,
    });
    assert_eq!(said.check(&room), Err(Fault::Kind));
    // an ask out of its bounds has no answer
    let mut broken = advise();
    broken.min = 9;
    assert!(said.check(&Ask::ZoneHelp(broken)).is_err());
}

#[test]
fn what_the_catalogue_lacks_are_places_in_the_ask() {
    let ask = advise();
    for right in [&[0][..], &[4], &[0, 1, 2, 3, 4]] {
        assert!(ask.may_lack(right), "{right:?}");
    }
    for wrong in [&[][..], &[5], &[1, 0], &[1, 1], &[0, 200]] {
        assert!(!ask.may_lack(wrong), "{wrong:?}");
    }
}

/// The list of tasks as clients before this one have it.
#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum OldTask {
    RoomSteps,
    #[serde(other)]
    Other,
}

#[test]
fn an_older_reader_knows_the_task_as_another() {
    let offered = serde_json::to_string(&[Task::RoomSteps, Task::ZoneHelp]).unwrap();
    assert_eq!(offered, r#"["room_steps","zone_help"]"#);
    assert_eq!(
        serde_json::from_str::<Vec<OldTask>>(&offered).unwrap(),
        [OldTask::RoomSteps, OldTask::Other]
    );
}

#[test]
fn the_largest_ask_and_answer_fit_the_session_envelope() {
    let permanent = Permanent {
        card: 199,
        tapped: false,
    };
    let row = |card| Offered {
        card,
        copies: MAX_COPIES,
        legal: false,
    };
    let ask = ZoneAsk {
        want: Want::Advise(Board {
            offered: (80..200).map(row).collect(),
            hand: (50..80).collect(),
            seats: (0..MAX_SEATS)
                .map(|at| Seat {
                    permanents: std::iter::once(permanent)
                        .chain((0..50).map(|card| Permanent {
                            card,
                            tapped: false,
                        }))
                        .chain(vec![permanent; MAX_PERMANENTS - 51])
                        .collect(),
                    ..seat(at == 0)
                })
                .collect(),
            turn: MAX_TURN,
            phase: Phase::SecondMain,
            my_turn: false,
        }),
        prompt: "🔥".repeat(MAX_PROMPT_CHARS),
        cards: cards(MAX_CARDS),
        ..explain()
    };
    assert_eq!(ask.check(), Ok(()));
    let wire = serde_json::to_vec(&Ask::ZoneHelp(ask)).unwrap();
    assert!(wire.len() < crate::MAX_WIRE_BYTES / 8, "{}", wire.len());
}
