//! `/{lang}/account/admin/stats`: the administration's statistics
//! (Central's `docs/administration.md` §"Statistics (18 December 2026)"),
//! counts from what Central keeps already over the last 7, 30, 90 or 365
//! days (`AdminRequest::Statistics`): accounts, ranked games by format and
//! by week, how people fared against AI players, the season's leagues, the
//! hosts, how long games took, the daily sweep's activity counts and the
//! retention of the last twelve weeks' accounts. Every figure is a count or
//! made of counts; nothing here names an account. Days and weeks are UTC,
//! a week the one that begins on its Monday. One request at a time, read
//! again on request; what stands stays until the new answer is there.

use std::collections::BTreeMap;

use central_api::admin::countries::{
    ATTRIBUTION, Country, CountryCount, CountryEvent, Tally as Count,
};
use central_api::admin::stats::{RETENTION_WEEKS, Statistics};
use central_api::admin::{AdminAnswer, AdminRequest};
use central_api::ranked::Format;
use leptos::prelude::*;

use super::common::{self, Cx};
use super::games::day_text;
use super::parts::{self, Figure, Tone};
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::ui::badges::{format_name, league_name};
use crate::words::{self, Lang};

/// The periods offered, in days; the page opens on the second.
const PERIODS: [u16; 4] = [7, 30, 90, 365];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Read {
    Loading,
    Ready(Box<Statistics>, u16),
    Failed(&'static str),
}

/// `part` of `whole` in whole percent, rounded half up; none of nothing.
fn percent(part: u64, whole: u64) -> Option<u64> {
    if whole == 0 {
        return None;
    }
    let (part, whole) = (u128::from(part), u128::from(whole));
    u64::try_from((part * 200 + whole) / (2 * whole)).ok()
}

/// A share as the language writes it, a dash of nothing.
fn share_text(lang: Lang, part: u64, whole: u64) -> String {
    percent(part, whole).map_or_else(
        || "–".to_owned(),
        |p| words::admin_stats_percent(lang, &words::number(lang, p)),
    )
}

/// The Monday of the week `day` is in, both in days since 1970-01-01 (a
/// Thursday).
const fn monday(day: i64) -> i64 {
    day - (day + 3).rem_euclid(7)
}

/// About how long, in whole minutes, at least one.
fn minutes_text(lang: Lang, seconds: u32) -> String {
    let minutes = u64::from(seconds.div_ceil(60).max(1));
    words::admin_games_minutes(lang, &words::number(lang, minutes))
}

/// One format's games over the period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    finished: u64,
    void: u64,
    fill_in: u64,
    carousel: u64,
}

impl Tally {
    fn add(&mut self, finished: u64, void: u64, fill_in: u64, carousel: u64) {
        self.finished += finished;
        self.void += void;
        self.fill_in += fill_in;
        self.carousel += carousel;
    }

    const fn ai(self) -> u64 {
        self.fill_in + self.carousel
    }
}

/// The period's games, every format's together and each format's.
fn tallies(stats: &Statistics) -> (Tally, BTreeMap<Format, Tally>) {
    let mut all = Tally::default();
    let mut by = BTreeMap::new();
    for day in &stats.games {
        all.add(day.finished, day.void, day.fill_in, day.carousel);
        by.entry(day.format).or_insert_with(Tally::default).add(
            day.finished,
            day.void,
            day.fill_in,
            day.carousel,
        );
    }
    (all, by)
}

/// One week of the period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Week {
    new: u64,
    games: Tally,
    /// The sweep's daily counts in the week, added up, and on how many days.
    daily: (u64, u64),
    /// The weekly count of the week's last sweep.
    weekly: Option<u64>,
}

/// The period's weeks, newest first: every week from the first day's to
/// today's, the first and the last perhaps in part.
fn weeks(stats: &Statistics, today: i64) -> Vec<(i64, Week)> {
    let mut weeks: BTreeMap<i64, Week> = BTreeMap::new();
    let mut at = monday(stats.first_day);
    while at <= today {
        weeks.insert(at, Week::default());
        at += 7;
    }
    for made in &stats.new_accounts {
        if let Some(week) = weeks.get_mut(&monday(made.day)) {
            week.new += made.count;
        }
    }
    for day in &stats.games {
        if let Some(week) = weeks.get_mut(&monday(day.day)) {
            week.games
                .add(day.finished, day.void, day.fill_in, day.carousel);
        }
    }
    let mut activity = stats.activity.clone();
    activity.sort_by_key(|day| day.day);
    for day in &activity {
        if let Some(week) = weeks.get_mut(&monday(day.day)) {
            week.daily.0 += day.daily;
            week.daily.1 += 1;
            week.weekly = Some(day.weekly);
        }
    }
    weeks.into_iter().rev().collect()
}

