//! The start page's first screen says what Baylee is and shows the game
//! (owner, 18.12.2026): the heading names the fan client, the game it is
//! for and its rules engine; a recording of the table stands beside the
//! words where the build has one, drawn whole, at one scale, credited, and
//! fetched without taking the painting's place as the page's largest paint
//! (Baylee's `baylee:docs/legal.md` §3, "Recordings of the game show its card
//! images"). The news of the newest releases follow, two of them with
//! a picture of ours.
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
            browser: false,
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
    // it stands in the first screen: at once, never lazily
    assert_eq!(attribute(picture, "fetchpriority"), "high");
    assert!(!picture.contains("loading="), "{picture}");
    assert!(!figure.contains("data-movings"), "{figure}");
    // the duel's AVIF is a still: offered whatever motion the reader asked for
    assert!(!figure.contains("media=\""), "{figure}");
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

/// What is new shows two pictures of our own, a painting and the client's
/// book: sized, described, lazy, and without a card image, so no credit is
/// owed under them. Every card of the page leads to a page that tells more.
#[test]
fn the_news_show_the_tavern_and_the_book() {
    for lang in Lang::ALL {
        let html = start_page(lang, &Assets::default());
        let band = part(&html, "id=\"new\"", "</section>");
        // no release here has Android's package, so its card is not there
        assert_eq!(band.matches("<li ").count(), 5, "{band}");
        assert!(band.contains("is-news is-odd"), "{band}");
        assert!(!band.contains(words::new_android_title(lang)), "{band}");
        let pictures: Vec<&str> = band
            .match_indices("<img")
            .map(|(at, _)| img(&band[at..]))
            .collect();
        let alts: Vec<String> = pictures.iter().map(|tag| attribute(tag, "alt")).collect();
        assert_eq!(
            alts,
            [words::art_tavern_alt(lang), words::art_book_alt(lang)]
        );
        for picture in pictures {
            assert_eq!(attribute(picture, "width"), "1200");
            assert_eq!(attribute(picture, "height"), "703");
            assert!(picture.contains("loading=\"lazy\""), "{picture}");
        }
        assert!(!band.contains(words::shots_credit(lang)), "{band}");
        assert!(!band.contains("data-movings"), "{band}");
        for id in ["id=\"about\"", "id=\"new\"", "id=\"trust\""] {
            let band = part(&html, id, "</section>");
            for card in band.split("<li ").skip(1) {
                assert!(
                    card.contains("<h3>") && card.contains("<a href=\""),
                    "{card}"
                );
            }
        }
    }
}

