//! Everything a player has earned, drawn the same way wherever it is shown:
//! the account's overview, the public player page and the chat's preview of a
//! person. Central sends it sorted (`central_api::awards`), so nothing here
//! orders it again: section by section, in each the highest first and what is
//! still ahead quiet at the end. What it counts and how it is earned is its
//! hover and focus text ([`explained`]).

use central_api::awards::{Awards, Group, Medal, MedalKind};
use central_api::ranked::{self, AwardKind, League, Rank, Standing, Track};
use leptos::prelude::*;

use super::super::field::{Explained, explained};
use super::badges::{self, bug_hunter, format_name, insignia, rank_title, tier_name, tier_slug};
use super::rank_avatar::rank_canvas;
use crate::words::{self, Lang};

/// The medals a preview has room for.
const PREVIEW_MEDALS: usize = 6;
/// The ranks a preview has room for, side by side.
const PREVIEW_RANKS: usize = 3;

/// What stands for an award.
enum Symbol {
    Rank(Rank, bool),
    Medal(Medal),
}

impl Symbol {
    /// The symbol at `px` device-independent pixels.
    fn draw(&self, px: u32) -> AnyView {
        match self {
            Self::Rank(rank, deck) => rank_canvas("badge", *rank, *deck, px),
            Self::Medal(medal) => match motif(medal.kind) {
                Some(motif) => insignia(motif, medal.tier, px),
                None => bug_hunter::medal().into_any(),
            },
        }
    }
}

/// One award as every view draws it.
struct Entry {
    symbol: Symbol,
    name: String,
    /// The metal's word, a place's format or what an honour is for.
    line: Option<String>,
    /// The count beside the next step's, the rating or the format.
    figure: String,
    /// How far it is to the next step; the whole way after the last one.
    bar: Option<(u64, u64)>,
    /// What it counts and how it is earned.
    how: String,
    /// The next step in words, or the record behind a rank.
    next: Option<String>,
    /// Whether the player holds it.
    held: bool,
}

/// One section: how much of it is held, and its entries.
struct Shown {
    group: Group,
    note: String,
    entries: Vec<Entry>,
}

/// The motif `badges.js` draws for a medal; the bug hunter's is its own
/// drawing.
const fn motif(kind: MedalKind) -> Option<&'static str> {
    Some(match kind {
        MedalKind::Daily => "daily",
        MedalKind::Weekly => "weekly",
        MedalKind::Tactician => "tactician",
        MedalKind::FirstTry => "first_try",
        MedalKind::Regular => "regular",
        MedalKind::EchoesVictories => "echoes_victories",
        MedalKind::EchoesAscents => "echoes_ascents",
        MedalKind::EchoesUnbroken => "echoes_unbroken",
        MedalKind::TowerPathfinder => "tower_pathfinder",
        MedalKind::TowerSummit => "tower_summit",
        MedalKind::TowerUnbroken => "tower_unbroken",
        MedalKind::Advent => "advent",
        MedalKind::Recruiter => "recruiter",
        MedalKind::BugHunter => return None,
    })
}

/// A medal's name, and what it counts with `n` in it.
fn told(lang: Lang, medal: &Medal) -> (&'static str, String) {
    let n = &words::number(lang, medal.count);
    match medal.kind {
        MedalKind::Daily => (words::badge_daily(lang), words::how_daily(lang, n)),
        MedalKind::Weekly => (words::badge_weekly(lang), words::how_weekly(lang, n)),
        MedalKind::Tactician => (words::badge_tactician(lang), words::how_tactician(lang, n)),
        MedalKind::FirstTry => (words::badge_first_try(lang), words::how_first_try(lang, n)),
        MedalKind::Regular => (words::badge_regular(lang), words::how_regular(lang, n)),
        MedalKind::EchoesVictories => (
            words::badge_echoes_victories(lang),
            words::how_echoes_victories(lang, n),
        ),
        MedalKind::EchoesAscents => (
            words::badge_echoes_ascents(lang),
            words::how_echoes_ascents(lang, n),
        ),
        MedalKind::EchoesUnbroken => (
            words::badge_echoes_unbroken(lang),
            words::how_echoes_unbroken(lang, n),
        ),
        MedalKind::TowerPathfinder => (
            words::badge_tower_pathfinder(lang),
            words::how_tower_pathfinder(lang, n),
        ),
        MedalKind::TowerSummit => (
            words::badge_tower_summit(lang),
            words::how_tower_summit(lang, n),
        ),
        MedalKind::TowerUnbroken => (
            words::badge_tower_unbroken(lang),
            words::how_tower_unbroken(lang, n),
        ),
        MedalKind::Advent => (
            words::badge_advent(lang),
            words::how_advent(lang).to_owned(),
        ),
        MedalKind::BugHunter => (
            words::badge_bug_hunter(lang),
            words::badge_bug_hunter_total(lang, medal.count),
        ),
        MedalKind::Recruiter => (words::badge_recruiter(lang), words::how_recruiter(lang, n)),
    }
}