/// The strip of figures over the period.
fn strip(lang: Lang, stats: &Statistics, all: Tally) -> AnyView {
    let accounts = parts::figure(Figure {
        mark: glyph::USERS,
        label: words::admin_stats_accounts(lang),
        value: words::number(lang, stats.accounts.people),
        sub: words::admin_stats_accounts_sub(lang, &words::number(lang, stats.accounts.ai)),
        tone: Tone::Calm,
        share: None,
        go: None,
    });
    let made: u64 = stats.new_accounts.iter().map(|day| day.count).sum();
    let new = parts::figure(Figure {
        mark: glyph::USER_PLUS,
        label: words::admin_stats_new(lang),
        value: words::number(lang, made),
        sub: words::admin_stats_new_sub(lang).to_owned(),
        tone: Tone::Calm,
        share: None,
        go: None,
    });
    let games = parts::figure(Figure {
        mark: glyph::TROPHY,
        label: words::admin_stats_games(lang),
        value: words::number(lang, all.finished),
        sub: words::admin_stats_games_sub(
            lang,
            &share_text(lang, all.void, all.finished + all.void),
            &share_text(lang, all.ai(), all.finished),
        ),
        tone: Tone::Calm,
        share: None,
        go: None,
    });
    let outcomes = stats.people_against_ai;
    let played = outcomes.wins + outcomes.losses + outcomes.draws;
    let versus = parts::figure(Figure {
        mark: glyph::BOT,
        label: words::admin_stats_versus(lang),
        value: share_text(lang, outcomes.wins, played),
        sub: if played == 0 {
            words::admin_stats_versus_none(lang).to_owned()
        } else {
            words::admin_stats_versus_sub(
                lang,
                &words::number(lang, outcomes.wins),
                &words::number(lang, outcomes.losses),
                &words::number(lang, outcomes.draws),
            )
        },
        tone: Tone::Calm,
        share: (played > 0).then_some((outcomes.wins, played)),
        go: None,
    });
    let latest = stats.activity.iter().max_by_key(|day| day.day);
    let active = parts::figure(Figure {
        mark: glyph::ACTIVITY,
        label: words::admin_stats_active(lang),
        value: latest.map_or_else(|| "–".to_owned(), |day| words::number(lang, day.daily)),
        sub: latest.map_or_else(
            || words::admin_stats_active_none(lang).to_owned(),
            |day| {
                words::admin_stats_active_sub(
                    lang,
                    &day_text(day.day),
                    &words::number(lang, day.weekly),
                )
            },
        ),
        tone: Tone::Calm,
        share: None,
        go: None,
    });
    parts::figures(
        words::admin_stats_figures(lang),
        view! { {accounts}{new}{games}{versus}{active} },
    )
}

/// A table in its scrolling box, named by the heading `label`.
fn table(label: &'static str, head: impl IntoView, body: impl IntoView) -> AnyView {
    view! {
        <div class="admin-table" role="region" aria-labelledby=label tabindex="0">
            <table>
                <thead><tr>{head}</tr></thead>
                <tbody>{body}</tbody>
            </table>
        </div>
    }
    .into_any()
}

