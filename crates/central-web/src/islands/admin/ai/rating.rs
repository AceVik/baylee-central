//! An AI player's ratings on its page (`docs/play/ai-setup.md` §12): one for
//! each format with its rank and its games, a rating set by hand, only while
//! the AI is switched off, and the ones set before.

use central_api::admin::ai::league::FIRST_GAMES;
use central_api::admin::ai::{AiAdmin, AiRating, MAX_HAND_ELO, RatingChange};
use central_api::ranked::Format;
use leptos::prelude::*;

use super::act::{Act, Place, Question, Step};
use super::one::One;
use super::standing::{self, LEAGUE_ELO};
use super::{author, elo_text, format_chips, format_name};
use crate::islands::account::when;
use crate::islands::admin::parts::{self, Figure, Tone};
use crate::islands::chat::glyph;
use crate::islands::number::{self, Number};
use crate::islands::ui::badges::rank_title;
use crate::words::{self, Lang};

/// The form as typed. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct ByHand {
    pub(super) format: RwSignal<Format>,
    elo: RwSignal<String>,
}

impl ByHand {
    pub(super) fn new() -> Self {
        ByHand {
            format: RwSignal::new(Format::Standard),
            elo: RwSignal::new(String::new()),
        }
    }

    /// The rating is set: the form is empty.
    pub(super) fn done(self) {
        self.elo.set(String::new());
    }
}

/// A format's rating as a figure: its number, its rank and its games.
fn tile(lang: Lang, format: Format, rating: Option<&AiRating>) -> AnyView {
    let plain = |value: String, sub: String| {
        parts::figure(Figure {
            mark: glyph::TROPHY,
            label: format_name(format),
            value,
            sub,
            tone: Tone::Calm,
            share: None,
            go: None,
        })
    };
    let Some(rating) = rating else {
        return plain("–".to_owned(), words::ai_rating_none(lang).to_owned());
    };
    let number = |value: u32| words::number(lang, u64::from(value));
    let played = words::ai_rating_record(
        lang,
        u64::from(rating.games),
        &number(rating.wins),
        &number(rating.losses),
        &number(rating.draws),
    );
    let by_hand = rating.by_hand.map_or_default(|set| {
        format!(
            " · {}",
            words::ai_rating_by_hand(lang, &elo_text(lang, set.elo), &when(lang, set.at))
        )
    });
    // a league AI's first games, and whether anybody is near enough to play it
    let first = rating
        .first_games
        .filter(|games| *games < FIRST_GAMES)
        .map_or_default(|games| {
            format!(
                " · {}",
                words::ai_first_games(lang, &number(games), &number(FIRST_GAMES))
            )
        });
    let nobody = rating
        .in_reach
        .filter(|people| *people == 0)
        .map_or_default(|_| format!(" · {}", words::ai_nobody_in_reach(lang)));
    plain(
        elo_text(lang, rating.elo),
        format!(
            "{} · {played}{first}{nobody}{by_hand}",
            rank_title(lang, rating.rank)
        ),
    )
}

impl One {
    /// "Set the rating": its question, with the number and what stays.
    fn set_rating(self) {
        let lang = self.cx.lang;
        let form = self.by_hand;
        let league = self
            .held
            .with_untracked(|held| held.as_ref().is_some_and(|held| held.setup.seat.is_some()));
        let elo = match standing::typed(&form.elo.get_untracked()) {
            Ok(Some(elo)) if league || elo <= MAX_HAND_ELO => elo,
            _ => {
                let text = if league {
                    words::ai_invalid_league_elo(lang)
                } else {
                    words::ai_invalid_elo(lang)
                };
                self.acts.refuse(Place::Rating, text, "#ai-rating-elo");
                return;
            }
        };
        let format = form.format.get_untracked();
        self.acts.start(Act {
            at: Place::Rating,
            requests: vec![Step::Ai(AiAdmin::SetRating {
                account: self.id,
                format,
                elo,
            })],
            question: Some(Question {
                title: words::ai_rating_title(lang, format_name(format), &elo_text(lang, elo)),
                text: words::ai_rating_text(lang).to_owned(),
                danger: false,
            }),
            action: words::ai_rating_set(lang),
            done: words::ai_rating_done(lang),
            conflict: words::ai_rating_conflict(lang),
            from: "#ai-submit-rating".to_owned(),
        });
    }
}

