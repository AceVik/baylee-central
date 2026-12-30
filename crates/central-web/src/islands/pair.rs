//! Browser→client pairing (`docs/accounts/pairing.md` §"Pairing", Baylee
//! `baylee:docs/proposals/deep-links.md` §"Pairing, browser → client"): when a
//! signed-in visitor clicks "Open in Baylee" for a gateway, this dialog
//! unlocks the master key inside the crypto Worker, starts a one-time pairing
//! carrying the target gateway origin (`baylee://pair?h=<h>&s=<s>&origin=...`),
//! verifies the client's claim MAC, shows the `XXX-XXX` comparison code, and
//! seals the master key (HPKE PSK mode) upon approval.
//!
//! No raw bearer token ever appears in a URL, and the master key never leaves
//! the crypto Worker's WebAssembly memory.

use std::fmt::Write as _;
use std::rc::Rc;

use central_api::Token;
use central_api::wire::{Discovery, Request, Response};
use leptos::prelude::*;
use serde_json::json;

use super::auth::{Problem, problem_text};
use super::b64;
use super::central::{Failure, call, uuid_v7};
use super::chat::glyph::{self, glyph};
use super::crypto::{Crypto, field_bytes};
use super::{field, session};
use crate::words::{self, Lang};

/// Maximum `PairStatus` polls before giving up (5 minutes at 1 poll/second).
const MAX_POLLS: usize = 300;
/// Polling cadence for `PairStatus`, matching Central's per-address budget.
const POLL_MS: i32 = 1_000;

