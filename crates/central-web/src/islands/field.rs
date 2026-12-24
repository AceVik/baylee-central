//! What a form's field carries inside it: a glyph at its start that says
//! what belongs there, in a password's field the eye at its end that shows
//! what was typed, and behind a question mark at its end the words that
//! say what the field is for ([`help`]): a form shows its fields, and what
//! there is to know about one is a pointer or a tap away.

use leptos::prelude::*;
use leptos::tachys::html::attribute::custom::custom_attribute;
use leptos::tachys::html::event;

use super::chat::glyph::{self, Shape};
use crate::words::{self, Lang};

/// The glyph inside a field's start. Decoration: the label names the field.
pub fn mark(shapes: &'static [Shape]) -> impl IntoView {
    view! { <span class="inset-mark">{glyph::glyph(shapes)}</span> }
}

/// The eye inside a password field's end: a button of its own with a
/// 44 px target, pressed while `shown` (the field `field` then stands in
/// plain text).
pub fn eye(lang: Lang, shown: RwSignal<bool>, field: &'static str) -> impl IntoView {
    view! {
        <button type="button" class="eye" aria-controls=field
            aria-label=words::password_show_label(lang) title=words::password_show_label(lang)
            aria-pressed=move || if shown.get() { "true" } else { "false" }
            on:click=move |_| shown.update(|s| *s = !*s)>
            <span class="eye-open">{glyph::glyph(glyph::EYE)}</span>
            <span class="eye-shut">{glyph::glyph(glyph::EYE_OFF)}</span>
        </button>
    }
}

/// What a field is for, behind a question mark: a button that opens `text`
/// in a popover (the site's `.tip`, as the home page's card numbers have
/// it). A pointer that rests on it opens it where the browser has interest
/// invokers, a click or the keyboard everywhere; Escape and a tap elsewhere
/// close it. `id` is the words' own id: the field names it as its
/// description (`aria-describedby`), so a reader hears them with the field
/// and need not open anything. Inside a field (`.inset`) it stands at the
/// field's end; beside a label, a legend or a heading it follows them.
pub fn help(lang: Lang, id: String, label: &str, text: impl IntoView + 'static) -> AnyView {
    explained(
        Explained {
            id,
            class: "tip field-tip",
            words: "tip-body field-tip-body",
            named: Some(format!("{} – {label}", words::cards_help(lang))),
            describes: None,
            follows: false,
        },
        glyph::glyph(glyph::CIRCLE_HELP),
        text,
    )
}

/// How a control and the words that explain it are drawn ([`explained`]).
pub struct Explained {
    /// The words' own id.
    pub id: String,
    /// The button's class.
    pub class: &'static str,
    /// The words' class.
    pub words: &'static str,
    /// The button's name, where its face has no words.
    pub named: Option<String>,
    /// The id of the part of the words that describes the button itself.
    pub describes: Option<String>,
    /// Whether a resting pointer and the keyboard's focus open the words also
    /// where the browser has no interest invokers. The style sheet then has
    /// to name the anchor: a popover a script opens has none of its own.
    pub follows: bool,
}

/// A button that opens the words about it in a popover: on a click and the
/// keyboard everywhere, and under a resting pointer or the keyboard's focus
/// where the browser has interest invokers ([`Explained::follows`] has the
/// others follow). Escape and a tap elsewhere close it.
///
/// Words closed while the pointer still rests on the button or the focus is
/// still its own (Escape hands it back) stay closed: the browser's interest
/// would open them again a moment later, so it is declined until the pointer
/// leaves or the focus goes. A click or Enter still opens them.
pub fn explained(
    of: Explained,
    face: impl IntoView + 'static,
    text: impl IntoView + 'static,
) -> AnyView {
    let button = NodeRef::<leptos::html::Button>::new();
    let note = NodeRef::<leptos::html::Span>::new();
    let quiet = StoredValue::new(false);
    let still = move || {
        button.get_untracked().is_some_and(|button| {
            button.matches(":hover").unwrap_or(false) || button.matches(":focus").unwrap_or(false)
        })
    };
    // `beforetoggle` comes inside the close itself (Escape, a tap elsewhere);
    // `toggle` is only queued after it. The browser's interest can land in
    // between and would find the words not yet declined, open them again,
    // and the late `toggle` would then see them open and leave them so.
    let toggling = move |ev: leptos::web_sys::ToggleEvent| {
        quiet.set_value(ev.new_state() == "closed" && still());
    };
    let interest = move |ev: leptos::web_sys::Event| {
        if quiet.get_value() {
            ev.prevent_default();
        }
    };
    let follows = of.follows;
    let open = move || {
        if follows && !quiet.get_value() && !has_interest(button) {
            show(note, true);
        }
    };
    let away = move || {
        quiet.set_value(false);
        if follows && !has_interest(button) {
            leave(button, note);
        }
    };
    let id = of.id;
    view! {
        <button type="button" class=of.class node_ref=button popovertarget=id.clone() {..custom_attribute("interestfor", id.clone())}
            aria-label=of.named aria-describedby=of.describes
            on:pointerenter=move |ev| if ev.pointer_type() == "mouse" { open() }
            on:focus=move |_| if button.get_untracked().is_some_and(|b| b.matches(":focus-visible").unwrap_or(false)) { open() }
            on:blur=move |_| away() on:pointerleave=move |_| away()>
            {face}
        </button>
        <span id=id class=of.words node_ref=note popover="auto" role="note"
            {..event::on(leptos::ev::Custom::new("interest"), interest)} on:beforetoggle=toggling
            on:pointerleave=move |_| away()>{text}</span>
    }
    .into_any()
}

