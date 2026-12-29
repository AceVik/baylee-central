//! The consent to signing in Baylee's own page (`docs/page-sign-in.md`). The page sent
//! this browser here with a public key, a challenge and a state in the address's
//! fragment, which `boot.js` took out of the address before anything else ran. It is the
//! page's request only if the browser came straight from the page Central names and the
//! request is the one it left with: anybody who can set a tab's address could otherwise
//! have their own approved in its place. The person reads which page Central signs in, what it gets and for how long, and types
//! the password: here, where it belongs, and every time, since it opens the master key.
//! The crypto Worker seals that key to the page's, and the browser goes back with a code
//! and the seal's secret, which this website never sends to Central.
//!
//! Who was signed in on this website stays so. Whom this page signed in only to ask is
//! signed out again, whatever comes of it.
//!
//! Where it goes is Central's word alone. The request names no page, because it cannot,
//! and nothing of it is ever shown.

use central_api::Token;
#[cfg(any(target_arch = "wasm32", test))]
use central_api::page::request_digest;
use central_api::page::{IDLE_MINUTES, TOTAL_HOURS};
use central_api::picture::hex;
use central_api::terms::{TermsDocument, TermsSubject};
use central_api::wire::{Request, Response};
use leptos::prelude::*;
use serde_json::json;

use super::auth::{Problem, problem_text, terms_due};
#[cfg(any(target_arch = "wasm32", test))]
use super::authorize::{Held, fields, held_in, hex64};
use super::authorize::{
    ending, failed, forget_under, leave, note_under, noted_under, secure, settled, terms_card,
    working,
};
use super::central::{Failure, call, sign_out, valid_username};
use super::crypto::{Crypto, field_bytes};
use super::{focus, session};
use crate::words::{self, Lang};

/// The key `boot.js` keeps a request under, for this tab.
const REQUEST: &str = "baylee-authorize-page";

/// What the page asks with: its public halves, and a state of its own, which comes back
/// to it unread.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    public_key: Vec<u8>,
    challenge: Vec<u8>,
    state: String,
}

/// The request in a fragment, `#key=…&challenge=…&state=…`: exactly these three fields,
/// each once, in any order, each 64 lowercase hex digits.
#[cfg(any(target_arch = "wasm32", test))]
fn read(fragment: &str) -> Option<Asked> {
    let found = fields(fragment, ["key", "challenge", "state"])?;
    if !found.iter().all(|value| hex64(value)) {
        return None;
    }
    let bytes = |text| Some(Token::from_hex(text).ok()?.to_secret_bytes().to_vec());
    let [key, challenge, state] = found;
    Some(Asked {
        public_key: bytes(key)?,
        challenge: bytes(challenge)?,
        state: state.to_owned(),
    })
}

#[cfg(any(target_arch = "wasm32", test))]
impl Asked {
    /// The request's mark, as the page put it into the query.
    fn mark(&self) -> Option<String> {
        let bytes = |field: &[u8]| <[u8; 32]>::try_from(field).ok();
        let state = Token::from_hex(&self.state).ok()?.to_secret_bytes();
        Some(request_digest(
            &bytes(&self.public_key)?,
            &bytes(&self.challenge)?,
            &state,
        ))
    }
}

/// Where the browser goes back to: Central's address, which must be the page it named, with
/// the code, the seal's secret and the state in the fragment.
fn back(
    origin: &str,
    return_to: &str,
    code: &Token,
    secret: [u8; 32],
    state: &str,
) -> Option<String> {
    (secure(origin) && return_to.strip_prefix(origin) == Some("/")).then(|| {
        format!(
            "{return_to}#code={}&secret={}&state={state}",
            code.hex().as_str(),
            hex(&secret)
        )
    })
}

/// What this tab holds of a request.
#[cfg_attr(
    not(any(target_arch = "wasm32", test)),
    expect(dead_code, reason = "read in the browser")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kept {
    Nothing,
    Broken,
    /// Not the one the page left with: it came by a move within this page or over another
    /// one, or its mark is not its own.
    Changed,
    /// The request, and the origin the browser came from with it.
    Asked(Asked, String),
}

