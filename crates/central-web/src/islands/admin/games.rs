//! Ranked games in the administration (Central's `docs/administration.md`
//! §"Ranked games (18 December 2026)"): `/{lang}/account/admin/games` lists
//! every finished ranked game begun in a period of at most 366 days, newest
//! first, by format and by who sat at the table (`AdminRequest::Games`); one
//! account's page lists its games ([`section`],
//! `AdminRequest::AccountGames`).
//!
//! A game names its players by their handle, linked to their page here, and
//! an AI player by its badge; it says how the game ended for each, the Elo
//! change, about how long it took, the host's origin and how a match with an
//! AI was made. Central's answers carry nothing else, and only finished
//! games. Casual games never reach Central, which both places say.
//!
//! The pages are read one after another, never at once. One request for
//! every game reads at most 10,000 matches at Central, so a filter that
//! matches few answers a short page that still has a next: the page goes on
//! asking, one request after another and at most [`ROUNDS`] in a row, until
//! it holds a page's worth or the period's start, and then offers more.
//! The period is days in UTC, both included; one Central would refuse is
//! said and never sent. Nothing of the filter goes into the address.

use central_api::admin::games::{
    AdminGame, GameArranged, GameFilter, GamePlayer, GameResult, GameSeats,
};
use central_api::admin::{AdminAnswer, AdminRequest, PAGE};
use central_api::ranked::Format;
use leptos::prelude::*;

use super::Listing;
use super::common::{self, Cx};
use super::parts;
use crate::data::id_hex;
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::focus;
use crate::islands::ui::ai_badge::ai_badge;
use crate::islands::ui::badges::format_name;
use crate::islands::ui::datepicker::day_picker;
use crate::words::{self, Lang};

/// Seconds in a day.
const DAY: i64 = 86_400;

/// The most requests one "Show more" sends in a row while the pages come
/// back short: 100,000 matches read at Central at the most.
const ROUNDS: usize = 10;

/// Days since 1970-01-01 of the date `y-m-d` in the proleptic Gregorian
/// calendar (Howard Hinnant's `days_from_civil`).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of `days` since 1970-01-01, as `(year, month, day)`.
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The day a date field gives (`2026-12-18`), in days since 1970; none for
/// anything else, a day that does not exist among them.
fn read_day(text: &str) -> Option<i64> {
    let mut parts = text.trim().splitn(3, '-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let number = |part: &str| {
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse::<i64>().ok())
            .flatten()
    };
    let (year, month, day) = (number(year)?, number(month)?, number(day)?);
    if !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    // a day past its month's end comes back as another date
    (civil_from_days(days) == (year, month, day)).then_some(days)
}

/// The date a date field shows for `days` since 1970.
pub(super) fn day_text(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The filter of the form's fields, the days both included and read in
/// UTC; none where Central would refuse the period.
fn filter_of(
    format: Option<Format>,
    seats: GameSeats,
    first: &str,
    last: &str,
) -> Option<GameFilter> {
    let (first, last) = (read_day(first)?, read_day(last)?);
    let filter = GameFilter {
        format,
        seats,
        from: first.checked_mul(DAY)?,
        until: last.checked_add(1)?.checked_mul(DAY)?,
    };
    filter.valid().then_some(filter)
}

/// What a select's value names.
fn format_of(value: &str) -> Option<Format> {
    value.parse().ok()
}

fn seats_of(value: &str) -> GameSeats {
    match value {
        "people" => GameSeats::People,
        "mixed" => GameSeats::Mixed,
        "ai" => GameSeats::Ai,
        _ => GameSeats::Everyone,
    }
}

/// An Elo change as the table writes it: a sign, and none for no change.
fn delta_text(lang: Lang, delta: Option<i32>) -> String {
    match delta {
        None => "–".to_owned(),
        Some(0) => "0".to_owned(),
        Some(d) if d > 0 => format!("+{}", words::number(lang, u64::from(d.unsigned_abs()))),
        Some(d) => format!("−{}", words::number(lang, u64::from(d.unsigned_abs()))),
    }
}

/// About how long a game took, in whole minutes, at least one.
fn minutes(seconds: u32) -> u64 {
    u64::from(seconds.div_ceil(60).max(1))
}

fn result_text(lang: Lang, result: GameResult) -> &'static str {
    match result {
        GameResult::Win => words::admin_games_win(lang),
        GameResult::Loss => words::admin_games_loss(lang),
        GameResult::Draw => words::admin_games_draw(lang),
    }
}

