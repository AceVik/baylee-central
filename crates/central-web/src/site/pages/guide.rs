//! The guides: pages that answer what players search for (Commander, a
//! computer opponent, formats, the rules, the deck builder), each a head,
//! parts of plain prose, questions with their answers, the other guides and
//! the download
//! (docs/proposals/frontend-rewrite.md §29). One shape for all, so a guide
//! is its words and nothing else.

use leptos::prelude::*;
use serde_json::json;

use super::Built;
use crate::data::CardStatus;
use crate::format;
use crate::rich::{icon, paragraphs, rich_paragraphs};
use crate::site::shell::{Meta, REPOSITORY};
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
    /// The start page's card numbers after the parts.
    cards: bool,
    /// Every set's cards after those.
    sets: bool,
    /// The free clients side by side after the parts.
    compare: bool,
    questions: &'static [(Text, Text)],
}

/// Every guide, in the order the footer and "more guides" list them.
pub const ALL: [&Guide; 13] = [
    &FEATURES,
    &COMMANDER,
    &STANDARD,
    &HIGHLANDER,
    &FORMATS,
    &PLAY_VS_AI,
    &MODES,
    &DECK_BUILDER,
    &RULES,
    &CARDS,
    &LINUX,
    &TECHNOLOGY,
    &COMPARE,
];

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
    cards: false,
    sets: false,
    compare: false,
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
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::vsai_q1, words::vsai_q1_a),
        (words::vsai_q2, words::vsai_q2_a),
        (words::vsai_q3, words::vsai_q3_a),
        (words::vsai_q4, words::vsai_q4_a),
    ],
};

