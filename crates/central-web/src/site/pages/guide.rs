//! The guides: pages that answer what players search for (Commander, a
//! computer opponent), each a head, parts of plain prose, questions with
//! their answers, the other guides and the download
//! (docs/proposals/frontend-rewrite.md §29). One shape for all, so a guide
//! is its words and nothing else.

use leptos::prelude::*;
use serde_json::json;

use super::Built;
use crate::rich::{icon, paragraphs, rich_paragraphs};
use crate::site::shell::Meta;
use crate::site::{Context, Page, icons};
use crate::words::{self, Lang, Piece};

/// A message without tags.
type Text = fn(Lang) -> &'static str;
/// A message with tags (links, emphasis), and with paragraphs.
type Rich = fn(Lang) -> Vec<Piece>;

/// One part of a guide: its heading's anchor, the heading and the text.
pub struct Part {
    id: &'static str,
    heading: Text,
    body: Body,
}

/// A part's text: its paragraphs, with links and emphasis where the message
/// has tags (the words' own type says which, in every language alike).
pub enum Body {
    /// Paragraphs of text.
    Plain(Text),
    /// Paragraphs with tags.
    Rich(Rich),
}

impl Body {
    /// The paragraphs, their tags leading where [`link`] says.
    fn draw(&self, lang: Lang) -> AnyView {
        match self {
            Body::Plain(text) => paragraphs(text(lang)),
            Body::Rich(pieces) => rich_paragraphs(pieces(lang), move |tag| link(lang, tag)),
        }
    }
}

/// A guide's words, in the order the page shows them.
pub struct Guide {
    /// Its page.
    pub page: Page,
    /// The `<title>` and the sharing card's.
    title: Text,
    /// The description for search results.
    description: Text,
    /// The short name the breadcrumb, the footer and the other guides use.
    pub crumb: Text,
    /// The footer's icon beside that name.
    pub glyph: &'static str,
    eyebrow: Text,
    heading: Text,
    lead: Text,
    parts: &'static [Part],
    questions: &'static [(Text, Text)],
}

/// Every guide, in the order the footer and "more guides" list them.
pub const ALL: [&Guide; 2] = [&COMMANDER, &PLAY_VS_AI];

pub const COMMANDER: Guide = Guide {
    page: Page::Commander,
    title: words::title_commander,
    description: words::desc_commander,
    crumb: words::commander_crumb,
    glyph: icons::USERS,
    eyebrow: words::commander_eyebrow,
    heading: words::commander_title,
    lead: words::commander_lead,
    parts: &[
        Part {
            id: "table",
            heading: words::commander_table_title,
            body: Body::Rich(words::commander_table_body),
        },
        Part {
            id: "ai",
            heading: words::commander_ai_title,
            body: Body::Rich(words::commander_ai_body),
        },
        Part {
            id: "rules",
            heading: words::commander_rules_title,
            body: Body::Plain(words::commander_rules_body),
        },
        Part {
            id: "deck",
            heading: words::commander_deck_title,
            body: Body::Rich(words::commander_deck_body),
        },
        Part {
            id: "online",
            heading: words::commander_online_title,
            body: Body::Rich(words::commander_online_body),
        },
        Part {
            id: "limits",
            heading: words::commander_limits_title,
            body: Body::Rich(words::commander_limits_body),
        },
    ],
    questions: &[
        (words::commander_q1, words::commander_a1),
        (words::commander_q2, words::commander_a2),
        (words::commander_q3, words::commander_a3),
        (words::commander_q4, words::commander_a4),
    ],
};

pub const PLAY_VS_AI: Guide = Guide {
    page: Page::PlayVsAi,
    title: words::title_play_vs_ai,
    description: words::desc_play_vs_ai,
    crumb: words::vsai_crumb,
    glyph: icons::BOT,
    eyebrow: words::vsai_eyebrow,
    heading: words::vsai_title,
    lead: words::vsai_lead,
    parts: &[
        Part {
            id: "offline",
            heading: words::vsai_offline_title,
            body: Body::Rich(words::vsai_offline_body),
        },
        Part {
            id: "levels",
            heading: words::vsai_levels_title,
            body: Body::Rich(words::vsai_levels_body),
        },
        Part {
            id: "fair",
            heading: words::vsai_fair_title,
            body: Body::Plain(words::vsai_fair_body),
        },
        Part {
            id: "tables",
            heading: words::vsai_tables_title,
            body: Body::Rich(words::vsai_tables_body),
        },
        Part {
            id: "model",
            heading: words::vsai_model_title,
            body: Body::Plain(words::vsai_model_body),
        },
        Part {
            id: "people",
            heading: words::vsai_people_title,
            body: Body::Rich(words::vsai_people_body),
        },
    ],
    questions: &[
        (words::vsai_q1, words::vsai_q1_a),
        (words::vsai_q2, words::vsai_q2_a),
        (words::vsai_q3, words::vsai_q3_a),
        (words::vsai_q4, words::vsai_q4_a),
    ],
};