/// The start page in the order a visitor asks, and each section once.
#[test]
fn the_start_page_answers_in_order() {
    let html = start_page(Lang::En, &build_with(&["game-log"]));
    let order: Vec<usize> = [
        "screens", "about", "new", "cards", "gateways", "trust", "support",
    ]
    .iter()
    .map(|id| html.find(&format!(" id=\"{id}\"")).expect("a section"))
    .collect();
    assert!(order.is_sorted(), "{order:?}");
    // the form is the contact page's
    assert!(!html.contains("id=\"contact-message\""));
    assert!(html.contains("href=\"/en/contact\""));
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
        let start = html[..at].rfind("<source").expect("its AVIF");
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

/// The features page and the minigames guide show the game's own paintings
/// under their parts' headings (the owner's yes of 18.12.2026), each as AVIF
/// at every width with one WebP behind it, sized, described and fetched once it comes near.
#[test]
fn the_guides_show_the_world_the_tower_and_the_ranked_table() {
    let none = Assets::default();
    let data = Snapshot::default();
    let render_page = |page: Page| {
        render(
            page,
            &Context {
                lang: Lang::De,
                origin: "https://baylee.app",
                assets: &none,
                data: &data,
                machine: machine("", None, None, None),
                verification: None,
                browser: false,
            },
        )
    };
    let features = render_page(Page::Features);
    for (part, name, alt, width, height) in [
        (
            "features-adventure",
            "sonnenhain",
            words::art_sonnenhain_alt(Lang::De),
            "900",
            "300",
        ),
        (
            "features-modes",
            "tower",
            words::art_tower_alt(Lang::De),
            "1536",
            "1024",
        ),
        (
            "features-ranked",
            "colosseum",
            words::art_colosseum_alt(Lang::De),
            "1536",
            "1024",
        ),
    ] {
        let section = part_of(&features, &format!("id=\"{part}\""), "</section>");
        let picture = img(section);
        assert_eq!(attribute(picture, "alt"), alt, "{part}");
        assert_eq!(attribute(picture, "width"), width, "{part}");
        assert_eq!(attribute(picture, "height"), height, "{part}");
        assert!(
            section.contains("sizes=\"(max-width: 800px) calc(100vw - 2rem), 46rem\""),
            "{part}"
        );
        assert!(picture.contains("loading=\"lazy\""), "{part}");
        assert!(
            section.contains(&format!("img/art-{name}-{width}.avif {width}w")),
            "{part}"
        );
        assert!(picture.contains(&format!("img/art-{name}-")), "{part}");
    }
    // the other parts stay words alone
    assert_eq!(features.matches("class=\"guide-figure\"").count(), 3);
    assert!(
        !features.contains("media/shot-"),
        "no recording in this build"
    );
    let modes = render_page(Page::Minigames);
    let tower = part_of(&modes, "id=\"minigames-tower\"", "</section>");
    assert_eq!(attribute(img(tower), "alt"), words::art_tower_alt(Lang::De));
}

/// The files of one recording at both widths, as a build has them.
fn shot(name: &str) -> [String; 4] {
    [
        format!("media/shot-{name}-640.webp"),
        format!("media/shot-{name}-1200.webp"),
        format!("media/shot-{name}-640.avif"),
        format!("media/shot-{name}-1200.avif"),
    ]
}

/// A build with these recordings.
fn build_with(names: &[&str]) -> Assets {
    let files: Vec<String> = names.iter().flat_map(|name| shot(name)).collect();
    assets(&files.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The features page in English, in a build with these assets.
fn features_page(assets: &Assets) -> String {
    render(
        Page::Features,
        &Context {
            lang: Lang::En,
            origin: "https://baylee.app",
            assets,
            data: &Snapshot::default(),
            machine: machine("", None, None, None),
            verification: None,
            browser: false,
        },
    )
}

/// The address of every picture in a part of the features page.
fn pictures_of(page: &str, part: &str) -> Vec<String> {
    let section = part_of(page, &format!("id=\"features-{part}\""), "</section>");
    section
        .match_indices("<img")
        .map(|(at, _)| attribute(img(&section[at..]), "src"))
        .collect()
}

/// The places wait for the recordings of Baylee 0.4.4: with today's files
/// each shows today's picture (or its painting, or its words alone), and
/// once a file is there under the name the place asks for, that one, with
/// its own caption and alt text, and nothing else changes.
#[test]
fn a_place_takes_its_new_recording_as_soon_as_the_build_has_it() {
    let today = [
        "hero",
        "table-duel",
        "game-log",
        "table-ring",
        "deck-builder",
        "adventure",
        "table-entrance",
    ];
    let now = build_with(&today);
    let gallery = |html: &str| -> Vec<String> {
        part(html, "class=\"shots stagger\"", "</ul>")
            .match_indices("data-still=\"/assets/media/shot-")
            .map(|(at, found)| {
                let html = part(html, "class=\"shots stagger\"", "</ul>");
                let rest = &html[at + found.len()..];
                rest[..rest.find("-1200.webp").expect("its width")].to_owned()
            })
            .collect()
    };
    let html = start_page(Lang::En, &now);
    assert_eq!(
        gallery(&html),
        ["table-duel", "adventure", "table-ring", "deck-builder"]
    );
    let page = features_page(&now);
    assert_eq!(
        pictures_of(&page, "table"),
        [
            "/assets/media/shot-table-duel-1200.webp",
            "/assets/media/shot-table-entrance-1200.webp"
        ]
    );
    assert_eq!(
        pictures_of(&page, "decks"),
        ["/assets/media/shot-deck-builder-1200.webp"]
    );
    assert_eq!(
        pictures_of(&page, "ranked"),
        ["/assets/img/art-colosseum-960.webp"]
    );

    let mut later = today.to_vec();
    later.extend(["combat", "sleeves-playmats"]);
    let later = build_with(&later);
    let html = start_page(Lang::En, &later);
    assert_eq!(
        gallery(&html),
        ["combat", "adventure", "table-ring", "deck-builder"]
    );
    let band = part(&html, "id=\"screens\"", "</section>");
    assert!(band.contains(words::shot_combat_alt(Lang::En)), "{band}");
    assert!(!band.contains(words::shot_duel_alt(Lang::En)), "{band}");
    let page = features_page(&later);
    assert_eq!(
        pictures_of(&page, "table"),
        [
            "/assets/media/shot-combat-1200.webp",
            "/assets/media/shot-table-entrance-1200.webp",
            "/assets/media/shot-sleeves-playmats-1200.webp"
        ]
    );
}

/// The sleeves and playmats in their recording were made for it and nobody
/// can earn them: a line below the picture says so on the features page, and
/// only where the picture is.
#[test]
fn the_example_designs_are_called_examples_wherever_they_are_shown() {
    let with = build_with(&["sleeves-playmats"]);
    let note = words::shot_sleeves_note(Lang::En);
    let page = features_page(&with);
    let table = part_of(&page, "id=\"features-table\"", "</section>");
    let caption = part(table, "<figcaption", "</figcaption>");
    assert!(caption.contains(note), "{caption}");
    assert!(!features_page(&Assets::default()).contains(note));
}

/// Every recording of the features page is sized, fetched once it comes
/// near, still for a reader who asked for less motion, whole, and credited
/// where it shows card images.
#[test]
fn the_features_page_s_recordings_keep_the_rules() {
    let page = features_page(&build_with(&["combat", "deck-builder", "sleeves-playmats"]));
    for (name, credited) in [("table", 1), ("decks", 1)] {
        let section = part_of(&page, &format!("id=\"features-{name}\""), "</section>");
        assert_eq!(
            section.matches(words::shots_credit(Lang::En)).count(),
            credited,
            "{name}"
        );
        for (at, _) in section.match_indices("<picture") {
            let found = sources(&section[at..]);
            assert_eq!(found[0].2, "(prefers-reduced-motion: no-preference)");
            let picture = img(&section[at..]);
            assert_eq!(attribute(picture, "width"), "1200");
            assert_eq!(attribute(picture, "height"), "703");
            assert!(picture.contains("loading=\"lazy\""), "{picture}");
            assert!(!attribute(picture, "alt").is_empty(), "{picture}");
        }
    }
    // it stands whole, with nothing done to it
    let css = style("components.css");
    let rule = &css[css.find("\n.guide-shot img {").expect("its rule")..];
    let rule = &rule[..rule.find('}').expect("the rule's end")];
    for touched in ["filter", "opacity", "animation", "transform", "object-fit"] {
        assert!(!rule.contains(touched), "{touched}: {rule}");
    }
}

/// `part`, but from the opening tag that holds `marker`.
fn part_of<'a>(html: &'a str, marker: &str, until: &str) -> &'a str {
    let at = html.find(marker).expect("the part");
    let start = html[..at].rfind('<').expect("its tag");
    let rest = &html[start..];
    &rest[..rest.find(until).expect("its end")]
}

/// The source of each `<source>` and the `<img>` inside the first
/// `<picture>` of `html`, in document order: (tag, type, media, srcset).
fn sources(html: &str) -> Vec<(String, String, String, String)> {
    let start = html.find("<picture").expect("a picture");
    let end = start + html[start..].find("</picture>").expect("its end");
    let inner = &html[start..end];
    let mut out = Vec::new();
    let mut rest = inner;
    while let Some(at) = rest.find(['<']) {
        let tail = &rest[at + 1..];
        let close = tail.find('>').unwrap_or(tail.len());
        let tag = &tail[..close];
        let name = tag.split([' ', '/']).next().unwrap_or("");
        if name == "source" || name == "img" {
            let get = |key: &str| {
                let key = format!(" {key}=\"");
                tag.find(&key).map_or_else(String::new, |from| {
                    let from = from + key.len();
                    tag[from..from + tag[from..].find('"').unwrap_or(0)].to_owned()
                })
            };
            out.push((name.to_owned(), get("type"), get("media"), get("srcset")));
        }
        rest = &tail[close..];
    }
    out
}

/// A loop moves only for a reader who has not asked for less motion: every
/// recording's AVIF is the first source, under that condition, and the WebP
/// poster is the `<img>` after it that every other reader gets. No place
/// says whether its file moves, so a still may be exchanged for a loop of
/// the same name. Both widths of both, for the hero and the features alike.
#[test]
fn the_first_screen_s_picture_stands_still_at_once_and_waits_for_nothing() {
    let build = build_with(&["hero"]);
    let html = start_page(Lang::En, &build);
    let hero = part(&html, "<figure class=\"hero-shot\">", "</figure>");
    // the poster alone is asked for; the recording is named for the script
    let found = sources(hero);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "img");
    assert_eq!(found[0].3, both_widths("hero", "webp"));
    assert_eq!(attribute(img(hero), "fetchpriority"), "high");
    assert!(!img(hero).contains("loading="), "{hero}");
    assert!(
        hero.contains(&format!("data-movings=\"{}\"", both_widths("hero", "avif"))),
        "{hero}"
    );

    // an AVIF still, where the build has one, goes before the poster
    let mut build = build_with(&["hero"]);
    let still = assets(&[
        "media/shot-hero-still-640.avif",
        "media/shot-hero-still-1200.avif",
    ]);
    build.files.extend(still.files);
    let html = start_page(Lang::En, &build);
    let hero = part(&html, "<figure class=\"hero-shot\">", "</figure>");
    let found = sources(hero);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        (found[0].1.as_str(), found[0].2.as_str()),
        ("image/avif", "")
    );
    assert_eq!(found[0].3, both_widths("hero-still", "avif"));
    assert_eq!(found[1].3, both_widths("hero", "webp"));
}

