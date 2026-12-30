//! `/{lang}/account/admin/ai`: the AI players (`docs/play/ai-players.md` §1,
//! `docs/play/ai-matches.md` §5, `docs/play/ai-setup.md` §11). The list shows each at a glance (`roster`) and leads to its own
//! page (`one`), where its decks, its ratings, its prompt and its limits are
//! changed. Here an administrator creates one (`create`), sets what holds
//! for every AI (`AiSettings`, `SetAiSettings`), stops them all at once
//! (`StopAllAi`) and makes the runners' tokens (`tokens`).
//!
//! Every form's change goes one way (`act`): it is checked by Central's own
//! rules before anything is sent, and asks for the password once more where
//! Central needs a sign-in less than 30 minutes old (`AdminRequest::fresh`).
//! Stopping every AI and revoking a runner token are the administration's
//! own changes (`common::Flow`), each after its question, and need none.

use std::sync::Arc;

use central_api::Token;
use central_api::admin::ai::league::{Board, LeagueAdmin};
use central_api::admin::ai::{AiAdmin, AiAdminAnswer, AiSetup, TemplateLine};
use central_api::admin::{AdminAiPlayer, AdminAnswer, AdminRequest, AiSettings};
use central_api::ai_runner::AiRunnerTokenInfo;
use central_api::ranked::Format;
use central_api::ranked::ai::{AiKind, MAX_CAROUSEL_GAMES, MAX_GLOBAL_SEATS};
use leptos::prelude::*;

use super::Listing;
use super::common::{self, Asked, Came, Change, Cx, Flow, Note};
use super::parts::{self, Figure, Tone};
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::focus;
use crate::islands::number::{self, Number};
use crate::words::{self, Lang};

mod act;
mod create;
mod decks;
mod drafts;
mod fields;
mod leagues;
mod one;
mod over;
mod rating;
mod roster;
mod rules;
mod seat;
mod standing;
mod tokens;

use act::{Act, Acts, Place, Step};
use create::{Create, Draft};
use drafts::Drafting;
use fields::SettingsFields;
use leagues::Leagues;
pub use one::page as player_page;
use tokens::TokenFields;

/// The most games a day a form takes: an AI player's, and the matches
/// between two AIs (`central-api`'s rule, which the forms' checks repeat).
const DAILY_MOST: u64 = 10_000;
/// The seconds an AI waits before it fills in; 0 seats it at once.
const WAIT: (u64, u64) = (0, 600);
/// The minutes of a runner's session a new match needs.
const DRAIN: (u64, u64) = (30, 600);
/// The most slots a host keeps for people.
const RESERVE_MOST: u64 = 64;

/// The kinds an administrator creates; a kind this build does not know is
/// never offered.
const KINDS: [AiKind; 3] = [AiKind::House, AiKind::Model, AiKind::Net];

/// A runner token just made, shown once. Neither `Clone` nor `Debug`:
/// the step shares it, and the `Token` wipes its bytes when it goes.
struct Made {
    token: Token,
    name: String,
}

/// The page's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
struct Page {
    cx: Cx,
    players: RwSignal<Vec<(AdminAiPlayer, AiSetup)>>,
    /// The minds the runners named, for a new AI.
    minds: RwSignal<Vec<String>>,
    settings: RwSignal<Option<(AiSettings, Option<i64>)>>,
    tokens: RwSignal<Vec<AiRunnerTokenInfo>>,
    listing: RwSignal<Listing>,
    /// The newest read: an older one's answer is not drawn.
    generation: StoredValue<u32>,
    new: RwSignal<Draft>,
    /// The forms' and the drafts' changes.
    acts: Acts,
    drafting: Drafting,
    leagues: Leagues,
    set: RwSignal<SettingsFields>,
    token: RwSignal<TokenFields>,
    /// The runner token just made, shown once.
    shown: RwSignal<Option<Arc<Made>>>,
    flow: Flow,
}

