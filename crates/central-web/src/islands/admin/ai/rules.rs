//! What only a language model has on its page (`docs/play/ai-setup.md` §11):
//! the administrators' prompt, kept by version, and what the model may
//! change in its own decks. The runner puts the prompt after the seat's own
//! rules on honesty, hidden information and legality; it replaces none.

use central_api::admin::ai::{AiAdmin, GuidanceVersion};
use central_api::ranked::ai::league::{MAX_AFTER_DROP, MAX_AFTER_LOSS};
use central_api::ranked::ai::setup::{DeckChanges, MAX_GUIDANCE_CHARS, valid_guidance};
use leptos::prelude::*;

use super::act::{Act, Place, Step};
use super::one::One;
use super::over::{self, Over};
use super::{count, drafts};
use crate::islands::admin::parts;
use crate::islands::chat::glyph;
use crate::islands::field;
use crate::islands::number::{self, Number};
use crate::words::{self, Lang};

/// Magic's colours, in the order Central keeps them.
const COLOURS: [char; 5] = ['W', 'U', 'B', 'R', 'G'];

/// The rules for a model's own changes as typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Rules {
    on: bool,
    /// Cards after a loss, and after one by which it fell.
    loss: String,
    drop: String,
    /// The colours it may play; none of them ticked is any colour.
    colours: Vec<char>,
    sets: String,
    forbidden: String,
}

impl Rules {
    pub(super) fn of(rules: Option<&DeckChanges>) -> Self {
        rules.map_or_else(
            || Rules {
                loss: MAX_AFTER_LOSS.to_string(),
                drop: MAX_AFTER_DROP.to_string(),
                ..Rules::default()
            },
            |rules| Rules {
                on: true,
                loss: rules.after_loss.to_string(),
                drop: rules.after_drop.to_string(),
                colours: rules.colours.as_deref().unwrap_or("").chars().collect(),
                sets: rules.sets.join(", ").to_uppercase(),
                forbidden: rules.forbidden.join("\n"),
            },
        )
    }

    /// Whether two of them allow the same.
    pub(super) fn same(&self, other: &Self) -> bool {
        self == other
            || matches!((self.read(Lang::En), other.read(Lang::En)), (Ok(one), Ok(two)) if one == two)
    }

    /// The rules typed, checked by Central's own; else the words and the
    /// field of the first that breaks one.
    fn read(&self, lang: Lang) -> Result<Option<DeckChanges>, (&'static str, &'static str)> {
        if !self.on {
            return Ok(None);
        }
        let cards = |typed: &str, most: u8, at: &'static str| {
            typed
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|cards| *cards <= most)
                .ok_or((words::ai_changes_cards_invalid(lang), at))
        };
        let after_loss = cards(&self.loss, MAX_AFTER_LOSS, "#ai-changes-loss")?;
        let after_drop = cards(&self.drop, MAX_AFTER_DROP, "#ai-changes-drop")?;
        let mut sets: Vec<String> = Vec::new();
        for set in self
            .sets
            .split([',', ' ', '\n'])
            .map(|set| set.trim().to_lowercase())
            .filter(|set| !set.is_empty())
        {
            if !sets.contains(&set) {
                sets.push(set);
            }
        }
        let mut forbidden: Vec<String> = Vec::new();
        for name in self.forbidden.lines().map(str::trim) {
            if !name.is_empty() && !forbidden.iter().any(|held| held == name) {
                forbidden.push(name.to_owned());
            }
        }
        let colours: String = COLOURS
            .into_iter()
            .filter(|colour| self.colours.contains(colour))
            .collect();
        let plain = |sets: Vec<String>, forbidden: Vec<String>| DeckChanges {
            after_loss,
            after_drop,
            colours: None,
            sets,
            forbidden,
        };
        if !plain(sets.clone(), Vec::new()).valid() {
            return Err((words::ai_changes_sets_invalid(lang), "#ai-changes-sets"));
        }
        if !plain(Vec::new(), forbidden.clone()).valid() {
            return Err((words::ai_changes_cards_named(lang), "#ai-changes-forbidden"));
        }
        Ok(Some(DeckChanges {
            colours: (!colours.is_empty()).then_some(colours),
            ..plain(sets, forbidden)
        }))
    }
}

