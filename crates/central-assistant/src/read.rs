//! The model's text, read as the task's closed shape (`docs/website/assistant-settings.md`
//! §2, §3). One JSON object, alone or in one code fence a model may wrap it
//! in; every field the shape does not know refuses it, and so does a second
//! object or prose around it. A note or a table's name that is too long, on
//! several lines or shaped like a link is dropped rather than shown; the
//! rest is held to [`Answer::check`] against the ask it answers.

use central_api::assistant::{
    Answer, Ask, Cause, DeckPlan, DeckRow, Language, MAX_NAME_CHARS, MAX_NOTE_CHARS, SearchAsk,
    SearchPlan, Section, TablePlan, format_sign, link_shaped, one_line, valid_number, valid_set,
};
use serde::Deserialize;

/// The object in `text`: all of it, or all of one code fence.
pub(crate) fn object(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
        .map_or(text, |inner| {
            inner.strip_prefix("json").unwrap_or(inner).trim()
        })
}

/// A line the player reads, or nothing: what fails to be one is dropped.
fn readable(text: Option<String>, max: usize) -> Option<String> {
    text.filter(|text| one_line(text, max) && !text.contains(format_sign) && !link_shaped(text))
}

/// A deck's row as the model writes it: the copies, the name, and the
/// printing where the text named one. An array, not an object: a hundred
/// rows cost a third of the tokens.
#[derive(Deserialize)]
#[serde(untagged)]
enum Row {
    Printed(u16, String, Option<String>, Option<String>),
    Set(u16, String, Option<String>),
    Bare(u16, String),
}

/// A deck as the model writes it, one list of rows for each section.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    commander: Vec<Row>,
    #[serde(default)]
    main: Vec<Row>,
    #[serde(default)]
    side: Vec<Row>,
}

/// A printing the text named: a set code, and a collector number in it.
/// What is not one is dropped and the card kept, since the client finds a
/// card by its name; a number without its set says nothing.
fn printing(set: Option<String>, number: Option<String>) -> (Option<String>, Option<String>) {
    let set = set
        .map(|set| set.trim().to_owned())
        .filter(|set| valid_set(set));
    let number = number
        .map(|number| number.trim().to_owned())
        .filter(|number| set.is_some() && valid_number(number));
    (set, number)
}

/// The deck `reply` holds, commanders first; its rows are held to their
/// bounds by [`Answer::check`].
fn deck(reply: Reply) -> DeckPlan {
    let lists = [
        (Section::Commander, reply.commander),
        (Section::Main, reply.main),
        (Section::Side, reply.side),
    ];
    let rows = lists
        .into_iter()
        .flat_map(|(section, rows)| {
            rows.into_iter().map(move |row| {
                let (count, name, set, number) = match row {
                    Row::Printed(count, name, set, number) => (count, name, set, number),
                    Row::Set(count, name, set) => (count, name, set, None),
                    Row::Bare(count, name) => (count, name, None, None),
                };
                let (set, number) = printing(set, number);
                DeckRow {
                    count,
                    // A pasted list may bring an invisible sign along, and the
                    // model copies it: the card is the one without it.
                    name: name.replace(format_sign, "").trim().to_owned(),
                    set,
                    number,
                    section,
                }
            })
        })
        .collect();
    DeckPlan {
        name: readable(
            reply.name.map(|name| name.trim().to_owned()),
            MAX_NAME_CHARS,
        ),
        rows,
    }
}

/// Why `text` is no answer to `ask`: a deck read whole with no row in it is
/// [`Cause::NoDeck`], so the player hears that the text held none; every
/// other refusal is [`Cause::Unreadable`].
pub(crate) fn why(ask: &Ask, text: &str) -> Cause {
    let empty = matches!(ask, Ask::Deck(_))
        && serde_json::from_str::<Reply>(object(text)).is_ok_and(|reply| {
            reply.commander.is_empty() && reply.main.is_empty() && reply.side.is_empty()
        });
    if empty {
        Cause::NoDeck
    } else {
        Cause::Unreadable
    }
}

