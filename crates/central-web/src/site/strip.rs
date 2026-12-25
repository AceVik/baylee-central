//! The live status strip directly beneath the site header: the gateways
//! online, the players and games they report, the accounts at Central and
//! the page views, each group one cell (owner, 02.12.2026: compact, nothing
//! left out, "Konten: (Mensch) n (KI) m Summe").

use leptos::prelude::*;

use crate::data;
use crate::format;
use crate::rich::icon;
use crate::site::{Context, Page, icons};
use crate::words;

/// One figure of a cell: its glyph and its number, with its name in words
/// for a screen reader and, where the cell holds more than one figure,
/// under the pointer.
fn figure(name: &str, glyph: &'static str, value: AnyView, titled: bool) -> AnyView {
    view! {
        <span class="strip-fig" title=titled.then(|| name.to_owned())>
            {icon(glyph)}
            {value}
            <span class="visually-hidden">{format!(" {name}")}</span>
        </span>
    }
    .into_any()
}

/// One cell: the group's short label (with a live dot while something is
/// going on there) and its figures. `title` says the group in full under
/// the pointer.
fn cell(title: &str, label: &'static str, live: bool, figures: Vec<AnyView>) -> AnyView {
    group("strip-cell", title, label, live, figures)
}

/// A cell a phone does not show under the bar, but beside the gateways
/// ([`rest`]).
fn later(title: &str, label: &'static str, figures: Vec<AnyView>) -> AnyView {
    group("strip-cell is-later", title, label, false, figures)
}

fn group(
    class: &'static str,
    title: &str,
    label: &'static str,
    live: bool,
    figures: Vec<AnyView>,
) -> AnyView {
    view! {
        <div class=class title=title.to_owned()>
            <dt>
                {live.then(|| view! { <span class="dot ok live" aria-hidden="true"></span> })}
                <span class="strip-label">{label}</span>
            </dt>
            <dd class="num" translate="no">{figures}</dd>
        </div>
    }
    .into_any()
}

/// The gateways: how many are online of how many there are, leading to
/// their directory; while the directory is silent, only the way there.
fn gateways_cell(lang: words::Lang, list: Option<&[data::Gateway]>) -> AnyView {
    let gateways = words::strip_gateways(lang);
    let (title, value) = if let Some(all) = list {
        let online = all.iter().filter(|g| g.online).count();
        let count = |n: usize| words::number(lang, u64::try_from(n).unwrap_or(u64::MAX));
        let title = format!(
            "{gateways}: {} {}, {} {}",
            count(online),
            words::strip_online(lang),
            count(all.len() - online),
            words::strip_offline(lang),
        );
        let value = view! {
            <a href=Page::Gateways.path(lang)>
                <span>{count(online)}</span>
                <span class="strip-of">{format!("/ {}", count(all.len()))}</span>
            </a>
        };
        (title, value.into_any())
    } else {
        let value = view! {
            <a class="strip-way" href=Page::Gateways.path(lang)>
                {words::strip_directory(lang)}
            </a>
        };
        (gateways.to_owned(), value.into_any())
    };
    cell(
        &title,
        gateways,
        false,
        vec![figure(gateways, icons::SERVER, value, false)],
    )
}

/// The players online: the people the gateways report connected and in a
/// game, and the AIs online at Central, looking for a ranked match or
/// playing one; none while both are silent. The gateways count people
/// only and Central counts its AIs once each, so the people and the AIs
/// add up to who is online (04.12.2026: the gateways counted every ranked
/// chair, an AI in four duels four times, and the strip read 17 online
/// beside 13 AIs while one person was there).
fn players_cell(
    lang: words::Lang,
    activity: Option<Activity>,
    population: Option<central_api::gateway::PublicPopulation>,
) -> Option<AnyView> {
    let mut players = Vec::with_capacity(3);
    let mut busy = false;
    if let Some((online, playing, _, _)) = activity {
        busy |= online > 0 || playing > 0;
        players.push(figure(
            words::strip_l_online(lang),
            icons::USER,
            number_view(lang, online),
            true,
        ));
        players.push(figure(
            words::strip_l_playing(lang),
            icons::PLAY,
            number_view(lang, playing),
            true,
        ));
    }
    if let Some(population) = population {
        busy |= population.ai_online > 0;
        players.push(figure(
            words::strip_ai_online(lang),
            icons::BOT,
            number_view(lang, population.ai_online),
            true,
        ));
    }
    if players.is_empty() {
        return None;
    }
    let title = if activity.is_some() {
        words::strip_players_now(lang)
    } else {
        words::strip_ai_online(lang)
    };
    Some(cell(title, words::strip_l_players(lang), busy, players))
}