/// Whether the browser itself opens a popover on interest (`interestfor`).
fn has_interest(button: NodeRef<leptos::html::Button>) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        button.get_untracked().is_some_and(|button| {
            js_sys::Reflect::has(
                &button,
                &wasm_bindgen::JsValue::from_str("interestForElement"),
            )
            .unwrap_or(false)
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = button;
        true
    }
}

/// Shows or hides the words; showing shown ones, or hiding hidden ones, is
/// what the browser refuses and nothing here.
fn show(note: NodeRef<leptos::html::Span>, shown: bool) {
    #[cfg(target_arch = "wasm32")]
    if let Some(note) = note.get_untracked() {
        let _ = if shown {
            note.show_popover()
        } else {
            note.hide_popover()
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (note, shown);
}

/// Hides the words a moment after the pointer or the focus went, unless it
/// is on them (they can be read and selected) or back on the button.
fn leave(button: NodeRef<leptos::html::Button>, note: NodeRef<leptos::html::Span>) {
    let _ = set_timeout(
        move || {
            let on = |node: Option<leptos::web_sys::Element>, what: &str| {
                node.is_some_and(|node| node.matches(what).unwrap_or(false))
            };
            let face = || button.get_untracked().map(|b| (*b).clone().into());
            let words = note.get_untracked().map(|n| (*n).clone().into());
            if !(on(words, ":hover") || on(face(), ":hover") || on(face(), ":focus-visible")) {
                show(note, false);
            }
        },
        std::time::Duration::from_millis(200),
    );
}

/// What a labelled field is, apart from what it holds.
#[derive(Clone, Copy)]
pub struct Labelled {
    /// The input's id; its hint's is `<id>-hint`.
    pub id: &'static str,
    /// The label's words.
    pub label: &'static str,
    /// What belongs in it, behind the question mark at its end ([`help`]).
    pub hint: Option<&'static str>,
    /// The glyph inside its start.
    pub mark: &'static [Shape],
    /// `autocomplete`: a field for a password (`…-password`) hides what is
    /// typed and has the eye.
    pub auto: &'static str,
    /// The most characters it takes.
    pub max: &'static str,
}

/// A labelled field of a form: its glyph, its input bound both ways (a form
/// drawn again shows what it held), a password's eye and, behind a question
/// mark, the hint. The administration's forms are made of it, so the
/// public module does not carry it.
#[cfg(any(not(target_arch = "wasm32"), feature = "admin"))]
pub fn labelled(
    lang: Lang,
    what: Labelled,
    value: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + 'static,
) -> impl IntoView {
    draw(lang, what, value, set, false)
}

/// [`labelled`] with the hint in a line under the field instead of behind
/// a question mark, where it must be read without asking: in a form a
/// person reaches in trouble (a login to reset), and where the hint says
/// why a password is asked for once more in the middle of a change.
pub fn spelled(
    lang: Lang,
    what: Labelled,
    value: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + 'static,
) -> impl IntoView {
    draw(lang, what, value, set, true)
}

fn draw(
    lang: Lang,
    what: Labelled,
    value: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + 'static,
    spelled: bool,
) -> impl IntoView {
    let Labelled {
        id,
        label,
        hint,
        mark: shapes,
        auto,
        max,
    } = what;
    let secret = auto.ends_with("-password");
    let shown = RwSignal::new(!secret);
    let eye = secret.then(|| eye(lang, shown, id));
    let hint_id = format!("{id}-hint");
    let described = hint.map(|_| hint_id.clone());
    let (tip, line) = match hint {
        Some(hint) if spelled => (None, Some(view! { <p class="hint" id=hint_id>{hint}</p> })),
        Some(hint) => (Some(help(lang, hint_id, label, hint)), None),
        None => (None, None),
    };
    view! {
        <div class="field">
            <label for=id>{label}</label>
            <div class="inset">
                {mark(shapes)}
                <input id=id autocomplete=auto autocapitalize="none" spellcheck="false" maxlength=max aria-describedby=described
                    type=move || if shown.get() { "text" } else { "password" }
                    on:input=move |ev| set(event_target_value(&ev)) prop:value=value />
                {tip}
                {eye}
            </div>
            {line}
        </div>
    }
}

/// Shared password input (`lock-keyhole` prefix icon + `eye` plain-text toggle)
/// bound to `value`, with an optional warning/hint message shown beneath it.
#[allow(clippy::too_many_arguments)]
pub fn password_box(
    lang: Lang,
    id: &'static str,
    label: impl IntoView + 'static,
    auto: &'static str,
    value: RwSignal<String>,
    placeholder: Option<&'static str>,
    hint_or_warn: Option<AnyView>,
    max: &'static str,
) -> impl IntoView {
    let shown = RwSignal::new(false);
    let hint_id = format!("{id}-hint");
    let described = hint_or_warn.is_some().then(|| hint_id.clone());
    view! {
        <div class="field">
            <label for=id>{label}</label>
            <div class="inset">
                {mark(glyph::LOCK_KEYHOLE)}
                <input
                    id=id
                    autocomplete=auto
                    autocapitalize="none"
                    spellcheck="false"
                    maxlength=max
                    placeholder=placeholder.unwrap_or("")
                    aria-describedby=described
                    type=move || if shown.get() { "text" } else { "password" }
                    prop:value=move || value.get()
                    on:input=move |ev| value.set(event_target_value(&ev))
                />
                {eye(lang, shown, id)}
            </div>
            {hint_or_warn.map(|content| view! { <p class="hint" id=hint_id>{content}</p> })}
        </div>
    }
}
