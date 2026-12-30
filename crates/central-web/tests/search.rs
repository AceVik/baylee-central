//! What a search finds: every page has one job, and "the free rules engine
//! and fan client" is the start page's (owner, 24.12.2026: a search for a
//! rules engine led to a guide instead). No other page takes that phrase
//! for its title, its headings or the words of a link to it, and every page
//! names it where it links home. The same texts keep to the limits on
//! Wizards' marks (`docs/website/navigation.md` §"Words for a search").
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use central_web::data::machine;
use central_web::site::{Assets, Context, Page, Snapshot, render};
use central_web::words::Lang;

fn html(lang: Lang, page: Page) -> String {
    let (assets, data) = (Assets::default(), Snapshot::default());
    render(
        page,
        &Context {
            lang,
            origin: "https://baylee.app",
            assets: &assets,
            data: &data,
            machine: machine("", None, None, None),
            verification: None,
            browser: false,
        },
    )
}

/// What each language calls a rules engine, in every form the texts use.
fn phrase(lang: Lang) -> &'static [&'static str] {
    match lang.code() {
        "en" => &["rules engine"],
        "de" => &["regel-engine"],
        "fr" => &["moteur de règles"],
        "it" => &["motore di regole"],
        "es" => &["motor de reglas"],
        "pt-br" => &["motor de regras"],
        "ru" => &["движок правил", "движком правил", "движка правил"],
        "ja" => &["ルールエンジン"],
        "ko" => &["룰 엔진"],
        "zh-hans" => &["规则引擎"],
        "zh-hant" => &["規則引擎"],
        other => panic!("{other}: name the phrase"),
    }
}

/// The word that says "made by fans", which stands beside the mark.
fn fan(lang: Lang) -> &'static str {
    match lang.code() {
        "en" | "de" | "fr" | "es" => "fan",
        "it" => "amatoriale",
        "pt-br" => "fã",
        "ru" => "фанатский",
        "ja" => "ファン",
        "ko" => "팬",
        "zh-hans" => "爱好者",
        "zh-hant" => "同好",
        other => panic!("{other}: name the word"),
    }
}

fn holds(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// The name of the game and its short form: Wizards' marks.
const MARKS: [&str; 4] = [
    "Magic: The Gathering",
    "MTG",
    "マジック：ザ・ギャザリング",
    "매직: 더 개더링",
];

fn marks(text: &str) -> usize {
    MARKS.iter().map(|mark| text.matches(mark).count()).sum()
}

/// `html` without its tags, entities read, white space folded.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every element `<tag …>…</tag>` of a kind that holds none of its own:
/// its opening tag and its text.
fn elements(html: &str, tag: &str) -> Vec<(String, String)> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(&open) {
        rest = &rest[at + open.len()..];
        if !rest.starts_with([' ', '>']) {
            continue;
        }
        let start = rest.find('>').expect("the tag's end");
        let end = rest.find(&close).expect("the element's end");
        out.push((rest[..start].to_owned(), text(&rest[start + 1..end])));
        rest = &rest[end..];
    }
    out
}

fn title(html: &str) -> String {
    elements(html, "title").remove(0).1
}

fn description(html: &str) -> String {
    let (_, rest) = html
        .split_once("<meta name=\"description\" content=\"")
        .expect("a description");
    text(rest.split_once('"').expect("its end").0)
}

fn indexed() -> impl Iterator<Item = Page> {
    Page::LISTED.into_iter().filter(|page| page.indexed())
}

/// The start page is the one result for the phrase.
#[test]
fn the_start_page_owns_the_phrase() {
    for lang in Lang::ALL {
        let code = lang.code();
        let words = phrase(lang);
        let home = html(lang, Page::Home);
        assert!(holds(&title(&home), words), "{code}: {}", title(&home));
        assert!(holds(&description(&home), words), "{code}");
        assert!(holds(&elements(&home, "h1")[0].1, words), "{code}");
        for page in indexed().filter(|page| *page != Page::Home) {
            let html = html(lang, page);
            let name = title(&html);
            assert!(!holds(&name, words), "{code} {page:?}: {name}");
            for level in ["h1", "h2", "h3"] {
                for (_, heading) in elements(&html, level) {
                    assert!(!holds(&heading, words), "{code} {page:?}: {heading}");
                }
            }
        }
    }
}

/// The words of a link tell a search engine what the page behind it is
/// about: the phrase always leads home, and every page has such a link.
#[test]
fn the_phrase_always_links_to_the_start_page() {
    for lang in Lang::ALL {
        let code = lang.code();
        let words = phrase(lang);
        let home = format!("href=\"{}\"", Page::Home.path(lang));
        for page in Page::LISTED {
            let html = html(lang, page);
            let mut led = false;
            for (tag, words_of_it) in elements(&html, "a") {
                if holds(&words_of_it, words) {
                    assert!(
                        tag.contains(&home) || tag.contains("href=\"https://"),
                        "{code} {page:?}: the phrase leads away from the start page: {words_of_it}"
                    );
                    led |= tag.contains(&home);
                }
            }
            assert!(led, "{code} {page:?}: a link home with the phrase");
        }
    }
}

