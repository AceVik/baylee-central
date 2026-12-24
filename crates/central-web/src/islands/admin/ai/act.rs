//! A change on an AI player's own page: one at a time, from its question or
//! its form over the password, where Central wants a sign-in less than 30
//! minutes old, to what became of it. It works as `common::Flow`, but a
//! change here carries what was typed (a deck, a prompt), and one press can
//! add several decks.

use central_api::admin::ai::draft::Draft;
use central_api::admin::ai::{AiAdmin, AiAdminAnswer};
use central_api::admin::{AdminAnswer, AdminRequest, AiPlayerSettings, AiSettings};
use central_api::ranked::ai::setup::DeckChanges;
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::ask;
use super::fields::Fields;
use super::rules::Rules;
use crate::islands::admin::common::{self, Came, Cx, Note};
use crate::islands::auth::Problem;
use crate::islands::central::{Failure, call};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::words::{self, Lang};

/// The part of the page a change belongs to: its question, its password and
/// what went wrong stand there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The new AI player's form, or the copy's.
    Create,
    /// The AI player's head: on, off, removed.
    Head,
    /// Label, limits and name.
    Limits,
    /// The rating set by hand.
    Rating,
    /// A new deck.
    AddDeck,
    /// The deck with this id.
    Deck([u8; 16]),
    /// The prompt.
    Prompt,
    /// What a model may change in its decks.
    Changes,
    /// A model's place in an upper league.
    Seat,
    /// The names a model proposed.
    Names,
    /// How many AIs each league is to have.
    Leagues,
    /// The language models.
    Models,
    /// What each provider may be used for.
    Providers,
    /// The assistant's draft with this number.
    Draft(u32),
    /// What holds for every AI.
    Settings,
    /// A new runner token.
    Token,
}

impl Place {
    /// Its part of element ids.
    pub(super) fn key(self) -> String {
        match self {
            Place::Create => "new".to_owned(),
            Place::Head => "head".to_owned(),
            Place::Limits => "edit".to_owned(),
            Place::Rating => "rating".to_owned(),
            Place::AddDeck => "add".to_owned(),
            Place::Deck(deck) => format!("deck-{}", crate::data::id_hex(&deck)),
            Place::Prompt => "prompt".to_owned(),
            Place::Changes => "changes".to_owned(),
            Place::Seat => "seat".to_owned(),
            Place::Names => "names".to_owned(),
            Place::Leagues => "leagues".to_owned(),
            Place::Models => "models".to_owned(),
            Place::Providers => "providers".to_owned(),
            Place::Draft(number) => format!("draft-{number}"),
            Place::Settings => "settings".to_owned(),
            Place::Token => "token".to_owned(),
        }
    }
}

/// The words for what a change at `at` came to; `None` where the page asks
/// for the password, says nobody is signed in, or reads what became of it.
fn came_text(lang: Lang, at: Place, came: Came) -> Option<&'static str> {
    match (at, came) {
        (Place::Token, Came::Other(Problem::Busy)) => Some(words::ai_token_full(lang)),
        (_, came) => common::came_text(lang, came),
    }
}

/// What is asked before a change that takes something away or puts an AI
/// into matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Question {
    pub(super) title: String,
    pub(super) text: String,
    /// It takes something away.
    pub(super) danger: bool,
}

/// One request of a change, as these pages make them: unlike any
/// administrator's request it holds no secret, so it may be kept and asked
/// again after the password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// How an AI plays.
    Ai(AiAdmin),
    /// What a model may change in its decks, typed over `base`: these rules
    /// have no version, so they are read once more before they are sent.
    Changes {
        account: [u8; 16],
        base: Rules,
        rules: Option<DeckChanges>,
    },
    /// Its name, label and limits, typed over `base`, as above.
    Settings {
        account: [u8; 16],
        base: Fields,
        settings: AiPlayerSettings,
    },
    /// On or off.
    Switch { account: [u8; 16], enabled: bool },
    /// Removed for good.
    Remove { account: [u8; 16] },
    /// What a draft of the assistant's stands for.
    Drafted(Box<Draft>),
    /// What holds for every AI.
    ForAll(AiSettings),
    /// A new runner token.
    Token {
        name: String,
        accounts: Vec<[u8; 16]>,
        days: u16,
    },
}

impl Step {
    fn request(self) -> AdminRequest {
        match self {
            Step::Ai(request) => AdminRequest::Ai { request },
            Step::Changes { account, rules, .. } => AdminRequest::Ai {
                request: AiAdmin::SetDeckChanges { account, rules },
            },
            Step::Settings {
                account, settings, ..
            } => AdminRequest::SetAiPlayer { account, settings },
            Step::Switch { account, enabled } => AdminRequest::SetAiEnabled { account, enabled },
            Step::Remove { account } => AdminRequest::RemoveAiPlayer { account },
            Step::Drafted(draft) => draft.request(),
            Step::ForAll(settings) => AdminRequest::SetAiSettings { settings },
            Step::Token {
                name,
                accounts,
                days,
            } => AdminRequest::CreateAiRunnerToken {
                name,
                accounts,
                days,
            },
        }
    }

