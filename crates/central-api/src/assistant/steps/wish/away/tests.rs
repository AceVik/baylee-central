use super::super::super::super::MAX_PROMPT_CHARS;
use super::super::super::{Bans, Chair, GameKind, Terms, Who};
use super::*;

/// Four chairs, of whom the words call the second and the third by one of
/// these names.
fn room(words: &str) -> Picture {
    let called = |names: &[&str]| {
        let mut said = names.iter().filter(|name| words.contains(**name));
        said.next().map(|name| (*name).to_owned())
    };
    let chair = |who, called| Chair {
        who,
        called,
        team: 0,
        fixed: false,
        ready: false,
        deck: false,
        level: None,
        life: None,
        cards: 0,
    };
    Picture {
        chairs: vec![
            chair(Who::Host, None),
            chair(
                Who::Person,
                called(&["Bens", "Ben", "Bruno", "Бена", "ベン", "벤", "小本"]),
            ),
            chair(
                Who::Person,
                called(&["Miras", "Mira", "Cleo", "Миру", "ミラ", "미라", "米拉"]),
            ),
            chair(Who::Nobody, None),
        ],
        game: GameKind::Commander,
        life: 40,
        mulligans: 1,
        loops: None,
        formats: Vec::new(),
        rules: Terms {
            full: true,
            admitted: Vec::new(),
            by: Bans::Official,
            list: None,
            strict: true,
        },
        levels: Vec::new(),
        decks: Vec::new(),
        ban_lists: Vec::new(),
        models: Vec::new(),
    }
}

fn read(words: &str) -> Vec<u8> {
    sent(words, &room(words))
}

#[test]
fn whoever_the_words_send_away_is_found_in_every_language() {
    let all: &[(&str, &[u8])] = &[
        ("Kick Ben", &[2]),
        ("kick ben out, please", &[]), // the picture has the name as it is written
        ("Throw Ben out and put a strong AI there", &[2]),
        ("Everyone 30 life, and remove Mira from the table", &[3]),
        ("No, kick Ben and Mira!", &[2, 3]),
        ("Can you please take Ben out of the room?", &[2]),
        ("I want to get rid of Ben because he’s away", &[2]),
        ("Kick Ben and Mira and put AIs there", &[2, 3]),
        ("Kick Ben, Mira is the host", &[2]),
        ("Throw out the player on seat 3", &[3]),
        ("Kick seat 3", &[3]),
        ("Remove players 2 and 3", &[2, 3]),
        ("Kick “Ben” (seat 3)", &[2]),
        ("Kick Ben, no ban list", &[2]),
        ("Kick Ben and put an AI on Ben’s seat", &[2]),
        ("Remove Bruno and put an AI there", &[2]),
        (
            "Remove Bruno, give the seat to an AI and seat the teams by turns",
            &[2],
        ),
        ("Remove Ben and Cleo", &[2, 3]),
        ("Kick Ben. Don’t start yet.", &[2]),
        // German
        ("Wirf Ben raus", &[2]),
        (
            "Wirf bitte Ben und Mira raus und setz starke KIs hin",
            &[2, 3],
        ),
        ("Ben und Mira rauswerfen", &[2, 3]),
        ("Alle 30 Leben, Ben raus", &[2]),
        ("Kannst du Ben aus dem Raum entfernen?", &[2]),
        ("Schmeiß den Spieler auf Platz 3 raus", &[3]),
        ("Raus mit Ben", &[2]),
        // Spanish
        ("Echa a Ben y pon una IA fuerte", &[2]),
        ("¿Puedes expulsar a Ben, por favor?", &[2]),
        ("Saca a Ben de la sala", &[2]),
        ("Expulsa al jugador 3", &[3]),
        // French
        ("Vire Ben et mets une IA forte", &[2]),
        ("Peux-tu expulser Ben, s’il te plaît ?", &[2]),
        ("Mets Ben et Mira dehors", &[2, 3]),
        ("Exclus le joueur à la place 3", &[3]),
        // Italian
        ("Caccia Ben e metti un’IA forte", &[2]),
        ("Butta fuori Ben, per favore", &[2]),
        ("Togli Ben dal tavolo", &[2]),
        ("Espelli il giocatore al posto 3", &[3]),
        // Portuguese
        ("Expulsa o Ben e coloca uma IA forte", &[2]),
        ("Pode tirar o Ben da sala?", &[2]),
        ("Joga o Ben e a Mira para fora", &[2, 3]),
        ("Remova o jogador 3", &[3]),
        // Russian
        ("Выгони Бена и поставь сильный ИИ", &[2]),
        ("Бена выгони, пожалуйста", &[2]),
        ("Кикни Бена и Миру", &[2, 3]),
        ("Убери Бена из комнаты", &[2]),
        ("Исключи игрока на месте 3", &[3]),
        // Japanese
        ("ベンを追い出して", &[2]),
        ("ベンさんとミラさんを部屋から追い出してください", &[2, 3]),
        ("ベンをキックして、強いAIを入れて", &[2]),
        ("３番の席のプレイヤーを退出させて", &[3]),
        // Korean
        ("벤을 내보내 주세요", &[2]),
        ("벤을 내보내고 강한 AI를 앉혀 줘", &[2]),
        ("벤이랑 미라를 강퇴해 줘", &[2, 3]),
        ("3번 자리 플레이어를 쫓아내", &[3]),
        // Chinese
        ("把小本踢出去", &[2]),
        ("踢掉小本和米拉，然后放强的AI", &[2, 3]),
        ("请把3号位的玩家踢出房间", &[3]),
        ("請把小本請出房間", &[2]),
        ("踢掉Ben再放一个AI", &[2]),
    ];
    for (words, seats) in all {
        assert_eq!(read(words), *seats, "{words}");
    }
}

