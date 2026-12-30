//! An AI player's decks on its page (`docs/play/ai-setup.md` §11): each with
//! what the host's check says of it and whether matches may draw it, by
//! format; new ones from the ready-made decks, a pasted list or another
//! AI's deck (`add`); and one opened with its cards and its versions
//! (`edit`). Every change is a version, checked again before it is played.

use central_api::admin::ai::{AiAdmin, AiAdminAnswer, CheckState, DeckLine, DeckSource};
use central_api::ranked::Format;
use central_api::ranked::ai::list::DeckCard;
use central_api::ranked::ai::setup::MAX_DECKS;
use leptos::prelude::*;

use super::act::{Act, Place, Question, Step};
use super::one::One;
use super::{ask, count, format_name};
use crate::data::id_hex;
use crate::islands::admin::parts;
use crate::islands::chat::glyph;
use crate::words::{self, Lang};
use central_api::assistant::Section;

mod add;
mod edit;

pub(super) use add::Add;
pub(super) use edit::Edit;

/// What the check says of a version, as a pill.
fn check_pill(lang: Lang, check: &CheckState) -> AnyView {
    let (class, text) = match check {
        CheckState::Passed => ("pill ok", words::ai_check_passed(lang)),
        CheckState::Waiting => ("pill", words::ai_check_waiting(lang)),
        CheckState::Refused(_) => ("pill bad", words::ai_check_refused(lang)),
    };
    view! { <span class=class>{text}</span> }.into_any()
}

/// Why the host's check refused a version, line by line, as it said it: in
/// English, which the page says in its own language.
fn problems(lang: Lang, check: &CheckState) -> Option<AnyView> {
    let CheckState::Refused(problems) = check else {
        return None;
    };
    let lines = problems
        .iter()
        .map(|line| view! { <li>{line.clone()}</li> })
        .collect_view();
    Some(
        view! {
            <p class="meta">{words::ai_problems(lang)}</p>
            <ul class="ai-problems" lang="en">{lines}</ul>
        }
        .into_any(),
    )
}

/// The deck `source` names and its cards, or why they cannot be shown.
async fn cards_of(
    lang: Lang,
    format: Format,
    source: DeckSource,
) -> Result<Vec<DeckCard>, &'static str> {
    let request = match source {
        DeckSource::List { cards } => return Ok(cards),
        DeckSource::Template { source, key } => AiAdmin::Template {
            format,
            source,
            key,
        },
        DeckSource::Copy { deck } => AiAdmin::Deck { deck },
    };
    match ask(request).await {
        Ok(AiAdminAnswer::Template { template }) => Ok(template.cards),
        Ok(AiAdminAnswer::Deck { versions, .. }) => versions
            .into_iter()
            .next()
            .map(|newest| newest.cards)
            .ok_or(words::ai_deck_gone(lang)),
        Ok(_) => Err(words::ai_deck_gone(lang)),
        Err(_) => Err(words::ai_look_failed(lang)),
    }
}

/// The cards of a deck before it is taken, read as this is drawn.
pub(super) fn source_view(lang: Lang, format: Format, source: DeckSource) -> AnyView {
    if let DeckSource::List { cards } = &source {
        return cards_view(lang, cards);
    }
    let read = RwSignal::new(None::<Result<Vec<DeckCard>, &'static str>>);
    // Effects run in the browser only.
    Effect::new(move |_| {
        let source = source.clone();
        leptos::task::spawn_local(async move {
            let cards = cards_of(lang, format, source).await;
            let _ = read.try_set(Some(cards));
        });
    });
    let cards = move || match read.get() {
        None => {
            view! { <p class="meta" role="status">{words::account_loading(lang)}</p> }.into_any()
        }
        Some(Ok(cards)) => cards_view(lang, &cards),
        Some(Err(text)) => view! { <p class="error" role="alert">{text}</p> }.into_any(),
    };
    view! { <div>{cards}</div> }.into_any()
}

/// A list's cards, its sections one after another, in columns.
pub(super) fn cards_view(lang: Lang, cards: &[DeckCard]) -> AnyView {
    let part = |section: Section, title: &'static str| {
        let rows: Vec<_> = cards.iter().filter(|c| c.section == section).collect();
        if rows.is_empty() {
            return None;
        }
        let copies: u64 = rows.iter().map(|c| u64::from(c.count)).sum();
        let lines = rows
            .iter()
            .map(|card| {
                view! { <li><span class="num">{card.count}</span>" "<span lang="en">{card.name.clone()}</span></li> }
            })
            .collect_view();
        Some(view! {
            <p class="field-label">{title}" · "{words::number(lang, copies)}</p>
            <ul class="ai-cards">{lines}</ul>
        })
    };
    view! {
        <div class="ai-list">
            {part(Section::Commander, words::ai_section_commander(lang))}
            {part(Section::Main, words::ai_section_main(lang))}
            {part(Section::Side, words::ai_section_side(lang))}
        </div>
    }
    .into_any()
}

