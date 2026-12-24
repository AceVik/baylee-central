//! The start page, in the order a visitor asks: what Baylee is with the
//! download for this machine, what it looks like, what it does, what is new,
//! the card numbers, the gateways, what to know about it, and Baylee's album
//! behind the big logo (`docs/website-design.md` §"The start page").

use std::fmt::Write as _;

use leptos::prelude::*;
use leptos::tachys::html::attribute::custom::custom_attribute;
use serde_json::json;

use super::download::download_block;
use super::shots::{self, Arrives};
use super::{Built, section_head};
use crate::data::{self, CardStatus, Gateway};
use crate::format;
use crate::islands::ContactForm;
use crate::rich::{icon, paragraphs, plain, rich};
use crate::site::icons;
use crate::site::pictures::{self, When};
use crate::site::shell::{CENTRAL_REPOSITORY, DISCORD, Meta, REPOSITORY, WHATSAPP, policy_url};
use crate::site::{Context, Page};
use crate::solid;
use crate::words::{self, Lang};

/// The album's photographs: file number, caption, width, height (fixed
/// files, family-approved; `docs/assets-sunlight.md`).
/// A photograph: its number, its caption, its width and height.
type Photo = (u8, fn(Lang) -> &'static str, u32, u32);

const PHOTOS: [Photo; 10] = [
    (1, words::baylee_photo1, 787, 1400),
    (2, words::baylee_photo2, 1400, 787),
    (3, words::baylee_photo3, 1400, 787),
    (4, words::baylee_photo4, 787, 1400),
    (5, words::baylee_photo5, 787, 1400),
    (6, words::baylee_photo6, 960, 540),
    (7, words::baylee_photo7, 960, 540),
    (8, words::baylee_photo8, 960, 540),
    (9, words::baylee_photo9, 540, 960),
    (10, words::baylee_photo10, 960, 540),
];

type Chapter = (fn(Lang) -> &'static str, fn(Lang) -> &'static str);

const CHAPTERS: [Chapter; 8] = [
    (words::baylee_chapter1_title, words::baylee_chapter1_body),
    (words::baylee_chapter2_title, words::baylee_chapter2_body),
    (words::baylee_chapter3_title, words::baylee_chapter3_body),
    (words::baylee_chapter4_title, words::baylee_chapter4_body),
    (words::baylee_chapter5_title, words::baylee_chapter5_body),
    (words::baylee_chapter6_title, words::baylee_chapter6_body),
    (words::baylee_chapter7_title, words::baylee_chapter7_body),
    (words::baylee_chapter8_title, words::baylee_chapter8_body),
];

pub fn page(cx: &Context<'_>) -> Built {
    let lang = cx.lang;
    let mut meta = Meta::new(
        words::title_home(lang),
        words::desc_home(lang),
        "img/og.jpg",
    );
    // Google takes a site's name from the domain's home page (`/`, which
    // sends each reader to theirs), not from a language's
    meta.data.push(json!({
        "@context": "https://schema.org",
        "@type": "WebSite",
        "name": "Baylee",
        "alternateName": "baylee.app",
        "url": format!("{}/", cx.origin),
        "inLanguage": lang.tag(),
    }));
    meta.data.push(json!({
        "@context": "https://schema.org",
        "@type": "Organization",
        "name": "Baylee",
        "url": format!("{}/", cx.origin),
        "logo": format!("{}{}", cx.origin, cx.assets.url("img/icon-192.webp")),
        "sameAs": [REPOSITORY, CENTRAL_REPOSITORY],
    }));
    meta.data.push(super::download::software(cx));
    let body = view! {
        {hero(cx)}
        {screens(cx)}
        {about(cx)}
        {news(cx)}
        {cards(lang, cx.data.cards.as_ref())}
        {gateways(cx)}
        {trust(cx)}
        {super::donate::band(lang)}
        {album(cx)}
    }
    .into_any();
    (meta, body)
}

fn hero(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let assets = cx.assets;
    let policy = policy_url(lang);
    let fan = rich(words::fan_content(lang), move |tag| {
        (tag == "policy").then(|| policy.to_owned())
    });
    let shot = hero_shot(cx);
    let has_shot = shot.is_some();
    // the widths `hero.css` draws the logo at: beside a recording, smaller on
    // a phone and on a short wide screen
    let logo_sizes = if has_shot {
        HERO_LOGO_SIZES_BESIDE_SHOT
    } else {
        "(max-width: 480px) min(15.5rem, 78vw), min(19.5rem, 72vw)"
    };
    view! {
        <section class="hero" aria-labelledby="hero-title">
            <div class="sky" aria-hidden="true">
                {pictures::WORLD.view(assets, "100vw", ("sky-painting", None), "", When::First)}
                <div class="sky-beams"></div>
                <div class="sky-motes"></div>
                <div class="sky-light"></div>
                <div class="sky-mist"></div>
                <div class="sky-veil"></div>
            </div>
            <div class="hero-inner" class:has-shot=has_shot>
                <button type="button" class="memorial-open" commandfor="album" command="show-modal" aria-haspopup="dialog">
                    <span class="halo" aria-hidden="true"></span>
                    // `sizes` says the width `.hero-logo` is drawn at (hero.css)
                    {pictures::LOGO.view(assets, logo_sizes, ("", Some("hero-logo")), "", When::Page)}
                    <span class="visually-hidden">{words::hero_memorial(lang)}</span>
                </button>
                <ul class="hero-badges" aria-label=words::hero_badges(lang)>
                    <li class="hero-badge"><span class="dot ok live" aria-hidden="true"></span>{words::hero_badge_beta(lang)}</li>
                    <li class="hero-badge">{icon(icons::HEART)}{words::hero_badge_free(lang)}</li>
                    <li class="hero-badge">{solid::icon(solid::GITHUB)}{words::hero_badge_open(lang)}</li>
                    <li class="hero-badge">{icon(icons::SPARKLES)}{words::hero_badge_fan(lang)}</li>
                </ul>
                <h1 id="hero-title">{plain(words::hero_title(lang))}</h1>
                {shot}
                <p class="lead">{words::hero_lead(lang)}</p>
                {download_block(cx, false)}
                <div class="hero-actions">
                    <a class="button discord" href=DISCORD target="_blank" rel="noopener noreferrer">
                        <span class="beacon" aria-hidden="true"></span>
                        {solid::icon_as(solid::DISCORD, "wave")}
                        <span>{words::hero_discord(lang)}</span>
                    </a>
                    <a class="button whatsapp" href=WHATSAPP target="_blank" rel="noopener noreferrer">
                        <span class="beacon" aria-hidden="true"></span>
                        {solid::icon(solid::WHATSAPP)}
                        <span>{words::hero_whatsapp(lang)}</span>
                    </a>
                    <a class="button github" href=REPOSITORY target="_blank" rel="noopener noreferrer">
                        {solid::icon(solid::GITHUB)}
                        <span>{words::hero_github(lang)}</span>
                    </a>
                </div>
            </div>
            // Wizards' Fan Content notice, in the hero where a visitor
            // sees it (owner, 11.11.2026); the footer carries it on every page
            <p class="hero-fan">{solid::icon(solid::SHIELD)}<span>{fan}</span></p>
        </section>
    }
}

/// What the logo is drawn at beside a recording (`hero.css`, `.has-shot`).
pub const HERO_LOGO_SIZES_BESIDE_SHOT: &str = "(max-width: 480px) min(12.5rem, 64vw), (min-width: 1100px) and (max-height: 800px) min(11rem, 24vw), min(19.5rem, 72vw)";

/// What the hero's recording is drawn at: about half the hero beside the
/// words where the screen is wide (`hero.css`), the column's width below.
pub const HERO_SHOT_SIZES: &str =
    "(min-width: 1100px) min(46vw, 42rem), (max-width: 600px) 92vw, min(88vw, 36rem)";

/// The game itself, above the fold: one recording of the table as the
/// client draws it, whole and at one scale, with nothing of ours laid over
/// it, no tint or fade, and the card images' credit beside it (Baylee's
/// `docs/legal.md` §3, "Recordings of the game show its card images").
/// The painting stays the page's largest paint and keeps the one preload:
/// the recording is asked for at low priority, never preloaded, and holds
/// its box by width and height. A build without the recordings has none, and
/// the hero is its words alone.
fn hero_shot(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let shot = shots::at(shots::HERO, cx.assets)?;
    Some(view! {
        <figure class="hero-shot">
            {shot.picture(cx.assets, lang, HERO_SHOT_SIZES, None, Arrives::First)}
            <figcaption>
                <span>{words::hero_shot_caption(lang)}</span>
                <span class="hero-shot-credit">{words::shots_credit(lang)}</span>
            </figcaption>
        </figure>
    })
}

/// A card of the start page: an icon, a title, its words, and where it leads
/// (each link its address and its words). All cards of the page have this one
/// shape; one with a painting carries it on top.
struct Way {
    glyph: &'static str,
    title: &'static str,
    text: &'static str,
    links: Vec<(String, &'static str)>,
    art: Option<&'static super::Art>,
}

/// What a card's painting is drawn at (`ways.css`, `.ways.is-news`).
pub const WAY_ART_SIZES: &str = "(max-width: 600px) 92vw, (max-width: 1300px) 46vw, 37rem";

fn way(cx: &Context<'_>, way: Way) -> impl IntoView + use<> {
    let class = if way.art.is_some() {
        "glass reveal has-art"
    } else {
        "glass reveal"
    };
    let art = way
        .art
        .map(|art| super::art_picture(cx.assets, cx.lang, art, WAY_ART_SIZES, "way-art"));
    let links = way
        .links
        .into_iter()
        .map(|(href, words)| {
            let away = href.starts_with("https://");
            view! {
                <a href=href target=away.then_some("_blank") rel=away.then_some("noopener noreferrer")>
                    // a link that leaves carries the new-tab mark already
                    <span>{words}</span>{(!away).then(|| icon(icons::ARROW_RIGHT))}
                </a>
            }
        })
        .collect_view();
    view! {
        <li class=class>
            {art}
            <div class="way-body">
                <div class="feat-head"><span class="feat-icon">{icon(way.glyph)}</span><h3>{way.title}</h3></div>
                <p>{way.text}</p>
                <p class="way-links">{links}</p>
            </div>
        </li>
    }
}

/// What Baylee does, in six cards, each leading to the guides that tell more.
fn about(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let guide = |guide: &super::guide::Guide| (guide.page.path(lang), (guide.crumb)(lang));
    let cards = [
        Way {
            glyph: icons::SCALE,
            title: words::about_engine_title(lang),
            text: words::about_engine(lang),
            links: vec![
                guide(&super::guide::RULES),
                guide(&super::guide::TECHNOLOGY),
            ],
            art: None,
        },
        Way {
            glyph: icons::LIST,
            title: words::about_formats_title(lang),
            text: words::about_formats(lang),
            links: vec![
                guide(&super::guide::COMMANDER),
                guide(&super::guide::STANDARD),
                guide(&super::guide::HIGHLANDER),
                guide(&super::guide::FORMATS),
            ],
            art: None,
        },
        Way {
            glyph: icons::BOT,
            title: words::about_ai_title(lang),
            text: words::about_ai(lang),
            links: vec![guide(&super::guide::PLAY_VS_AI)],
            art: None,
        },
        Way {
            glyph: icons::LAYERS,
            title: words::about_decks_title(lang),
            text: words::about_decks(lang),
            links: vec![
                guide(&super::guide::DECK_BUILDER),
                guide(&super::guide::CARDS),
            ],
            art: None,
        },
        Way {
            glyph: icons::TROPHY,
            title: words::about_modes_title(lang),
            text: words::about_modes(lang),
            links: vec![
                guide(&super::guide::MODES),
                (Page::Ranked.path(lang), words::nav_ranked(lang)),
            ],
            art: None,
        },
        Way {
            glyph: icons::USERS,
            title: words::feature_seats_title(lang),
            text: words::feature_seats(lang),
            links: vec![guide(&super::guide::FEATURES), guide(&super::guide::LINUX)],
            art: None,
        },
    ]
    .map(|card| way(cx, card))
    .collect_view();
    view! {
        <section class="band alt" id="about" aria-labelledby="about-title">
            <div class="wrap">
                {section_head(words::about_eyebrow(lang), words::about_title(lang), "about-title")}
                <ul class="ways stagger">{cards}</ul>
            </div>
        </section>
    }
}

/// What the newest releases brought: two paintings of the client's own over
/// four cards of words, each leading to the page that tells more.
fn news(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let more = |page: Page, part: &str| {
        vec![(format!("{}{part}", page.path(lang)), words::new_more(lang))]
    };
    let mut cards = vec![
        Way {
            glyph: icons::HOUSE,
            title: words::new_tavern_title(lang),
            text: words::new_tavern(lang),
            links: more(Page::Features, "#features-social"),
            art: Some(&super::TAVERN),
        },
        Way {
            glyph: icons::BOOK_OPEN,
            title: words::new_book_title(lang),
            text: words::new_book(lang),
            links: more(Page::Features, "#features-ranked"),
            art: Some(&super::BOOK),
        },
        Way {
            glyph: icons::REPEAT,
            title: words::new_draft_title(lang),
            text: words::new_draft(lang),
            links: more(Page::Formats, "#guide-questions"),
            art: None,
        },
        Way {
            glyph: icons::LAPTOP,
            title: words::new_lan_title(lang),
            text: words::new_lan(lang),
            links: more(Page::Features, "#features-play"),
            art: None,
        },
        Way {
            glyph: icons::BAN,
            title: words::new_rules_title(lang),
            text: words::new_rules(lang),
            links: more(Page::Features, "#features-formats"),
            art: None,
        },
    ];
    // said once there is a package to download, not before
    let android = super::download::android_offered(cx);
    if android {
        cards.push(Way {
            glyph: icons::SMARTPHONE,
            title: words::new_android_title(lang),
            text: words::new_android(lang),
            links: more(Page::Download, "#android-arm64"),
            art: None,
        });
    }
    let list = if android {
        "ways is-news stagger"
    } else {
        "ways is-news is-odd stagger"
    };
    let cards = cards.into_iter().map(|card| way(cx, card)).collect_view();
    view! {
        <section class="band" id="new" aria-labelledby="new-title">
            <div class="wrap">
                {section_head(words::new_eyebrow(lang), words::new_title(lang), "new-title")}
                <p class="lead">{words::new_lead(lang)}</p>
                <ul class=list>{cards}</ul>
            </div>
        </section>
    }
}

/// What to know about it: how it treats passwords and chats, that its source
/// is open, and whom to ask.
fn trust(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let cards = [
        Way {
            glyph: icons::SHIELD_CHECK,
            title: words::sec_title(lang),
            text: words::trust_security(lang),
            links: vec![(Page::Security.path(lang), words::nav_security(lang))],
            art: None,
        },
        Way {
            glyph: icons::TERMINAL,
            title: words::source_title(lang),
            text: words::trust_source(lang),
            links: vec![
                (REPOSITORY.to_owned(), words::hero_github(lang)),
                (CENTRAL_REPOSITORY.to_owned(), words::open_central(lang)),
            ],
            art: None,
        },
        Way {
            glyph: icons::MESSAGE_CIRCLE,
            title: words::contact_title(lang),
            text: words::trust_contact(lang),
            links: vec![(Page::Contact.path(lang), words::trust_contact_more(lang))],
            art: None,
        },
    ]
    .map(|card| way(cx, card))
    .collect_view();
    view! {
        <section class="band alt" id="trust" aria-labelledby="trust-title">
            <div class="wrap">
                {section_head(words::trust_eyebrow(lang), words::trust_title(lang), "trust-title")}
                <ul class="ways stagger">{cards}</ul>
            </div>
        </section>
    }
}

/// One card number, large, with what it means behind a small button.
fn stat(
    lang: Lang,
    id: &'static str,
    value: u64,
    label: &'static str,
    help: &'static str,
) -> impl IntoView + use<> {
    let tip = format!("tip-{id}");
    let what = format!("{} – {label}", words::cards_help(lang));
    view! {
        <div class=format!("number glass reveal number-{id}")>
            <dt class="num" data-count=value.to_string()>{words::number(lang, value)}</dt>
            <dd>
                {label}
                <button type="button" class="tip" popovertarget=tip.clone() {..custom_attribute("interestfor", tip.clone())} aria-label=what>
                    {icon(icons::INFO)}
                </button>
                <span id=tip class="tip-body" popover="auto" role="note">{help}</span>
            </dd>
        </div>
    }
}

/// How many cards the newest release knows: the start page's band, and the
/// rules engine's guide's.
pub(super) fn cards(lang: Lang, status: Option<&CardStatus>) -> impl IntoView + use<> {
    let body = match status {
        Some(status) => {
            let s = status.stats;
            let playable = s
                .implemented
                .saturating_add(s.generated)
                .saturating_add(s.partial);
            view! {
                <dl class="numbers stagger">
                    {stat(lang, "implemented", s.implemented, words::cards_implemented(lang), words::cards_implemented_help(lang))}
                    {stat(lang, "generated", s.generated, words::cards_generated(lang), words::cards_generated_help(lang))}
                    {stat(lang, "partial", s.partial, words::cards_partial(lang), words::cards_partial_help(lang))}
                    {stat(lang, "total", s.total, words::cards_total(lang), words::cards_total_help(lang))}
                </dl>
                <div class="share glass reveal">
                    <p>{words::cards_share(lang, &words::number(lang, playable), &words::number(lang, s.total))}</p>
                    <div class="share-track" aria-hidden="true">
                        <progress class="share-bar" max=s.total.to_string() value=playable.min(s.total).to_string()></progress>
                    </div>
                    <p class="small">{words::cards_as_of(lang, &status.tag, &format::date(lang, &status.date))}</p>
                </div>
            }
            .into_any()
        }
        None => view! { <p class="notice">{words::cards_missing(lang)}</p> }.into_any(),
    };
    view! {
        <section class="band" id="cards" aria-labelledby="cards-title">
            <div class="wrap">
                {section_head(words::cards_eyebrow(lang), words::cards_title(lang), "cards-title")}
                <p class="lead">{words::cards_lead(lang)}</p>
                {body}
            </div>
        </section>
    }
}

/// The first piece in bold of a caption: the screenshot's title.
fn title_of(caption: &[crate::words::Piece]) -> String {
    caption
        .iter()
        .find(|piece| piece.tag.as_deref() == Some("b"))
        .or_else(|| caption.first())
        .map_or_default(|piece| piece.text.trim_end_matches(':').to_owned())
}

/// The client's screenshots, each opening large in `#shot-viewer` (the
/// arrow keys step). `home.js` draws each picture once its card comes
/// near: the still (WebP), and its recording (a short AVIF that loops, a
/// few hundred kB) for those who did not ask for less motion. On a phone
/// the cards start a screen below the first, inside the browser's own
/// lazy-loading reach, and the stills taken then delayed the painting.
/// Without script the `<noscript>` picture shows the still.
fn screens(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let assets = cx.assets;
    let shown: Vec<_> = shots::GALLERY
        .iter()
        .filter_map(|place| place.iter().find(|(shot, _)| shot.made(assets)))
        .collect();
    let first = assets.url(&shown.first()?.0.poster(1200));
    let sizes = "(max-width: 600px) 92vw, (max-width: 1232px) 46vw, 568px";
    let figures = shown
        .into_iter()
        .enumerate()
        .map(|(at, (shot, caption))| {
            let alt = shot.alt;
            let still = |width: u32| assets.url(&shot.poster(width));
            let moving = |width: u32| assets.url(&shot.avif(width));
            let moves = [640, 1200].iter().all(|width| assets.has(&shot.avif(*width)));
            let label = words::shots_show_large(lang, &title_of(&caption(lang)));
            view! {
                <li class="glass reveal">
                    <figure>
                        <button type="button" class="shot-open" commandfor="shot-viewer" command="show-modal" aria-haspopup="dialog"
                            aria-label=label data-shot=at.to_string() data-alt=alt(lang) data-sizes=sizes
                            data-still=still(1200) data-stills=format!("{} 640w, {} 1200w", still(640), still(1200))
                            data-moving=moves.then(|| moving(1200)) data-movings=moves.then(|| format!("{} 640w, {} 1200w", moving(640), moving(1200)))>
                            <noscript>
                                <picture>
                                    <img src=still(1200) srcset=format!("{} 640w, {} 1200w", still(640), still(1200)) sizes=sizes width="1200" height="703" alt=alt(lang) loading="lazy" decoding="async" />
                                </picture>
                            </noscript>
                            <span class="shot-zoom" aria-hidden="true">{solid::icon(solid::EXTERNAL)}</span>
                        </button>
                        <figcaption>{plain(caption(lang))}</figcaption>
                    </figure>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <section class="band" id="screens" aria-labelledby="screens-title">
            <div class="wrap">
                {section_head(words::shots_eyebrow(lang), words::shots_title(lang), "screens-title")}
                <p class="lead reveal">{words::shots_lead(lang)}</p>
                <ul class="shots stagger">{figures}</ul>
                <p class="small shots-credit">{words::shots_credit(lang)}</p>
            </div>
            <dialog id="shot-viewer" class="lightbox" aria-label=words::shots_dialog(lang)>
                <picture data-shot-picture="">
                    <img src=first width="1200" height="703" alt="" loading="lazy" decoding="async" data-shot-image="" />
                </picture>
                <p class="lightbox-cap">
                    <span data-shot-caption=""></span>
                    <span class="lightbox-credit">{words::shots_credit(lang)}</span>
                </p>
                <button type="button" class="round-btn lightbox-prev" data-shot-step="-1" aria-label=words::shots_previous(lang)>{solid::icon(solid::PREV)}</button>
                <button type="button" class="round-btn lightbox-next" data-shot-step="1" aria-label=words::shots_next(lang)>{solid::icon(solid::NEXT)}</button>
                <form method="dialog">
                    <button type="submit" class="round-btn dialog-close lightbox-close" aria-label=words::shots_close(lang) title=words::shots_close(lang)>{solid::icon(solid::CLOSE)}</button>
                </form>
            </dialog>
        </section>
    })
}

/// The language models a seat can take, by their makers' names.
const PROVIDERS: [&str; 5] = [
    "Google Gemini",
    "OpenAI ChatGPT",
    "Anthropic Claude",
    "DeepSeek",
    "LM Studio",
];

fn feature_icon(path: &'static str) -> impl IntoView + use<> {
    view! { <span class="feat-icon">{solid::icon(path)}</span> }
}

/// The opponents: the house AI, language models, hosted seats, and the
/// native AI in training: at the end of the guide about playing the AI.
pub(super) fn ai(lang: Lang) -> impl IntoView + use<> {
    let providers = PROVIDERS
        .iter()
        .map(|name| view! { <li class="ai-provider-chip" translate="no">{*name}</li> })
        .collect_view();
    view! {
        <section class="band ai-showcase" id="ai" aria-labelledby="ai-title">
            <div class="wrap">
            {section_head(words::ai_eyebrow(lang), words::ai_title(lang), "ai-title")}
            <div class="ai-cards-grid stagger">
                <div class="ai-card glass reveal">
                    <div class="ai-card-top">{feature_icon(solid::CHIP)}<span class="pill">{words::ai_house_pill(lang)}</span></div>
                    <h3>{words::ai_house_title(lang)}</h3>
                    <p>{words::ai_house(lang)}</p>
                </div>
                <div class="ai-card glass reveal">
                    <div class="ai-card-top">{feature_icon(solid::GLOBE)}<span class="pill gold" translate="no">"Seat-Bridge · Bring Your Own Model"</span></div>
                    <h3>{words::ai_model_title(lang)}</h3>
                    <p>{plain(words::ai_model(lang))}</p>
                    <ul class="ai-provider-badges" aria-label=words::ai_providers(lang)>{providers}</ul>
                </div>
                <div class="ai-card glass reveal">
                    <div class="ai-card-top">{feature_icon(solid::SERVER)}<span class="pill">{words::ai_hosts_pill(lang)}</span></div>
                    <h3>{words::ai_hosts_title(lang)}</h3>
                    <p>{words::ai_hosts(lang)}</p>
                </div>
            </div>
            <div class="ai-training-banner glass reveal">
                <div class="ai-training-badge-col">
                    <span class="pill ok ai-training-pill"><span class="dot ok live" aria-hidden="true"></span>{words::ai_training_pill(lang)}</span>
                    <h3>{words::ai_training_title(lang)}</h3>
                    <p>{words::ai_training(lang)}</p>
                </div>
                <div class="ai-training-actions">
                    <a class="button button-ghost" href=format!("{REPOSITORY}{}", words::link_readme_model(lang)) target="_blank" rel="noopener noreferrer">
                        {solid::icon(solid::EXTERNAL)}<span>{words::ai_setup(lang)}</span>
                    </a>
                    <a class="button button-ghost" href=format!("{}#host", Page::Gateways.path(lang))>
                        {solid::icon(solid::SERVER)}<span>{words::ai_hosting_link(lang)}</span>
                    </a>
                </div>
            </div>
            </div>
        </section>
    }
}

/// `baylee://gateway/add?origin=` and the origin, percent-encoded: the link
/// Baylee's client reads since 0.1.1-beta.9b (Baylee `docs/client.md`, "The
/// links"; it shows the origin and asks before it adds anything). Only for
/// an `https` origin without a path, which is all the client takes.
fn client_link(origin: &str) -> Option<String> {
    let host = origin.strip_prefix("https://")?;
    if host.is_empty() || host.contains(['/', '?', '#', '@']) {
        return None;
    }
    let mut link = String::from("baylee://gateway/add?origin=");
    for byte in origin.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            link.push(char::from(byte));
        } else {
            let _ = write!(link, "%{byte:02X}");
        }
    }
    Some(link)
}

/// The directory in the order the pages recommend it: the gateways online
/// before those that are not, among each Central's own order (the origin
/// it calls official first, unmarked), then the busier before the quieter.
/// The sort is stable, so what ties stays as Central listed it. This is the
/// order without script and what `directory.js` calls "Recommended".
#[must_use]
pub fn recommended(all: &[Gateway]) -> Vec<&Gateway> {
    let mut order: Vec<&Gateway> = all.iter().collect();
    order.sort_by_key(|gateway| {
        let players = gateway
            .activity
            .filter(|_| gateway.online)
            .map_or(0, |now| now.players);
        (
            !gateway.online,
            !gateway.official,
            std::cmp::Reverse(players),
        )
    });
    order
}

/// The version of the newest release (`v0.2.0-beta.o1` without its `v`),
/// which a gateway's own version is held against: one that says exactly
/// this is marked current. Nothing is ever marked old: a gateway may run
/// a build newer than the release, and the suffixes do not order.
#[must_use]
pub fn newest<'a>(cx: &Context<'a>) -> Option<&'a str> {
    let tag = cx.data.release.as_ref()?.tag.as_str();
    Some(tag.strip_prefix('v').unwrap_or(tag))
}

