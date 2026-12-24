//! What the start page asks for before its first paint (Google's speed report,
//! 04.12.2026). A picture's `sizes` says the width its stylesheet draws it
//! at, so that a phone takes the smaller file: the hero's logo said `72vw`
//! where a phone draws `min(15.5rem, 78vw)`, and a phone fetched the 960
//! file (122 kB) before its painting showed. And the bands below the hero
//! wait until they come near, with the height they were drawn at kept, so
//! that drawing them again moves nothing.
#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use central_web::data::machine;
use central_web::site::{Assets, Context, Page, Snapshot, render};
use central_web::words::Lang;

fn style(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("style")
            .join(name),
    )
    .expect("stylesheet")
}

/// The declarations of the rule that starts at `head` (`"\n.hero-logo {"`),
/// searched from `from` on.
fn block<'a>(css: &'a str, from: &str, head: &str) -> &'a str {
    let start = css.find(from).expect("the place to search from");
    let at = start + css[start..].find(head).expect("the rule") + head.len();
    &css[at..at + css[at..].find('}').expect("the rule's end")]
}

/// The value of `property` in `declarations`.
fn value<'a>(declarations: &'a str, property: &str) -> &'a str {
    let key = format!("{property}:");
    let line = declarations
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(&key))
        .expect("the property");
    line[key.len()..].trim().trim_end_matches(';')
}

/// The `<img` tag that holds `marker`.
fn picture<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html.find(marker).expect("the picture");
    let start = html[..at].rfind("<img").expect("its tag");
    &html[start..start + html[start..].find('>').expect("the tag's end")]
}

/// The first `<img` tag after `marker`.
fn picture_after<'a>(html: &'a str, marker: &str) -> &'a str {
    let at = html.find(marker).expect("the place");
    let start = at + html[at..].find("<img").expect("a picture after it");
    &html[start..start + html[start..].find('>').expect("the tag's end")]
}

/// The value of the attribute `name` in `tag`.
fn attribute(tag: &str, name: &str) -> String {
    let key = format!(" {name}=\"");
    let from = tag.find(&key).expect("the attribute") + key.len();
    tag[from..from + tag[from..].find('"').expect("its end")].to_owned()
}

fn start_page() -> String {
    let assets = Assets::default();
    let data = Snapshot::default();
    render(
        Page::Home,
        &Context {
            lang: Lang::En,
            origin: "https://baylee.app",
            assets: &assets,
            data: &data,
            machine: machine("", None, None, None),
            verification: None,
            browser: false,
        },
    )
}

#[test]
fn the_hero_logo_s_sizes_are_the_widths_hero_css_draws_it_at() {
    let hero = style("hero.css");
    let wide = value(block(&hero, "", "\n.hero-logo {"), "width");
    let phone = value(
        block(&hero, "@media (max-width: 480px) {", "\n  .hero-logo {"),
        "width",
    );
    let html = start_page();
    let logo = picture(&html, "class=\"hero-logo\"");
    let at = html.find(logo).expect("the logo");
    let source = &html[html[..at].rfind("<source").expect("its AVIF")..at];
    assert_eq!(
        attribute(source, "sizes"),
        format!("(max-width: 480px) {phone}, {wide}")
    );
    let set = attribute(source, "srcset");
    assert!(set.contains(" 480w") && set.contains(" 960w"), "{set}");
}

#[test]
fn the_header_s_icon_is_offered_at_its_drawn_size() {
    let header = style("header.css");
    let drawn = value(block(&header, "", "\n.brand img {"), "width");
    let html = start_page();
    let icon = picture_after(&html, "class=\"brand\"");
    assert_eq!(attribute(icon, "sizes"), drawn);
    let set = attribute(icon, "srcset");
    assert!(
        set.contains("icon-96.webp 96w") && set.contains("icon-192.webp 192w"),
        "{set}"
    );
}

#[test]
fn the_bands_below_the_hero_wait_and_keep_their_height() {
    let home = style("home.css");
    let rule = block(&home, "", "\n.hero ~ .band {");
    assert_eq!(value(rule, "content-visibility"), "auto");
    // `auto`: once drawn, a band keeps its height while it waits again
    assert!(
        value(rule, "contain-intrinsic-size").starts_with("auto "),
        "{rule}"
    );
}
