//! What holds for the AIs of the upper leagues (`docs/play/ai-setup.md` §13), on
//! the AI players' list: how many each league is to have and how hard they
//! think, the language models they take, and each provider's ways and
//! limits. Keys and sign-ins are never entered here: they stay beside the
//! runner, which says how each way stands.

use central_api::admin::ai::AiAdmin;
use central_api::admin::ai::league::{Board, LeagueAdmin, LeagueLine, PathLine, ProviderLine};
use central_api::ranked::League;
use central_api::ranked::ai::league::{
    Effort, LEAGUES, LeaguePlan, Limits, MAX_LEAGUE_PLAYERS, MAX_MODELS, Model, Path, PathState,
    Provider,
};
use leptos::prelude::*;

use super::act::{Act, Acts, Place, Question, Step};
use crate::islands::account::when;
use crate::islands::admin::parts;
use crate::islands::chat::glyph;
use crate::islands::choice::{self, Choice, Chooser};
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::islands::number::{self, Number};
use crate::islands::ranked::choice::league_key;
use crate::islands::ui::badges::league_name;
use crate::words::{self, Lang};

/// The most US dollars a month and a day a limit's field takes.
const MONTH_MOST: u64 = 10_000;
const DAY_MOST: u64 = 1_000;

/// A model's form as typed. `key` is fixed once the model is there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Typed {
    /// It is there already: its key and its provider stay.
    held: bool,
    key: String,
    provider: Provider,
    model: String,
    label: String,
    from: League,
    paths: Vec<Path>,
    plays: bool,
    substitute: String,
}

impl Typed {
    fn fresh() -> Self {
        Typed {
            held: false,
            key: String::new(),
            provider: Provider::Openai,
            model: String::new(),
            label: String::new(),
            from: League::Platinum,
            paths: vec![Path::Subscription, Path::Key],
            plays: true,
            substitute: String::new(),
        }
    }

    fn of(model: &Model) -> Self {
        Typed {
            held: true,
            key: model.key.clone(),
            provider: model.provider,
            model: model.model.clone(),
            label: model.label.clone(),
            from: model.from,
            paths: model.paths.clone(),
            plays: model.plays,
            substitute: model.substitute.map_or_default(|at| at.to_string()),
        }
    }

    /// Another provider: only the first two have a subscription.
    fn on(&mut self, provider: Provider) {
        self.provider = provider;
        if !matches!(provider, Provider::Anthropic | Provider::Openai) {
            self.paths = vec![Path::Key];
        }
    }

    /// The model, or the field that breaks a rule of Central's.
    fn read(&self) -> Result<Model, &'static str> {
        let substitute = match self.substitute.trim() {
            "" => None,
            typed => Some(typed.parse().map_err(|_| "#ai-model-substitute")?),
        };
        let model = Model {
            key: self.key.trim().to_owned(),
            provider: self.provider,
            model: self.model.trim().to_owned(),
            label: self.label.trim().to_owned(),
            from: self.from,
            paths: self.paths.clone(),
            plays: self.plays,
            substitute,
        };
        if model.valid() {
            return Ok(model);
        }
        let with = |change: fn(&mut Model)| {
            let mut model = model.clone();
            change(&mut model);
            model.valid()
        };
        Err(if with(|m| m.paths = vec![Path::Key]) {
            "#ai-model-paths"
        } else if with(|m| m.key = "x".into()) {
            "#ai-model-key"
        } else if with(|m| m.label = "x".into()) {
            "#ai-model-label"
        } else if with(|m| m.substitute = None) {
            "#ai-model-substitute"
        } else {
            "#ai-model-id"
        })
    }
}

/// A provider's limits as typed: whole US dollars, empty for no limit.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    provider: Provider,
    daily: String,
    at_once: String,
    month: String,
    day: String,
}

impl Kept {
    fn of(limits: &Limits) -> Self {
        let dollars = |cents: Option<u32>| cents.map_or_default(|c| c.div_ceil(100).to_string());
        Kept {
            provider: limits.provider,
            daily: limits.subscription_daily.map_or_default(|n| n.to_string()),
            at_once: limits.subscription_at_once.to_string(),
            month: dollars(limits.month_cents),
            day: dollars(limits.day_cents),
        }
    }