/// What `boot.js` kept, as it stands at `now` (milliseconds): the request as
/// `{"at":…,"asked":"#…","from":"https://…","mark":"…"}`, or `{"at":…,"changed":true}`.
#[cfg(any(target_arch = "wasm32", test))]
fn kept_in(kept: Option<&str>, now: f64) -> Kept {
    let note = kept.and_then(|kept| serde_json::from_str::<serde_json::Value>(kept).ok());
    let said = |name| note.as_ref().and_then(|note| note.get(name));
    if said("changed").is_some() {
        return Kept::Changed;
    }
    let text = |name| {
        said(name)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
    };
    let asked = match held_in(kept, now, read) {
        Held::Asked(asked) => asked,
        Held::Nothing => return Kept::Nothing,
        Held::Broken => return Kept::Broken,
    };
    if asked.mark().as_deref() != Some(text("mark")) {
        return Kept::Changed;
    }
    Kept::Asked(asked, text("from").to_owned())
}

/// The request this tab holds.
#[cfg(target_arch = "wasm32")]
fn kept() -> Kept {
    kept_in(noted_under(REQUEST).as_deref(), js_sys::Date::now())
}

/// On the server there is no request.
#[cfg(not(target_arch = "wasm32"))]
const fn kept() -> Kept {
    Kept::Nothing
}

/// The request is answered, one way or the other.
fn forget() {
    forget_under(REQUEST);
}

/// The key of the note that this page made the website's session itself, only to ask: the
/// session's own mark (`session::login_stamp`), so that it says nothing of any other. It
/// stands for this tab, since Central's terms may come between the sign-in and the answer.
const MADE: &str = "baylee-authorize-page-made";

/// Whether the website's session is one this page made.
fn made_here() -> bool {
    session::login_stamp().is_some_and(|stamp| noted_under(MADE) == Some(stamp))
}

/// Notes that this page made the website's session. Without storage for it, that session
/// would stay: then the page does not go on.
fn note_made() -> bool {
    if let Some(stamp) = session::login_stamp() {
        note_under(MADE, &stamp);
    }
    made_here()
}

/// The website's session is over: nothing of it stays in this browser.
fn gone() {
    session::forget();
    forget_under(MADE);
}

/// Signs the website out, if this page signed it in.
async fn sign_out_again() {
    if made_here() && sign_out().await.is_ok() {
        gone();
    }
}

/// The question, with what Central says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Question {
    asked: Asked,
    /// The page's origin, as Central's operator named it.
    origin: String,
    /// The name this browser is signed in with here, to start the form with.
    username: String,
}