pub(super) fn colour_text(lang: Lang, colour: char) -> &'static str {
    match colour {
        'W' => words::ai_white(lang),
        'U' => words::ai_blue(lang),
        'B' => words::ai_black(lang),
        'R' => words::ai_red(lang),
        _ => words::ai_green(lang),
    }
}

impl One {
    /// The prompt's submit: a new version, or none with an empty field.
    fn save_prompt(self) {
        let lang = self.cx.lang;
        let form = self.prompt.get_untracked();
        let typed = form.typed.trim().to_owned();
        let text = (!typed.is_empty()).then_some(typed);
        if text.as_deref().is_some_and(|text| !valid_guidance(text)) {
            self.acts.refuse(
                Place::Prompt,
                words::ai_prompt_invalid(lang),
                "#ai-prompt-text",
            );
            return;
        }
        if !form.unsaved() {
            self.acts.refuse(
                Place::Prompt,
                words::ai_prompt_same(lang),
                "#ai-prompt-text",
            );
            return;
        }
        self.acts.start(Act {
            at: Place::Prompt,
            requests: vec![Step::Ai(AiAdmin::SetGuidance {
                account: self.id,
                base: form.at(),
                text,
            })],
            question: None,
            action: words::ai_prompt_save(lang),
            done: words::ai_prompt_saved(lang),
            conflict: words::ai_prompt_conflict(lang),
            from: "#ai-submit-prompt".to_owned(),
        });
    }

    /// The rules' submit.
    fn save_changes(self) {
        let lang = self.cx.lang;
        let form = self.rules.get_untracked();
        match form.typed.read(lang) {
            Ok(rules) => self.acts.start(Act {
                at: Place::Changes,
                requests: vec![Step::Changes {
                    account: self.id,
                    base: form.base().clone(),
                    rules,
                }],
                question: None,
                action: words::ai_changes_save(lang),
                done: words::ai_changes_saved(lang),
                conflict: words::ai_prompt_conflict(lang),
                from: "#ai-submit-changes".to_owned(),
            }),
            Err((text, at)) => self.acts.refuse(Place::Changes, text, at),
        }
    }
}

/// A prompt as it was written, or that there is none.
fn said(lang: Lang, text: &str) -> AnyView {
    if text.trim().is_empty() {
        view! { <p class="meta">{words::ai_prompt_none(lang)}</p> }.into_any()
    } else {
        view! { <blockquote class="ai-note" dir="auto">{text.to_owned()}</blockquote> }.into_any()
    }
}

/// The prompts, each older one to put back into the field.
fn prompts_view(one: &One, prompts: &[GuidanceVersion]) -> Option<AnyView> {
    let one = *one;
    if prompts.is_empty() {
        return None;
    }
    let lang = one.cx.lang;
    let kept = prompts
        .iter()
        .map(|prompt| {
            let text = prompt.text.clone().unwrap_or_default();
            let body = said(lang, &text);
            let back = view! {
                <button type="button" class="button quiet button-sm" on:click=move |_| {
                    one.prompt.update(|form| form.typed.clone_from(&text));
                    crate::islands::focus::after_render("#ai-prompt-text");
                }>{glyph::glyph(glyph::UNDO)}<span>{words::ai_prompt_take(lang)}</span></button>
            }
            .into_any();
            over::Version {
                number: prompt.version,
                at: prompt.at,
                by: prompt.by,
                by_model: false,
                state: ().into_any(),
                back,
                body,
            }
        })
        .collect();
    Some(
        view! {
            <h3 class="ai-sub">{words::ai_versions(lang)}</h3>
            {over::versions(lang, &one.cx.own, kept)}
        }
        .into_any(),
    )
}

/// A prompt written meanwhile: whose it is and what it says.
fn newer_prompt(one: &One, form: &Over<String>) -> AnyView {
    let lang = one.cx.lang;
    let Some((at, text)) = form.newer() else {
        return ().into_any();
    };
    let line = one.held.with_untracked(|held| {
        let prompt = held.as_ref()?.guidance.iter().find(|p| p.version == *at)?;
        let who = (prompt.by, false);
        Some(over::version_line(lang, &one.cx.own, *at, prompt.at, who))
    });
    view! { {line}{said(lang, text)} }.into_any()
}