/// The games by format: how many, the void and the AI's share, and how
/// long they took.
fn formats(lang: Lang, stats: &Statistics, by: &BTreeMap<Format, Tally>) -> AnyView {
    let rows = Format::ALL
        .into_iter()
        .map(|format| {
            let tally = by.get(&format).copied().unwrap_or_default();
            let took = stats.durations.iter().find(|d| d.format == format);
            let (median, p90) = took.map_or_else(
                || ("–".to_owned(), "–".to_owned()),
                |d| (minutes_text(lang, d.median), minutes_text(lang, d.p90)),
            );
            view! {
                <tr>
                    <th scope="row">{format_name(format)}</th>
                    <td class="num">{words::number(lang, tally.finished)}</td>
                    <td class="num">{share_text(lang, tally.void, tally.finished + tally.void)}</td>
                    <td class="num">{words::number(lang, tally.fill_in)}</td>
                    <td class="num">{words::number(lang, tally.carousel)}</td>
                    <td class="num">{share_text(lang, tally.ai(), tally.finished)}</td>
                    <td class="num">{median}</td>
                    <td class="num">{p90}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            {parts::head(glyph::TROPHY, "admin-stats-formats-title", words::admin_stats_formats(lang))}
            <p class="meta">{words::admin_stats_formats_lead(lang)}</p>
            {table(
                "admin-stats-formats-title",
                view! {
                    <th scope="col">{words::admin_games_format(lang)}</th>
                    <th scope="col">{words::admin_stats_finished(lang)}</th>
                    <th scope="col">{words::admin_stats_void(lang)}</th>
                    <th scope="col">{words::admin_games_fill_in(lang)}</th>
                    <th scope="col">{words::admin_games_carousel(lang)}</th>
                    <th scope="col">{words::admin_stats_ai_share(lang)}</th>
                    <th scope="col">{words::admin_stats_median(lang)}</th>
                    <th scope="col">{words::admin_stats_p90(lang)}</th>
                },
                rows,
            )}
        </section>
    }
    .into_any()
}

/// The period week by week, newest first.
fn by_week(lang: Lang, stats: &Statistics, today: i64) -> AnyView {
    let rows = weeks(stats, today)
        .into_iter()
        .map(|(start, week)| {
            let daily = (week.daily.1 > 0).then(|| {
                // the mean, rounded half up
                words::number(lang, (week.daily.0 * 2 + week.daily.1) / (2 * week.daily.1))
            });
            view! {
                <tr>
                    <th scope="row" class="num">{day_text(start)}</th>
                    <td class="num">{words::number(lang, week.new)}</td>
                    <td class="num">{words::number(lang, week.games.finished)}</td>
                    <td class="num">{share_text(lang, week.games.void, week.games.finished + week.games.void)}</td>
                    <td class="num">{share_text(lang, week.games.ai(), week.games.finished)}</td>
                    <td class="num">{daily.unwrap_or_else(|| "–".to_owned())}</td>
                    <td class="num">{week.weekly.map_or_else(|| "–".to_owned(), |n| words::number(lang, n))}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            {parts::head(glyph::CALENDAR, "admin-stats-weeks-title", words::admin_stats_weeks(lang))}
            <p class="meta">{words::admin_stats_weeks_lead(lang)}</p>
            {table(
                "admin-stats-weeks-title",
                view! {
                    <th scope="col">{words::admin_stats_week(lang)}</th>
                    <th scope="col">{words::admin_stats_new(lang)}</th>
                    <th scope="col">{words::admin_stats_finished(lang)}</th>
                    <th scope="col">{words::admin_stats_void(lang)}</th>
                    <th scope="col">{words::admin_stats_ai_share(lang)}</th>
                    <th scope="col">{words::admin_stats_daily(lang)}</th>
                    <th scope="col">{words::admin_stats_weekly(lang)}</th>
                },
                rows,
            )}
        </section>
    }
    .into_any()
}

/// The running season's players by format and league.
fn leagues(lang: Lang, stats: &Statistics) -> AnyView {
    let body = if stats.leagues.is_empty() {
        parts::empty(glyph::MEDAL, words::admin_stats_leagues_none(lang))
    } else {
        let rows = stats
            .leagues
            .iter()
            .map(|count| {
                view! {
                    <tr>
                        <th scope="row">{format_name(count.format)}</th>
                        <td>{league_name(lang, count.league)}</td>
                        <td class="num">{words::number(lang, count.people)}</td>
                        <td class="num">{words::number(lang, count.ai)}</td>
                    </tr>
                }
            })
            .collect_view();
        table(
            "admin-stats-leagues-title",
            view! {
                <th scope="col">{words::admin_games_format(lang)}</th>
                <th scope="col">{words::admin_stats_league(lang)}</th>
                <th scope="col">{words::admin_stats_people(lang)}</th>
                <th scope="col">{words::admin_stats_ai(lang)}</th>
            },
            rows,
        )
    };
    view! {
        <section class="card">
            {parts::head(glyph::MEDAL, "admin-stats-leagues-title", words::admin_stats_leagues(lang))}
            {body}
        </section>
    }
    .into_any()
}

/// The hosts with the most finished games.
fn hosts(lang: Lang, stats: &Statistics, all: Tally) -> AnyView {
    let body = if stats.hosts.is_empty() {
        parts::empty(glyph::SERVER, words::admin_stats_hosts_none(lang))
    } else {
        let rows = stats
            .hosts
            .iter()
            .map(|host| {
                view! {
                    <tr>
                        <th scope="row"><bdi translate="no">{host.origin.clone()}</bdi></th>
                        <td class="num">{words::number(lang, host.games)}</td>
                        <td class="num">{share_text(lang, host.games, all.finished)}</td>
                    </tr>
                }
            })
            .collect_view();
        table(
            "admin-stats-hosts-title",
            view! {
                <th scope="col">{words::admin_games_host(lang)}</th>
                <th scope="col">{words::admin_stats_finished(lang)}</th>
                <th scope="col">{words::admin_stats_share(lang)}</th>
            },
            rows,
        )
    };
    view! {
        <section class="card">
            {parts::head(glyph::SERVER, "admin-stats-hosts-title", words::admin_stats_hosts(lang))}
            {body}
        </section>
    }
    .into_any()
}

/// The retention of the last weeks' accounts: for each week's accounts,
/// how many signed in with their password in each week after.
fn retention(lang: Lang, stats: &Statistics, today: i64) -> AnyView {
    let this_week = monday(today);
    let cells: BTreeMap<(i64, i64), u64> = stats
        .retention
        .iter()
        .map(|cell| ((cell.cohort, cell.week), cell.accounts))
        .collect();
    let mut cohorts = stats.cohorts.clone();
    cohorts.sort_by_key(|cohort| std::cmp::Reverse(cohort.day));
    let body = if cohorts.is_empty() {
        parts::empty(glyph::USERS, words::admin_stats_retention_none(lang))
    } else {
        let rows = cohorts
            .iter()
            .map(|cohort| {
                let weeks = (0..i64::from(RETENTION_WEEKS))
                    .map(|after| {
                        let week = cohort.day + 7 * after;
                        if week > this_week {
                            return view! { <td></td> }.into_any();
                        }
                        let n = cells.get(&(cohort.day, week)).copied().unwrap_or(0);
                        view! {
                            <td class="num">
                                {words::number(lang, n)}
                                <span class="admin-stats-share">{share_text(lang, n, cohort.count)}</span>
                            </td>
                        }
                        .into_any()
                    })
                    .collect_view();
                view! {
                    <tr>
                        <th scope="row" class="num">{day_text(cohort.day)}</th>
                        <td class="num">{words::number(lang, cohort.count)}</td>
                        {weeks}
                    </tr>
                }
            })
            .collect_view();
        let after = (0..RETENTION_WEEKS)
            .map(|n| {
                view! { <th scope="col">{words::admin_stats_after(lang, &words::number(lang, u64::from(n)))}</th> }
            })
            .collect_view();
        table(
            "admin-stats-retention-title",
            view! {
                <th scope="col">{words::admin_stats_cohort(lang)}</th>
                <th scope="col">{words::admin_stats_size(lang)}</th>
                {after}
            },
            rows,
        )
    };
    view! {
        <section class="card">
            {parts::head(glyph::USER_CHECK, "admin-stats-retention-title", words::admin_stats_retention(lang))}
            <p class="meta">{words::admin_stats_retention_lead(lang)}</p>
            {body}
        </section>
    }
    .into_any()
}

/// The country counts as the page holds them: asked after the statistics,
/// never beside them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Countries {
    Loading,
    Ready(Vec<CountryCount>),
    Failed,
}

/// A month's count as a cell writes it: its number, "< 5" below five, and
/// 0 where nothing was counted.
fn tally_text(lang: Lang, tally: Option<Count>) -> String {
    match tally.map(Count::shown) {
        None => "0".to_owned(),
        Some(Some(n)) => words::number(lang, u64::from(n)),
        Some(None) => words::admin_stats_few(lang).to_owned(),
    }
}

/// How a count sorts: its number, any count below five as one more than
/// nothing, and nothing last.
fn tally_rank(tally: Option<Count>) -> u32 {
    match tally.map(Count::shown) {
        None => 0,
        Some(None) => 1,
        Some(Some(n)) => n,
    }
}

/// One month's rows: each country with its registrations and sign-ins,
/// the most sign-ins first, then the most registrations, then by code.
fn month_rows(counts: &[CountryCount], month: i64) -> Vec<(Country, Option<Count>, Option<Count>)> {
    let mut rows: BTreeMap<Country, (Option<Count>, Option<Count>)> = BTreeMap::new();
    for count in counts.iter().filter(|count| count.month == month) {
        let row = rows.entry(count.country).or_default();
        match count.event {
            CountryEvent::Registration => row.0 = Some(count.count),
            CountryEvent::SignIn => row.1 = Some(count.count),
        }
    }
    let mut rows: Vec<_> = rows
        .into_iter()
        .map(|(country, (made, signed))| (country, made, signed))
        .collect();
    rows.sort_by(|a, b| {
        tally_rank(b.2)
            .cmp(&tally_rank(a.2))
            .then(tally_rank(b.1).cmp(&tally_rank(a.1)))
            .then(a.0.cmp(&b.0))
    });
    rows
}

/// The months the counts hold, newest first.
fn months(counts: &[CountryCount]) -> Vec<i64> {
    let mut months: Vec<i64> = counts.iter().map(|count| count.month).collect();
    months.sort_unstable_by(|a, b| b.cmp(a));
    months.dedup();
    months
}

/// A country as the table names it: its two letters, and for `ZZ` that it
/// is unknown.
fn country_text(lang: Lang, country: Country) -> String {
    if country == Country::UNKNOWN {
        format!("{} (ZZ)", words::admin_stats_unknown(lang))
    } else {
        country.as_str().to_owned()
    }
}

/// The country counts: a month at a time, and DB-IP's attribution, which
/// its licence asks of every page that shows what the lookup found.
fn countries(lang: Lang, read: RwSignal<Countries>) -> impl IntoView {
    let chosen = RwSignal::new(None::<i64>);
    let body = move || match read.get() {
        Countries::Loading => {
            view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }.into_any()
        }
        Countries::Failed => {
            view! { <p class="error" role="alert">{words::admin_stats_countries_failed(lang)}</p> }
                .into_any()
        }
        Countries::Ready(counts) => {
            let months = months(&counts);
            let Some(&newest) = months.first() else {
                return parts::empty(glyph::GLOBE, words::admin_stats_countries_none(lang));
            };
            let month = chosen
                .get()
                .filter(|m| months.contains(m))
                .unwrap_or(newest);
            let options = months
                .iter()
                .map(|&m| {
                    let text = day_text(m);
                    view! { <option value=m.to_string() selected=m == month>{text[..7].to_owned()}</option> }
                })
                .collect_view();
            let rows = month_rows(&counts, month)
                .into_iter()
                .map(|(country, made, signed)| {
                    view! {
                        <tr>
                            <th scope="row"><bdi translate="no">{country_text(lang, country)}</bdi></th>
                            <td class="num">{tally_text(lang, made)}</td>
                            <td class="num">{tally_text(lang, signed)}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <div class="field admin-stats-month">
                    <label for="admin-stats-month">{words::admin_stats_month(lang)}</label>
                    <select id="admin-stats-month" on:change=move |ev| chosen.set(event_target_value(&ev).parse().ok())>
                        {options}
                    </select>
                </div>
                {table(
                    "admin-stats-countries-title",
                    view! {
                        <th scope="col">{words::admin_stats_country(lang)}</th>
                        <th scope="col">{words::admin_stats_registrations(lang)}</th>
                        <th scope="col">{words::admin_stats_sign_ins(lang)}</th>
                    },
                    rows,
                )}
            }
            .into_any()
        }
    };
    let (attribution, link) = ATTRIBUTION;
    view! {
        <section class="card">
            {parts::head(glyph::GLOBE, "admin-stats-countries-title", words::admin_stats_countries(lang))}
            <p class="meta">{words::admin_stats_countries_lead(lang)}</p>
            {body}
            <p class="meta admin-stats-attribution"><a href=link>{attribution}</a></p>
        </section>
    }
}

/// Everything the answer holds.
fn shown(lang: Lang, stats: &Statistics, days: u16) -> AnyView {
    let today = stats.first_day + i64::from(days) - 1;
    let (all, by) = tallies(stats);
    view! {
        {strip(lang, stats, all)}
        {formats(lang, stats, &by)}
        {by_week(lang, stats, today)}
        {leagues(lang, stats)}
        {hosts(lang, stats, all)}
        {retention(lang, stats, today)}
    }
    .into_any()
}

async fn registrations(days: u16, fine: bool) -> Option<Vec<central_api::about::Group>> {
    if fine
        && crate::islands::about::offered().await
        && let Ok(AdminAnswer::Registrations { groups }) =
            common::read(AdminRequest::Registrations { days }).await
    {
        Some(groups)
    } else {
        None
    }
}

pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let days = RwSignal::new(PERIODS[1]);
    let read = RwSignal::new(Read::Loading);
    let counted = RwSignal::new(Countries::Loading);
    let groups = RwSignal::new(None);
    let reading = RwSignal::new(false);
    // the answers of an older request are not shown over a newer one
    let asked = StoredValue::new(0_u32);
    // the statistics, and with `also` the country counts after them: one
    // request at a time; a change of period asks for the statistics alone
    let ask = move |also: bool| {
        let period = days.get_untracked();
        let request = asked.get_value().wrapping_add(1);
        asked.set_value(request);
        reading.set(true);
        leptos::task::spawn_local(async move {
            let found = match common::read(AdminRequest::Statistics { days: period }).await {
                Ok(AdminAnswer::Statistics { statistics }) => Read::Ready(statistics, period),
                Ok(_) | Err(common::Unread::Missing) => {
                    Read::Failed(words::admin_stats_failed(lang))
                }
                Err(unread) => {
                    let Some(text) = cx.unread_text(unread, problem_text(lang, Problem::Failed))
                    else {
                        let _ = reading.try_set(false);
                        return;
                    };
                    Read::Failed(text)
                }
            };
            let fine = matches!(found, Read::Ready(..));
            if asked.try_get_value() == Some(request) {
                let _ = read.try_set(found);
            }
            if also && fine {
                let found = match common::read(AdminRequest::Countries).await {
                    Ok(AdminAnswer::Countries { counts }) => Countries::Ready(counts),
                    _ => Countries::Failed,
                };
                let _ = counted.try_set(found);
            }
            let registrations = registrations(period, fine).await;
            if asked.try_get_value() == Some(request) {
                let _ = groups.try_set(registrations);
                let _ = reading.try_set(false);
            }
        });
    };
    // Effects run in the browser only: the server renders "loading".
    Effect::new(move |_| ask(true));
    let options = PERIODS
        .into_iter()
        .map(|n| {
            view! {
                <option value=n.to_string() selected=n == PERIODS[1]>
                    {words::admin_stats_last(lang, &words::number(lang, u64::from(n)))}
                </option>
            }
        })
        .collect_view();
    view! {
        <div class="admin-page">
            <p class="admin-lead">{words::admin_stats_lead(lang)}</p>
            <p class="meta">{words::admin_stats_note(lang)}</p>
            <div class="admin-top admin-stats-top">
                <div class="field">
                    <label for="admin-stats-days">{words::admin_stats_period(lang)}</label>
                    <select id="admin-stats-days" on:change=move |ev| {
                        if let Ok(n) = event_target_value(&ev).parse::<u16>() {
                            days.set(n);
                            ask(false);
                        }
                    }>{options}</select>
                </div>
                <button type="button" class="button quiet button-sm admin-refresh" id="admin-stats-refresh"
                    aria-busy=move || reading.get().then_some("true")
                    on:click=move |_| {
                        if !reading.get_untracked() {
                            ask(true);
                        }
                    }>
                    {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
                </button>
            </div>
            <div aria-busy=move || reading.get().then_some("true")>
                {move || match read.get() {
                    Read::Loading => view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }.into_any(),
                    Read::Failed(text) => view! {
                        <p class="error" role="alert">{text}</p>
                        <p class="actions">
                            <button type="button" class="button" on:click=move |_| ask(true)>{words::error_again(lang)}</button>
                        </p>
                    }
                    .into_any(),
                    Read::Ready(stats, period) => shown(lang, &stats, period),
                }}
                {countries(lang, counted)}
                {move ||groups.get().map(|rows|super::people::groups(lang,rows))}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::admin::stats::{Accounts, ActivityDay, DayCount, GameDay, Outcomes};

    #[test]
    fn a_share_is_rounded_and_nothing_has_none() {
        assert_eq!(percent(0, 0), None);
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(67));
        assert_eq!(percent(1, 200), Some(1));
        assert_eq!(percent(1, 201), Some(0));
        assert_eq!(percent(5, 5), Some(100));
        assert_eq!(percent(u64::MAX, u64::MAX), Some(100));
    }

    #[test]
    fn a_week_begins_on_its_monday() {
        // 1970-01-01 was a Thursday; 2026-12-14 a Monday
        assert_eq!(monday(0), -3);
        assert_eq!(monday(4), 4);
        let monday_14th = 20_801;
        assert_eq!(day_text(monday_14th), "2026-12-14");
        for day in monday_14th..monday_14th + 7 {
            assert_eq!(monday(day), monday_14th, "{}", day_text(day));
        }
        assert_eq!(monday(monday_14th - 1), monday_14th - 7);
    }

    fn game(day: i64, format: Format, finished: u64) -> GameDay {
        GameDay {
            day,
            format,
            finished,
            void: 1,
            fill_in: 1,
            carousel: 0,
        }
    }

    #[test]
    fn the_weeks_add_up_their_days_newest_first() {
        // Wednesday 2026-12-02 to Friday 2026-12-18
        let (first, today) = (20_789, 20_805);
        let stats = Statistics {
            first_day: first,
            accounts: Accounts { people: 9, ai: 2 },
            new_accounts: vec![
                DayCount {
                    day: first,
                    count: 2,
                },
                DayCount {
                    day: today,
                    count: 3,
                },
            ],
            games: vec![
                game(first, Format::Standard, 4),
                game(first + 1, Format::Commander, 6),
                game(today, Format::Standard, 1),
            ],
            people_against_ai: Outcomes::default(),
            leagues: vec![],
            hosts: vec![],
            durations: vec![],
            activity: vec![
                ActivityDay {
                    day: today,
                    daily: 5,
                    weekly: 9,
                },
                ActivityDay {
                    day: today - 1,
                    daily: 2,
                    weekly: 8,
                },
            ],
            retention: vec![],
            cohorts: vec![],
        };
        let weeks = weeks(&stats, today);
        let mondays: Vec<_> = weeks.iter().map(|(start, _)| day_text(*start)).collect();
        assert_eq!(mondays, ["2026-12-14", "2026-12-07", "2026-11-30"]);
        let (_, last) = weeks[0];
        assert_eq!((last.new, last.games.finished, last.games.void), (3, 1, 1));
        // the daily counts added up over two days, the last weekly count
        assert_eq!((last.daily, last.weekly), ((7, 2), Some(9)));
        let (_, first_week) = weeks[2];
        assert_eq!((first_week.new, first_week.games.finished), (2, 10));
        assert_eq!(first_week.games.ai(), 2);
        assert_eq!(weeks[1].1, Week::default());
        let (all, by) = tallies(&stats);
        assert_eq!((all.finished, all.void, all.ai()), (11, 3, 3));
        assert_eq!(by[&Format::Standard].finished, 5);
        assert!(!by.contains_key(&Format::Highlander));
    }
    fn count(month: i64, code: [u8; 2], event: CountryEvent, n: u64) -> CountryCount {
        CountryCount {
            month,
            country: Country::from_code(code).unwrap(),
            event,
            count: Count::of(n),
        }
    }

    #[test]
    fn a_month_lists_its_countries_most_sign_ins_first_and_few_as_fewer_than_five() {
        let (now, before) = (20_788, 20_757);
        let counts = vec![
            count(now, *b"AT", CountryEvent::SignIn, 3),
            count(now, *b"DE", CountryEvent::Registration, 14),
            count(now, *b"DE", CountryEvent::SignIn, 120),
            count(now, *b"US", CountryEvent::Registration, 2),
            count(now, *b"ZZ", CountryEvent::SignIn, 7),
            count(before, *b"FR", CountryEvent::SignIn, 9),
        ];
        assert_eq!(months(&counts), [now, before]);
        let rows = month_rows(&counts, now);
        let codes: Vec<_> = rows.iter().map(|(c, _, _)| c.as_str().to_owned()).collect();
        assert_eq!(codes, ["DE", "ZZ", "AT", "US"]);
        let lang = Lang::En;
        let texts: Vec<_> = rows
            .iter()
            .map(|(c, made, signed)| {
                (
                    country_text(lang, *c),
                    tally_text(lang, *made),
                    tally_text(lang, *signed),
                )
            })
            .collect();
        assert_eq!(
            texts[1],
            ("Unknown (ZZ)".to_owned(), "0".to_owned(), "7".to_owned())
        );
        assert_eq!(texts[2].2, "< 5");
        assert_eq!(texts[3].1, "< 5");
        assert_eq!(month_rows(&counts, before).len(), 1);
        assert_eq!(months(&[]), Vec::<i64>::new());
    }
}
