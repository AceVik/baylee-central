//! The form that gives an AI player more decks: the ready-made ones as one
//! tidy selection, several at a press; a pasted list; or another AI's deck.
//! Each becomes a deck of its own, which the runner checks before a match
//! draws it.

use std::collections::BTreeSet;

use central_api::admin::ai::{AiAdmin, DeckSource, NewDeck, TemplateLine};
use central_api::ranked::Format;
use central_api::ranked::ai::list::{ListFault, MAX_LIST_CHARS, Parsed, parse, valid_deck_name};
use central_api::ranked::ai::setup::TemplateSource;
use leptos::prelude::*;

use super::super::act::{Act, Place, Step};
use super::super::one::One;
use super::super::{chips, count, format_chips, format_name};
use super::edit::Typed;
use super::{room, source_view};
use crate::data::{id_from_hex, id_hex};
use crate::islands::chat::glyph;
use crate::islands::choice::{self, Choice, Chooser};
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::words::{self, Lang};

/// Where new decks come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Ready,
    List,
    Other,
}

/// A ready-made deck, by where it comes from and its key.
type Picked = (TemplateSource, String);

/// The form as it stands. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(in super::super) struct Add {
    open: RwSignal<bool>,
    format: RwSignal<Format>,
    from: RwSignal<Origin>,
    picked: RwSignal<BTreeSet<Picked>>,
    /// What the ready-made decks are searched for.
    find: RwSignal<String>,
    /// The ready-made deck looked at.
    look: RwSignal<Option<Picked>>,
    name: RwSignal<String>,
    text: RwSignal<String>,
    /// Another AI's deck, its id in hex.
    other: RwSignal<String>,
}

impl Add {
    pub(in super::super) fn new() -> Self {
        Add {
            open: RwSignal::new(false),
            format: RwSignal::new(Format::Standard),
            from: RwSignal::new(Origin::Ready),
            picked: RwSignal::new(BTreeSet::new()),
            find: RwSignal::new(String::new()),
            look: RwSignal::new(None),
            name: RwSignal::new(String::new()),
            text: RwSignal::new(String::new()),
            other: RwSignal::new(String::new()),
        }
    }

    /// The decks were added: the form is closed and empty.
    pub(in super::super) fn done(self) {
        self.open.set(false);
        self.clear();
    }

    /// What was typed for a deck that is gone meanwhile stands here as a new
    /// list, under one that is being typed already.
    pub(in super::super) fn take_over(self, format: Format, typed: Typed) {
        let held = self.text.get_untracked();
        if held.trim().is_empty() {
            self.format.set(format);
            self.name.set(typed.name);
            self.text.set(typed.text);
        } else {
            self.text
                .set(format!("{}\n\n{}", held.trim_end(), typed.text));
        }
        self.from.set(Origin::List);
        self.open.set(true);
    }

    /// Whether a list is typed that is not added yet.
    #[cfg(target_arch = "wasm32")]
    pub(in super::super) fn unsaved(self) -> bool {
        self.open.get_untracked() && self.text.with_untracked(|text| !text.trim().is_empty())
    }

    /// Nothing is picked any more; what was typed stays.
    pub(in super::super) fn unpick(self) {
        self.picked.set(BTreeSet::new());
    }

    fn clear(self) {
        self.picked.set(BTreeSet::new());
        self.find.set(String::new());
        self.look.set(None);
        self.name.set(String::new());
        self.text.set(String::new());
        self.other.set(String::new());
    }

    /// The decks the form asks for; else the words that say why not and the
    /// field they belong to.
    fn decks(self, lang: Lang) -> Result<Vec<NewDeck>, (&'static str, &'static str)> {
        let format = self.format.get_untracked();
        match self.from.get_untracked() {
            Origin::Ready => {
                let decks: Vec<_> = self
                    .picked
                    .get_untracked()
                    .into_iter()
                    .map(|(source, key)| NewDeck {
                        format,
                        name: None,
                        source: DeckSource::Template { source, key },
                    })
                    .collect();
                if decks.is_empty() {
                    return Err((words::ai_pick_none(lang), "#ai-add-ready"));
                }
                Ok(decks)
            }
            Origin::List => {
                let list = parse(&self.text.get_untracked())
                    .map_err(|_| (words::ai_list_invalid(lang), "#ai-add-list"))?;
                let typed = self.name.get_untracked().trim().to_owned();
                let name = if typed.is_empty() {
                    list.name.unwrap_or_default()
                } else {
                    typed
                };
                if !valid_deck_name(&name) {
                    return Err((words::ai_deck_name_invalid(lang), "#ai-add-name"));
                }
                Ok(vec![NewDeck {
                    format,
                    name: Some(name),
                    source: DeckSource::List { cards: list.cards },
                }])
            }
            Origin::Other => {
                let deck = id_from_hex(&self.other.get_untracked())
                    .ok_or((words::ai_pick_none(lang), "#ai-add-other"))?;
                Ok(vec![NewDeck {
                    format,
                    name: None,
                    source: DeckSource::Copy { deck },
                }])
            }
        }
    }
}

