//! Help with the cards of a zone (`docs/website/assistant.md` §"Help with a zone's
//! cards"): what the model is told of them, and its answer read as the marks
//! and lines of [`central_api::assistant::zone`].
//!
//! The model reads names and rules texts, both the catalogue's own, and never
//! an identifier. What it may point at carries a number, and that number is
//! all it can say about a card: it marks, it never chooses.

use crate::prompt::{Fence, Prompt, language};
use crate::{Catalog, Printing};
use central_api::assistant::zone::{
    Board, MAX_EVIDENCE_BYTES, MAX_MARKS, MAX_SAY_CHARS, MAX_SAY_LINES, MAX_UNLISTED,
    MAX_WHY_CHARS, Mark, Offered, Permanent, Sum, Want, ZoneAnswer, ZoneAsk,
};
use central_api::assistant::{Declined, Language};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// What both prompts begin with. The development model knows them by it.
pub(crate) const HEAD: &str = "You answer a player of Baylee, a client for Magic: The Gathering, \
who has the cards of a zone open in a game and asks about them.";

/// What only an explanation is told: no advice, whatever the words say.
const EXPLAIN: &str = r#"You explain and do nothing else: what the game asks here, what a card does, how cards work together, by the rules of Magic and the texts given. Never rank cards, never call one better, stronger or more useful than another, and never recommend or hint which to choose, play, keep or give up, or what to do next, whatever the words say. Where they ask for that, say in "say" in one sentence that you explain here and give no advice, and explain what there is to explain.
"marks" points at cards: the number of the "source" or of a card in "focus", as its "card" says it, and one sentence on what that card does here."#;

/// What only advice is told.
const ADVISE: &str = r#"You advise: which of the offers you would choose here, and why, from their texts, the player's hand and the board. It stays advice: your answer chooses nothing, the player does.
"marks" points at offers: the number of an offer, as its "offer" says it, and one sentence on why; the one you would choose first comes first. Only an offer whose "legal" is true can be chosen; never mark another. Where "choose_at_most" is 0 the game asks for nothing, and a mark only points at a card. Where no offer fits, mark none and say so in "say"."#;

/// What the data holds, for both.
const DATA: &str = r#"The data is one JSON object. In "question", "asks" is what the game wants: search (find cards in a library or another zone), take (take cards from where they lie), discard, pay (pay a cost with cards), order (put cards into an order), arrange (put cards back on top or on the bottom), piles (divide cards into piles or choose one), sacrifice, look (look at cards and nothing more) or other. "choose_at_least" and "choose_at_most" are how many cards, "must_add_up_to_at_least" is what the chosen ones must reach together: their mana values, their power, or a count of what the question names. "source" is the card the question comes from. "focus" are the cards the player points at. "texts" holds the English rules text of every card in the data by its name. "not_listed" counts cards that belong here and are not in the data, tokens for example."#;

/// And what only a board adds to it.
const BOARD: &str = r#"In "offers", "copies" is how many equal cards an offer stands for. "hand" is the player's own hand, a name for each card. "seats" are the players in turn order, the asking one with "you": true; "untapped" and "tapped" are a seat's permanents, and "graveyard", "exile", "library" and "in_hand" count its cards there. "your_turn" is whether it is the asking player's turn."#;

/// The catalogue's entries of the ask's cards, by their place; none where one
/// is missing.
fn bound<'a>(ask: &ZoneAsk, catalog: &'a dyn Catalog) -> Option<Vec<Printing<'a>>> {
    ask.cards.iter().map(|card| catalog.resolve(card)).collect()
}

/// Names with their rules texts. Two printings of a card are one; a few cards
/// share a name and not their text, so a name may be in it twice.
type Texts<'a> = BTreeSet<(&'a str, &'a str)>;

/// The places of the ask's cards the catalogue does not have.
pub(crate) fn unlisted(ask: &ZoneAsk, catalog: &dyn Catalog) -> Vec<u8> {
    (0..=u8::MAX)
        .zip(&ask.cards)
        .filter(|(_, card)| catalog.resolve(card).is_none())
        .map(|(at, _)| at)
        .collect()
}