pub const FORMATS: Guide = Guide {
    page: Page::Formats,
    title: words::title_formats,
    description: words::desc_formats,
    crumb: words::formats_crumb,
    glyph: icons::LAYERS,
    eyebrow: words::formats_eyebrow,
    heading: words::formats_title,
    lead: words::formats_lead,
    parts: &[
        Part {
            id: "casual",
            heading: words::formats_casual_title,
            body: Body::Rich(words::formats_casual_body),
        },
        Part {
            id: "commander",
            heading: words::formats_commander_title,
            body: Body::Rich(words::formats_commander_body),
        },
        Part {
            id: "standard",
            heading: words::formats_standard_title,
            body: Body::Plain(words::formats_standard_body),
        },
        Part {
            id: "highlander",
            heading: words::formats_highlander_title,
            body: Body::Plain(words::formats_highlander_body),
        },
        Part {
            id: "more",
            heading: words::formats_more_title,
            body: Body::Plain(words::formats_more_body),
        },
        Part {
            id: "ranked",
            heading: words::formats_ranked_title,
            body: Body::Rich(words::formats_ranked_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::formats_q1, words::formats_a1),
        (words::formats_q2, words::formats_a2),
        (words::formats_q3, words::formats_a3),
    ],
};

pub const RULES: Guide = Guide {
    page: Page::Rules,
    title: words::title_rules,
    description: words::desc_rules,
    crumb: words::rules_crumb,
    glyph: icons::SHIELD_CHECK,
    eyebrow: words::rules_eyebrow,
    heading: words::rules_title,
    lead: words::rules_lead,
    parts: &[
        Part {
            id: "what",
            heading: words::rules_what_title,
            body: Body::Rich(words::rules_what_body),
        },
        Part {
            id: "legal",
            heading: words::rules_legal_title,
            body: Body::Plain(words::rules_legal_body),
        },
        Part {
            id: "fair",
            heading: words::rules_fair_title,
            body: Body::Rich(words::rules_fair_body),
        },
        Part {
            id: "replay",
            heading: words::rules_replay_title,
            body: Body::Plain(words::rules_replay_body),
        },
        Part {
            id: "limits",
            heading: words::rules_limits_title,
            body: Body::Plain(words::rules_limits_body),
        },
        Part {
            id: "cards",
            heading: words::rules_cards_title,
            body: Body::Plain(words::rules_cards_body),
        },
    ],
    cards: true,
    sets: false,
    compare: false,
    questions: &[
        (words::rules_q1, words::rules_a1),
        (words::rules_q2, words::rules_a2),
        (words::rules_q3, words::rules_a3),
    ],
};

pub const DECK_BUILDER: Guide = Guide {
    page: Page::DeckBuilder,
    title: words::title_deck_builder,
    description: words::desc_deck_builder,
    crumb: words::deck_crumb,
    glyph: icons::SEARCH,
    eyebrow: words::deck_eyebrow,
    heading: words::deck_title,
    lead: words::deck_lead,
    parts: &[
        Part {
            id: "search",
            heading: words::deck_search_title,
            body: Body::Rich(words::deck_search_body),
        },
        Part {
            id: "stats",
            heading: words::deck_stats_title,
            body: Body::Rich(words::deck_stats_body),
        },
        Part {
            id: "legal",
            heading: words::deck_legal_title,
            body: Body::Plain(words::deck_legal_body),
        },
        Part {
            id: "import",
            heading: words::deck_import_title,
            body: Body::Plain(words::deck_import_body),
        },
        Part {
            id: "offline",
            heading: words::deck_offline_title,
            body: Body::Rich(words::deck_offline_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::deck_q1, words::deck_q1_a),
        (words::deck_q2, words::deck_q2_a),
        (words::deck_q3, words::deck_q3_a),
    ],
};

pub const CARDS: Guide = Guide {
    page: Page::Cards,
    title: words::title_cards,
    description: words::desc_cards,
    crumb: words::sets_crumb,
    glyph: icons::LAYOUT_GRID,
    eyebrow: words::sets_eyebrow,
    heading: words::sets_title,
    lead: words::sets_lead,
    parts: &[
        Part {
            id: "how",
            heading: words::sets_how_title,
            body: Body::Rich(words::sets_how_body),
        },
        Part {
            id: "missing",
            heading: words::sets_missing_title,
            body: Body::Rich(words::sets_missing_body),
        },
    ],
    cards: true,
    sets: true,
    compare: false,
    questions: &[
        (words::sets_q1, words::sets_q1_a),
        (words::sets_q2, words::sets_q2_a),
        (words::sets_q3, words::sets_q3_a),
    ],
};

pub const LINUX: Guide = Guide {
    page: Page::Linux,
    title: words::title_linux,
    description: words::desc_linux,
    crumb: words::linux_crumb,
    glyph: icons::TERMINAL,
    eyebrow: words::linux_eyebrow,
    heading: words::linux_title,
    lead: words::linux_lead,
    parts: &[
        Part {
            id: "native",
            heading: words::linux_native_title,
            body: Body::Plain(words::linux_native_body),
        },
        Part {
            id: "install",
            heading: words::linux_install_title,
            body: Body::Rich(words::linux_install_body),
        },
        Part {
            id: "play",
            heading: words::linux_play_title,
            body: Body::Rich(words::linux_play_body),
        },
        Part {
            id: "server",
            heading: words::linux_server_title,
            body: Body::Rich(words::linux_server_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::linux_q1, words::linux_q1_a),
        (words::linux_q2, words::linux_q2_a),
        (words::linux_q3, words::linux_q3_a),
    ],
};

pub const COMPARE: Guide = Guide {
    page: Page::Compare,
    title: words::title_compare,
    description: words::desc_compare,
    crumb: words::compare_crumb,
    glyph: icons::SCALE,
    eyebrow: words::compare_eyebrow,
    heading: words::compare_title,
    lead: words::compare_lead,
    parts: &[
        Part {
            id: "short",
            heading: words::compare_short_title,
            body: Body::Rich(words::compare_short_body),
        },
        Part {
            id: "forge",
            heading: words::compare_forge_title,
            body: Body::Plain(words::compare_forge_body),
        },
        Part {
            id: "xmage",
            heading: words::compare_xmage_title,
            body: Body::Plain(words::compare_xmage_body),
        },
        Part {
            id: "cockatrice",
            heading: words::compare_cockatrice_title,
            body: Body::Plain(words::compare_cockatrice_body),
        },
        Part {
            id: "baylee",
            heading: words::compare_baylee_title,
            body: Body::Rich(words::compare_baylee_body),
        },
        Part {
            id: "choose",
            heading: words::compare_choose_title,
            body: Body::Plain(words::compare_choose_body),
        },
        Part {
            id: "sources",
            heading: words::compare_sources_title,
            body: Body::Rich(words::compare_sources_body),
        },
    ],
    cards: false,
    sets: false,
    compare: true,
    questions: &[
        (words::compare_q1, words::compare_a1),
        (words::compare_q2, words::compare_a2),
        (words::compare_q3, words::compare_a3),
    ],
};

pub const STANDARD: Guide = Guide {
    page: Page::Standard,
    title: words::title_standard,
    description: words::desc_standard,
    crumb: words::standard_crumb,
    glyph: icons::SWORDS,
    eyebrow: words::standard_eyebrow,
    heading: words::standard_title,
    lead: words::standard_lead,
    parts: &[
        Part {
            id: "deck",
            heading: words::standard_deck_title,
            body: Body::Rich(words::standard_deck_body),
        },
        Part {
            id: "practise",
            heading: words::standard_practise_title,
            body: Body::Rich(words::standard_practise_body),
        },
        Part {
            id: "ranked",
            heading: words::standard_ranked_title,
            body: Body::Rich(words::standard_ranked_body),
        },
        Part {
            id: "online",
            heading: words::standard_online_title,
            body: Body::Rich(words::standard_online_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::standard_q1, words::standard_q1_a),
        (words::standard_q2, words::standard_q2_a),
        (words::standard_q3, words::standard_q3_a),
    ],
};

pub const HIGHLANDER: Guide = Guide {
    page: Page::Highlander,
    title: words::title_highlander,
    description: words::desc_highlander,
    crumb: words::highlander_crumb,
    glyph: icons::SPARKLES,
    eyebrow: words::highlander_eyebrow,
    heading: words::highlander_title,
    lead: words::highlander_lead,
    parts: &[
        Part {
            id: "rules",
            heading: words::highlander_rules_title,
            body: Body::Plain(words::highlander_rules_body),
        },
        Part {
            id: "not",
            heading: words::highlander_not_title,
            body: Body::Plain(words::highlander_not_body),
        },
        Part {
            id: "ranked",
            heading: words::highlander_ranked_title,
            body: Body::Rich(words::highlander_ranked_body),
        },
        Part {
            id: "build",
            heading: words::highlander_build_title,
            body: Body::Rich(words::highlander_build_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::highlander_q1, words::highlander_q1_a),
        (words::highlander_q2, words::highlander_q2_a),
        (words::highlander_q3, words::highlander_q3_a),
    ],
};

pub const MODES: Guide = Guide {
    page: Page::Minigames,
    title: words::title_modes,
    description: words::desc_modes,
    crumb: words::modes_crumb,
    glyph: icons::GAMEPAD_2,
    eyebrow: words::modes_eyebrow,
    heading: words::modes_title,
    lead: words::modes_lead,
    parts: &[
        Part {
            id: "daily",
            heading: words::modes_daily_title,
            body: Body::Plain(words::modes_daily_body),
        },
        Part {
            id: "weekly",
            heading: words::modes_weekly_title,
            body: Body::Plain(words::modes_weekly_body),
        },
        Part {
            id: "rankings",
            heading: words::modes_rankings_title,
            body: Body::Plain(words::modes_rankings_body),
        },
        Part {
            id: "tower",
            heading: words::modes_tower_title,
            body: Body::Plain(words::modes_tower_body),
        },
        Part {
            id: "advent",
            heading: words::modes_advent_title,
            body: Body::Plain(words::modes_advent_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::modes_q1, words::modes_q1_a),
        (words::modes_q2, words::modes_q2_a),
        (words::modes_q3, words::modes_q3_a),
    ],
};

pub const TECHNOLOGY: Guide = Guide {
    page: Page::Technology,
    title: words::title_technology,
    description: words::desc_technology,
    crumb: words::technology_crumb,
    glyph: icons::CPU,
    eyebrow: words::technology_eyebrow,
    heading: words::technology_title,
    lead: words::technology_lead,
    parts: &[
        Part {
            id: "engine",
            heading: words::technology_engine_title,
            body: Body::Plain(words::technology_engine_body),
        },
        Part {
            id: "client",
            heading: words::technology_client_title,
            body: Body::Plain(words::technology_client_body),
        },
        Part {
            id: "pgo",
            heading: words::technology_pgo_title,
            body: Body::Plain(words::technology_pgo_body),
        },
        Part {
            id: "update",
            heading: words::technology_update_title,
            body: Body::Plain(words::technology_update_body),
        },
        Part {
            id: "fair",
            heading: words::technology_fair_title,
            body: Body::Rich(words::technology_fair_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::technology_q1, words::technology_q1_a),
        (words::technology_q2, words::technology_q2_a),
        (words::technology_q3, words::technology_q3_a),
    ],
};

pub const FEATURES: Guide = Guide {
    page: Page::Features,
    title: words::title_features,
    description: words::desc_features,
    crumb: words::features_crumb,
    glyph: icons::LAYOUT_DASHBOARD,
    eyebrow: words::features_eyebrow,
    heading: words::features_title,
    lead: words::features_lead,
    parts: &[
        Part {
            id: "play",
            heading: words::features_play_title,
            body: Body::Rich(words::features_play_body),
        },
        Part {
            id: "formats",
            heading: words::features_formats_title,
            body: Body::Rich(words::features_formats_body),
        },
        Part {
            id: "opponents",
            heading: words::features_opponents_title,
            body: Body::Rich(words::features_opponents_body),
        },
        Part {
            id: "assistant",
            heading: words::features_assistant_title,
            body: Body::Plain(words::features_assistant_body),
        },
        Part {
            id: "decks",
            heading: words::features_decks_title,
            body: Body::Rich(words::features_decks_body),
        },
        Part {
            id: "rules",
            heading: words::features_rules_title,
            body: Body::Rich(words::features_rules_body),
        },
        Part {
            id: "ranked",
            heading: words::features_ranked_title,
            body: Body::Rich(words::features_ranked_body),
        },
        Part {
            id: "modes",
            heading: words::features_modes_title,
            body: Body::Rich(words::features_modes_body),
        },
        Part {
            id: "social",
            heading: words::features_social_title,
            body: Body::Plain(words::features_social_body),
        },
        Part {
            id: "platform",
            heading: words::features_platform_title,
            body: Body::Rich(words::features_platform_body),
        },
    ],
    cards: false,
    sets: false,
    compare: false,
    questions: &[
        (words::features_q1, words::features_q1_a),
        (words::features_q2, words::features_q2_a),
        (words::features_q3, words::features_q3_a),
    ],
};

/// Where a guide's tags lead: the site's own pages, in the reader's
/// language. A tag no page answers is drawn as its text.
pub fn link(lang: Lang, tag: &str) -> Option<String> {
    let page = match tag {
        "download" => Page::Download,
        "commander" => Page::Commander,
        "ai" => Page::PlayVsAi,
        "formats" => Page::Formats,
        "rules" => Page::Rules,
        "deckbuilder" => Page::DeckBuilder,
        "cards" | "sets" => Page::Cards,
        "standard" => Page::Standard,
        "highlander" => Page::Highlander,
        "modes" => Page::Minigames,
        "technology" => Page::Technology,
        "features" => Page::Features,
        "linux" => Page::Linux,
        "host" => return Some(format!("{}#host", Page::Gateways.path(lang))),
        "source" => return Some(REPOSITORY.to_owned()),
        "forge" => return Some("https://github.com/Card-Forge/forge".to_owned()),
        "xmage" => return Some("https://github.com/magefree/mage".to_owned()),
        "cockatrice" => return Some("https://github.com/Cockatrice/Cockatrice".to_owned()),
        "contact" => Page::Contact,
        "ranked" => Page::Ranked,
        "gateways" => Page::Gateways,
        "faq" => Page::Faq,
        "security" => Page::Security,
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
        </article>
        {guide.cards.then(|| super::home::cards(lang, cx.data.cards.as_ref()))}
        {guide.sets.then(|| sets(lang, cx.data.cards.as_ref()))}
        {guide.compare.then(|| compare(lang))}
        <div class="wrap reading prose guide">
            <section class="guide-part guide-questions" aria-labelledby="guide-questions">
                <h2 id="guide-questions">{words::guide_questions(lang)}</h2>
                {questions}
            </section>
            {more(lang, guide.page)}
            {cta(lang)}
        </div>
    }
    .into_any();
    (meta, body)
}

/// Every set of the newest release: how many of its cards play, newest
/// first, the complete ones marked. Nothing where the release said nothing.
fn sets(lang: Lang, status: Option<&CardStatus>) -> Option<AnyView> {
    let status = status.filter(|status| !status.sets.is_empty())?;
    let rows = status
        .sets
        .iter()
        .map(|set| {
            let playable = set.playable();
            let share = playable
                .saturating_mul(100)
                .checked_div(set.total)
                .unwrap_or(0)
                .min(100);
            let complete = set
                .complete()
                .then(|| view! { <span class="set-done">{words::sets_complete(lang)}</span> });
            view! {
                <tr>
                    <th scope="row">
                        <span class="set-name">{set.name.clone()}</span>
                        " "
                        <span class="set-code" translate="no">{set.code.to_uppercase()}</span>
                        {complete}
                    </th>
                    <td class="num"><time datetime=set.released.clone()>{format::date(lang, &set.released)}</time></td>
                    <td class="num">{words::sets_of(lang, &words::number(lang, playable), &words::number(lang, set.total))}</td>
                    <td class="num">{format!("{share} %")}</td>
                </tr>
            }
        })
        .collect_view();
    let date = format::date(lang, &status.date);
    Some(
        view! {
            <section class="band" id="sets">
                <div class="wrap">
                    <h2 id="sets-table-title">{words::sets_table_title(lang)}</h2>
                    <p class="lead">{words::sets_table_lead(lang, &status.tag, &date)}</p>
                    <div class="sets-table" tabindex="0" role="region" aria-labelledby="sets-table-title">
                        <table>
                            <thead>
                                <tr>
                                    <th scope="col">{words::sets_col_set(lang)}</th>
                                    <th scope="col">{words::sets_col_released(lang)}</th>
                                    <th scope="col">{words::sets_col_playable(lang)}</th>
                                    <th scope="col">{words::sets_col_share(lang)}</th>
                                </tr>
                            </thead>
                            <tbody>{rows}</tbody>
                        </table>
                    </div>
                </div>
            </section>
        }
        .into_any(),
    )
}

/// The four free clients side by side, as each one's own pages said it on
/// the day the comparison names (`compare-lead`); names, licences and
/// version numbers are the projects' own and stay as they are.
fn compare(lang: Lang) -> AnyView {
    let yes = words::compare_yes(lang);
    let no = words::compare_no(lang);
    let unsaid = words::compare_unsaid(lang);
    let servers = words::compare_servers(lang);
    let rows: [(&'static str, [&'static str; 4]); 8] = [
        (
            words::compare_row_rules(lang),
            [yes, yes, yes, words::compare_tabletop(lang)],
        ),
        (
            words::compare_row_ai(lang),
            [words::compare_ai_offline(lang), yes, yes, unsaid],
        ),
        (
            words::compare_row_online(lang),
            [
                words::compare_online_baylee(lang),
                words::compare_online_forge(lang),
                servers,
                servers,
            ],
        ),
        (
            words::compare_row_commander(lang),
            [words::compare_commander_baylee(lang), yes, yes, unsaid],
        ),
        (words::compare_row_draft(lang), [no, yes, yes, unsaid]),
        (
            words::compare_row_platforms(lang),
            [
                "Windows, macOS, Linux",
                "Windows, macOS, Linux, Android",
                "Windows, macOS, Linux",
                words::compare_platforms_cockatrice(lang),
            ],
        ),
        (
            words::compare_row_runtime(lang),
            [
                words::compare_native(lang),
                "Java 17+",
                "Java 8+",
                words::compare_native(lang),
            ],
        ),
        (
            words::compare_row_licence(lang),
            ["AGPL-3.0", "GPL-3.0", "MIT", "GPL-2.0"],
        ),
    ];
    let body = rows
        .into_iter()
        .map(|(label, cells)| {
            let cells = cells
                .into_iter()
                .map(|cell| view! { <td>{cell}</td> })
                .collect_view();
            view! { <tr><th scope="row">{label}</th>{cells}</tr> }
        })
        .collect_view();
    view! {
        <section class="band" id="compare">
            <div class="wrap">
                <h2 id="compare-table-title">{words::compare_table_title(lang)}</h2>
                <div class="sets-table" tabindex="0" role="region" aria-labelledby="compare-table-title">
                    <table>
                        <thead>
                            <tr>
                                <td></td>
                                <th scope="col">"Baylee"</th>
                                <th scope="col">"Forge"</th>
                                <th scope="col">"XMage"</th>
                                <th scope="col">"Cockatrice"</th>
                            </tr>
                        </thead>
                        <tbody>{body}</tbody>
                    </table>
                </div>
            </div>
        </section>
    }
    .into_any()
}

/// The download, and what it costs and needs, in a line under it.
pub(super) fn cta(lang: Lang) -> impl IntoView + use<> {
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
            "formats",
            "rules",
            "deckbuilder",
            "sets",
            "linux",
            "ranked",
            "gateways",
            "faq",
            "security",
        ] {
            let href = link(Lang::De, tag).expect("a page");
            assert!(href.starts_with("/de/"), "{tag}: {href}");
        }
        assert_eq!(link(Lang::En, "cards").as_deref(), Some("/en/cards"));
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