impl Question {
    fn host(&self) -> &str {
        self.origin
            .split_once("://")
            .map_or(self.origin.as_str(), |(_, host)| host)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Loading,
    /// This Central signs no page in.
    Off,
    /// The page was opened without a request.
    Nothing,
    Broken,
    /// Not the request the page left with, or not from the page: nothing is asked for it.
    /// The page to begin again from.
    Changed(String),
    /// Central's own terms, before anything else, and the page to go back to.
    Terms(String, TermsDocument),
    Ask(Question),
    Going,
    /// Cancelled, and the page to go back to.
    Cancelled(String),
    Failed(Problem),
}

/// Where this tab's request stands.
async fn stand() -> Step {
    let kept = kept();
    if kept == Kept::Broken {
        forget();
        return Step::Broken;
    }
    let origin = match call(&Request::PageServed {}).await {
        Ok(Response::PageServed { origin }) if secure(&origin) => origin,
        Ok(Response::PageServed { .. }) => return Step::Failed(Problem::Failed),
        Ok(_) | Err(Failure::Rejected) => {
            forget();
            return Step::Off;
        }
        Err(failure) => return Step::Failed(Problem::outside_sign_in(failure)),
    };
    let asked = match kept {
        Kept::Asked(asked, from) if from == origin => asked,
        Kept::Asked(..) | Kept::Changed => {
            forget();
            return Step::Changed(origin);
        }
        Kept::Nothing | Kept::Broken => return Step::Nothing,
    };
    // Signed in or not, the password is asked for: only it opens the master key.
    let mut username = String::new();
    if session::login_stamp().is_some() {
        match call(&Request::AccountSummary).await {
            Ok(Response::AccountSummary { username: name, .. }) => username = name,
            Ok(_) => return Step::Failed(Problem::Failed),
            Err(Failure::Rejected) => session::forget(),
            Err(failure) => return Step::Failed(Problem::outside_sign_in(failure)),
        }
    }
    if !username.is_empty() {
        match terms_due().await {
            Ok(None) => {}
            Ok(Some(document)) => return Step::Terms(origin, document),
            Err(problem) => return Step::Failed(problem),
        }
    }
    Step::Ask(Question {
        asked,
        origin,
        username,
    })
}

/// Seals the master key open in `crypto` to the page's key, under the code Central gave,
/// and lets the page redeem it. With `sign_out` the website's session ends in the same
/// step. Answers where the browser goes.
async fn seal(
    crypto: &Crypto,
    question: &Question,
    secret: [u8; 32],
    code: &Token,
    expires_at: i64,
    sign_out: bool,
) -> Result<String, Problem> {
    let sealed = crypto
        .ask(
            "pair_approve",
            json!({
                "handle": code.to_secret_bytes().to_vec(),
                "expires_at": expires_at,
                "public_key": question.asked.public_key,
                "challenge": question.asked.challenge,
            }),
        )
        .await
        .map_err(Problem::outside_sign_in)?;
    let part = |name, len| field_bytes(&sealed, name, Some(len)).map_err(Problem::outside_sign_in);
    let answer = call(&Request::PageApprove {
        code: super::pair::dup_token(code),
        sealed: part("sealed", 80)?,
        proof: part("proof", 32)?,
        sign_out,
    })
    .await
    .map_err(Problem::outside_sign_in)?;
    let Response::PageApproved { return_to } = answer else {
        return Err(Problem::Failed);
    };
    if sign_out {
        gone();
    }
    back(
        &question.origin,
        &return_to,
        code,
        secret,
        &question.asked.state,
    )
    .ok_or(Problem::Failed)
}

/// The password was typed: the page is signed in, or `Err` says in the form why not.
async fn approve(
    worker: &str,
    question: &Question,
    name: &str,
    password: String,
) -> Result<Step, Problem> {
    let name = name.trim().to_ascii_lowercase();
    if !valid_username(&name) {
        return Err(Problem::WrongLogin);
    }
    // The question may have stood here for longer than its request is good for, or a link
    // may have brought another one into this tab.
    match kept() {
        Kept::Asked(asked, from) if asked == question.asked && from == question.origin => {}
        Kept::Asked(..) | Kept::Changed => return Ok(stand().await),
        Kept::Nothing | Kept::Broken => {
            forget();
            return Ok(Step::Broken);
        }
    }
    let crypto = Crypto::start(worker).ok_or(Problem::Failed)?;
    // Only the person who was signed in here already stays so.
    let before = session::login_stamp();
    let stays = before.is_some() && name == question.username && !made_here();
    let secret = super::pair::unlock(&crypto, &name, password).await;
    if !stays && session::login_stamp() != before && !note_made() {
        let _ = sign_out().await;
        gone();
        return Err(Problem::Failed);
    }
    let secret = secret?;
    let (code, expires_at) = match call(&Request::PageStart {
        public_key: question.asked.public_key.clone(),
        challenge: question.asked.challenge.clone(),
    })
    .await
    {
        Ok(Response::PageStarted { code, expires_at }) => (code, expires_at),
        Ok(_) => return Err(Problem::Failed),
        // Central's terms are open, or the feature was turned off since.
        Err(Failure::Forbidden | Failure::Rejected) => return Ok(stand().await),
        Err(failure) => return Err(Problem::outside_sign_in(failure)),
    };
    match seal(&crypto, question, secret, &code, expires_at, !stays).await {
        Ok(address) => {
            forget();
            leave(&address);
            Ok(Step::Going)
        }
        Err(problem) => {
            // Nobody will redeem it: it need not stay open for its minute.
            let _ = call(&Request::PageCancel { code }).await;
            Err(problem)
        }
    }
}

/// The question: which page, what it gets, for how long, and the password.
fn question_card(
    lang: Lang,
    step: RwSignal<Step>,
    busy: RwSignal<bool>,
    worker: String,
    question: &Question,
) -> AnyView {
    let armed = settled();
    let name = RwSignal::new(question.username.clone());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<&'static str>);
    let asked = question.clone();
    let submit = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if busy.get_untracked() || !armed.get_untracked() {
            return;
        }
        let (worker, asked) = (worker.clone(), asked.clone());
        let (typed, secret) = (name.get_untracked(), password.get_untracked());
        password.set(String::new());
        error.set(None);
        busy.set(true);
        leptos::task::spawn_local(async move {
            let done = approve(&worker, &asked, &typed, secret).await;
            if done.is_err() {
                sign_out_again().await;
            }
            busy.set(false);
            match done {
                Ok(next) => step.set(next),
                Err(problem) => error.set(Some(problem_text(lang, problem))),
            }
        });
    };
    let origin = question.origin.clone();
    let cancel = move |_| {
        if !busy.get_untracked() {
            forget();
            step.set(Step::Cancelled(origin.clone()));
        }
    };
    let ends = words::page_ends_when(lang, &IDLE_MINUTES.to_string(), &TOTAL_HOURS.to_string());
    // Who is signed in here has an account.
    let register = question.username.is_empty().then(|| {
        view! {
            <div class="step-actions">
                <a class="button quiet" href=format!("/{0}/register?next=/{0}/authorize-page", lang.code())>{words::authorize_register(lang)}</a>
            </div>
        }
    });
    view! {
        <section class="card step authorize-card" aria-labelledby="authorize-step-title">
            <header class="step-head">
                <h2 id="authorize-step-title" tabindex="-1" data-step-focus>{words::page_consent_title(lang, question.host())}</h2>
                <p class="step-lead">{words::page_consent_lead(lang)}</p>
            </header>
            <dl class="facts">
                <dt>{words::authorize_address(lang)}</dt>
                <dd><code translate="no">{question.origin.clone()}</code></dd>
                <dt>{words::page_gets(lang)}</dt>
                <dd>{words::page_gets_what(lang)}</dd>
                <dt>{words::page_never(lang)}</dt>
                <dd>{words::page_never_what(lang)}</dd>
                <dt>{words::page_ends(lang)}</dt>
                <dd>{ends}</dd>
                <dt>{words::page_sooner(lang)}</dt>
                <dd>{words::page_sooner_how(lang)}</dd>
            </dl>
            <p class="notice" id="authorize-warning">{words::page_warning(lang)}</p>
            <form class="form" method="post" novalidate=true on:submit=submit>
                <div class="field">
                    <label for="authorize-name">{words::signin_name(lang)}</label>
                    <div class="inset">
                        {super::field::mark(super::chat::glyph::USER)}
                        <input id="authorize-name" type="text" autocomplete="username" autocapitalize="none"
                            prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                    </div>
                </div>
                {super::field::password_box(
                    lang,
                    "authorize-secret",
                    words::signin_password(lang),
                    "current-password",
                    password,
                    None,
                    Some(words::page_password_hint(lang).into_any()),
                    "1024",
                )}
                <p class="error" role="alert">{move || error.get()}</p>
                <div class="step-actions two">
                    <button type="button" class="button quiet" on:click=cancel>{words::authorize_cancel(lang)}</button>
                    <button type="submit" class="button primary step-go" id="authorize-go" aria-describedby="authorize-warning"
                        aria-disabled=move || if armed.get() && !busy.get() { "false" } else { "true" }>
                        <span>{words::page_go(lang)}</span>
                    </button>
                </div>
            </form>
            {register}
        </section>
    }
    .into_any()
}