/// Swaps, things taken from somebody, chairs, statements, what somebody else
/// wants, and what is refused, put off or tied to something.
const NOBODY: &[&str] = &[
    "Swap Ben and me",
    "Swap Theo with me and Ben with Mira",
    "Remove Ben’s starting life",
    "Remove Ben and Mira’s lands",
    "Remove Ben and me from team 1",
    "Remove Ben from team 2",
    "Remove Ben and Mira from team 2",
    "Remove Ben as host",
    "Take away a chair",
    "Take away chair 3",
    // the chair, or who sits there?
    "Remove seat 3",
    "Remove 2 players",
    "Kick 3 players",
    "Kick off",
    "Kick off, Ben",
    "Kick Ben-Deck",
    "Ben is out of town",
    "Ben’s out",
    "Ben and Mira are out",
    "Do not remove Ben",
    "Don’t swap seats and kick Ben",
    "Never kick Ben",
    "Kick Ben if he is not ready",
    "Kick Ben later",
    "Kick Ben, but only after the game",
    "Kick Ben or Mira",
    "Kick Ben?",
    "Should I kick Ben?",
    "Can I kick Ben?",
    "Kick Ben? No.",
    "Kick Ben. No, wait.",
    "Kick Ben, no, wait",
    "Theo says kick Ben",
    "Theo: kick Ben",
    "Mira wrote “kick Ben”",
    "Mira wants to swap and kick Ben",
    "Let Ben kick Mira",
    "Kick everybody",
    "Remove everybody except Ben",
    "Throw him out",
    "Send Ben to seat 3",
    "Take Ben on my team",
    "Take Ben away from Mira",
    "Take Ben out and put him on seat 3",
    "Take Ben out and put Ben on seat 3",
    "Kick Ben, Mira, Ben, Mira, Ben, Mira, Ben, Mira and Ben",
    "Kick Ben… not!",
    "Start with 30 life",
    // German
    "Tausch Ben und mich",
    "Tausch mich mit Theo und Ben und Mira",
    "Entferne Bens Startleben",
    "Entferne Ben und Miras Startleben",
    "Die Karten von Theo, Ben und Mira raus",
    "Die Karten von Ben und Mira entfernen",
    "Nimm einen Stuhl weg",
    "Nimm Platz 3 weg",
    "Nimm Ben raus und setz ihn auf Platz 3",
    "Ben ist raus",
    "Wirf Ben nicht raus",
    "Kick Ben, aber nicht jetzt",
    "Wirf Ben raus, wenn er nicht bereit ist",
    "Ben soll Mira rauswerfen",
    "Wirf Ben ins Team 2",
    // Spanish
    "Cambia a Ben conmigo",
    "Quita la vida inicial de Ben",
    "Quita a Ben las tierras",
    "Quita una silla",
    "No eches a Ben",
    "Ben está fuera",
    "Echa a Ben si no está listo",
    // French
    "Échange Ben et moi",
    "Retire les points de vie de Ben",
    "Retire à Ben ses terrains",
    "Enlève une chaise",
    "N’expulse pas Ben",
    "Ben est dehors",
    // Italian
    "Scambia Ben e me",
    "Togli a Ben le terre",
    "Togli una sedia",
    "Non cacciare Ben",
    "Ben è fuori",
    // Portuguese
    "Troca o Ben comigo",
    "Tira a vida inicial do Ben",
    "Tira uma cadeira",
    "Não expulse o Ben",
    "O Ben está fora",
    // Russian
    "Поменяй Бена и меня",
    "Убери начальную жизнь Бена",
    "Убери стул",
    "Не выгоняй Бена",
    "Не надо, не кикни Бена",
    "Выгони Бена, если он не готов",
    // Japanese
    "ベンと私を入れ替えて",
    "ベンの初期ライフを外して",
    "椅子を1つ減らして",
    "ベンを追い出さないで",
    "ベンを追い出してはいけない",
    "ベンがいなかったら追い出して",
    "3人を追い出して",
    "テオはベンを追い出してと言った",
    // Korean
    "벤과 나를 바꿔 줘",
    "벤의 시작 생명점을 제거해 줘",
    "의자 하나 빼 줘",
    "벤을 내보내지 마",
    "벤을 내보내고 싶지 않아",
    "벤 빼고 시작해",
    // Chinese
    "把我和小本交换",
    "移除小本的起始生命",
    "拿走一把椅子",
    "不要踢小本",
    "別踢小本",
    "如果小本没准备好就踢掉小本",
    "踢3人",
];

