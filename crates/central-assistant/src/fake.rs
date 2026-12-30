//! A model for development and tests (`docs/website/assistant-settings.md` §8,
//! "Development"): it answers from the player's words in the request
//! itself, calls no one, and needs no network. The development
//! configuration may switch it on; the production one has no field for it.

use crate::model::{Call, Dialect, Model, Reply, Transport};
use serde_json::{Value, json};

/// Answers a search with the colours, types and "cheap" it recognises in
/// the player's words, a table with a template and a number of chairs it
/// recognises, a deck with the rows of an export's shape, and help with a zone
/// with marks on the first cards it may mark; its note says it is the
/// development model.
pub struct Fake;

/// A recognised word and the term it becomes.
const TERMS: &[(&[&str], &str)] = &[
    (&["white", "weiß", "weiss", "weiße", "weißen"], "c:w"),
    (&["blue", "blau", "blaue", "blauen"], "c:u"),
    (&["black", "schwarz", "schwarze", "schwarzen"], "c:b"),
    (&["red", "rot", "rote", "roten"], "c:r"),
    (&["green", "grün", "gruen", "grüne", "grünen"], "c:g"),
    (
        &["creature", "creatures", "kreatur", "kreaturen"],
        "t:creature",
    ),
    (&["instant", "instants", "spontanzauber"], "t:instant"),
    (
        &["sorcery", "sorceries", "hexerei", "hexereien"],
        "t:sorcery",
    ),
    (
        &["artifact", "artifacts", "artefakt", "artefakte"],
        "t:artifact",
    ),
    (
        &[
            "enchantment",
            "enchantments",
            "verzauberung",
            "verzauberungen",
        ],
        "t:enchantment",
    ),
    (&["land", "lands", "länder"], "t:land"),
    (&["goblin", "goblins"], "t:goblin"),
    (&["elf", "elves", "elfen"], "t:elf"),
    (&["dragon", "dragons", "drache", "drachen"], "t:dragon"),
    (&["zombie", "zombies"], "t:zombie"),
    (&["flying", "flieger", "fliegend", "fliegende"], "o:flying"),
    (
        &["cheap", "billig", "billige", "günstig", "günstige"],
        "mv<=2",
    ),
];

/// The fenced blocks of the user message, in order: the player's words
/// first, then (for a search) the box's filter.
fn fenced(user: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut lines = user.lines();
    while let Some(token) = lines.find_map(|line| line.strip_prefix("BEGIN ")) {
        let end = format!("END {token}");
        let inner: Vec<&str> = lines.by_ref().take_while(|line| *line != end).collect();
        blocks.push(inner.join("\n"));
    }
    blocks
}

/// A filter of the terms recognised in `words`; with none, the box's
/// filter as it was, or `is:playable` for an empty box, as the prompt
/// asks of a model.
fn search(words: &str, current: &str, german: bool) -> Value {
    let mut query: Vec<&str> = Vec::new();
    for word in words.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if let Some((_, term)) = TERMS
            .iter()
            .find(|(names, _)| names.contains(&word.as_str()))
            && !query.contains(term)
        {
            query.push(term);
        }
    }
    let note = if query.is_empty() {
        if german {
            "Das Entwicklungsmodell hat nichts erkannt."
        } else {
            "The development model recognised nothing."
        }
    } else if german {
        "Vom Entwicklungsmodell gebaut, nicht von einem Anbieter."
    } else {
        "Built by the development model, not a provider."
    };
    let current = current.trim();
    if query.is_empty() {
        query.push(if current.is_empty() {
            "is:playable"
        } else {
            current
        });
    }
    json!({"query": query.join(" "), "note": note})
}

fn table(words: &str, german: bool, loop_rules: bool) -> Value {
    let lower = words.to_lowercase();
    let mut plan = serde_json::Map::new();
    if lower.contains("commander") {
        plan.insert("template".into(), json!("commander"));
    } else if lower.contains("duel") || lower.contains("duell") {
        plan.insert("template".into(), json!("duel"));
    }
    if loop_rules && (lower.contains("loop") || lower.contains("schleif")) {
        let rule = if lower.contains("unterbrech") || lower.contains("break") {
            Some("break")
        } else if lower.contains("unentschieden") || lower.contains("draw") {
            Some("draw")
        } else if lower.contains(" aus") || lower.contains("off") {
            Some("off")
        } else {
            None
        };
        if let Some(rule) = rule {
            plan.insert("loops".into(), json!(rule));
        }
    }
    if let Some(players) = lower
        .split(|c: char| !c.is_ascii_digit())
        .find_map(|n| n.parse::<u8>().ok().filter(|n| (2..=8).contains(n)))
    {
        plan.insert("players".into(), json!(players));
    }
    let note = if german {
        "Vom Entwicklungsmodell gefüllt, nicht von einem Anbieter."
    } else {
        "Filled in by the development model, not a provider."
    };
    plan.insert("note".into(), json!(note));
    Value::Object(plan)
}

