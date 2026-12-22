//! An AI player's ratings on its page (`docs/ai-players.md` §12): one for
//! each format with its rank and its games, a rating set by hand, only while
//! the AI is switched off, and the ones set before with their reasons.

use central_api::admin::ai::{AiAdmin, AiRating, RatingChange, valid_reason};
use central_api::ranked::Format;
use leptos::prelude::*;

use super::act::{Act, Place, Question, Step};
use super::one::One;
use super::standing::{self, ELO};
use super::{author, format_name};
use crate::islands::account::when;
use crate::islands::admin::parts::{self, Figure, Tone};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::number::{self, Number};
use crate::islands::ui::badges::rank_title;
use crate::words::{self, Lang};

/// What the reason's field takes: `MAX_REASON_CHARS`, as an attribute.
const REASON_CHARS: &str = "200";

/// The form as typed. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct ByHand {
    pub(super) format: RwSignal<Format>,
    elo: RwSignal<String>,
    reason: RwSignal<String>,
}

impl ByHand {
    pub(super) fn new() -> Self {
        ByHand {
            format: RwSignal::new(Format::Standard),
            elo: RwSignal::new(String::new()),
            reason: RwSignal::new(String::new()),
        }
    }

    /// The rating is set: the form is empty.
    pub(super) fn done(self) {
        self.elo.set(String::new());
        self.reason.set(String::new());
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
        &number(rating.games),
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
    plain(
        elo_text(lang, rating.elo),
        format!("{} · {played}{by_hand}", rank_title(lang, rating.rank)),
    )
}

/// A rating as the language writes it.
fn elo_text(lang: Lang, elo: i32) -> String {
    words::number(lang, u64::from(elo.unsigned_abs()))
}

impl One {
    /// "Set the rating": its question, with the number and what stays.
    fn set_rating(self) {
        let lang = self.cx.lang;
        let form = self.by_hand;
        let Ok(Some(elo)) = standing::typed(&form.elo.get_untracked()) else {
            self.acts
                .refuse(Place::Rating, words::ai_invalid_elo(lang), "#ai-rating-elo");
            return;
        };
        let reason = form.reason.get_untracked().trim().to_owned();
        if !valid_reason(&reason) {
            self.acts.refuse(
                Place::Rating,
                words::ai_invalid_reason(lang),
                "#ai-rating-reason",
            );
            return;
        }
        let format = form.format.get_untracked();
        self.acts.start(Act {
            at: Place::Rating,
            requests: vec![Step::Ai(AiAdmin::SetRating {
                account: self.id,
                format,
                elo,
                reason,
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
    let formats = Format::ALL
        .into_iter()
        .map(|format| {
            view! {
                <button type="button" class="chip-btn" aria-pressed=move || (form.format.get() == format).to_string()
                    on:click=move |_| form.format.set(format)>{format_name(format)}</button>
            }
        })
        .collect_view();
    let elo = Number {
        id: "ai-rating-elo".into(),
        label: words::ai_rating_new(lang),
        hint: None,
        mark: glyph::TROPHY,
        min: ELO.0,
        max: ELO.1,
    };
    let reason = Labelled {
        id: "ai-rating-reason",
        label: words::ai_rating_reason(lang),
        hint: Some(words::ai_rating_reason_hint(lang)),
        mark: glyph::PENCIL,
        auto: "off",
        max: REASON_CHARS,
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
            <fieldset class="admin-chips"><legend class="field-label">{words::ai_format(lang)}</legend>{formats}</fieldset>
            <div class="admin-pair">
                {number::field(lang, elo, move || form.elo.get(), move |value| form.elo.set(value))}
                {field::labelled(lang, reason, move || form.reason.get(), move |value| form.reason.set(value))}
            </div>
            {place}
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
            let reason = change.reason.clone().map_or_else(
                || words::ai_rating_at_start(lang).into_any(),
                |reason| view! { <span dir="auto">{reason}</span> }.into_any(),
            );
            view! {
                <tr>
                    <td class="num">{when(lang, change.at)}</td>
                    <th scope="row" translate="no">{format_name(change.format)}</th>
                    <td class="num">{before}" → "{elo_text(lang, change.after)}</td>
                    <td>{reason}</td>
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
                        <th scope="col">{words::ai_rating_reason(lang)}</th>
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

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::admin::ai::MAX_REASON_CHARS;

    #[test]
    fn the_reason_s_field_takes_what_central_takes() {
        assert_eq!(REASON_CHARS.parse(), Ok(MAX_REASON_CHARS));
    }
}
