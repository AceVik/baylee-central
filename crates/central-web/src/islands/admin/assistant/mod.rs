//! `/{lang}/account/admin/assistant`: the assistant's settings
//! (`docs/assistant.md` §8). Central's assistant writes search filters,
//! sets up tables and reads decks for players in the game client; here an
//! administrator chooses the provider (the kind of API, its address, the
//! model, the name players see), enters its key, and sets the tiers and the
//! limits (`AdminRequest::AssistantSettings`, `SetAssistantSettings`).
//!
//! The key is write-only: Central seals it for the address's host and never
//! answers it back, so the page says only for which host one is stored and
//! since when. The field is emptied once it is sent and when the page is put
//! away. A save is checked by Central's own rules before anything is sent,
//! and always asks for the password once more where the sign-in is older
//! than 30 minutes (`AdminRequest::fresh`).

use central_api::admin::{AdminAnswer, AdminRequest};
use central_api::assistant::settings::{ApiKind, Effort, KeyState, Settings};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::Listing;
use super::common::{self, Came, Cx, Flow, Note};
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::central::{Failure, call};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::words::{self, Lang};

mod fields;

use fields::{Fields, TIER_IDS, Wrong};

/// The most characters the address, the model and the key take, as the
/// fields write them (`MAX_BASE_URL_CHARS`, `MAX_MODEL_CHARS`, `MAX_KEY_CHARS`).
const URL_MAX: &str = "200";
const MODEL_MAX: &str = "100";
const KEY_MAX: &str = "255";

/// Where the form stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    /// The password once more.
    Password,
    /// Asking Central.
    Working,
}

/// What was read: the switch, what is known of the key, when it was saved.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stored {
    enabled: bool,
    key: KeyState,
    changed_at: Option<i64>,
}

/// The page's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
struct Page {
    cx: Cx,
    stored: RwSignal<Option<Stored>>,
    listing: RwSignal<Listing>,
    /// The newest read: an older one's answer is not drawn.
    generation: StoredValue<u32>,
    stage: RwSignal<Stage>,
    password: RwSignal<String>,
    /// What the form says of its last attempt.
    wrong: RwSignal<Option<&'static str>>,
    /// The save is on its way: nothing else is sent.
    busy: StoredValue<bool>,
    fields: RwSignal<Fields>,
    flow: Flow,
}

/// The words for a field that stops a save, and the field's id.
fn wrong_text(lang: Lang, wrong: Wrong) -> (&'static str, &'static str) {
    match wrong {
        Wrong::Url => (words::assistant_admin_wrong_url(lang), "assistant-base-url"),
        Wrong::Model => (words::assistant_admin_wrong_model(lang), "assistant-model"),
        Wrong::Name => (words::assistant_admin_wrong_name(lang), "assistant-name"),
        Wrong::Key => (words::assistant_admin_wrong_key(lang), "assistant-key"),
        Wrong::KeyNeeded => (words::assistant_admin_key_needed(lang), "assistant-key"),
        Wrong::KeyOtherHost => (words::assistant_admin_key_other_host(lang), "assistant-key"),
        Wrong::Tiers => (
            words::assistant_admin_wrong_tiers(lang),
            "assistant-low-offered",
        ),
        Wrong::Number(id) => (words::assistant_admin_wrong_number(lang), id),
    }
}

/// What a failed save means: an answer that did not arrive is no refusal,
/// since the save may have been made; Central's refusal is explained by
/// what stands afterwards.
async fn send(request: AdminRequest, own: [u8; 16], proven: bool) -> Result<Response, Came> {
    common::may_send(own, proven).await?;
    match call(&Request::Admin { request }).await {
        Ok(response) => Ok(response),
        Err(Failure::Rejected) => Err(common::refused(own, proven).await),
        Err(Failure::Busy) => Err(Came::Other(Problem::Busy)),
        Err(Failure::Conflict | Failure::Forbidden) => Err(Came::Other(Problem::Failed)),
        Err(Failure::Unavailable | Failure::Malformed | Failure::Network) => Err(Came::Lost),
    }
}