fn result_class(result: GameResult) -> &'static str {
    match result {
        GameResult::Win => "pill good",
        GameResult::Loss => "pill bad",
        GameResult::Draw => "pill",
    }
}

fn arranged_text(lang: Lang, arranged: Option<GameArranged>) -> &'static str {
    match arranged {
        None => words::admin_games_queue(lang),
        Some(GameArranged::FillIn) => words::admin_games_fill_in(lang),
        Some(GameArranged::Carousel) => words::admin_games_carousel(lang),
    }
}

/// A player: its handle linked to its page, else the end of its id, and an
/// AI player's badge.
fn player_view(lang: Lang, player: &GamePlayer) -> impl IntoView + use<> {
    let name = common::handle(player.display_name.as_deref(), player.tag)
        .unwrap_or_else(|| common::id_end(&player.account));
    let badge = player
        .ai
        .as_ref()
        .map(|badge| view! { " " {ai_badge(lang, badge)} });
    view! {
        <a href=common::user_path(lang, &player.account)><bdi translate="no">{name}</bdi></a>
        {badge}
    }
}

/// How the game ended for `player`, and its Elo change.
fn outcome_view(lang: Lang, player: &GamePlayer) -> impl IntoView + use<> {
    view! {
        <span class=result_class(player.result)>{result_text(lang, player.result)}</span>
        " "
        <span class="num">{delta_text(lang, player.delta)}</span>
    }
}

fn duration_text(lang: Lang, game: &AdminGame) -> String {
    words::admin_games_minutes(lang, &words::number(lang, minutes(game.seconds)))
}

/// A row of the list of every game.
fn every_row(lang: Lang, game: &AdminGame) -> impl IntoView + use<> {
    let [first, second] = &game.players;
    view! {
        <tr>
            <th scope="row" class="num" tabindex="-1" id=format!("admin-game-{}", id_hex(&game.id))>{when(lang, game.finished_at)}</th>
            <td>{format_name(game.format)}</td>
            <td>{player_view(lang, first)}<br />{outcome_view(lang, first)}</td>
            <td>{player_view(lang, second)}<br />{outcome_view(lang, second)}</td>
            <td class="num">{duration_text(lang, game)}</td>
            <td><code translate="no">{game.origin.clone()}</code></td>
            <td>{arranged_text(lang, game.arranged)}</td>
        </tr>
    }
}

/// A row of one account's games: the account's side of it.
fn account_row(lang: Lang, account: [u8; 16], game: &AdminGame) -> impl IntoView + use<> {
    let mine = usize::from(game.players[0].account != account);
    let (own, other) = (&game.players[mine], &game.players[1 - mine]);
    view! {
        <tr>
            <th scope="row" class="num" tabindex="-1" id=format!("admin-game-{}", id_hex(&game.id))>{when(lang, game.finished_at)}</th>
            <td>{format_name(game.format)}</td>
            <td>{player_view(lang, other)}</td>
            <td><span class=result_class(own.result)>{result_text(lang, own.result)}</span></td>
            <td class="num">{delta_text(lang, own.delta)}</td>
            <td class="num">{duration_text(lang, game)}</td>
            <td><code translate="no">{game.origin.clone()}</code></td>
        </tr>
    }
}

/// What a list asks Central.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    /// Every game the filter keeps.
    Every(GameFilter),
    /// One account's games.
    Account([u8; 16]),
}

impl Asking {
    fn request(self, before: Option<[u8; 16]>) -> AdminRequest {
        match self {
            Asking::Every(filter) => AdminRequest::Games { filter, before },
            Asking::Account(account) => AdminRequest::AccountGames { account, before },
        }
    }
}

/// A list's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
struct List {
    cx: Cx,
    asking: RwSignal<Option<Asking>>,
    games: RwSignal<Vec<AdminGame>>,
    /// Where the next page starts; none at the end.
    next: RwSignal<Option<[u8; 16]>>,
    listing: RwSignal<Listing>,
    adding: RwSignal<bool>,
    /// The newest list asked for: an older one's answers are not drawn.
    generation: StoredValue<u32>,
}

impl List {
    fn new(cx: Cx, asking: Option<Asking>) -> Self {
        List {
            cx,
            asking: RwSignal::new(asking),
            games: RwSignal::new(Vec::new()),
            next: RwSignal::new(None),
            listing: RwSignal::new(Listing::Loading),
            adding: RwSignal::new(false),
            generation: StoredValue::new(0),
        }
    }