/// Where a guide's tags lead: the site's own pages, in the reader's
/// language. A tag no page answers is drawn as its text.
pub fn link(lang: Lang, tag: &str) -> Option<String> {
    let page = match tag {
        "download" => Page::Download,
        "commander" => Page::Commander,
        "ai" => Page::PlayVsAi,
        "ranked" => Page::Ranked,
        "gateways" => Page::Gateways,
        "faq" => Page::Faq,
        "security" => Page::Security,
        "cards" => return Some(format!("{}#cards", Page::Home.path(lang))),
        _ => return None,
    };
    Some(page.path(lang))
}

/// The guide's page.
pub fn page(cx: &Context<'_>, guide: &Guide) -> Built {
    let lang = cx.lang;
    let mut meta = Meta::new((guide.title)(lang), (guide.description)(lang), "img/og.jpg");
    meta.trail
        .push(((guide.crumb)(lang).to_owned(), guide.page));
    let url = format!("{}{}", cx.origin, guide.page.path(lang));
    meta.data.push(json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": (guide.heading)(lang),
        "description": (guide.description)(lang),
        "url": url,
        "inLanguage": lang.tag(),
        "isPartOf": {
            "@type": "WebSite",
            "name": "Baylee",
            "url": format!("{}/", cx.origin),
        },
        "about": {"@type": "VideoGame", "name": "Baylee"},
    }));
    let parts = guide
        .parts
        .iter()
        .map(|part| {
            let id = format!("{}-{}", guide.page.slug(), part.id);
            let labelled = id.clone();
            view! {
                <section class="guide-part" aria-labelledby=labelled>
                    <h2 id=id>{(part.heading)(lang)}</h2>
                    {part.body.draw(lang)}
                </section>
            }
        })
        .collect_view();
    let questions = guide
        .questions
        .iter()
        .map(|(question, answer)| {
            view! {
                <h3>{question(lang)}</h3>
                <p>{answer(lang)}</p>
            }
        })
        .collect_view();
    let body = view! {
        <section class="page-head wrap" aria-labelledby="guide-title">
            <p class="eyebrow">{(guide.eyebrow)(lang)}</p>
            <h1 id="guide-title">{(guide.heading)(lang)}</h1>
            <p class="lead">{(guide.lead)(lang)}</p>
            {cta(lang)}
        </section>
        <article class="wrap reading prose guide">
            {parts}
            <section class="guide-part guide-questions" aria-labelledby="guide-questions">
                <h2 id="guide-questions">{words::guide_questions(lang)}</h2>
                {questions}
            </section>
            {more(lang, guide.page)}
            {cta(lang)}
        </article>
    }
    .into_any();
    (meta, body)
}

/// The download, and what it costs and needs, in a line under it.
fn cta(lang: Lang) -> impl IntoView + use<> {
    view! {
        <div class="guide-cta">
            <a class="button button-big" href=Page::Download.path(lang)>
                {icon(icons::DOWNLOAD)}
                <span>{words::guide_cta(lang)}</span>
            </a>
            <p class="small">{words::guide_cta_note(lang)}</p>
        </div>
    }
}

/// The other guides.
fn more(lang: Lang, here: Page) -> impl IntoView + use<> {
    let links = ALL
        .iter()
        .filter(|guide| guide.page != here)
        .map(|guide| {
            view! { <li><a href=guide.page.path(lang)>{(guide.crumb)(lang)}</a></li> }
        })
        .collect_view();
    view! {
        <nav class="guide-part guide-more" aria-labelledby="guide-more">
            <h2 id="guide-more">{words::guide_more(lang)}</h2>
            <ul class="plain">{links}</ul>
        </nav>
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL, link};
    use crate::words::Lang;

    #[test]
    fn every_guide_tag_leads_to_a_page_of_the_site() {
        for tag in [
            "download",
            "commander",
            "ai",
            "ranked",
            "gateways",
            "faq",
            "security",
        ] {
            let href = link(Lang::De, tag).expect("a page");
            assert!(href.starts_with("/de/"), "{tag}: {href}");
        }
        assert_eq!(link(Lang::En, "cards").as_deref(), Some("/en/#cards"));
        assert_eq!(link(Lang::En, "b"), None);
    }

    #[test]
    fn the_guides_are_listed_once_each() {
        for (at, guide) in ALL.iter().enumerate() {
            assert!(
                ALL.iter()
                    .skip(at + 1)
                    .all(|other| other.page != guide.page),
                "{:?}",
                guide.page
            );
        }
    }
}