/// Reads the settings and what is known of the key.
async fn read_settings() -> Result<(Settings, Stored), common::Unread> {
    let AdminAnswer::AssistantSettings {
        settings,
        key,
        changed_at,
    } = common::read(AdminRequest::AssistantSettings).await?
    else {
        return Err(common::Unread::Other(Problem::Failed));
    };
    let stored = Stored {
        enabled: settings.enabled,
        key,
        changed_at,
    };
    Ok((settings, stored))
}

impl Page {
    /// Reads the settings; `refill` puts them into the form. After a save
    /// it says what a lost answer came to.
    fn read(self, refill: bool, ended: Option<Came>) {
        let Some(generation) = self.generation.try_get_value() else {
            return;
        };
        let generation = generation.wrapping_add(1);
        self.generation.set_value(generation);
        let lang = self.cx.lang;
        leptos::task::spawn_local(async move {
            let read = read_settings().await;
            if self.generation.try_get_value() != Some(generation) {
                return;
            }
            let ok = match read {
                Ok((settings, stored)) => {
                    if refill || self.stored.get_untracked().is_none() {
                        self.fields.set(Fields::of(&settings));
                    }
                    self.stored.set(Some(stored));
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

    /// The save's submit, and its password's: asks once, after the
    /// password where `password` is one.
    fn submit(self, password: Option<String>) {
        if self.busy.get_value() {
            return;
        }
        let lang = self.cx.lang;
        self.flow.note.set(None);
        let stored = self
            .stored
            .get_untracked()
            .map_or_else(KeyState::default, |stored| stored.key);
        let (settings, key) = match self.fields.with_untracked(|f| f.request(&stored)) {
            Ok(asked) => asked,
            Err(wrong) => {
                let (text, at) = wrong_text(lang, wrong);
                self.stage.set(Stage::Idle);
                self.wrong.set(Some(text));
                focus::after_render(format!("#{at}"));
                return;
            }
        };
        let request = AdminRequest::SetAssistantSettings { settings, key };
        self.busy.set_value(true);
        self.wrong.set(None);
        self.stage.set(Stage::Working);
        focus::after_render("#assistant-working");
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
            self.ended(sent);
        });
    }

    /// What the save came to.
    fn ended(self, sent: Result<Response, Came>) {
        // a page that went meanwhile shows nothing more
        if self.busy.try_get_value().is_none() {
            return;
        }
        self.busy.set_value(false);
        let lang = self.cx.lang;
        let sent = sent.and_then(|response| match response {
            Response::Done => Ok(()),
            // an answer of another kind says nothing of what happened
            _ => Err(Came::Lost),
        });
        match sent {
            Ok(()) => {
                self.stage.set(Stage::Idle);
                self.fields.update(|f| {
                    f.key.clear();
                    f.remove_key = false;
                });
                self.flow
                    .note
                    .set(Some(Note::Done(words::assistant_admin_saved(lang))));
                self.read(true, Some(Came::Done));
            }
            Err(Came::Password) => {
                self.stage.set(Stage::Password);
                focus::after_render("#admin-password");
            }
            Err(Came::WrongPassword) => {
                self.wrong.set(common::came_text(lang, Came::WrongPassword));
                self.stage.set(Stage::Password);
                focus::after_render("#admin-password");
            }
            Err(Came::SignedOut) => self.cx.leave(),
            Err(came) => {
                self.stage.set(Stage::Idle);
                self.wrong.set(match came {
                    Came::Lost => Some(words::admin_change_lost(lang)),
                    came => common::came_text(lang, came),
                });
                focus::after_render("#assistant-wrong");
                if came == Came::Lost {
                    // the key typed stays: whether it was taken is not known
                    self.read(false, None);
                }
            }
        }
    }

    /// Steps back from the password: nothing is sent.
    fn back(self) {
        if self.busy.get_value() {
            return;
        }
        self.password.set(String::new());
        self.wrong.set(None);
        self.stage.set(Stage::Idle);
        focus::after_render("#assistant-save");
    }

    /// A page put away takes no key and no password with it.
    #[cfg(target_arch = "wasm32")]
    fn forget(self) {
        let _ = self.password.try_set(String::new());
        let _ = self.fields.try_update(|f| f.key.clear());
    }
}

/// A text field of the form, bound to one of the fields.
fn text_field(
    p: &Page,
    what: Labelled,
    get: fn(&Fields) -> String,
    put: fn(&mut Fields, String),
) -> impl IntoView + use<> {
    let p = *p;
    field::labelled(
        p.cx.lang,
        what,
        move || p.fields.with(get),
        move |value| p.fields.update(|f| put(f, value)),
    )
}

/// A number's field of the form.
fn number_field<G, P>(
    p: &Page,
    (id, label, hint): (&'static str, &'static str, &'static str),
    (min, max): (&'static str, &'static str),
    get: G,
    put: P,
) -> impl IntoView + use<G, P>
where
    G: Fn(&Fields) -> String + Send + Sync + 'static,
    P: Fn(&mut Fields, String) + Send + Sync + 'static,
{
    let p = *p;
    let hint_id = format!("{id}-hint");
    view! {
        <div class="field">
            <label for=id>{label}</label>
            <input id=id type="number" inputmode="numeric" step="1" min=min max=max autocomplete="off"
                aria-describedby=hint_id.clone()
                on:input=move |ev| { let value = event_target_value(&ev); p.fields.update(|f| put(f, value)); }
                prop:value=move || p.fields.with(&get) />
            <p class="hint" id=hint_id>{hint}</p>
        </div>
    }
}

/// The switch and what stands now.
fn state_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        p.stored.get().map(|stored| {
            let (class, text) = if stored.enabled {
                ("admin-done", words::assistant_admin_on(lang))
            } else {
                ("notice", words::assistant_admin_off(lang))
            };
            let changed = stored.changed_at.map_or_else(
                || words::assistant_admin_never(lang).to_owned(),
                |at| words::assistant_admin_changed(lang, &when(lang, at)),
            );
            view! {
                <p class=class>{text}</p>
                <p class="meta">{changed}</p>
            }
        })
    }
}

/// The provider: the kind of API, its address, the model, the name players
/// see, and the key.
fn provider_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let kinds = ApiKind::ALL
        .into_iter()
        .map(|kind| {
            let name = kind
                .preset_name()
                .unwrap_or_else(|| words::assistant_admin_api_compatible(lang));
            view! {
                <option value=kind.word() prop:selected=move || p.fields.with(|f| f.api == kind)>{name}</option>
            }
        })
        .collect_view();
    let choose = move |ev: leptos::ev::Event| {
        if let Some(kind) = ApiKind::from_word(&event_target_value(&ev)) {
            p.fields.update(|f| f.choose(kind));
        }
    };
    let url = Labelled {
        id: "assistant-base-url",
        label: words::assistant_admin_base_url(lang),
        hint: Some(words::assistant_admin_base_url_hint(lang)),
        mark: glyph::GLOBE,
        auto: "off",
        max: URL_MAX,
    };
    let model = Labelled {
        id: "assistant-model",
        label: words::assistant_admin_model(lang),
        hint: Some(words::assistant_admin_model_hint(lang)),
        mark: glyph::CPU,
        auto: "off",
        max: MODEL_MAX,
    };
    let name = Labelled {
        id: "assistant-name",
        label: words::assistant_admin_name(lang),
        hint: Some(words::assistant_admin_name_hint(lang)),
        mark: glyph::BOT,
        auto: "off",
        max: "40",
    };
    view! {
        <fieldset class="ai-stack">
            <legend><h3>{words::assistant_admin_provider(lang)}</h3></legend>
            <div class="field">
                <label for="assistant-api">{words::assistant_admin_api(lang)}</label>
                <select id="assistant-api" aria-describedby="assistant-api-hint" on:change=choose>{kinds}</select>
                <p class="hint" id="assistant-api-hint">{words::assistant_admin_api_hint(lang)}</p>
            </div>
            {text_field(&p, url, |f| f.base_url.clone(), |f, v| f.base_url = v)}
            {text_field(&p, model, |f| f.model.clone(), |f, v| f.model = v)}
            {text_field(&p, name, |f| f.provider.clone(), |f, v| f.provider = v)}
            {key_view(&p)}
        </fieldset>
    }
}

/// The key: write-only, with what is known of the stored one, and the way
/// to remove it.
fn key_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let shown = RwSignal::new(false);
    let said = move || {
        let key = p
            .stored
            .with(|stored| stored.as_ref().map(|s| s.key.clone()));
        match key {
            Some(KeyState {
                host: Some(host),
                set_at,
                unreadable,
            }) => {
                if unreadable {
                    words::assistant_admin_key_unreadable(lang, &host)
                } else {
                    let at = set_at.map_or_default(|at| when(lang, at));
                    words::assistant_admin_key_set(lang, &host, &at)
                }
            }
            _ => words::assistant_admin_key_none(lang).to_owned(),
        }
    };
    let held = move || {
        p.stored
            .with(|s| s.as_ref().is_some_and(|s| s.key.host.is_some()))
    };
    view! {
        <div class="field">
            <label for="assistant-key">{words::assistant_admin_key(lang)}</label>
            <div class="inset">
                {field::mark(glyph::KEY)}
                // a password manager has nothing to fill in or keep here
                <input id="assistant-key" autocomplete="off" autocapitalize="none" spellcheck="false"
                    maxlength=KEY_MAX aria-describedby="assistant-key-hint" data-1p-ignore="true" data-lpignore="true"
                    type=move || if shown.get() { "text" } else { "password" }
                    on:input=move |ev| { let value = event_target_value(&ev); p.fields.update(|f| f.key = value); }
                    prop:value=move || p.fields.with(|f| f.key.clone()) />
                {field::eye(lang, shown, "assistant-key")}
            </div>
            <p class="hint" id="assistant-key-hint" aria-live="polite">{said}</p>
        </div>
        <div class="check" hidden=move || !held()>
            <input id="assistant-key-remove" type="checkbox"
                prop:checked=move || p.fields.with(|f| f.remove_key)
                on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.remove_key = on); } />
            <label for="assistant-key-remove">{words::assistant_admin_key_remove(lang)}</label>
        </div>
    }
}

