//! The AI players at a glance, on their list and at the head of one's own
//! page: whether each is on and, where it plays nothing, why; its ratings,
//! its games of today, its decks and its runner.

use central_api::admin::AdminAiPlayer;
use central_api::admin::ai::{AiSetup, CheckState, RunnerRead};
use central_api::ranked::Format;
use central_api::ranked::ai::AiBadge;
use central_api::ranked::ai::setup::Problem;
use leptos::prelude::*;

use super::{count, decks, elo_text, format_name, name_of, one, one_path, seat};
use crate::data::id_hex;
use crate::islands::account::when;
use crate::islands::chat::glyph;
use crate::islands::ui::ai_badge::{ai_badge, kind_text};
use crate::islands::ui::badges::rank_title;
use crate::words::{self, Lang};

/// How an AI stands: its word, its pill's tone, and why it plays nothing or
/// asks for a look.
pub(super) struct State {
    pub(super) word: &'static str,
    pub(super) tone: &'static str,
    pub(super) why: Option<&'static str>,
}

/// Whether decks are here and a match can draw none of them.
pub(super) fn nothing_to_play(setup: &AiSetup) -> bool {
    !setup.decks.is_empty()
        && Format::ALL
            .iter()
            .all(|format| decks::drawn(&setup.decks, *format) == 0)
}

/// Whether it still has the working name it was made with.
pub(super) fn unnamed(setup: &AiSetup) -> bool {
    setup.seat.as_ref().is_some_and(|seat| !seat.named)
}

/// How the AI stands.
pub(super) fn state(lang: Lang, player: &AdminAiPlayer, setup: &AiSetup) -> State {
    let waiting = setup
        .decks
        .iter()
        .any(|deck| deck.check == CheckState::Waiting);
    let why = if nothing_to_play(setup) {
        Some(if setup.runner == RunnerRead::Never {
            words::ai_why_runner_never(lang)
        } else if waiting {
            words::ai_decks_checking(lang)
        } else {
            words::ai_decks_none_passed(lang)
        })
    } else if !player.enabled && unnamed(setup) {
        Some(words::ai_why_unnamed(lang))
    } else if player.enabled {
        setup.problem.map(|problem| match problem {
            Problem::WrongMind => words::ai_why_wrong_mind(lang),
            Problem::MindNotReady => words::ai_why_mind_not_ready(lang),
            Problem::NoFacts => words::ai_why_no_facts(lang),
            Problem::NoDeck => words::ai_why_no_deck(lang),
            Problem::Stopping => words::ai_why_stopping(lang),
            Problem::Other => words::ai_why_other(lang),
        })
    } else {
        None
    };
    let (word, tone) = match (player.enabled, why.is_some()) {
        (true, false) => (words::ai_on(lang), "ok"),
        (true, true) => (words::ai_on_waits(lang), "bad"),
        (false, _) => (words::ai_off(lang), "off"),
    };
    State { word, tone, why }
}

/// Its games of today, of how many it may play.
fn today(lang: Lang, player: &AdminAiPlayer) -> String {
    let games = words::number(lang, u64::from(player.games_today));
    match player.settings.daily_games {
        Some(most) => words::ai_today_of(lang, &games, &words::number(lang, u64::from(most))),
        None => games,
    }
}

/// Its decks in a line: how many a match may draw, being checked, refused.
fn decks_line(lang: Lang, setup: &AiSetup) -> String {
    if setup.decks.is_empty() {
        return words::ai_decks_on_runner(lang).to_owned();
    }
    let of = |state: fn(&CheckState) -> bool| {
        setup.decks.iter().filter(|deck| state(&deck.check)).count()
    };
    let drawn = Format::ALL
        .iter()
        .map(|format| decks::drawn(&setup.decks, *format))
        .sum();
    let mut parts = vec![words::ai_decks_drawn(lang, &count(lang, drawn))];
    let waiting = of(|check| *check == CheckState::Waiting);
    if waiting > 0 {
        parts.push(words::ai_decks_waiting(lang, &count(lang, waiting)));
    }
    let refused = of(|check| matches!(check, CheckState::Refused(_)));
    if refused > 0 {
        parts.push(words::ai_decks_refused(lang, &count(lang, refused)));
    }
    parts.join(" · ")
}

