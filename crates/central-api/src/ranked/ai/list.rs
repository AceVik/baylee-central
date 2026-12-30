//! A deck list as an AI's setup keeps it (`docs/play/ai-setup.md` §11): rows of
//! copies, card name and section, read out of pasted text by one small
//! parser. Central knows no card and no legality; the runner checks the
//! list with the host's own code and says what is wrong with it.
use crate::assistant::{MAX_CARD_NAME_CHARS, MAX_DECK_ROWS, MAX_ROW_COUNT, Section, one_line};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Most characters of pasted text the parser reads.
pub const MAX_LIST_CHARS: usize = 20_000;
/// Most copies in one list, every section together.
pub const MAX_COPIES: u32 = 500;
/// Most characters in a deck's name.
pub const DECK_NAME_CHARS: usize = 60;

/// One row of an AI's deck: a rules identity, never a printing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCard {
    /// Copies, 1 to [`MAX_ROW_COUNT`].
    pub count: u16,
    /// The card's name.
    pub name: String,
    /// The list it is in.
    pub section: Section,
}

/// Whether `name` may be an AI deck's name: one line of 1 to
/// [`DECK_NAME_CHARS`] characters without surrounding space.
#[must_use]
pub fn valid_deck_name(name: &str) -> bool {
    one_line(name, DECK_NAME_CHARS)
        && name.trim() == name
        && name.chars().all(crate::gateway::shown_char)
}

/// Whether `name` may be a card's name in a deck and in the rules of a
/// model's changes: one bounded line that shows all of its characters, with
/// single plain spaces, so that two names that look alike are one name.
#[must_use]
pub fn valid_card_name(name: &str) -> bool {
    one_line(name, MAX_CARD_NAME_CHARS)
        && single_spaces(name) == name
        && name.chars().all(|c| {
            crate::gateway::shown_char(c) && !matches!(c, '\u{200C}' | '\u{200D}' | '\u{00AD}')
        })
}

/// `name` with one plain space for every run of white space: a page's text
/// has no-break spaces where a card's name has none.
fn single_spaces(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `cards` is a list Central keeps: bounded rows, each name once a
/// section, at least one card.
#[must_use]
pub fn valid_cards(cards: &[DeckCard]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    (1..=MAX_DECK_ROWS).contains(&cards.len())
        && cards.iter().map(|c| u32::from(c.count)).sum::<u32>() <= MAX_COPIES
        && cards.iter().all(|card| {
            (1..=MAX_ROW_COUNT).contains(&card.count)
                && valid_card_name(&card.name)
                && seen.insert((key(card.section), card.name.as_str()))
        })
}

const fn key(section: Section) -> u8 {
    match section {
        Section::Commander => 0,
        Section::Main => 1,
        Section::Side => 2,
    }
}

/// How many cards a change moves: the larger of the copies that leave and
/// the copies that come, over the whole list, so one swap is one card. A
/// card that only changes its section leaves one and joins another, and
/// counts too.
#[must_use]
pub fn moved(before: &[DeckCard], after: &[DeckCard]) -> u32 {
    let mut change: BTreeMap<(u8, &str), i64> = BTreeMap::new();
    for card in before {
        *change.entry((key(card.section), &card.name)).or_default() -= i64::from(card.count);
    }
    for card in after {
        *change.entry((key(card.section), &card.name)).or_default() += i64::from(card.count);
    }
    let sum = |sign: i64| -> i64 { change.values().map(|n| (n * sign).max(0)).sum() };
    u32::try_from(sum(1).max(sum(-1))).unwrap_or(u32::MAX)
}

/// The rows that leave and the rows that come between two versions.
#[must_use]
pub fn difference(before: &[DeckCard], after: &[DeckCard]) -> (Vec<DeckCard>, Vec<DeckCard>) {
    let more = |from: &[DeckCard], than: &[DeckCard]| {
        from.iter()
            .filter_map(|card| {
                let held = than
                    .iter()
                    .find(|c| c.name == card.name && c.section == card.section)
                    .map_or(0, |c| c.count);
                (card.count > held).then(|| DeckCard {
                    count: card.count - held,
                    ..card.clone()
                })
            })
            .collect::<Vec<_>>()
    };
    (more(before, after), more(after, before))
}

/// A list read out of text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// The deck's name, where the text gives one.
    pub name: Option<String>,
    /// Its rows, equal cards of one section joined.
    pub cards: Vec<DeckCard>,
}

/// Why a text is no list: the line (from 1) that could not be read, or none
/// for the whole (empty, or too long).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListFault {
    /// The line, from 1.
    pub line: Option<usize>,
}