/// The answer `text` gives to `ask`, checked; none if it is not one.
pub(crate) fn answer(ask: &Ask, text: &str) -> Option<Answer> {
    let text = object(text);
    // An object and nothing else: serde would also read a struct from an
    // array of its fields in order.
    if !text.starts_with('{') {
        return None;
    }
    let answer = match ask {
        Ask::Search(_) => {
            let plan: SearchPlan = serde_json::from_str(text).ok()?;
            Answer::Search(SearchPlan {
                query: plan.query.trim().to_owned(),
                note: readable(plan.note, MAX_NOTE_CHARS),
            })
        }
        Ask::Room(_) => Answer::Room(serde_json::from_str(text).ok()?),
        Ask::RoomSteps(ask) => Answer::RoomSteps(crate::room::read(ask, text)?),
        Ask::ZoneHelp(_) => Answer::ZoneHelp(crate::zone::read(text)?),
        Ask::GameLog(_) => Answer::GameLog(serde_json::from_str(text).ok()?),
        Ask::LogExplanation(_) => Answer::LogExplanation(serde_json::from_str(text).ok()?),
        Ask::BugReview(_) => Answer::BugReview(serde_json::from_str(text).ok()?),
        Ask::Table(_) => {
            let plan: TablePlan = serde_json::from_str(text).ok()?;
            Answer::Table(TablePlan {
                name: readable(plan.name, MAX_NAME_CHARS),
                note: readable(plan.note, MAX_NOTE_CHARS),
                ..plan
            })
        }
        Ask::Deck(_) => Answer::Deck(deck(serde_json::from_str(text).ok()?)),
    };
    answer.check(ask).ok()?;
    Some(answer)
}

/// A filter's words, spaces closed and case folded, to compare two.
fn plain(filter: &str) -> String {
    filter
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Central's own note for a search that expressed nothing, in the client's
/// language.
const fn unexpressed(language: Language) -> &'static str {
    match language {
        Language::En => "Nothing in your words could be written as a filter.",
        Language::De => "Deine Worte ließen sich nicht als Filter schreiben.",
    }
}