/// Percent-encodes a gateway origin for `baylee://` links, leaving RFC 3986
/// unreserved ASCII characters untouched.
pub(super) fn percent_encode_origin(origin: &str) -> String {
    let mut out = String::with_capacity(origin.len() + 16);
    for byte in origin.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The plain gateway link (`baylee://gateway/add?origin=...`) used when logged
/// out on the website or as a manual fallback when already signed in inside
/// the desktop client.
#[must_use]
pub(super) fn gateway_add_deeplink(origin: &str) -> String {
    format!(
        "baylee://gateway/add?origin={}",
        percent_encode_origin(origin)
    )
}

/// The pairing deep link (`baylee://pair?h=<handle>&s=<secret>[&origin=...]`),
/// matching `baylee-client-core::deeplink::read`: `h` and `s` are 43 chars of
/// unpadded URL-safe base64, optionally followed by `&origin=<percent-encoded>`.
#[must_use]
pub(super) fn pair_deeplink(handle: &[u8; 32], secret: &[u8; 32], origin: Option<&str>) -> String {
    let h = b64::encode_url(handle);
    let s = b64::encode_url(secret);
    match origin.filter(|value| !value.is_empty()) {
        Some(url) => format!(
            "baylee://pair?h={h}&s={s}&origin={}",
            percent_encode_origin(url)
        ),
        None => format!("baylee://pair?h={h}&s={s}"),
    }
}

pub(super) fn dup_token(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

struct Claimed {
    handle: Token,
    expires_at: i64,
    public_key: Vec<u8>,
    challenge: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
enum Stage {
    Loading,
    Unlock { username: String, who: String },
    Starting,
    Waiting { pair_url: String },
    Approve { code: String, who: String },
    Approving,
    Done,
    Failed(&'static str),
}

#[cfg(target_arch = "wasm32")]
async fn pause_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[cfg(not(target_arch = "wasm32"))]
fn pause_ms(_ms: i32) -> std::future::Ready<()> {
    std::future::ready(())
}

fn who_label(username: &str, display_name: Option<&str>, tag: Option<u32>) -> String {
    match (display_name, tag) {
        (Some(name), Some(tag)) if !name.trim().is_empty() => {
            format!("{} ({username})", central_api::profile::handle(name, tag))
        }
        _ => username.to_owned(),
    }
}

/// Interactive browser→client pairing flow for a target gateway `origin`.
/// Reusable inside both the `<PairClient>` modal island (on `/` and `/gateways`)
/// and the owner gateways console (`/{lang}/account/gateways`).
#[allow(clippy::too_many_lines)]
pub(super) fn panel(
    lang: Lang,
    worker: String,
    origin: RwSignal<Option<String>>,
    on_close: Callback<()>,
) -> AnyView {
    let stage = RwSignal::new(Stage::Loading);
    let password = RwSignal::new(String::new());
    let inline_error = RwSignal::new(None::<&'static str>);
    let generation = RwSignal::new(0_u64);
    let active_worker = StoredValue::new_local(None::<Rc<Crypto>>);
    let active_handle = StoredValue::new_local(None::<Token>);
    let active_claim = StoredValue::new_local(None::<Claimed>);
    let active_who = StoredValue::new_local(String::new());

    let cleanup = Callback::new(move |cancel_remote: bool| {
        generation.update(|g| *g = g.wrapping_add(1));
        if let Some(crypto) = active_worker.get_value() {
            crypto.end();
        }
        active_worker.set_value(None);
        active_claim.set_value(None);
        if let Some(handle) = active_handle.try_update_value(Option::take).flatten()
            && cancel_remote
        {
            leptos::task::spawn_local(async move {
                let _ = call(&Request::PairCancel { handle }).await;
            });
        }
    });
    on_cleanup(move || cleanup.run(true));

    // Whenever the target origin changes, reset and load the signed-in account.
    Effect::new(move |_| {
        let target = origin.get();
        cleanup.run(true);
        password.set(String::new());
        inline_error.set(None);
        let Some(target_origin) = target else {
            stage.set(Stage::Loading);
            return;
        };
        let mine = generation.get_untracked();
        stage.set(Stage::Loading);
        leptos::task::spawn_local(async move {
            match call(&Request::AccountSummary).await {
                Ok(Response::AccountSummary {
                    username,
                    display_name,
                    tag,
                    ..
                }) => {
                    if generation.get_untracked() != mine {
                        return;
                    }
                    let who = who_label(&username, display_name.as_deref(), tag);
                    active_who.set_value(who.clone());
                    stage.set(Stage::Unlock { username, who });
                }
                Err(Failure::Rejected) => {
                    if generation.get_untracked() != mine {
                        return;
                    }
                    // Session expired: fall back cleanly to the plain gateway link.
                    session::forget();
                    session::open(&gateway_add_deeplink(&target_origin));
                    on_close.run(());
                }
                Err(failure) => {
                    if generation.get_untracked() != mine {
                        return;
                    }
                    stage.set(Stage::Failed(problem_text(
                        lang,
                        Problem::outside_sign_in(failure),
                    )));
                }
                Ok(_) => {
                    if generation.get_untracked() != mine {
                        return;
                    }
                    stage.set(Stage::Failed(problem_text(lang, Problem::Failed)));
                }
            }
        });
    });

    let start_pairing = Callback::new(move |username: String| {
        let Some(target_origin) = origin.get_untracked() else {
            return;
        };
        let secret_password = password.get_untracked();
        password.set(String::new());
        if secret_password.is_empty() {
            inline_error.set(Some(problem_text(lang, Problem::WrongLogin)));
            return;
        }
        inline_error.set(None);
        cleanup.run(true);
        let mine = generation.get_untracked();
        stage.set(Stage::Starting);
        let worker_url = worker.clone();
        leptos::task::spawn_local(async move {
            let Some(crypto) = Crypto::start(&worker_url).map(Rc::new) else {
                stage.set(Stage::Failed(problem_text(lang, Problem::Failed)));
                return;
            };
            active_worker.set_value(Some(Rc::clone(&crypto)));

            let started = begin_pairing(&crypto, &username, secret_password, &target_origin).await;
            if generation.get_untracked() != mine {
                crypto.end();
                return;
            }
            match started {
                Ok(started) => {
                    active_handle.set_value(Some(dup_token(&started.handle)));
                    session::open(&started.pair_url);
                    stage.set(Stage::Waiting {
                        pair_url: started.pair_url,
                    });
                    // Poll PairStatus until the client claims or the pairing ends.
                    for _ in 0..MAX_POLLS {
                        pause_ms(POLL_MS).await;
                        if generation.get_untracked() != mine {
                            return;
                        }
                        match call(&Request::PairStatus {
                            handle: dup_token(&started.handle),
                        })
                        .await
                        {
                            Ok(Response::Pending)
                            | Err(Failure::Network | Failure::Unavailable | Failure::Busy) => {}
                            Ok(Response::PairClaimed {
                                public_key,
                                challenge,
                                mac,
                            }) => {
                                let handle_bytes: Vec<u8> =
                                    started.handle.to_secret_bytes().to_vec();
                                if let Ok(reply) = crypto
                                    .ask(
                                        "pair_verify_claim",
                                        json!({
                                            "handle": handle_bytes,
                                            "public_key": public_key,
                                            "challenge": challenge,
                                            "mac": mac,
                                        }),
                                    )
                                    .await
                                {
                                    let Some(code) = reply
                                        .get("code")
                                        .and_then(serde_json::Value::as_str)
                                        .map(str::to_owned)
                                    else {
                                        cleanup.run(true);
                                        stage.set(Stage::Failed(words::gw_pair_mismatch(lang)));
                                        return;
                                    };
                                    if generation.get_untracked() != mine {
                                        return;
                                    }
                                    active_claim.set_value(Some(Claimed {
                                        handle: started.handle,
                                        expires_at: started.expires_at,
                                        public_key,
                                        challenge,
                                    }));
                                    stage.set(Stage::Approve {
                                        code,
                                        who: active_who.get_value(),
                                    });
                                    return;
                                }
                                cleanup.run(true);
                                stage.set(Stage::Failed(words::gw_pair_mismatch(lang)));
                                return;
                            }
                            Ok(_) | Err(_) => {
                                cleanup.run(false);
                                stage.set(Stage::Failed(words::gw_pair_expired(lang)));
                                return;
                            }
                        }
                    }
                    cleanup.run(true);
                    stage.set(Stage::Failed(words::gw_pair_expired(lang)));
                }
                Err(Problem::WrongLogin) => {
                    cleanup.run(false);
                    inline_error.set(Some(problem_text(lang, Problem::WrongLogin)));
                    stage.set(Stage::Unlock {
                        username,
                        who: active_who.get_value(),
                    });
                }
                Err(problem) => {
                    cleanup.run(false);
                    stage.set(Stage::Failed(problem_text(lang, problem)));
                }
            }
        });
    });

    let approve = Callback::new(move |()| {
        let Some(crypto) = active_worker.get_value() else {
            return;
        };
        let Some(claim) = active_claim.try_update_value(Option::take).flatten() else {
            return;
        };
        let mine = generation.get_untracked();
        stage.set(Stage::Approving);
        leptos::task::spawn_local(async move {
            let handle_bytes: Vec<u8> = claim.handle.to_secret_bytes().to_vec();
            let approved = crypto
                .ask(
                    "pair_approve",
                    json!({
                        "handle": handle_bytes,
                        "expires_at": claim.expires_at,
                        "public_key": claim.public_key,
                        "challenge": claim.challenge,
                    }),
                )
                .await;
            let Ok(reply) = approved else {
                cleanup.run(true);
                if generation.get_untracked() == mine {
                    stage.set(Stage::Failed(words::gw_pair_expired(lang)));
                }
                return;
            };
            let (Ok(sealed), Ok(proof)) = (
                field_bytes(&reply, "sealed", Some(80)),
                field_bytes(&reply, "proof", Some(32)),
            ) else {
                cleanup.run(true);
                if generation.get_untracked() == mine {
                    stage.set(Stage::Failed(problem_text(lang, Problem::Failed)));
                }
                return;
            };
            if let Ok(Response::Done) = call(&Request::PairApprove {
                handle: claim.handle,
                sealed,
                proof,
            })
            .await
            {
                // Approved: do not cancel on cleanup, wipe the Worker immediately.
                active_handle.set_value(None);
                crypto.end();
                active_worker.set_value(None);
                if generation.get_untracked() == mine {
                    stage.set(Stage::Done);
                }
            } else {
                cleanup.run(false);
                if generation.get_untracked() == mine {
                    stage.set(Stage::Failed(words::gw_pair_expired(lang)));
                }
            }
        });
    });

    view! {
        <div class="gw-pair-panel">
            {move || origin.get().map(|url| {
                view! {
                    <p class="gw-pair-origin">
                        <code class="address" translate="no">{url}</code>
                    </p>
                }
            })}
            {move || {
                let fallback_href = origin
                    .get()
                    .map_or_default(|url| gateway_add_deeplink(&url));
                match stage.get() {
                    Stage::Loading | Stage::Starting | Stage::Approving => view! {
                        <p class="meta" role="status">{words::account_loading(lang)}</p>
                    }
                    .into_any(),
                    Stage::Unlock { username, who } => {
                        let submit_name = username.clone();
                        let on_submit = move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            start_pairing.run(submit_name.clone());
                        };
                        view! {
                            <form class="form gw-pair-form" method="post" novalidate=true on:submit=on_submit>
                                <p class="meta"><bdi>{who}</bdi></p>
                                // for a password manager: whose password this is
                                <input type="text" autocomplete="username" readonly=true hidden=true value=username />
                                {field::password_box(
                                    lang,
                                    "gw-pair-password",
                                    words::signin_password(lang),
                                    "current-password",
                                    password,
                                    None,
                                    None,
                                    "1024",
                                )}
                                {move || inline_error.get().map(|text| {
                                    view! { <p class="error" role="alert">{text}</p> }
                                })}
                                <div class="gw-pair-actions">
                                    <button type="submit" class="button primary">
                                        {glyph(glyph::EXTERNAL_LINK)}
                                        <span>{words::gw_pair_start(lang)}</span>
                                    </button>
                                    <a
                                        class="button button-ghost"
                                        href=fallback_href
                                        on:click=move |_| on_close.run(())
                                    >
                                        <span>{words::gw_pair_fallback(lang)}</span>
                                    </a>
                                </div>
                            </form>
                        }
                        .into_any()
                    }
                    Stage::Waiting { pair_url } => {
                        let reopen_url = pair_url.clone();
                        view! {
                            <div class="gw-pair-status">
                                <p class="meta" role="status">{words::gw_pair_waiting(lang)}</p>
                                <div class="gw-pair-actions">
                                    <button
                                        type="button"
                                        class="button"
                                        on:click=move |_| session::open(&reopen_url)
                                    >
                                        {glyph(glyph::EXTERNAL_LINK)}
                                        <span>{words::gw_pair_reopen(lang)}</span>
                                    </button>
                                    <button
                                        type="button"
                                        class="button button-ghost"
                                        on:click=move |_| {
                                            cleanup.run(true);
                                            on_close.run(());
                                        }
                                    >
                                        <span>{words::picture_cancel(lang)}</span>
                                    </button>
                                </div>
                            </div>
                        }
                        .into_any()
                    }
                    Stage::Approve { code, who } => view! {
                        <div class="gw-pair-approve">
                            <p class="meta"><bdi>{who}</bdi></p>
                            <p class="gw-pair-code" translate="no">{code}</p>
                            <p class="small">{words::gw_pair_code_hint(lang)}</p>
                            <div class="gw-pair-actions">
                                <button
                                    type="button"
                                    class="button primary"
                                    on:click=move |_| approve.run(())
                                >
                                    {glyph(glyph::CHECK)}
                                    <span>{words::gw_pair_approve(lang)}</span>
                                </button>
                                <button
                                    type="button"
                                    class="button button-ghost"
                                    on:click=move |_| {
                                        cleanup.run(true);
                                        on_close.run(());
                                    }
                                >
                                    <span>{words::picture_cancel(lang)}</span>
                                </button>
                            </div>
                        </div>
                    }
                    .into_any(),
                    Stage::Done => view! {
                        <div class="gw-pair-done">
                            <p class="meta" role="status">{words::gw_pair_done(lang)}</p>
                            <div class="gw-pair-actions">
                                <button
                                    type="button"
                                    class="button"
                                    on:click=move |_| on_close.run(())
                                >
                                    <span>{words::dialog_close(lang)}</span>
                                </button>
                            </div>
                        </div>
                    }
                    .into_any(),
                    Stage::Failed(text) => view! {
                        <div class="gw-pair-failed">
                            <p class="error" role="alert">{text}</p>
                            <div class="gw-pair-actions">
                                <a
                                    class="button button-ghost"
                                    href=fallback_href
                                    on:click=move |_| on_close.run(())
                                >
                                    <span>{words::gw_pair_fallback(lang)}</span>
                                </a>
                                <button
                                    type="button"
                                    class="button"
                                    on:click=move |_| on_close.run(())
                                >
                                    <span>{words::dialog_close(lang)}</span>
                                </button>
                            </div>
                        </div>
                    }
                    .into_any(),
                }
            }}
        </div>
    }
    .into_any()
}

struct Started {
    handle: Token,
    expires_at: i64,
    pair_url: String,
}

/// The password on this website once more, which gives a fresh session here and leaves the
/// master key open in `crypto`, for one seal to one client. Central holds the account's key
/// check afterwards. Answers the seal's one-time secret, which goes to that client and never
/// to Central.
///
/// # Errors
/// What went wrong; `WrongLogin` for the name and the password alone.
pub(super) async fn unlock(
    crypto: &Crypto,
    username: &str,
    password: String,
) -> Result<[u8; 32], Problem> {
    let Response::Discovery { discovery } = call(&Request::Discover {
        username: username.to_owned(),
    })
    .await?
    else {
        return Err(Problem::Failed);
    };
    let identity = match discovery {
        Discovery::Central { identity } if uuid_v7(&identity.account) => identity,
        Discovery::Central { .. } => return Err(Problem::Failed),
        Discovery::Legacy => return Err(Problem::NotMoved),
    };
    let start = crypto
        .ask(
            "login_start",
            json!({ "password": password, "account": identity.account, "epoch": identity.epoch }),
        )
        .await?;
    drop(password);
    let message = field_bytes(&start, "message", Some(96))?;
    let Response::LoginChallenge {
        attempt,
        message: challenge,
    } = call(&Request::LoginStart { identity, message }).await?
    else {
        return Err(Problem::Failed);
    };
    let finish = crypto
        .ask("login_finish", json!({ "response": challenge }))
        .await?;
    let proof = field_bytes(&finish, "message", Some(64))?;
    let Response::BrowserSession {
        identity: signed,
        wrapped_master,
        expires_at: session_expires_at,
        ..
    } = call(&Request::LoginFinish {
        attempt,
        message: proof,
    })
    .await?
    else {
        return Err(Problem::Failed);
    };
    if signed.account != identity.account || signed.epoch != identity.epoch {
        return Err(Problem::Failed);
    }
    session::remember(session_expires_at);

    let unlocked = crypto
        .ask("pair_unlock", json!({ "wrapped_master": wrapped_master }))
        .await
        .map_err(Problem::outside_sign_in)?;
    let key_check =
        field_bytes(&unlocked, "key_check", Some(32)).map_err(Problem::outside_sign_in)?;
    let secret_vec =
        field_bytes(&unlocked, "secret", Some(32)).map_err(Problem::outside_sign_in)?;
    let secret: [u8; 32] = secret_vec.try_into().map_err(|_| Problem::Failed)?;

    // Ensure accounts.key_check is stored at Central (within the fresh 2-minute
    // proven_at window) before starting the pairing.
    if let Ok(Response::KeyCheck { set: false }) = call(&Request::KeyCheckStatus).await {
        match call(&Request::SetKeyCheck { check: key_check }).await {
            Ok(Response::Done) | Err(Failure::Conflict) => {}
            Err(failure) => return Err(Problem::outside_sign_in(failure)),
            Ok(_) => return Err(Problem::Failed),
        }
    }

    Ok(secret)
}

async fn begin_pairing(
    crypto: &Crypto,
    username: &str,
    password: String,
    target_origin: &str,
) -> Result<Started, Problem> {
    let secret = unlock(crypto, username, password).await?;
    let Response::PairStarted { handle, expires_at } = call(&Request::PairStart)
        .await
        .map_err(Problem::outside_sign_in)?
    else {
        return Err(Problem::Failed);
    };
    let handle_bytes: [u8; 32] = *handle.to_secret_bytes();
    let pair_url = pair_deeplink(&handle_bytes, &secret, Some(target_origin));
    Ok(Started {
        handle,
        expires_at,
        pair_url,
    })
}

/// Modal island rendered inside `#auth-pair` on public pages (`/` and
/// `/gateways`) for signed-in visitors clicking "Open in Baylee".
#[island]
pub fn PairClient(lang: Lang, worker: String) -> impl IntoView {
    let origin = RwSignal::new(None::<String>);

    #[cfg(target_arch = "wasm32")]
    {
        let read_dialog_origin = move || -> Option<String> {
            let dialog = web_sys::window()?
                .document()?
                .get_element_by_id("auth-pair")?;
            dialog
                .get_attribute("data-origin")
                .filter(|value| !value.is_empty())
        };
        // The dialog already carries the origin when its first opening is what
        // hydrates this island. It is picked up in an effect, which runs once
        // the island has taken over the server's markup: that markup was made
        // without an origin, and a view with one would not match it (the
        // hydration then panics, and the dialog says "Loading …" for ever).
        Effect::new(move |_| {
            if let Some(initial) = read_dialog_origin() {
                origin.set(Some(initial));
            }
        });
        let open_listener =
            leptos::prelude::window_event_listener_untyped("baylee:pair-open", move |_ev| {
                origin.set(read_dialog_origin());
            });
        let close_listener =
            leptos::prelude::window_event_listener_untyped("baylee:pair-close", move |_ev| {
                origin.set(None);
            });
        on_cleanup(move || {
            open_listener.remove();
            close_listener.remove();
        });
    }

    let on_close = Callback::new(move |()| {
        origin.set(None);
        #[cfg(target_arch = "wasm32")]
        if let Some(dialog) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("auth-pair"))
            && let Ok(close_fn) =
                js_sys::Reflect::get(&dialog, &wasm_bindgen::JsValue::from_str("close"))
            && let Some(func) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&close_fn)
        {
            let _ = func.call0(&dialog);
        }
    });

    panel(lang, worker, origin, on_close)
}

#[cfg(test)]
mod tests {
    use super::{gateway_add_deeplink, pair_deeplink, who_label};

    #[test]
    fn pair_deeplink_matches_client_format_with_and_without_origin() {
        let handle = [0xa5_u8; 32];
        let secret = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26, 27, 28, 0xff, 0xff, 31, 250,
        ];
        let bare = pair_deeplink(&handle, &secret, None);
        assert!(bare.starts_with("baylee://pair?h="));
        assert!(bare.contains("&s="));
        assert!(!bare.contains("&origin="));
        assert_eq!(bare.len(), "baylee://pair?h=&s=".len() + 43 + 43);

        let with_gw = pair_deeplink(&handle, &secret, Some("https://gateway.example.org"));
        assert_eq!(
            with_gw,
            format!("{bare}&origin=https%3A%2F%2Fgateway.example.org")
        );
        assert_eq!(
            gateway_add_deeplink("https://gateway.example.org"),
            "baylee://gateway/add?origin=https%3A%2F%2Fgateway.example.org"
        );
    }

    #[test]
    fn who_label_formats_handle_and_username() {
        assert_eq!(
            who_label("alice", Some("Alice"), Some(0x2a)),
            "Alice#002a (alice)"
        );
        assert_eq!(who_label("alice", None, Some(0x2a)), "alice");
        assert_eq!(who_label("alice", Some(" "), Some(0x2a)), "alice");
    }
}
