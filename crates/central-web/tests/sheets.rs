//! A page loads the styles it draws with and not every page's
//! (`style/bundles.txt`, `Page::sheet`): one list for all of them made each
//! visitor fetch the chat's and the administration's rules before the first
//! paint. So every page's sheet must be a bundle, every file be in one, and
//! no class in a page's markup have its rules only in a file the page does
//! not load.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use central_web::data::{Activity, Gateway, machine};
use central_web::site::{Asset, Assets, Context, Page, Snapshot, render};
use central_web::words::Lang;

fn styles() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("style")
}

/// The bundles: each one's files.
fn bundles() -> BTreeMap<String, Vec<String>> {
    fs::read_to_string(styles().join("bundles.txt"))
        .expect("the bundles")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let (name, files) = line.split_once(':').expect("a name and its files");
            (
                name.trim().to_owned(),
                files.split_whitespace().map(str::to_owned).collect(),
            )
        })
        .collect()
}

/// The class names a stylesheet has rules for, and of those the ones with a
/// rule of their own (`.name {`): a state or a place of a thing (`.card:hover
/// .icon {`) does not draw it.
fn classes(css: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut plain = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        plain.push_str(&rest[..at]);
        rest = rest[at..].split_once("*/").map_or("", |(_, after)| after);
    }
    plain.push_str(rest);
    let mut found = BTreeSet::new();
    let mut own = BTreeSet::new();
    // what stands before a `{` is a selector or an at-rule
    for piece in plain.split('{') {
        let selector = piece.rsplit(['}', ';']).next().unwrap_or("");
        for part in selector.split('.').skip(1) {
            let name: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                .collect();
            if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                found.insert(name);
            }
        }
        for alone in selector.split(',') {
            if let Some(name) = alone.trim().strip_prefix('.')
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                own.insert(name.to_owned());
            }
        }
    }
    (found, own)
}

/// Every page there is, with its sheet: the listed ones and those that are
/// reached another way.
fn pages() -> Vec<Page> {
    Page::LISTED
        .into_iter()
        .chain([
            Page::SignIn,
            Page::Register,
            Page::Reset,
            Page::Player,
            Page::Invite,
            Page::Authorize,
            Page::NotFound,
            Page::Gone,
            Page::Offline,
        ])
        .collect()
}

#[test]
fn every_page_s_sheet_is_a_bundle_and_every_file_is_in_one() {
    let bundles = bundles();
    for page in pages() {
        if let Some(sheet) = page.sheet() {
            let name = sheet.strip_suffix(".css").expect("a stylesheet");
            assert!(bundles.contains_key(name), "{sheet}");
            assert_ne!(name, "site");
        }
    }
    let used: BTreeSet<&String> = bundles.values().flatten().collect();
    for entry in fs::read_dir(styles()).expect("the folder") {
        let name = entry.expect("a file").file_name();
        let name = name.to_string_lossy();
        if let Some(name) = name.strip_suffix(".css") {
            assert!(used.contains(&name.to_owned()), "{name} is in no bundle");
        }
    }
    // what every page loads is loaded once
    for (name, files) in bundles.iter().filter(|(name, _)| *name != "site") {
        for file in files {
            assert!(!bundles["site"].contains(file), "{name}: {file}");
        }
    }
}

#[test]
fn a_page_loads_the_rules_its_markup_needs() {
    let bundles = bundles();
    let mut homes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut drawn: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in bundles.values().flatten() {
        let css = fs::read_to_string(styles().join(format!("{file}.css"))).expect(file);
        let (found, own) = classes(&css);
        for class in found {
            homes.entry(class).or_default().insert(file.clone());
        }
        for class in own {
            drawn.entry(class).or_default().insert(file.clone());
        }
    }
    // where a class is drawn, else wherever it is spoken of
    homes.extend(drawn);
    // a build with the recordings, so that their markup is there too
    let mut assets = Assets::default();
    for shot in [
        "hero",
        "combat",
        "adventure",
        "table-ring",
        "deck-builder",
        "game-log",
        "table-entrance",
        "sleeves-playmats",
    ] {
        for file in ["640.webp", "1200.webp", "640.avif", "1200.avif"] {
            let name = format!("media/shot-{shot}-{file}");
            assets.files.insert(
                name.clone(),
                Asset {
                    url: format!("/assets/{name}"),
                    integrity: String::new(),
                },
            );
        }
    }
    // and with a gateway in the directory, for its rows
    let data = Snapshot {
        gateways: Some(vec![Gateway {
            origin: "https://sanctuary.example".to_owned(),
            name: "Sanctuary".to_owned(),
            version: "0.5.1".to_owned(),
            website: "https://sanctuary.example/".to_owned(),
            online: true,
            official: false,
            activity: Some(Activity {
                players: 4,
                playing: 2,
                tables: 1,
                games: 1,
            }),
        }]),
        ..Snapshot::default()
    };
    let mut missing = BTreeSet::new();
    for page in pages() {
        let html = render(
            page,
            &Context {
                lang: Lang::En,
                origin: "https://baylee.app",
                assets: &assets,
                data: &data,
                machine: machine("", None, None, None),
                verification: None,
                browser: false,
            },
        );
        let mut loaded: BTreeSet<&String> = bundles["site"].iter().collect();
        if let Some(sheet) = page.sheet() {
            loaded.extend(&bundles[sheet.trim_end_matches(".css")]);
        }
        for piece in html.split(" class=\"").skip(1) {
            for class in piece.split('"').next().unwrap_or("").split_whitespace() {
                if let Some(files) = homes.get(class)
                    && !files.iter().any(|file| loaded.contains(file))
                {
                    missing.insert(format!("{}: .{class} is in {files:?}", page.slug()));
                }
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The size of what a page's first paint waits for, before compression: the
/// one list was 490 kB on every page.
#[test]
fn a_page_s_styles_keep_their_weight() {
    let bundles = bundles();
    let weight = |name: &str| -> u64 {
        bundles[name]
            .iter()
            .map(|file| {
                fs::metadata(styles().join(format!("{file}.css")))
                    .expect(file)
                    .len()
            })
            .sum()
    };
    let site = weight("site");
    assert!(site <= 155_000, "site: {site}");
    for page in Page::LISTED {
        let own = page
            .sheet()
            .map_or(0, |sheet| weight(sheet.trim_end_matches(".css")));
        assert!(site + own <= 235_000, "{}: {}", page.slug(), site + own);
    }
}