/// The decks of `format` that a match may draw now.
pub(super) fn drawn(decks: &[DeckLine], format: Format) -> usize {
    decks
        .iter()
        .filter(|deck| deck.format == format && deck.in_draw && deck.check == CheckState::Passed)
        .count()
}

impl One {
    /// A change of one deck.
    fn deck_act(self, deck: &DeckLine, request: AiAdmin, done: &'static str) -> Act {
        let lang = self.cx.lang;
        Act {
            at: Place::Deck(deck.id),
            requests: vec![Step::Ai(request)],
            question: None,
            action: words::ai_deck_save(lang),
            done,
            conflict: words::ai_deck_conflict(lang),
            from: format!("#ai-deck-{}", id_hex(&deck.id)),
        }
    }

    /// The switch of a deck: into the draw, or resting.
    fn rest(self, deck: &DeckLine) {
        let lang = self.cx.lang;
        let in_draw = !deck.in_draw;
        let request = AiAdmin::SetDeckInDraw {
            deck: deck.id,
            in_draw,
        };
        let done = if in_draw {
            words::ai_deck_in_done(lang)
        } else {
            words::ai_deck_out_done(lang)
        };
        self.acts.start(self.deck_act(deck, request, done));
    }

    /// "Remove": its question.
    fn take_deck(self, deck: &DeckLine) {
        let lang = self.cx.lang;
        let request = AiAdmin::RemoveDeck { deck: deck.id };
        self.acts.start(Act {
            question: Some(Question {
                title: words::ai_deck_remove_title(lang, &deck.name),
                text: words::ai_deck_remove_text(lang).to_owned(),
                danger: true,
            }),
            action: words::ai_remove(lang),
            ..self.deck_act(deck, request, words::ai_deck_removed(lang))
        });
    }
}