/// A number as a tile (`.dir-stat`): its glyph and value over its label,
/// and after the value what it is a part of ("5 / 7").
pub fn stat_tile(
    glyph: &'static str,
    label: &str,
    value: String,
    of: Option<String>,
) -> impl IntoView + use<> {
    let of = of.map(|all| view! { <span class="dir-stat-of">{format!("/ {all}")}</span> });
    view! {
        <div class="dir-stat glass">
            <dt>{label.to_owned()}</dt>
            <dd><span class="dir-stat-mark">{icon(glyph)}</span><span class="num">{value}</span>{of}</dd>
        </div>
    }
}

/// The directory in four numbers, on the start page and above the
/// directory: the gateways online of those listed, and what the online
/// ones say is happening on them, added up (only while one says so: a
/// number nobody reported is never drawn as a zero).
pub fn gateway_totals(lang: Lang, all: &[Gateway]) -> impl IntoView + use<> {
    let count = |n: usize| words::number(lang, u64::try_from(n).unwrap_or(u64::MAX));
    let tile = stat_tile;
    let online = all.iter().filter(|gateway| gateway.online).count();
    let now = data::activity_of(all).map(|(players, _, tables, games)| {
        view! {
            {tile(icons::USERS, words::gw_stat_players(lang), words::number(lang, players), None)}
            {tile(icons::SWORDS, words::gw_stat_games(lang), words::number(lang, games), None)}
            {tile(icons::LAYOUT_DASHBOARD, words::gw_stat_tables(lang), words::number(lang, tables), None)}
        }
    });
    let tiles = if now.is_some() { "4" } else { "1" };
    view! {
        <dl class="dir-stats" data-count=tiles aria-label=words::gw_stats(lang)>
            {tile(icons::SERVER, words::gw_stat_online(lang), count(online), Some(count(all.len())))}
            {now}
        </dl>
    }
}

