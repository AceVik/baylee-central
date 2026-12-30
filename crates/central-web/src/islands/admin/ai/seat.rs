//! A language model's place in an upper league on its page
//! (`docs/play/ai-setup.md` §13): its league, its model and the rating it starts
//! a season with; how the ways to its model stand; and the names it
//! proposed, of which an administrator takes one.

use central_api::admin::ai::league::{LeagueAdmin, SeatLine, SeatPlan};
use central_api::admin::ai::{AiAdmin, AiSetup, MAX_HAND_ELO};
use central_api::ranked::League;
use central_api::ranked::ai::league::{Model, NameIdea, NameVerdict};
use leptos::prelude::*;

use super::act::{Act, Place, Question, Step};
use super::leagues::{league_choice, path_line, provider_name};
use super::one::One;
use super::over::{self, Over};
use super::standing::{LEAGUE_ELO, typed};
use super::{drafts, elo_text};
use crate::islands::account::when;
use crate::islands::admin::parts;
use crate::islands::chat::glyph;
use crate::islands::choice::{self, Choice, Chooser};
use crate::islands::number::{self, Number};
use crate::islands::ui::badges::league_name;
use crate::words::{self, Lang};

/// The place as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Spot {
    on: bool,
    league: League,
    model: String,
    elo: String,
}

impl Spot {
    pub(super) fn of(seat: Option<&SeatLine>) -> Self {
        seat.map_or_else(
            || Spot {
                on: false,
                league: League::Platinum,
                model: String::new(),
                elo: String::new(),
            },
            |seat| Spot {
                on: true,
                league: seat.plan.league,
                model: seat.plan.model.clone(),
                elo: seat.plan.start_elo.to_string(),
            },
        )
    }

    pub(super) fn same(&self, other: &Self) -> bool {
        self == other || (!self.on && !other.on)
    }

    /// The place, or the field that says too little.
    fn read(&self) -> Result<Option<SeatPlan>, &'static str> {
        if !self.on {
            return Ok(None);
        }
        if self.model.is_empty() {
            return Err("#ai-seat-model");
        }
        let start_elo = typed(&self.elo).ok().flatten().ok_or("#ai-seat-elo")?;
        Ok(Some(SeatPlan {
            league: self.league,
            model: self.model.clone(),
            start_elo,
        }))
    }
}

/// The leagues an AI's ratings hold now that are not the one it has its
/// place in.
pub(super) fn left(setup: &AiSetup) -> bool {
    setup.seat.as_ref().is_some_and(|seat| {
        setup
            .ratings
            .iter()
            .any(|rating| rating.rank.league != seat.plan.league)
    })
}

/// Its league as pills, for the list and the page's head.
pub(super) fn pills(lang: Lang, setup: &AiSetup) -> Option<AnyView> {
    let seat = setup.seat.as_ref()?;
    let left = left(setup)
        .then(|| view! { <span class="pill">{words::ai_seat_left(lang)}</span> }.into_any());
    let unnamed = (!seat.named)
        .then(|| view! { <span class="pill">{words::ai_seat_unnamed(lang)}</span> }.into_any());
    Some(
        view! {
            <span class="pill">{league_name(lang, seat.plan.league)}</span>{left}{unnamed}
        }
        .into_any(),
    )
}

impl One {
    /// The place's submit.
    fn save_seat(self) {
        let lang = self.cx.lang;
        let form = self.seat.get_untracked();
        let seat = match form.typed.read() {
            Ok(seat) => seat,
            Err(at) => {
                self.acts
                    .refuse(Place::Seat, words::ai_seat_invalid(lang), at);
                return;
            }
        };
        let question = Question {
            title: match &seat {
                Some(seat) => words::ai_seat_title(lang, league_name(lang, seat.league)),
                None => words::ai_seat_leave(lang).to_owned(),
            },
            text: match &seat {
                Some(_) => words::ai_seat_text(lang).to_owned(),
                None => words::ai_seat_leave_text(
                    lang,
                    &words::number(lang, u64::from(MAX_HAND_ELO.unsigned_abs())),
                ),
            },
            danger: false,
        };
        self.acts.start(Act {
            at: Place::Seat,
            requests: vec![Step::Ai(AiAdmin::League(LeagueAdmin::SetSeat {
                account: self.id,
                seat,
            }))],
            question: Some(question),
            action: words::ai_save(lang),
            done: words::ai_saved(lang),
            conflict: words::ai_seat_conflict(lang),
            from: "#ai-seat-save".to_owned(),
        });
    }

    fn name_act(self, request: AiAdmin, action: &'static str, done: &'static str) -> Act {
        Act {
            at: Place::Names,
            requests: vec![Step::Ai(request)],
            question: None,
            action,
            done,
            conflict: words::ai_name_taken_now(self.cx.lang),
            from: "#ai-names-title".to_owned(),
        }
    }

