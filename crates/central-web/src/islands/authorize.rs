//! The consent to a browser's sign-in at a gateway (`docs/accounts/pairing.md`
//! §"Signing in at a gateway from the browser"). A gateway's page sent this browser
//! here with its origin, a challenge and a state in the address's fragment, which
//! `boot.js` took out of the address before anything else ran. The person signs in
//! where the password belongs, sees which gateway asks, as Central has it, and what
//! it learns, and presses Continue; the browser then goes to the address Central
//! answered, with a code no one but that gateway can use.
//!
//! Nothing of the request is ever shown or gone to: what stands on the page and where
//! it leads come from Central's answers. A request that is not exactly what a gateway's
//! page sends is refused without a way on.

use central_api::Token;
use central_api::terms::{TermsDocument, TermsSubject, TermsVersion, digest};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::auth::{Problem, problem_text, terms_details, terms_due};
use super::central::{Failure, call};
use super::chat::glyph;
use super::{focus, session};
use crate::words::{self, Lang};

/// Presses on Continue count only once the page has stood in front of the person for
/// this long: after it appeared, became visible or got the focus back. A page that
/// slips another window under a click gains nothing by it.
const SETTLE_MS: u32 = 600;
/// How long a request is good for, as the gateway's page keeps its own half.
#[cfg(any(target_arch = "wasm32", test))]
const REQUEST_MS: f64 = 600_000.0;
/// A play session ends this long after the password was typed here.
const PROOF_SECS: i64 = 12 * 3_600;
/// Until 31 January 2027, 00:00 UTC, a service worker of the website as it was before
/// this page was left to the network may still answer it, once for each browser. Some
/// browsers then say `same-origin`, whatever page led here.
const OLD_WORKER_UNTIL: i64 = 1_801_353_600;
/// Less than this left of it, and the page asks for the password first: a game should
/// not end in its middle.
const SHORT_SECS: i64 = 3_600;

/// What a gateway's page asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    /// The gateway's origin as the page wrote it, for Central to find or refuse.
    gateway: String,
    challenge: Vec<u8>,
    /// The page's own, which comes back to it unread.
    state: String,
    /// Which site sent the browser here, in the browser's own word (`Sec-Fetch-Site`), or
    /// nothing if it said nothing.
    came: String,
    /// The origin of the page that named itself as it sent the browser here (`Referer`),
    /// or nothing.
    from: String,
}

impl Asked {
    /// Whether the browser came from the gateway at `origin`, as Central has it, as far as
    /// can be told at `now`. With `referrer` the gateway's page names itself, and it must
    /// be that one. A gateway under this site's own domain (`site`, its origin) has its page
    /// there too, so a browser that says anything says that one site led to the other. Of a
    /// gateway elsewhere its word tells nothing.
    fn came_from(&self, origin: &str, referrer: bool, site: &str, now: i64) -> bool {
        if referrer && self.from != origin {
            return false;
        }
        let under = || {
            let ((scheme, host), (own, domain)) =
                (origin.split_once("://")?, site.split_once("://")?);
            let name = |host: &str| host.split(':').next().unwrap_or(host).to_owned();
            let (host, domain) = (name(host), name(domain));
            Some(scheme == own && (host == domain || host.ends_with(&format!(".{domain}"))))
        };
        !under().unwrap_or(false)
            || match self.came.as_str() {
                "" | "same-site" => true,
                "same-origin" => now < OLD_WORKER_UNTIL,
                _ => false,
            }
    }
}

/// 64 lowercase hex digits.
#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `text` with its `%XX` read, if it is one whole run of printable ASCII.
#[cfg(any(target_arch = "wasm32", test))]
fn decoded(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        let byte = if byte == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
        } else {
            byte
        };
        if !byte.is_ascii_graphic() {
            return None;
        }
        out.push(char::from(byte));
    }
    Some(out)
}

/// The fields `names` of a fragment, `#name=value&…`: exactly these, each once, in any
/// order.
#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn fields<'a>(fragment: &'a str, names: [&str; 3]) -> Option<[&'a str; 3]> {
    let mut found = [None; 3];
    for field in fragment.strip_prefix('#')?.split('&') {
        let (name, value) = field.split_once('=')?;
        let at = names.iter().position(|known| *known == name)?;
        if found[at].replace(value).is_some() {
            return None;
        }
    }
    let [Some(first), Some(second), Some(third)] = found else {
        return None;
    };
    Some([first, second, third])
}