#[test]
fn a_loop_comes_first_under_its_motion_condition_and_the_poster_after_it() {
    let assets = build_with(&["hero", "sleeves-playmats"]);
    let html = start_page(Lang::En, &assets);
    let features = features_page(&assets);
    let table = part_of(&features, "id=\"features-table\"", "</section>");
    let found = sources(table);
    assert_eq!(found.len(), 2, "{found:?}");
    let (tag, kind, media, set) = &found[0];
    assert_eq!((tag.as_str(), kind.as_str()), ("source", "image/avif"));
    assert_eq!(media, "(prefers-reduced-motion: no-preference)");
    assert_eq!(set, &both_widths("sleeves-playmats", "avif"));
    let (tag, _, _, set) = &found[1];
    assert_eq!(tag, "img");
    assert_eq!(set, &both_widths("sleeves-playmats", "webp"));
    // nothing of the loops is preloaded: the painting is the one picture
    assert_eq!(html.matches("rel=\"preload\" as=\"image\"").count(), 1);
    assert!(
        !html.contains(
            "rel=\"preload\" as=\"image\" type=\"image/avif\" imagesrcset=\"/assets/media"
        )
    );
}

/// A recording's two files of one kind as a `srcset` names them.
fn both_widths(name: &str, kind: &str) -> String {
    format!(
        "/assets/media/shot-{name}-640.{kind} 640w, /assets/media/shot-{name}-1200.{kind} 1200w"
    )
}