/// The prompt's card.
pub(super) fn prompt_section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let prompt = one.prompt;
    let left = move || {
        let typed = prompt.with(|form| form.typed.chars().count());
        words::ai_prompt_length(lang, &count(lang, typed), &count(lang, MAX_GUIDANCE_CHARS))
    };
    let versions = move || {
        one.held
            .with(|held| prompts_view(&one, &held.as_ref()?.guidance))
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-prompt-title">
            {parts::head(glyph::MESSAGE, "ai-prompt-title", words::ai_prompt(lang))}
            <p>{words::ai_prompt_lead(lang)}</p>
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                one.save_prompt();
            }>
                <div class="field">
                    <label for="ai-prompt-text">{words::ai_prompt_field(lang)}</label>
                    <textarea id="ai-prompt-text" class="ai-text ai-prompt" rows="8" maxlength=MAX_GUIDANCE_CHARS.to_string() dir="auto"
                        aria-describedby="ai-prompt-length"
                        on:input=move |ev| { let text = event_target_value(&ev); prompt.update(|form| form.typed = text); }
                        prop:value=move || prompt.with(|form| form.typed.clone())></textarea>
                    <p class="hint" id="ai-prompt-length">{left}</p>
                </div>
                {one.acts.wrong(Place::Prompt)}
                {over::choice(lang, prompt, "#ai-prompt-text", move |form| newer_prompt(&one, form))}
                <p class="meta">{words::ai_prompt_effect(lang)}</p>
                <p class="actions" hidden=move || !(one.acts.idle(Place::Prompt) && over::settled(prompt))>
                    <button type="submit" class="button" id="ai-submit-prompt">{glyph::glyph(glyph::SAVE)}<span>{words::ai_prompt_save(lang)}</span></button>
                </p>
            </form>
            {one.acts.panel(Place::Prompt)}
            {versions}
        </section>
    }
    .into_any()
}

/// The fields behind the switch.
fn changes_fields(one: &One) -> AnyView {
    let lang = one.cx.lang;
    let form = one.rules;
    let loss = Number {
        id: "ai-changes-loss".into(),
        label: words::ai_changes_loss(lang),
        hint: Some(words::ai_changes_cards_hint(lang)),
        mark: glyph::ARROW_UP_DOWN,
        min: 0,
        max: u64::from(MAX_AFTER_LOSS),
    };
    let drop = Number {
        id: "ai-changes-drop".into(),
        label: words::ai_changes_drop(lang),
        hint: None,
        mark: glyph::ARROW_UP_DOWN,
        min: 0,
        max: u64::from(MAX_AFTER_DROP),
    };
    let colours = COLOURS
        .into_iter()
        .map(|colour| {
            view! {
                <button type="button" class="chip-btn"
                    aria-pressed=move || form.with(|form| form.typed.colours.contains(&colour)).to_string()
                    on:click=move |_| form.update(|form| {
                        let colours = &mut form.typed.colours;
                        if colours.contains(&colour) {
                            colours.retain(|held| *held != colour);
                        } else {
                            colours.push(colour);
                        }
                    })>{colour_text(lang, colour)}</button>
            }
        })
        .collect_view();
    let sets = field::Labelled {
        id: "ai-changes-sets",
        label: words::ai_changes_sets(lang),
        hint: Some(words::ai_changes_sets_hint(lang)),
        mark: glyph::ARCHIVE,
        auto: "off",
        max: "600",
    };
    view! {
        <div class="admin-pair">
            {number::field(lang, loss, move || form.with(|f| f.typed.loss.clone()), move |value| form.update(|f| f.typed.loss = value))}
            {number::field(lang, drop, move || form.with(|f| f.typed.drop.clone()), move |value| form.update(|f| f.typed.drop = value))}
            {field::labelled(lang, sets, move || form.with(|f| f.typed.sets.clone()), move |value| form.update(|f| f.typed.sets = value))}
        </div>
        <fieldset class="admin-chips">
            <legend class="field-label"><span>{words::ai_changes_colours(lang)}</span>
                {field::help(lang, "ai-changes-colours-hint".to_owned(), words::ai_changes_colours(lang), words::ai_changes_colours_hint(lang))}</legend>
            {colours}
        </fieldset>
        <div class="field">
            <label for="ai-changes-forbidden">{words::ai_changes_forbidden(lang)}</label>
            <textarea id="ai-changes-forbidden" class="ai-text" rows="4" spellcheck="false" translate="no" placeholder="Sol Ring"
                aria-describedby="ai-changes-forbidden-hint"
                on:input=move |ev| { let text = event_target_value(&ev); form.update(|f| f.typed.forbidden = text); }
                prop:value=move || form.with(|f| f.typed.forbidden.clone())></textarea>
            <p class="hint" id="ai-changes-forbidden-hint">{words::ai_changes_forbidden_hint(lang)}</p>
        </div>
    }
    .into_any()
}

