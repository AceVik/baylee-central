//! One deck opened: its cards as a list to change, and its versions, each
//! with who made it, what it moved, the model's reason where a model made
//! it, and the way back to it. A change is always a new version.

use central_api::admin::ai::{AiAdmin, AiAdminAnswer, DeckLine, DeckVersion};
use central_api::ranked::ai::list::{DeckCard, difference, parse, valid_deck_name, write};
use leptos::prelude::*;

use super::super::act::{Act, Place, Step};
use super::super::one::One;
use super::super::{ask, author};
use super::add::list_area;
use super::{check_pill, problems};
use crate::data::id_hex;
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::words;

/// The versions of the deck opened.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Versions {
    Loading,
    Ready(Vec<DeckVersion>),
    Failed(&'static str),
}

/// The deck opened, if one is. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(in super::super) struct Edit {
    deck: RwSignal<Option<DeckLine>>,
    versions: RwSignal<Versions>,
    name: RwSignal<String>,
    text: RwSignal<String>,
}

impl Edit {
    pub(in super::super) fn new() -> Self {
        Edit {
            deck: RwSignal::new(None),
            versions: RwSignal::new(Versions::Loading),
            name: RwSignal::new(String::new()),
            text: RwSignal::new(String::new()),
        }
    }

    /// The deck that stands open.
    pub(super) fn at(self) -> Option<[u8; 16]> {
        self.deck.with(|deck| deck.as_ref().map(|deck| deck.id))
    }

    pub(super) fn close(self) {
        self.deck.set(None);
    }

    /// The decks were read again: the one opened as it is now, or closed
    /// with it gone.
    pub(in super::super) fn follow(self, decks: &[DeckLine]) {
        let Some(open) = self
            .deck
            .with_untracked(|deck| deck.as_ref().map(|deck| deck.id))
        else {
            return;
        };
        self.deck
            .set(decks.iter().find(|deck| deck.id == open).cloned());
    }
}

impl One {
    /// "Cards": the deck opens under its row; the same press closes it.
    pub(super) fn open_deck(self, deck: &DeckLine) {
        if self.acts.busy() {
            return;
        }
        let edit = self.edit;
        if edit
            .deck
            .with_untracked(|open| open.as_ref().is_some_and(|open| open.id == deck.id))
        {
            edit.close();
            return;
        }
        edit.name.set(deck.name.clone());
        edit.text.set(String::new());
        edit.versions.set(Versions::Loading);
        edit.deck.set(Some(deck.clone()));
        self.read_deck();
    }

    /// Reads the open deck's versions, and puts the one in force into the
    /// list: after a change that was made, or as it opens.
    pub(in super::super) fn read_deck(self) {
        let edit = self.edit;
        let lang = self.cx.lang;
        let Some(deck) = edit.deck.get_untracked() else {
            return;
        };
        leptos::task::spawn_local(async move {
            let read = match ask(AiAdmin::Deck { deck: deck.id }).await {
                Ok(AiAdminAnswer::Deck { versions }) => Versions::Ready(versions),
                Ok(_) => Versions::Failed(words::ai_deck_gone(lang)),
                Err(unread) => {
                    match self
                        .cx
                        .unread_text(unread, problem_text(lang, Problem::Failed))
                    {
                        Some(text) => Versions::Failed(text),
                        None => return,
                    }
                }
            };
            // another deck may be open by now
            if edit
                .deck
                .try_with_untracked(|open| open.as_ref().map(|open| open.id))
                != Some(Some(deck.id))
            {
                return;
            }
            if let Versions::Ready(versions) = &read
                && let Some(newest) = versions.first()
            {
                edit.text.set(write(&newest.cards));
            }
            edit.versions.set(read);
        });
    }

    /// The version in force of the deck opened, as last read.
    fn newest(self) -> Option<DeckVersion> {
        self.edit
            .versions
            .with_untracked(|versions| match versions {
                Versions::Ready(versions) => versions.first().cloned(),
                _ => None,
            })
    }

    /// "Save as a new version".
    fn save_deck(self) {
        let lang = self.cx.lang;
        let edit = self.edit;
        let (Some(deck), Some(newest)) = (edit.deck.get_untracked(), self.newest()) else {
            return;
        };
        let at = Place::Deck(deck.id);
        let name = edit.name.get_untracked().trim().to_owned();
        if !valid_deck_name(&name) {
            self.acts
                .refuse(at, words::ai_deck_name_invalid(lang), "#ai-deck-name");
            return;
        }
        let Ok(list) = parse(&edit.text.get_untracked()) else {
            self.acts
                .refuse(at, words::ai_list_invalid(lang), "#ai-deck-list");
            return;
        };
        if name == deck.name && same(&list.cards, &newest.cards) {
            self.acts
                .refuse(at, words::ai_deck_same(lang), "#ai-deck-list");
            return;
        }
        self.acts.start(self.version_act(
            &deck,
            AiAdmin::ChangeDeck {
                deck: deck.id,
                base: newest.version,
                name,
                cards: list.cards,
            },
            words::ai_deck_saved(lang),
        ));
    }