/// The share of a gateway's players who sit in a game, in whole per cent
/// and in twentieths for the bar (`data-load`, which the stylesheet turns
/// into a width: a page of this site carries no inline style). A gateway
/// that claims more players in games than players is held at all of them.
fn load(players: u32, playing: u32) -> (u64, u64) {
    let players = u64::from(players.max(1));
    let playing = u64::from(playing).min(players);
    (
        (playing * 100 + players / 2) / players,
        (playing * 20 + players / 2) / players,
    )
}

/// A gateway's mark: the first letter or digit of its name on one of six
/// tints, the same for the same address everywhere (as a person's face is
/// in the chat); the server glyph where a name has neither.
fn mark(gateway: &Gateway) -> impl IntoView + use<> {
    let tint = gateway.origin.bytes().fold(0_u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    }) % 6;
    let letter = gateway
        .name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect::<String>());
    let class = if gateway.online {
        format!("gw-mark gw-tint-{tint}")
    } else {
        "gw-mark".to_owned()
    };
    view! {
        <span class=class aria-hidden="true">
            {match letter {
                Some(letter) => letter.into_any(),
                None => icon(icons::SERVER).into_any(),
            }}
        </span>
    }
}

/// An address as it may break: before a dot and before a port's colon,
/// never inside a name (its end often tells two apart, so it is never cut).
fn address(host: &str) -> impl IntoView + use<> {
    let mut parts = vec![String::new()];
    for c in host.chars() {
        if matches!(c, '.' | ':') && parts.last().is_some_and(|part| !part.is_empty()) {
            parts.push(String::new());
        }
        if let Some(part) = parts.last_mut() {
            part.push(c);
        }
    }
    parts
        .into_iter()
        .enumerate()
        .map(|(at, part)| view! { {(at > 0).then(|| view! { <wbr /> })}{part} })
        .collect_view()
}

