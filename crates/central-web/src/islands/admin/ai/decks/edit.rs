//! One deck opened: its cards as a list to change, and its versions, each
//! with who made it, what it moved, the model's reason where a model made
//! it, and the way back to it. A change is always a new version. What is
//! typed belongs to its deck: it stays when the deck is closed, when another
//! opens and when the page is read again.

use std::collections::BTreeMap;

use central_api::admin::ai::{AiAdmin, AiAdminAnswer, DeckLine, DeckVersion};
use central_api::ranked::Format;
use central_api::ranked::ai::AiKind;
use central_api::ranked::ai::list::{DeckCard, difference, parse, valid_deck_name, write};
use central_api::ranked::ai::setup::valid_reserve;
use leptos::prelude::*;

use super::super::act::Place;
use super::super::ask;
use super::super::one::One;
use super::super::over::{self, Over};
use super::add::list_area;
use super::{cards_view, check_pill, problems};
use crate::data::id_hex;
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

/// A deck as typed: its name and its list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Typed {
    pub(super) name: String,
    pub(super) text: String,
}

impl Typed {
    /// Whether both are kept as the same deck: one name, and the same cards
    /// in whatever order.
    fn same(&self, other: &Self) -> bool {
        self.name.trim() == other.name.trim()
            && (self.text == other.text
                || matches!((parse(&self.text), parse(&other.text)), (Ok(one), Ok(two)) if same(&one.cards, &two.cards)))
    }
}

/// The closed decks' forms in which something is typed, and each deck's
/// format.
type Kept = BTreeMap<[u8; 16], (Format, Over<Typed>)>;

/// The deck opened, if one is, and what is typed for each. All of it is
/// `Copy`.
#[derive(Clone, Copy)]
pub(in super::super) struct Edit {
    open: RwSignal<Option<DeckLine>>,
    versions: RwSignal<Versions>,
    /// The open deck's form.
    form: RwSignal<Over<Typed>>,
    /// The open deck's reserve, a list too.
    reserve: RwSignal<Over<String>>,
    kept: RwSignal<Kept>,
}

fn no_reserve() -> Over<String> {
    Over::new(0, String::new(), |one, other| one.trim() == other.trim())
}

fn empty() -> Over<Typed> {
    Over::new(0, Typed::default(), Typed::same)
}

impl Edit {
    pub(in super::super) fn new() -> Self {
        Edit {
            open: RwSignal::new(None),
            versions: RwSignal::new(Versions::Loading),
            form: RwSignal::new(empty()),
            reserve: RwSignal::new(no_reserve()),
            kept: RwSignal::new(BTreeMap::new()),
        }
    }

    /// The deck that stands open.
    pub(super) fn at(self) -> Option<[u8; 16]> {
        self.open.with(|deck| deck.as_ref().map(|deck| deck.id))
    }

    /// Whether something is typed for a deck that stands closed.
    pub(super) fn waits(self, deck: &[u8; 16]) -> bool {
        self.kept.with(|kept| kept.contains_key(deck))
    }

    /// Whether something is typed for any deck.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(in super::super) fn unsaved(self) -> bool {
        self.form.with_untracked(Over::unsaved) || !self.kept.with_untracked(BTreeMap::is_empty)
    }

    /// The open deck closes; what is typed for it is kept.
    fn close(self) {
        let form = self.form.get_untracked();
        if let Some(deck) = self.open.get_untracked()
            && form.unsaved()
        {
            self.kept.update(|kept| {
                kept.insert(deck.id, (deck.format, form));
            });
        }
        self.form.set(empty());
        self.open.set(None);
    }

    /// The decks were read again: the one opened as it is now, or closed with
    /// it gone. Answers what is typed for decks that others took away.
    pub(in super::super) fn follow(self, decks: &[DeckLine]) -> Vec<(Format, Typed)> {
        let here = |id: &[u8; 16]| decks.iter().find(|deck| deck.id == *id).cloned();
        if let Some(open) = self.open.get_untracked() {
            match here(&open.id) {
                Some(now) => self.open.set(Some(now)),
                None => self.close(),
            }
        }
        let mut lost = Vec::new();
        if self
            .kept
            .with_untracked(|kept| kept.keys().any(|id| here(id).is_none()))
        {
            self.kept.update(|kept| {
                kept.retain(|id, (format, form)| {
                    let stays = here(id).is_some();
                    if !stays {
                        lost.push((*format, form.typed.clone()));
                    }
                    stays
                });
            });
        }
        lost
    }

    /// The administrator removed the deck: what is typed for it goes too.
    pub(in super::super) fn forget(self, deck: &[u8; 16]) {
        if self.at_untracked() == Some(*deck) {
            self.form.set(empty());
            self.open.set(None);
        }
        if self.waits_untracked(deck) {
            self.kept.update(|kept| {
                kept.remove(deck);
            });
        }
    }

    fn at_untracked(self) -> Option<[u8; 16]> {
        self.open
            .with_untracked(|deck| deck.as_ref().map(|deck| deck.id))
    }

    fn waits_untracked(self, deck: &[u8; 16]) -> bool {
        self.kept.with_untracked(|kept| kept.contains_key(deck))
    }
}