    /// Starts the list `asking` afresh.
    fn start(self, asking: Asking) {
        let Some(generation) = self.generation.try_get_value() else {
            return;
        };
        self.generation.set_value(generation.wrapping_add(1));
        self.adding.set(false);
        self.asking.set(Some(asking));
        self.games.set(Vec::new());
        self.next.set(None);
        self.listing.set(Listing::Loading);
        self.read(None);
    }

    /// Reads from `before` on, a request at a time, until a page's worth
    /// came, the list ended or [`ROUNDS`] requests were made.
    fn read(self, before: Option<[u8; 16]>) {
        let (Some(asking), Some(generation)) =
            (self.asking.get_untracked(), self.generation.try_get_value())
        else {
            return;
        };
        let lang = self.cx.lang;
        leptos::task::spawn_local(async move {
            let current = move || self.generation.try_get_value() == Some(generation);
            let mut cursor = before;
            let mut found: Vec<AdminGame> = Vec::new();
            let mut failed = None;
            for _ in 0..ROUNDS {
                match common::read(asking.request(cursor)).await {
                    Ok(AdminAnswer::Games { games, next }) => {
                        found.extend(games);
                        cursor = next;
                        if found.len() >= PAGE || cursor.is_none() {
                            break;
                        }
                    }
                    Ok(_) => {
                        failed = Some(problem_text(lang, Problem::Failed));
                        break;
                    }
                    Err(unread) => {
                        if current() {
                            failed = self
                                .cx
                                .unread_text(unread, problem_text(lang, Problem::Failed));
                        }
                        if failed.is_none() {
                            // signed out: the area says so
                            return;
                        }
                        break;
                    }
                }
            }
            if !current() {
                return;
            }
            let first = found.first().map(|game| id_hex(&game.id));
            let _ = self.games.try_update(|games| games.extend(found));
            let _ = self.next.try_set(cursor);
            let _ = self.listing.try_set(match failed {
                Some(text) => Listing::Failed(text),
                None => Listing::Ready,
            });
            let _ = self.adding.try_set(false);
            // after "Show more" the keyboard goes on at the first new game
            if before.is_some()
                && let Some(key) = first
            {
                focus::after_render(format!("#admin-game-{key}"));
            }
        });
    }

    /// "Show more", and trying again: from where the list stopped.
    fn more(self) {
        if self.adding.get_untracked() {
            return;
        }
        self.adding.set(true);
        self.listing.set(Listing::Ready);
        self.read(self.next.get_untracked());
    }

    /// The list as it stands: the games, what failed, and more.
    fn shown(self, label: &'static str, account: Option<[u8; 16]>) -> impl IntoView {
        let lang = self.cx.lang;
        move || {
            let games = self.games.get();
            let listing = self.listing.get();
            let next = self.next.get();
            let failed = match listing {
                Listing::Failed(text) => Some(view! {
                    <p class="error" role="alert">{text}</p>
                    <p class="actions">
                        <button type="button" class="button" on:click=move |_| self.more()>
                            {words::error_again(lang)}
                        </button>
                    </p>
                }),
                _ => None,
            };
            let more = (listing == Listing::Ready && next.is_some()).then(|| {
                let text = if games.is_empty() {
                    words::admin_games_search_on(lang)
                } else {
                    words::admin_more(lang)
                };
                view! {
                    <p class="actions">
                        <button type="button" class="button"
                            aria-disabled=move || self.adding.get().then_some("true")
                            on:click=move |_| self.more()>{text}</button>
                    </p>
                }
            });
            if listing == Listing::Loading {
                return view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }
                    .into_any();
            }
            if games.is_empty() {
                let empty = match (&listing, next) {
                    (Listing::Failed(_), _) => None,
                    (_, Some(_)) => Some(
                        view! { <p role="status" class="meta">{words::admin_games_searched(lang)}</p> }
                            .into_any(),
                    ),
                    (_, None) => Some(parts::empty(glyph::FILE_TEXT, words::admin_games_none(lang))),
                };
                return view! { {empty}{failed}{more} }.into_any();
            }
            let table = match account {
                None => {
                    let body = games
                        .iter()
                        .map(|game| every_row(lang, game))
                        .collect_view();
                    view! {
                        <div class="admin-table" role="region" aria-labelledby=label tabindex="0">
                            <table>
                                <thead>
                                    <tr>
                                        <th scope="col">{words::admin_games_ended(lang)}</th>
                                        <th scope="col">{words::admin_games_format(lang)}</th>
                                        <th scope="col">{words::admin_games_first(lang)}</th>
                                        <th scope="col">{words::admin_games_second(lang)}</th>
                                        <th scope="col">{words::admin_games_duration(lang)}</th>
                                        <th scope="col">{words::admin_games_host(lang)}</th>
                                        <th scope="col">{words::admin_games_made(lang)}</th>
                                    </tr>
                                </thead>
                                <tbody>{body}</tbody>
                            </table>
                        </div>
                    }
                    .into_any()
                }
                Some(account) => {
                    let body = games
                        .iter()
                        .map(|game| account_row(lang, account, game))
                        .collect_view();
                    view! {
                        <div class="admin-table" role="region" aria-labelledby=label tabindex="0">
                            <table>
                                <thead>
                                    <tr>
                                        <th scope="col">{words::admin_games_ended(lang)}</th>
                                        <th scope="col">{words::admin_games_format(lang)}</th>
                                        <th scope="col">{words::admin_games_opponent(lang)}</th>
                                        <th scope="col">{words::admin_games_result(lang)}</th>
                                        <th scope="col">{words::admin_games_elo(lang)}</th>
                                        <th scope="col">{words::admin_games_duration(lang)}</th>
                                        <th scope="col">{words::admin_games_host(lang)}</th>
                                    </tr>
                                </thead>
                                <tbody>{body}</tbody>
                            </table>
                        </div>
                    }
                    .into_any()
                }
            };
            view! { {table}{failed}{more} }.into_any()
        }
    }
}