/// A deck out of `text` as an export writes it: a line that starts with a
/// count ("4 " or "4x ") is a row, "(SET) number" after the name its
/// printing, and a line "Commander", "Deck" or "Sideboard" starts that
/// list.
fn deck(text: &str) -> Value {
    let mut lists: [Vec<Value>; 3] = Default::default();
    let mut at = 1;
    for line in text.lines().map(str::trim) {
        let lower = line.to_lowercase();
        if let Some(list) = [("commander", 0), ("deck", 1), ("sideboard", 2)]
            .iter()
            .find_map(|(word, list)| lower.starts_with(word).then_some(*list))
        {
            at = list;
            continue;
        }
        let Some((count, rest)) = line.split_once(' ') else {
            continue;
        };
        let Ok(count) = count.trim_end_matches(['x', 'X']).parse::<u16>() else {
            continue;
        };
        let (name, set, number) = rest
            .split_once(" (")
            .and_then(|(name, printed)| {
                let (set, number) = printed.split_once(')')?;
                Some((name, Some(set), number.split_whitespace().next()))
            })
            .unwrap_or((rest, None, None));
        lists[at].push(json!([count, name.trim(), set, number]));
    }
    let [commander, main, side] = lists;
    json!({"name": null, "commander": commander, "main": main, "side": side})
}

/// Steps for a few plain wishes: teams spread, a start life, empty chairs
/// for the house AI, somebody sent away and an AI in their place, a start.
fn room(picture: &str, words: &str) -> Value {
    let words = words.to_lowercase();
    let says = |parts: &[&str]| parts.iter().any(|part| words.contains(part));
    let mut steps = Vec::new();
    if says(&["spread", "evenly", "verteil", "abwechselnd"]) {
        steps.push(json!({"do": "spread_teams"}));
    }
    if says(&["life", "leben"])
        && let Some(life) = words
            .split(|c: char| !c.is_ascii_digit())
            .find_map(|n| n.parse::<u16>().ok().filter(|n| (1..=999).contains(n)))
    {
        steps.push(json!({"do": "rules", "life": life}));
    }
    let chairs = || {
        let lines = picture.lines();
        lines.filter_map(|line| serde_json::from_str::<Value>(line).ok())
    };
    if says(&["fill", "füll"]) {
        let empty: Vec<Value> = chairs()
            .filter(|chair| chair["who"] == "nobody")
            .map(|chair| chair["seat"].clone())
            .collect();
        if !empty.is_empty() {
            steps.push(json!({"do": "house", "seats": empty}));
        }
    }
    if says(&["kick", "throw", "remove", "wirf", "entfern"]) {
        // Everybody the words name: what they do not say is taken out again.
        let away: Vec<Value> = chairs()
            .filter(|chair| chair["who"] == "person" && chair["called"].is_string())
            .map(|chair| chair["seat"].clone())
            .collect();
        for seat in &away {
            steps.push(json!({"do": "remove_player", "seat": seat}));
        }
        if !away.is_empty() && says(&[" an ai", "eine ki"]) {
            steps.push(json!({"do": "house", "seats": away}));
        }
    }
    if says(&["start the game", "starte das spiel"]) {
        steps.push(json!({"do": "begin"}));
    }
    if steps.is_empty() {
        steps.push(json!({"do": "cannot", "what": "unclear"}));
    }
    json!({"steps": steps})
}

/// Marks on the first two offers that may be chosen, or, where nothing is
/// offered, on the source and the cards in focus; and the note.
fn zone(picture: &str, german: bool) -> Value {
    let picture: Value = serde_json::from_str(picture).unwrap_or_default();
    let list = |name: &str| picture[name].as_array().cloned().unwrap_or_default();
    let found: Vec<Value> = if picture["offers"].is_array() {
        let offers = list("offers").into_iter();
        let legal = offers.filter(|offer| offer["legal"] == true);
        legal.map(|offer| offer["offer"].clone()).collect()
    } else {
        let cards = std::iter::once(picture["source"].clone()).chain(list("focus"));
        cards.map(|card| card["card"].clone()).collect()
    };
    // The source may be in focus too, and is marked once.
    let mut numbers: Vec<Value> = Vec::new();
    for number in found {
        if number.is_number() && numbers.len() < 2 && !numbers.contains(&number) {
            numbers.push(number);
        }
    }
    let (why, say) = if german {
        (
            "Vom Entwicklungsmodell markiert.",
            "Vom Entwicklungsmodell, nicht von einem Anbieter.",
        )
    } else {
        (
            "Marked by the development model.",
            "By the development model, not a provider.",
        )
    };
    let marks: Vec<Value> = numbers
        .into_iter()
        .map(|number| json!([number, why]))
        .collect();
    json!({"marks": marks, "say": say})
}

