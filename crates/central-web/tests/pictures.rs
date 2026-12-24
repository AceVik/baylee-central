//! The site's pictures (owner, 24.12.2026): AVIF at a constant quality in
//! several widths, one WebP behind them, made by `cargo xtask pictures` from
//! `pictures.json`. The page, the list and the files must agree, and what a
//! phone and a desktop load for the start page's first screen has a limit.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use central_web::site::pictures::{ALL, LOGO, QUIET_WORLD, WORLD};
use serde_json::Value;

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn bytes(name: &str) -> u64 {
    fs::metadata(here("assets/img").join(name))
        .unwrap_or_else(|_| panic!("{name} is missing: cargo xtask pictures"))
        .len()
}

#[test]
fn the_pages_the_list_and_the_files_agree() {
    let list = fs::read_to_string(here("pictures.json")).expect("the list");
    let list: Value = serde_json::from_str(&list).expect("JSON");
    let list = list["pictures"].as_array().expect("its pictures");
    assert_eq!(list.len(), ALL.len());
    let mut made = Vec::new();
    for picture in ALL {
        let listed = list
            .iter()
            .find(|entry| entry["name"] == picture.name)
            .unwrap_or_else(|| panic!("{} is not listed", picture.name));
        assert_eq!(listed["widths"], serde_json::json!(picture.widths));
        assert_eq!(listed["webp"][0], serde_json::json!(picture.fallback));
        let (width, height) = picture.size;
        assert_eq!(picture.widths.last(), Some(&width), "{}", picture.name);
        let shape = |at: usize| listed["shape"][at].as_u64().expect("a number");
        assert!(
            (u64::from(width) * shape(1)).abs_diff(u64::from(height) * shape(0)) <= shape(0),
            "{}",
            picture.name
        );
        // a phone's file and a large screen's: never one size for all
        assert!(picture.widths.len() >= 2 && picture.widths[0] <= 480);
        assert!(picture.widths.is_sorted());
        for width in picture.widths {
            let name = format!("{}-{width}.avif", picture.name);
            let file = fs::read(here("assets/img").join(&name)).expect(&name);
            assert_eq!(&file[4..12], b"ftypavif", "{name}");
            made.push(name);
        }
        let name = format!("{}-{}.webp", picture.name, picture.fallback);
        let file = fs::read(here("assets/img").join(&name)).expect(&name);
        assert_eq!(&file[8..12], b"WEBP", "{name}");
        made.push(name);
    }
    // nothing lies beside them that no page shows and no list names
    for entry in fs::read_dir(here("assets/img")).expect("the folder") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy().into_owned();
        // the leagues' emblems are a strip of the badges, drawn at one size
        let kept = ["icon-", "qr-", "og.jpg", "memorial", "rank-emblems-"];
        assert!(
            made.contains(&name) || kept.iter().any(|kept| name.starts_with(kept)),
            "{name}"
        );
    }
}

/// Bytes, per file and for a first screen.
#[test]
fn pictures_keep_their_weight() {
    for picture in ALL {
        for width in picture.widths {
            let limit = match width {
                0..=510 => 32_000,
                511..=960 => 85_000,
                _ => 125_000,
            };
            let name = format!("{}-{width}.avif", picture.name);
            assert!(bytes(&name) <= limit, "{name}: {}", bytes(&name));
        }
    }
    let file = |name: &str, width: u32| bytes(&format!("{name}-{width}.avif"));
    // a phone of 390 px at 3x: the sky at 1200, the logo (at most 250 px
    // wide beside the recording) at 640 or 960
    assert!(file(WORLD.name, 1200) + file(LOGO.name, 960) <= 165_000);
    // behind every other page the two smaller ones alone
    assert_eq!(QUIET_WORLD.widths, &WORLD.widths[..2]);
}
