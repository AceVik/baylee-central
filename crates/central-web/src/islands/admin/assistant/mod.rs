//! `/{lang}/account/admin/assistant`: the assistant's settings
//! (`docs/website/assistant-settings.md` §8). Central's assistant writes search filters,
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
//!
//! Above the form stands what is saved and what the running service counts
//! today (`Usage`): whether players are offered the assistant now, the
//! provider, the key, and the day's requests. The form says what is typed,
//! marks that it differs from what is saved, and can be put back to it
//! (`view`).

use central_api::admin::{AdminAnswer, AdminRequest};
use central_api::assistant::settings::{KeyState, Settings, Usage};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::Listing;
use super::common::{self, Came, Cx, Flow, Note};
use crate::islands::auth::{Problem, problem_text};
use crate::islands::central::{Failure, call};
use crate::islands::focus;
use crate::words::{self, Lang};

mod fields;
mod view;

use fields::{Fields, Wrong};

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

/// What was read, as the figures above the form say it: the switch, the
/// provider, what is known of the key, when it was saved, and what the
/// running service counts today.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stored {
    enabled: bool,
    provider: String,
    model: String,
    /// The day's requests for everyone, which today's count is held against.
    daily_all: u32,
    key: KeyState,
    changed_at: Option<i64>,
    usage: Option<Usage>,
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
    /// The form as it was read: what the fields differ from while
    /// something is unsaved, and what a discard puts back.
    saved: RwSignal<Fields>,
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
        usage,
    } = common::read(AdminRequest::AssistantSettings).await?
    else {
        return Err(common::Unread::Other(Problem::Failed));
    };
    let stored = Stored {
        enabled: settings.enabled,
        provider: settings.provider.clone(),
        model: settings.model.clone(),
        daily_all: settings.daily_all,
        key,
        changed_at,
        usage,
    };
    Ok((settings, stored))
}

/// The assistant at a glance, for the overview's tile: how it stands in a
/// word, whether that asks for a look, and the day's requests of those
/// allowed, where the service counts them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Glance {
    /// How it stands.
    pub state: &'static str,
    /// On, yet not offered: a look is due.
    pub warn: bool,
    /// Today's requests and the day's limit for everyone.
    pub today: Option<(u32, u32)>,
}

/// Reads the assistant's settings for [`Glance`]; none where the read
/// gives nothing.
pub(super) async fn glance(lang: Lang) -> Option<Glance> {
    let (_, stored) = read_settings().await.ok()?;
    let standing = view::standing(&stored);
    Some(Glance {
        state: view::standing_word(lang, standing),
        warn: !matches!(standing, view::Standing::Off | view::Standing::On),
        today: stored.usage.map(|usage| (usage.today, stored.daily_all)),
    })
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
                    // what is saved is what the form is compared with, also
                    // where what is typed stays
                    self.saved.set(Fields::of(&settings));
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

    /// Whether the form differs from what is saved: a key typed, and a
    /// stored one marked to be removed, are changes too.
    fn dirty(self) -> bool {
        self.fields
            .with(|fields| self.saved.with(|saved| fields != saved))
    }

    /// Puts the form back to what is saved; a key typed goes with it.
    fn discard(self) {
        if self.busy.get_value() {
            return;
        }
        self.wrong.set(None);
        self.fields.set(self.saved.get_untracked());
        focus::after_render("#assistant-save");
    }

    /// A page put away takes no key and no password with it.
    #[cfg(target_arch = "wasm32")]
    fn forget(self) {
        let _ = self.password.try_set(String::new());
        let _ = self.fields.try_update(|f| f.key.clear());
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
        <div class="admin-page" hidden=move || p.listing.get() != Listing::Ready>
            {view::form_view(&p)}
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
        saved: RwSignal::new(Fields::of(&Settings::default())),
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
        <div class="admin-results admin-page" aria-busy=move || (p.listing.get() == Listing::Loading).then_some("true")>
            {results(&p)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::view::{Standing, standing};
    use super::*;
    use central_api::assistant::settings::{MAX_BASE_URL_CHARS, MAX_KEY_CHARS, MAX_MODEL_CHARS};

    fn stored(enabled: bool, usage: Option<Usage>) -> Stored {
        Stored {
            enabled,
            provider: "DeepSeek".into(),
            model: "deepseek-flash".into(),
            daily_all: 2000,
            key: KeyState::default(),
            changed_at: None,
            usage,
        }
    }

    /// The state's figure follows the switch first, then what the desk
    /// says: offered, resting, spent, or on without anything to offer.
    #[test]
    fn the_state_is_the_switch_and_then_what_the_desk_says() {
        let usage = Usage {
            offered: true,
            resting: false,
            today: 12,
            accounts: 3,
            running: 1,
        };
        assert_eq!(standing(&stored(false, None)), Standing::Off);
        assert_eq!(standing(&stored(false, Some(usage))), Standing::Off);
        assert_eq!(standing(&stored(true, None)), Standing::On);
        assert_eq!(standing(&stored(true, Some(usage))), Standing::On);
        let resting = Usage {
            offered: false,
            resting: true,
            ..usage
        };
        assert_eq!(standing(&stored(true, Some(resting))), Standing::Paused);
        let spent = Usage {
            offered: false,
            today: 2000,
            ..usage
        };
        assert_eq!(standing(&stored(true, Some(spent))), Standing::Spent);
        let idle = Usage {
            offered: false,
            ..usage
        };
        assert_eq!(standing(&stored(true, Some(idle))), Standing::Idle);
    }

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