impl Page {
    /// Reads the AI players, the settings and the runner tokens; `refill`
    /// puts the settings read into their form. After a change it says what
    /// a lost answer came to: of a new token, that it can only be made anew.
    fn read(self, refill: bool, ended: Option<(Option<Place>, Came)>) {
        let Some(generation) = self.generation.try_get_value() else {
            return;
        };
        let generation = generation.wrapping_add(1);
        self.generation.set_value(generation);
        let lang = self.cx.lang;
        leptos::task::spawn_local(async move {
            let read = read_all().await;
            if self.generation.try_get_value() != Some(generation) {
                return;
            }
            let ok = match read {
                Ok(Read {
                    roster,
                    settings,
                    changed_at,
                    tokens,
                    board,
                }) => {
                    self.leagues.read(board, refill);
                    self.players.set(roster.known);
                    self.minds.set(roster.minds);
                    if refill || self.settings.get_untracked().is_none() {
                        self.set.set(SettingsFields::of(&settings));
                    }
                    self.settings.set(Some((settings, changed_at)));
                    self.tokens.set(tokens);
                    self.listing.set(Listing::Ready);
                    true
                }
                Err(unread) => {
                    let missing = problem_text(lang, Problem::Failed);
                    match self.cx.unread_text(unread, missing) {
                        Some(text) => self.listing.set(Listing::Failed(text)),
                        None => return,
                    }
                    false
                }
            };
            if let Some((at, came)) = ended {
                if came == Came::Lost {
                    self.flow.note.set(Some(if at == Some(Place::Token) {
                        Note::Failed(words::ai_token_lost(lang))
                    } else {
                        common::lost(lang, ok)
                    }));
                }
                // a conflict is said at its own form, where the keyboard is
                if self.flow.note.with_untracked(Option::is_some) {
                    common::focus_note(self.flow.note);
                }
            }
        });
    }

    /// The settings' submit.
    fn save_settings(self) {
        let lang = self.cx.lang;
        match self.set.get_untracked().settings() {
            Ok(settings) => self.acts.start(Act {
                at: Place::Settings,
                requests: vec![Step::ForAll(settings)],
                question: None,
                action: words::ai_settings_save(lang),
                done: words::ai_settings_saved(lang),
                conflict: problem_text(lang, Problem::Failed),
                from: "#ai-submit-settings".to_owned(),
            }),
            Err(id) => self.acts.refuse(
                Place::Settings,
                words::ai_settings_invalid(lang),
                format!("#{id}"),
            ),
        }
    }

    /// A change of a form or a draft ended: made, its form is empty again,
    /// and the page is read in any case.
    fn ended(self, at: Place, came: Came, answer: Option<AdminAnswer>) {
        let done = came == Came::Done;
        match at {
            Place::Draft(number) if done => self.drafting.made(number),
            Place::Create if done => self.new.set(Draft::fresh()),
            Place::Models if done => self.leagues.done(),
            Place::Token if done => {
                let name = self.token.get_untracked().name.trim().to_owned();
                self.token.set(TokenFields::default());
                if let Some(AdminAnswer::AiRunnerTokenCreated { token, .. }) = answer {
                    // the token itself says that it is made
                    self.acts.note.set(None);
                    self.shown.set(Some(Arc::new(Made { token, name })));
                    focus::after_render("#ai-token-shown");
                    self.read(false, None);
                    return;
                }
            }
            _ => {}
        }
        let refill = matches!(at, Place::Settings | Place::Leagues | Place::Providers);
        self.read(done && refill, Some((Some(at), came)));
    }

    /// A page put away takes no token and no password with it.
    #[cfg(target_arch = "wasm32")]
    fn forget(self) {
        let _ = self.shown.try_set(None);
        self.acts.forget();
    }

    /// "Stop every AI": its confirmation.
    fn stop_all(self) {
        let lang = self.cx.lang;
        self.flow.ask(Asked {
            change: Change::StopAllAi,
            title: words::ai_stop_title(lang).to_owned(),
            text: words::ai_stop_text(lang).to_owned(),
            action: words::ai_stop_all(lang),
            danger: true,
            from: "#ai-stop-all".to_owned(),
        });
    }
}

/// Every AI player with its setup.
type Known = Vec<(AdminAiPlayer, AiSetup)>;

