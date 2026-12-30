//! The consent to signing in Baylee's own page (`/{lang}/authorize-page`,
//! `docs/accounts/page-sign-in.md`): the page around the `AuthorizePage` island. Without script it
//! passes nothing on and says so.

use leptos::prelude::*;

use super::Built;
use crate::islands::AuthorizePage;
use crate::site::Context;
use crate::site::shell::Meta;
use crate::words;

/// Renders the consent page.
pub fn page(cx: &Context<'_>) -> Built {
    let lang = cx.lang;
    let mut meta = Meta::new(
        words::page_title(lang),
        words::page_desc(lang),
        "img/og.jpg",
    );
    meta.islands = true;
    let body = view! {
        <section class="page-head wrap" aria-labelledby="authorize-title">
            <h1 id="authorize-title">{words::page_title(lang)}</h1>
            <p class="lead">{words::page_desc(lang)}</p>
        </section>
        <div class="wrap narrow">
            <noscript><p class="notice">{words::authorize_noscript(lang)}</p></noscript>
            <AuthorizePage lang=lang worker=cx.assets.url("crypto-worker.js") />
        </div>
    }
    .into_any();
    (meta, body)
}