/// A draft that switches the first AI player on or off where `words` say
/// "on" or "off", and else only words.
fn drafts(words: &str) -> Value {
    let said = |word: &str| {
        words
            .split(|c: char| !c.is_alphanumeric())
            .any(|one| one.eq_ignore_ascii_case(word))
    };
    let drafts: Vec<Value> = match (said("on"), said("off")) {
        (true, false) => vec![json!({"do": "switch", "ai": 1, "on": true})],
        (false, true) => vec![json!({"do": "switch", "ai": 1, "on": false})],
        _ => Vec::new(),
    };
    json!({"said": "Built by the development model, not a provider.", "drafts": drafts})
}

/// An answer holding `content` in `dialect`: a chat completion, or a
/// message.
fn answer(dialect: Dialect, content: &Value) -> Vec<u8> {
    let body = match dialect {
        Dialect::Chat => json!({
            "choices": [{"message": {"role": "assistant", "content": content.to_string()}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 0, "completion_tokens": 0},
        }),
        Dialect::Messages => json!({
            "type": "message",
            "role": "assistant",
            "content": [{"type": "text", "text": content.to_string()}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 0, "output_tokens": 0},
        }),
    };
    serde_json::to_vec(&body).unwrap_or_default()
}

/// The system prompt and the user message of a request in `dialect`.
fn prompts(dialect: Dialect, body: &Value) -> (&str, &str) {
    fn text(value: Option<&Value>) -> &str {
        value.and_then(Value::as_str).unwrap_or_default()
    }
    let message = |index: usize| {
        body.get("messages")
            .and_then(|messages| messages.get(index))
            .and_then(|message| message.get("content"))
    };
    match dialect {
        Dialect::Chat => (text(message(0)), text(message(1))),
        Dialect::Messages => (text(body.get("system")), text(message(0))),
    }
}

impl Model for Fake {
    fn call(&self, call: &Call<'_>) -> Result<Reply, Transport> {
        let Ok(body) = serde_json::from_slice::<Value>(call.body) else {
            return Ok(Reply {
                status: 400,
                body: Vec::new(),
            });
        };
        let (system, user) = prompts(call.dialect, &body);
        // Both prompts end their note's rule with "in <language>."
        let german = system.contains("in German.");
        let blocks = fenced(user);
        let block = |at: usize| blocks.get(at).map_or("", String::as_str);
        let content = if system.starts_with(crate::zone::HEAD) {
            zone(block(0), german)
        } else if system.contains("structured Magic game log") {
            json!({"explanation":if german {"Testauszug."}else{"Test excerpt."},"cards":[],"marks":[{"first":1,"last":1,"kind":"note"}],"more_turns":0})
        } else if system.contains("visible Magic game log") {
            json!({
                "explanation": if german { "Das Entwicklungsmodell prüft keine Spielregeln." } else { "The development model cannot verify game rules." },
                "misunderstanding": system.contains("Review a proposed bug report") && block(0).contains("test-warning"),
            })
        } else if system.contains("waiting-room host") {
            match block(0) {
                "Swap the starting positions of P1 and P2" => {
                    json!({"action":"move","from":1,"to":2,"operation":"swap_setup"})
                }
                _ => json!({"action":"table","control":"decline"}),
            }
        } else if system.contains("host of a waiting room") {
            room(block(0), blocks.last().map_or("", String::as_str))
        } else if system.contains("one search filter") {
            search(block(0), block(1), german)
        } else if system.contains("to set up its AI players") {
            drafts(block(0))
        } else if system.contains("a deck list") {
            deck(block(0))
        } else {
            table(block(0), german, system.contains("field is \"loops\""))
        };
        Ok(Reply {
            status: 200,
            body: answer(call.dialect, &content),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::{Fence, Prompt, compose, data, prepare};
    use crate::provider::{body, dialect, read, url};
    use central_api::assistant::settings::{ApiKind, ProviderKey, Settings};
    use central_api::assistant::{
        Answer, Ask, DeckAsk, DeckSource, Language, SearchAsk, Section, Surface, TableAsk, Tier,
    };
    use std::time::Duration;

    /// The answer to `ask`, built by the fake and read as a provider's: in
    /// both dialects, which must agree.
    fn run(ask: &Ask, language: Language) -> Answer {
        let fence = Fence::fresh(&data(ask)).unwrap();
        through(ask, &compose(ask, language, &fence).unwrap())
    }

    /// The same for a prompt of `ask` that is made already.
    fn through(ask: &Ask, prompt: &Prompt) -> Answer {
        let key = ProviderKey::new("fake-key-for-tests-only".into()).unwrap();
        let answers: Vec<Answer> = [ApiKind::DeepSeek, ApiKind::Anthropic]
            .into_iter()
            .map(|api| {
                let settings = Settings {
                    api,
                    ..Settings::default()
                };
                let body = body(&settings, Tier::Low, ask.task(), prompt);
                let reply = Fake
                    .call(&Call {
                        url: &url(&settings),
                        dialect: dialect(&settings),
                        key: Some(&key),
                        body: &body,
                        within: Duration::from_secs(1),
                    })
                    .unwrap();
                let content = read(dialect(&settings), reply.status, &reply.body)
                    .ok()
                    .unwrap();
                crate::read::answer(ask, &content.text).unwrap()
            })
            .collect();
        assert!(answers[0] == answers[1], "the dialects disagree");
        answers.into_iter().next().unwrap()
    }

    #[test]
    fn both_dialects_keep_the_warning_in_the_review() {
        let log = central_api::assistant::LogAsk {
            prompt: "test-warning".into(),
            lines: vec!["P1 passed".into()],
        };
        assert!(
            matches!(run(&Ask::GameLog(log.clone()), Language::En), Answer::GameLog(plan) if !plan.misunderstanding)
        );
        assert!(
            matches!(run(&Ask::BugReview(log), Language::De), Answer::BugReview(plan) if plan.misunderstanding)
        );
    }

    #[test]
    fn the_fake_answers_a_search_through_the_real_reading() {
        let ask = Ask::Search(SearchAsk {
            prompt: "billige rote Goblins mit Flieger".into(),
            surface: Surface::Pool,
            current: String::new(),
        });
        let Answer::Search(plan) = run(&ask, Language::De) else {
            panic!("a search");
        };
        assert_eq!(plan.query, "mv<=2 c:r t:goblin o:flying");
        assert_eq!(
            plan.note.as_deref(),
            Some("Vom Entwicklungsmodell gebaut, nicht von einem Anbieter.")
        );
        let ask = Ask::Search(SearchAsk {
            prompt: "something odd".into(),
            surface: Surface::Pool,
            current: String::new(),
        });
        let Answer::Search(plan) = run(&ask, Language::En) else {
            panic!("a search");
        };
        assert_eq!(plan.query, "is:playable");
        // Words it cannot express leave the box's filter as it was.
        let ask = Ask::Search(SearchAsk {
            prompt: "nur Foil-Drucke ohne Crossover-Motive".into(),
            surface: Surface::Pool,
            current: " c:r t:goblin ".into(),
        });
        let Answer::Search(plan) = run(&ask, Language::De) else {
            panic!("a search");
        };
        assert_eq!(
            (plan.query.as_str(), plan.note.as_deref()),
            (
                "c:r t:goblin",
                Some("Das Entwicklungsmodell hat nichts erkannt.")
            )
        );
    }

    #[test]
    fn the_fake_answers_a_deck_through_the_real_reading() {
        let ask = Ask::Deck(DeckAsk {
            prompt: String::new(),
            source: DeckSource::Text {
                text: "Commander\n1 Krenko, Mob Boss (DDT) 52\nDeck\n4x Lightning Bolt (2XM) 141 *F*\n20 Mountain\n\nSideboard\n2 Abrade".into(),
            },
        });
        let Answer::Deck(plan) = run(&ask, Language::En) else {
            panic!("a deck");
        };
        let read: Vec<_> = plan
            .rows
            .iter()
            .map(|row| {
                (
                    row.count,
                    row.name.as_str(),
                    row.set.as_deref(),
                    row.number.as_deref(),
                    row.section,
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                (
                    1,
                    "Krenko, Mob Boss",
                    Some("DDT"),
                    Some("52"),
                    Section::Commander
                ),
                (4, "Lightning Bolt", Some("2XM"), Some("141"), Section::Main),
                (20, "Mountain", None, None, Section::Main),
                (2, "Abrade", None, None, Section::Side),
            ]
        );
        assert_eq!(plan.name, None);
    }

    #[test]
    fn the_fake_sends_away_only_whom_the_words_do() {
        use central_api::assistant::steps::{
            Cannot, Chair, GameKind, Picture, Step, StepsAsk, Who,
        };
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
        let steps = |words: &str, called: [Option<&str>; 2]| {
            let ask = Ask::RoomSteps(StepsAsk {
                prompt: words.into(),
                room: Picture {
                    chairs: vec![
                        chair(Who::Host, None),
                        chair(Who::Person, called[0]),
                        chair(Who::Person, called[1]),
                    ],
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
            });
            let Answer::RoomSteps(plan) = run(&ask, Language::En) else {
                panic!("steps for a room");
            };
            plan.steps
        };
        assert!(matches!(
            steps("Kick Ben and Mira", [Some("Ben"), Some("Mira")]).as_slice(),
            [
                Step::RemovePlayer { seat: 2 },
                Step::RemovePlayer { seat: 3 }
            ]
        ));
        assert!(matches!(
            steps("Throw Ben out and put an AI there", [Some("Ben"), None]).as_slice(),
            [Step::RemovePlayer { seat: 2 }, Step::House { seats, .. }] if *seats == [2]
        ));
        // this model names everybody the words do
        assert!(matches!(
            steps("Kick Ben, and an AI for Mira", [Some("Ben"), Some("Mira")]).as_slice(),
            [
                Step::RemovePlayer { seat: 2 },
                Step::House { seats, .. },
                Step::Cannot {
                    what: Cannot::RemovePlayer
                },
            ] if *seats == [2]
        ));
    }

    #[test]
    fn the_fake_marks_what_may_be_marked_in_a_zone() {
        use crate::zone::tests::{advise, explain, shelf};
        use central_api::assistant::zone::Mark;
        let shelf = shelf();
        let marks = |ask, lang| {
            let ask = Ask::ZoneHelp(ask);
            let prompt = prepare(&ask, lang, Some(&shelf)).unwrap();
            let Answer::ZoneHelp(answer) = through(&ask, &prompt) else {
                panic!("help with a zone");
            };
            let at = |mark: &Mark| mark.at;
            (
                answer.marks.iter().map(at).collect::<Vec<_>>(),
                answer.say.contains("Entwicklungsmodell"),
            )
        };
        // the second row may not be chosen
        assert_eq!(marks(advise(), Language::De), (vec![0, 2], true));
        assert_eq!(marks(explain(), Language::En), (vec![0, 1], false));
        // the source in focus is one card
        let mut twice = explain();
        twice.focus = vec![0, 1];
        assert_eq!(marks(twice, Language::En), (vec![0, 1], false));
    }

    #[test]
    fn loop_modes_reach_the_form_only_when_requested_and_offered() {
        use central_api::assistant::TableLoops;
        for (words, expected) in [
            ("Schleifen unterbrechen", Some(TableLoops::Break)),
            ("Schleifenerkennung aus", Some(TableLoops::Off)),
            ("Bei Endlosschleifen Unentschieden", Some(TableLoops::Draw)),
            ("Commander for four", None),
        ] {
            for enabled in [false, true] {
                let ask = Ask::Table(TableAsk {
                    prompt: words.into(),
                    clocks: Vec::new(),
                    levels: Vec::new(),
                    loop_rules: enabled,
                });
                let Answer::Table(plan) = run(&ask, Language::De) else {
                    panic!("expected a table proposal");
                };
                assert_eq!(plan.loops, expected.filter(|_| enabled));
            }
        }
    }

    #[test]
    fn the_fake_answers_a_table_through_the_real_reading() {
        let ask = Ask::Table(TableAsk {
            prompt: "Commander for 4".into(),
            clocks: Vec::new(),
            levels: Vec::new(),
            loop_rules: false,
        });
        let Answer::Table(plan) = run(&ask, Language::En) else {
            panic!("a table");
        };
        assert_eq!(plan.players, Some(4));
        assert_eq!(
            plan.template,
            Some(central_api::assistant::TableTemplate::Commander)
        );
        assert_eq!(
            plan.note.as_deref(),
            Some("Filled in by the development model, not a provider.")
        );
        let Answer::Table(plan) = run(&ask, Language::De) else {
            panic!("a table");
        };
        assert_eq!(
            plan.note.as_deref(),
            Some("Vom Entwicklungsmodell gefüllt, nicht von einem Anbieter.")
        );
    }
}