/// What both pages show: the AI players, and what a new one or a new deck
/// is chosen from.
struct Roster {
    known: Known,
    minds: Vec<String>,
    templates: Vec<TemplateLine>,
}

/// What the page shows, read together.
struct Read {
    roster: Roster,
    settings: AiSettings,
    changed_at: Option<i64>,
    tokens: Vec<AiRunnerTokenInfo>,
    board: Board,
}

/// Asks Central how AI players play, a read.
async fn ask(request: AiAdmin) -> Result<AiAdminAnswer, common::Unread> {
    match common::read(AdminRequest::Ai { request }).await? {
        AdminAnswer::Ai { reply } => Ok(reply),
        _ => Err(common::Unread::Other(Problem::Failed)),
    }
}

/// Reads the AI players with their setups, the minds and the ready-made
/// decks.
async fn read_roster() -> Result<Roster, common::Unread> {
    let unexpected = common::Unread::Other(Problem::Failed);
    let AdminAnswer::AiPlayers { players } = common::read(AdminRequest::AiPlayers).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Setups { mut setups } = ask(AiAdmin::Setups).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Choices { minds, templates } = ask(AiAdmin::Choices).await? else {
        return Err(unexpected);
    };
    // one created or removed between the two reads waits for the next
    let known = players
        .into_iter()
        .filter_map(|player| {
            let at = setups
                .iter()
                .position(|setup| setup.account == player.account)?;
            Some((player, setups.swap_remove(at)))
        })
        .collect();
    Ok(Roster {
        known,
        minds: minds.into_iter().map(|mind| mind.profile).collect(),
        templates,
    })
}

/// Reads what the list's page shows.
async fn read_all() -> Result<Read, common::Unread> {
    let unexpected = common::Unread::Other(Problem::Failed);
    let roster = read_roster().await?;
    let AdminAnswer::AiSettings {
        settings,
        changed_at,
    } = common::read(AdminRequest::AiSettings).await?
    else {
        return Err(unexpected);
    };
    let AdminAnswer::AiRunnerTokens { tokens } = common::read(AdminRequest::AiRunnerTokens).await?
    else {
        return Err(unexpected);
    };
    let AiAdminAnswer::League { board } = ask(AiAdmin::League(LeagueAdmin::Board)).await? else {
        return Err(unexpected);
    };
    Ok(Read {
        roster,
        settings,
        changed_at,
        tokens,
        board: *board,
    })
}

/// One AI's own page.
fn one_path(lang: Lang, account: &[u8; 16]) -> String {
    format!(
        "/{}/{}/{}",
        lang.code(),
        crate::data::Section::AdminAi.slug(),
        crate::data::id_hex(account)
    )
}

/// A count as the language writes it.
fn count(lang: Lang, count: usize) -> String {
    words::number(lang, u64::try_from(count).unwrap_or(u64::MAX))
}

/// An Elo as the language writes it.
fn elo_text(lang: Lang, elo: i32) -> String {
    words::number(lang, u64::from(elo.unsigned_abs()))
}

/// One of a few, as buttons in a row under their name.
fn chips<T: Copy + PartialEq + Send + Sync + 'static>(
    name: &'static str,
    of: impl IntoIterator<Item = (T, &'static str)>,
    now: RwSignal<T>,
    choose: impl Fn(T) + Copy + Send + Sync + 'static,
) -> AnyView {
    let buttons = of
        .into_iter()
        .map(|(one, text)| {
            view! {
                <button type="button" class="chip-btn" aria-pressed=move || (now.get() == one).to_string()
                    on:click=move |_| choose(one)>{text}</button>
            }
        })
        .collect_view();
    view! { <fieldset class="admin-chips"><legend class="field-label">{name}</legend>{buttons}</fieldset> }
        .into_any()
}

/// The three formats, one of them chosen.
fn format_chips(
    lang: Lang,
    now: RwSignal<Format>,
    choose: impl Fn(Format) + Copy + Send + Sync + 'static,
) -> AnyView {
    let of = Format::ALL.map(|format| (format, format_name(format)));
    chips(words::ai_format(lang), of, now, choose)
}