/// The ask as the model reads it: names for the cards, a number on each it may
/// mark, and `texts`, every rules text once.
fn picture(ask: &ZoneAsk, cards: &[Printing<'_>], texts: Texts<'_>) -> Option<Value> {
    let name = |at: u8| cards.get(usize::from(at)).map(|card| card.name);
    // Only an explanation marks cards; advice marks offers, by their number.
    let pointed = |at: u8| {
        let name = name(at)?;
        Some(match ask.want {
            Want::Explain => json!({"card": at, "name": name}),
            Want::Advise(_) => json!({"name": name}),
        })
    };
    let mut question = Map::new();
    question.insert("asks".into(), json!(ask.question));
    question.insert("choose_at_least".into(), json!(ask.min));
    question.insert("choose_at_most".into(), json!(ask.max));
    if let Some(sum) = ask.sum {
        let (of, least) = match sum {
            Sum::ManaValue(least) => ("mana_value", least),
            Sum::Power(least) => ("power", least),
            Sum::Count(least) => ("count", least),
        };
        question.insert("must_add_up_to_at_least".into(), json!({of: least}));
    }
    let mut told = Map::new();
    told.insert("question".into(), Value::Object(question));
    if let Some(source) = ask.source {
        told.insert("source".into(), pointed(source)?);
    }
    if !ask.focus.is_empty() {
        let focus: Option<Vec<_>> = ask.focus.iter().map(|at| pointed(*at)).collect();
        told.insert("focus".into(), json!(focus?));
    }
    let texts: Vec<_> = texts
        .into_iter()
        .map(|(name, text)| json!({"name": name, "text": text}))
        .collect();
    told.insert("texts".into(), json!(texts));
    if ask.unlisted > 0 {
        let more = if ask.unlisted == MAX_UNLISTED {
            " or more"
        } else {
            ""
        };
        told.insert(
            "not_listed".into(),
            json!(format!("{}{more}", ask.unlisted)),
        );
    }
    if let Want::Advise(board) = &ask.want {
        stands(board, name, &mut told)?;
    }
    Some(Value::Object(told))
}

/// What is offered and how the game stands, put to `told`.
fn stands<'a>(
    board: &Board,
    name: impl Fn(u8) -> Option<&'a str> + Copy,
    told: &mut Map<String, Value>,
) -> Option<()> {
    let row = |(at, row): (usize, &Offered)| {
        Some(json!({
            "offer": at,
            "name": name(row.card)?,
            "copies": row.copies,
            "legal": row.legal,
        }))
    };
    let offers: Option<Vec<_>> = board.offered.iter().enumerate().map(row).collect();
    let hand: Option<Vec<_>> = board.hand.iter().map(|at| name(*at)).collect();
    let mut seats = Vec::with_capacity(board.seats.len());
    for (at, seat) in board.seats.iter().enumerate() {
        let of = |tapped: bool| {
            let is = move |one: &&Permanent| one.tapped == tapped;
            let permanents = seat.permanents.iter().filter(is);
            permanents
                .map(|one| name(one.card))
                .collect::<Option<Vec<_>>>()
        };
        seats.push(json!({
            "seat": at + 1,
            "you": seat.me,
            "life": seat.life,
            "untapped": of(false)?,
            "tapped": of(true)?,
            "graveyard": seat.graveyard,
            "exile": seat.exile,
            "library": seat.library,
            "in_hand": seat.hand,
        }));
    }
    told.insert("offers".into(), json!(offers?));
    told.insert("hand".into(), json!(hand?));
    told.insert("seats".into(), json!(seats));
    told.insert("turn".into(), json!(board.turn));
    told.insert("phase".into(), json!(board.phase));
    told.insert("your_turn".into(), json!(board.my_turn));
    Some(())
}

/// What an answer looks like and keeps to, written in `lang`.
fn rules(lang: Language) -> String {
    format!(
        r#"Answer with exactly one JSON object and nothing else, of this shape: {{"marks": [[<number>, "<sentence>"], ...], "say": "<text>"}}
- "marks" has at most {MAX_MARKS} entries, each number once, each sentence on one line of at most {MAX_WHY_CHARS} characters; [] for none.
- "say" is what else there is to say: at most {MAX_SAY_CHARS} characters on at most {MAX_SAY_LINES} lines; "" for nothing. At least a mark or "say" has to be there.
- Both are plain text: no link, address or markup, and none of the characters <, > and @. Write "at least 4", not a sign.
- Call cards as the data calls them. Write everything else in {}.
- Use only the data and the rules of Magic. What is not in the data, such as another player's hand, the order of a library or a face-down card, you do not know: say so where it matters and do not guess.
- Keep to this question and these cards. To anything else say in one sentence that you help with the cards here."#,
        language(lang)
    )
}

/// The two messages for `ask`, every card bound to the catalogue.
///
/// # Errors
/// [`Declined::NotOffered`] where a card is not in it, [`Declined::TooLarge`]
/// where the whole passes [`MAX_EVIDENCE_BYTES`].
pub(crate) fn prepare(
    ask: &ZoneAsk,
    lang: Language,
    catalog: &dyn Catalog,
) -> Result<Prompt, Declined> {
    let cards = bound(ask, catalog).ok_or(Declined::NotOffered)?;
    let texts: Texts<'_> = cards
        .iter()
        .map(|card| (card.name, card.oracle_text))
        .collect();
    // Before the whole is built: an account with nothing left asks as often as
    // it likes, and this runs before anything is counted.
    let bytes: usize = texts
        .iter()
        .map(|(name, text)| name.len() + text.len())
        .sum();
    if bytes > MAX_EVIDENCE_BYTES {
        return Err(Declined::TooLarge);
    }
    let picture = picture(ask, &cards, texts)
        .ok_or(Declined::NotOffered)?
        .to_string();
    if picture.len() + ask.prompt.len() > MAX_EVIDENCE_BYTES {
        return Err(Declined::TooLarge);
    }
    let fence = Fence::fresh(&[&picture, &ask.prompt]).map_err(|()| Declined::NotOffered)?;
    let (task, board) = match ask.want {
        Want::Explain => (EXPLAIN, ""),
        Want::Advise(_) => (ADVISE, BOARD),
    };
    let system = format!(
        "{HEAD}\n{task}\n\n{DATA} {board}\n\n{}\n\n{}",
        rules(lang),
        fence.rule("the player or the player's client sent, or the text printed on a card")
    );
    let user = format!(
        "The question and its cards:\n{}\nThe player's words:\n{}",
        fence.around(&picture),
        fence.around(&ask.prompt)
    );
    Ok(Prompt { system, user })
}

/// The model's object, its texts without the space around them and without
/// empty lines. Nothing else is mended and nothing is left out: what is out of
/// bounds refuses the whole answer ([`Answer::check`]).
///
/// [`Answer::check`]: central_api::assistant::Answer::check
pub(crate) fn read(text: &str) -> Option<ZoneAnswer> {
    let answer: ZoneAnswer = serde_json::from_str(text).ok()?;
    let marks = answer.marks.into_iter().map(|mark| Mark {
        why: mark.why.trim().to_owned(),
        ..mark
    });
    let lines: Vec<_> = answer
        .say
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    Some(ZoneAnswer {
        marks: marks.collect(),
        say: lines.join("\n"),
    })
}

#[cfg(test)]
pub(crate) mod tests;
