//! A form over what others may change too (`docs/play/ai-setup.md` §12): what is
//! typed, what it was typed over, and what holds now where that has moved on.
//! What is typed is never replaced by a read: the page shows the newer beside
//! it, and the administrator takes that or keeps their own.

use leptos::prelude::*;

use super::author;
use crate::islands::account::when;
use crate::islands::focus;
use crate::words::{self, Lang};

/// What is typed in a form, over the version it was filled from.
#[derive(Clone, Debug)]
pub(super) struct Over<T> {
    pub(super) typed: T,
    base: T,
    /// The version `base` is, which a change names to Central.
    at: u32,
    /// What holds now, where it is no longer `base` and something is typed.
    newer: Option<(u32, T)>,
    /// Whether two of them come to the same.
    same: fn(&T, &T) -> bool,
}

impl<T: Clone> Over<T> {
    pub(super) fn new(at: u32, held: T, same: fn(&T, &T) -> bool) -> Self {
        Over {
            typed: held.clone(),
            base: held,
            at,
            newer: None,
            same,
        }
    }

    /// Whether something is typed that is not kept yet.
    pub(super) fn unsaved(&self) -> bool {
        !(self.same)(&self.typed, &self.base)
    }

    /// What it was typed over.
    pub(super) fn base(&self) -> &T {
        &self.base
    }

    pub(super) fn at(&self) -> u32 {
        self.at
    }

    pub(super) fn newer(&self) -> Option<&(u32, T)> {
        self.newer.as_ref()
    }

    /// Central was read: version `at` holds `held`. A form nobody typed in
    /// shows it; one that says the same is filled with it; else it stands
    /// beside what is typed.
    pub(super) fn read(&mut self, at: u32, held: T) {
        if (self.same)(&held, &self.base) {
            self.at = at;
            self.newer = None;
        } else if !self.unsaved() || (self.same)(&held, &self.typed) {
            *self = Over::new(at, held, self.same);
        } else {
            self.newer = Some((at, held));
        }
    }

    /// Takes the newer version: what was typed goes.
    fn take(&mut self) {
        if let Some((at, held)) = self.newer.take() {
            *self = Over::new(at, held, self.same);
        }
    }

    /// Keeps what is typed, now over the newer version.
    fn keep(&mut self) {
        if let Some((at, held)) = self.newer.take() {
            self.base = held;
            self.at = at;
        }
    }

    /// Back to what it was typed over.
    pub(super) fn discard(&mut self) {
        self.typed = self.base.clone();
    }
}

/// The choice between what is typed and a newer version of it, which `shown`
/// draws; nothing while there is none. `field` is where the keyboard goes
/// once it is made.
pub(super) fn choice<T: Clone + Send + Sync + 'static>(
    lang: Lang,
    over: RwSignal<Over<T>>,
    field: &'static str,
    shown: impl Fn(&Over<T>) -> AnyView + Send + Sync + 'static,
) -> impl IntoView {
    let title = format!("{}-newer", field.trim_start_matches('#'));
    let newer = Memo::new(move |_| over.with(|over| over.newer.as_ref().map(|(at, _)| *at)));
    move || {
        newer.get()?;
        let shown = over.with_untracked(&shown);
        let made = move |make: fn(&mut Over<T>)| {
            over.update(make);
            focus::after_render(field);
        };
        Some(view! {
            <div class="admin-confirm ai-newer" role="group" aria-labelledby=title.clone()>
                <p id=title.clone()><strong>{words::ai_newer_title(lang)}</strong></p>
                <p>{words::ai_newer_text(lang)}</p>
                {shown}
                <p class="actions">
                    <button type="button" class="button" on:click=move |_| made(Over::keep)>{words::ai_newer_keep(lang)}</button>
                    <button type="button" class="button quiet" on:click=move |_| made(Over::take)>{words::ai_newer_take(lang)}</button>
                </p>
            </div>
        })
    }
}

/// Whether a form's own buttons stand: not while a choice is open.
pub(super) fn settled<T: Clone + Send + Sync + 'static>(over: RwSignal<Over<T>>) -> bool {
    over.with(|over| over.newer.is_none())
}

