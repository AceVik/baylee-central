//! The form that creates an AI player, on the list's page, and as "Copy as
//! new AI" on one AI's page, where it takes that AI's decks, prompt and rules
//! along. Everything goes in one request (`AiAdmin::Create`), and the new AI
//! begins switched off.

use central_api::admin::ai::{
    AiAdmin, DeckLine, DeckSource, NewAi, NewDeck, StartRating, valid_start_elo,
};
use central_api::ranked::Format;
use central_api::ranked::ai::AiKind;
use central_api::ranked::ai::setup::DeckChanges;
use leptos::prelude::*;

use super::act::{Act, Acts, Place, Step};
use super::fields::Fields;
use super::standing;
use super::{DAILY_MOST, KINDS, format_name};
use crate::islands::chat::glyph;
use crate::islands::choice::{self, Choice, Chooser};
use crate::islands::field::{self, Labelled};
use crate::islands::number::{self, Number};
use crate::islands::ui::ai_badge::{kind_glyph, kind_key, kind_text};
use crate::words::{self, Lang};
use central_api::ranked::ai::MAX_GAMES;

/// The mind's choice for one that is typed.
const TYPED: &str = "";

/// What a copy takes along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Copied {
    /// The AI it is taken from, as the page names it.
    pub(super) name: String,
    pub(super) decks: Vec<DeckLine>,
    pub(super) guidance: Option<String>,
    pub(super) changes: Option<DeckChanges>,
}

/// The form as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Draft {
    pub(super) fields: Fields,
    /// The mind is typed instead of chosen.
    typed: bool,
    /// The starting rating of each format, in `Format::ALL`'s order.
    elo: [String; 3],
}

impl Draft {
    pub(super) fn fresh() -> Self {
        Draft {
            fields: Fields {
                profile: "house:expert".to_owned(),
                ..Fields::fresh()
            },
            typed: false,
            elo: Default::default(),
        }
    }

    /// A copy's: the limits and the label of the one it is taken from, a
    /// name of its own.
    pub(super) fn copy_of(fields: Fields) -> Self {
        Draft {
            fields: Fields {
                name: String::new(),
                ..fields
            },
            ..Self::fresh()
        }
    }

    /// The new AI, checked by Central's own rules; else the words for the
    /// first field that breaks one, and that field's part of its id.
    fn plan(
        &self,
        lang: Lang,
        copied: Option<&Copied>,
    ) -> Result<NewAi, (&'static str, &'static str)> {
        let settings = self.fields.settings(lang)?;
        if AiKind::of_profile(&settings.profile) != Some(settings.kind) {
            return Err((words::ai_invalid_profile(lang), "profile"));
        }
        let tag = self
            .fields
            .tag()
            .map_err(|()| (words::ai_invalid_tag(lang), "tag"))?;
        let mut ratings = Vec::new();
        for (at, format) in Format::ALL.into_iter().enumerate() {
            match standing::typed(&self.elo[at]) {
                Ok(Some(elo)) if valid_start_elo(elo) => ratings.push(StartRating { format, elo }),
                Ok(None) => {}
                _ => return Err((words::ai_invalid_elo(lang), elo_field(format))),
            }
        }
        let model = settings.kind == AiKind::Model;
        let decks = copied.map_or_else(Vec::new, |copied| {
            copied
                .decks
                .iter()
                .map(|deck| NewDeck {
                    format: deck.format,
                    name: Some(deck.name.clone()),
                    source: DeckSource::Copy { deck: deck.id },
                })
                .collect()
        });
        Ok(NewAi {
            settings,
            tag,
            ratings,
            decks,
            guidance: copied.and_then(|c| c.guidance.clone()).filter(|_| model),
            changes: copied.and_then(|c| c.changes.clone()).filter(|_| model),
        })
    }
}

/// A starting rating's part of its field's id.
const fn elo_field(format: Format) -> &'static str {
    match format {
        Format::Standard => "elo-standard",
        Format::Highlander => "elo-highlander",
        Format::Commander => "elo-commander",
    }
}