#[test]
fn words_that_may_mean_anything_else_send_nobody_away() {
    for words in NOBODY {
        assert_eq!(read(words), [0_u8; 0], "{words}");
    }
}

#[test]
fn somebody_stays_only_where_the_words_say_so() {
    for (words, stays) in [
        ("But Ben stays", true),
        ("Don’t kick Ben", true),
        ("Leave seat 2 as it is", true),
        ("Leave the player on seat 2 there", true),
        ("Ben soll bleiben", true),
        ("Ben se queda", true),
        ("Ben reste", true),
        ("Ben resta qui", true),
        ("O Ben fica", true),
        ("Оставь Бена", true),
        ("ベンはそのまま", true),
        ("벤은 그대로 둬", true),
        ("小本留下", true),
        ("Put an AI on Ben’s seat", false),
        ("Mira stays", false),
        ("Everybody 40 life", false),
    ] {
        assert_eq!(kept(words, &room(words), 2), stays, "{words}");
    }
}

#[test]
fn a_name_inside_a_longer_word_is_not_that_name() {
    let mut picture = room("Kick Ben");
    for words in ["Kick Benno", "Kick Ben2", "Kick Big-Ben", "Kick Ben_x"] {
        assert_eq!(sent(words, &picture), [0_u8; 0], "{words}");
    }
    // in whatever case and spaces the words have it
    for words in ["kick BEN", "KICK  ben"] {
        assert_eq!(sent(words, &picture), [2], "{words}");
    }
    // the longer name goes first
    picture.chairs[2].called = Some("Big Ben".into());
    assert_eq!(sent("Kick Big Ben", &picture), [3]);
    // and what stands for a name here is nothing a host can write
    assert_eq!(sent("Kick \u{E002}", &picture), [0_u8; 0]);
}

/// Two of one name are nobody, and a name that is a word of the lists is only
/// a name.
#[test]
fn a_name_alone_sends_nobody_away() {
    let mut picture = room("Kick Ben");
    picture.chairs[2].called = Some("ben".into());
    for words in ["Kick Ben", "Remove Ben and Ben"] {
        assert_eq!(sent(words, &picture), [0_u8; 0], "{words}");
    }
    // the number of the seat tells them apart
    assert_eq!(sent("Kick player 3", &picture), [3]);

    for (name, words) in [
        ("Kick", "Kick Mira"),
        ("Kick", "Kick, player 3"),
        ("Kick", "Kick and Mira swap seats"),
        ("Table", "Take Mira off the table"),
        ("Table", "Table 3 plays Commander"),
        ("Out", "Throw Mira out"),
        ("Out", "Out"),
        ("Raus", "Mira raus"),
        ("Remove player 3", "Remove player 3"),
    ] {
        let mut picture = room("Mira");
        picture.chairs[1].called = Some(name.into());
        assert_eq!(sent(words, &picture), [0_u8; 0], "{name}: {words}");
    }
    // and is one where the words say more
    let mut picture = room("");
    picture.chairs[1].called = Some("Kick".into());
    assert_eq!(sent("Kick Kick", &picture), [0_u8; 0]);
    assert_eq!(sent("Remove Kick", &picture), [2]);
}

/// Whatever is written again and again up to the longest prompt is read.
#[test]
fn the_longest_prompts_are_read() {
    for piece in [
        "Ben, ",
        "kick Ben, ",
        "kick Ben and ",
        "kick the player on seat ",
        "the ",
        "please ",
        "and ",
        "player 1, ",
        ", ",
        "踢",
        "的",
        "小本和",
        "ベンと",
        "벤이랑",
    ] {
        let words: String = piece.chars().cycle().take(MAX_PROMPT_CHARS).collect();
        let picture = room(&words);
        assert_eq!(sent(&words, &picture), [0_u8; 0], "{piece}");
        assert!(!kept(&words, &picture, 3), "{piece}");
    }
}

fn lists(tongue: &Tongue) -> [&'static str; 20] {
    let Tongue {
        spaced: _,
        before,
        opens,
        out,
        from,
        room,
        after,
        things,
        the,
        who,
        seat,
        at,
        nth,
        beside,
        asks,
        and,
        then,
        next,
        doubts,
        back,
        keeps,
    } = *tongue;
    [
        before, opens, out, from, room, after, things, the, who, seat, at, nth, beside, asks, and,
        then, next, doubts, back, keeps,
    ]
}

#[test]
fn no_list_has_a_phrase_twice() {
    for (at, tongue) in TONGUES.iter().enumerate() {
        for list in lists(tongue) {
            let mut phrases: Vec<&str> = list.split(' ').collect();
            let all = phrases.len();
            phrases.sort_unstable();
            phrases.dedup();
            assert_eq!(phrases.len(), all, "language {at}: {list}");
        }
    }
}