fn medal_entry(lang: Lang, medal: &Medal) -> Entry {
    let (name, how) = told(lang, medal);
    let number = |n| words::number(lang, n);
    let named = |tier| tier_name(lang, Some(tier));
    // a bug hunter's has no metal and no next step (`docs/play/bughunter.md`)
    let plain = medal.kind == MedalKind::BugHunter;
    let figure = match medal.next {
        Some(next) => format!("{} / {}", number(medal.count), number(next)),
        None if plain => words::badge_bug_hunter_count(lang, medal.count),
        None => number(medal.count),
    };
    let next = match medal.next {
        Some(at) => badges::next_tier(medal.tier)
            .map(|tier| words::badges_next(lang, named(tier), &number(at))),
        None => (!plain).then(|| words::badges_top(lang).to_owned()),
    };
    let held = medal.earned();
    Entry {
        symbol: Symbol::Medal(*medal),
        name: name.to_owned(),
        line: medal.tier.map(|tier| named(tier).to_owned()),
        figure,
        bar: match medal.next {
            Some(next) => Some((medal.count.min(next), next)),
            None => (!plain).then_some((1, 1)),
        },
        how,
        next,
        held,
    }
}

/// A place in the running season; ten games lead to the first rank.
fn standing_entry(lang: Lang, standing: &Standing) -> Entry {
    let deck = standing.track == Track::Deck;
    let held = standing.rank.league != League::Unranked;
    let format = format_name(standing.format);
    let n = |count: u32| words::number(lang, u64::from(count));
    let (figure, next) = if held {
        let record = words::ranked_record_said(
            lang,
            &n(standing.wins),
            &n(standing.losses),
            &n(standing.draws),
        );
        (
            format!(
                "{} {}",
                badges::rating(lang, standing.elo),
                words::ranked_elo(lang)
            ),
            record,
        )
    } else {
        let played = standing.placement_games.to_string();
        (
            format!("{played} / 10"),
            words::ranked_placements(lang, &played),
        )
    };
    Entry {
        symbol: Symbol::Rank(standing.rank, deck),
        name: rank_title(lang, standing.rank),
        line: Some(if deck {
            format!("{format} · {}", words::badges_deck_track(lang))
        } else {
            format.to_owned()
        }),
        figure,
        bar: None,
        how: if deck {
            words::how_deck_standing(lang, format)
        } else {
            words::how_standing(lang, format)
        },
        next: Some(next),
        held,
    }
}

/// A season's peak or finish. Only the running season's name comes with the
/// awards.
fn distinction_entry(lang: Lang, awards: &Awards, award: &ranked::Award) -> Entry {
    let format = format_name(award.format);
    let season = awards
        .season
        .as_ref()
        .filter(|season| season.id == award.season)
        .map_or_else(
            || words::badges_earlier_season(lang),
            |season| season.name.as_str(),
        );
    let (kind, how) = match award.kind {
        AwardKind::Peak => (
            words::badges_peak_award(lang),
            words::how_peak(lang, season, format),
        ),
        AwardKind::SeasonFinish => (
            words::badges_season_award(lang),
            words::how_finish(lang, season, format),
        ),
    };
    Entry {
        symbol: Symbol::Rank(award.rank, award.track == Track::Deck),
        name: rank_title(lang, award.rank),
        line: Some(kind.to_owned()),
        figure: if award.track == Track::Deck {
            format!("{format} · {}", words::badges_deck_track(lang))
        } else {
            format.to_owned()
        },
        bar: None,
        how,
        next: None,
        held: true,
    }
}

fn title(lang: Lang, group: Group) -> &'static str {
    match group {
        Group::Ranked => words::badges_tab_ranked(lang),
        Group::Challenges => words::badges_tab_challenges(lang),
        Group::Tower => words::badges_tab_tower(lang),
        Group::Advent => words::badges_tab_advent(lang),
        Group::Community => words::badges_tab_community(lang),
    }
}