    /// Whether what it was typed over still holds; a read that fails leaves
    /// it to the change to say why.
    async fn stands(&self) -> bool {
        match self {
            Step::Changes { account, base, .. } => {
                let Ok(AiAdminAnswer::Setups { setups }) = ask(AiAdmin::Setups).await else {
                    return true;
                };
                setups
                    .iter()
                    .find(|setup| setup.account == *account)
                    .is_none_or(|setup| Rules::of(setup.changes.as_ref()) == *base)
            }
            Step::Settings { account, base, .. } => {
                let Ok(AdminAnswer::AiPlayers { players }) =
                    common::read(AdminRequest::AiPlayers).await
                else {
                    return true;
                };
                players
                    .iter()
                    .find(|player| player.account == *account)
                    .is_none_or(|player| Fields::of(player).same(base))
            }
            _ => true,
        }
    }
}

/// A change to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Act {
    pub(super) at: Place,
    /// Sent one after another; the first refusal ends them.
    pub(super) requests: Vec<Step>,
    pub(super) question: Option<Question>,
    /// The words of the button that makes it.
    pub(super) action: &'static str,
    /// What the page says once it is made.
    pub(super) done: &'static str,
    /// What Central's `Conflict` means here.
    pub(super) conflict: &'static str,
    /// Where the keyboard goes back to when the person steps back.
    pub(super) from: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Asked(Act),
    Password(Act),
    Working(Act),
}

/// The page's changes. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct Acts {
    cx: Cx,
    stage: RwSignal<Stage>,
    password: RwSignal<String>,
    /// What a part says of its last attempt, and which.
    wrong: RwSignal<Option<(Place, &'static str)>>,
    /// What the page says of the last change.
    pub(super) note: RwSignal<Option<Note>>,
    /// A change is on its way: nothing else is sent.
    busy: StoredValue<bool>,
    /// Runs when a change ended, with where it belongs, what it came to and
    /// Central's last answer: the page reads again what it shows.
    finished: Callback<(Place, Came, Option<AdminAnswer>)>,
}

/// Sends one request, once what it was typed over is seen to hold.
async fn send(step: Step, own: [u8; 16], proven: bool) -> Result<Option<AdminAnswer>, Sent> {
    let stands = step.stands().await;
    let request = step.request();
    let need = request.fresh();
    common::may_send(own, proven || !need)
        .await
        .map_err(Sent::Came)?;
    if !stands {
        return Err(Sent::Conflict);
    }
    match call(&Request::Admin { request }).await {
        Ok(Response::Done) => Ok(None),
        Ok(Response::Admin { answer }) => Ok(Some(answer)),
        // an answer of another kind says nothing of what happened
        Ok(_) => Err(Sent::Came(Came::Lost)),
        Err(failure) => match at_part(failure) {
            Some(sent) => Err(sent),
            None => Err(Sent::Came(common::refused(own, proven).await)),
        },
    }
}

/// Why a request was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    Came(Came),
    Conflict,
}

/// What a failure means before it is explained; `None` for Central's
/// refusal, explained by what stands afterwards. An answer that did not
/// arrive is no refusal: the change may have been made.
fn at_part(failure: Failure) -> Option<Sent> {
    match failure {
        Failure::Rejected => None,
        Failure::Busy => Some(Sent::Came(Came::Other(Problem::Busy))),
        Failure::Conflict => Some(Sent::Conflict),
        Failure::Forbidden => Some(Sent::Came(Came::Other(Problem::Failed))),
        Failure::Unavailable | Failure::Malformed | Failure::Network => {
            Some(Sent::Came(Came::Lost))
        }
    }
}

impl Acts {
    pub(super) fn new(
        cx: Cx,
        note: RwSignal<Option<Note>>,
        finished: Callback<(Place, Came, Option<AdminAnswer>)>,
    ) -> Self {
        Acts {
            cx,
            stage: RwSignal::new(Stage::Idle),
            password: RwSignal::new(String::new()),
            wrong: RwSignal::new(None),
            note,
            busy: StoredValue::new(false),
            finished,
        }
    }

    /// Whether a change is on its way.
    pub(super) fn busy(self) -> bool {
        self.busy.get_value()
    }

    /// A part's own words for what was typed, the keyboard on the field at
    /// `field`: nothing is sent.
    pub(super) fn refuse(self, at: Place, text: &'static str, field: impl Into<String>) {
        self.stage.set(Stage::Idle);
        self.note.set(None);
        self.wrong.set(Some((at, text)));
        focus::after_render(field.into());
    }