/// The rules set meanwhile.
fn newer_rules(lang: Lang, form: &Over<Rules>) -> AnyView {
    match form.newer().and_then(|(_, rules)| rules.read(lang).ok()) {
        Some(Some(rules)) => {
            view! { <dl class="facts">{drafts::rules_facts(lang, &rules)}</dl> }.into_any()
        }
        Some(None) => view! { <p class="meta">{words::ai_changes_off(lang)}</p> }.into_any(),
        None => ().into_any(),
    }
}

/// The card of what the model may change in its decks.
pub(super) fn changes_section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let form = one.rules;
    let on = Memo::new(move |_| form.with(|form| form.typed.on));
    view! {
        <section class="card ai-part" aria-labelledby="ai-changes-title">
            {parts::head(glyph::ARROW_UP_DOWN, "ai-changes-title", words::ai_changes(lang))}
            <p>{words::ai_changes_lead(lang)}</p>
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                one.save_changes();
            }>
                <div class="admin-switch">
                    <div class="check">
                        <input id="ai-changes-on" type="checkbox" role="switch" prop:checked=move || on.get()
                            on:change=move |ev| { let on = event_target_checked(&ev); form.update(|f| f.typed.on = on); } />
                        <label for="ai-changes-on">{words::ai_changes_on(lang)}</label>
                    </div>
                </div>
                <div class="ai-behind" hidden=move || !on.get()>{changes_fields(&one)}</div>
                {one.acts.wrong(Place::Changes)}
                {over::choice(lang, form, "#ai-changes-on", move |form| newer_rules(lang, form))}
                <p class="actions" hidden=move || !(one.acts.idle(Place::Changes) && over::settled(form))>
                    <button type="submit" class="button" id="ai-submit-changes">{glyph::glyph(glyph::SAVE)}<span>{words::ai_changes_save(lang)}</span></button>
                </p>
            </form>
            {one.acts.panel(Place::Changes)}
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules are read as Central keeps them: colours in its order, sets
    /// in small letters, a card named once; and come back as they were.
    #[test]
    fn the_rules_are_read_as_central_keeps_them() {
        let lang = Lang::En;
        let typed = Rules {
            on: true,
            loss: " 1 ".into(),
            drop: "3".into(),
            colours: vec!['R', 'U'],
            sets: "M11, dmu".into(),
            forbidden: "Sol Ring\n\nSol Ring\n Fireball ".into(),
        };
        let rules = typed.read(lang).expect("valid").expect("on");
        assert_eq!(
            rules,
            DeckChanges {
                after_loss: 1,
                after_drop: 3,
                colours: Some("UR".into()),
                sets: vec!["m11".into(), "dmu".into()],
                forbidden: vec!["Sol Ring".into(), "Fireball".into()],
            }
        );
        assert!(rules.valid());
        // typed another way, they are no change
        assert!(typed.same(&Rules::of(Some(&rules))) && !typed.same(&Rules::of(None)));
        assert_eq!(Rules::of(Some(&rules)).read(lang), Ok(Some(rules)));
        assert_eq!(Rules::of(None).read(lang), Ok(None));
        for (field, wrong) in [
            (
                "#ai-changes-loss",
                Rules {
                    loss: "2".into(),
                    ..typed.clone()
                },
            ),
            (
                "#ai-changes-drop",
                Rules {
                    drop: "4".into(),
                    ..typed.clone()
                },
            ),
            (
                "#ai-changes-sets",
                Rules {
                    sets: "m11; dmu".into(),
                    ..typed.clone()
                },
            ),
            (
                "#ai-changes-forbidden",
                Rules {
                    forbidden: "x".repeat(400),
                    ..typed.clone()
                },
            ),
        ] {
            assert_eq!(wrong.read(lang).map_err(|(_, at)| at), Err(field));
        }
    }
}