impl One {
    /// "Cards": the deck opens under its row; the same press closes it.
    pub(super) fn open_deck(self, deck: &DeckLine) {
        if self.acts.busy() {
            return;
        }
        let edit = self.edit;
        let open = edit.at_untracked();
        edit.close();
        if open == Some(deck.id) {
            return;
        }
        let mut form = None;
        edit.kept.update(|kept| form = kept.remove(&deck.id));
        edit.form.set(form.map_or_else(empty, |(_, form)| form));
        edit.reserve.set(no_reserve());
        edit.versions.set(Versions::Loading);
        edit.open.set(Some(deck.clone()));
        self.read_deck();
    }

    /// Reads the open deck's versions. The one in force fills the form, or
    /// stands beside what is typed in it.
    pub(in super::super) fn read_deck(self) {
        let edit = self.edit;
        let lang = self.cx.lang;
        let Some(deck) = edit.open.get_untracked() else {
            return;
        };
        leptos::task::spawn_local(async move {
            let read = match ask(AiAdmin::Deck { deck: deck.id }).await {
                Ok(AiAdminAnswer::Deck { versions, reserve }) => {
                    let held = if reserve.is_empty() {
                        String::new()
                    } else {
                        write(&reserve)
                    };
                    edit.reserve.update(|form| form.read(deck.version, held));
                    Versions::Ready(versions)
                }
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
                .open
                .try_with_untracked(|open| open.as_ref().map(|open| open.id))
                != Some(Some(deck.id))
            {
                return;
            }
            if let Versions::Ready(versions) = &read
                && let Some(newest) = versions.first()
            {
                let held = Typed {
                    name: deck.name.clone(),
                    text: write(&newest.cards),
                };
                // the name and the cards were read one after the other: the
                // older of the two numbers is what a save rests on
                let at = deck.version.min(newest.version);
                edit.form.update(|form| form.read(at, held));
            }
            edit.versions.set(read);
        });
    }

    /// "Save as a new version".
    fn save_deck(self) {
        let lang = self.cx.lang;
        let edit = self.edit;
        let Some(deck) = edit.open.get_untracked() else {
            return;
        };
        let at = Place::Deck(deck.id);
        let form = edit.form.get_untracked();
        let name = form.typed.name.trim().to_owned();
        if !valid_deck_name(&name) {
            self.acts
                .refuse(at, words::ai_deck_name_invalid(lang), "#ai-deck-name");
            return;
        }
        let Ok(list) = parse(&form.typed.text) else {
            self.acts
                .refuse(at, words::ai_list_invalid(lang), "#ai-deck-list");
            return;
        };
        if !form.unsaved() {
            self.acts
                .refuse(at, words::ai_deck_same(lang), "#ai-deck-list");
            return;
        }
        let request = AiAdmin::ChangeDeck {
            deck: deck.id,
            base: form.at(),
            name,
            cards: list.cards,
        };
        self.acts
            .start(self.deck_act(&deck, request, words::ai_deck_saved(lang)));
    }

    /// The reserve's submit: what the deck's model may put in.
    fn save_reserve(self) {
        let lang = self.cx.lang;
        let Some(deck) = self.edit.open.get_untracked() else {
            return;
        };
        let text = self.edit.reserve.with_untracked(|form| form.typed.clone());
        let cards = if text.trim().is_empty() {
            Vec::new()
        } else {
            match parse(&text) {
                Ok(list) if valid_reserve(&list.cards) => list.cards,
                _ => {
                    self.acts.refuse(
                        Place::Deck(deck.id),
                        words::ai_list_invalid(lang),
                        "#ai-deck-reserve",
                    );
                    return;
                }
            }
        };
        let request = AiAdmin::SetReserve {
            deck: deck.id,
            cards,
        };
        self.acts
            .start(self.deck_act(&deck, request, words::ai_saved(lang)));
    }

    /// "Bring back": an older version, as a new one after `newest`.
    fn bring_back(self, newest: u32, version: u32) {
        let Some(deck) = self.edit.open.get_untracked() else {
            return;
        };
        let request = AiAdmin::RestoreDeck {
            deck: deck.id,
            base: newest,
            version,
        };
        let done = words::ai_deck_restored(self.cx.lang);
        self.acts.start(self.deck_act(&deck, request, done));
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

/// The version saved meanwhile: whose it is, its name and its cards.
fn newer_view(one: &One, form: &Over<Typed>) -> AnyView {
    let lang = one.cx.lang;
    let Some((_, held)) = form.newer() else {
        return ().into_any();
    };
    let newest = one.edit.versions.with_untracked(|versions| match versions {
        Versions::Ready(versions) => versions.first().cloned(),
        _ => None,
    });
    let line = newest.map(|newest| {
        let who = (newest.by, newest.by_model);
        over::version_line(lang, &one.cx.own, newest.version, newest.at, who)
    });
    let cards = parse(&held.text).map_or_else(|_| Vec::new(), |list| list.cards);
    let before = parse(&form.base().text).map_or_else(|_| Vec::new(), |list| list.cards);
    view! {
        {line}
        <p><strong>{held.name.clone()}</strong></p>
        {moves(&before, &cards)}
        {cards_view(lang, &cards)}
    }
    .into_any()
}

fn versions_view(one: &One, versions: &[DeckVersion]) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let newest = versions.first().map_or(0, |version| version.version);
    let kept = versions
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
            let back = view! {
                <button type="button" class="button quiet button-sm" on:click=move |_| one.bring_back(newest, number)>
                    {glyph::glyph(glyph::UNDO)}<span>{words::ai_bring_back(lang)}</span></button>
            }
            .into_any();
            over::Version {
                number,
                at: version.at,
                by: version.by,
                by_model: version.by_model,
                state: check_pill(lang, &version.check),
                back,
                body: view! { {change}{note}{problems(lang, &version.check)} }.into_any(),
            }
        })
        .collect();
    view! {
        <h5 class="field-label">{words::ai_versions(lang)}</h5>
        {over::versions(lang, &one.cx.own, kept)}
    }
    .into_any()
}

