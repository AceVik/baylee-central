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
///
/// Words closed while the pointer still rests on the question mark or the
/// focus is still its own (Escape hands it back) stay closed: the browser's
/// interest would open them again a moment later, so it is declined until
/// the pointer leaves or the focus goes. A click or Enter still opens them.
pub fn help(lang: Lang, id: String, label: &str, text: impl IntoView + 'static) -> AnyView {
    let named = format!("{} – {label}", words::cards_help(lang));
    let button = NodeRef::<leptos::html::Button>::new();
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
    let away = move || quiet.set_value(false);
    view! {
        <button type="button" class="tip field-tip" node_ref=button popovertarget=id.clone() {..custom_attribute("interestfor", id.clone())}
            aria-label=named on:blur=move |_| away() on:pointerleave=move |_| away()>
            {glyph::glyph(glyph::CIRCLE_HELP)}
        </button>
        <span id=id class="tip-body field-tip-body" popover="auto" role="note"
            {..event::on(leptos::ev::Custom::new("interest"), interest)} on:beforetoggle=toggling>{text}</span>
    }
    .into_any()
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