    /// The limits, or the part of the field's id that breaks a rule.
    fn read(&self) -> Result<Limits, &'static str> {
        fn optional<T: std::str::FromStr>(
            typed: &str,
            at: &'static str,
        ) -> Result<Option<T>, &'static str> {
            match typed.trim() {
                "" => Ok(None),
                typed => typed.parse().map(Some).map_err(|_| at),
            }
        }
        let cents = |typed: &str, most: u64, at| -> Result<Option<u32>, &'static str> {
            optional::<u32>(typed, at)?
                .map(|dollars| {
                    ((1..=most).contains(&u64::from(dollars)))
                        .then(|| dollars * 100)
                        .ok_or(at)
                })
                .transpose()
        };
        let limits = Limits {
            provider: self.provider,
            subscription_daily: optional(&self.daily, "daily")?,
            subscription_at_once: self.at_once.trim().parse().map_err(|_| "at-once")?,
            month_cents: cents(&self.month, MONTH_MOST, "month")?,
            day_cents: cents(&self.day, DAY_MOST, "day")?,
        };
        if limits.valid() {
            return Ok(limits);
        }
        let mut other = limits;
        other.subscription_at_once = 1;
        Err(if other.valid() { "at-once" } else { "daily" })
    }
}

/// The part's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct Leagues {
    lang: Lang,
    acts: Acts,
    board: RwSignal<Option<Board>>,
    /// How many players each league is to have, as typed, and its effort.
    plans: RwSignal<Vec<(League, String, Effort)>>,
    limits: RwSignal<Vec<Kept>>,
    /// The model whose form stands open.
    model: RwSignal<Option<Typed>>,
}

impl Leagues {
    pub(super) fn new(lang: Lang, acts: Acts) -> Self {
        Leagues {
            lang,
            acts,
            board: RwSignal::new(None),
            plans: RwSignal::new(Vec::new()),
            limits: RwSignal::new(Vec::new()),
            model: RwSignal::new(None),
        }
    }

    /// The board was read; `refill` puts it into the forms.
    pub(super) fn read(self, board: Board, refill: bool) {
        if refill || self.board.with_untracked(Option::is_none) {
            self.plans.set(
                board
                    .leagues
                    .iter()
                    .map(|l| (l.plan.league, l.plan.players.to_string(), l.plan.effort))
                    .collect(),
            );
            self.limits.set(
                board
                    .providers
                    .iter()
                    .map(|p| Kept::of(&p.limits))
                    .collect(),
            );
        }
        self.board.set(Some(board));
    }

    /// The model's form is saved: it closes.
    pub(super) fn done(self) {
        self.model.set(None);
    }

    fn act(self, at: Place, requests: Vec<LeagueAdmin>, from: &str) -> Act {
        let lang = self.lang;
        Act {
            at,
            requests: requests
                .into_iter()
                .map(|request| Step::Ai(AiAdmin::League(request)))
                .collect(),
            question: None,
            action: words::ai_save(lang),
            done: words::ai_leagues_saved(lang),
            conflict: words::ai_league_conflict(lang),
            from: from.to_owned(),
        }
    }

    /// The leagues' submit: a request for each that changed.
    fn save_plans(self) {
        let mut plans = Vec::new();
        for (league, players, effort) in self.plans.get_untracked() {
            let read = players
                .trim()
                .parse()
                .ok()
                .filter(|n| *n <= MAX_LEAGUE_PLAYERS);
            let Some(players) = read else {
                self.acts.refuse(
                    Place::Leagues,
                    words::ai_league_invalid(self.lang),
                    format!("#ai-league-{}", league_key(league)),
                );
                return;
            };
            plans.push(LeaguePlan {
                league,
                players,
                effort,
            });
        }
        let changed: Vec<_> = self.board.with_untracked(|board| {
            let held = board.as_ref().map_or(&[][..], |board| &board.leagues);
            plans
                .into_iter()
                .filter(|plan| !held.iter().any(|line| line.plan == *plan))
                .map(|plan| LeagueAdmin::SetLeague { plan })
                .collect()
        });
        if changed.is_empty() {
            self.acts.refuse(
                Place::Leagues,
                words::ai_nothing_new(self.lang),
                "#ai-leagues-save",
            );
            return;
        }
        self.acts
            .start(self.act(Place::Leagues, changed, "#ai-leagues-save"));
    }

