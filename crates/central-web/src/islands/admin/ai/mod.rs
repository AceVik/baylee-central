//! `/{lang}/account/admin/ai`: the AI players (`docs/ai-players.md` §1,
//! §5, §11). The list shows each at a glance (`roster`) and leads to its own
//! page (`one`), where its decks, its ratings, its prompt and its limits are
//! changed. Here an administrator creates one (`create`), sets what holds
//! for every AI (`AiSettings`, `SetAiSettings`), stops them all at once
//! (`StopAllAi`) and makes the runners' tokens (`tokens`).
//!
//! A button's change goes through its confirmation (`common::Flow`, on one
//! AI's page and for a new AI `act`); a form's is checked by Central's own
//! rules before anything is sent, and asks for the password once more where
//! Central needs a sign-in less than 30 minutes old
//! (`AdminRequest::fresh`). Switching off, stopping every AI and revoking a
//! runner token need none.

use std::sync::Arc;

use central_api::Token;
use central_api::admin::ai::{AiAdmin, AiAdminAnswer, AiSetup};
use central_api::admin::{AdminAiPlayer, AdminAnswer, AdminRequest, AiSettings};
use central_api::ai_runner::AiRunnerTokenInfo;
use central_api::ranked::Format;
use central_api::ranked::ai::{AiKind, MAX_CAROUSEL_GAMES, MAX_GLOBAL_SEATS};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::Listing;
use super::common::{self, Asked, Came, Change, Cx, Flow, Note};
use super::parts::{self, Figure, Tone};
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::central::{Failure, call};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::islands::number::{self, Number};
use crate::words::{self, Lang};

mod act;
mod create;
mod decks;
mod drafts;
mod fields;
mod one;
mod rating;
mod roster;
mod rules;
mod standing;
mod tokens;

use act::{Acts, Place};
use create::{Create, Draft};
use drafts::Drafting;
use fields::SettingsFields;
pub use one::page as player_page;
use tokens::TokenFields;

/// The most games a day a form takes: an AI player's, and the matches
/// between two AIs (`central-api`'s rule, which the forms' checks repeat).
const DAILY_MOST: u64 = 10_000;
/// The seconds an AI waits before it fills in, and the minutes of a
/// runner's session a new match needs: the same range.
const WAIT: (u64, u64) = (30, 600);
/// The most slots a host keeps for people.
const RESERVE_MOST: u64 = 64;

/// The kinds an administrator creates; a kind this build does not know is
/// never offered.
const KINDS: [AiKind; 3] = [AiKind::House, AiKind::Model, AiKind::Net];

/// Which of the page's forms a step belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    /// The settings for every AI.
    Settings,
    /// The new runner token's.
    Token,
}

impl Which {
    /// Its part of element ids.
    fn key(self) -> String {
        match self {
            Which::Settings => "settings".to_owned(),
            Which::Token => "token".to_owned(),
        }
    }
}

/// Where a form stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    /// The password once more, for this form.
    Password(Which),
    /// Asking Central.
    Working(Which),
}

/// A runner token just made, shown once. Neither `Clone` nor `Debug`:
/// the step shares it, and the `Token` wipes its bytes when it goes.
struct Made {
    token: Token,
    name: String,
}

/// What a failed form means before it is explained: `None` for Central's
/// refusal, explained by what stands afterwards. An answer that did not
/// arrive is no refusal: the change may have been made.
fn at_form(failure: Failure) -> Option<Came> {
    match failure {
        Failure::Rejected => None,
        Failure::Busy => Some(Came::Other(Problem::Busy)),
        Failure::Conflict | Failure::Forbidden => Some(Came::Other(Problem::Failed)),
        Failure::Unavailable | Failure::Malformed | Failure::Network => Some(Came::Lost),
    }
}

/// The words for what a form came to; `None` where the page asks for the
/// password, says nobody is signed in, or says it was made.
fn form_text(lang: Lang, which: Which, came: Came) -> Option<&'static str> {
    match (which, came) {
        (Which::Token, Came::Other(Problem::Busy)) => Some(words::ai_token_full(lang)),
        (Which::Token, Came::Lost) => Some(words::ai_token_lost(lang)),
        (_, Came::Lost) => Some(words::admin_change_lost(lang)),
        (_, came) => common::came_text(lang, came),
    }
}