/// The form's fields.
#[derive(Clone, Copy)]
struct Form {
    format: RwSignal<Option<Format>>,
    seats: RwSignal<GameSeats>,
    first: RwSignal<Option<String>>,
    last: RwSignal<Option<String>>,
    error: RwSignal<Option<&'static str>>,
}

impl Form {
    /// The last 30 days, today among them, in every format and seating.
    fn new() -> Self {
        let today = common::now().div_euclid(DAY);
        Form {
            format: RwSignal::new(None),
            seats: RwSignal::new(GameSeats::Everyone),
            first: RwSignal::new(Some(day_text(today - 29))),
            last: RwSignal::new(Some(day_text(today))),
            error: RwSignal::new(None),
        }
    }

    fn filter(self) -> Option<GameFilter> {
        filter_of(
            self.format.get_untracked(),
            self.seats.get_untracked(),
            self.first.get_untracked().as_deref().unwrap_or_default(),
            self.last.get_untracked().as_deref().unwrap_or_default(),
        )
    }
}

fn filter_form(lang: Lang, form: Form, list: List) -> impl IntoView {
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if let Some(filter) = form.filter() {
            form.error.set(None);
            list.start(Asking::Every(filter));
        } else {
            form.error.set(Some(words::admin_games_period_bad(lang)));
            focus::after_render("#admin-games-from");
        }
    };
    view! {
        <form class="form" method="post" novalidate=true on:submit=submit
            aria-labelledby="admin-games-filter-title">
            <h2 id="admin-games-filter-title" class="visually-hidden">{words::admin_games_filter(lang)}</h2>
            <div class="admin-pair">
                <div class="field">
                    <label for="admin-games-format">{words::admin_games_format(lang)}</label>
                    <select id="admin-games-format" on:change=move |ev| form.format.set(format_of(&event_target_value(&ev)))>
                        <option value="" selected=true>{words::admin_games_format_all(lang)}</option>
                        {Format::ALL.into_iter().map(|format| view! { <option value=format.as_str()>{format_name(format)}</option> }).collect_view()}
                    </select>
                </div>
                <div class="field">
                    <label for="admin-games-seats">{words::admin_games_seats(lang)}</label>
                    <select id="admin-games-seats" on:change=move |ev| form.seats.set(seats_of(&event_target_value(&ev)))>
                        <option value="everyone" selected=true>{words::admin_games_seats_everyone(lang)}</option>
                        <option value="people">{words::admin_games_seats_people(lang)}</option>
                        <option value="mixed">{words::admin_games_seats_mixed(lang)}</option>
                        <option value="ai">{words::admin_games_seats_ai(lang)}</option>
                    </select>
                </div>
                {day_picker(lang, "admin-games-from", words::admin_games_from(lang), form.first, "", false)}
                {day_picker(lang, "admin-games-until", words::admin_games_until(lang), form.last, "", true)}
            </div>
            <p class="meta" id="admin-games-period-hint">{words::admin_games_period_hint(lang)}</p>
            <p class="error" role="alert">{move || form.error.get()}</p>
            <div class="button-row">
                <button type="submit" class="button primary">{words::admin_games_show(lang)}</button>
            </div>
        </form>
    }
}