    /// "Create the missing": its question.
    fn fill(self, missing: u32) {
        let lang = self.lang;
        self.acts.start(Act {
            question: Some(Question {
                title: words::ai_fill_title(lang, u64::from(missing)),
                text: words::ai_fill_text(lang).to_owned(),
                danger: false,
            }),
            action: words::ai_fill(lang),
            done: words::ai_filled(lang),
            ..self.act(Place::Leagues, vec![LeagueAdmin::Fill], "#ai-leagues-fill")
        });
    }

    fn save_model(self) {
        let Some(typed) = self.model.get_untracked() else {
            return;
        };
        match typed.read() {
            Ok(model) => self.acts.start(self.act(
                Place::Models,
                vec![LeagueAdmin::SetModel { model }],
                "#ai-model-save",
            )),
            Err(at) => self
                .acts
                .refuse(Place::Models, words::ai_model_invalid(self.lang), at),
        }
    }

    /// "Remove" of a model: its question.
    fn remove_model(self, model: &Model) {
        let lang = self.lang;
        self.acts.start(Act {
            question: Some(Question {
                title: words::ai_model_remove_title(lang, &model.label),
                text: words::ai_model_remove_text(lang).to_owned(),
                danger: true,
            }),
            action: words::ai_remove(lang),
            conflict: words::ai_model_plays_now(lang),
            ..self.act(
                Place::Models,
                vec![LeagueAdmin::RemoveModel {
                    key: model.key.clone(),
                }],
                "#ai-models-title",
            )
        });
    }

    fn save_limits(self) {
        let mut all = Vec::new();
        for kept in self.limits.get_untracked() {
            match kept.read() {
                Ok(limits) => all.push(limits),
                Err(at) => {
                    let at = format!("#ai-limit-{}-{at}", kept.provider.as_str());
                    self.acts
                        .refuse(Place::Providers, words::ai_limits_invalid(self.lang), at);
                    return;
                }
            }
        }
        let changed: Vec<_> = self.board.with_untracked(|board| {
            let held = board.as_ref().map_or(&[][..], |board| &board.providers);
            all.into_iter()
                .filter(|limits| !held.iter().any(|line| line.limits == *limits))
                .map(|limits| LeagueAdmin::SetLimits { limits })
                .collect()
        });
        if changed.is_empty() {
            self.acts.refuse(
                Place::Providers,
                words::ai_nothing_new(self.lang),
                "#ai-providers-save",
            );
            return;
        }
        self.acts
            .start(self.act(Place::Providers, changed, "#ai-providers-save"));
    }
}

pub(super) const fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => "Anthropic",
        Provider::Openai => "OpenAI",
        Provider::Google => "Google",
        Provider::Deepseek => "DeepSeek",
        Provider::Mistral => "Mistral",
    }
}

fn effort_text(lang: Lang, effort: Effort) -> &'static str {
    match effort {
        Effort::Low => words::ai_effort_low(lang),
        Effort::Medium => words::ai_effort_medium(lang),
        Effort::High => words::ai_effort_high(lang),
    }
}

fn path_text(lang: Lang, path: Path) -> &'static str {
    match path {
        Path::Subscription => words::ai_path_subscription(lang),
        Path::Key => words::ai_path_key(lang),
    }
}

/// The ways in their order: "Subscription, then API key".
fn paths_text(lang: Lang, paths: &[Path]) -> String {
    match paths {
        [first, second] => {
            words::ai_path_then(lang, path_text(lang, *first), path_text(lang, *second))
        }
        [only] => path_text(lang, *only).to_owned(),
        _ => String::new(),
    }
}