/// Its runner: when it signed in, and whether it knows the last change.
fn runner_line(lang: Lang, player: &AdminAiPlayer, setup: &AiSetup) -> String {
    let signed_in = player
        .last_sign_in
        .map_or_else(|| words::ai_never(lang).to_owned(), |at| when(lang, at));
    if setup.decks.is_empty() && setup.guidance.is_none() {
        // nothing here that it would have to know
        return signed_in;
    }
    let knows = match setup.runner {
        RunnerRead::Never => words::ai_runner_never(lang),
        RunnerRead::Behind => words::ai_runner_behind(lang),
        RunnerRead::Current => words::ai_runner_current(lang),
    };
    format!("{signed_in} · {knows}")
}

/// What it does now, for the head of its page.
pub(super) fn facts(lang: Lang, player: &AdminAiPlayer, setup: &AiSetup) -> AnyView {
    let offers = if player.offers.is_empty() {
        words::ai_offers_none(lang).to_owned()
    } else {
        player
            .offers
            .iter()
            .map(|format| format_name(*format))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    view! {
        <dl class="facts">
            <dt>{words::ai_today(lang)}</dt>
            <dd class="num">{today(lang, player)}</dd>
            <dt>{words::ai_live(lang)}</dt>
            <dd class="num">{words::number(lang, u64::from(player.live_matches))}</dd>
            <dt>{words::ai_offers(lang)}</dt>
            <dd translate="no">{offers}</dd>
            <dt>{words::ai_last_sign_in(lang)}</dt>
            <dd>{runner_line(lang, player, setup)}</dd>
            <dt>{words::ai_read_at(lang)}</dt>
            <dd>{one::read_at(lang, setup)}</dd>
            <dt>{words::admin_created(lang)}</dt>
            <dd>{when(lang, player.set_at)}</dd>
        </dl>
    }
    .into_any()
}

/// A format's rating in the card: the number and its rank, a dash without
/// one.
fn rating(lang: Lang, format: Format, setup: &AiSetup) -> AnyView {
    let held = setup.ratings.iter().find(|rating| rating.format == format);
    let (elo, rank) = held.map_or_else(
        || ("–".to_owned(), words::ai_rating_none(lang).to_owned()),
        |rating| (elo_text(lang, rating.elo), rank_title(lang, rating.rank)),
    );
    // the mark says that the number was not only played for
    let by_hand = held.and_then(|rating| rating.by_hand).map(|_| {
        view! {
            <span class="ai-hand" role="img" title=words::ai_set_by_hand(lang) aria-label=words::ai_set_by_hand(lang)>{glyph::glyph(glyph::PENCIL)}</span>
        }
    });
    view! {
        <li>
            <span class="ai-rate-format" translate="no">{format_name(format)}</span>
            <span class="ai-rate-elo num">{elo}{by_hand}</span>
            <span class="ai-rate-rank">{rank}</span>
        </li>
    }
    .into_any()
}

/// One AI in the list: everything at a glance, and the way to its page.
pub(super) fn card(lang: Lang, player: &AdminAiPlayer, setup: &AiSetup) -> AnyView {
    let heading = format!("ai-player-{}", id_hex(&player.account));
    let badge = AiBadge {
        kind: player.settings.kind,
        label: player.settings.label.clone(),
    };
    let state = state(lang, player, setup);
    let ratings = Format::ALL
        .into_iter()
        .map(|format| rating(lang, format, setup))
        .collect_view();
    view! {
        <li class="card admin-gw ai-entry" data-standing=state.tone>
            <div class="admin-gw-head">
                <div class="admin-gw-who">
                    <h3 class="admin-gw-name" id=heading.clone()>
                        <a href=one_path(lang, &player.account)><bdi translate="no">{name_of(player)}</bdi></a>
                    </h3>
                    <p class="pills">{ai_badge(lang, &badge)}{seat::pills(lang, setup)}</p>
                </div>
                <p class="pills"><span class=format!("pill {}", state.tone)>{state.word}</span></p>
            </div>
            {state.why.map(|text| view! { <p class="ai-why">{text}</p> })}
            <ul class="ai-rates" aria-label=words::ai_ratings(lang)>{ratings}</ul>
            <dl class="facts">
                <dt>{words::ai_mind(lang)}</dt>
                <dd>{kind_text(lang, player.settings.kind)}" · "<code translate="no">{player.settings.profile.clone()}</code></dd>
                <dt>{words::ai_today(lang)}</dt>
                <dd class="num">{today(lang, player)}</dd>
                <dt>{words::ai_live(lang)}</dt>
                <dd class="num">{words::number(lang, u64::from(player.live_matches))}</dd>
                <dt>{words::ai_decks(lang)}</dt>
                <dd>{decks_line(lang, setup)}</dd>
                <dt>{words::ai_last_sign_in(lang)}</dt>
                <dd>{runner_line(lang, player, setup)}</dd>
            </dl>
            <p class="actions">
                <a class="button" href=one_path(lang, &player.account) aria-describedby=heading>
                    {glyph::glyph(glyph::SLIDERS)}<span>{words::ai_open(lang)}</span></a>
            </p>
        </li>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::admin::AiPlayerSettings;
    use central_api::admin::ai::DeckLine;
    use central_api::ranked::ai::AiKind;

    fn player(enabled: bool) -> AdminAiPlayer {
        AdminAiPlayer {
            account: [1; 16],
            display_name: Some("Inselfreund".into()),
            tag: Some(0x1a2b),
            settings: AiPlayerSettings {
                kind: AiKind::House,
                profile: "house:expert".into(),
                label: "Haus-KI".into(),
                max_games: 1,
                daily_games: Some(40),
                display_name: "Inselfreund".into(),
            },
            enabled,
            live_matches: 0,
            games_today: 3,
            offers: vec![],
            last_sign_in: None,
            set_at: 0,
        }
    }

    fn setup(checks: &[CheckState], runner: RunnerRead) -> AiSetup {
        AiSetup {
            account: [1; 16],
            decks: checks
                .iter()
                .map(|check| DeckLine {
                    id: [1; 16],
                    format: Format::Standard,
                    name: "Inseln".into(),
                    version: 1,
                    copies: 60,
                    in_draw: true,
                    check: check.clone(),
                    changed_at: 0,
                    by_model: false,
                    reserve: 0,
                    exchanges: 0,
                })
                .collect(),
            ratings: vec![],
            guidance: None,
            changes: None,
            name_wanted: false,
            names: vec![],
            seat: None,
            runner,
            read_at: None,
            problem: Some(Problem::MindNotReady),
        }
    }

    /// Why an AI plays nothing: its decks before its runner's own word, which
    /// counts only while it is on; and decks on the runner's machine are no
    /// reason.
    #[test]
    fn an_ai_says_why_it_plays_nothing() {
        let lang = Lang::En;
        let refused = CheckState::Refused(vec!["x".into()]);
        let why = |on: bool, checks: &[CheckState], runner| {
            let state = state(lang, &player(on), &setup(checks, runner));
            (state.tone, state.why)
        };
        let current = RunnerRead::Current;
        assert_eq!(why(false, &[], current), ("off", None));
        assert_eq!(
            why(true, &[], current),
            ("bad", Some(words::ai_why_mind_not_ready(lang)))
        );
        assert_eq!(
            why(false, &[CheckState::Waiting, refused.clone()], current),
            ("off", Some(words::ai_decks_checking(lang)))
        );
        assert_eq!(
            why(true, std::slice::from_ref(&refused), current),
            ("bad", Some(words::ai_decks_none_passed(lang)))
        );
        assert_eq!(
            why(false, &[CheckState::Waiting], RunnerRead::Never).1,
            Some(words::ai_why_runner_never(lang))
        );
        let mut fine = setup(&[CheckState::Passed, refused], current);
        fine.problem = None;
        let state = state(lang, &player(true), &fine);
        assert_eq!((state.tone, state.why), ("ok", None));
        assert_eq!(decks_line(lang, &fine).matches(" · ").count(), 1);
    }
}