/// The games running and the tables open to join, as the gateways report.
fn games_cell(lang: words::Lang, activity: Option<Activity>) -> Option<AnyView> {
    let (_, _, tables, games) = activity?;
    Some(cell(
        words::strip_live(lang),
        words::strip_l_games(lang),
        games > 0,
        vec![
            figure(
                words::strip_l_games(lang),
                icons::SWORDS,
                number_view(lang, games),
                true,
            ),
            figure(
                words::strip_l_tables(lang),
                icons::LAYOUT_DASHBOARD,
                number_view(lang, tables),
                true,
            ),
        ],
    ))
}

/// The accounts: people's and AIs' and both together, or only the sum
/// while Central reports no split.
fn accounts_cell(
    lang: words::Lang,
    population: Option<central_api::gateway::PublicPopulation>,
    accounts: Option<u64>,
) -> Option<AnyView> {
    let figures = if let Some(population) = population {
        let total = population
            .human_accounts
            .saturating_add(population.ai_accounts);
        let sum = view! {
            <span class="strip-sum" title=words::strip_total(lang)>
                <span class="strip-sigma" aria-hidden="true">"Σ"</span>
                {words::number(lang, total)}
                <span class="visually-hidden">{format!(" {}", words::strip_total(lang))}</span>
            </span>
        };
        vec![
            figure(
                words::strip_human_accounts(lang),
                icons::USER,
                number_view(lang, population.human_accounts),
                true,
            ),
            figure(
                words::strip_ai_accounts(lang),
                icons::BOT,
                number_view(lang, population.ai_accounts),
                true,
            ),
            sum.into_any(),
        ]
    } else {
        vec![figure(
            words::strip_accounts(lang),
            icons::USER_CHECK,
            number_view(lang, accounts?),
            false,
        )]
    };
    Some(later(
        words::strip_accounts(lang),
        words::strip_l_accounts(lang),
        figures,
    ))
}

/// The page views since counting began.
fn views_cell(lang: words::Lang, views: Option<&data::Views>) -> Option<AnyView> {
    let views = views?;
    Some(later(
        &words::strip_views(lang, &format::date(lang, &views.since)),
        words::strip_l_views(lang),
        vec![figure(
            words::strip_l_views(lang),
            icons::EYE,
            number_view(lang, views.count),
            false,
        )],
    ))
}

/// The gateways' live counts: online, playing, open tables, games.
type Activity = (u64, u64, u64, u64);

/// Renders the global telemetry strip for public and signed-in pages.
pub(crate) fn strip(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let activity = cx.data.gateways.as_deref().and_then(data::activity_of);
    let population = cx.data.population;
    let cells: Vec<AnyView> = [
        Some(gateways_cell(lang, cx.data.gateways.as_deref())),
        players_cell(lang, activity, population),
        games_cell(lang, activity),
        accounts_cell(lang, population, cx.data.accounts),
        views_cell(lang, cx.data.views.as_ref()),
    ]
    .into_iter()
    .flatten()
    .collect();

    let count = cells.len().to_string();
    view! {
        <section class="strip" aria-label=words::status_label(lang)>
            <div class="strip-inner">
                <dl class="strip-list" data-count=count>{cells}</dl>
            </div>
        </section>
    }
}

/// The groups a phone leaves out of the strip, so that it is one line there
/// (owner's site review, 24.12.2026): the accounts and the page views, beside
/// the gateways' numbers on the pages that show those. Wider, the strip has
/// them and these are not drawn.
pub(crate) fn rest(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let cells: Vec<AnyView> = [
        accounts_cell(lang, cx.data.population, cx.data.accounts),
        views_cell(lang, cx.data.views.as_ref()),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!cells.is_empty()).then(|| view! { <dl class="strip-list strip-rest">{cells}</dl> })
}

/// A number as the language writes it, as a view.
fn number_view(lang: words::Lang, n: u64) -> AnyView {
    view! { <span>{words::number(lang, n)}</span> }.into_any()
}