/// The list's head: what each column of a row is. In the directory
/// (`sortable`) the columns it sorts by are buttons that sort by them (the
/// menu's choices, so a press here shows there), and `directory.js` shows
/// the head while the list is asked for; on the start page it is words
/// alone, for the eye (each figure of a row keeps its own word for a
/// screen reader). Drawn only over rows (`gateways.css`).
pub fn gateway_columns(lang: Lang, sortable: bool) -> impl IntoView + use<> {
    let by = move |value: &'static str, label: &'static str| {
        if sortable {
            view! {
                <button type="button" class="dir-col" aria-pressed="false" data-sort-by=value>
                    <span>{label}</span>{icon(icons::ARROW_UP_DOWN)}
                </button>
            }
            .into_any()
        } else {
            view! { <span class="dir-col">{label}</span> }.into_any()
        }
    };
    let plain = |label: &'static str| view! { <span class="dir-col">{label}</span> };
    let cells = view! {
        {by("name", words::gw_col_gateway(lang))}
        {plain(words::gw_col_state(lang))}
        <span class="dir-cols-now">
            {by("players", words::gw_fig_players(lang))}
            {plain(words::gw_fig_playing(lang))}
            {by("tables", words::gw_fig_tables(lang))}
            {plain(words::gw_fig_games(lang))}
        </span>
        {by("version", words::gws_version(lang))}
        <span class="dir-col"></span>
    };
    if sortable {
        view! { <div class="dir-cols" hidden=true role="group" aria-label=words::gw_sort(lang) data-columns="">{cells}</div> }
            .into_any()
    } else {
        view! { <div class="dir-cols" aria-hidden="true">{cells}</div> }.into_any()
    }
}