/// What a list typed reads as: its cards counted, or the line that could
/// not be read. Empty while nothing is typed.
pub(super) fn reads(lang: Lang, text: &str) -> Option<Result<String, String>> {
    if text.trim().is_empty() {
        return None;
    }
    Some(match parse(text) {
        Ok(Parsed { cards, .. }) => {
            let of = |main: bool| -> u64 {
                cards
                    .iter()
                    .filter(|card| (card.section != central_api::assistant::Section::Side) == main)
                    .map(|card| u64::from(card.count))
                    .sum()
            };
            Ok(words::ai_list_reads(
                lang,
                &words::number(lang, of(true)),
                &words::number(lang, of(false)),
            ))
        }
        Err(ListFault { line: Some(line) }) => Err(words::ai_list_line(lang, &count(lang, line))),
        Err(ListFault { line: None }) => Err(words::ai_list_whole(lang).to_owned()),
    })
}

/// A list's text area, and under it what it reads as.
pub(super) fn list_area(
    lang: Lang,
    id: &'static str,
    text: impl Fn() -> String + Copy + Send + Sync + 'static,
    put: impl Fn(String) + 'static,
) -> AnyView {
    let hint = format!("{id}-hint");
    let said = format!("{id}-said");
    let described = format!("{said} {hint}");
    view! {
        <div class="field">
            <label for=id>{words::ai_list(lang)}{field::help(lang, hint, words::ai_list(lang), words::ai_list_hint(lang))}</label>
            <textarea id=id class="ai-text" rows="12" maxlength=MAX_LIST_CHARS.to_string() spellcheck="false" autocomplete="off" autocapitalize="none"
                aria-describedby=described placeholder="4 Island" translate="no"
                on:input=move |ev| put(event_target_value(&ev)) prop:value=text></textarea>
            <p class="hint ai-said" id=said aria-live="polite">
                {move || match reads(lang, &text()) {
                    Some(Ok(said)) => said.into_any(),
                    Some(Err(said)) => view! { <span class="error">{said}</span> }.into_any(),
                    None => ().into_any(),
                }}
            </p>
        </div>
    }
    .into_any()
}

impl One {
    /// The form's submit: every deck asked for, one request each.
    fn add_decks(self) {
        let lang = self.cx.lang;
        let decks = match self.add.decks(lang) {
            Ok(decks) => decks,
            Err((text, at)) => {
                self.acts.refuse(Place::AddDeck, text, at);
                return;
            }
        };
        let format = self.add.format.get_untracked();
        let room = self.held.with_untracked(|held| {
            held.as_ref()
                .map_or(0, |held| room(&held.setup.decks, format))
        });
        if decks.len() > room {
            self.acts
                .refuse(Place::AddDeck, words::ai_deck_full(lang), "#ai-submit-add");
            return;
        }
        let done = if decks.len() == 1 {
            words::ai_deck_added(lang)
        } else {
            words::ai_decks_added(lang)
        };
        self.acts.start(Act {
            at: Place::AddDeck,
            requests: decks
                .into_iter()
                .map(|deck| {
                    Step::Ai(AiAdmin::AddDeck {
                        account: self.id,
                        deck,
                    })
                })
                .collect(),
            question: None,
            action: words::ai_deck_add(lang),
            done,
            conflict: words::ai_deck_full(lang),
            from: "#ai-submit-add".to_owned(),
        });
    }

    /// A ready-made deck to look at; the same press closes it.
    fn look(self, picked: &Picked) {
        self.add.look.update(|look| {
            *look = (look.as_ref() != Some(picked)).then(|| picked.clone());
        });
    }
}

