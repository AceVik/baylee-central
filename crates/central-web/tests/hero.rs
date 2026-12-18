//! The start page's first screen says what Baylee is and shows the game
//! (owner, 18.12.2026): the heading names the fan client, the game it is
//! for and its rules engine; a recording of the table stands beside the
//! words where the build has one, drawn whole, at one scale, credited, and
//! fetched without taking the painting's place as the page's largest paint
//! (Baylee's `docs/legal.md` §3, "Recordings of the game show its card
//! images"). The news of the newest releases follow, each with its
//! recording once one is made.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use central_web::data::machine;
use central_web::site::{Asset, Assets, Context, Page, Snapshot, render};
use central_web::words::{self, Lang};

fn style(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("style")
            .join(name),
    )
    .expect("stylesheet")
}

/// A build that wrote these logical files.
fn assets(names: &[&str]) -> Assets {
    let files: BTreeMap<String, Asset> = names
        .iter()
        .map(|name| {
            (
                (*name).to_owned(),
                Asset {
                    url: format!("/assets/{name}"),
                    integrity: String::new(),
                },
            )
        })
        .collect();
    Assets {
        files,
        ..Assets::default()
    }
}

fn start_page(lang: Lang, assets: &Assets) -> String {
    let data = Snapshot::default();
    render(
        Page::Home,
        &Context {
            lang,
            origin: "https://baylee.app",
            assets,
            data: &data,
            machine: machine("", None, None, None),
            verification: None,
        },
    )
}

/// The part of `html` from `from` to the next `until`.
fn part<'a>(html: &'a str, from: &str, until: &str) -> &'a str {
    let at = html.find(from).expect("the part");
    let rest = &html[at..];
    &rest[..rest.find(until).expect("its end")]
}

/// The value of the attribute `name` in `tag`.
fn attribute(tag: &str, name: &str) -> String {
    let key = format!(" {name}=\"");
    let from = tag.find(&key).expect("the attribute") + key.len();
    tag[from..from + tag[from..].find('"').expect("its end")].to_owned()
}

/// The `<img` tag inside `html`.
fn img(html: &str) -> &str {
    let at = html.find("<img").expect("a picture");
    &html[at..at + html[at..].find('>').expect("the tag's end")]
}

const DUEL: [&str; 6] = [
    "media/shot-table-duel-640.webp",
    "media/shot-table-duel-1200.webp",
    "media/shot-table-duel-640.avif",
    "media/shot-table-duel-1200.avif",
    "media/shot-table-duel-still-640.avif",
    "media/shot-table-duel-still-1200.avif",
];

const HERO: [&str; 4] = [
    "media/shot-hero-640.webp",
    "media/shot-hero-1200.webp",
    "media/shot-hero-640.avif",
    "media/shot-hero-1200.avif",
];

#[test]
fn the_heading_says_what_baylee_is_in_every_language() {
    let none = Assets::default();
    for lang in Lang::ALL {
        let html = start_page(lang, &none);
        let heading = part(&html, "<h1", "</h1>");
        assert!(heading.contains("Baylee"), "{lang:?}: {heading}");
        let title = part(&html, "<title>", "</title>");
        assert!(title.starts_with("<title>Baylee"), "{lang:?}: {title}");
        assert!(title.contains("MTG"), "{lang:?}: {title}");
    }
    let english = start_page(Lang::En, &none);
    let heading = part(&english, "<h1", "</h1>");
    for words in ["Magic: The Gathering", "fan client", "rules engine"] {
        assert!(heading.contains(words), "{heading}");
    }
    assert!(part(&english, "<title>", "</title>").contains("MTG rules engine"));
    assert!(
        english.contains(
            "<meta name=\"description\" content=\"Free Magic: The Gathering rules engine"
        )
    );
    let german = start_page(Lang::De, &none);
    let heading = part(&german, "<h1", "</h1>");
    for words in ["Magic: The Gathering", "Fan-Client", "Regel-Engine"] {
        assert!(heading.contains(words), "{heading}");
    }
    assert!(part(&german, "<title>", "</title>").contains("MTG-Regel-Engine"));
    // the game's structured data carries the same words, and claims no rating
    assert!(english.contains("\"keywords\":\"MTG rules engine, Magic: The Gathering rules engine"));
    assert!(english.contains("\"inLanguage\":[\"en\",\"de\""));
}