/// How a way stands, as its runner last said: a pill and what it is about.
pub(super) fn path_line(lang: Lang, line: &PathLine) -> AnyView {
    let (tone, state) = match line.state {
        PathState::Working => ("pill ok", words::ai_way_working(lang)),
        PathState::Missing => ("pill", words::ai_way_missing(lang)),
        PathState::QuotaUsed => ("pill", words::ai_way_quota(lang)),
        PathState::SignInRefused => ("pill bad", words::ai_way_refused(lang)),
        PathState::SpendLimit => ("pill", words::ai_way_spent(lang)),
        PathState::NotReachable => ("pill bad", words::ai_way_unreachable(lang)),
        PathState::Other => ("pill bad", words::ai_way_other(lang)),
    };
    let more = [
        line.until
            .map(|at| words::ai_way_until(lang, &when(lang, at))),
        line.games_today
            .map(|games| words::ai_way_games(lang, u64::from(games))),
        line.month_cents.map(|cents| {
            let dollars = words::number(lang, u64::from(cents / 100));
            words::ai_way_month(lang, &format!("{dollars}.{:02}", cents % 100))
        }),
        Some(words::ai_way_said(lang, &when(lang, line.at))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    view! {
        <p class="ai-way"><strong>{path_text(lang, line.path)}</strong>" "<span class=tone>{state}</span>" "
            <span class="meta">{more}</span></p>
    }
    .into_any()
}

/// A choice of a few under one label.
fn select<T: Copy + PartialEq + Send + Sync + 'static>(
    lang: Lang,
    (id, label, hint): (String, &'static str, Option<&'static str>),
    of: Vec<(T, &'static str, String)>,
    now: impl Fn() -> T + Send + Sync + 'static,
    set: impl Fn(T) + Send + Sync + 'static,
) -> AnyView {
    let choices = of
        .iter()
        .map(|(_, key, text)| Choice {
            value: (*key).into(),
            label: text.clone().into(),
            mark: glyph::SLIDERS,
        })
        .collect();
    let values: Vec<_> = of.into_iter().map(|(one, key, _)| (one, key)).collect();
    let shown = values.clone();
    choice::field(
        lang,
        Chooser {
            id: id.into(),
            label,
            hint,
        },
        choices,
        move || {
            let now = now();
            shown
                .iter()
                .find(|(one, _)| *one == now)
                .map_or_default(|(_, key)| (*key).to_owned())
        },
        move |chosen| {
            if let Some((one, _)) = values.iter().find(|(_, key)| *key == chosen) {
                set(*one);
            }
        },
    )
}

/// The upper leagues to choose from.
pub(super) fn league_choice(
    lang: Lang,
    id: &'static str,
    label: &'static str,
    now: impl Fn() -> League + Send + Sync + 'static,
    set: impl Fn(League) + Send + Sync + 'static,
) -> AnyView {
    let of = LEAGUES
        .into_iter()
        .map(|league| {
            (
                league,
                league_key(league),
                league_name(lang, league).to_owned(),
            )
        })
        .collect();
    select(lang, (id.to_owned(), label, None), of, now, set)
}

/// One league: what is there, and what is wanted.
fn league_row(l: Leagues, line: &LeagueLine) -> AnyView {
    let lang = l.lang;
    let league = line.plan.league;
    let decks = line
        .decks
        .iter()
        .map(|(format, decks)| {
            format!(
                "{} {}",
                super::format_name(*format),
                words::number(lang, u64::from(*decks))
            )
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let players = Number {
        id: format!("ai-league-{}", league_key(league)).into(),
        label: words::ai_league_players(lang),
        hint: None,
        mark: glyph::BOT,
        min: 0,
        max: u64::from(MAX_LEAGUE_PLAYERS),
    };
    let typed = move || {
        l.plans.with(|plans| {
            plans
                .iter()
                .find(|(one, ..)| *one == league)
                .map_or_default(|(_, players, _)| players.clone())
        })
    };
    let effort = move || {
        l.plans.with(|plans| {
            plans
                .iter()
                .find(|(one, ..)| *one == league)
                .map_or(Effort::Low, |(_, _, effort)| *effort)
        })
    };
    let change = move |change: &dyn Fn(&mut String, &mut Effort)| {
        l.plans.update(|plans| {
            if let Some((_, players, effort)) = plans.iter_mut().find(|(one, ..)| *one == league) {
                change(players, effort);
            }
        });
    };
    let efforts = [Effort::Low, Effort::Medium, Effort::High]
        .map(|effort| {
            (
                effort,
                effort.as_str(),
                effort_text(lang, effort).to_owned(),
            )
        })
        .to_vec();
    view! {
        <li class="ai-league">
            <div class="ai-league-who">
                <h3>{league_name(lang, league)}</h3>
                <p class="meta">{words::ai_league_present(lang, &words::number(lang, u64::from(line.present)))}<br />{words::ai_league_decks(lang, &decks)}</p>
            </div>
            {number::field(lang, players, typed, move |value| change(&|players, _| players.clone_from(&value)))}
            {select(lang, (format!("ai-effort-{}", league_key(league)), words::ai_effort(lang), None), efforts, effort,
                move |chosen| change(&|_, effort| *effort = chosen))}
        </li>
    }
    .into_any()
}

/// The leagues' card.
fn leagues_view(l: Leagues) -> AnyView {
    let lang = l.lang;
    let rows = move || {
        l.board.with(|board| {
            board.as_ref().map(|board| {
                board
                    .leagues
                    .iter()
                    .map(|line| league_row(l, line))
                    .collect_view()
            })
        })
    };
    let missing = Memo::new(move |_| {
        l.board
            .with(|board| board.as_ref().map_or(0, Board::missing))
    });
    view! {
        <section class="card" aria-labelledby="ai-leagues-title">
            {parts::head(glyph::TROPHY, "ai-leagues-title", words::ai_leagues(lang))}
            <p>{words::ai_leagues_lead(lang)}</p>
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                l.save_plans();
            }>
                <ul class="ai-leagues">{rows}</ul>
                {l.acts.wrong(Place::Leagues)}
                <p class="actions" hidden=move || !l.acts.idle(Place::Leagues)>
                    <button type="submit" class="button" id="ai-leagues-save">{glyph::glyph(glyph::SAVE)}<span>{words::ai_save(lang)}</span></button>
                    <button type="button" class="button quiet" id="ai-leagues-fill" hidden=move || missing.get() == 0 on:click=move |_| l.fill(missing.get_untracked())>
                        {glyph::glyph(glyph::USER_PLUS)}<span>{words::ai_fill(lang)}" ("{move || words::number(lang, u64::from(missing.get()))}")"</span></button>
                </p>
            </form>
            {l.acts.panel(Place::Leagues)}
        </section>
    }
    .into_any()
}

/// One model at a glance, with the way to its form.
fn model_row(l: Leagues, model: &Model) -> AnyView {
    let lang = l.lang;
    let facts = [
        provider_name(model.provider).to_owned(),
        words::ai_model_from(lang, league_name(lang, model.from)),
        paths_text(lang, &model.paths),
    ]
    .join(" · ");
    let substitute = model.substitute.map(|at| {
        view! { <span class="pill">{words::ai_model_stands_in(lang, &words::number(lang, u64::from(at)))}</span> }
    });
    let plays = (!model.plays)
        .then(|| view! { <span class="pill off">{words::ai_model_plays_not(lang)}</span> });
    let (opened, removed) = (model.clone(), model.clone());
    view! {
        <li class="ai-deck">
            <div class="ai-deck-head">
                <div class="ai-deck-who">
                    <h3>{model.label.clone()}</h3>
                    <p class="meta"><code translate="no">{model.model.clone()}</code>" · "{facts}</p>
                </div>
                <p class="pills">{plays}{substitute}</p>
                <p class="ai-deck-acts">
                    <button type="button" class="button quiet button-sm" on:click=move |_| {
                        l.model.set(Some(Typed::of(&opened)));
                        focus::after_render("#ai-model-id");
                    }>{glyph::glyph(glyph::PENCIL)}<span>{words::ai_model_change(lang)}</span></button>
                    <button type="button" class="button danger button-sm" aria-label=words::ai_remove(lang) title=words::ai_remove(lang)
                        on:click=move |_| l.remove_model(&removed)>{glyph::glyph(glyph::TRASH_2)}</button>
                </p>
            </div>
        </li>
    }
    .into_any()
}

/// The ways to a model, in the order they are tried.
fn paths_choice(l: Leagues) -> AnyView {
    let lang = l.lang;
    let orders = [
        ("subscription,key", vec![Path::Subscription, Path::Key]),
        ("key,subscription", vec![Path::Key, Path::Subscription]),
        ("subscription", vec![Path::Subscription]),
        ("key", vec![Path::Key]),
    ];
    let (shown, taken) = (orders.clone(), orders.clone());
    choice::field(
        lang,
        Chooser {
            id: "ai-model-paths".into(),
            label: words::ai_model_paths(lang),
            hint: Some(words::ai_model_paths_hint(lang)),
        },
        orders
            .iter()
            .map(|(value, paths)| Choice {
                value: (*value).into(),
                label: paths_text(lang, paths).into(),
                mark: glyph::SLIDERS,
            })
            .collect(),
        move || {
            l.model.with(|typed| {
                let paths = typed.as_ref().map_or(&[][..], |typed| &typed.paths);
                shown
                    .iter()
                    .find(|(_, order)| order == paths)
                    .map_or_default(|(value, _)| (*value).to_owned())
            })
        },
        move |chosen| {
            if let Some((_, order)) = taken.iter().find(|(value, _)| *value == chosen) {
                l.model.update(|typed| {
                    if let Some(typed) = typed {
                        typed.paths.clone_from(order);
                    }
                });
            }
        },
    )
}

/// A model's form.
fn model_form(l: Leagues, held: bool) -> AnyView {
    let lang = l.lang;
    let read = move |of: fn(&Typed) -> String| {
        move || l.model.with(|typed| typed.as_ref().map_or_default(of))
    };
    let put = move |to: fn(&mut Typed, String)| {
        move |value: String| {
            l.model.update(|typed| {
                if let Some(typed) = typed {
                    to(typed, value);
                }
            });
        }
    };
    let text = |id, label, hint, max| Labelled {
        id,
        label,
        hint,
        mark: glyph::PENCIL,
        auto: "off",
        max,
    };
    let key = text(
        "ai-model-key",
        words::ai_model_key(lang),
        Some(words::ai_model_key_hint(lang)),
        "40",
    );
    let id = text(
        "ai-model-id",
        words::ai_model_id(lang),
        Some(words::ai_model_id_hint(lang)),
        "64",
    );
    let label = text("ai-model-label", words::ai_label(lang), None, "40");
    let providers = Provider::ALL
        .map(|p| (p, p.as_str(), provider_name(p).to_owned()))
        .to_vec();
    let substitute = Number {
        id: "ai-model-substitute".into(),
        label: words::ai_model_substitute(lang),
        hint: Some(words::ai_model_substitute_hint(lang)),
        mark: glyph::ARROW_UP_DOWN,
        min: 1,
        max: MAX_MODELS as u64,
    };
    let fixed = (!held).then(|| {
        view! {
            {field::labelled(lang, key, read(|t| t.key.clone()), put(|t, value| t.key = value))}
            {select(lang, ("ai-model-provider".to_owned(), words::ai_provider(lang), None), providers,
                move || l.model.with(|t| t.as_ref().map_or(Provider::Openai, |t| t.provider)),
                move |provider| l.model.update(|t| if let Some(t) = t { t.on(provider); }))}
        }
    });
    view! {
        <form class="form ai-edit" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            l.save_model();
        }>
            <h3>{if held { words::ai_model_change(lang) } else { words::ai_model_new(lang) }}</h3>
            <div class="admin-pair">
                {fixed}
                {field::labelled(lang, id, read(|t| t.model.clone()), put(|t, value| t.model = value))}
                {field::labelled(lang, label, read(|t| t.label.clone()), put(|t, value| t.label = value))}
                {league_choice(lang, "ai-model-from", words::ai_model_lowest(lang),
                    move || l.model.with(|t| t.as_ref().map_or(League::Platinum, |t| t.from)),
                    move |league| l.model.update(|t| if let Some(t) = t { t.from = league; }))}
                {paths_choice(l)}
                {number::field(lang, substitute, read(|t| t.substitute.clone()), put(|t, value| t.substitute = value))}
            </div>
            <div class="check">
                <input id="ai-model-plays" type="checkbox" prop:checked=move || l.model.with(|t| t.as_ref().is_some_and(|t| t.plays))
                    on:change=move |ev| { let on = event_target_checked(&ev); l.model.update(|t| if let Some(t) = t { t.plays = on; }); } />
                <label for="ai-model-plays">{words::ai_model_plays(lang)}</label>
            </div>
            <p class="meta">{words::ai_model_effect(lang)}</p>
            <p class="actions" hidden=move || !l.acts.idle(Place::Models)>
                <button type="submit" class="button" id="ai-model-save">{glyph::glyph(glyph::SAVE)}<span>{words::ai_save(lang)}</span></button>
                <button type="button" class="button quiet" on:click=move |_| {
                    l.model.set(None);
                    focus::after_render("#ai-models-title");
                }>{words::ai_close(lang)}</button>
            </p>
        </form>
    }
    .into_any()
}

/// The models' card.
fn models_view(l: Leagues) -> AnyView {
    let lang = l.lang;
    let rows = move || {
        l.board.with(|board| {
            board.as_ref().map(|board| {
                board
                    .models
                    .iter()
                    .map(|model| model_row(l, model))
                    .collect_view()
            })
        })
    };
    // which form stands open, not what is typed in it: typing draws nothing
    let open = Memo::new(move |_| {
        l.model.with(|typed| {
            typed
                .as_ref()
                .map(|typed| (typed.held, typed.held.then(|| typed.key.clone())))
        })
    });
    let form = move || open.get().map(|(held, _)| model_form(l, held));
    let room = Memo::new(move |_| {
        l.board
            .with(|board| board.as_ref().is_some_and(Board::room))
    });
    view! {
        <section class="card" aria-labelledby="ai-models-title">
            {parts::head(glyph::CPU, "ai-models-title", words::ai_models(lang))}
            <p>{words::ai_models_lead(lang)}</p>
            <ul class="ai-decks">{rows}</ul>
            {form}
            {l.acts.wrong(Place::Models)}
            {l.acts.panel(Place::Models)}
            <p class="actions" hidden=move || open.with(Option::is_some) || !room.get()>
                <button type="button" class="button quiet" id="ai-model-new" on:click=move |_| {
                    l.model.set(Some(Typed::fresh()));
                    focus::after_render("#ai-model-key");
                }>{glyph::glyph(glyph::PLUS)}<span>{words::ai_model_new(lang)}</span></button>
            </p>
        </section>
    }
    .into_any()
}

/// One provider: how its ways stand and what it may be used for.
fn provider_row(l: Leagues, line: &ProviderLine) -> AnyView {
    let lang = l.lang;
    let provider = line.provider();
    let ways = if line.paths.is_empty() {
        view! { <p class="meta">{words::ai_way_unknown(lang)}</p> }.into_any()
    } else {
        line.paths
            .iter()
            .map(|path| path_line(lang, path))
            .collect_view()
            .into_any()
    };
    let number =
        |part: &str, label, hint, mark: &'static [glyph::Shape], (min, max): (u64, u64)| Number {
            id: format!("ai-limit-{}-{part}", provider.as_str()).into(),
            label,
            hint,
            mark,
            min,
            max,
        };
    let field = move |what: Number, get: fn(&Kept) -> String, put: fn(&mut Kept, String)| {
        number::field(
            lang,
            what,
            move || {
                l.limits.with(|all| {
                    all.iter()
                        .find(|kept| kept.provider == provider)
                        .map_or_default(get)
                })
            },
            move |value| {
                l.limits.update(|all| {
                    if let Some(kept) = all.iter_mut().find(|kept| kept.provider == provider) {
                        put(kept, value);
                    }
                });
            },
        )
    };
    // a subscription plays for these two alone
    let subscription = matches!(provider, Provider::Anthropic | Provider::Openai).then(|| {
        let daily = number(
            "daily",
            words::ai_limit_daily(lang),
            Some(words::ai_limit_none(lang)),
            glyph::CALENDAR,
            (1, 500),
        );
        let at_once = number(
            "at-once",
            words::ai_limit_at_once(lang),
            None,
            glyph::LAYERS,
            (1, 16),
        );
        view! {
            {field(daily, |k| k.daily.clone(), |k, value| k.daily = value)}
            {field(at_once, |k| k.at_once.clone(), |k, value| k.at_once = value)}
        }
    });
    let month = number(
        "month",
        words::ai_limit_month(lang),
        Some(words::ai_limit_none(lang)),
        glyph::GAUGE,
        (1, MONTH_MOST),
    );
    let day = number(
        "day",
        words::ai_limit_day(lang),
        Some(words::ai_limit_none(lang)),
        glyph::GAUGE,
        (1, DAY_MOST),
    );
    view! {
        <li class="ai-provider">
            <h3 translate="no">{provider_name(provider)}</h3>
            {ways}
            <div class="ai-numbers">
                {subscription}
                {field(month, |k| k.month.clone(), |k, value| k.month = value)}
                {field(day, |k| k.day.clone(), |k, value| k.day = value)}
            </div>
        </li>
    }
    .into_any()
}

/// The providers' card.
fn providers_view(l: Leagues) -> AnyView {
    let lang = l.lang;
    let rows = move || {
        l.board.with(|board| {
            board.as_ref().map(|board| {
                board
                    .providers
                    .iter()
                    .map(|line| provider_row(l, line))
                    .collect_view()
            })
        })
    };
    view! {
        <section class="card" aria-labelledby="ai-providers-title">
            {parts::head(glyph::GAUGE, "ai-providers-title", words::ai_ways(lang))}
            <p>{words::ai_ways_lead(lang)}</p>
            <p class="notice">{words::ai_ways_hard(lang)}</p>
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                l.save_limits();
            }>
                <ul class="ai-providers">{rows}</ul>
                {l.acts.wrong(Place::Providers)}
                <p class="actions" hidden=move || !l.acts.idle(Place::Providers)>
                    <button type="submit" class="button" id="ai-providers-save">{glyph::glyph(glyph::SAVE)}<span>{words::ai_save(lang)}</span></button>
                </p>
            </form>
            {l.acts.panel(Place::Providers)}
        </section>
    }
    .into_any()
}