/// A gateway, on the start page and in the directory: a card, and where
/// the list is asked for and has the room, a row of it (`gateways.css`).
/// Its name and version are the operator's words, shown as text. No
/// gateway is marked as official (owner, 12.11.2026).
///
/// What it shows is what Central has: the name, the address (the host
/// alone under a lock where it is `https`, which the copy button gives
/// whole), whether a heartbeat arrived lately, the four counts it reports
/// with the share of its players in a game, its version, marked current
/// when it is exactly `newest`, and three actions: the client's link (only
/// while it is online: an offline gateway's link would open a client that
/// then finds nobody there), copying the address (`boot.js`, `[data-copy]`,
/// shown only where the browser can copy) and its website.
///
/// `at` makes the card's id, by which its actions are described with its
/// name; `h2` names the card with a second-level heading (the directory,
/// right under the page's title), else a third (the start page's section).
pub fn gateway_card(
    lang: Lang,
    gateway: &Gateway,
    at: usize,
    newest: Option<&str>,
    h2: bool,
) -> impl IntoView + use<> {
    let id = format!("gw-{at}");
    let state = if gateway.online {
        view! { <p class="gw-state pill ok"><span class="dot ok live" aria-hidden="true"></span>{words::gws_online(lang)}</p> }.into_any()
    } else {
        view! { <p class="gw-state pill off"><span class="dot off" aria-hidden="true"></span>{words::gws_offline(lang)}</p> }.into_any()
    };
    let current = newest.is_some_and(|newest| newest == gateway.version);
    let version = view! {
        <p class="gw-version">
            <span class="gw-label">{words::gws_version(lang)}</span>
            <code translate="no">{gateway.version.clone()}</code>
            {current.then(|| view! {
                <span class="pill ok gw-current" title=words::gw_current_title(lang)>{icon(icons::CHECK)}{words::gw_current(lang)}</span>
            })}
        </p>
    };
    let find = format!("{} {}", gateway.name, gateway.origin).to_lowercase();
    // what the directory sorts and narrows by (`directory.js`)
    let flag = |on: bool| if on { "true" } else { "false" };
    let counted = gateway.activity.filter(|_| gateway.online);
    // a long name is held to two lines beside others (`gateways.css`); the
    // pointer shows it whole
    let name = gateway.name.clone();
    let whole = gateway.name.clone();
    let name = if h2 {
        view! { <h2 class="gw-name" id=id.clone() title=whole><bdi>{name}</bdi></h2> }.into_any()
    } else {
        view! { <h3 class="gw-name" id=id.clone() title=whole><bdi>{name}</bdi></h3> }.into_any()
    };
    view! {
        <li class="gw reveal" class:gw-off={!gateway.online} data-find=find data-online=flag(gateway.online)
            data-current=flag(current) data-name=gateway.name.clone() data-version=gateway.version.clone()
            data-players=counted.map(|a| a.players.to_string()) data-tables=counted.map(|a| a.tables.to_string())>
            <div class="gw-id">
                {mark(gateway)}
                <div class="gw-title">
                    {name}
                    {gateway_host(lang, &gateway.origin)}
                </div>
            </div>
            {state}
            {gateway_now(lang, gateway)}
            {version}
            {gateway_actions(lang, gateway, &id)}
        </li>
    }
}

