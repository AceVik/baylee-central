//! The model's text, read as the task's closed shape (`docs/assistant.md`
//! §2, §3). One JSON object, alone or in one code fence a model may wrap it
//! in; every field the shape does not know refuses it, and so does a second
//! object or prose around it. A note or a table's name that is too long, on
//! several lines or shaped like a link is dropped rather than shown; the
//! rest is held to [`Answer::check`] against the ask it answers.

use central_api::assistant::{
    Answer, Ask, DeckPlan, MAX_NAME_CHARS, MAX_NOTE_CHARS, SearchPlan, TablePlan, link_shaped,
    one_line,
};

/// The object in `text`: all of it, or all of one code fence.
fn object(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
        .map_or(text, |inner| {
            inner.strip_prefix("json").unwrap_or(inner).trim()
        })
}

/// A line the player reads, or nothing: what fails to be one is dropped.
fn readable(text: Option<String>, max: usize) -> Option<String> {
    text.filter(|text| one_line(text, max) && !link_shaped(text))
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
        Ask::Table(_) => {
            let plan: TablePlan = serde_json::from_str(text).ok()?;
            Answer::Table(TablePlan {
                name: readable(plan.name, MAX_NAME_CHARS),
                note: readable(plan.note, MAX_NOTE_CHARS),
                ..plan
            })
        }
        Ask::Deck(_) => Answer::Deck(serde_json::from_str::<DeckPlan>(text).ok()?),
    };
    answer.check(ask).ok()?;
    Some(answer)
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
}