/// The tiers a player chooses from: offered, effort, tokens, seconds.
fn tiers_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let names = [
        words::assistant_admin_tier_low(lang),
        words::assistant_admin_tier_medium(lang),
        words::assistant_admin_tier_high(lang),
    ];
    let tiers = names
        .into_iter()
        .zip(&TIER_IDS)
        .enumerate()
        .map(|(at, (name, ids))| {
            let (offered, effort) = (ids.offered, ids.effort);
            let efforts = std::iter::once((None, words::assistant_admin_effort_none(lang)))
                .chain(
                    Effort::ALL
                        .into_iter()
                        .zip([
                            words::assistant_admin_tier_low(lang),
                            words::assistant_admin_tier_medium(lang),
                            words::assistant_admin_tier_high(lang),
                        ])
                        .map(|(effort, name)| (Some(effort), name)),
                )
                .map(|(value, name)| {
                    view! {
                        <option value=value.map_or("", Effort::word)
                            prop:selected=move || p.fields.with(|f| f.tiers[at].effort == value)>{name}</option>
                    }
                })
                .collect_view();
            view! {
                <fieldset class="assistant-tier">
                    <legend>{name}</legend>
                    <div class="check">
                        <input id=offered type="checkbox"
                            prop:checked=move || p.fields.with(|f| f.tiers[at].offered)
                            on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.tiers[at].offered = on); } />
                        <label for=offered>{words::assistant_admin_offered(lang)}</label>
                    </div>
                    <div class="ai-numbers">
                        <div class="field">
                            <label for=effort>{words::assistant_admin_effort(lang)}</label>
                            <select id=effort on:change=move |ev| {
                                let value = event_target_value(&ev);
                                p.fields.update(|f| f.tiers[at].effort = Effort::from_word(&value));
                            }>{efforts}</select>
                        </div>
                        {number_field(&p, (ids.tokens, words::assistant_admin_tokens(lang), words::assistant_admin_tokens_hint(lang)), ("256", "32768"),
                            move |f| f.tiers[at].tokens.clone(), move |f, v| f.tiers[at].tokens = v)}
                        {number_field(&p, (ids.secs, words::assistant_admin_secs(lang), words::assistant_admin_secs_hint(lang)), ("5", "120"),
                            move |f| f.tiers[at].secs.clone(), move |f, v| f.tiers[at].secs = v)}
                    </div>
                </fieldset>
            }
        })
        .collect_view();
    view! {
        <fieldset class="ai-stack">
            <legend><h3>{words::assistant_admin_tiers(lang)}</h3></legend>
            <p class="hint">{words::assistant_admin_tiers_hint(lang)}</p>
            {tiers}
        </fieldset>
    }
}