/// What the deck's model may put in: a list, or empty for the rules alone.
fn reserve_form(one: &One, at: Option<[u8; 16]>) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let form = one.edit.reserve;
    let idle = move || at.is_none_or(|at| one.acts.idle(Place::Deck(at)));
    view! {
        <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            one.save_reserve();
        }>
            <div class="field">
                <label for="ai-deck-reserve">{words::ai_reserve(lang)}</label>
                <textarea id="ai-deck-reserve" class="ai-text" rows="6" spellcheck="false" translate="no"
                    aria-describedby="ai-deck-reserve-hint"
                    on:input=move |ev| { let text = event_target_value(&ev); form.update(|f| f.typed = text); }
                    prop:value=move || form.with(|f| f.typed.clone())></textarea>
                <p class="hint" id="ai-deck-reserve-hint">{words::ai_reserve_hint(lang)}</p>
            </div>
            <p class="actions" hidden=move || !(idle() && form.with(Over::unsaved))>
                <button type="submit" class="button quiet">{glyph::glyph(glyph::SAVE)}<span>{words::ai_reserve_save(lang)}</span></button>
            </p>
        </form>
    }
    .into_any()
}

/// The deck opened, under its row.
pub(super) fn view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let edit = one.edit;
    let form = edit.form;
    let name = Labelled {
        id: "ai-deck-name",
        label: words::ai_deck_name(lang),
        hint: None,
        mark: glyph::PENCIL,
        auto: "off",
        max: "60",
    };
    let at = edit.open.get_untracked().map(|deck| deck.id);
    let idle = move || at.is_none_or(|at| one.acts.idle(Place::Deck(at))) && over::settled(form);
    let unsaved = Memo::new(move |_| form.with(Over::unsaved));
    let ready = Memo::new(move |_| edit.versions.with(|v| matches!(v, Versions::Ready(_))));
    let fields = move || {
        ready.get().then(|| {
            view! {
                <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                    event.prevent_default();
                    one.save_deck();
                }>
                    {field::labelled(lang, name, move || form.with(|f| f.typed.name.clone()), move |value| form.update(|f| f.typed.name = value))}
                    {list_area(lang, "ai-deck-list", move || form.with(|f| f.typed.text.clone()), move |value| form.update(|f| f.typed.text = value))}
                    {over::choice(lang, form, "#ai-deck-list", move |form| newer_view(&one, form))}
                    <p class="meta">{words::ai_deck_effect(lang)}</p>
                    <p class="actions" hidden=move || !idle()>
                        <button type="submit" class="button">{glyph::glyph(glyph::SAVE)}<span>{words::ai_deck_save(lang)}</span></button>
                        <button type="button" class="button quiet" hidden=move || !unsaved.get() on:click=move |_| {
                            form.update(Over::discard);
                            focus::after_render("#ai-deck-list");
                        }>{words::assistant_admin_discard(lang)}</button>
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
    let model = one.held.with_untracked(|held| {
        held.as_ref()
            .is_some_and(|held| held.player.settings.kind == AiKind::Model)
    });
    let reserve = move || (model && ready.get()).then(|| reserve_form(&one, at));
    view! { <div class="ai-editor">{fields}{reserve}{below}</div> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::admin::ai::CheckState;

    fn typed(name: &str, text: &str) -> Typed {
        Typed {
            name: name.into(),
            text: text.into(),
        }
    }

    #[test]
    fn a_list_in_another_order_is_the_same_deck() {
        let one = typed("Inseln", "4 Opt\n56 Island");
        assert!(one.same(&typed(" Inseln ", "56 Island\n4 Opt")));
        assert!(!one.same(&typed("Inseln", "57 Island\n3 Opt")));
        assert!(!one.same(&typed("Inseln", "56 Island")));
        assert!(!one.same(&typed("Andere", "4 Opt\n56 Island")));
        // a list that cannot be read is another one until it is the same text
        let broken = typed("Inseln", "x");
        assert!(!broken.same(&one) && broken.same(&broken.clone()));
    }

    fn line(id: u8, version: u32) -> DeckLine {
        DeckLine {
            id: [id; 16],
            format: Format::Standard,
            name: "Inseln".into(),
            version,
            copies: 60,
            in_draw: true,
            check: CheckState::Passed,
            changed_at: 0,
            by_model: false,
            reserve: 0,
            exchanges: 0,
        }
    }

    /// What is typed for a deck outlives its closing and every read of the
    /// page, and is handed on when another administrator removed the deck.
    #[test]
    fn what_is_typed_for_a_deck_is_never_dropped() {
        let owner = Owner::new();
        owner.set();
        let edit = Edit::new();
        let mine = typed("Inseln", "59 Island\n1 Opt");
        edit.open.set(Some(line(1, 1)));
        edit.form
            .update(|form| form.read(1, typed("Inseln", "60 Island")));
        edit.form.update(|form| form.typed = mine.clone());
        // another deck's switch, and a version of this one saved meanwhile
        assert_eq!(edit.follow(&[line(1, 2), line(2, 1)]), []);
        edit.form
            .update(|form| form.read(2, typed("Inseln", "60 Swamp")));
        edit.form.with_untracked(|form| {
            assert_eq!((&form.typed, form.at()), (&mine, 1));
            assert_eq!(form.newer().map(|(at, _)| *at), Some(2));
        });
        edit.close();
        assert!(edit.unsaved() && edit.waits_untracked(&[1; 16]));
        assert_eq!(edit.follow(&[line(1, 2)]), []);
        assert_eq!(edit.follow(&[line(2, 1)]), [(Format::Standard, mine)]);
        assert!(!edit.unsaved());
    }
}