/// The request in a fragment, `#gateway=…&challenge=…&state=…`: exactly these three, each
/// once, in any order. Any other field, a missing or a repeated one is no request. `came`
/// and `from` are what the browser said beside it.
#[cfg(any(target_arch = "wasm32", test))]
fn read(fragment: &str, came: &str, from: &str) -> Option<Asked> {
    let [gateway, challenge, state] = fields(fragment, ["gateway", "challenge", "state"])?;
    let gateway = decoded(gateway)?;
    if gateway.is_empty() || gateway.len() > 256 || !hex64(challenge) || !hex64(state) {
        return None;
    }
    Some(Asked {
        gateway,
        challenge: Token::from_hex(challenge).ok()?.to_secret_bytes().to_vec(),
        state: state.to_owned(),
        came: came.to_owned(),
        from: from.to_owned(),
    })
}

/// Whether an origin of Central's is one a browser may be sent to with a code: `https`, or
/// this machine in a development run.
pub(super) fn secure(origin: &str) -> bool {
    ["https://", "http://127.0.0.1:", "http://[::1]:"]
        .iter()
        .any(|start| origin.starts_with(start))
}

/// Where the browser goes: Central's address, which must be the gateway it named and its
/// page, with the code and the state in the fragment.
fn onward(origin: &str, return_to: &str, code: &Token, state: &str) -> Option<String> {
    (secure(origin) && return_to.strip_prefix(origin) == Some("/play/"))
        .then(|| format!("{return_to}#code={}&state={state}", code.hex().as_str()))
}

/// What this tab holds of a request.
#[cfg_attr(
    not(any(target_arch = "wasm32", test)),
    expect(dead_code, reason = "read in the browser")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Held<T> {
    Nothing,
    /// Something in its place: not a request, one too old, or the note that something came
    /// this page was not opened with (`boot.ts`).
    Broken,
    Asked(T),
}

/// What `boot.js` kept, `{"at":…,"asked":"#…","from":"https://…","came":"…"}` or
/// `{"at":…,"changed":true}`, as it stands at `now` (milliseconds): its fragment with
/// `came` and `from`, read by `read`.
#[cfg(any(target_arch = "wasm32", test))]
pub(super) fn held_in<T>(
    kept: Option<&str>,
    now: f64,
    read: impl FnOnce(&str, &str, &str) -> Option<T>,
) -> Held<T> {
    let Some(kept) = kept else {
        return Held::Nothing;
    };
    let Ok(kept) = serde_json::from_str::<serde_json::Value>(kept) else {
        return Held::Broken;
    };
    let at = kept.get("at").and_then(serde_json::Value::as_f64);
    let text = |name| kept.get(name).and_then(serde_json::Value::as_str);
    let beside = |name| text(name).unwrap_or_default();
    let asked = text("asked").and_then(|asked| read(asked, beside("came"), beside("from")));
    match (at, asked) {
        (Some(at), Some(asked)) if (0.0..REQUEST_MS).contains(&(now - at)) => Held::Asked(asked),
        _ => Held::Broken,
    }
}

/// The key `boot.js` keeps a request under, for this tab.
const REQUEST: &str = "baylee-authorize";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<leptos::web_sys::Storage> {
    leptos::web_sys::window()?.session_storage().ok().flatten()
}

/// What this tab holds under `key`.
#[cfg(target_arch = "wasm32")]
pub(super) fn noted_under(key: &str) -> Option<String> {
    storage()?.get_item(key).ok()?
}

/// On the server nothing is held.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const fn noted_under(_key: &str) -> Option<String> {
    None
}

