//! A choice's field: one of a few named things, each with its glyph. It
//! looks and opens as a number's field does (`number.rs`): a list under the
//! field, the site's autocomplete (`.ac-wrap`, `.ac-popover`, `.ac-item`).
//! The glyph of what is chosen stands at the field's start, so a choice
//! that is told apart by its mark elsewhere (an AI player's kind beside its
//! name) shows that mark where it is chosen.
//!
//! By ARIA's pattern it is a combobox that only selects: the field is a
//! button that keeps the focus and names the marked option
//! (`aria-activedescendant`). A click or Enter opens the list; the arrow
//! keys, Home and End walk it and open it; Enter and the space bar take the
//! marked option; a letter goes to the next choice that begins with it;
//! Escape and leaving the field close the list. `data-value` on the field
//! says which choice stands, for a script and a test.

use std::borrow::Cow;

use leptos::prelude::*;

use super::chat::glyph::{self, Shape};
use super::{field, number};
use crate::words::Lang;

/// One thing to choose.
#[derive(Clone)]
pub struct Choice {
    /// What the form keeps.
    pub value: Cow<'static, str>,
    /// Its words.
    pub label: Cow<'static, str>,
    /// Its glyph: before its words in the list, and at the field's start
    /// while it is chosen.
    pub mark: &'static [Shape],
}

/// What a choice's field is, apart from what it holds.
#[derive(Clone)]
pub struct Chooser {
    /// The field's id; its list's is `<id>-list`, its hint's `<id>-hint`.
    pub id: Cow<'static, str>,
    /// The label's words.
    pub label: &'static str,
    /// What the choice means, behind the question mark at the field's end.
    pub hint: Option<&'static str>,
}

/// The choice a `key` goes to: the next after `from` (around the end) whose
/// words begin with it, read without case.
#[must_use]
pub fn typed(labels: &[&str], from: Option<usize>, key: &str) -> Option<usize> {
    let mut letters = key.chars();
    let letter = letters.next().filter(|_| letters.next().is_none())?;
    if !letter.is_alphanumeric() {
        return None;
    }
    let begins = |label: &str| {
        label
            .chars()
            .next()
            .is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
    };
    let len = labels.len();
    let start = from.map_or(0, |at| at + 1);
    (0..len)
        .map(|step| (start + step) % len)
        .find(|at| begins(labels[*at]))
}

/// One field as it runs. All of it is `Copy`.
#[derive(Clone, Copy)]
struct Combo {
    id: StoredValue<String>,
    label: &'static str,
    choices: StoredValue<Vec<Choice>>,
    value: Signal<String>,
    set: Callback<String>,
    open: RwSignal<bool>,
    /// The option the keys marked, by its place.
    marked: RwSignal<Option<usize>>,
}

impl Combo {
    fn id(self) -> String {
        self.id.get_value()
    }

    fn list_id(self) -> String {
        self.id.with_value(|id| format!("{id}-list"))
    }

    fn option_id(self, at: usize) -> String {
        self.id.with_value(|id| format!("{id}-option-{at}"))
    }

    fn len(self) -> usize {
        self.choices.with_value(Vec::len)
    }

    /// Where the chosen one stands in the list.
    fn current(self) -> Option<usize> {
        let value = self.value.get_untracked();
        self.choices
            .with_value(|all| all.iter().position(|choice| choice.value == value))
    }

    fn close(self) {
        self.open.set(false);
        self.marked.set(None);
    }

    fn take(self, at: usize) {
        let picked = self
            .choices
            .with_value(|all| all.get(at).map(|choice| choice.value.to_string()));
        if let Some(picked) = picked {
            self.set.run(picked);
        }
        self.close();
    }

    fn mark(self, at: Option<usize>) {
        self.open.set(true);
        self.marked.set(at);
        if let Some(at) = at {
            number::reveal(self.list_id(), self.option_id(at));
        }
    }

    fn toggle(self) {
        if self.open.get_untracked() {
            self.close();
        } else {
            self.mark(self.current());
        }
    }

    fn keydown(self, event: &leptos::ev::KeyboardEvent) {
        let key = event.key();
        let open = self.open.get_untracked();
        let marked = self.marked.get_untracked().filter(|_| open);
        match key.as_str() {
            "ArrowDown" | "ArrowUp" => {
                event.prevent_default();
                let next = number::walk(marked, self.current(), self.len(), key == "ArrowDown");
                self.mark(next);
            }
            "Home" | "End" if self.len() > 0 => {
                event.prevent_default();
                self.mark(Some(if key == "Home" { 0 } else { self.len() - 1 }));
            }
            // the button's own click would close the list again
            "Enter" | " " if open => {
                event.prevent_default();
                match marked {
                    Some(at) => self.take(at),
                    None => self.close(),
                }
            }
            "Escape" if open => {
                event.prevent_default();
                event.stop_propagation();
                self.close();
            }
            _ => {
                let from = marked.or_else(|| self.current());
                let found = self.choices.with_value(|all| {
                    let labels: Vec<&str> = all.iter().map(|choice| &*choice.label).collect();
                    typed(&labels, from, &key)
                });
                if let Some(at) = found {
                    // open, the letter marks; closed, it chooses, as a list of choices does
                    if open {
                        self.mark(Some(at));
                    } else {
                        self.take(at);
                    }
                }
            }
        }
    }