/// The steps that end here, with nothing passed on.
fn over(lang: Lang, step: &Step) -> AnyView {
    let (title, said) = match step {
        Step::Off => (words::authorize_off_title(lang), words::page_off(lang)),
        Step::Nothing => (words::authorize_none_title(lang), words::page_none(lang)),
        Step::Changed(_) => (words::page_changed_title(lang), words::page_changed(lang)),
        Step::Cancelled(_) => (
            words::authorize_cancelled_title(lang),
            words::authorize_cancelled(lang),
        ),
        _ => (words::authorize_bad_title(lang), words::authorize_bad(lang)),
    };
    let more = match step {
        Step::Cancelled(origin) | Step::Changed(origin) => Some(
            view! {
                <div class="step-actions">
                    <a class="button quiet" rel="noreferrer" href=format!("{origin}/")>{words::page_back(lang)}</a>
                </div>
            }
            .into_any(),
        ),
        _ => None,
    };
    ending(title, said, more)
}

/// The consent page's steps; `worker` is the crypto Worker's address.
#[island]
pub fn AuthorizePage(lang: Lang, worker: String) -> impl IntoView {
    let step = RwSignal::new(Step::Loading);
    let busy = RwSignal::new(false);
    let load = move || {
        leptos::task::spawn_local(async move { step.set(stand().await) });
    };
    Effect::new(move |_| {
        load();
        // Another tab signed in or out: the form starts with whoever is signed in now.
        session::on_change(move || {
            if !busy.get_untracked()
                && !matches!(
                    step.get_untracked(),
                    Step::Going | Step::Cancelled(_) | Step::Changed(_)
                )
            {
                step.set(Step::Loading);
                load();
            }
        });
    });
    Effect::new(move |shown: Option<()>| {
        // Whatever ends here without the game being signed in ends the website's session
        // too, if it was made for this alone.
        if step.with(|step| {
            matches!(
                step,
                Step::Off
                    | Step::Nothing
                    | Step::Broken
                    | Step::Changed(_)
                    | Step::Cancelled(_)
                    | Step::Failed(_)
            )
        }) {
            leptos::task::spawn_local(sign_out_again());
        }
        if shown.is_some() {
            focus::after_render("#authorize-steps [data-step-focus]");
        }
    });
    let again = Callback::new(move |()| {
        step.set(Step::Loading);
        load();
    });
    let decline = Callback::new(move |()| {
        forget();
        if let Step::Terms(origin, _) = step.get_untracked() {
            step.set(Step::Cancelled(origin));
        }
    });
    let accept = Callback::new(move |request: Request| {
        step.set(Step::Loading);
        leptos::task::spawn_local(async move {
            step.set(match call(&request).await {
                // Another version since it was read: it is shown anew.
                Ok(_) | Err(Failure::Conflict | Failure::Rejected) => stand().await,
                Err(failure) => Step::Failed(Problem::outside_sign_in(failure)),
            });
        });
    });
    let steps = move || {
        let now = step.get();
        match &now {
            Step::Loading => working(words::authorize_loading(lang)),
            Step::Going => working(words::page_going(lang)),
            Step::Terms(_, document) => terms_card(
                lang,
                (
                    words::terms_step_title(lang).to_owned(),
                    words::terms_step_lead(lang),
                ),
                document,
                TermsSubject::Central,
                decline,
                accept,
            ),
            Step::Ask(question) => question_card(lang, step, busy, worker.clone(), question),
            Step::Failed(problem) => failed(lang, *problem, again),
            Step::Off | Step::Nothing | Step::Broken | Step::Changed(_) | Step::Cancelled(_) => {
                over(lang, &now)
            }
        }
    };
    view! { <div id="authorize-steps" class="steps">{steps}</div> }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://play.baylee.app";

    fn digits(digit: char) -> String {
        digit.to_string().repeat(64)
    }

    fn fragment() -> String {
        format!(
            "#key={}&challenge={}&state={}",
            digits('1'),
            digits('2'),
            digits('3')
        )
    }

    #[test]
    fn a_request_is_exactly_its_three_fields() {
        let asked = read(&fragment()).expect("what the page sends");
        assert_eq!(asked.public_key, [0x11; 32]);
        assert_eq!(asked.challenge, [0x22; 32]);
        assert_eq!(asked.state, digits('3'));
        let turned = format!(
            "#state={}&key={}&challenge={}",
            digits('3'),
            digits('1'),
            digits('2')
        );
        assert_eq!(read(&turned), Some(asked));
        let good = fragment();
        for bad in [
            String::new(),
            "#".into(),
            good.trim_start_matches('#').to_owned(),
            format!("{good}&state={}", digits('3')),
            // It cannot name a page to go back to.
            format!("{good}&origin=https://elsewhere.example"),
            format!("{good}&return_to=https://elsewhere.example/"),
            good.replace(&digits('2'), &digits('2')[1..]),
            good.replace(&digits('1'), &digits('A')),
            good.replace(&digits('3'), &digits('g')),
            good.replace("key=", "gateway="),
        ] {
            assert_eq!(read(&bad), None, "{bad}");
        }
    }

    #[test]
    fn the_browser_goes_back_to_the_page_central_named_and_nowhere_else() {
        let code = || Token::from_hex(&"ab".repeat(32)).unwrap();
        let to = |origin: &str, return_to: &str| {
            back(origin, return_to, &code(), [0xcd; 32], &digits('3'))
        };
        assert_eq!(
            to(PAGE, "https://play.baylee.app/"),
            Some(format!(
                "https://play.baylee.app/#code={}&secret={}&state={}",
                "ab".repeat(32),
                "cd".repeat(32),
                digits('3')
            ))
        );
        for bad in [
            "https://play.baylee.app",
            "https://play.baylee.app/play/",
            "https://play.baylee.app.elsewhere.example/",
            "https://elsewhere.example/",
            "//play.baylee.app/",
            "",
        ] {
            assert_eq!(to(PAGE, bad), None, "{bad}");
        }
        assert_eq!(to("http://play.example", "http://play.example/"), None);
        assert!(to("http://127.0.0.1:4173", "http://127.0.0.1:4173/").is_some());
    }

    /// The mark of [`fragment`], as `central_api::page::request_digest` makes it.
    fn mark() -> String {
        request_digest(&[0x11; 32], &[0x22; 32], &[0x33; 32])
    }

    #[test]
    fn a_request_is_kept_for_ten_minutes() {
        let kept =
            json!({ "at": 1_000.0, "asked": fragment(), "from": PAGE, "mark": mark() }).to_string();
        let asked = read(&fragment()).unwrap();
        assert_eq!(kept_in(None, 0.0), Kept::Nothing);
        assert_eq!(
            kept_in(Some(&kept), 600_000.0),
            Kept::Asked(asked, PAGE.to_owned())
        );
        assert_eq!(kept_in(Some(&kept), 601_001.0), Kept::Broken);
        assert_eq!(kept_in(Some("{"), 1_000.0), Kept::Broken);
        // One kept for a gateway's sign-in is none for this page.
        let other = format!(
            "#gateway=https://gateway.example&challenge={}&state={}",
            digits('1'),
            digits('2')
        );
        let kept =
            json!({ "at": 1_000.0, "asked": other, "from": PAGE, "mark": mark() }).to_string();
        assert_eq!(kept_in(Some(&kept), 1_000.0), Kept::Broken);
    }

    /// The fragment can be changed in an open page without a word to it; the query, where
    /// the mark stands, cannot.
    #[test]
    fn a_request_without_its_own_mark_was_changed() {
        let at = |asked: &str, mark: serde_json::Value| {
            let kept = json!({ "at": 1_000.0, "asked": asked, "from": PAGE, "mark": mark });
            kept_in(Some(&kept.to_string()), 1_000.0)
        };
        assert!(matches!(at(&fragment(), json!(mark())), Kept::Asked(..)));
        for field in ['1', '2', '3'] {
            let other = fragment().replace(&digits(field), &digits('4'));
            assert!(read(&other).is_some());
            assert_eq!(at(&other, json!(mark())), Kept::Changed, "{field}");
        }
        for mark in [
            json!(""),
            json!(mark().to_uppercase()),
            json!(&mark()[1..]),
            json!(null),
            json!(7),
        ] {
            assert_eq!(at(&fragment(), mark.clone()), Kept::Changed, "{mark}");
        }
        let kept = json!({ "at": 1_000.0, "asked": fragment(), "from": PAGE }).to_string();
        assert_eq!(kept_in(Some(&kept), 1_000.0), Kept::Changed);
        // What `boot.js` keeps of one that came by a move within the page.
        let kept = json!({ "at": 1_000.0, "changed": true }).to_string();
        assert_eq!(kept_in(Some(&kept), 1_000.0), Kept::Changed);
        // From where it came is compared with Central's word, and kept as it was said.
        let kept = json!({ "at": 1_000.0, "asked": fragment(), "mark": mark() }).to_string();
        let asked = read(&fragment()).unwrap();
        assert_eq!(
            kept_in(Some(&kept), 1_000.0),
            Kept::Asked(asked, String::new())
        );
    }
}