    /// A button's or a form's change: its question first, where it has one.
    pub(super) fn start(self, act: Act) {
        if self.busy() || act.requests.is_empty() {
            return;
        }
        self.note.set(None);
        self.wrong.set(None);
        self.password.set(String::new());
        if act.question.is_some() {
            self.stage.set(Stage::Asked(act));
            focus::after_render("#ai-act-title");
        } else {
            self.run(act, None);
        }
    }

    /// Sends the change, once, after the password where `password` is one.
    fn run(self, act: Act, password: Option<String>) {
        if self.busy() {
            return;
        }
        self.busy.set_value(true);
        self.wrong.set(None);
        self.stage.set(Stage::Working(act.clone()));
        focus::after_render("#ai-act-working");
        let own = self.cx.own;
        let worker = self.cx.worker.get_value();
        leptos::task::spawn_local(async move {
            let mut proven = false;
            let mut last = Ok(None);
            if let Some(password) = password {
                match common::prove(own, &worker, password).await {
                    Ok(()) => proven = true,
                    Err(came) => last = Err(Sent::Came(came)),
                }
            }
            // what is made already is not asked for again with the password
            let mut left = act.clone();
            while last.is_ok() && !left.requests.is_empty() {
                last = send(left.requests[0].clone(), own, proven).await;
                if last.is_ok() {
                    left.requests.remove(0);
                }
            }
            self.ended(left, last);
        });
    }

    /// What the change came to.
    fn ended(self, act: Act, last: Result<Option<AdminAnswer>, Sent>) {
        // a page that went meanwhile shows nothing more
        if self.busy.try_get_value().is_none() {
            return;
        }
        self.busy.set_value(false);
        let lang = self.cx.lang;
        let (came, answer) = match last {
            Ok(answer) => (Came::Done, answer),
            Err(Sent::Conflict) => {
                self.stage.set(Stage::Idle);
                self.wrong.set(Some((act.at, act.conflict)));
                focus::after_render(format!("#ai-wrong-{}", act.at.key()));
                self.finished
                    .run((act.at, Came::Other(Problem::Failed), None));
                return;
            }
            Err(Sent::Came(came)) => (came, None),
        };
        match came {
            Came::Password | Came::WrongPassword => {
                if came == Came::WrongPassword {
                    self.wrong
                        .set(common::came_text(lang, came).map(|text| (act.at, text)));
                }
                self.stage.set(Stage::Password(act));
                focus::after_render("#admin-password");
            }
            Came::SignedOut => self.cx.leave(),
            came => {
                self.stage.set(Stage::Idle);
                self.note.set(match came {
                    Came::Done => Some(Note::Done(act.done)),
                    came => came_text(lang, act.at, came).map(Note::Failed),
                });
                self.finished.run((act.at, came, answer));
            }
        }
    }

    /// Steps back: nothing is sent, and the keyboard returns to the button.
    fn back(self) {
        if self.busy() {
            return;
        }
        let from = match self.stage.get_untracked() {
            Stage::Asked(act) | Stage::Password(act) | Stage::Working(act) => act.from,
            Stage::Idle => return,
        };
        self.password.set(String::new());
        self.wrong.set(None);
        self.stage.set(Stage::Idle);
        focus::after_render(from);
    }

