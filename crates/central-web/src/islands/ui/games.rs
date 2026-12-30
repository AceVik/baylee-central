//! A player's finished ranked games on their public page, the newest first
//! and a page at a time, as Central tells them (`central_api::games`). An
//! opponent has a name here only where Central sent one.

use central_api::games::{Game, GameCursor, Opponent};
use central_api::profile::{tag_text, utc_date_from_unix_secs};
use central_api::ranked::export::Verdict;
use leptos::prelude::*;

use super::super::time::{format_date_locale, format_iso_date};
use super::ai_badge::ai_badge;
use super::badges::{format_name, rating};
use super::copy_handle::player_path;
use crate::words::{self, Lang};

const DAY: i64 = 86_400;

/// Where the question for the next page stands.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum Asked {
    Waiting,
    Answered,
    Failed,
}

/// The games read so far and the place the next page begins at.
#[derive(Clone, Copy)]
struct List {
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    handle: StoredValue<String>,
    games: RwSignal<Vec<Game>>,
    next: RwSignal<Option<GameCursor>>,
    asked: RwSignal<Asked>,
}

impl List {
    fn new(handle: String) -> Self {
        List {
            handle: StoredValue::new(handle),
            games: RwSignal::new(Vec::new()),
            next: RwSignal::new(None),
            asked: RwSignal::new(Asked::Waiting),
        }
    }

    /// Asks for the next page and puts it below the ones shown. Where the
    /// reader asked, reading goes on at its first game, also when the button
    /// they pressed is gone with the last page.
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
    fn ask(self, pressed: bool) {
        self.asked.set(Asked::Waiting);
        #[cfg(target_arch = "wasm32")]
        leptos::task::spawn_local(async move {
            let handle = self.handle.get_value();
            let after = self.next.get_untracked();
            let Ok(page) = super::super::central::player_games(&handle, after).await else {
                self.asked.set(Asked::Failed);
                return;
            };
            let first = self.games.with_untracked(Vec::len) + 1;
            self.games.update(|games| games.extend(page.games));
            self.next.set(page.next);
            self.asked.set(Asked::Answered);
            if pressed {
                super::super::focus::after_render(format!(".game-row:nth-child({first})"));
            }
        });
    }

    /// The reader's press for more. One question at a time.
    fn more(self) {
        if self.asked.get_untracked() != Asked::Waiting {
            self.ask(true);
        }
    }
}

/// An Elo change with its sign; no sign where nothing changed.
fn change(lang: Lang, delta: i32) -> String {
    let written = rating(lang, delta);
    if delta > 0 {
        format!("+{written}")
    } else {
        written
    }
}

/// Who sat opposite. An AI player is never without its label
/// (docs/play/ai-matches.md §6), and has no tag beside it, as on the boards.
fn opponent(lang: Lang, opponent: &Opponent) -> AnyView {
    let named = |name: &str, tag: u32, mark: AnyView| {
        let tag = tag_text(tag);
        let href = player_path(lang, name, &tag);
        let person = matches!(opponent, Opponent::Person { .. });
        view! {
            <a class="handle-link" href=href translate="no">
                <bdi>{name.to_owned()}</bdi>
                {person.then(|| view! { <span class="tag handle-tag">{"#"}{tag}</span> })}
            </a>
            {mark}
        }
        .into_any()
    };
    match opponent {
        Opponent::Unnamed => {
            view! { <span class="game-unnamed">{words::player_games_unnamed(lang)}</span> }
                .into_any()
        }
        Opponent::Person { name, tag } => named(name, *tag, ().into_any()),
        Opponent::Ai { name, tag, badge } => named(name, *tag, ai_badge(lang, badge)),
    }
}

fn row(lang: Lang, game: &Game) -> AnyView {
    let (result, tone) = match game.result {
        Verdict::Won => (words::admin_games_win(lang), "ok"),
        Verdict::Lost => (words::admin_games_loss(lang), "bad"),
        Verdict::Drawn => (words::admin_games_draw(lang), "off"),
    };
    let (year, month, day) = utc_date_from_unix_secs(game.day.saturating_mul(DAY));
    let iso = format_iso_date(year, month, day);
    let date = format_date_locale(lang, &iso);
    let (delta, elo) = (change(lang, game.delta), rating(lang, game.elo));
    let said = words::player_games_elo_said(lang, &delta, &elo);
    view! {
        <li class="game-row" tabindex="-1">
            <span class=format!("game-result pill {tone}")>{result}</span>
            <span class="game-who">
                <span class="game-name">{opponent(lang, &game.opponent)}</span>
                <span class="game-sub">
                    {format_name(game.format)}" · "<bdi>{game.season.clone()}</bdi>
                </span>
            </span>
            <time class="game-day" datetime=iso>{date}</time>
            <span class="game-elo num">
                <span class="game-change" aria-hidden="true">{delta}</span>
                <span class="game-after" aria-hidden="true">
                    <strong>{elo}</strong>" "{words::ranked_elo(lang)}
                </span>
                <span class="visually-hidden">{said}</span>
            </span>
        </li>
    }
    .into_any()
}

