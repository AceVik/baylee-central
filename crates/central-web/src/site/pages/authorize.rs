//! The consent to a browser's sign-in at a gateway (`/{lang}/authorize`,
//! `docs/accounts/pairing.md` §"Signing in at a gateway from the browser"): the page
//! around the `Authorize` island. Without script it passes nothing on and says so.

use leptos::prelude::*;

use super::Built;
use crate::islands::Authorize;
use crate::site::Context;
use crate::site::shell::Meta;
use crate::words;

/// Renders the consent page.
pub fn page(cx: &Context<'_>) -> Built {
    let lang = cx.lang;
    let mut meta = Meta::new(
        words::authorize_title(lang),
        words::authorize_desc(lang),
        "img/og.jpg",
    );
    meta.islands = true;
    let body = view! {
        <section class="page-head wrap" aria-labelledby="authorize-title">
            <h1 id="authorize-title">{words::authorize_title(lang)}</h1>
            <p class="lead">{words::authorize_desc(lang)}</p>
        </section>
        <div class="wrap narrow">
            <noscript><p class="notice">{words::authorize_noscript(lang)}</p></noscript>
            <Authorize lang=lang worker=cx.assets.url("crypto-worker.js") />
        </div>
    }
    .into_any();
    (meta, body)
}