/// No two pages compete with the same title or description.
#[test]
fn titles_and_descriptions_are_unique_and_fit_a_result() {
    for lang in Lang::ALL {
        let code = lang.code();
        let mut seen: BTreeMap<String, Page> = BTreeMap::new();
        for page in indexed() {
            let html = html(lang, page);
            for (what, words, most) in [
                ("title", title(&html), 78),
                ("description", description(&html), 200),
            ] {
                assert!(!words.is_empty(), "{code} {page:?}: {what}");
                assert!(
                    words.chars().count() <= most,
                    "{code} {page:?}: {what} of {} characters: {words}",
                    words.chars().count()
                );
                if let Some(other) = seen.insert(words.clone(), page) {
                    panic!("{code}: {page:?} and {other:?} share the {what} {words}");
                }
            }
        }
    }
}

/// "Baylee" is the product's only name. The marks say what it is for: at
/// most once in a title and twice in a description, never first, and on the
/// start page with the word that says fans made it beside them.
#[test]
fn the_marks_only_say_what_baylee_is_for() {
    for lang in Lang::ALL {
        let code = lang.code();
        for page in Page::LISTED {
            let html = html(lang, page);
            let (title, description) = (title(&html), description(&html));
            assert!(marks(&title) <= 1, "{code} {page:?}: {title}");
            assert!(marks(&description) <= 2, "{code} {page:?}: {description}");
            assert_eq!(title.matches("Baylee").count(), 1, "{code} {page:?}");
            let headings = ["h1", "h2", "h3"]
                .into_iter()
                .flat_map(|level| elements(&html, level))
                .map(|(_, heading)| heading);
            for words in headings.chain([title.clone()]) {
                assert!(
                    !MARKS.iter().any(|mark| words.starts_with(mark)),
                    "{code} {page:?}: a mark opens {words}"
                );
                for name in ["MTG Baylee", "Baylee MTG", "Arena"] {
                    assert!(!words.contains(name), "{code} {page:?}: {words}");
                }
            }
            assert!(!description.contains("Arena"), "{code} {page:?}");
            assert!(
                html.contains("property=\"og:site_name\" content=\"Baylee\""),
                "{code} {page:?}"
            );
        }
        let home = html(lang, Page::Home);
        for words in [title(&home), description(&home)] {
            assert!(holds(&words, &[fan(lang)]), "{code}: {words}");
        }
    }
}

/// The game's structured data names the start page as its address and says
/// it is free, wherever it stands.
#[test]
fn the_game_s_address_is_the_start_page() {
    for page in [Page::Home, Page::Download] {
        let html = html(Lang::De, page);
        let data = html
            .split("<script type=\"application/ld+json\">")
            .skip(1)
            .map(|block| block.split("</script>").next().expect("its end"))
            .map(|block| serde_json::from_str::<serde_json::Value>(block).expect("data parses"))
            .find(|data| data["name"] == "Baylee" && data["offers"].is_object())
            .expect("the game's data");
        assert_eq!(data["url"], "https://baylee.app/de/", "{page:?}");
        assert_eq!(data["downloadUrl"], "https://baylee.app/de/download");
        assert_eq!(data["offers"]["price"], "0");
        assert_eq!(data["operatingSystem"], "Windows, macOS, Linux");
        assert_eq!(data["isAccessibleForFree"], true);
    }
}

/// The game plays European Highlander, so no page names the format Baylee
/// had before it; the guide, and only the guide, links the council's rules
/// once, as every outside page is linked.
#[test]
fn the_highlander_of_the_site_is_european_highlander() {
    for lang in Lang::ALL {
        let code = lang.code();
        for page in Page::LISTED {
            let html = html(lang, page);
            assert!(!html.contains("Baylee Highlander"), "{code} {page:?}");
            let council: Vec<_> = elements(&html, "a")
                .into_iter()
                .filter(|(tag, _)| tag.contains("https://europeanhighlander.eu/rules/"))
                .collect();
            assert_eq!(
                council.len(),
                usize::from(page == Page::Highlander),
                "{code} {page:?}"
            );
            for (tag, _) in council {
                assert!(tag.contains("rel=\"noopener noreferrer\""), "{code}: {tag}");
            }
        }
        let guide = html(lang, Page::Highlander);
        for words in [title(&guide), description(&guide)] {
            assert!(words.contains("European Highlander"), "{code}: {words}");
        }
    }
}