/// The form's signals.
#[derive(Clone, Copy)]
pub(super) struct Create {
    pub(super) lang: Lang,
    pub(super) acts: Acts,
    pub(super) draft: RwSignal<Draft>,
    /// The minds the runners named, by profile.
    pub(super) minds: Signal<Vec<String>>,
    /// What it takes along, on another AI's page.
    pub(super) copied: Signal<Option<Copied>>,
}

impl Create {
    fn submit(self) {
        let lang = self.lang;
        let copied = self.copied.get_untracked();
        match self.draft.get_untracked().plan(lang, copied.as_ref()) {
            Ok(plan) => self.acts.start(Act {
                at: Place::Create,
                requests: vec![Step::Ai(AiAdmin::Create {
                    plan: Box::new(plan),
                })],
                question: None,
                action: words::ai_create(lang),
                done: words::ai_created_done(lang),
                conflict: words::ai_create_conflict(lang),
                from: "#ai-submit-new".to_owned(),
            }),
            Err((text, at)) => self
                .acts
                .refuse(Place::Create, text, format!("#ai-new-{at}")),
        }
    }

    fn put(self, change: impl FnOnce(&mut Fields)) {
        self.draft.update(|draft| change(&mut draft.fields));
    }
}

/// The kind and the mind: the levels of the house, what the runners named,
/// or a name typed by hand.
fn mind_view(c: Create) -> AnyView {
    let lang = c.lang;
    // each kind with the mark it wears beside an AI player's name
    let kinds = KINDS
        .into_iter()
        .map(|kind| Choice {
            value: kind_key(kind).into(),
            label: kind_text(lang, kind).into(),
            mark: kind_glyph(kind),
        })
        .collect();
    let kind = Chooser {
        id: "ai-new-kind".into(),
        label: words::ai_kind(lang),
        hint: Some(words::ai_kind_hint(lang)),
    };
    let choose_kind = move |chosen: String| {
        let chosen = KINDS
            .into_iter()
            .find(|kind| kind_key(*kind) == chosen)
            .unwrap_or(AiKind::House);
        let first = c
            .minds
            .with_untracked(|minds| of_kind(minds, chosen).next());
        c.draft.update(|draft| {
            draft.typed = first.is_none();
            draft.fields.kind = chosen;
            draft.fields.profile =
                first.unwrap_or_else(|| format!("{}:", chosen.as_str().unwrap_or("house")));
        });
    };
    let kind_now = Memo::new(move |_| c.draft.with(|draft| draft.fields.kind));
    let typed = Memo::new(move |_| c.draft.with(|draft| draft.typed));
    // drawn again for another kind alone, never while something is typed
    let minds = move || {
        let kind = kind_now.get();
        let mut choices: Vec<Choice> = c.minds.with(|minds| {
            of_kind(minds, kind)
                .map(|mind| Choice {
                    label: mind
                        .split_once(':')
                        .map_or_else(|| mind.clone(), |(_, level)| level.to_owned())
                        .into(),
                    value: mind.into(),
                    mark: kind_glyph(kind),
                })
                .collect()
        });
        choices.push(Choice {
            value: TYPED.into(),
            label: words::ai_mind_typed(lang).into(),
            mark: glyph::PENCIL,
        });
        let what = Chooser {
            id: "ai-new-mind".into(),
            label: words::ai_mind(lang),
            hint: Some(words::ai_mind_hint(lang)),
        };
        let now = move || {
            c.draft.with(|draft| {
                if draft.typed {
                    TYPED.to_owned()
                } else {
                    draft.fields.profile.clone()
                }
            })
        };
        let choose = move |chosen: String| {
            c.draft.update(|draft| {
                draft.typed = chosen == TYPED;
                if !draft.typed {
                    draft.fields.profile = chosen;
                }
            });
        };
        choice::field(lang, what, choices, now, choose)
    };
    let by_hand = move || {
        typed.get().then(|| {
            let profile = Labelled {
                id: "ai-new-profile",
                label: words::ai_profile(lang),
                hint: Some(words::ai_profile_hint(lang)),
                mark: glyph::BOT,
                auto: "off",
                max: "61",
            };
            field::labelled(
                lang,
                profile,
                move || c.draft.with(|draft| draft.fields.profile.clone()),
                move |value| c.put(|fields| fields.profile = value),
            )
        })
    };
    view! {
        <div class="admin-pair">
            {choice::field(lang, kind, kinds, move || kind_key(kind_now.get()).to_owned(), choose_kind)}
            <div>{minds}</div>
        </div>
        {by_hand}
    }
    .into_any()
}

