//! Choosing a board: the format, who stands on it and the ladder as rows of
//! joined buttons, the season's menu beside them, and under the board's name the leagues by their emblems with
//! the divisions of the one on screen. Every control has its height and its
//! place whatever is chosen, so nothing moves when a choice changes. The
//! buttons are the directory's chips (`.chip-btn`), the menu its sort field
//! (`.dir-sort`).

use central_api::ranked::ai::BoardPlayers;
use central_api::ranked::{Format, League, Track};
use leptos::prelude::*;

use super::super::chat::glyph::{self, glyph};
use super::super::time;
use super::super::ui::badges::{format_name, league_name, rank_title};
use super::choice::{Choice, TOP_DOWN, divisions, league_key};
use super::rows::track_word;
use super::{Ladder, Seasons, Shown};
use crate::data::id_hex;
use crate::words;

/// A pressed or unpressed choice among few.
fn chip(
    label: &'static str,
    pressed: impl Fn() -> bool + Send + Sync + 'static,
    press: impl Fn() + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="chip-btn"
            aria-pressed=move || if pressed() { "true" } else { "false" }
            on:click=move |_| press()
        >
            {label}
        </button>
    }
}

fn formats(ladder: Ladder) -> impl IntoView {
    let choice = ladder.choice;
    Format::ALL
        .into_iter()
        .map(|format| {
            chip(
                format_name(format),
                move || choice.get().format == format,
                move || {
                    ladder.choose(Choice {
                        format,
                        ..choice.get_untracked()
                    });
                },
            )
        })
        .collect_view()
}

fn tracks(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    let choice = ladder.choice;
    [
        (Track::Player, words::ranked_track_players(lang)),
        (Track::Deck, words::ranked_track_decks(lang)),
    ]
    .into_iter()
    .map(|(track, label)| {
        chip(
            label,
            move || choice.get().track == track,
            move || {
                ladder.choose(Choice {
                    track,
                    ..choice.get_untracked()
                });
            },
        )
    })
    .collect_view()
}

fn who(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    let choice = ladder.choice;
    [
        (BoardPlayers::Everyone, words::ranked_who_everyone(lang)),
        (BoardPlayers::People, words::ranked_who_people(lang)),
        (BoardPlayers::Ai, words::ranked_who_ai(lang)),
    ]
    .into_iter()
    .map(|(players, label)| {
        chip(
            label,
            move || choice.get().players == players,
            move || {
                ladder.choose(Choice {
                    players,
                    ..choice.get_untracked()
                });
            },
        )
    })
    .collect_view()
}

/// The league on screen: the one the visitor named, or else the one the page
/// found the first standings in.
fn league_on_screen(ladder: Ladder) -> Option<League> {
    ladder.choice.get().league.or_else(|| {
        ladder.board.with(|board| match &board.shown {
            Shown::Page { league, .. } => Some(*league),
            _ => None,
        })
    })
}

/// A league by its emblem, its name under the pointer and for a reader. The
/// emblems are one picture (`ranked.css`), so the bar costs one request.
fn league_button(ladder: Ladder, on_screen: Memo<Option<League>>, league: League) -> AnyView {
    let name = league_name(ladder.lang, league);
    // players in placement have no emblem yet
    let open = (league == League::Unranked).then(|| glyph(glyph::CIRCLE_HELP));
    view! {
        <button
            type="button"
            class="ladder-league"
            data-league=league_key(league)
            title=name
            aria-pressed=move || if on_screen.get() == Some(league) { "true" } else { "false" }
            on:click=move |_| {
                ladder.choose(Choice {
                    league: Some(league),
                    division: None,
                    ..ladder.choice.get_untracked()
                });
            }
        >
            <span class="ladder-emblem" aria-hidden="true">{open}</span>
            <span class="visually-hidden">{name}</span>
        </button>
    }
    .into_any()
}

/// A division of the league on screen, or with none all of them.
fn division_button(ladder: Ladder, league: League, division: Option<u8>) -> AnyView {
    let lang = ladder.lang;
    let rank = |division| central_api::ranked::Rank {
        league,
        division: Some(division),
        champion_place: None,
    };
    let numeral = |division| {
        let whole = rank_title(lang, rank(division));
        whole
            .rsplit_once(' ')
            .map_or_else(String::new, |(_, numeral)| numeral.to_owned())
    };
    let (shown, said) = match division {
        Some(division) => (numeral(division), rank_title(lang, rank(division))),
        None => (
            format!("{}\u{2013}{}", numeral(1), numeral(divisions(league))),
            words::ranked_league_all(lang, league_name(lang, league)),
        ),
    };
    let tip = said.clone();
    view! {
        <button
            type="button"
            class="ladder-division"
            title=tip
            aria-pressed=move || {
                if ladder.choice.get().division == division { "true" } else { "false" }
            }
            on:click=move |_| {
                ladder.choose(Choice {
                    league: Some(league),
                    division,
                    ..ladder.choice.get_untracked()
                });
            }
        >
            <span aria-hidden="true">{shown}</span>
            <span class="visually-hidden">{said}</span>
        </button>
    }
    .into_any()
}