/// Reads a pasted deck list: `4 Lightning Bolt`, `4x Lightning Bolt`, a
/// printing after the name (`(M11) 149`), section headings (`Commander`,
/// `Deck`, `Sideboard`), `CMD:` and `SB:` before a row, and comments
/// (`#`, `//`). A heading holds until the next one; an empty line changes
/// nothing, since exports use it differently.
///
/// # Errors
/// The first line that is no row, or an empty or oversized text.
pub fn parse(text: &str) -> Result<Parsed, ListFault> {
    if text.chars().count() > MAX_LIST_CHARS {
        return Err(ListFault { line: None });
    }
    let mut name = None;
    let mut section = Section::Main;
    let mut cards: Vec<DeckCard> = Vec::new();
    for (at, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}').trim();
        if let Some(comment) = line.strip_prefix('#').or_else(|| line.strip_prefix("//")) {
            if let Some(said) = labelled(comment, "name:") {
                name = Some(said);
            }
            continue;
        }
        if line.is_empty() || line.eq_ignore_ascii_case("about") {
            continue;
        }
        if cards.is_empty()
            && let Some(said) = labelled(line, "name ")
        {
            name = Some(said);
            continue;
        }
        if let Some(next) = heading(line) {
            section = next;
            continue;
        }
        let (own, row) = prefixed(line).map_or((section, line), |(own, row)| (own, row));
        let (count, card) = row_of(row).ok_or(ListFault { line: Some(at + 1) })?;
        if let Some(held) = cards
            .iter_mut()
            .find(|c| c.section == own && c.name == card)
        {
            held.count = held.count.saturating_add(count);
        } else {
            cards.push(DeckCard {
                count,
                name: card,
                section: own,
            });
        }
        if cards.len() > MAX_DECK_ROWS {
            return Err(ListFault { line: Some(at + 1) });
        }
    }
    if !valid_cards(&cards) {
        return Err(ListFault { line: None });
    }
    Ok(Parsed {
        name: name.filter(|name| valid_deck_name(name)),
        cards,
    })
}