    /// A page put away takes no password with it.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn forget(self) {
        let _ = self.password.try_set(String::new());
    }

    /// Whether a part's own buttons stand: not while its question, its
    /// password or its work does.
    pub(super) fn idle(self, at: Place) -> bool {
        !matches!(
            self.stage.get(),
            Stage::Asked(act) | Stage::Password(act) | Stage::Working(act) if act.at == at
        )
    }

    /// What a part says of its last attempt.
    pub(super) fn wrong(self, at: Place) -> impl IntoView {
        view! {
            <p class="error" role="alert" id=format!("ai-wrong-{}", at.key()) tabindex="-1">
                {move || self.wrong.get().and_then(|(place, text)| (place == at).then_some(text))}
            </p>
        }
    }

    /// The question, the password or the work, in the part it belongs to.
    pub(super) fn panel(self, at: Place) -> impl IntoView {
        move || match self.stage.get() {
            Stage::Asked(act) if act.at == at => self.asked(&act),
            Stage::Password(act) if act.at == at => self.proving(&act),
            Stage::Working(act) if act.at == at => view! {
                <p class="working admin-working" role="status" tabindex="-1" id="ai-act-working">
                    {words::admin_working(self.cx.lang)}
                </p>
            }
            .into_any(),
            _ => ().into_any(),
        }
    }

    fn asked(self, act: &Act) -> AnyView {
        let lang = self.cx.lang;
        let (title, text, danger) = act.question.clone().map_or_else(
            || (String::new(), String::new(), false),
            |question| (question.title, question.text, question.danger),
        );
        let made = act.clone();
        view! {
            <div class="admin-confirm" role="group" aria-labelledby="ai-act-title">
                <h3 id="ai-act-title" tabindex="-1">{title}</h3>
                <p>{text}</p>
                <p class="actions">
                    <button type="button" class=button_class(danger) id="ai-act" on:click=move |_| self.run(made.clone(), None)>{act.action}</button>
                    <button type="button" class="button quiet" on:click=move |_| self.back()>{words::admin_back(lang)}</button>
                </p>
            </div>
        }
        .into_any()
    }

    fn proving(self, act: &Act) -> AnyView {
        let lang = self.cx.lang;
        let danger = act.question.as_ref().is_some_and(|q| q.danger);
        let spec = Labelled {
            id: "admin-password",
            label: words::privacy_delete_password(lang),
            hint: Some(words::admin_change_password(lang)),
            mark: glyph::LOCK,
            auto: "current-password",
            max: "1024",
        };
        let made = act.clone();
        let submit = move |event: leptos::ev::SubmitEvent| {
            event.prevent_default();
            let password = self.password.get_untracked();
            if password.is_empty() {
                self.wrong
                    .set(Some((made.at, words::admin_password_missing(lang))));
                focus::after_render("#admin-password");
                return;
            }
            self.password.set(String::new());
            self.run(made.clone(), Some(password));
        };
        view! {
            <form class="form admin-confirm" method="post" novalidate=true on:submit=submit>
                // for a password manager: whose password this is
                <input type="text" autocomplete="username" readonly=true hidden=true value=self.cx.username.get_value() />
                // why the password is asked for once more is read without asking
                {field::spelled(lang, spec, move || self.password.get(), move |value| self.password.set(value))}
                <p class="actions">
                    <button type="submit" class=button_class(danger)>{act.action}</button>
                    <button type="button" class="button quiet" on:click=move |_| self.back()>{words::admin_back(lang)}</button>
                </p>
            </form>
        }
        .into_any()
    }
}

const fn button_class(danger: bool) -> &'static str {
    if danger {
        "button danger"
    } else {
        "button primary"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lost answer is never told as a refusal, a refusal never as Central
    /// said it, and a conflict has the words of the part it came from.
    #[test]
    fn what_a_failed_change_means() {
        for failure in [Failure::Unavailable, Failure::Malformed, Failure::Network] {
            assert_eq!(at_part(failure), Some(Sent::Came(Came::Lost)));
        }
        assert_eq!(at_part(Failure::Rejected), None);
        assert_eq!(at_part(Failure::Conflict), Some(Sent::Conflict));
        assert_eq!(
            at_part(Failure::Busy),
            Some(Sent::Came(Came::Other(Problem::Busy)))
        );
    }

    /// Every part's ids are its own.
    #[test]
    fn every_part_has_its_own_ids() {
        let all = [
            Place::Create,
            Place::Head,
            Place::Limits,
            Place::Rating,
            Place::AddDeck,
            Place::Deck([1; 16]),
            Place::Deck([2; 16]),
            Place::Prompt,
            Place::Changes,
            Place::Draft(0),
            Place::Draft(1),
            Place::Settings,
            Place::Token,
        ];
        let keys: std::collections::BTreeSet<String> = all.iter().map(|at| at.key()).collect();
        assert_eq!(keys.len(), all.len());
    }

    /// A full table of runner tokens is said as such; everywhere else Central
    /// is busy.
    #[test]
    fn a_full_table_of_tokens_is_said() {
        let busy = Came::Other(Problem::Busy);
        for lang in Lang::ALL {
            let full = came_text(lang, Place::Token, busy);
            assert_eq!(full, Some(words::ai_token_full(lang)));
            assert_ne!(full, came_text(lang, Place::Settings, busy));
        }
    }

    /// The requests, as Central reads them; the ones for every AI want a
    /// fresh sign-in.
    #[test]
    fn a_step_is_sent_as_central_reads_it() {
        let base = Fields {
            name: "Inselfreund".into(),
            profile: "house:expert".into(),
            label: "Haus-KI".into(),
            ..Fields::fresh()
        };
        let settings = Step::Settings {
            account: [2; 16],
            settings: base.settings(Lang::En).expect("valid"),
            base,
        }
        .request();
        let for_all = Step::ForAll(AiSettings {
            fill_in: true,
            fill_in_after: 60,
            drain_minutes: 120,
            global_seats: 8,
            host_reserve: 2,
            carousel_games: 0,
            carousel_daily: 0,
        })
        .request();
        assert!(settings.fresh() && for_all.fresh());
        let text = serde_json::to_string(&Request::Admin { request: settings }).expect("json");
        assert!(text.starts_with(
            r#"{"operation":"admin","request":{"action":"set_ai_player","account":[2,"#
        ));
    }
}