/// The limits for one player and for everyone.
fn limits_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    view! {
        <fieldset class="ai-stack">
            <legend><h3>{words::assistant_admin_limits(lang)}</h3></legend>
            <div class="ai-numbers">
                {number_field(&p, ("assistant-daily-account", words::assistant_admin_daily_account(lang), words::assistant_admin_daily_account_hint(lang)), ("0", "500"),
                    |f| f.daily_per_account.clone(), |f, v| f.daily_per_account = v)}
                {number_field(&p, ("assistant-running", words::assistant_admin_running(lang), words::assistant_admin_running_hint(lang)), ("1", "32"),
                    |f| f.running.clone(), |f, v| f.running = v)}
                {number_field(&p, ("assistant-daily-all", words::assistant_admin_daily_all(lang), words::assistant_admin_daily_all_hint(lang)), ("0", "100000"),
                    |f| f.daily_all.clone(), |f, v| f.daily_all = v)}
            </div>
        </fieldset>
    }
}

/// The password once more, and the work.
fn password_step(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        match p.stage.get() {
        Stage::Password => {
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
                    p.wrong.set(Some(words::admin_password_missing(lang)));
                    focus::after_render("#admin-password");
                    return;
                }
                p.password.set(String::new());
                p.submit(Some(password));
            };
            view! {
                <form class="form admin-confirm" method="post" novalidate=true on:submit=submit>
                    // for a password manager: whose password this is
                    <input type="text" autocomplete="username" readonly=true hidden=true value=p.cx.username.get_value() />
                    {field::labelled(lang, spec, move || p.password.get(), move |value| p.password.set(value))}
                    <p class="actions">
                        <button type="submit" class="button primary">{words::assistant_admin_save(lang)}</button>
                        <button type="button" class="button quiet" on:click=move |_| p.back()>{words::admin_back(lang)}</button>
                    </p>
                </form>
            }
            .into_any()
        }
        Stage::Working => view! {
            <p class="working" role="status" tabindex="-1" id="assistant-working">{words::admin_working(lang)}</p>
        }
        .into_any(),
        Stage::Idle => ().into_any(),
    }
    }
}

