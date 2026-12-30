//! The public parts of the book. Each question can be absent on an older
//! Central. Neither blocks the player's card or its existing awards.
use super::super::time::{format_date_locale, format_iso_date};
use super::badges::{format_name, rank_title, rating};
use crate::words::{self, Lang};
use central_api::{
    book::{PlayedSeason, PublishedCover, SeasonFormat},
    profile::utc_date_from_unix_secs,
    ranked::{Id, Standing},
};
use leptos::prelude::*;

pub fn book(lang: Lang, handle: String, current: Option<Id>) -> AnyView {
    let seasons = RwSignal::new(Vec::<PlayedSeason>::new());
    let covers = RwSignal::new(Vec::<PublishedCover>::new());
    #[cfg(target_arch = "wasm32")]
    {
        use super::super::central;
        let name = handle.clone();
        leptos::task::spawn_local(async move {
            if let Ok(player) = central::player_seasons(&name).await {
                seasons.try_set(player.seasons);
            }
        });
        leptos::task::spawn_local(async move {
            if let Ok(player) = central::player_decks(&handle).await {
                covers.try_set(player.covers);
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    drop(handle);
    view! {
        {move || seasons.with(|list| earlier(lang, list, current))}
        {move || covers.with(|list| seasons.with(|all| {
            let active = all.iter().find(|s| Some(s.season.id) == current);
            deck_list(lang,list,active)
        }))}
    }
    .into_any()
}

fn record(lang: Lang, s: &Standing) -> String {
    let n = |value| words::number(lang, u64::from(value));
    let results = words::ranked_record_said(lang, &n(s.wins), &n(s.losses), &n(s.draws));
    format!(
        "{} · {} {} · {results}",
        rank_title(lang, s.rank),
        rating(lang, s.elo),
        words::ranked_elo(lang)
    )
}

fn format_row(lang: Lang, format: &SeasonFormat) -> AnyView {
    let player = &format.player;
    let decks = format
        .decks
        .iter()
        .map(|d| {
            let name = d.cover.as_ref().map_or_else(
                || words::badges_deck_track(lang).to_owned(),
                |c| c.name.clone(),
            );
            view! { <li><bdi>{name}</bdi>" · "{record(lang,&d.standing)}</li> }
        })
        .collect_view();
    view! {
        <li>
            <strong>{format_name(player.format)}</strong>
            <div>{record(lang,player)}</div>
            {(!format.decks.is_empty()).then(|| view! { <ul class="book-records">{decks}</ul> })}
        </li>
    }
    .into_any()
}

fn earlier(lang: Lang, seasons: &[PlayedSeason], current: Option<Id>) -> Option<AnyView> {
    let mut previous = seasons
        .iter()
        .filter(|s| Some(s.season.id) != current)
        .peekable();
    previous.peek()?;
    let rows = previous
        .map(|s| {
            let formats = s.formats.iter().map(|f| format_row(lang, f)).collect_view();
            view! {
                <details class="book-season">
                    <summary><bdi>{s.season.name.clone()}</bdi></summary>
                    <ul class="book-formats">{formats}</ul>
                </details>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="card book-history" aria-labelledby="book-history">
                <h2 id="book-history">{words::player_seasons_title(lang)}</h2>
                {rows}
            </section>
        }
        .into_any(),
    )
}

fn deck_list(
    lang: Lang,
    covers: &[PublishedCover],
    current: Option<&PlayedSeason>,
) -> Option<AnyView> {
    if covers.is_empty() {
        return None;
    }
    let rows = covers
        .iter()
        .map(|entry| {
            let cover = &entry.cover;
            let colours = if cover.colours == 0 {
                words::player_colourless(lang).to_owned()
            } else {
                "WUBRG"
                    .chars()
                    .enumerate()
                    .filter_map(|(i, c)| (cover.colours & (1 << i) != 0).then_some(c))
                    .collect()
            };
            let played = cover.last_played.map(|day| {
                let (y, m, d) = utc_date_from_unix_secs(i64::from(day) * 86_400);
                let iso = format_iso_date(y, m, d);
                let date = format_date_locale(lang, &iso);
                view! { <time datetime=iso>{words::player_last_played(lang,&date)}</time> }
            });
            let format = cover.format.parse().ok().map(format_name);
            let standing = current
                .and_then(|season| {
                    season
                        .formats
                        .iter()
                        .filter(|f| f.player.format.as_str() == cover.format)
                        .flat_map(|f| &f.decks)
                        .find(|d| entry.deck.is_some() && d.standing.deck == entry.deck)
                })
                .map(|deck| view! { <div>{record(lang,&deck.standing)}</div> });
            view! {
                <li>
                    <strong><bdi>{cover.name.clone()}</bdi></strong>
                    <div>{format.map(|name| view! { {name}" · " })}<bdi>{colours}</bdi></div>
                    {standing}
                    {played}
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="card book-covers" aria-labelledby="book-covers">
                <h2 id="book-covers">{words::player_decks_title(lang)}</h2>
                <ul class="book-grid">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}