/// The leagues from the first steps up to Champion, and the divisions of the
/// one on screen; a league without divisions shows none.
pub(super) fn leagues(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    // the buttons are drawn again for another league only, never for a press
    // among them, so the pressed one keeps the focus
    let on_screen = Memo::new(move |_| league_on_screen(ladder));
    let strip = TOP_DOWN
        .into_iter()
        .rev()
        .map(|league| league_button(ladder, on_screen, league))
        .collect_view();
    let pills = move || {
        let league = on_screen.get()?;
        let count = divisions(league);
        (count > 0).then(|| {
            (1..=count)
                .rev()
                .map(Some)
                .chain([None])
                .map(|division| division_button(ladder, league, division))
                .collect_view()
        })
    };
    view! {
        <div class="ladder-leagues">
            <div
                class="ladder-strip"
                class:is-deck=move || ladder.choice.get().track == Track::Deck
                role="group"
                aria-label=words::ranked_league(lang)
            >
                {strip}
            </div>
            <div
                class="ladder-divisions"
                class:is-asked=move || on_screen.get().is_none()
                class:is-none=move || on_screen.get().is_some_and(|league| divisions(league) == 0)
                role="group"
                aria-label=words::ranked_division(lang)
            >
                {pills}
            </div>
        </div>
    }
}

/// The season menu: the running one first, then every season Central
/// lists, newest first, with its dates.
fn seasons(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    let choice = ladder.choice;
    let current = view! {
        <option value="" prop:selected=move || choice.get().season.is_none()>
            {words::ranked_season_current(lang)}
        </option>
    };
    let listed = move || {
        let Seasons::Known(items) = ladder.seasons.get() else {
            return Vec::new();
        };
        items
            .into_iter()
            .map(|season| {
                let id = season.id;
                let from = time::format_unix_date_local(lang, season.starts);
                let label = match season.ends {
                    Some(ends) => words::ranked_season_span(
                        lang,
                        &season.name,
                        &from,
                        &time::format_unix_date_local(lang, ends.saturating_sub(1)),
                    ),
                    None => words::ranked_season_since(lang, &season.name, &from),
                };
                view! {
                    <option value=id_hex(&id) prop:selected=move || choice.get().season == Some(id)>
                        {label}
                    </option>
                }
            })
            .collect::<Vec<_>>()
    };
    view! { {current}{listed} }
}

/// On a phone the choices are folded behind one button that names them, so
/// the first places are on the first screen; elsewhere it is not shown.
pub(super) fn fold(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    let unfolded = ladder.unfolded;
    let now = move || {
        let choice = ladder.choice.get();
        // everybody goes without saying, as in the board's head
        let who = match choice.players {
            BoardPlayers::Everyone => None,
            BoardPlayers::People => Some(words::ranked_who_people(lang)),
            BoardPlayers::Ai => Some(words::ranked_who_ai(lang)),
        };
        [
            Some(format_name(choice.format)),
            Some(track_word(lang, choice.track)),
            who,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    };
    view! {
        <button
            type="button"
            class="ladder-fold"
            aria-controls="ladder-tools"
            aria-expanded=move || if unfolded.get() { "true" } else { "false" }
            on:click=move |_| unfolded.update(|open| *open = !*open)
        >
            {glyph(glyph::SLIDERS)}
            <span class="visually-hidden">{words::ranked_tools(lang)}": "</span>
            <span class="ladder-fold-now">{now}</span>
            {glyph(glyph::CHEVRON_DOWN)}
        </button>
    }
}

/// The toolbar.
pub(super) fn tools(ladder: Ladder) -> impl IntoView {
    let lang = ladder.lang;
    let choice = ladder.choice;
    let pick_season = move |ev: leptos::ev::Event| {
        let value = event_target_value(&ev);
        ladder.choose(Choice {
            season: crate::data::id_from_hex(&value),
            ..choice.get_untracked()
        });
    };
    view! {
        <div
            id="ladder-tools"
            class="ladder-tools"
            class:is-folded=move || !ladder.unfolded.get()
            role="group"
            aria-label=words::ranked_tools(lang)
        >
            <div class="ladder-seg ladder-formats" role="group" aria-label=words::ranked_format(lang)>
                {formats(ladder)}
            </div>
            <div class="ladder-seg ladder-people" role="group" aria-label=words::ranked_who(lang)>
                {who(ladder)}
            </div>
            <div class="ladder-seg ladder-tracks" role="group" aria-label=words::ranked_track(lang)>
                {tracks(ladder)}
            </div>
            <div class="dir-sort ladder-pick">
                <label for="ladder-season">
                    {glyph(glyph::CALENDAR)}
                    <span class="visually-hidden">{words::ranked_season(lang)}</span>
                </label>
                <select id="ladder-season" on:change=pick_season>{seasons(ladder)}</select>
            </div>
        </div>
    }
}