/// A gateway's address as a person reads it: the host, and that it is
/// reached encrypted (a lock, with the words for a screen reader); any
/// other origin whole.
fn gateway_host(lang: Lang, origin: &str) -> impl IntoView + use<> {
    let host = match origin.strip_prefix("https://") {
        Some(host) => view! {
            <span class="gw-lock" title=words::gw_secure(lang)>{icon(icons::LOCK)}<span class="visually-hidden">{words::gw_secure(lang)}</span></span>
            <code translate="no">{address(host)}</code>
        }
        .into_any(),
        None => view! { <code translate="no">{address(origin)}</code> }.into_any(),
    };
    view! {
        <p class="gw-host"><span class="visually-hidden">{format!("{}: ", words::gws_address(lang))}</span>{host}</p>
    }
}

/// What a gateway says is happening on it, while it is online and says so:
/// its four counts, and the share of its players in a game as a bar and a
/// sentence (a sentence alone while nobody is there). One that reports
/// nothing, or is offline, has a line in words instead: a number nobody
/// reported is never drawn as a zero.
fn gateway_now(lang: Lang, gateway: &Gateway) -> AnyView {
    let Some(now) = gateway.activity.filter(|_| gateway.online) else {
        let (glyph, said) = if gateway.online {
            (icons::INFO, words::gw_silent(lang))
        } else {
            (icons::WIFI_OFF, words::gw_away(lang))
        };
        return view! { <p class="gw-silent">{icon(glyph)}<span>{said}</span></p> }.into_any();
    };
    let figure = |glyph: &'static str, label: &'static str, value: u32| {
        view! {
            <div class="gw-fig" class:is-none={value == 0} title=label>
                <dt>{label}</dt>
                <dd>{icon(glyph)}<span class="num">{words::number(lang, u64::from(value))}</span></dd>
            </div>
        }
    };
    let share = if now.players == 0 {
        view! { <p class="gw-load">{words::gw_load_empty(lang)}</p> }.into_any()
    } else {
        let (percent, steps) = load(now.players, now.playing);
        view! {
            <p class="gw-load">
                <span class="gw-load-bar" data-load=steps.to_string() aria-hidden="true"></span>
                <span class="gw-load-say num">{words::gw_load(lang, &words::number(lang, percent))}</span>
            </p>
        }
        .into_any()
    };
    view! {
        <dl class="gw-now" aria-label=words::gws_now(lang)>
            {figure(icons::USERS, words::gw_fig_players(lang), now.players)}
            {figure(icons::SWORDS, words::gw_fig_playing(lang), now.playing)}
            {figure(icons::LAYOUT_DASHBOARD, words::gw_fig_tables(lang), now.tables)}
            {figure(icons::GAMEPAD_2, words::gw_fig_games(lang), now.games)}
        </dl>
        {share}
    }
    .into_any()
}

/// What to do with a gateway: the client's link, only while it is online
/// (an offline gateway's link would open a client that then finds nobody
/// there) and only for an origin the client takes; copying its address
/// (`boot.js`, `[data-copy]`: shown only where the browser can copy, its
/// hidden words are the button's name and say "Copied" for a moment); and
/// its website. Each is described by the gateway's name (`id`).
fn gateway_actions(lang: Lang, gateway: &Gateway, id: &str) -> impl IntoView + use<> {
    let open = client_link(&gateway.origin)
        .filter(|_| gateway.online)
        .map(|link| {
            let origin = gateway.origin.clone();
            view! {
                <a class="button gw-join" href=link data-gw-open=origin aria-describedby=id.to_owned()>
                    {icon(icons::PLAY)}<span>{words::gws_open_client(lang)}</span>
                </a>
            }
        });
    view! {
        <div class="gw-actions">
            {open}
            <button type="button" class="round-btn gw-copy" hidden=true title=words::gws_copy(lang) aria-describedby=id.to_owned()
                data-copy=gateway.origin.clone() data-copied-label=words::gws_copied_short(lang) data-copied-said=words::gws_copied(lang) data-copy-failed=words::gws_copy_failed(lang)>
                {solid::icon_as(solid::COPY, "copy-idle")}{solid::icon_as(solid::CHECK, "copy-done")}<span class="visually-hidden">{words::gws_copy(lang)}</span>
            </button>
            <a class="round-btn gw-site" href=gateway.website.clone() target="_blank" rel="noopener noreferrer nofollow"
                title=words::gws_website(lang) aria-label=words::gws_website(lang) aria-describedby=id.to_owned()>
                {icon(icons::EXTERNAL_LINK)}
            </a>
        </div>
    }
}

/// The start page's gateways: what playing online takes, the directory in
/// four numbers, its first four gateways in the recommended order (those
/// online, Central's own order, the busiest) as the directory shows them,
/// rows where the screen is wide and cards below, and the way to all of
/// them. Nothing here needs script: `directory.js` is the directory's.
fn gateways(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let all = cx.data.gateways.as_deref();
    let host = format!("{}#host", Page::Gateways.path(lang));
    let offline = rich(words::hero_offline(lang), move |tag| {
        (tag == "host").then(|| host.clone())
    });
    let code = lang.code();
    let account = rich(words::hero_account(lang), move |tag| match tag {
        "register" => Some(format!("/{code}/register")),
        "signin" => Some(format!("/{code}/signin")),
        _ => None,
    });
    let listed = all.unwrap_or_default();
    let said = match all {
        Some([]) => Some(words::gw_none(lang)),
        Some(_) => None,
        None => Some(words::gws_failed(lang)),
    }
    .map(|said| view! { <p class="small hgw-count">{said}</p> });
    let newest = newest(cx);
    let shown: Vec<_> = recommended(listed).into_iter().take(4).collect();
    let board = (!shown.is_empty()).then(|| {
        let n = shown.len();
        let cards = shown
            .into_iter()
            .enumerate()
            .map(|(at, gateway)| gateway_card(lang, gateway, at, newest, false))
            .collect_view();
        let download = Page::Download.path(lang);
        let hint = rich(words::gw_play_hint(lang), move |tag| {
            (tag == "download").then(|| download.clone())
        });
        view! {
            {gateway_totals(lang, listed)}
            {crate::site::strip::rest(cx)}
            {gateway_columns(lang, false)}
            <ul class="gateways hgw-list stagger" data-view="list" data-count=n.to_string()>{cards}</ul>
            <p class="small gw-hint">{hint}</p>
        }
    });
    let every = all.filter(|all| !all.is_empty()).map(|all| {
        view! { <span class="chip-n num">{words::number(lang, u64::try_from(all.len()).unwrap_or(u64::MAX))}</span> }
    });
    view! {
        <section class="band" id="gateways" aria-labelledby="gw-title">
            <div class="wrap">
                {section_head(words::gw_eyebrow(lang), words::gw_title(lang), "gw-title")}
                <p class="lead">{words::home_gw_lead(lang)}</p>
                // what playing online takes, before the gateways themselves:
                // what works without an account, and how to get one
                <div class="play-notes">
                    <p class="play-note glass">{icon(icons::WIFI_OFF)}<span>{offline}</span></p>
                    <p class="play-note glass" data-signed-out="">{icon(icons::USER_PLUS)}<span>{account}</span></p>
                </div>
                {said}
                {board}
                <p class="hgw-foot">
                    <a class="button button-ghost hgw-all" href=Page::Gateways.path(lang)>
                        <span>{words::beta_open(lang)}</span>{every}{icon(icons::ARROW_RIGHT)}
                    </a>
                    <a class="button button-ghost" href=format!("{}#host", Page::Gateways.path(lang))>{words::beta_own(lang)}</a>
                </p>
            </div>
        </section>
    }
}