/// Who made a version: the model, this administrator, another one by the
/// end of its id, or one Central no longer names.
fn author(lang: Lang, own: &[u8; 16], by: Option<[u8; 16]>, by_model: bool) -> AnyView {
    match by {
        _ if by_model => words::ai_by_model(lang).into_any(),
        Some(by) if by == *own => words::ai_by_you(lang).into_any(),
        Some(by) => {
            let end = common::id_end(&by);
            view! { <a href=common::user_path(lang, &by)><code translate="no">{end}</code></a> }
                .into_any()
        }
        None => words::ai_by_admin(lang).into_any(),
    }
}

/// An AI player as the page names it: its handle, else the end of its id.
fn name_of(player: &AdminAiPlayer) -> String {
    common::handle(player.display_name.as_deref(), player.tag)
        .unwrap_or_else(|| common::id_end(&player.account))
}

/// A format's name, as the game prints it.
fn format_name(format: Format) -> &'static str {
    match format {
        Format::Standard => "Standard",
        Format::Highlander => "Highlander",
        Format::Commander => "Commander",
    }
}

/// The new AI player's card.
fn create_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let minds = p.minds;
    let form = Create {
        lang,
        acts: p.acts,
        draft: p.new,
        minds: Signal::derive(move || minds.get()),
        copied: Signal::derive(|| None),
    };
    view! {
        <section class="card rt-making" aria-labelledby="ai-new-title">
            {parts::head(glyph::USER_PLUS, "ai-new-title", words::ai_new(lang))}
            {create::form(form)}
        </section>
    }
}

/// The limits that hold for every AI, as the form's number fields.
fn settings_numbers(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let field = move |what: Number,
                      get: fn(&SettingsFields) -> String,
                      put: fn(&mut SettingsFields, String)| {
        number::field(
            lang,
            what,
            move || p.set.with(get),
            move |value| p.set.update(|fields| put(fields, value)),
        )
    };
    let number = |id: &'static str,
                  label: &'static str,
                  hint: Option<&'static str>,
                  mark: &'static [glyph::Shape],
                  (min, max): (u64, u64)| Number {
        id: id.into(),
        label,
        hint,
        mark,
        min,
        max,
    };
    let seats = (0, u64::from(MAX_GLOBAL_SEATS));
    let carousel = (0, u64::from(MAX_CAROUSEL_GAMES));
    let wait_hint = Some(words::ai_fill_in_after_hint(lang));
    let drain_hint = Some(words::ai_drain_hint(lang));
    let seats_hint = Some(words::ai_global_seats_hint(lang));
    let wait = number(
        "ai-fill-in-after",
        words::ai_fill_in_after(lang),
        wait_hint,
        glyph::TIMER,
        WAIT,
    );
    let drain = number(
        "ai-drain",
        words::ai_drain(lang),
        drain_hint,
        glyph::HOURGLASS,
        DRAIN,
    );
    let global = number(
        "ai-global-seats",
        words::ai_global_seats(lang),
        seats_hint,
        glyph::BOT,
        seats,
    );
    let reserve = number(
        "ai-host-reserve",
        words::ai_host_reserve(lang),
        None,
        glyph::USERS,
        (0, RESERVE_MOST),
    );
    let games = number(
        "ai-carousel-games",
        words::ai_carousel_games(lang),
        None,
        glyph::LAYERS,
        carousel,
    );
    let daily = number(
        "ai-carousel-daily",
        words::ai_carousel_daily(lang),
        None,
        glyph::CALENDAR,
        (0, DAILY_MOST),
    );
    view! {
        <div class="ai-numbers">
            {field(wait, |f| f.fill_in_after.clone(), |f, v| f.fill_in_after = v)}
            {field(drain, |f| f.drain_minutes.clone(), |f, v| f.drain_minutes = v)}
            {field(global, |f| f.global_seats.clone(), |f, v| f.global_seats = v)}
            {field(reserve, |f| f.host_reserve.clone(), |f, v| f.host_reserve = v)}
            {field(games, |f| f.carousel_games.clone(), |f, v| f.carousel_games = v)}
            {field(daily, |f| f.carousel_daily.clone(), |f, v| f.carousel_daily = v)}
        </div>
    }
    .into_any()
}