    fn ask_names(self) {
        let lang = self.cx.lang;
        self.acts.start(self.name_act(
            AiAdmin::AskNames { account: self.id },
            words::ai_names_ask(lang),
            words::ai_names_asked(lang),
        ));
    }

    /// "Take" of a proposed name: its question, with the name.
    fn take_name(self, name: &str) {
        let lang = self.cx.lang;
        self.acts.start(Act {
            question: Some(Question {
                title: words::ai_name_take_title(lang, name),
                text: words::ai_name_take_text(lang).to_owned(),
                danger: false,
            }),
            ..self.name_act(
                AiAdmin::SetName {
                    account: self.id,
                    name: name.to_owned(),
                },
                words::ai_name_take(lang),
                words::ai_saved(lang),
            )
        });
    }
}

/// The models to choose from: those that may play in the league, and the one
/// it has.
fn model_choice(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let form = one.seat;
    // the list is drawn anew for another league, not for every letter typed
    let league = Memo::new(move |_| form.with(|form| form.typed.league));
    let field = move || {
        let league = league.get();
        let has = form.with_untracked(|form| form.base().model.clone());
        let models: Vec<Model> = one.held.with(|held| {
            held.as_ref().map_or_else(Vec::new, |held| {
                held.models
                    .iter()
                    .filter(|model| model.from <= league || model.key == has)
                    .cloned()
                    .collect()
            })
        });
        let choices = models
            .iter()
            .map(|model| Choice {
                value: model.key.clone().into(),
                label: format!("{} · {}", model.label, provider_name(model.provider)).into(),
                mark: glyph::CPU,
            })
            .collect();
        choice::field(
            lang,
            Chooser {
                id: "ai-seat-model".into(),
                label: words::ai_seat_model(lang),
                hint: None,
            },
            choices,
            move || form.with(|form| form.typed.model.clone()),
            move |chosen| form.update(|form| form.typed.model = chosen),
        )
    };
    view! { {field} }.into_any()
}

/// The place set meanwhile.
fn newer(lang: Lang, form: &Over<Spot>) -> AnyView {
    let Some((_, held)) = form.newer() else {
        return ().into_any();
    };
    if !held.on {
        return view! { <p class="meta">{words::ai_seat_none(lang)}</p> }.into_any();
    }
    view! {
        <dl class="facts">
            {drafts::fact(words::ai_league(lang), league_name(lang, held.league).to_owned())}
            {drafts::fact(words::ai_seat_model(lang), held.model.clone())}
            {drafts::fact(words::ai_seat_elo(lang), held.elo.clone())}
        </dl>
    }
    .into_any()
}

/// What the runner said of the ways to its model, and since when it plays
/// with it.
fn state(lang: Lang, setup: &AiSetup) -> Option<AnyView> {
    let seat = setup.seat.as_ref()?;
    let since = seat
        .mind_since
        .map(|at| view! { <p class="meta">{words::ai_seat_since(lang, &when(lang, at))}</p> });
    let taken = view! {
        <p class="meta">
            {words::ai_seat_taken_over(
                lang,
                &words::number(lang, u64::from(seat.others_today)),
                &words::number(lang, u64::from(seat.house_today)),
            )}
        </p>
    };
    let ways = seat
        .paths
        .iter()
        .map(|line| path_line(lang, line))
        .collect_view();
    let left = left(setup).then(|| {
        let now = setup
            .ratings
            .iter()
            .map(|rating| {
                format!(
                    "{}: {} ({})",
                    super::format_name(rating.format),
                    league_name(lang, rating.rank.league),
                    elo_text(lang, rating.elo)
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        view! { <p class="notice">{words::ai_seat_left_text(lang)}" "{now}</p> }
    });
    Some(view! { {left}{since}{taken}{ways} }.into_any())
}

fn verdict_text(lang: Lang, verdict: NameVerdict) -> &'static str {
    match verdict {
        NameVerdict::Fine => words::ai_name_fine(lang),
        NameVerdict::Shape => words::ai_name_shape(lang),
        NameVerdict::Office => words::ai_name_office(lang),
        NameVerdict::Provider => words::ai_name_provider(lang),
        NameVerdict::Insult => words::ai_name_insult(lang),
        NameVerdict::Person => words::ai_name_person(lang),
        NameVerdict::Taken => words::ai_name_taken(lang),
        NameVerdict::Other => words::ai_name_other(lang),
    }
}

/// The names the model proposed: a text of the model's, shown as it is.
fn names(one: &One, setup: &AiSetup) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    if setup.names.is_empty() {
        let text = if setup.name_wanted {
            words::ai_names_waiting(lang)
        } else {
            words::ai_names_none(lang)
        };
        return view! { <p class="meta">{text}</p> }.into_any();
    }
    let rows = setup
        .names
        .iter()
        .map(|NameIdea { name, verdict }| {
            let taken = name.clone();
            let take = (*verdict == NameVerdict::Fine).then(|| {
                view! {
                    <button type="button" class="button quiet button-sm" on:click=move |_| one.take_name(&taken)>
                        {glyph::glyph(glyph::CHECK)}<span>{words::ai_name_take(lang)}</span></button>
                }
            });
            view! {
                <li class="ai-name"><strong><bdi translate="no">{name.clone()}</bdi></strong>" "
                    <span class="meta">{verdict_text(lang, *verdict)}</span>{take}</li>
            }
        })
        .collect_view();
    view! { <ul class="ai-names">{rows}</ul> }.into_any()
}

/// The names' part.
fn names_view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let held = move || {
        one.held
            .with(|held| held.as_ref().map(|held| names(&one, &held.setup)))
    };
    view! {
        <h3 class="ai-sub" id="ai-names-title" tabindex="-1">{words::ai_names(lang)}</h3>
        <p>{words::ai_names_lead(lang)}</p>
        {held}
        {one.acts.wrong(Place::Names)}
        <p class="actions" hidden=move || !one.acts.idle(Place::Names)>
            <button type="button" class="button quiet" id="ai-names-ask" on:click=move |_| one.ask_names()>
                {glyph::glyph(glyph::MESSAGE)}<span>{words::ai_names_ask(lang)}</span></button>
        </p>
        {one.acts.panel(Place::Names)}
    }
    .into_any()
}