/// Writing to the people behind Baylee: the channels, and the form, on the
/// contact page. `reports` is where "Reports & privacy" leads.
pub fn contact_columns(lang: Lang, reports: String) -> impl IntoView + use<> {
    let impressum = Page::Impressum.path(lang);
    let operator = rich(words::contact_operator(lang), move |tag| {
        (tag == "impressum").then(|| impressum.clone())
    });
    let privacy = Page::Privacy.path(lang);
    let note = rich(words::contact_privacy(lang), move |tag| {
        (tag == "privacy").then(|| privacy.clone())
    });
    let channel = |href: String, glyph: &'static str, name: &'static str, what: &'static str| {
        view! {
            <li>
                <a
                    class="glass"
                    href=href.clone()
                    target=href.starts_with("https://").then_some("_blank")
                    rel=href.starts_with("https://").then_some("noopener noreferrer")
                >
                    {solid::icon(glyph)}
                    <span>{name}<small>{what}</small></span>
                </a>
            </li>
        }
    };
    view! {
        <div class="two-col">
            <div class="reveal">
                <p>{words::contact_intro(lang)}</p>
                <p>{plain(words::contact_f8(lang))}</p>
                <ul class="channels">
                    {channel(DISCORD.to_owned(), solid::DISCORD, "Discord", words::contact_discord(lang))}
                    {channel(WHATSAPP.to_owned(), solid::WHATSAPP, "WhatsApp", words::contact_whatsapp_sub(lang))}
                    {channel(format!("{REPOSITORY}/issues"), solid::GITHUB, words::contact_issues(lang), words::contact_issues_sub(lang))}
                    {channel(reports, solid::CHAT, words::contact_reports_title(lang), words::contact_reports_sub(lang))}
                </ul>
                <p class="small">{operator}</p>
            </div>
            <div class="contact-card glass reveal">
                <ContactForm lang=lang />
                <noscript><p class="notice">{words::contact_noscript(lang)}</p></noscript>
                <p class="small privacy-note">{note}</p>
            </div>
        </div>
    }
}