/// The settings for every AI, and the way to stop them all.
fn settings_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let state = move || {
        p.settings.get().map(|(settings, changed_at)| {
            let stopped = (settings.global_seats == 0)
                .then(|| view! { <p class="notice">{words::ai_stopped(lang)}</p> });
            let changed = changed_at.map_or_else(
                || words::ai_settings_never(lang).to_owned(),
                |at| words::ai_settings_changed(lang, &when(lang, at)),
            );
            view! {
                {stopped}
                <p class="meta">{changed}</p>
            }
        })
    };
    view! {
        <section class="card" aria-labelledby="ai-settings-title">
            {parts::head(glyph::SLIDERS, "ai-settings-title", words::ai_settings(lang))}
            <p>{words::ai_settings_lead(lang)}</p>
            {state}
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                p.save_settings();
            }>
                {settings_numbers(&p)}
                {p.acts.wrong(Place::Settings)}
                <p class="actions" hidden=move || !p.acts.idle(Place::Settings)>
                    <button type="submit" class="button" id="ai-submit-settings">{words::ai_settings_save(lang)}</button>
                    <button type="button" class="button danger" id="ai-stop-all" on:click=move |_| p.stop_all()>{words::ai_stop_all(lang)}</button>
                </p>
            </form>
            {p.acts.panel(Place::Settings)}
            {p.flow.panel(|change| *change == Change::StopAllAi)}
        </section>
    }
}

fn players_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        let players = p.players.get();
        if players.is_empty() {
            return parts::empty(glyph::BOT, words::ai_none(lang));
        }
        let count = count(lang, players.len());
        let cards = players
            .iter()
            .map(|(player, setup)| roster::card(lang, player, setup))
            .collect_view();
        view! {
            <p class="meta" role="status">{words::admin_count(lang, &count)}</p>
            <ul class="admin-gws ai-roster" id="ai-players">{cards}</ul>
        }
        .into_any()
    }
}

/// What the page counts, at its top: the AI players and how many are on,
/// their matches now and their games today, and the seats every AI shares
/// (none of them: every AI is stopped, which asks for a look).
fn figures_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        let (all, on, live, today) = p.players.with(|players| {
            let sum = |of: fn(&AdminAiPlayer) -> u32| {
                players
                    .iter()
                    .map(|(player, _)| u64::from(of(player)))
                    .sum::<u64>()
            };
            (
                u64::try_from(players.len()).unwrap_or(u64::MAX),
                u64::try_from(players.iter().filter(|(player, _)| player.enabled).count())
                    .unwrap_or(u64::MAX),
                sum(|player| player.live_matches),
                sum(|player| player.games_today),
            )
        });
        let seats = p.settings.with(|settings| {
            settings
                .as_ref()
                .map(|(settings, _)| u64::from(settings.global_seats))
        });
        let plain = |mark, label, value: u64, sub: String, share| {
            parts::figure(Figure {
                mark,
                label,
                value: words::number(lang, value),
                sub,
                tone: Tone::Calm,
                share,
                go: None,
            })
        };
        let seats = seats.map(|seats| {
            let stopped = seats == 0;
            parts::figure(Figure {
                mark: glyph::GAUGE,
                label: words::ai_global_seats(lang),
                value: words::number(lang, seats),
                sub: if stopped {
                    words::ai_stopped(lang).to_owned()
                } else {
                    String::new()
                },
                tone: if stopped { Tone::Warn } else { Tone::Calm },
                share: None,
                go: None,
            })
        });
        parts::figures(
            words::admin_ai_title(lang),
            (
                plain(
                    glyph::BOT,
                    words::admin_ai_title(lang),
                    all,
                    words::ai_figure_on(lang, &words::number(lang, on)),
                    Some((on, all)),
                ),
                plain(
                    glyph::ACTIVITY,
                    words::ai_live(lang),
                    live,
                    String::new(),
                    None,
                ),
                plain(
                    glyph::CHART,
                    words::ai_today(lang),
                    today,
                    String::new(),
                    None,
                ),
                seats,
            ),
        )
    }
}