/// The page: the filter and the games it keeps, the last 30 days first.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let form = Form::new();
    let list = List::new(cx, None);
    // Effects run in the browser only: the server renders "loading".
    Effect::new(move |_| {
        if let Some(filter) = form.filter() {
            list.start(Asking::Every(filter));
        }
    });
    view! {
        <p class="admin-lead">{words::admin_games_lead(lang)}</p>
        <p class="meta">{words::admin_games_casual(lang)}</p>
        <section class="card">
            {filter_form(lang, form, list)}
        </section>
        <section class="card">
            {parts::head(glyph::FILE_TEXT, "admin-games-list-title", words::admin_games_title(lang))}
            <div aria-busy=move || (list.listing.get() == Listing::Loading || list.adding.get()).then_some("true")>
                {list.shown("admin-games-list-title", None)}
            </div>
        </section>
    }
}

/// One account's games, on its page: newest first, 50 at a time.
pub fn section(cx: Cx, account: [u8; 16]) -> impl IntoView {
    let lang = cx.lang;
    let list = List::new(cx, Some(Asking::Account(account)));
    Effect::new(move |_| list.start(Asking::Account(account)));
    view! {
        <section class="card">
            {parts::head(glyph::FILE_TEXT, "admin-user-games", words::admin_games_title(lang))}
            <p class="meta">{words::admin_games_user_lead(lang)}</p>
            <div aria-busy=move || (list.listing.get() == Listing::Loading || list.adding.get()).then_some("true")>
                {list.shown("admin-user-games", Some(account))}
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_field_s_day_is_read_as_the_calendar_has_it() {
        assert_eq!(read_day("1970-01-01"), Some(0));
        assert_eq!(read_day("2026-12-18"), Some(20_805));
        assert_eq!(read_day("2024-02-29"), Some(19_782));
        for bad in [
            "",
            "2026-2-18",
            "2026-02-30",
            "2025-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-12-00",
            "26-12-18",
            "2026/12/18",
            "+026-12-18",
            "2026-12-1a",
            "2026-12-18-1",
        ] {
            assert_eq!(read_day(bad), None, "{bad}");
        }
        for days in [-1, 0, 59, 365, 19_782, 20_805, 2_932_896] {
            assert_eq!(read_day(&day_text(days)), Some(days), "{days}");
        }
    }

    #[test]
    fn a_period_is_whole_utc_days_and_at_most_366_of_them() {
        let filter = filter_of(None, GameSeats::People, "2026-12-01", "2026-12-18").unwrap();
        assert_eq!(filter.from, read_day("2026-12-01").unwrap() * DAY);
        assert_eq!(filter.until, (read_day("2026-12-18").unwrap() + 1) * DAY);
        assert_eq!(filter.seats, GameSeats::People);
        // one day, and a whole leap year
        assert!(filter_of(None, GameSeats::Everyone, "2026-12-18", "2026-12-18").is_some());
        assert!(filter_of(None, GameSeats::Everyone, "2024-01-01", "2024-12-31").is_some());
        for (first, last) in [
            ("2026-12-18", "2026-12-17"),
            ("2023-01-01", "2023-12-31\u{0}"),
            ("2024-01-01", "2025-01-01"),
            ("1969-12-31", "1970-01-01"),
            ("", "2026-12-18"),
        ] {
            assert_eq!(
                filter_of(None, GameSeats::Everyone, first, last),
                None,
                "{first}..{last}"
            );
        }
    }

    #[test]
    fn a_game_s_numbers_are_written_with_their_sign_and_in_minutes() {
        assert_eq!(delta_text(Lang::En, Some(12)), "+12");
        assert_eq!(delta_text(Lang::En, Some(-7)), "−7");
        assert_eq!(delta_text(Lang::En, Some(0)), "0");
        assert_eq!(delta_text(Lang::En, None), "–");
        assert_eq!(delta_text(Lang::En, Some(i32::MIN)), "−2,147,483,648");
        assert_eq!(
            (minutes(0), minutes(59), minutes(60), minutes(61)),
            (1, 1, 1, 2)
        );
        assert_eq!(seats_of("mixed"), GameSeats::Mixed);
        assert_eq!(seats_of("bots"), GameSeats::Everyone);
        assert_eq!(format_of("commander"), Some(Format::Commander));
        assert_eq!(format_of(""), None);
    }
}