/// The sections in the order every view keeps, those without an entry left
/// out.
fn sections(lang: Lang, awards: &Awards) -> Vec<Shown> {
    let mut shown = Vec::new();
    if !awards.distinctions.is_empty() {
        shown.push(Shown {
            group: Group::Ranked,
            note: awards.distinctions.len().to_string(),
            entries: awards
                .distinctions
                .iter()
                .map(|award| distinction_entry(lang, awards, award))
                .collect(),
        });
    }
    shown.extend(awards.groups().map(|(group, medals)| {
        let earned = medals.iter().filter(|medal| medal.earned()).count();
        Shown {
            group,
            note: words::badges_of(lang, &earned.to_string(), &medals.len().to_string()),
            entries: medals
                .iter()
                .map(|medal| medal_entry(lang, medal))
                .collect(),
        }
    }));
    shown
}

/// How large an entry stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// The symbol beside the words: the account's and the player's page.
    Card,
    /// The symbol over the name, for the ranks of a preview.
    Tile,
    /// The symbol alone, its words read aloud and in the hint.
    Symbol,
}

/// An entry as a button that opens what it counts. `at` makes the hint's id
/// one of a kind on the page.
fn entry(lang: Lang, at: String, entry: Entry, look: Look) -> AnyView {
    let tier = match &entry.symbol {
        Symbol::Medal(medal) if medal.kind != MedalKind::BugHunter => Some(tier_slug(medal.tier)),
        _ => None,
    };
    let (class, px) = match look {
        Look::Card if entry.held => ("award", 104),
        Look::Card => ("award is-ahead", 104),
        Look::Tile => ("award is-tile", 72),
        Look::Symbol => ("award is-symbol", 48),
    };
    let title = [Some(entry.name.clone()), entry.line.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let bar = entry
        .bar
        .filter(|_| look == Look::Card && entry.held)
        .map(|(value, max)| {
            view! {
                <progress class="badge-bar" value=value.to_string() max=max.to_string() aria-hidden="true"></progress>
            }
        });
    let words_of = (look != Look::Symbol).then(|| {
        view! {
            <span class="award-words">
                <strong class="award-name">{entry.name.clone()}</strong>
                {entry.line.clone().map(|line| view! { <span class="award-line">{line}</span> })}
                <span class="award-figure">{entry.figure.clone()}</span>
                {bar}
            </span>
        }
    });
    let face = view! {
        <span class="award-art">{entry.symbol.draw(px)}</span>
        {words_of}
    };
    let how = format!("{at}-how");
    let ahead = !entry.held && matches!(entry.symbol, Symbol::Medal(_));
    let text = view! {
        <strong class="award-name">{title.clone()}</strong>
        <span id=how.clone() class="award-how">
            {ahead.then(|| format!("{} ", words::badges_not_yet(lang)))}
            {entry.how}
        </span>
        {entry.next.map(|next| view! { <em class="award-next">{next}</em> })}
    };
    view! {
        <li class=class data-tier=tier>
            {explained(
                Explained {
                    id: at,
                    class: "award-face",
                    words: "tip-body award-about",
                    named: (look == Look::Symbol).then_some(title),
                    describes: Some(how),
                    follows: true,
                },
                face,
                text,
            )}
        </li>
    }
    .into_any()
}

/// The entries of one list.
fn entries(
    lang: Lang,
    head: &str,
    of: impl IntoIterator<Item = Entry>,
    look: Look,
) -> Vec<AnyView> {
    of.into_iter()
        .enumerate()
        .map(|(n, of)| entry(lang, format!("{head}-{n}"), of, look))
        .collect()
}

/// The running season under a player's name: a place in every format, the
/// highest rank first and what is not placed yet last.
pub fn season(lang: Lang, awards: &Awards) -> Option<AnyView> {
    if awards.standings.is_empty() {
        return None;
    }
    let (placed, unplaced): (Vec<_>, Vec<_>) = awards
        .standings
        .iter()
        .map(|standing| standing_entry(lang, standing))
        .partition(|entry| entry.held);
    let list = entries(
        lang,
        "season",
        placed.into_iter().chain(unplaced),
        Look::Card,
    );
    let name = awards.season.as_ref().map(|season| season.name.clone());
    Some(
        view! {
            <section class="award-group award-season" aria-labelledby="season">
                <div class="award-head">
                    <h2 id="season">{words::badges_season(lang)}</h2>
                    {name.map(|name| view! { <span class="award-note">{name}</span> })}
                </div>
                <ul class="award-list">{list}</ul>
            </section>
        }
        .into_any(),
    )
}

const fn slug(group: Group) -> &'static str {
    match group {
        Group::Ranked => "ranked",
        Group::Challenges => "challenges",
        Group::Tower => "tower",
        Group::Advent => "advent",
        Group::Community => "community",
    }
}