/// The three cards.
pub(super) fn section(l: Leagues) -> AnyView {
    view! { {leagues_view(l)}{models_view(l)}{providers_view(l)} }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model is read by Central's rules, and the first broken field named.
    #[test]
    fn a_model_is_checked_field_by_field() {
        let good = Typed {
            key: "nova".into(),
            model: "nova-2.1-mini".into(),
            label: "Nova Mini".into(),
            substitute: " 2 ".into(),
            ..Typed::fresh()
        };
        let model = good.read().expect("valid");
        assert_eq!(model.substitute, Some(2));
        assert_eq!(Typed::of(&model).read(), Ok(model));
        let broken = |change: fn(&mut Typed)| {
            let mut typed = good.clone();
            change(&mut typed);
            typed.read().unwrap_err()
        };
        assert_eq!(broken(|t| t.key = "no space".into()), "#ai-model-key");
        assert_eq!(broken(|t| t.provider = Provider::Google), "#ai-model-paths");
        assert_eq!(broken(|t| t.model = String::new()), "#ai-model-id");
        assert_eq!(broken(|t| t.label = String::new()), "#ai-model-label");
        assert_eq!(
            broken(|t| t.substitute = "0".into()),
            "#ai-model-substitute"
        );
    }

    /// An empty limit is none; dollars are kept as cents.
    #[test]
    fn an_empty_limit_is_none() {
        let none = Limits {
            provider: Provider::Google,
            subscription_daily: None,
            subscription_at_once: 1,
            month_cents: None,
            day_cents: None,
        };
        let mut kept = Kept::of(&none);
        assert_eq!(kept.read(), Ok(none));
        kept.month = "30".into();
        assert_eq!(
            kept.read().map(|limits| limits.month_cents),
            Ok(Some(3_000))
        );
        kept.month = "0".into();
        assert_eq!(kept.read(), Err("month"));
        kept.month = String::new();
        kept.at_once = "17".into();
        assert_eq!(kept.read(), Err("at-once"));
    }
}