/// While the page is read, or where it could not be: the words and the way
/// to try again. What it shows stands drawn once, hidden until it is read,
/// so that a read after a change keeps the forms and the keyboard where
/// they are.
fn results(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let state = move || match p.listing.get() {
        Listing::Loading => {
            view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }.into_any()
        }
        Listing::Failed(text) => view! {
            <p class="error" role="alert">{text}</p>
            <p class="actions">
                <button type="button" class="button" on:click=move |_| {
                    p.listing.set(Listing::Loading);
                    p.read(true, None);
                }>{words::error_again(lang)}</button>
            </p>
        }
        .into_any(),
        Listing::Ready => ().into_any(),
    };
    view! {
        {state}
        <div class="ai-stack" hidden=move || p.listing.get() != Listing::Ready>
            {figures_view(&p)}
            <section aria-labelledby="ai-players-title" class="ai-stack">
                {parts::head(glyph::BOT, "ai-players-title", words::ai_players(lang))}
                {players_view(&p)}
            </section>
            {drafts::section(&p.drafting)}
            {leagues::section(p.leagues)}
            {create_view(&p)}
            {settings_view(&p)}
            {tokens::section(&p)}
        </div>
    }
}

/// The page: what AI players are, the players, a new one, the settings for
/// every AI and the runner tokens.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let note = RwSignal::new(None::<Note>);
    let ended = StoredValue::new(None::<Page>);
    let finished = Callback::new(move |(change, came): (Change, Came)| {
        if let Some(Some(p)) = ended.try_get_value() {
            p.read(change == Change::StopAllAi, Some((None, came)));
        }
    });
    let changed = Callback::new(
        move |(at, came, answer): (Place, Came, Option<AdminAnswer>)| {
            if let Some(Some(p)) = ended.try_get_value() {
                p.ended(at, came, answer);
            }
        },
    );
    let players = RwSignal::new(Vec::new());
    let acts = Acts::new(cx, note, changed);
    let p = Page {
        cx,
        players,
        minds: RwSignal::new(Vec::new()),
        settings: RwSignal::new(None),
        tokens: RwSignal::new(Vec::new()),
        listing: RwSignal::new(Listing::Loading),
        generation: StoredValue::new(0),
        new: RwSignal::new(Draft::fresh()),
        acts,
        drafting: Drafting::new(cx, None, acts, players.into()),
        leagues: Leagues::new(lang, acts),
        set: RwSignal::new(SettingsFields::default()),
        token: RwSignal::new(TokenFields::default()),
        shown: RwSignal::new(None),
        flow: Flow::new(cx, note, finished),
    };
    ended.set_value(Some(p));
    // Effects run in the browser only.
    Effect::new(move |_| {
        p.read(true, None);
        p.drafting.look();
    });
    #[cfg(target_arch = "wasm32")]
    {
        let away = window_event_listener_untyped("pagehide", move |_| p.forget());
        on_cleanup(move || away.remove());
    }
    view! {
        <div class="admin-top">
            <p class="admin-lead">{words::ai_lead(lang)}</p>
            // what stands stays until the new answer is there, and what is typed stays typed
            <button type="button" class="button quiet button-sm" id="ai-refresh" on:click=move |_| p.read(false, None)>
                {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
            </button>
        </div>
        {p.flow.notes()}
        <div class="admin-results ai-stack" aria-busy=move || (p.listing.get() == Listing::Loading).then_some("true")>
            {results(&p)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every word the page says of an AI player's state is its own.
    #[test]
    fn the_states_have_their_own_words() {
        for lang in Lang::ALL {
            assert_ne!(words::ai_on(lang), words::ai_off(lang));
            assert_ne!(words::ai_switch_on(lang), words::ai_switch_off(lang));
            assert_ne!(words::ai_daily_none(lang), "");
            assert_ne!(words::ai_offers_none(lang), "");
        }
        assert_eq!(format_name(Format::Commander), "Commander");
    }
}