/// Whether a ready-made deck is among those searched for: every word typed
/// is in its name, or it is picked already and stays in sight.
fn found(deck: &TemplateLine, find: &str, picked: &BTreeSet<Picked>) -> bool {
    let name = deck.name.to_lowercase();
    find.to_lowercase()
        .split_whitespace()
        .all(|word| name.contains(word))
        || picked.contains(&(deck.source, deck.key.clone()))
}

/// The ready-made decks of one source, as boxes to tick.
fn ready(one: &One, title: &'static str, decks: Vec<TemplateLine>) -> Option<AnyView> {
    if decks.is_empty() {
        return None;
    }
    let one = *one;
    let lang = one.cx.lang;
    let boxes = decks
        .into_iter()
        .map(|deck| {
            let key: Picked = (deck.source, deck.key.clone());
            let id = format!("ai-pick-{}-{}", deck.source.as_str(), deck.key);
            let (held, looked, shown) = (key.clone(), key.clone(), key.clone());
            let open = move || one.add.look.with(|look| look.as_ref() == Some(&shown));
            let name = deck.name.clone();
            view! {
                <li class="ai-pick">
                    <div class="check">
                        <input id=id.clone() type="checkbox"
                            prop:checked=move || one.add.picked.with(|picked| picked.contains(&held))
                            on:change=move |ev| {
                                let on = event_target_checked(&ev);
                                one.add.picked.update(|picked| {
                                    if on { picked.insert(key.clone()); } else { picked.remove(&key); }
                                });
                            } />
                        <label for=id lang="en">{deck.name}</label>
                    </div>
                    <button type="button" class="button quiet button-sm" aria-expanded=move || open().to_string()
                        aria-label=words::ai_look(lang, &name) title=words::ai_look(lang, &name)
                        on:click=move |_| one.look(&looked)>{glyph::glyph(glyph::EYE)}</button>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <p class="field-label">{title}</p>
            <ul class="ai-picks">{boxes}</ul>
        }
        .into_any(),
    )
}

/// The selection of ready-made decks for the format chosen.
fn ready_view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let list = move || {
        let format = one.add.format.get();
        let find = one.add.find.get();
        // read once: a tick alone draws nothing anew
        let picked = one.add.picked.get_untracked();
        let of = |source: TemplateSource| {
            one.held.with(|held| {
                held.as_ref().map_or_else(Vec::new, |held| {
                    held.templates
                        .iter()
                        .filter(|deck| {
                            deck.format == format
                                && deck.source == source
                                && found(deck, &find, &picked)
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        };
        let (house, templates) = (of(TemplateSource::House), of(TemplateSource::Template));
        if house.is_empty() && templates.is_empty() {
            let text = if find.trim().is_empty() {
                words::ai_ready_none(lang, format_name(format))
            } else {
                words::ai_find_none(lang).to_owned()
            };
            return view! { <p class="meta" role="status">{text}</p> }.into_any();
        }
        view! {
            {ready(&one, words::ai_ready_house(lang), house)}
            {ready(&one, words::ai_ready_templates(lang), templates)}
        }
        .into_any()
    };
    let look = move || {
        one.add.look.get().map(|(source, key)| {
            let format = one.add.format.get_untracked();
            source_view(lang, format, DeckSource::Template { source, key })
        })
    };
    let search = Labelled {
        id: "ai-add-find",
        label: words::ai_find(lang),
        hint: None,
        mark: glyph::SEARCH,
        auto: "off",
        max: "60",
    };
    let add = one.add;
    view! {
        <div id="ai-add-ready" tabindex="-1" class="ai-ready">
            {field::labelled(lang, search, move || add.find.get(), move |value| add.find.set(value))}
            <div class="ai-ready-list">{list}</div>
            {look}
        </div>
    }
    .into_any()
}

/// A pasted list: its name and its cards.
fn list_view(one: &One) -> AnyView {
    let lang = one.cx.lang;
    let add = one.add;
    let name = Labelled {
        id: "ai-add-name",
        label: words::ai_deck_name(lang),
        hint: Some(words::ai_deck_name_hint(lang)),
        mark: glyph::PENCIL,
        auto: "off",
        max: "60",
    };
    view! {
        {field::labelled(lang, name, move || add.name.get(), move |value| add.name.set(value))}
        {list_area(lang, "ai-add-list", move || add.text.get(), move |value| add.text.set(value))}
    }
    .into_any()
}

/// Another AI's deck of the format chosen.
fn other_view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let list = move || {
        let format = one.add.format.get();
        let choices: Vec<Choice> = one.held.with(|held| {
            held.as_ref().map_or_else(Vec::new, |held| {
                held.others
                    .iter()
                    .filter(|other| other.format == format)
                    .map(|other| Choice {
                        value: id_hex(&other.deck).into(),
                        label: format!("{} · {}", other.ai, other.name).into(),
                        mark: glyph::BOT,
                    })
                    .collect()
            })
        });
        if choices.is_empty() {
            return view! { <p class="meta">{words::ai_other_none(lang, format_name(format))}</p> }
                .into_any();
        }
        let what = Chooser {
            id: "ai-add-other".into(),
            label: words::ai_other_deck(lang),
            hint: Some(words::ai_other_hint(lang)),
        };
        choice::field(
            lang,
            what,
            choices,
            move || one.add.other.get(),
            move |value| one.add.other.set(value),
        )
    };
    view! { <div>{list}</div> }.into_any()
}

/// "Add decks": the button, and pressed the form.
pub(super) fn view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let add = one.add;
    let of_format = move |format| {
        if add.format.get_untracked() != format {
            add.format.set(format);
            add.picked.set(BTreeSet::new());
            add.look.set(None);
            add.other.set(String::new());
        }
    };
    let from = [
        (Origin::Ready, words::ai_from_ready(lang)),
        (Origin::List, words::ai_from_list(lang)),
        (Origin::Other, words::ai_from_other(lang)),
    ];
    let body = move || match add.from.get() {
        Origin::Ready => ready_view(&one),
        Origin::List => list_view(&one),
        Origin::Other => other_view(&one),
    };
    let close = move |_| {
        if !one.acts.busy() {
            add.done();
            focus::after_render("#ai-add");
        }
    };
    let submit = move || {
        let picked = add.picked.with(BTreeSet::len);
        if add.from.get() == Origin::Ready && picked > 1 {
            words::ai_decks_add(lang, &count(lang, picked))
        } else {
            words::ai_deck_add(lang).to_owned()
        }
    };
    let form = view! {
            <form class="form ai-edit" method="post" novalidate=true aria-labelledby="ai-add-title"
                on:submit=move |event: leptos::ev::SubmitEvent| {
                    event.prevent_default();
                    one.add_decks();
                }>
                <h3 id="ai-add-title" tabindex="-1">{words::ai_add_title(lang)}</h3>
                {format_chips(lang, add.format, of_format)}
                {chips(words::ai_from(lang), from, add.from, move |from| add.from.set(from))}
                {body}
                {one.acts.wrong(Place::AddDeck)}
                <p class="meta">{words::ai_add_effect(lang)}</p>
                <p class="actions" hidden=move || !one.acts.idle(Place::AddDeck)>
                    <button type="submit" class="button" id="ai-submit-add">{glyph::glyph(glyph::PLUS)}<span>{submit}</span></button>
                    <button type="button" class="button quiet" on:click=close>{words::admin_back(lang)}</button>
                </p>
            </form>
            {one.acts.panel(Place::AddDeck)}
    };
    view! {
        <p class="actions" hidden=move || add.open.get()>
            <button type="button" class="button" id="ai-add" on:click=move |_| {
                add.open.set(true);
                focus::after_render("#ai-add-title");
            }>{glyph::glyph(glyph::PLUS)}<span>{words::ai_add_open(lang)}</span></button>
        </p>
        <div hidden=move || !add.open.get()>{form}</div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list says how it reads, or which line it stumbles over.
    #[test]
    fn a_list_says_how_it_reads() {
        for lang in Lang::ALL {
            assert_eq!(reads(lang, "  \n"), None);
            let said = reads(lang, "60 Island\nSideboard\n15 Swamp").expect("typed");
            assert!(said.is_ok_and(|said| said.contains("60") && said.contains("15")));
            let line = reads(lang, "60 Island\n0 Swamp").expect("typed");
            assert!(line.is_err_and(|said| said.contains('2')), "{lang:?}");
        }
    }
}