/// The form, once read.
fn form_view(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    view! {
        <section class="card ai-stack" aria-labelledby="assistant-title">
            <h2 id="assistant-title">{words::admin_assistant_title(lang)}</h2>
            {state_view(&p)}
            <form class="form ai-stack" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                p.submit(None);
            }>
                <div class="check">
                    <input id="assistant-enabled" type="checkbox" aria-describedby="assistant-enabled-hint"
                        prop:checked=move || p.fields.with(|f| f.enabled)
                        on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.enabled = on); } />
                    <label for="assistant-enabled">{words::assistant_admin_enabled(lang)}</label>
                </div>
                <p class="hint" id="assistant-enabled-hint">{words::assistant_admin_enabled_hint(lang)}</p>
                {provider_view(&p)}
                {tiers_view(&p)}
                {limits_view(&p)}
                <p class="error" role="alert" id="assistant-wrong" tabindex="-1">{move || p.wrong.get()}</p>
                <p class="actions" hidden=move || p.stage.get() != Stage::Idle>
                    <button type="submit" class="button primary" id="assistant-save">{words::assistant_admin_save(lang)}</button>
                </p>
            </form>
            {password_step(&p)}
        </section>
    }
}

/// While the page is read, or where it could not be: the words and the way
/// to try again. The form stands drawn once, hidden until it is read.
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
            {form_view(&p)}
        </div>
    }
}