/// One deck: its name, its state, its switch, and opened its cards.
fn row(one: &One, deck: &DeckLine) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let id = deck.id;
    let hex = id_hex(&id);
    let heading = format!("ai-deck-{hex}");
    let switch = format!("ai-draw-{hex}");
    let by_model = deck.by_model.then(|| words::ai_deck_by_model(lang));
    let facts = [
        Some(words::ai_deck_cards(lang, u64::from(deck.copies))),
        Some(words::ai_deck_version(
            lang,
            &words::number(lang, u64::from(deck.version)),
        )),
        by_model.map(str::to_owned),
        (deck.reserve > 0).then(|| words::ai_deck_reserve(lang, u64::from(deck.reserve))),
        (deck.exchanges > 0).then(|| words::ai_deck_may(lang, u64::from(deck.exchanges))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let (rested, opened, removed) = (deck.clone(), deck.clone(), deck.clone());
    let open = Memo::new(move |_| one.edit.at() == Some(id));
    let editor = move || open.get().then(|| edit::view(&one));
    let waits = Memo::new(move |_| one.edit.waits(&id));
    view! {
        <li class="ai-deck">
            <div class="ai-deck-head">
                <div class="ai-deck-who">
                    <h4 id=heading.clone() tabindex="-1">{deck.name.clone()}</h4>
                    <p class="meta">{facts}</p>
                    <p class="notice" hidden=move || !waits.get()>{words::assistant_admin_unsaved(lang)}</p>
                </div>
                <p class="pills">{check_pill(lang, &deck.check)}</p>
                <div class="admin-switch ai-draw">
                    <div class="check">
                        // the page's answer moves it, not the press: it never shows what Central refused
                        <input id=switch.clone() type="checkbox" role="switch" prop:checked=deck.in_draw aria-describedby=heading.clone()
                            on:click=move |event| { event.prevent_default(); one.rest(&rested); } />
                        <label for=switch>{words::ai_deck_in_draw(lang)}</label>
                    </div>
                </div>
                <p class="ai-deck-acts">
                    <button type="button" class="button quiet button-sm" id=format!("ai-open-{hex}") aria-describedby=heading.clone()
                        aria-expanded=move || open.get().to_string() on:click=move |_| one.open_deck(&opened)>
                        {glyph::glyph(glyph::LAYERS)}<span>{words::ai_deck_open(lang)}</span></button>
                    <button type="button" class="button danger button-sm" aria-describedby=heading aria-label=words::ai_remove(lang) title=words::ai_remove(lang)
                        on:click=move |_| one.take_deck(&removed)>{glyph::glyph(glyph::TRASH_2)}</button>
                </p>
            </div>
            {problems(lang, &deck.check)}
            {editor}
            {one.acts.wrong(Place::Deck(id))}
            {one.acts.panel(Place::Deck(id))}
        </li>
    }
    .into_any()
}

/// A format's decks under its name, with how one of them is drawn.
fn group(one: &One, format: Format, decks: &[DeckLine]) -> Option<AnyView> {
    let lang = one.cx.lang;
    let held: Vec<_> = decks.iter().filter(|deck| deck.format == format).collect();
    if held.is_empty() {
        return None;
    }
    let drawn = drawn(decks, format);
    let said = match drawn {
        0 => words::ai_draw_none(lang).to_owned(),
        1 => words::ai_draw_one(lang).to_owned(),
        many => words::ai_draw_many(lang, &count(lang, many)),
    };
    let rows = held.iter().map(|deck| row(one, deck)).collect_view();
    Some(
        view! {
            <div class="ai-format" data-drawn=drawn.to_string()>
                <h3>{format_name(format)}</h3>
                <p class="meta">{said}</p>
                <ul class="ai-decks">{rows}</ul>
            </div>
        }
        .into_any(),
    )
}

/// The decks' card.
pub(super) fn section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let held = move || {
        one.held.with(|held| {
            let held = held.as_ref()?;
            let decks = &held.setup.decks;
            if decks.is_empty() {
                return Some(
                    view! { <p class="notice">{words::ai_decks_runner(lang)}</p> }.into_any(),
                );
            }
            // that none may be played yet is said once, at the page's head
            let groups = Format::ALL
                .into_iter()
                .map(|format| group(&one, format, decks))
                .collect_view();
            Some(groups.into_any())
        })
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-decks-title">
            {parts::head_with_help(lang, glyph::LAYERS, "ai-decks-title", words::ai_decks(lang),
                words::ai_decks_help(lang))}
            {held}
            {add::view(&one)}
        </section>
    }
    .into_any()
}

/// How many more decks of `format` the AI may hold.
fn room(decks: &[DeckLine], format: Format) -> usize {
    MAX_DECKS.saturating_sub(decks.iter().filter(|deck| deck.format == format).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn deck(format: Format, in_draw: bool, check: CheckState) -> DeckLine {
        DeckLine {
            id: [1; 16],
            format,
            name: "Inseln".into(),
            version: 1,
            copies: 60,
            in_draw,
            check,
            changed_at: 0,
            by_model: false,
            reserve: 0,
            exchanges: 0,
        }
    }

    /// Only a deck that passed and does not rest is drawn, and each format
    /// counts its own.
    #[test]
    fn a_match_draws_from_what_passed() {
        let decks = [
            deck(Format::Standard, true, CheckState::Passed),
            deck(Format::Standard, true, CheckState::Waiting),
            deck(Format::Standard, false, CheckState::Passed),
            deck(
                Format::Standard,
                true,
                CheckState::Refused(vec!["x".into()]),
            ),
            deck(Format::Commander, true, CheckState::Passed),
        ];
        assert_eq!(drawn(&decks, Format::Standard), 1);
        assert_eq!(drawn(&decks, Format::Commander), 1);
        assert_eq!(drawn(&decks, Format::Highlander), 0);
        assert_eq!(room(&decks, Format::Standard), MAX_DECKS - 4);
    }
}