#[test]
fn without_a_recording_the_hero_is_its_words_alone() {
    let html = start_page(Lang::En, &Assets::default());
    assert!(!html.contains("class=\"hero-shot\""));
    assert!(!html.contains("has-shot"));
    // the painting stays the page's one preloaded picture
    assert_eq!(html.matches("rel=\"preload\" as=\"image\"").count(), 1);
}

#[test]
fn the_hero_shows_the_duel_until_its_own_recording_exists() {
    let duel = assets(&DUEL);
    let html = start_page(Lang::En, &duel);
    let figure = part(&html, "<figure class=\"hero-shot\">", "</figure>");
    assert!(html.contains("class=\"hero-inner has-shot\""));
    // the still, never the moving AVIF: one scale, no motion
    assert!(
        figure.contains("media/shot-table-duel-still-640.avif 640w"),
        "{figure}"
    );
    assert!(
        !figure.contains("media/shot-table-duel-640.avif"),
        "{figure}"
    );
    let picture = img(figure);
    assert_eq!(attribute(picture, "width"), "1200");
    assert_eq!(attribute(picture, "height"), "703");
    assert_eq!(attribute(picture, "alt"), words::shot_duel_alt(Lang::En));
    assert!(!picture.contains("fetchpriority"), "{picture}");
    assert!(!picture.contains("loading=\"lazy\""), "{picture}");
    // the credit stands beside the card images, in the figure itself
    assert!(figure.contains(words::shots_credit(Lang::En)), "{figure}");
    // the painting keeps the preload; the recording is not preloaded too
    assert_eq!(html.matches("rel=\"preload\" as=\"image\"").count(), 1);
    // the recording follows the heading, before the lead and the download
    // (on a phone the picture then stands in the first screen)
    let heading = html.find("<h1").expect("the heading");
    let shot = html.find("class=\"hero-shot\"").expect("the recording");
    let lead = html.find("class=\"lead\"").expect("the lead");
    let download = html.find("class=\"dl\"").expect("the download");
    assert!(heading < shot && shot < lead && lead < download);

    let both: Vec<&str> = DUEL.iter().chain(HERO.iter()).copied().collect();
    let html = start_page(Lang::De, &assets(&both));
    let figure = part(&html, "<figure class=\"hero-shot\">", "</figure>");
    assert!(figure.contains("media/shot-hero-1200.webp"), "{figure}");
    assert!(figure.contains("media/shot-hero-640.avif 640w"), "{figure}");
    assert!(!figure.contains("table-duel"), "{figure}");
    assert_eq!(
        attribute(img(figure), "alt"),
        words::hero_shot_alt(Lang::De)
    );
}

#[test]
fn the_hero_s_recording_is_offered_at_the_widths_hero_css_draws_it() {
    let hero = style("hero.css");
    // drawn at most 36rem in the column, 42rem beside the words from 1100 px
    assert!(hero.contains("inline-size: min(100%, 36rem);"));
    assert!(hero.contains("@media (min-width: 1100px) {\n  .hero-inner.has-shot {"));
    assert!(hero.contains("inline-size: min(100%, 42rem);"));
    let html = start_page(Lang::En, &assets(&DUEL));
    let sizes = attribute(
        img(part(&html, "<figure class=\"hero-shot\">", "</figure>")),
        "sizes",
    );
    assert_eq!(
        sizes,
        "(min-width: 1100px) min(46vw, 42rem), (max-width: 600px) 92vw, min(88vw, 36rem)"
    );
    // nothing of ours lies on it: it stands above the hero's fading foot
    let rule = &hero[hero.find("\n.hero-shot {").expect("its rule")..];
    let rule = &rule[..rule.find('}').expect("the rule's end")];
    assert!(rule.contains("z-index: 2;"), "{rule}");
    let img_rule = &hero[hero.find("\n.hero-shot img {").expect("its picture's rule")..];
    let img_rule = &img_rule[..img_rule.find('}').expect("the rule's end")];
    for touched in ["filter", "opacity", "animation", "transform", "object-fit"] {
        assert!(!img_rule.contains(touched), "{touched}: {img_rule}");
    }
}

