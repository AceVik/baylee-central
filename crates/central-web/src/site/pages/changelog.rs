//! The changelog (`/en/changelog`): the newest releases and what each
//! changed, as their notes on GitHub list it. The notes are written in
//! English, so the page is too, and the other languages' addresses lead
//! here (docs/decisions/website-discovery.md §29). Every title is text; a
//! link is a release's page or one of Baylee's pull requests, as the server
//! checked them (`central-web-server`'s `fetch::notes`).

use leptos::prelude::*;
use serde_json::json;

use super::Built;
use crate::format;
use crate::site::shell::Meta;
use crate::site::{Context, Page};
use crate::words;

/// The changelog's page.
pub fn page(cx: &Context<'_>) -> Built {
    let lang = cx.lang;
    let mut meta = Meta::new(
        words::title_changelog(lang),
        words::desc_changelog(lang),
        "img/og.jpg",
    );
    meta.trail
        .push((words::changelog_crumb(lang).to_owned(), Page::Changelog));
    meta.data.push(json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": words::changelog_title(lang),
        "description": words::desc_changelog(lang),
        "url": format!("{}{}", cx.origin, Page::Changelog.path(lang)),
        "inLanguage": lang.tag(),
        "about": {"@type": "VideoGame", "name": "Baylee"},
    }));
    let releases = cx
        .data
        .notes
        .as_ref()
        .filter(|notes| !notes.is_empty())
        .map_or_else(
            || view! { <p class="notice">{words::changelog_missing(lang)}</p> }.into_any(),
            |notes| {
                notes
                    .iter()
                    .map(|note| {
                        let id = note.tag.replace('.', "-");
                        let labelled = id.clone();
                        let changes = note
                            .changes
                            .iter()
                            .map(|change| match &change.link {
                                Some(link) => view! {
                                    <li><a href=link.clone() target="_blank" rel="noopener noreferrer">{change.title.clone()}</a></li>
                                }
                                .into_any(),
                                None => view! { <li>{change.title.clone()}</li> }.into_any(),
                            })
                            .collect_view();
                        view! {
                            <section class="guide-part" aria-labelledby=labelled>
                                <h2 id=id>{format!("Baylee {}", note.tag)}</h2>
                                <p class="small">
                                    <time datetime=note.date.clone()>{format::date(lang, &note.date)}</time>
                                    " · "
                                    <a href=note.page.clone() target="_blank" rel="noopener noreferrer">{words::changelog_notes(lang)}</a>
                                </p>
                                <ul class="plain changes">{changes}</ul>
                            </section>
                        }
                        .into_any()
                    })
                    .collect_view()
                    .into_any()
            },
        );
    let body = view! {
        <section class="page-head wrap" aria-labelledby="changelog-title">
            <p class="eyebrow">{words::changelog_eyebrow(lang)}</p>
            <h1 id="changelog-title">{words::changelog_title(lang)}</h1>
            <p class="lead">{words::changelog_lead(lang)}</p>
        </section>
        <article class="wrap reading prose guide">
            {releases}
            {super::guide::cta(lang)}
        </article>
    }
    .into_any();
    (meta, body)
}