/// A list as text that [`parse`] reads back: the commander, the deck and the
/// sideboard, each under its heading, one row a line.
#[must_use]
pub fn write(cards: &[DeckCard]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for (section, heading) in [
        (Section::Commander, "Commander"),
        (Section::Main, "Deck"),
        (Section::Side, "Sideboard"),
    ] {
        let mut rows = cards.iter().filter(|c| c.section == section).peekable();
        if rows.peek().is_none() {
            continue;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        let _ = writeln!(text, "{heading}");
        for card in rows {
            let _ = writeln!(text, "{} {}", card.count, card.name);
        }
    }
    text
}

/// What follows `label` (without case) at the start of `line`.
fn labelled(line: &str, label: &str) -> Option<String> {
    let line = line.trim();
    let head = line.get(..label.len())?;
    head.eq_ignore_ascii_case(label)
        .then(|| line[label.len()..].trim().to_owned())
        .filter(|said| !said.is_empty())
}

/// The section a heading opens, with or without a colon and a count in
/// brackets (`Sideboard (15)`).
fn heading(line: &str) -> Option<Section> {
    let word = line.split('(').next().unwrap_or(line);
    let word = word
        .trim()
        .trim_end_matches(':')
        .trim()
        .to_ascii_lowercase();
    match word.as_str() {
        "deck" | "main" | "main deck" | "maindeck" | "mainboard" => Some(Section::Main),
        "side" | "sideboard" => Some(Section::Side),
        "commander" | "commanders" => Some(Section::Commander),
        _ => None,
    }
}

/// A row that names its own section.
fn prefixed(line: &str) -> Option<(Section, &str)> {
    let (head, row) = line.split_once(':')?;
    match head.trim().to_ascii_lowercase().as_str() {
        "cmd" => Some((Section::Commander, row.trim())),
        "sb" => Some((Section::Side, row.trim())),
        _ => None,
    }
}

/// Copies and name of one row; a row without a number is one copy.
fn row_of(row: &str) -> Option<(u16, String)> {
    let digits = row.bytes().take_while(u8::is_ascii_digit).count();
    let (count, rest) = if digits == 0 {
        (1, row)
    } else {
        let rest = &row[digits..];
        let rest = rest.strip_prefix(['x', 'X']).unwrap_or(rest);
        // `1996 World Champion` is a card: a number needs a space after it.
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        (row[..digits].parse().ok()?, rest)
    };
    let name = single_spaces(without_printing(rest.trim()));
    ((1..=MAX_ROW_COUNT).contains(&count) && valid_card_name(&name)).then_some((count, name))
}

/// The name without the printing an export puts behind it: a set code in
/// round or square brackets, a collector number and a finish mark.
fn without_printing(name: &str) -> &str {
    let cut = name
        .char_indices()
        .filter(|&(at, c)| at > 0 && matches!(c, '(' | '['))
        .find(|&(at, c)| {
            let close = if c == '(' { ')' } else { ']' };
            name[at + 1..]
                .split_once(close)
                .is_some_and(|(code, _)| crate::assistant::valid_set(code))
        })
        .map_or(name.len(), |(at, _)| at);
    name[..cut].trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(count: u16, name: &str, section: Section) -> DeckCard {
        DeckCard {
            count,
            name: name.into(),
            section,
        }
    }

    #[test]
    fn exports_read_alike() {
        let arena = "About\nName Burn\n\nDeck\n4 Lightning Bolt (M11) 149\n16 Mountain\n\nSideboard\n2 Smash to Smithereens (ORI) 163";
        let baylee = "# name: Burn\n# format: standard\n4 Lightning Bolt\n16x Mountain\nSB: 2 Smash to Smithereens";
        for text in [arena, baylee] {
            assert_eq!(
                parse(text).unwrap(),
                Parsed {
                    name: Some("Burn".into()),
                    cards: vec![
                        card(4, "Lightning Bolt", Section::Main),
                        card(16, "Mountain", Section::Main),
                        card(2, "Smash to Smithereens", Section::Side),
                    ],
                },
                "{text}"
            );
        }
        let commander = parse("Commander (1)\nKrenko, Mob Boss\nMain Deck:\n1 Sol Ring [C21] 263\nCMD: 1 Tibalt // Other").unwrap();
        assert_eq!(
            commander.cards[0],
            card(1, "Krenko, Mob Boss", Section::Commander)
        );
        assert_eq!(commander.cards[1], card(1, "Sol Ring", Section::Main));
        assert_eq!(
            commander.cards[2],
            card(1, "Tibalt // Other", Section::Commander)
        );
        // A bracket that is no set code belongs to the name.
        assert_eq!(
            parse("1 Erase (Not the Urza's Legacy One)").unwrap().cards[0].name,
            "Erase (Not the Urza's Legacy One)"
        );
        // A page's no-break space is a space.
        assert_eq!(parse("1 Sol\u{A0}Ring").unwrap().cards[0].name, "Sol Ring");
        // Equal rows of one section are one row.
        assert_eq!(
            parse("2 Island\n3 Island").unwrap().cards,
            [card(5, "Island", Section::Main)]
        );
    }

    #[test]
    fn a_text_that_is_no_list_names_its_line() {
        assert_eq!(parse("4 Island\n999 Swamp").unwrap_err().line, Some(2));
        assert_eq!(parse("4 Island\n0 Swamp").unwrap_err().line, Some(2));
        assert_eq!(
            parse("4 Island\n1 Sol\u{200B} Ring").unwrap_err().line,
            Some(2),
            "a character nobody sees"
        );
        assert_eq!(parse("").unwrap_err().line, None);
        assert_eq!(parse("Deck\n# only a comment").unwrap_err().line, None);
        assert_eq!(parse(&"1 Island\n".repeat(5_000)).unwrap_err().line, None);
        // More copies than a list may hold.
        assert_eq!(
            parse("250 Island\n250 Swamp\n1 Forest").unwrap_err().line,
            None
        );
    }

    #[test]
    fn a_swap_moves_one_card() {
        let before = [
            card(4, "Shock", Section::Main),
            card(16, "Mountain", Section::Main),
        ];
        let after = [
            card(3, "Shock", Section::Main),
            card(1, "Opt", Section::Main),
            card(16, "Mountain", Section::Main),
        ];
        assert_eq!(moved(&before, &after), 1);
        assert_eq!(moved(&before, &before), 0);
        assert_eq!(moved(&before, &before[1..]), 4);
        let sided = [
            card(4, "Shock", Section::Side),
            card(16, "Mountain", Section::Main),
        ];
        assert_eq!(moved(&before, &sided), 4);
        assert_eq!(
            difference(&before, &after),
            (
                vec![card(1, "Shock", Section::Main)],
                vec![card(1, "Opt", Section::Main)]
            )
        );
    }

    #[test]
    fn a_stored_list_keeps_its_bounds() {
        assert!(valid_cards(&[card(1, "Island", Section::Main)]));
        for wrong in [
            vec![],
            vec![card(0, "Island", Section::Main)],
            vec![card(1, " Island", Section::Main)],
            vec![card(1, "Isl\nand", Section::Main)],
            vec![card(1, "Isl\u{200B}and", Section::Main)],
            vec![card(1, "Isl\u{200D}and", Section::Main)],
            vec![card(1, "\u{202E}Island", Section::Main)],
            vec![card(1, "Sol\u{A0}Ring", Section::Main)],
            vec![card(1, "Sol  Ring", Section::Main)],
            vec![
                card(1, "Island", Section::Main),
                card(2, "Island", Section::Main),
            ],
            vec![
                card(250, "Island", Section::Main),
                card(251, "Swamp", Section::Main),
            ],
        ] {
            assert!(!valid_cards(&wrong), "{wrong:?}");
        }
        assert!(valid_deck_name("Mono-Rot · Tempo"));
        assert!(
            !valid_deck_name(" x") && !valid_deck_name("") && !valid_deck_name(&"x".repeat(61))
        );
    }

    #[test]
    fn a_list_is_read_back_as_it_was_written() {
        let cards = vec![
            card(1, "Krenko, Mob Boss", Section::Commander),
            card(58, "Mountain", Section::Main),
            card(1, "Fire // Ice", Section::Main),
            card(1, "1996 World Champion", Section::Main),
            card(2, "Smash to Smithereens", Section::Side),
        ];
        let text = write(&cards);
        assert!(text.starts_with("Commander\n1 Krenko, Mob Boss\n\nDeck\n"));
        assert_eq!(parse(&text).unwrap().cards, cards);
        assert_eq!(write(&cards[1..2]), "Deck\n58 Mountain\n");
    }
}