#[test]
fn the_news_show_their_recordings_once_they_exist() {
    let html = start_page(Lang::En, &Assets::default());
    let band = part(&html, "id=\"new\"", "</section>");
    assert_eq!(band.matches("<li ").count(), 5, "{band}");
    assert!(!band.contains("<img"), "{band}");
    assert!(!band.contains(words::shots_credit(Lang::En)), "{band}");
    for href in [
        "href=\"/en/features#features-adventure\"",
        "href=\"/en/features#features-table\"",
        "href=\"/en/technology#technology-pgo\"",
    ] {
        assert!(band.contains(href), "{href}");
    }
    let adventure = assets(&[
        "media/shot-adventure-640.webp",
        "media/shot-adventure-1200.webp",
        "media/shot-adventure-640.avif",
        "media/shot-adventure-1200.avif",
    ]);
    let html = start_page(Lang::En, &adventure);
    let band = part(&html, "id=\"new\"", "</section>");
    assert_eq!(band.matches("<img").count(), 1, "{band}");
    let picture = img(band);
    assert_eq!(attribute(picture, "width"), "1200");
    assert_eq!(attribute(picture, "height"), "703");
    assert_eq!(
        attribute(picture, "alt"),
        words::new_adventure_alt(Lang::En)
    );
    assert!(
        band.contains("media/shot-adventure-640.avif 640w"),
        "{band}"
    );
    // the world holds no card image, and so needs no credit for one
    assert!(!band.contains(words::shots_credit(Lang::En)), "{band}");
    // the card with a recording does not fade in; the others still do
    assert!(band.contains("class=\"glass has-shot\""), "{band}");
    assert_eq!(band.matches("class=\"glass reveal\"").count(), 4, "{band}");
    // the table's entrance shows the decks, and their card images get the credit
    let both = assets(&[
        "media/shot-adventure-640.webp",
        "media/shot-adventure-1200.webp",
        "media/shot-table-entrance-640.webp",
        "media/shot-table-entrance-1200.webp",
    ]);
    let html = start_page(Lang::En, &both);
    let band = part(&html, "id=\"new\"", "</section>");
    assert_eq!(band.matches("<img").count(), 2, "{band}");
    assert!(band.contains(words::shots_credit(Lang::En)), "{band}");
}

#[test]
fn beside_a_recording_the_logo_is_offered_at_the_widths_it_is_drawn() {
    let hero = style("hero.css");
    // on a phone and on a short wide screen the mark is drawn smaller there
    assert!(hero.contains(".hero-inner.has-shot .hero-logo {\n    width: min(12.5rem, 64vw);"));
    assert!(hero.contains(".hero-inner.has-shot .hero-logo {\n    width: min(11rem, 24vw);"));
    assert!(hero.contains("@media (min-width: 1100px) and (max-height: 800px) {"));
    let logo = |html: &str| {
        let at = html.find("class=\"hero-logo\"").expect("the logo");
        let start = html[..at].rfind("<img").expect("its tag");
        let tag = &html[start..start + html[start..].find('>').expect("the tag's end")];
        attribute(tag, "sizes")
    };
    assert_eq!(
        logo(&start_page(Lang::En, &assets(&DUEL))),
        "(max-width: 480px) min(12.5rem, 64vw), (min-width: 1100px) and (max-height: 800px) min(11rem, 24vw), min(19.5rem, 72vw)"
    );
    assert_eq!(
        logo(&start_page(Lang::En, &Assets::default())),
        "(max-width: 480px) min(15.5rem, 78vw), min(19.5rem, 72vw)"
    );
}