fn form_view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let form = one.by_hand;
    let elo = Number {
        id: "ai-rating-elo".into(),
        label: words::ai_rating_new(lang),
        hint: None,
        mark: glyph::TROPHY,
        min: LEAGUE_ELO.0,
        max: LEAGUE_ELO.1,
    };
    let place = standing::line(lang, "ai-rating-place".to_owned(), move || {
        (form.format.get(), form.elo.get())
    });
    view! {
        <form class="form ai-edit" method="post" novalidate=true aria-labelledby="ai-rating-form"
            on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                one.set_rating();
            }>
            <h3 id="ai-rating-form">{words::ai_rating_form(lang)}</h3>
            {format_chips(lang, form.format, move |format| form.format.set(format))}
            <div class="admin-pair">
                <div>
                    {number::field(lang, elo, move || form.elo.get(), move |value| form.elo.set(value))}
                    {place}
                </div>
            </div>
            {one.acts.wrong(Place::Rating)}
            <p class="actions" hidden=move || !one.acts.idle(Place::Rating)>
                <button type="submit" class="button" id="ai-submit-rating">{words::ai_rating_set(lang)}</button>
            </p>
        </form>
        {one.acts.panel(Place::Rating)}
    }
    .into_any()
}

/// The ratings set by hand, newest first.
fn history_view(lang: Lang, own: &[u8; 16], changes: &[RatingChange]) -> Option<AnyView> {
    if changes.is_empty() {
        return None;
    }
    let rows = changes
        .iter()
        .map(|change| {
            let before = change
                .before
                .map_or_else(|| "–".to_owned(), |elo| elo_text(lang, elo));
            let at_start = change
                .at_start
                .then(|| view! { <span class="pill">{words::ai_rating_at_start(lang)}</span> });
            view! {
                <tr>
                    <td class="num">{when(lang, change.at)}</td>
                    <th scope="row" translate="no">{format_name(change.format)}</th>
                    <td class="num">{before}" → "{elo_text(lang, change.after)}" "{at_start}</td>
                    <td>{author(lang, own, change.by, false)}</td>
                </tr>
            }
        })
        .collect_view();
    Some(
        view! {
            <h3 class="ai-sub" id="ai-rating-history">{words::ai_rating_history(lang)}</h3>
            <div class="admin-table" role="region" aria-labelledby="ai-rating-history" tabindex="0">
                <table>
                    <thead><tr>
                        <th scope="col">{words::ai_when(lang)}</th>
                        <th scope="col">{words::ai_format(lang)}</th>
                        <th scope="col">{words::ai_rating(lang)}</th>
                        <th scope="col">{words::ai_who(lang)}</th>
                    </tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        }
        .into_any(),
    )
}

/// The ratings' card.
pub(super) fn section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let own = one.cx.own;
    let tiles = move || {
        one.held.with(|held| {
            let held = held.as_ref()?;
            let tiles = Format::ALL
                .into_iter()
                .map(|format| {
                    let rating = held.setup.ratings.iter().find(|r| r.format == format);
                    tile(lang, format, rating)
                })
                .collect_view();
            Some(parts::figures(words::ai_ratings(lang), tiles))
        })
    };
    // a rating is set while the AI is off: else the page says how
    let on = Memo::new(move |_| {
        one.held
            .with(|held| held.as_ref().is_none_or(|held| held.player.enabled))
    });
    let history = move || {
        one.held
            .with(|held| history_view(lang, &own, &held.as_ref()?.changes))
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-ratings-title">
            {parts::head_with_help(lang, glyph::TROPHY, "ai-ratings-title", words::ai_ratings(lang),
                words::ai_ratings_help(lang))}
            {tiles}
            <p class="meta" hidden=move || !on.get()>{words::ai_rating_off_first(lang)}</p>
            <div hidden=move || on.get()>{form_view(&one)}</div>
            {history}
        </section>
    }
    .into_any()
}