/// The minds of one kind, in the order Central lists them.
fn of_kind(minds: &[String], kind: AiKind) -> impl Iterator<Item = String> + '_ {
    minds
        .iter()
        .filter(move |mind| AiKind::of_profile(mind) == Some(kind))
        .cloned()
}

/// Who it is: name and tag, and the label beside the name.
fn who_view(c: Create) -> AnyView {
    let lang = c.lang;
    let name = Labelled {
        id: "ai-new-name",
        label: words::ai_name(lang),
        hint: Some(words::ai_name_hint(lang)),
        mark: glyph::ID_CARD,
        auto: "off",
        max: "16",
    };
    let tag = Labelled {
        id: "ai-new-tag",
        label: words::ai_tag(lang),
        hint: Some(words::ai_tag_hint(lang)),
        mark: glyph::HASH,
        auto: "off",
        max: "9",
    };
    let label = Labelled {
        id: "ai-new-label",
        label: words::ai_label(lang),
        hint: Some(words::ai_label_hint(lang)),
        mark: glyph::PENCIL,
        auto: "off",
        max: "80",
    };
    view! {
        <div class="admin-pair">
            {field::labelled(lang, name, move || c.draft.with(|d| d.fields.name.clone()), move |value| c.put(|f| f.name = value))}
            {field::labelled(lang, tag, move || c.draft.with(|d| d.fields.tag.clone()), move |value| c.put(|f| f.tag = value))}
        </div>
        {mind_view(c)}
        {field::labelled(lang, label, move || c.draft.with(|d| d.fields.label.clone()), move |value| c.put(|f| f.label = value))}
    }
    .into_any()
}

