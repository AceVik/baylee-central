use super::*;
use crate::ranked::ai::AiKind;
use crate::wire::{Request, Response};

fn game(day: i64, opponent: Opponent) -> Game {
    Game {
        day,
        format: Format::Standard,
        season: "Season 0".into(),
        result: Verdict::Won,
        delta: 12,
        elo: 1512,
        opponent,
    }
}

fn opponents() -> [Opponent; 3] {
    [
        Opponent::Unnamed,
        Opponent::Person {
            name: "Alice".into(),
            tag: 7,
        },
        Opponent::Ai {
            name: "Laurel".into(),
            tag: 9,
            badge: AiBadge {
                kind: AiKind::House,
                label: "Haus-KI · Expert".into(),
            },
        },
    ]
}

fn text(value: &impl Serialize) -> String {
    String::from_utf8(crate::encode(value).unwrap()).unwrap()
}

/// The exact text of both questions and of every field an answer has: a
/// field added here is one more thing strangers read.
#[test]
fn the_questions_and_their_answers_keep_their_shape() {
    let after = Some(GameCursor {
        day: 20_811,
        left: 3,
    });
    assert_eq!(
        text(&Request::OwnGames { after: None }),
        r#"{"operation":"own_games","after":null}"#
    );
    assert_eq!(
        text(&Request::PlayerGames {
            handle: "Alice#0007".into(),
            after,
        }),
        r#"{"operation":"player_games","handle":"Alice#0007","after":{"day":20811,"left":3}}"#
    );
    let page = GamePage {
        games: opponents().map(|one| game(20_811, one)).to_vec(),
        next: after,
    };
    let games = concat!(
        r#"{"games":[{"day":20811,"format":"standard","season":"Season 0","result":"won","delta":12,"#,
        r#""elo":1512,"opponent":"unnamed"},"#,
        r#"{"day":20811,"format":"standard","season":"Season 0","result":"won","delta":12,"#,
        r#""elo":1512,"opponent":{"person":{"name":"Alice","tag":7}}},"#,
        r#"{"day":20811,"format":"standard","season":"Season 0","result":"won","delta":12,"#,
        r#""elo":1512,"opponent":{"ai":{"name":"Laurel","tag":9,"#,
        r#""badge":{"kind":"house","label":"Haus-KI · Expert"}}}}],"next":{"day":20811,"left":3}}"#
    );
    let own = Response::OwnGames { page: page.clone() };
    assert_eq!(
        text(&own),
        format!(r#"{{"result":"own_games","page":{games}}}"#)
    );
    let player = Response::PlayerGames {
        player: PlayerGames {
            display_name: "Bob".into(),
            tag: 11,
            page,
        },
    };
    assert_eq!(
        text(&player),
        format!(
            r#"{{"result":"player_games","player":{{"display_name":"Bob","tag":11,"page":{games}}}}}"#
        )
    );
    for answer in [own, player] {
        let read = crate::decode::<Response>(text(&answer).as_bytes());
        assert_eq!(text(&read.unwrap_or(Response::Done)), text(&answer));
    }
}

/// An unnamed opponent has nowhere to carry a name, and no part of an answer
/// takes a field it does not have.
#[test]
fn nothing_can_be_added_to_a_game() {
    let whole = text(&game(1, Opponent::Unnamed));
    assert!(crate::decode::<Game>(whole.as_bytes()).is_ok());
    for (from, to) in [
        (r#""unnamed""#, r#"{"unnamed":{"name":"Alice","tag":7}}"#),
        (r#""unnamed""#, r#"{"person":{"tag":7}}"#),
        (r#""unnamed""#, r#"{"ai":{"name":"Laurel","tag":9}}"#),
        (r#""day":1"#, r#""day":1,"at":86400"#),
        (r#""day":1"#, r#""day":1,"deck":"x""#),
        (r#""result":"won""#, r#""result":"void""#),
    ] {
        let changed = whole.replacen(from, to, 1);
        assert_ne!(changed, whole);
        assert!(
            crate::decode::<Game>(changed.as_bytes()).is_err(),
            "{changed}"
        );
    }
    for ask in [
        r#"{"operation":"own_games","after":null,"handle":"Alice#0007"}"#,
        r#"{"operation":"own_games","after":null,"limit":500}"#,
        r#"{"operation":"player_games","handle":"Alice#0007","after":null,"limit":500}"#,
        r#"{"operation":"player_games","after":null}"#,
        r#"{"operation":"player_games","handle":"Alice#0007","after":{"day":1,"left":-1}}"#,
        r#"{"operation":"player_games","handle":"Alice#0007","after":{"day":1.5,"left":1}}"#,
    ] {
        assert!(crate::decode::<Request>(ask.as_bytes()).is_err(), "{ask}");
    }
}

#[test]
fn a_page_keeps_its_bound_its_order_and_its_cursor() {
    let page = |days: &[i64], next| GamePage {
        games: days
            .iter()
            .map(|day| game(*day, Opponent::Unnamed))
            .collect(),
        next,
    };
    let at = |day| Some(GameCursor { day, left: 0 });
    assert!(GamePage::default().valid());
    assert!(page(&[9, 9, 4], at(4)).valid());
    assert!(page(&[5; GAMES_PAGE], None).valid());
    for wrong in [
        page(&[5; GAMES_PAGE + 1], None),
        page(&[4, 9], None),
        page(&[9, 4], at(9)),
        page(&[], at(4)),
        page(&[GameCursor::LAST_DAY + 1], at(GameCursor::LAST_DAY + 1)),
    ] {
        assert!(!wrong.valid(), "{wrong:?}");
    }
    for day in [i64::MIN, -1, GameCursor::LAST_DAY + 1, i64::MAX] {
        assert!(!GameCursor { day, left: 0 }.valid(), "{day}");
    }
    let edge = GameCursor {
        day: GameCursor::LAST_DAY,
        left: GameCursor::MOST_LEFT,
    };
    assert!(edge.valid());
    for left in [GameCursor::MOST_LEFT + 1, u32::MAX] {
        assert!(!GameCursor { left, ..edge }.valid(), "{left}");
        assert!(!page(&[4], Some(GameCursor { day: 4, left })).valid());
    }
}