/// A kept version: its number, its time and who made it.
pub(super) struct Version {
    pub(super) number: u32,
    pub(super) at: i64,
    pub(super) by: Option<[u8; 16]>,
    pub(super) by_model: bool,
    /// What the page says of it beside its head.
    pub(super) state: AnyView,
    /// Its way back; the newest one is in force and has none.
    pub(super) back: AnyView,
    pub(super) body: AnyView,
}

/// "Version 3 · 22.12.2026, 14:00 · you".
pub(super) fn version_line(
    lang: Lang,
    own: &[u8; 16],
    number: u32,
    at: i64,
    who: (Option<[u8; 16]>, bool),
) -> AnyView {
    view! {
        <p><strong>{words::ai_deck_version(lang, &words::number(lang, u64::from(number)))}</strong>
            <span class="meta">" · "{when(lang, at)}" · "{author(lang, own, who.0, who.1)}</span></p>
    }
    .into_any()
}

/// The versions kept of a deck or a prompt, newest first.
pub(super) fn versions(lang: Lang, own: &[u8; 16], kept: Vec<Version>) -> AnyView {
    let items = kept
        .into_iter()
        .enumerate()
        .map(|(at, version)| {
            let back = if at == 0 {
                view! { <span class="pill">{words::ai_in_force(lang)}</span> }.into_any()
            } else {
                version.back
            };
            let who = (version.by, version.by_model);
            view! {
                <li class="ai-version">
                    <div class="ai-version-head">
                        {version_line(lang, own, version.number, version.at, who)}
                        {version.state}
                        {back}
                    </div>
                    {version.body}
                </li>
            }
        })
        .collect_view();
    view! { <ol class="ai-versions" reversed=true>{items}</ol> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(typed: &str) -> Over<String> {
        let mut over = Over::new(3, "red".to_owned(), |one, other| one.trim() == other.trim());
        over.typed = typed.to_owned();
        over
    }

    /// A read fills a form nobody typed in, and never one somebody did: the
    /// newer stands beside it, and the save still names the older version.
    #[test]
    fn what_is_typed_outlives_a_read() {
        let mut idle = over("red ");
        assert!(!idle.unsaved());
        idle.read(4, "blue".into());
        assert_eq!((idle.typed.as_str(), idle.at()), ("blue", 4));
        assert!(idle.newer().is_none());

        let mut typed = over("green");
        typed.read(3, "red".into());
        assert!(typed.unsaved() && typed.newer().is_none());
        typed.read(4, "blue".into());
        assert_eq!((typed.typed.as_str(), typed.at()), ("green", 3));
        assert_eq!(typed.newer(), Some(&(4, "blue".to_owned())));
        // read once more, and newer again
        typed.read(5, "black".into());
        assert_eq!(typed.newer(), Some(&(5, "black".to_owned())));
        assert_eq!(typed.typed, "green");
    }

    /// The administrator decides: their own over the newer version, or the
    /// newer version.
    #[test]
    fn the_newer_version_is_taken_or_written_over() {
        let mut kept = over("green");
        kept.read(4, "blue".into());
        kept.keep();
        assert_eq!((kept.typed.as_str(), kept.at()), ("green", 4));
        assert!(kept.unsaved() && kept.newer().is_none());

        let mut taken = over("green");
        taken.read(4, "blue".into());
        taken.take();
        assert_eq!((taken.typed.as_str(), taken.at()), ("blue", 4));
        assert!(!taken.unsaved());
    }

    /// What was typed and is now in force is no other version: a save, or one
    /// whose answer was lost.
    #[test]
    fn what_was_saved_is_not_shown_as_another_version() {
        let mut saved = over(" green ");
        saved.read(4, "green".into());
        assert_eq!((saved.typed.as_str(), saved.at()), ("green", 4));
        assert!(!saved.unsaved() && saved.newer().is_none());
        // back to what holds
        saved.typed = "x".into();
        saved.discard();
        assert_eq!(saved.typed, "green");
    }

    /// A version that came back to the same words only moves the number on.
    #[test]
    fn the_same_words_again_are_no_newer_version() {
        let mut typed = over("green");
        typed.read(4, "blue".into());
        typed.read(5, "red".into());
        assert!(typed.newer().is_none());
        assert_eq!((typed.typed.as_str(), typed.at()), ("green", 5));
    }
}