/// Keeps `value` for this tab under `key`, where the browser keeps anything.
pub(super) fn note_under(key: &str, value: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = storage() {
        let _ = storage.set_item(key, value);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (key, value);
}

/// Forgets what this tab holds under `key`.
pub(super) fn forget_under(key: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(storage) = storage() {
        let _ = storage.remove_item(key);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = key;
}

#[cfg(target_arch = "wasm32")]
fn held() -> Held<Asked> {
    held_in(noted_under(REQUEST).as_deref(), js_sys::Date::now(), read)
}

/// On the server there is no request.
#[cfg(not(target_arch = "wasm32"))]
const fn held() -> Held<Asked> {
    Held::Nothing
}

/// This site's origin, as the browser has it.
#[cfg(target_arch = "wasm32")]
fn site() -> String {
    leptos::web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
const fn site() -> String {
    String::new()
}

/// The request is answered, one way or the other.
fn forget() {
    forget_under(REQUEST);
}

/// Leaves for `address`, which takes this page's place in the history: Back from the
/// game never leads to a consent that was given.
pub(super) fn leave(address: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = leptos::web_sys::window() {
        let _ = window.location().replace(address);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = address;
}

#[cfg(target_arch = "wasm32")]
fn now_secs() -> i64 {
    i64::try_from(super::pow::now_ms() / 1_000).unwrap_or(i64::MAX)
}
#[cfg(not(target_arch = "wasm32"))]
const fn now_secs() -> i64 {
    0
}

/// Whether the page is the one the person sees.
#[cfg(target_arch = "wasm32")]
fn visible() -> bool {
    js_sys::Reflect::get(
        &document(),
        &wasm_bindgen::JsValue::from_str("visibilityState"),
    )
    .ok()
    .and_then(|state| state.as_string())
    .is_some_and(|state| state == "visible")
}
#[cfg(not(target_arch = "wasm32"))]
const fn visible() -> bool {
    true
}

/// The gateway and the account, both as Central has them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Consent {
    asked: Asked,
    origin: String,
    name: String,
    official: bool,
    handle: Option<String>,
    /// When the play session ends at the latest, Unix seconds.
    until: i64,
}

impl Consent {
    /// The address without its scheme: what the person compares.
    fn host(&self) -> String {
        self.origin
            .split_once("://")
            .map_or(self.origin.as_str(), |(_, host)| host)
            .to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Loading,
    /// This Central does not sign browsers in at gateways.
    Off,
    /// The page was opened without a request.
    Nothing,
    Broken,
    /// The browser did not come from the gateway's page.
    Changed,
    Refused,
    SignIn,
    /// The password was typed too long ago.
    Again,
    /// Central's own terms.
    Central(TermsDocument),
    /// The gateway's.
    Gateway(Consent, TermsDocument),
    Consent(Consent),
    Going,
    Cancelled,
    Failed(Problem),
}

/// Where the request stands: each thing that is still to do comes before the next, and
/// the question comes last.
async fn stand() -> Step {
    let asked = match held() {
        Held::Asked(asked) => Some(asked),
        Held::Nothing => None,
        Held::Broken => {
            forget();
            return Step::Broken;
        }
    };
    match call(&Request::WebPlayServed {}).await {
        Ok(Response::Done) => {}
        Ok(_) | Err(Failure::Rejected) => {
            forget();
            return Step::Off;
        }
        Err(failure) => return Step::Failed(Problem::outside_sign_in(failure)),
    }
    let Some(asked) = asked else {
        return Step::Nothing;
    };
    if session::login_stamp().is_none() {
        return Step::SignIn;
    }
    let (handle, until) = match call(&Request::AccountSummary).await {
        Ok(Response::AccountSummary {
            display_name,
            tag,
            signed_in_at,
            ..
        }) => {
            session::note_name(display_name.as_deref(), tag);
            (
                display_name
                    .zip(tag)
                    .map(|(name, tag)| central_api::profile::handle(&name, tag)),
                signed_in_at.saturating_add(PROOF_SECS),
            )
        }
        Ok(_) => return Step::Failed(Problem::Failed),
        Err(Failure::Rejected) => {
            session::forget();
            return Step::SignIn;
        }
        Err(failure) => return Step::Failed(Problem::outside_sign_in(failure)),
    };
    if until.saturating_sub(now_secs()) < SHORT_SECS {
        return Step::Again;
    }
    match terms_due().await {
        Ok(None) => {}
        Ok(Some(document)) => return Step::Central(document),
        Err(problem) => return Step::Failed(problem),
    }
    let target = call(&Request::WebPlayTarget {
        gateway: asked.gateway.clone(),
    })
    .await;
    match target {
        Ok(Response::WebPlayTarget {
            origin,
            name,
            official,
            terms,
            referrer,
        }) => {
            if !asked.came_from(&origin, referrer, &site(), now_secs()) {
                forget();
                return Step::Changed;
            }
            let consent = Consent {
                asked,
                origin,
                name,
                official,
                handle,
                until,
            };
            match terms {
                None => Step::Consent(consent),
                // An acceptance names exactly what was shown.
                Some(document) if digest(&document.texts) == document.version.digest => {
                    Step::Gateway(consent, document)
                }
                Some(_) => Step::Failed(Problem::Failed),
            }
        }
        Ok(_) => Step::Failed(Problem::Failed),
        Err(Failure::Rejected) => {
            forget();
            Step::Refused
        }
        Err(failure) => Step::Failed(Problem::outside_sign_in(failure)),
    }
}

/// The code, and the way back with it: for the request the question named, and only while
/// this tab still holds that one.
async fn approve(consent: &Consent) -> Step {
    // The question may have stood here for longer than its request is good for.
    match held() {
        Held::Asked(asked) if asked == consent.asked => {}
        Held::Asked(_) | Held::Nothing | Held::Broken => {
            forget();
            return Step::Broken;
        }
    }
    let answer = call(&Request::WebPlayApprove {
        gateway: consent.asked.gateway.clone(),
        challenge: consent.asked.challenge.clone(),
    })
    .await;
    match answer {
        Ok(Response::WebPlayApproved {
            code, return_to, ..
        }) => {
            forget();
            let Some(address) = onward(&consent.origin, &return_to, &code, &consent.asked.state)
            else {
                return Step::Failed(Problem::Failed);
            };
            leave(&address);
            Step::Going
        }
        Ok(_) => Step::Failed(Problem::Failed),
        // The password is too old by now; or something changed since the question was
        // asked (new terms, a gateway closed, a sign-out elsewhere): asked anew.
        Err(Failure::Conflict) => Step::Again,
        Err(Failure::Forbidden | Failure::Rejected) => stand().await,
        Err(failure) => Step::Failed(Problem::outside_sign_in(failure)),
    }
}

/// A plain ending: a title, a sentence, and nothing that leads on.
pub(super) fn ending(title: &'static str, said: &'static str, more: Option<AnyView>) -> AnyView {
    view! {
        <section class="card step" aria-labelledby="authorize-step-title">
            <div class="step-head">
                <h2 id="authorize-step-title" tabindex="-1" data-step-focus>{title}</h2>
                <p class="step-lead">{said}</p>
            </div>
            {more}
        </section>
    }
    .into_any()
}

/// Terms to read to their end and accept: Central's own, or the gateway's, which
/// Central serves and somebody else wrote. `decline` is the way out; `accept` gets what the
/// person accepted, once they had read it to its end.
pub(super) fn terms_card(
    lang: Lang,
    heading: (String, &'static str),
    document: &TermsDocument,
    subject: TermsSubject,
    decline: Callback<()>,
    accept: Callback<Request>,
) -> AnyView {
    let own = subject == TermsSubject::Central;
    let (text, named, TermsVersion { version, digest }) = terms_details(lang, document, own);
    let read = RwSignal::new(false);
    let seen = RwSignal::new(0_u8);
    let pressed = RwSignal::new(false);
    let measure = move |shown: &leptos::web_sys::Element| {
        super::auth::measure_terms_scroll(
            seen,
            read,
            f64::from(shown.scroll_top()),
            f64::from(shown.client_height()),
            f64::from(shown.scroll_height()),
        );
    };
    let text_box = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(text_box) = text_box.get() {
            measure(&text_box);
        }
    });
    let accept = move |_| {
        if !read.get_untracked() {
            pressed.set(true);
            return;
        }
        accept.run(Request::AcceptTerms {
            subject: subject.clone(),
            version: version.clone(),
            digest,
        });
    };
    let (title, lead) = heading;
    view! {
        <section class="card step step-terms" aria-labelledby="authorize-step-title">
            <header class="step-head">
                <h2 id="authorize-step-title" tabindex="-1" data-step-focus>{title}</h2>
                <p class="step-version">{named}</p>
            </header>
            <p class="step-lead">{lead}</p>
            <div class="terms-box">
                <div class="terms-text prose" tabindex="0" role="region" aria-labelledby="authorize-step-title"
                    node_ref=text_box on:scroll=move |event| measure(&event_target::<leptos::web_sys::Element>(&event))>{text}</div>
                <p class="terms-seen" aria-hidden="true" data-seen=move || seen.get().to_string() data-read=move || read.get().then_some("")></p>
            </div>
            <p class="terms-hint" id="authorize-read-hint" role="status" class:asked=move || pressed.get() && !read.get()>
                {move || if read.get() { words::terms_read_done(lang) } else { words::terms_read_hint(lang) }}
            </p>
            <div class="step-actions two">
                <button type="button" class="button quiet" on:click=move |_| decline.run(())>{words::authorize_terms_decline(lang)}</button>
                <button type="button" class="button primary step-go" aria-describedby="authorize-read-hint"
                    aria-disabled=move || if read.get() { "false" } else { "true" } on:click=accept>
                    {glyph::glyph(glyph::SHIELD_CHECK)}
                    <span>{words::terms_accept(lang)}</span>
                </button>
            </div>
        </section>
    }
    .into_any()
}

fn cancel(step: RwSignal<Step>) {
    forget();
    step.set(Step::Cancelled);
}

/// Whether presses count: false until the page has settled ([`SETTLE_MS`]), and false
/// again whenever it comes back into view or gets the focus.
pub(super) fn settled() -> RwSignal<bool> {
    let armed = RwSignal::new(false);
    let round = StoredValue::new(0_u32);
    let settle = move || {
        armed.set(false);
        round.update_value(|round| *round = round.wrapping_add(1));
        let mine = round.get_value();
        leptos::task::spawn_local(async move {
            super::pow::wait(SETTLE_MS).await;
            // Gone with its page, or another round began meanwhile.
            if round.try_get_value() == Some(mine) && visible() {
                armed.set(true);
            }
        });
    };
    Effect::new(move |_| {
        settle();
        // `visibilitychange` happens at the document and bubbles to the window.
        for event in ["focus", "pageshow", "visibilitychange"] {
            let listener = window_event_listener_untyped(event, move |_| settle());
            on_cleanup(move || listener.remove());
        }
    });
    armed
}

fn consent_card(lang: Lang, step: RwSignal<Step>, consent: &Consent) -> AnyView {
    let armed = settled();
    let host = consent.host();
    let official = consent
        .official
        .then(|| view! { <span class="pill accent">{words::authorize_official(lang)}</span> });
    let who = consent.handle.clone().map_or_else(
        || words::authorize_unnamed(lang).into_any(),
        |handle| view! { <bdi translate="no">{handle}</bdi> }.into_any(),
    );
    let until = super::time::format_datetime_local(lang, consent.until);
    let asked = consent.clone();
    let go = move |_| {
        if !armed.get_untracked() {
            return;
        }
        let consent = asked.clone();
        step.set(Step::Loading);
        leptos::task::spawn_local(async move { step.set(approve(&consent).await) });
    };
    view! {
        <section class="card step authorize-card" aria-labelledby="authorize-step-title">
            <header class="step-head">
                <h2 id="authorize-step-title" tabindex="-1" data-step-focus>{words::authorize_consent_title(lang, &host)}</h2>
                <p class="step-lead">{words::authorize_consent_lead(lang)}</p>
            </header>
            <dl class="facts">
                <dt>{words::authorize_address(lang)}</dt>
                <dd><code translate="no">{consent.origin.clone()}</code> {official}</dd>
                <dt>{words::authorize_name(lang)}</dt>
                <dd><bdi translate="no">{consent.name.clone()}</bdi></dd>
                <dt>{words::authorize_as(lang)}</dt>
                <dd>{who}</dd>
                <dt>{words::authorize_learns(lang)}</dt>
                <dd>{words::authorize_learns_what(lang)}</dd>
                <dt>{words::authorize_until(lang)}</dt>
                <dd>{until}</dd>
            </dl>
            <p class="notice" id="authorize-password">{words::authorize_password(lang)}</p>
            <div class="step-actions two">
                <button type="button" class="button quiet" on:click=move |_| cancel(step)>{words::authorize_cancel(lang)}</button>
                <button type="button" class="button primary step-go" id="authorize-go" aria-describedby="authorize-password"
                    aria-disabled=move || if armed.get() { "false" } else { "true" } on:click=go>
                    <span>{words::authorize_continue(lang)}</span>
                </button>
            </div>
        </section>
    }
    .into_any()
}

/// The endings without a way on: each a title and a sentence.
fn over(lang: Lang, step: &Step) -> AnyView {
    let (title, said) = match step {
        Step::Off => (words::authorize_off_title(lang), words::authorize_off(lang)),
        Step::Nothing => (
            words::authorize_none_title(lang),
            words::authorize_none(lang),
        ),
        Step::Changed => (words::page_changed_title(lang), words::page_changed(lang)),
        Step::Refused => (
            words::authorize_refused_title(lang),
            words::authorize_refused(lang),
        ),
        Step::Cancelled => (
            words::authorize_cancelled_title(lang),
            words::authorize_cancelled(lang),
        ),
        _ => (words::authorize_bad_title(lang), words::authorize_bad(lang)),
    };
    ending(title, said, None)
}

/// Nobody is signed in: to the site's own sign-in, or a new account, and back here.
/// What the gateway's page asked stays in this tab meanwhile, and in no address.
fn to_sign_in(lang: Lang) -> AnyView {
    let to = |page: &str| format!("/{0}/{page}?next=/{0}/authorize", lang.code());
    let more = view! {
        <div class="step-actions two">
            <a class="button quiet" href=to("register")>{words::authorize_register(lang)}</a>
            <a class="button primary step-go" href=to("signin")>{words::signin_submit(lang)}</a>
        </div>
    };
    ending(
        words::authorize_signin_title(lang),
        words::authorize_signin(lang),
        Some(more.into_any()),
    )
}

pub(super) fn failed(lang: Lang, problem: Problem, again: Callback<()>) -> AnyView {
    let more = view! {
        <div class="step-actions">
            <button type="button" class="button primary step-go" on:click=move |_| again.run(())>
                {glyph::glyph(glyph::REFRESH_CW)}
                <span>{words::error_again(lang)}</span>
            </button>
        </div>
    };
    ending(
        words::signin_failed_title(lang),
        problem_text(lang, problem),
        Some(more.into_any()),
    )
}

pub(super) fn working(said: &'static str) -> AnyView {
    view! {
        <div class="working-step">
            <p class="working" role="status" tabindex="-1" data-step-focus>{said}</p>
        </div>
    }
    .into_any()
}

/// The page's one island: where the request stands, and what is to do next.
#[island]
pub fn Authorize(lang: Lang, worker: String) -> impl IntoView {
    let step = RwSignal::new(Step::Loading);
    let load = move || {
        leptos::task::spawn_local(async move { step.set(stand().await) });
    };
    Effect::new(move |_| {
        load();
        // Another tab signed in or out: the question is for whoever is signed in now.
        session::on_change(move || {
            if !matches!(step.get_untracked(), Step::Going | Step::Cancelled) {
                step.set(Step::Loading);
                load();
            }
        });
    });
    Effect::new(move |shown: Option<()>| {
        step.track();
        if shown.is_some() {
            focus::after_render("#authorize-steps [data-step-focus]");
        }
    });
    let again = Callback::new(move |()| {
        step.set(Step::Loading);
        load();
    });
    let decline = Callback::new(move |()| cancel(step));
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
            Step::Going => working(words::authorize_going(lang)),
            Step::SignIn => to_sign_in(lang),
            Step::Again => view! {
                <section class="card step" aria-label=words::signin_title(lang)>
                    {super::account::reauth(lang, worker.clone(), again)}
                </section>
            }
            .into_any(),
            Step::Central(document) => terms_card(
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
            Step::Gateway(consent, document) => terms_card(
                lang,
                (
                    words::authorize_terms_title(lang, &consent.host()),
                    words::authorize_terms_lead(lang),
                ),
                document,
                TermsSubject::Gateway {
                    origin: consent.origin.clone(),
                },
                decline,
                accept,
            ),
            Step::Consent(consent) => consent_card(lang, step, consent),
            Step::Failed(problem) => failed(lang, *problem, again),
            Step::Off
            | Step::Nothing
            | Step::Broken
            | Step::Changed
            | Step::Refused
            | Step::Cancelled => over(lang, &now),
        }
    };
    view! { <div id="authorize-steps" class="steps">{steps}</div> }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digits(digit: char) -> String {
        digit.to_string().repeat(64)
    }

    fn fragment() -> String {
        format!(
            "#gateway=https://gateway.example&challenge={}&state={}",
            digits('1'),
            digits('2')
        )
    }

    #[test]
    fn a_request_is_exactly_its_three_fields() {
        let asked = read(&fragment(), "same-site", "https://gateway.example")
            .expect("what a gateway's page sends");
        assert_eq!(asked.came, "same-site");
        assert_eq!(asked.from, "https://gateway.example");
        assert_eq!(asked.gateway, "https://gateway.example");
        assert_eq!(asked.challenge, [0x11; 32]);
        assert_eq!(asked.state, digits('2'));
        // As `encodeURIComponent` and `URLSearchParams` write an origin, and in any order.
        let encoded = format!(
            "#state={}&challenge={}&gateway=https%3A%2F%2Fgateway.example",
            digits('2'),
            digits('1')
        );
        assert_eq!(
            read(&encoded, "same-site", "https://gateway.example"),
            Some(asked)
        );
        let good = fragment();
        for bad in [
            String::new(),
            "#".into(),
            good.trim_start_matches('#').to_owned(),
            good.replace("&state=", "&State="),
            format!("{good}&return_to=https://evil.example"),
            format!("{good}&"),
            format!("{good}&state={}", digits('2')),
            format!("{good}&gateway=https://evil.example"),
            good.replace(&format!("&state={}", digits('2')), ""),
            good.replace(&digits('2'), &digits('A')),
            good.replace(&digits('2'), &digits('2')[1..]),
            good.replace(&digits('1'), &format!("{}0", digits('1'))),
            good.replace("https://gateway.example", ""),
            good.replace("gateway.example", "gateway.exam%70le%0a"),
            good.replace("gateway.example", "gateway.example%"),
            good.replace("gateway.example", "g\u{e4}teway.example"),
            good.replace("gateway.example", &"a".repeat(300)),
        ] {
            assert_eq!(read(&bad, "", ""), None, "{bad}");
        }
    }

    #[test]
    fn the_tab_holds_a_request_for_ten_minutes() {
        let kept =
            |at: f64, asked: &str| serde_json::json!({ "at": at, "asked": asked }).to_string();
        assert_eq!(held_in(None, 0.0, read), Held::Nothing);
        let good = kept(1_000.0, &fragment());
        assert!(matches!(
            held_in(Some(&good), 1_000.0, read),
            Held::Asked(_)
        ));
        assert!(matches!(
            held_in(Some(&good), 1_000.0 + REQUEST_MS - 1.0, read),
            Held::Asked(_)
        ));
        // with what the browser said beside it
        let beside = serde_json::json!({ "at": 0, "asked": fragment(), "came": "none", "from": "https://a.example" });
        let Held::Asked(asked) = held_in(Some(&beside.to_string()), 0.0, read) else {
            panic!("a request");
        };
        assert_eq!(
            (asked.came.as_str(), asked.from.as_str()),
            ("none", "https://a.example")
        );
        for (text, now) in [
            (good.clone(), 1_000.0 + REQUEST_MS),
            // a clock set back
            (good.clone(), 999.0),
            (kept(1_000.0, "#"), 1_000.0),
            ("{}".to_owned(), 0.0),
            ("not json".to_owned(), 0.0),
            (serde_json::json!({ "asked": fragment() }).to_string(), 0.0),
            // what came was not what the page was opened with
            (
                serde_json::json!({ "at": 1_000.0, "changed": true }).to_string(),
                1_000.0,
            ),
        ] {
            assert_eq!(
                held_in(Some(&text), now, read),
                Held::Broken,
                "{text} {now}"
            );
        }
    }

    /// A gateway under this site's domain has its page there, and the browser says so. Of
    /// one elsewhere, and from a browser that says nothing, there is nothing to learn.
    #[test]
    fn a_gateway_of_this_site_is_asked_for_by_a_page_of_this_site() {
        let at = |came: &str, origin, site, now| {
            let asked = read(&fragment(), came, "").unwrap();
            asked.came_from(origin, false, site, now)
        };
        let came_from = |came: &str, origin, site| at(came, origin, site, OLD_WORKER_UNTIL);
        let site = "https://site.example";
        for own in ["https://gateway.site.example", "https://site.example"] {
            for came in ["same-site", ""] {
                assert!(came_from(came, own, site), "{own} {came}");
            }
            for came in ["same-origin", "cross-site", "none", "same-site "] {
                assert!(!came_from(came, own, site), "{own} {came}");
            }
            // an old worker may still have answered
            assert!(at("same-origin", own, site, OLD_WORKER_UNTIL - 1));
            assert!(!at("none", own, site, OLD_WORKER_UNTIL - 1));
        }
        for elsewhere in [
            "https://gateway.example",
            "https://notsite.example",
            "https://site.example.gateway.example",
            // another scheme is another site
            "http://gateway.site.example",
        ] {
            for came in ["same-origin", "cross-site", "none", ""] {
                assert!(came_from(came, elsewhere, site), "{elsewhere} {came}");
            }
        }
        // A development run: another port of this machine is the same site.
        let (gateway, local) = ("http://127.0.0.1:28766", "http://127.0.0.1:28794");
        assert!(came_from("same-site", gateway, local));
        assert!(!came_from("cross-site", gateway, local));
    }

    /// A gateway whose page names itself is asked for by that page alone; of another's
    /// page the name says nothing, whether it is there or not.
    #[test]
    fn a_page_that_names_itself_is_the_gateway_s_own() {
        let site = "https://site.example";
        for own in ["https://gateway.site.example", "https://gateway.example"] {
            let came_from = |from: &str, referrer| {
                let asked = read(&fragment(), "same-site", from).unwrap();
                asked.came_from(own, referrer, site, 0)
            };
            assert!(came_from(own, true));
            for from in [
                "",
                site,
                "https://other.example",
                "http://gateway.example",
                "https://gateway.example.other.example",
                "https://gateway.example/",
            ] {
                assert!(!came_from(from, true), "{own} {from}");
                assert!(came_from(from, false), "{own} {from}");
            }
        }
        // the page's name does not stand in for the site the browser came from
        let asked = read(&fragment(), "none", "https://gateway.site.example").unwrap();
        assert!(!asked.came_from("https://gateway.site.example", true, site, 0));
    }

    /// The browser only ever goes to the page of the gateway Central named.
    #[test]
    fn the_way_on_is_central_s_address_and_no_other() {
        let code = Token::from_hex(&digits('3')).unwrap();
        let state = digits('2');
        let origin = "https://gateway.example";
        assert_eq!(
            onward(origin, "https://gateway.example/play/", &code, &state),
            Some(format!(
                "https://gateway.example/play/#code={}&state={state}",
                digits('3')
            ))
        );
        for (origin, return_to) in [
            (origin, "https://gateway.example/play"),
            (origin, "https://gateway.example/play/../"),
            (origin, "https://gateway.example.evil.example/play/"),
            (origin, "https://evil.example/play/"),
            (origin, "//gateway.example/play/"),
            ("http://gateway.example", "http://gateway.example/play/"),
            ("javascript:alert(1)//", "javascript:alert(1)///play/"),
            (
                "http://127.0.0.1.evil.example",
                "http://127.0.0.1.evil.example/play/",
            ),
        ] {
            assert_eq!(
                onward(origin, return_to, &code, &state),
                None,
                "{return_to}"
            );
        }
        // A development run on this machine.
        assert!(
            onward(
                "http://127.0.0.1:5173",
                "http://127.0.0.1:5173/play/",
                &code,
                &state
            )
            .is_some()
        );
    }

    #[test]
    fn the_title_names_the_address_and_never_the_name_a_gateway_gave_itself() {
        let consent = Consent {
            asked: read(&fragment(), "", "").unwrap(),
            origin: "https://gateway.example:8443".into(),
            name: "gateway.baylee.app".into(),
            official: false,
            handle: None,
            until: 0,
        };
        assert_eq!(consent.host(), "gateway.example:8443");
    }
}