/// The open-source promise, and the repository as it stands: at the end of
/// the technology guide.
pub(super) fn source(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let repo = &cx.data.repo;
    let rules = rich(words::source_rust(lang), |tag| match tag {
        "agents" => Some(format!("{REPOSITORY}/blob/main/AGENTS.md")),
        "claude" => Some(format!("{REPOSITORY}/blob/main/CLAUDE.md")),
        _ => None,
    });
    let actions = format!("{REPOSITORY}/actions/workflows/ci.yml?query=branch%3Amain");
    let ci = match repo.ci {
        Some(passed) => {
            let (class, word) = if passed {
                ("dot ok", words::ci_passing(lang))
            } else {
                ("dot bad", words::ci_failing(lang))
            };
            view! { <a href=actions target="_blank" rel="noopener noreferrer"><span class=class aria-hidden="true"></span>{word}</a> }.into_any()
        }
        None => "–".into_any(),
    };
    let commit = match &repo.commit {
        Some((sha, date)) => {
            let subject = repo
                .subject
                .clone()
                .map(|subject| view! { " · " <bdi class="small">{subject}</bdi> });
            view! {
                <a href=format!("{REPOSITORY}/commit/{sha}") target="_blank" rel="noopener noreferrer" translate="no">{sha.clone()}</a>
                " · "{format::date(lang, date)}
                {subject}
            }
            .into_any()
        }
        None => "–".into_any(),
    };
    let count = |value: Option<u64>, href: String| {
        match value {
        Some(value) => view! { <a href=href target="_blank" rel="noopener noreferrer" class="num">{words::number(lang, value)}</a> }.into_any(),
        None => "–".into_any(),
    }
    };
    let stars = count(repo.stars, format!("{REPOSITORY}/stargazers"));
    let issues = count(repo.issues, format!("{REPOSITORY}/issues"));
    let link = |href: String, words: AnyView| {
        view! { <a class="button button-ghost" href=href target="_blank" rel="noopener noreferrer">{words}</a> }
    };
    view! {
        <section class="band" id="source" aria-labelledby="source-title">
            <div class="wrap">
                {section_head(words::source_eyebrow(lang), words::source_title(lang), "source-title")}
                <div class="two-col">
                    <div class="reveal">
                        <p class="promise">{words::source_promise(lang)}</p>
                        <p>{rules}</p>
                        <p class="links-row">
                            {link(REPOSITORY.to_owned(), view! { {solid::icon(solid::GITHUB)}<span translate="no">"github.com/AceVik/baylee"</span> }.into_any())}
                            {link(CENTRAL_REPOSITORY.to_owned(), view! { {solid::icon(solid::GITHUB)}<span>{words::open_central(lang)}</span> }.into_any())}
                            {link(DISCORD.to_owned(), view! { {solid::icon(solid::DISCORD)}<span>{words::source_discord(lang)}</span> }.into_any())}
                            {link(WHATSAPP.to_owned(), view! { {solid::icon(solid::WHATSAPP)}<span>{words::source_whatsapp(lang)}</span> }.into_any())}
                            {link(format!("{REPOSITORY}/blob/main/LICENSE"), view! { <span translate="no">"AGPL-3.0"</span> }.into_any())}
                            {link(format!("{REPOSITORY}/blob/main/docs/architecture.md"), view! { <span>{words::source_architecture(lang)}</span> }.into_any())}
                        </p>
                    </div>
                    <div class="repo-card glass reveal">
                        <h3>{words::source_repo_title(lang)}</h3>
                        <dl class="kv">
                            <div><dt>{words::strip_ci(lang)}</dt><dd>{ci}</dd></div>
                            <div><dt>{words::strip_commit(lang)}</dt><dd>{commit}</dd></div>
                            <div><dt>{words::source_stars(lang)}</dt><dd>{stars}</dd></div>
                            <div><dt>{words::source_issues(lang)}</dt><dd>{issues}</dd></div>
                        </dl>
                        <p class="small">{words::source_note(lang)}</p>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// Baylee's album: a book the big logo opens (no page of its own, owner
/// 10.11.2026), as the old site drew it: her photographs on the left, her
/// story on the right, one chapter at a time. The server writes the whole
/// book; `home.js` turns its pages (without it every chapter stands one
/// after the other). Photographs load only once the album is open: lazy
/// images in a closed dialog are not fetched.
fn album(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let assets = cx.assets;
    let count = CHAPTERS.len();
    let photos = PHOTOS
        .iter()
        .enumerate()
        .map(|(at, (n, caption, width, height))| {
            let later = at > 0;
            view! {
                <img
                    class=format!("focal-{n}")
                    src=assets.url(&format!("img/memorial/baylee-{n}.jpg"))
                    data-full=assets.url(&format!("img/memorial/full/baylee-{n}.jpg"))
                    width=width.to_string()
                    height=height.to_string()
                    alt=caption(lang)
                    loading="lazy"
                    decoding="async"
                    hidden=later
                />
            }
        })
        .collect_view();
    let (tabs, chapters) = story(lang);
    view! {
        <dialog id="album" data-nosnippet="" class="book album" aria-labelledby="album-title" data-photos=PHOTOS.len().to_string()>
            <header class="album-masthead">
                <div class="album-light" aria-hidden="true"></div>
                {pictures::CLOUD.view(assets, "8.5rem", ("", Some("album-cloud")), "", When::Near)}
                <div class="album-heading">
                    <p class="eyebrow">{words::baylee_eyebrow(lang)}</p>
                    <h2 id="album-title">{words::site_name(lang)}</h2>
                    <p class="album-love">{words::baylee_story_title(lang)}</p>
                    <p class="album-dates">{words::baylee_together(lang)}</p>
                </div>
                <form method="dialog">
                    <button type="submit" class="round-btn dialog-close album-dismiss" aria-label=words::baylee_close(lang) title=words::baylee_close(lang)>
                        {icon(icons::X)}
                    </button>
                </form>
            </header>
            <div class="album-layout">
                <figure class="album-photo">
                    <button type="button" class="album-photo-open" commandfor="photo-viewer" command="show-modal" aria-haspopup="dialog">
                        <span class="photo-preview">{photos}</span>
                        <span class="photo-open-hint">{words::baylee_photo_open(lang)}" ↗"</span>
                    </button>
                    <div class="album-photo-caption">
                        <figcaption aria-live="polite" data-caption="">{words::baylee_photo1(lang)}</figcaption>
                        <div class="album-controls">
                            <button type="button" class="round-btn" data-photo-step="-1" aria-label=words::baylee_previous(lang)>
                                <span aria-hidden="true">"←"</span>
                            </button>
                            <span class="num" aria-hidden="true" data-photo-count="">{format!("1 / {}", PHOTOS.len())}</span>
                            <button type="button" class="round-btn" data-photo-step="1" aria-label=words::baylee_next(lang)>
                                <span aria-hidden="true">"→"</span>
                            </button>
                        </div>
                        <p class="album-photo-note">{words::baylee_photos(lang)}</p>
                    </div>
                </figure>
                <div class="album-reading">
                    <div class="chapter-nav" role="tablist" aria-label=words::baylee_chapters(lang)>{tabs}</div>
                    <div class="story-leaves">
                        <article class="story-page" tabindex="0">{chapters}</article>
                    </div>
                    <footer class="chapter-footer">
                        <button type="button" class="button button-ghost" data-chapter-step="-1" disabled=true aria-label=words::baylee_chapter_previous(lang)>
                            <span aria-hidden="true">"← "</span>
                            <span>{words::baylee_chapter_previous(lang)}</span>
                        </button>
                        <span class="chapter-count num" aria-live="polite" data-chapter-count="">{format!("1 / {count}")}</span>
                        <button type="button" class="button button-ghost" data-chapter-step="1" aria-label=words::baylee_chapter_next(lang)>
                            <span>{words::baylee_chapter_next(lang)}</span>
                            <span aria-hidden="true">" →"</span>
                        </button>
                    </footer>
                </div>
            </div>
        </dialog>
        {viewer(lang, assets.url("img/memorial/full/baylee-1.jpg"))}
    }
}

/// The story's tabs and its chapters, every chapter written out.
fn story(lang: Lang) -> (impl IntoView + use<>, impl IntoView + use<>) {
    let count = CHAPTERS.len();
    let tabs = CHAPTERS
        .iter()
        .enumerate()
        .map(|(at, (title, _))| {
            let first = at == 0;
            view! {
                <button
                    type="button"
                    role="tab"
                    id=format!("chapter-tab-{}", at + 1)
                    aria-controls=format!("chapter-{}", at + 1)
                    aria-selected=if first { "true" } else { "false" }
                    tabindex=if first { "0" } else { "-1" }
                    aria-label=format!("{:02} · {}", at + 1, title(lang))
                    title=title(lang)
                >
                    {format!("{:02}", at + 1)}
                </button>
            }
        })
        .collect_view();
    let chapters = CHAPTERS
        .iter()
        .enumerate()
        .map(|(at, (title, body))| {
            view! {
                <section
                    class="story-ink"
                    id=format!("chapter-{}", at + 1)
                    role="tabpanel"
                    aria-labelledby=format!("chapter-tab-{}", at + 1)
                >
                    <p class="eyebrow">{format!("{} · {} / {count}", words::baylee_chapters(lang), at + 1)}</p>
                    <h3>{title(lang)}</h3>
                    {paragraphs(body(lang))}
                    <p class="story-flower" aria-hidden="true">"❧"</p>
                </section>
            }
        })
        .collect_view();
    (tabs, chapters)
}

/// The full photograph, larger, to zoom into and move about.
fn viewer(lang: Lang, full: String) -> impl IntoView + use<> {
    view! {
        <dialog id="photo-viewer" class="book photo-viewer" aria-label=words::baylee_photos(lang)>
            <header class="photo-viewer-header">
                <p data-viewer-caption="">{words::baylee_photo1(lang)}</p>
                <form method="dialog">
                    <button type="submit" class="round-btn dialog-close" aria-label=words::baylee_photo_close(lang) title=words::baylee_photo_close(lang)>
                        {icon(icons::X)}
                    </button>
                </form>
            </header>
            <div class="photo-viewport" data-viewport="">
                <img src=full alt=words::baylee_photo1(lang) width="787" height="1400" loading="lazy" decoding="async" draggable="false" data-viewer-image="" />
            </div>
            <footer class="photo-viewer-tools">
                <div class="photo-step-controls">
                    <button type="button" class="round-btn" data-photo-step="-1" aria-label=words::baylee_previous(lang)>
                        <span aria-hidden="true">"←"</span>
                    </button>
                    <span class="num" data-photo-count="">"1 / 10"</span>
                    <button type="button" class="round-btn" data-photo-step="1" aria-label=words::baylee_next(lang)>
                        <span aria-hidden="true">"→"</span>
                    </button>
                </div>
                <div class="photo-zoom-controls">
                    <button type="button" class="round-btn" data-zoom="-1" aria-label=words::baylee_zoom_out(lang) disabled=true>
                        <span aria-hidden="true">"−"</span>
                    </button>
                    <output class="num" aria-live="polite" data-zoom-level="">"100 %"</output>
                    <button type="button" class="round-btn" data-zoom="1" aria-label=words::baylee_zoom_in(lang)>
                        <span aria-hidden="true">"+"</span>
                    </button>
                    <button type="button" class="button button-ghost" data-zoom="0">{words::baylee_fit(lang)}</button>
                </div>
            </footer>
        </dialog>
    }
}