    /// "Bring back": an older version, as a new one.
    fn bring_back(self, version: u32) {
        let (Some(deck), Some(newest)) = (self.edit.deck.get_untracked(), self.newest()) else {
            return;
        };
        self.acts.start(self.version_act(
            &deck,
            AiAdmin::RestoreDeck {
                deck: deck.id,
                base: newest.version,
                version,
            },
            words::ai_deck_restored(self.cx.lang),
        ));
    }

    fn version_act(self, deck: &DeckLine, request: AiAdmin, done: &'static str) -> Act {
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
}

/// Whether two lists hold the same cards, in whatever order.
fn same(one: &[DeckCard], other: &[DeckCard]) -> bool {
    let (gone, come) = difference(one, other);
    gone.is_empty() && come.is_empty()
}

/// What a version moved against the one before: "−4 Shock", "+4 Opt".
fn moves(before: &[DeckCard], after: &[DeckCard]) -> AnyView {
    let (gone, come) = difference(before, after);
    let line = |sign: &'static str, class: &'static str, card: DeckCard| {
        view! {
            <li class=class><span class="num">{sign}{card.count}</span>" "<span lang="en">{card.name}</span></li>
        }
    };
    let gone = gone
        .into_iter()
        .map(|card| line("−", "ai-gone", card))
        .collect_view();
    let come = come
        .into_iter()
        .map(|card| line("+", "ai-come", card))
        .collect_view();
    view! { <ul class="ai-moves">{gone}{come}</ul> }.into_any()
}

fn versions_view(one: &One, versions: &[DeckVersion]) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let own = one.cx.own;
    let items = versions
        .iter()
        .enumerate()
        .map(|(at, version)| {
            let number = version.version;
            let change = versions
                .get(at + 1)
                .map(|before| moves(&before.cards, &version.cards));
            // a text the model wrote: shown as it is, never followed
            let note = version
                .note
                .clone()
                .map(|note| view! { <blockquote class="ai-note">{note}</blockquote> });
            let act = if at == 0 {
                view! { <span class="pill">{words::ai_in_force(lang)}</span> }.into_any()
            } else {
                view! {
                    <button type="button" class="button quiet button-sm" on:click=move |_| one.bring_back(number)>
                        {glyph::glyph(glyph::UNDO)}<span>{words::ai_bring_back(lang)}</span></button>
                }
                .into_any()
            };
            view! {
                <li class="ai-version">
                    <div class="ai-version-head">
                        <p><strong>{words::ai_deck_version(lang, &words::number(lang, u64::from(number)))}</strong>
                            <span class="meta">" · "{when(lang, version.at)}" · "{author(lang, &own, version.by, version.by_model)}</span></p>
                        {check_pill(lang, &version.check)}
                        {act}
                    </div>
                    {change}
                    {note}
                    {problems(&version.check)}
                </li>
            }
        })
        .collect_view();
    view! {
        <h5 class="field-label">{words::ai_versions(lang)}</h5>
        <ol class="ai-versions" reversed=true>{items}</ol>
    }
    .into_any()
}

/// The deck opened, under its row.
pub(super) fn view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let edit = one.edit;
    let name = Labelled {
        id: "ai-deck-name",
        label: words::ai_deck_name(lang),
        hint: None,
        mark: glyph::PENCIL,
        auto: "off",
        max: "60",
    };
    let at = edit.deck.get_untracked().map(|deck| deck.id);
    let idle = move || at.is_none_or(|at| one.acts.idle(Place::Deck(at)));
    let ready = Memo::new(move |_| edit.versions.with(|v| matches!(v, Versions::Ready(_))));
    let form = move || {
        ready.get().then(|| {
            view! {
                <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                    event.prevent_default();
                    one.save_deck();
                }>
                    {field::labelled(lang, name, move || edit.name.get(), move |value| edit.name.set(value))}
                    {list_area(lang, "ai-deck-list", edit.text)}
                    <p class="actions" hidden=move || !idle()>
                        <button type="submit" class="button">{glyph::glyph(glyph::SAVE)}<span>{words::ai_deck_save(lang)}</span></button>
                        <button type="button" class="button quiet" on:click=move |_| {
                            edit.close();
                            if let Some(at) = at {
                                focus::after_render(format!("#ai-open-{}", id_hex(&at)));
                            }
                        }>{words::ai_close(lang)}</button>
                    </p>
                </form>
            }
        })
    };
    let below = move || match edit.versions.get() {
        Versions::Loading => {
            view! { <p class="meta" role="status">{words::account_loading(lang)}</p> }.into_any()
        }
        Versions::Failed(text) => view! { <p class="error" role="alert">{text}</p> }.into_any(),
        Versions::Ready(versions) => versions_view(&one, &versions),
    };
    view! { <div class="ai-editor">{form}{below}</div> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::assistant::Section;

    #[test]
    fn a_list_in_another_order_is_the_same_deck() {
        let card = |count, name: &str| DeckCard {
            count,
            name: name.into(),
            section: Section::Main,
        };
        let one = [card(4, "Opt"), card(56, "Island")];
        assert!(same(&one, &[card(56, "Island"), card(4, "Opt")]));
        assert!(!same(&one, &[card(57, "Island"), card(3, "Opt")]));
        assert!(!same(&one, &[card(56, "Island")]));
    }
}