/// The whole view: every section with everything in it.
pub fn awards(lang: Lang, awards: &Awards) -> AnyView {
    let shown = sections(lang, awards);
    let body = if shown.is_empty() {
        view! { <p class="meta">{words::badges_empty(lang)}</p> }.into_any()
    } else {
        let groups = shown
            .into_iter()
            .map(|section| {
                let slug = slug(section.group);
                let head = format!("awards-{slug}");
                let list = entries(lang, &head, section.entries, Look::Card);
                view! {
                    <section class="award-group" data-group=slug aria-labelledby=head.clone()>
                        <div class="award-head">
                            <h3 id=head.clone()>{title(lang, section.group)}</h3>
                            <span class="award-note">{section.note}</span>
                        </div>
                        <ul class="award-list">{list}</ul>
                    </section>
                }
                .into_any()
            })
            .collect_view();
        view! { <div class="award-groups">{groups}</div> }.into_any()
    };
    view! {
        <section class="card awards" aria-labelledby="awards">
            <h2 id="awards">{words::badges_title(lang)}</h2>
            {body}
        </section>
    }
    .into_any()
}

/// What a person's preview has room for: the highest ranks as tiles, then the
/// medals held as symbols, in the order of the whole view.
pub fn preview(lang: Lang, awards: &Awards) -> AnyView {
    let ranks: Vec<Entry> = awards
        .placed()
        .map(|standing| standing_entry(lang, standing))
        .chain(
            awards
                .distinctions
                .iter()
                .map(|award| distinction_entry(lang, awards, award)),
        )
        .collect();
    let medals: Vec<Entry> = awards
        .medals
        .iter()
        .filter(|medal| medal.earned())
        .map(|medal| medal_entry(lang, medal))
        .collect();
    if ranks.is_empty() && medals.is_empty() {
        return view! { <p class="meta">{words::badges_empty(lang)}</p> }.into_any();
    }
    // what has no room is one number at the end of the last row
    let more =
        ranks.len().saturating_sub(PREVIEW_RANKS) + medals.len().saturating_sub(PREVIEW_MEDALS);
    let last = if medals.is_empty() { "ranks" } else { "medals" };
    let row = |name: &'static str, of: Vec<Entry>, room: usize, look: Look| {
        let head = format!("preview-{name}");
        let items = entries(lang, &head, of.into_iter().take(room), look);
        (!items.is_empty()).then(|| {
            view! {
                <ul class="award-row" data-row=name>
                    {items}
                    {(more > 0 && name == last).then(|| view! { <li class="award-more" translate="no">{format!("+{more}")}</li> })}
                </ul>
            }
        })
    };
    view! {
        <div class="award-preview">
            {row("ranks", ranks, PREVIEW_RANKS, Look::Tile)}
            {row("medals", medals, PREVIEW_MEDALS, Look::Symbol)}
        </div>
    }
    .into_any()
}

/// The highest rank, the career's games and wins and the number of awards: the
/// figures under a player's name. `awards` is not there while it is read.
pub fn figures(lang: Lang, awards: Option<&Awards>) -> AnyView {
    let dash = || "–".to_owned();
    let number = |n: u64| words::number(lang, n);
    let (games, wins) = awards.map_or((None, None), |awards| {
        let (games, wins) = awards.career();
        (Some(games), Some(wins))
    });
    let count = |n: Option<u32>| n.map_or_else(dash, |n| number(u64::from(n)));
    let best = awards.map_or_else(dash, |awards| highest_rank(lang, awards));
    let held = awards.map_or_else(dash, |awards| awards.earned().to_string());
    view! {
        <dl class="overview-stats">
            <div><dt>{words::player_best_rank(lang)}</dt><dd>{best}</dd></div>
            <div><dt>{words::player_career_games(lang)}</dt><dd translate="no">{count(games)}</dd></div>
            <div><dt>{words::player_career_wins(lang)}</dt><dd translate="no">{count(wins)}</dd></div>
            <div><dt>{words::player_badges_count(lang)}</dt><dd translate="no">{held}</dd></div>
        </dl>
    }
    .into_any()
}

/// The highest rank the player ever held, in words.
#[must_use]
pub fn highest_rank(lang: Lang, awards: &Awards) -> String {
    awards.highest_rank().map_or_else(
        || words::rank_league_unranked(lang).to_owned(),
        |rank| rank_title(lang, rank),
    )
}

#[cfg(test)]
mod tests;