/// The place's card.
pub(super) fn section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let form = one.seat;
    let on = Memo::new(move |_| form.with(|form| form.typed.on));
    let playing = Memo::new(move |_| {
        one.held
            .with(|held| held.as_ref().is_none_or(|held| held.player.enabled))
    });
    let elo = Number {
        id: "ai-seat-elo".into(),
        label: words::ai_seat_elo(lang),
        hint: Some(words::ai_seat_elo_hint(lang)),
        mark: glyph::TROPHY,
        min: LEAGUE_ELO.0,
        max: LEAGUE_ELO.1,
    };
    let held = move || {
        one.held
            .with(|held| held.as_ref().and_then(|held| state(lang, &held.setup)))
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-seat-title">
            {parts::head(glyph::TROPHY, "ai-seat-title", words::ai_league(lang))}
            <p>{words::ai_seat_lead(lang)}</p>
            {held}
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                one.save_seat();
            }>
                <div class="admin-switch">
                    <div class="check">
                        <input id="ai-seat-on" type="checkbox" role="switch" prop:checked=move || on.get()
                            on:change=move |ev| { let on = event_target_checked(&ev); form.update(|f| f.typed.on = on); } />
                        <label for="ai-seat-on">{words::ai_seat_on(lang)}</label>
                    </div>
                </div>
                <div class="ai-behind" hidden=move || !on.get()>
                    <div class="admin-pair">
                        {league_choice(lang, "ai-seat-league", words::ai_league(lang),
                            move || form.with(|f| f.typed.league), move |league| form.update(|f| f.typed.league = league))}
                        {model_choice(&one)}
                        {number::field(lang, elo, move || form.with(|f| f.typed.elo.clone()), move |value| form.update(|f| f.typed.elo = value))}
                    </div>
                </div>
                {one.acts.wrong(Place::Seat)}
                {over::choice(lang, form, "#ai-seat-on", move |form| newer(lang, form))}
                <p class="meta" hidden=move || !playing.get()>{words::ai_seat_off_first(lang)}</p>
                <p class="actions" hidden=move || playing.get() || !(one.acts.idle(Place::Seat) && over::settled(form))>
                    <button type="submit" class="button" id="ai-seat-save">{glyph::glyph(glyph::SAVE)}<span>{words::ai_save(lang)}</span></button>
                </p>
            </form>
            {one.acts.panel(Place::Seat)}
            {names_view(&one)}
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_needs_a_model_and_a_rating() {
        let spot = Spot {
            on: true,
            league: League::Champion,
            model: "opus".into(),
            elo: " 2600 ".into(),
        };
        let plan = spot.read().unwrap().unwrap();
        assert_eq!((plan.league, plan.start_elo), (League::Champion, 2_600));
        let with = |change: fn(&mut Spot)| {
            let mut spot = spot.clone();
            change(&mut spot);
            spot.read()
        };
        assert_eq!(with(|s| s.model.clear()), Err("#ai-seat-model"));
        assert_eq!(with(|s| s.elo = "2701".into()), Err("#ai-seat-elo"));
        assert_eq!(with(|s| s.on = false), Ok(None));
        assert!(Spot::of(None).same(&Spot {
            on: false,
            ..spot.clone()
        }));
    }
}