/// Its limits, and the rating it starts with in each format.
fn numbers_view(c: Create) -> AnyView {
    let lang = c.lang;
    let games = Number {
        id: "ai-new-games".into(),
        label: words::ai_max_games(lang),
        hint: None,
        mark: glyph::LAYERS,
        min: 1,
        max: u64::from(MAX_GAMES),
    };
    let daily = Number {
        id: "ai-new-daily".into(),
        label: words::ai_daily_games(lang),
        hint: Some(words::ai_daily_games_hint(lang)),
        mark: glyph::CALENDAR,
        min: 0,
        max: DAILY_MOST,
    };
    let ratings = Format::ALL
        .into_iter()
        .enumerate()
        .map(|(at, format)| {
            let what = Number {
                id: format!("ai-new-{}", elo_field(format)).into(),
                label: format_name(format),
                hint: None,
                mark: glyph::TROPHY,
                min: standing::ELO.0,
                max: standing::ELO.1,
            };
            let place = standing::line(lang, format!("ai-new-{}-place", elo_field(format)), move || {
                (format, c.draft.with(|d| d.elo[at].clone()))
            });
            view! {
                <div>
                    {number::field(lang, what, move || c.draft.with(|d| d.elo[at].clone()), move |value| c.draft.update(|d| d.elo[at] = value))}
                    {place}
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="ai-numbers">
            {number::field(lang, games, move || c.draft.with(|d| d.fields.max_games.clone()), move |value| c.put(|f| f.max_games = value))}
            {number::field(lang, daily, move || c.draft.with(|d| d.fields.daily.clone()), move |value| c.put(|f| f.daily = value))}
        </div>
        <fieldset class="ai-group">
            <legend class="field-label">
                <span>{words::ai_start_elo(lang)}</span>
                {field::help(lang, "ai-new-elo-hint".to_owned(), words::ai_start_elo(lang), words::ai_start_elo_hint(lang))}
            </legend>
            <div class="admin-trio">{ratings}</div>
        </fieldset>
    }
    .into_any()
}

/// The form, without the card around it.
pub(super) fn form(c: Create) -> AnyView {
    let lang = c.lang;
    let along = move || {
        c.copied.get().map(|copied| {
            let decks = words::number(lang, u64::try_from(copied.decks.len()).unwrap_or(u64::MAX));
            let model = c.draft.with(|draft| draft.fields.kind == AiKind::Model);
            let extra = (model && (copied.guidance.is_some() || copied.changes.is_some()))
                .then(|| words::ai_copy_rules(lang));
            view! {
                <p class="meta" id="ai-copy-along">
                    {words::ai_copy_along(lang, &copied.name, &decks)}" "{extra}
                </p>
            }
        })
    };
    view! {
        <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            c.submit();
        }>
            {along}
            {who_view(c)}
            {numbers_view(c)}
            {c.acts.wrong(Place::Create)}
            <p class="actions" hidden=move || !c.acts.idle(Place::Create)>
                <button type="submit" class="button primary" id="ai-submit-new">{glyph::glyph(glyph::PLUS)}<span>{words::ai_create(lang)}</span></button>
            </p>
        </form>
        {c.acts.panel(Place::Create)}
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::admin::ai::CheckState;

    fn typed() -> Draft {
        let mut draft = Draft::fresh();
        draft.fields.name = "Inselfreund".into();
        draft.fields.label = "Haus-KI".into();
        draft
    }

    /// A new AI is checked by Central's rules before anything is sent, the
    /// first broken one said at its field, and its starting ratings go with
    /// it, an empty one left out.
    #[test]
    fn a_new_ai_is_checked_before_it_is_sent() {
        let lang = Lang::En;
        let mut draft = typed();
        draft.elo[1] = "1800".into();
        let plan = draft.plan(lang, None).expect("valid");
        assert_eq!(plan.settings.profile, "house:expert");
        assert_eq!(
            plan.ratings,
            [StartRating {
                format: Format::Highlander,
                elo: 1_800
            }]
        );
        assert!(plan.valid() && plan.decks.is_empty());
        draft.elo[2] = "2240".into();
        assert_eq!(
            draft.plan(lang, None).map_err(|(_, at)| at),
            Err("elo-commander")
        );
        // a mind of another kind than chosen
        let mut other = typed();
        other.fields.profile = "net:first".into();
        assert_eq!(other.plan(lang, None).map_err(|(_, at)| at), Err("profile"));
    }

    /// A copy takes the decks along, and the prompt and the rules only for
    /// another language model.
    #[test]
    fn a_copy_takes_the_prompt_to_a_language_model_alone() {
        let lang = Lang::En;
        let copied = Copied {
            name: "Other#1a2b".into(),
            decks: vec![DeckLine {
                id: [7; 16],
                format: Format::Standard,
                name: "Inseln".into(),
                version: 3,
                copies: 60,
                in_draw: true,
                check: CheckState::Passed,
                changed_at: 0,
                by_model: false,
                reserve: 0,
                exchanges: 0,
            }],
            guidance: Some("No combos.".into()),
            changes: None,
        };
        let house = typed().plan(lang, Some(&copied)).expect("valid");
        assert_eq!(house.guidance, None);
        assert_eq!(
            house.decks,
            [NewDeck {
                format: Format::Standard,
                name: Some("Inseln".into()),
                source: DeckSource::Copy { deck: [7; 16] }
            }]
        );
        let mut model = typed();
        model.fields.kind = AiKind::Model;
        model.fields.profile = "model:haiku".into();
        model.fields.daily = "40".into();
        let model = model.plan(lang, Some(&copied)).expect("valid");
        assert_eq!(model.guidance.as_deref(), Some("No combos."));
        assert!(model.valid());
    }
}