/// `answer`, said honestly: a search that leaves the box's filter as it
/// was (or answers an empty box with `is:playable`, the stand-in the prompt
/// allows) and says nothing of why gets Central's own note, so the player
/// never reads "Filter set." for words the filter could not hold (the
/// owner's QA, 6.12.2026: foil printings without crossover art were
/// answered `is:playable` and nothing else). Every other answer passes as
/// it is.
pub(crate) fn said(answer: Answer, ask: &Ask, language: Language) -> Answer {
    match (answer, ask) {
        (Answer::Search(plan), Ask::Search(SearchAsk { current, .. })) if plan.note.is_none() => {
            let query = plain(&plan.query);
            let current = plain(current);
            let nothing = if current.is_empty() {
                query == "is:playable"
            } else {
                query == current
            };
            Answer::Search(SearchPlan {
                note: nothing.then(|| unexpressed(language).to_owned()),
                ..plan
            })
        }
        (answer, _) => answer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::assistant::{Surface, TableAsk, TableTemplate};

    fn search() -> Ask {
        Ask::Search(central_api::assistant::SearchAsk {
            prompt: "cheap red goblins".into(),
            surface: Surface::Pool,
            current: String::new(),
        })
    }

    fn table() -> Ask {
        Ask::Table(TableAsk {
            prompt: "Commander for four".into(),
            clocks: vec!["None".into(), "20 min".into()],
            levels: vec!["Easy".into()],
            loop_rules: false,
        })
    }

    fn query(answer: Option<Answer>) -> Option<(String, Option<String>)> {
        match answer? {
            Answer::Search(plan) => Some((plan.query, plan.note)),
            _ => None,
        }
    }

    #[test]
    fn one_object_alone_or_in_one_fence_is_read() {
        let plain = r#"{"query": "t:goblin c:r mv<=2", "note": "Red goblins up to two."}"#;
        let expected = Some((
            "t:goblin c:r mv<=2".to_owned(),
            Some("Red goblins up to two.".to_owned()),
        ));
        assert_eq!(query(answer(&search(), plain)), expected);
        assert_eq!(
            query(answer(&search(), &format!("```json\n{plain}\n```"))),
            expected
        );
        assert_eq!(
            query(answer(&search(), &format!("```\n{plain}```"))),
            expected
        );
        assert_eq!(
            query(answer(&search(), r#"{"query": "t:goblin", "note": null}"#)),
            Some(("t:goblin".to_owned(), None))
        );
    }

    #[test]
    fn a_card_from_a_pasted_list_loses_its_invisible_signs_and_a_note_goes() {
        let ask = Ask::Deck(central_api::assistant::DeckAsk {
            prompt: String::new(),
            source: central_api::assistant::DeckSource::Text {
                text: "4 Sol\u{200b} Ring".into(),
            },
        });
        let text = "{\"name\": \"My\u{ad}Deck\", \"main\": [[4, \"\u{feff}Sol\u{200b} Ring\"]]}";
        let Some(Answer::Deck(plan)) = answer(&ask, text) else {
            panic!("a deck");
        };
        assert_eq!((plan.rows[0].name.as_str(), plan.name), ("Sol Ring", None));
        let hiding = "{\"query\": \"t:goblin\", \"note\": \"Gob\u{200b}lins\"}";
        assert_eq!(
            query(answer(&search(), hiding)),
            Some(("t:goblin".to_owned(), None))
        );
    }

    #[test]
    fn prose_a_second_object_an_invented_field_or_another_kind_refuse_it() {
        for text in [
            r#"Here you go: {"query": "t:goblin"}"#,
            r#"{"query": "t:goblin"} {"query": "t:elf"}"#,
            r#"{"query": "t:goblin", "url": "https://example.com"}"#,
            r#"{"query": "t:goblin", "kind": "search"}"#,
            r#"{"players": 4}"#,
            r#"{"query": "kw:flying"}"#,
            r#"{"query": "t:goblin\nt:elf"}"#,
            r#"["t:goblin"]"#,
            r#"{"query": "t:goblin", "query": "t:elf"}"#,
            "",
        ] {
            assert!(answer(&search(), text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_note_or_name_a_player_should_not_read_is_dropped() {
        for note in [
            "See https://example.com for more.",
            "Visit www.example.com",
            "write to someone@example.com",
            "two\nlines",
        ] {
            let text = serde_json::json!({"query": "t:goblin", "note": note}).to_string();
            assert_eq!(
                query(answer(&search(), &text)),
                Some(("t:goblin".to_owned(), None)),
                "{note}"
            );
        }
        let long = "x".repeat(MAX_NOTE_CHARS + 1);
        let text = serde_json::json!({"query": "t:goblin", "note": long}).to_string();
        assert_eq!(query(answer(&search(), &text)).and_then(|(_, n)| n), None);
        let text =
            r#"{"template": "commander", "players": 4, "name": "www.example.com", "clock": 1}"#;
        let Some(Answer::Table(plan)) = answer(&table(), text) else {
            panic!("a table");
        };
        assert_eq!(plan.template, Some(TableTemplate::Commander));
        assert_eq!(
            (plan.players, plan.clock, plan.name),
            (Some(4), Some(1), None)
        );
    }

    #[test]
    fn a_search_that_expressed_nothing_and_says_nothing_gets_central_s_note() {
        let ask = |current: &str| {
            Ask::Search(central_api::assistant::SearchAsk {
                prompt: "Foil-Drucke ohne Crossover-Motive".into(),
                surface: Surface::Pool,
                current: current.into(),
            })
        };
        let noted = |current: &str, text: &str, language| {
            let ask = ask(current);
            query(answer(&ask, text).map(|answer| said(answer, &ask, language)))
        };
        // The stand-in for an empty box, and the box given back unchanged.
        assert_eq!(
            noted(
                "",
                r#"{"query": "is:playable", "note": null}"#,
                Language::De
            ),
            Some((
                "is:playable".to_owned(),
                Some("Deine Worte ließen sich nicht als Filter schreiben.".to_owned())
            ))
        );
        assert_eq!(
            noted(
                "c:r  T:Goblin",
                r#"{"query": "c:r t:goblin"}"#,
                Language::En
            ),
            Some((
                "c:r t:goblin".to_owned(),
                Some("Nothing in your words could be written as a filter.".to_owned())
            ))
        );
        // A note the model gave stays its own.
        let note = "Foils wählst du im Deck über „Druck wählen…“.";
        let text = serde_json::json!({"query": "is:playable", "note": note}).to_string();
        assert_eq!(
            noted("", &text, Language::De),
            Some(("is:playable".to_owned(), Some(note.to_owned())))
        );
        // A note dropped as unreadable counts as none.
        let text =
            serde_json::json!({"query": "is:playable", "note": "x".repeat(MAX_NOTE_CHARS + 1)})
                .to_string();
        assert!(noted("", &text, Language::En).is_some_and(|(_, note)| note.is_some()));
        // A filter that changed something says "Filter set." in the client.
        for (current, text) in [
            ("", r#"{"query": "t:goblin"}"#),
            ("c:r", r#"{"query": "c:r t:goblin"}"#),
            ("c:r", r#"{"query": "is:playable"}"#),
        ] {
            assert!(
                noted(current, text, Language::En).is_some_and(|(_, note)| note.is_none()),
                "{current} {text}"
            );
        }
        // Other tasks pass untouched.
        let Some(Answer::Table(plan)) =
            answer(&table(), "{}").map(|a| said(a, &table(), Language::De))
        else {
            panic!("a table");
        };
        assert_eq!(plan.note, None);
    }

    #[test]
    fn a_table_is_held_to_the_lists_it_was_given() {
        for text in [
            r#"{"clock": 2}"#,
            r#"{"level": 1}"#,
            r#"{"players": 9}"#,
            r#"{"players": 2, "house": 2}"#,
            r#"{"password": "1234"}"#,
            r#"{"template": "brawl"}"#,
        ] {
            assert!(answer(&table(), text).is_none(), "{text}");
        }
        assert!(answer(&table(), "{}").is_some());
    }

    fn deck_ask() -> Ask {
        Ask::Deck(central_api::assistant::DeckAsk {
            prompt: String::new(),
            source: central_api::assistant::DeckSource::Text {
                text: "4 Lightning Bolt (2XM) 141".into(),
            },
        })
    }

    /// A row as a tuple: `DeckRow` is not `Debug`, it holds the text's words.
    type Seen = (u16, String, Option<String>, Option<String>, Section);

    fn rows(answer: Option<Answer>) -> Option<(Option<String>, Vec<Seen>)> {
        match answer? {
            Answer::Deck(plan) => Some((
                plan.name,
                plan.rows
                    .into_iter()
                    .map(
                        |DeckRow {
                             count,
                             name,
                             set,
                             number,
                             section,
                         }| (count, name, set, number, section),
                    )
                    .collect(),
            )),
            _ => None,
        }
    }

    fn row(
        count: u16,
        name: &str,
        printing: Option<(&str, Option<&str>)>,
        section: Section,
    ) -> Seen {
        (
            count,
            name.into(),
            printing.map(|(set, _)| set.into()),
            printing.and_then(|(_, number)| number.map(Into::into)),
            section,
        )
    }

    #[test]
    fn a_deck_s_rows_are_read_commanders_first_with_the_printings_named() {
        let text = r#"{"name": " Mono Red ", "main": [[4, "Lightning Bolt", "2XM", "141"], [20, " Mountain ", null, null], [1, "Shock", "M21"]], "side": [[2, "Abrade"]], "commander": [[1, "Krenko, Mob Boss", "DDT", "52"]]}"#;
        let (name, read) = rows(answer(&deck_ask(), text)).unwrap();
        assert_eq!(name.as_deref(), Some("Mono Red"));
        assert_eq!(
            read,
            vec![
                row(
                    1,
                    "Krenko, Mob Boss",
                    Some(("DDT", Some("52"))),
                    Section::Commander
                ),
                row(
                    4,
                    "Lightning Bolt",
                    Some(("2XM", Some("141"))),
                    Section::Main
                ),
                row(20, "Mountain", None, Section::Main),
                row(1, "Shock", Some(("M21", None)), Section::Main),
                row(2, "Abrade", None, Section::Side),
            ]
        );
    }

    #[test]
    fn a_printing_that_is_not_one_is_dropped_and_its_card_kept() {
        let text = r#"{"main": [[1, "Opt", "", "1"], [1, "Shock", "not a set", "12"], [1, "Ponder", null, "7"], [1, "Duress", "M21", "no/number"]], "name": "https://example.com/deck"}"#;
        let (name, read) = rows(answer(&deck_ask(), text)).unwrap();
        assert_eq!(name, None);
        assert_eq!(
            read,
            vec![
                row(1, "Opt", None, Section::Main),
                row(1, "Shock", None, Section::Main),
                row(1, "Ponder", None, Section::Main),
                row(1, "Duress", Some(("M21", None)), Section::Main),
            ]
        );
    }

    #[test]
    fn a_deck_out_of_bounds_or_of_another_shape_is_refused() {
        let many =
            serde_json::json!({ "main": vec![serde_json::json!([1, "Opt"]); 251] }).to_string();
        for text in [
            r#"{"name": null, "commander": [], "main": [], "side": []}"#,
            r#"{"main": [[0, "Opt"]]}"#,
            r#"{"main": [[251, "Opt"]]}"#,
            r#"{"main": [["4", "Opt"]]}"#,
            r#"{"main": [[4]]}"#,
            r#"{"main": [[4, "Opt", "M21", "1", "extra"]]}"#,
            r#"{"main": [[4, "see https://example.com"]]}"#,
            r#"{"main": [[4, "Opt"]], "maybe": [[1, "Shock"]]}"#,
            r#"{"rows": [{"count": 4, "name": "Opt"}]}"#,
            r#"{"query": "t:goblin"}"#,
            &many,
        ] {
            assert!(answer(&deck_ask(), text).is_none(), "{text}");
        }
    }
}