/// The page: what the assistant is, and its settings.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let note = RwSignal::new(None::<Note>);
    let p = Page {
        cx,
        stored: RwSignal::new(None),
        listing: RwSignal::new(Listing::Loading),
        generation: StoredValue::new(0),
        stage: RwSignal::new(Stage::Idle),
        password: RwSignal::new(String::new()),
        wrong: RwSignal::new(None),
        busy: StoredValue::new(false),
        fields: RwSignal::new(Fields::of(&Settings::default())),
        // the page has no button that asks for a confirmation
        flow: Flow::new(cx, note, Callback::new(|_| {})),
    };
    // Effects run in the browser only.
    Effect::new(move |_| p.read(true, None));
    #[cfg(target_arch = "wasm32")]
    {
        let away = window_event_listener_untyped("pagehide", move |_| p.forget());
        on_cleanup(move || away.remove());
    }
    view! {
        <p class="admin-lead">{words::assistant_admin_lead(lang)}</p>
        {p.flow.notes()}
        <div class="admin-results ai-stack" aria-busy=move || (p.listing.get() == Listing::Loading).then_some("true")>
            {results(&p)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::assistant::settings::{MAX_BASE_URL_CHARS, MAX_KEY_CHARS, MAX_MODEL_CHARS};

    /// Every field that stops a save has its own words in every language,
    /// and a field to put the keyboard on.
    #[test]
    fn every_wrong_field_has_its_words_and_its_place() {
        let all = [
            Wrong::Url,
            Wrong::Model,
            Wrong::Name,
            Wrong::Key,
            Wrong::KeyNeeded,
            Wrong::KeyOtherHost,
            Wrong::Tiers,
            Wrong::Number("assistant-running"),
        ];
        for lang in Lang::ALL {
            let texts: Vec<_> = all.iter().map(|wrong| wrong_text(lang, *wrong)).collect();
            for (at, (text, id)) in texts.iter().enumerate() {
                assert!(!text.is_empty() && id.starts_with("assistant-"), "{lang:?}");
                assert!(
                    !texts[..at].iter().any(|(other, _)| other == text),
                    "{lang:?}: {text}"
                );
            }
        }
    }

    /// The fields' limits are Central's.
    #[test]
    fn the_fields_take_as_much_as_central_does() {
        assert_eq!(URL_MAX, MAX_BASE_URL_CHARS.to_string());
        assert_eq!(MODEL_MAX, MAX_MODEL_CHARS.to_string());
        assert_eq!(KEY_MAX, MAX_KEY_CHARS.to_string());
    }

    /// The save as Central reads it: the key goes in once, by its tag.
    #[test]
    fn the_save_serializes_as_central_reads_it() {
        let mut fields = Fields::of(&Settings::default());
        fields.key = "fake-key-for-tests-only".into();
        let (settings, key) = fields.request(&KeyState::default()).expect("valid");
        let request = AdminRequest::SetAssistantSettings { settings, key };
        assert!(request.fresh());
        let text = serde_json::to_string(&Request::Admin { request }).expect("json");
        assert!(text.starts_with(
            r#"{"operation":"admin","request":{"action":"set_assistant_settings","settings":{"enabled":false,"api":"deep_seek","#
        ));
        assert!(text.ends_with(r#""key":{"key":"set","value":"fake-key-for-tests-only"}}}"#));
    }
}