    /// The list under the field, while it is open.
    fn popover(self) -> impl IntoView {
        move || {
            if !self.open.get() {
                return None;
            }
            let chosen = self.value.get();
            let marked = self.marked.get();
            let options = self
                .choices
                .get_value()
                .into_iter()
                .enumerate()
                .map(|(at, choice)| {
                    let here = (choice.value == chosen).then(|| glyph::glyph(glyph::CHECK));
                    view! {
                        <li role="presentation">
                            <button type="button" class="ac-item num-option choice-option" role="option" tabindex="-1" id=self.option_id(at)
                                data-value=choice.value.to_string()
                                aria-selected=(marked == Some(at)).to_string()
                                on:mousedown=|event: leptos::ev::MouseEvent| event.prevent_default()
                                on:click=move |_| self.take(at)>
                                <span class="choice-mark">{glyph::glyph(choice.mark)}</span>
                                <span class="ac-item-label">{choice.label.to_string()}</span>
                                {here}
                            </button>
                        </li>
                    }
                })
                .collect_view();
            Some(view! {
                <div id=self.list_id() class="ac-popover num-popover" role="listbox" aria-label=self.label>
                    <ul class="ac-list" role="presentation">{options}</ul>
                </div>
            })
        }
    }
}

/// A choice's field of a form: its label, the chosen one with its glyph,
/// the hint behind its question mark and the list to choose from. `value`
/// is one of the `choices`' values; `set` is given the one taken.
pub fn field(
    lang: Lang,
    what: Chooser,
    choices: Vec<Choice>,
    value: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + Send + Sync + 'static,
) -> AnyView {
    let Chooser { id, label, hint } = what;
    let c = Combo {
        id: StoredValue::new(id.into_owned()),
        label,
        choices: StoredValue::new(choices),
        value: Signal::derive(value),
        set: Callback::new(set),
        open: RwSignal::new(false),
        marked: RwSignal::new(None),
    };
    let id = c.id();
    let label_id = format!("{id}-label");
    let value_id = format!("{id}-value");
    let hint_id = format!("{id}-hint");
    // the field is named by its label and by what is chosen
    let named = format!("{label_id} {value_id}");
    let described = hint.map(|_| hint_id.clone());
    let hint = hint.map(|hint| field::help(lang, hint_id, label, hint));
    // what is chosen: its glyph at the field's start, its words in the field
    let chosen = move || {
        let value = c.value.get();
        c.choices
            .with_value(|all| all.iter().find(|choice| choice.value == value).cloned())
    };
    let mark = move || {
        chosen().map(|choice| view! { <span class="inset-mark">{glyph::glyph(choice.mark)}</span> })
    };
    let words = move || chosen().map(|choice| choice.label.to_string());
    let marked = move || {
        c.marked
            .get()
            .filter(|_| c.open.get())
            .map(|at| c.option_id(at))
    };
    view! {
        <div class="field choice-field">
            <label id=label_id for=id.clone()>{label}</label>
            <div class="ac-wrap">
                <div class="inset">
                    {mark}
                    <button type="button" id=id class="choice-button" role="combobox" aria-haspopup="listbox"
                        aria-labelledby=named aria-controls=c.list_id()
                        aria-expanded=move || c.open.get().to_string() aria-describedby=described
                        aria-activedescendant=marked data-value=move || c.value.get()
                        on:click=move |_| c.toggle()
                        on:keydown=move |event| c.keydown(&event)
                        on:blur=move |_| c.close()>
                        <span class="choice-value" id=value_id>{words}</span>
                    </button>
                    <span class="inset-end choice-caret" aria-hidden="true">{glyph::glyph(glyph::CHEVRON_DOWN)}</span>
                    {hint}
                </div>
                {c.popover()}
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A letter goes to the next choice that begins with it, around the
    /// list's end and without case; anything else goes nowhere.
    #[test]
    fn a_letter_goes_to_the_next_choice_that_begins_with_it() {
        let labels = ["House AI", "Language model", "Trained AI", "hybrid"];
        assert_eq!(typed(&labels, None, "l"), Some(1));
        assert_eq!(typed(&labels, None, "L"), Some(1));
        assert_eq!(typed(&labels, None, "h"), Some(0));
        assert_eq!(typed(&labels, Some(0), "h"), Some(3));
        assert_eq!(typed(&labels, Some(3), "H"), Some(0));
        assert_eq!(typed(&labels, Some(1), "l"), Some(1));
        assert_eq!(typed(&labels, None, "x"), None);
        for key in ["Tab", "Shift", "", " ", "-"] {
            assert_eq!(typed(&labels, None, key), None, "{key:?}");
        }
        assert_eq!(typed(&[], None, "a"), None);
    }
}