/// Below the rows: what the list waits for, or how it goes on.
fn foot(lang: Lang, list: List) -> impl IntoView {
    let some = move || !list.games.with(Vec::is_empty);
    let waiting = move || list.asked.get() == Asked::Waiting;
    view! {
        <div role="status">
            {move || match list.asked.get() {
                Asked::Waiting => Some(words::account_loading(lang)),
                Asked::Answered if !some() => Some(words::player_games_none(lang)),
                Asked::Answered => None,
                Asked::Failed => Some(words::player_games_failed(lang)),
            }.map(|text| view! { <p class="meta">{text}</p> })}
        </div>
        <Show when=move || list.asked.get() == Asked::Failed>
            <button type="button" class="button button-ghost button-sm"
                on:click=move |_| list.more()>{words::ranked_again(lang)}</button>
        </Show>
        <Show when=move || list.next.get().is_some() && list.asked.get() != Asked::Failed>
            <button type="button" class="button button-ghost button-sm"
                aria-disabled=move || waiting().to_string()
                on:click=move |_| list.more()>{words::admin_more(lang)}</button>
        </Show>
    }
}

fn shown(lang: Lang, list: List) -> AnyView {
    let unnamed = move || {
        let is = |game: &Game| game.opponent == Opponent::Unnamed;
        list.games.with(|games| games.iter().any(is))
    };
    view! {
        <section class="card games" aria-labelledby="games">
            <h2 id="games">{words::player_games_title(lang)}</h2>
            <Show when=unnamed>
                <p class="meta">{words::player_games_note(lang)}</p>
            </Show>
            <ol class="game-rows">
                <For
                    each=move || list.games.get().into_iter().enumerate()
                    key=|(at, _)| *at
                    children=move |(_, game)| row(lang, &game)
                />
            </ol>
            <div class="game-foot">{foot(lang, list)}</div>
        </section>
    }
    .into_any()
}

/// The ranked games of the player `handle` names, asked for as it appears.
pub fn games(lang: Lang, handle: String) -> AnyView {
    let list = List::new(handle);
    list.ask(false);
    shown(lang, list)
}

#[cfg(test)]
mod tests {
    use central_api::ranked::Format;
    use central_api::ranked::ai::{AiBadge, AiKind};

    use super::*;

    fn game(opponent: Opponent) -> Game {
        Game {
            day: 20_440,
            format: Format::Commander,
            season: "Winter 2026".into(),
            result: Verdict::Lost,
            delta: -12,
            elo: 1_488,
            opponent,
        }
    }

    fn drawn(games: Vec<Game>) -> String {
        Owner::new().with(|| {
            let list = List::new("Erika#1a2b".into());
            list.games.set(games);
            list.asked.set(Asked::Answered);
            shown(Lang::En, list).to_html()
        })
    }

    #[test]
    fn a_game_says_its_day_its_season_and_what_it_did() {
        let page = drawn(vec![game(Opponent::Person {
            name: "Mara".into(),
            tag: 0x0c4d,
        })]);
        for part in [
            "Lost",
            "Commander",
            "Winter 2026",
            "2025-12-18",
            "18 December 2025",
            "−12",
            "1,488",
            "Mara",
            "/en/player/Mara-0c4d",
        ] {
            assert!(page.contains(part), "{part}: {page}");
        }
        assert!(!page.contains(words::player_games_note(Lang::En)), "{page}");
    }

    /// Whom Central does not name has neither a name nor a link, and the
    /// page says why; an AI player carries its label.
    #[test]
    fn an_opponent_is_named_as_central_names_them() {
        let page = drawn(vec![game(Opponent::Unnamed)]);
        assert!(page.contains("A player"), "{page}");
        assert!(!page.contains("/player/"), "{page}");
        assert!(page.contains(words::player_games_note(Lang::En)), "{page}");
        let page = drawn(vec![game(Opponent::Ai {
            name: "Synthetic".into(),
            tag: 0x0001,
            badge: AiBadge {
                kind: AiKind::House,
                label: "House AI · Expert".into(),
            },
        })]);
        assert!(page.contains("House AI · Expert"), "{page}");
        assert!(page.contains("/en/player/Synthetic-0001"), "{page}");
        assert!(!page.contains("#0001"), "{page}");
        assert!(!page.contains(words::player_games_note(Lang::En)), "{page}");
    }

    #[test]
    fn an_empty_list_says_so() {
        let page = drawn(Vec::new());
        assert!(page.contains(words::player_games_none(Lang::En)), "{page}");
    }

    #[test]
    fn a_change_has_a_sign_and_none_a_plain_nought() {
        let written = [7, 0, -7].map(|delta| change(Lang::En, delta));
        assert_eq!(written, ["+7", "0", "−7"]);
    }
}