/// Sends a form's `request`, once, after `AccountSummary` said it may be;
/// `proven` where the password was proven just now.
async fn send(request: AdminRequest, own: [u8; 16], proven: bool) -> Result<Response, Came> {
    common::may_send(own, proven).await?;
    match call(&Request::Admin { request }).await {
        Ok(response) => Ok(response),
        Err(failure) => match at_form(failure) {
            Some(came) => Err(came),
            None => Err(common::refused(own, proven).await),
        },
    }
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
    stage: RwSignal<Stage>,
    password: RwSignal<String>,
    /// What a form says of its last attempt, and which.
    wrong: RwSignal<Option<(Which, &'static str)>>,
    /// A form is on its way: nothing else is sent.
    busy: StoredValue<bool>,
    new: RwSignal<Draft>,
    /// The new AI's change and the drafts', apart from the other forms'.
    acts: Acts,
    drafting: Drafting,
    set: RwSignal<SettingsFields>,
    token: RwSignal<TokenFields>,
    /// The runner token just made, shown once.
    shown: RwSignal<Option<Arc<Made>>>,
    flow: Flow,
}

impl Page {
    /// Reads the AI players, the settings and the runner tokens; `refill`
    /// puts the settings read into their form. After a change it says what
    /// a lost answer came to.
    fn read(self, refill: bool, ended: Option<Came>) {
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
                    players,
                    minds,
                    settings,
                    changed_at,
                    tokens,
                }) => {
                    self.players.set(players);
                    self.minds.set(minds);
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
            if let Some(came) = ended {
                if came == Came::Lost {
                    self.flow.note.set(Some(common::lost(lang, ok)));
                }
                common::focus_note(self.flow.note);
            }
        });
    }

    /// The request a form asks for, checked before it is sent; else the
    /// words that say why not, said at the form, with the keyboard on the
    /// field.
    fn request(self, which: Which) -> Result<AdminRequest, (&'static str, String)> {
        let lang = self.cx.lang;
        match which {
            Which::Settings => {
                let settings = self
                    .set
                    .get_untracked()
                    .settings()
                    .map_err(|id| (words::ai_settings_invalid(lang), format!("#{id}")))?;
                Ok(AdminRequest::SetAiSettings { settings })
            }
            Which::Token => tokens::request(&self),
        }
    }

    /// A form's submit, and its password's: asks once, after the password
    /// where `password` is one.
    fn submit(self, which: Which, password: Option<String>) {
        if self.busy.get_value() {
            return;
        }
        self.flow.note.set(None);
        let request = match self.request(which) {
            Ok(request) => request,
            Err((text, at)) => {
                self.stage.set(Stage::Idle);
                self.wrong.set(Some((which, text)));
                focus::after_render(at);
                return;
            }
        };
        self.busy.set_value(true);
        self.wrong.set(None);
        self.stage.set(Stage::Working(which));
        focus::after_render(format!("#ai-working-{}", which.key()));
        let own = self.cx.own;
        let worker = self.cx.worker.get_value();
        leptos::task::spawn_local(async move {
            let sent = match password {
                Some(password) => match common::prove(own, &worker, password).await {
                    Ok(()) => send(request, own, true).await,
                    Err(came) => Err(came),
                },
                None => send(request, own, false).await,
            };
            self.ended(which, sent);
        });
    }

    /// What a form came to.
    fn ended(self, which: Which, sent: Result<Response, Came>) {
        // a page that went meanwhile shows nothing more
        if self.busy.try_get_value().is_none() {
            return;
        }
        self.busy.set_value(false);
        let lang = self.cx.lang;
        let sent = sent.and_then(|response| match (which, response) {
            (Which::Settings, Response::Done) => Ok(None),
            (
                Which::Token,
                Response::Admin {
                    answer: AdminAnswer::AiRunnerTokenCreated { token, .. },
                },
            ) => Ok(Some(token)),
            // an answer of another kind says nothing of what happened
            _ => Err(Came::Lost),
        });
        match sent {
            Ok(token) => {
                self.stage.set(Stage::Idle);
                let done = match which {
                    Which::Settings => words::ai_settings_saved(lang),
                    Which::Token => {
                        let name = self.token.get_untracked().name.trim().to_owned();
                        self.token.set(TokenFields::default());
                        if let Some(token) = token {
                            self.shown.set(Some(Arc::new(Made { token, name })));
                        }
                        focus::after_render("#ai-token-shown");
                        self.read(false, None);
                        return;
                    }
                };
                self.flow.note.set(Some(Note::Done(done)));
                self.read(which == Which::Settings, Some(Came::Done));
            }
            Err(Came::Password) => {
                self.stage.set(Stage::Password(which));
                focus::after_render("#admin-password");
            }
            Err(Came::WrongPassword) => {
                self.wrong
                    .set(form_text(lang, which, Came::WrongPassword).map(|text| (which, text)));
                self.stage.set(Stage::Password(which));
                focus::after_render("#admin-password");
            }
            Err(Came::SignedOut) => self.cx.leave(),
            Err(came) => {
                self.stage.set(Stage::Idle);
                self.wrong
                    .set(form_text(lang, which, came).map(|text| (which, text)));
                focus::after_render(format!("#ai-wrong-{}", which.key()));
                if came == Came::Lost {
                    self.read(false, None);
                }
            }
        }
    }

    /// Steps back from a form's password: nothing is sent.
    fn back(self, which: Which) {
        if self.busy.get_value() {
            return;
        }
        self.password.set(String::new());
        self.wrong.set(None);
        self.stage.set(Stage::Idle);
        focus::after_render(format!("#ai-submit-{}", which.key()));
    }

    /// A page put away takes no token and no password with it.
    #[cfg(target_arch = "wasm32")]
    fn forget(self) {
        let _ = self.shown.try_set(None);
        let _ = self.password.try_set(String::new());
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

/// What the page shows, read together.
struct Read {
    players: Vec<(AdminAiPlayer, AiSetup)>,
    minds: Vec<String>,
    settings: AiSettings,
    changed_at: Option<i64>,
    tokens: Vec<AiRunnerTokenInfo>,
}

/// Asks Central how AI players play, a read.
async fn ask(request: AiAdmin) -> Result<AiAdminAnswer, common::Unread> {
    match common::read(AdminRequest::Ai { request }).await? {
        AdminAnswer::Ai { reply } => Ok(reply),
        _ => Err(common::Unread::Other(Problem::Failed)),
    }
}

/// Reads what the page shows: the AI players with their setups, the minds,
/// the settings and the tokens.
async fn read_all() -> Result<Read, common::Unread> {
    let unexpected = common::Unread::Other(Problem::Failed);
    let AdminAnswer::AiPlayers { players } = common::read(AdminRequest::AiPlayers).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Setups { mut setups } = ask(AiAdmin::Setups).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Choices { minds, .. } = ask(AiAdmin::Choices).await? else {
        return Err(unexpected);
    };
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
    // one created or removed between the two reads waits for the next
    let players = players
        .into_iter()
        .filter_map(|player| {
            let at = setups
                .iter()
                .position(|setup| setup.account == player.account)?;
            Some((player, setups.swap_remove(at)))
        })
        .collect();
    Ok(Read {
        players,
        minds: minds.into_iter().map(|mind| mind.profile).collect(),
        settings,
        changed_at,
        tokens,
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

/// Who made a version: the model, this administrator, another one by the
/// end of its id, or the operator.
fn author(lang: Lang, own: &[u8; 16], by: Option<[u8; 16]>, by_model: bool) -> AnyView {
    match by {
        _ if by_model => words::ai_by_model(lang).into_any(),
        Some(by) if by == *own => words::ai_by_you(lang).into_any(),
        Some(by) => {
            let end = common::id_end(&by);
            view! { <a href=common::user_path(lang, &by)><code translate="no">{end}</code></a> }
                .into_any()
        }
        None => words::admin_audit_operator(lang).into_any(),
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

/// The password once more, in a form's card, and the work.
fn password_step(p: &Page, which: Which, action: &'static str) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        match p.stage.get() {
        Stage::Password(at) if at == which => {
            let spec = Labelled {
                id: "admin-password",
                label: words::privacy_delete_password(lang),
                hint: Some(words::admin_change_password(lang)),
                mark: glyph::LOCK,
                auto: "current-password",
                max: "1024",
            };
            let submit = move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                let password = p.password.get_untracked();
                if password.is_empty() {
                    p.wrong
                        .set(Some((which, words::admin_password_missing(lang))));
                    focus::after_render("#admin-password");
                    return;
                }
                p.password.set(String::new());
                p.submit(which, Some(password));
            };
            view! {
                <form class="form admin-confirm" method="post" novalidate=true on:submit=submit>
                    // for a password manager: whose password this is
                    <input type="text" autocomplete="username" readonly=true hidden=true value=p.cx.username.get_value() />
                    {field::labelled(lang, spec, move || p.password.get(), move |value| p.password.set(value))}
                    <p class="actions">
                        <button type="submit" class="button primary">{action}</button>
                        <button type="button" class="button quiet" on:click=move |_| p.back(which)>{words::admin_back(lang)}</button>
                    </p>
                </form>
            }
            .into_any()
        }
        Stage::Working(at) if at == which => view! {
            <p class="working" role="status" tabindex="-1" id=format!("ai-working-{}", which.key())>{words::admin_working(lang)}</p>
        }
        .into_any(),
        _ => ().into_any(),
    }
    }
}

/// What a form says of its last attempt.
fn wrong_line(p: &Page, which: Which) -> impl IntoView + use<> {
    let p = *p;
    view! {
        <p class="error" role="alert" id=format!("ai-wrong-{}", which.key()) tabindex="-1">
            {move || p.wrong.get().and_then(|(at, text)| (at == which).then_some(text))}
        </p>
    }
}

/// Whether a form's own submit button stands: not while its password is
/// asked for or it is on its way.
fn idle(p: &Page, which: Which) -> impl Fn() -> bool + Send + Sync + 'static {
    let p = *p;
    move || !matches!(p.stage.get(), Stage::Password(at) | Stage::Working(at) if at == which)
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
    let drain_hint = Some(words::ai_drain_hint(lang));
    let seats_hint = Some(words::ai_global_seats_hint(lang));
    let wait = number(
        "ai-fill-in-after",
        words::ai_fill_in_after(lang),
        None,
        glyph::TIMER,
        WAIT,
    );
    let drain = number(
        "ai-drain",
        words::ai_drain(lang),
        drain_hint,
        glyph::HOURGLASS,
        WAIT,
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
    let which = Which::Settings;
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
                p.submit(which, None);
            }>
                {settings_numbers(&p)}
                {wrong_line(&p, which)}
                <p class="actions" hidden=move || !idle(&p, which)()>
                    <button type="submit" class="button" id="ai-submit-settings">{words::ai_settings_save(lang)}</button>
                    <button type="button" class="button danger" id="ai-stop-all" on:click=move |_| p.stop_all()>{words::ai_stop_all(lang)}</button>
                </p>
            </form>
            {password_step(&p, which, words::ai_settings_save(lang))}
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
            p.read(change == Change::StopAllAi, Some(came));
        }
    });
    let created = Callback::new(move |(at, came, _): (Place, Came, Option<AdminAnswer>)| {
        if let Some(Some(p)) = ended.try_get_value() {
            match at {
                Place::Draft(number) if came == Came::Done => {
                    p.drafting.made(number);
                }
                Place::Create if came == Came::Done => p.new.set(Draft::fresh()),
                _ => {}
            }
            p.read(false, Some(came));
        }
    });
    let players = RwSignal::new(Vec::new());
    let acts = Acts::new(cx, note, created);
    let p = Page {
        cx,
        players,
        minds: RwSignal::new(Vec::new()),
        settings: RwSignal::new(None),
        tokens: RwSignal::new(Vec::new()),
        listing: RwSignal::new(Listing::Loading),
        generation: StoredValue::new(0),
        stage: RwSignal::new(Stage::Idle),
        password: RwSignal::new(String::new()),
        wrong: RwSignal::new(None),
        busy: StoredValue::new(false),
        new: RwSignal::new(Draft::fresh()),
        acts,
        drafting: Drafting::new(cx, None, acts, players.into()),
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
    use super::fields::Fields;
    use super::*;

    /// A full table and a lost answer each have their words;
    /// Central's refusal is explained, never said as it came.
    #[test]
    fn what_a_failed_form_means() {
        for failure in [Failure::Unavailable, Failure::Malformed, Failure::Network] {
            assert_eq!(at_form(failure), Some(Came::Lost));
        }
        assert_eq!(at_form(Failure::Rejected), None);
        assert_eq!(
            at_form(Failure::Conflict),
            Some(Came::Other(Problem::Failed))
        );
        for lang in Lang::ALL {
            let full = form_text(lang, Which::Token, Came::Other(Problem::Busy));
            let lost = form_text(lang, Which::Token, Came::Lost);
            let changed = form_text(lang, Which::Settings, Came::Lost);
            let texts = [full, lost, changed];
            for (at, text) in texts.iter().enumerate() {
                assert!(text.is_some_and(|text| !text.is_empty()), "{lang:?}");
                assert!(!texts[..at].contains(text), "{lang:?}: {text:?}");
            }
            for came in [Came::Password, Came::SignedOut, Came::Done] {
                assert_eq!(form_text(lang, Which::Settings, came), None);
            }
        }
    }

    /// The forms' requests, as Central reads them.
    #[test]
    fn the_requests_serialize_as_central_reads_them() {
        let text = |request: AdminRequest| {
            serde_json::to_string(&Request::Admin { request }).expect("json")
        };
        let settings = Fields {
            name: "Inselfreund".into(),
            profile: "house:expert".into(),
            label: "Haus-KI".into(),
            ..Fields::fresh()
        }
        .settings(Lang::En)
        .expect("valid");
        let change = || AdminRequest::SetAiPlayer {
            account: [2; 16],
            settings: settings.clone(),
        };
        let fresh_needed = [
            AdminRequest::SetAiSettings {
                settings: SettingsFields::of(&AiSettings {
                    fill_in: true,
                    fill_in_after: 60,
                    drain_minutes: 120,
                    global_seats: 8,
                    host_reserve: 2,
                    carousel_games: 0,
                    carousel_daily: 0,
                })
                .settings()
                .expect("valid"),
            },
            change(),
        ];
        assert!(text(change()).starts_with(
            r#"{"operation":"admin","request":{"action":"set_ai_player","account":[2,"#
        ));
        assert!(fresh_needed.iter().all(AdminRequest::fresh));
    }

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
