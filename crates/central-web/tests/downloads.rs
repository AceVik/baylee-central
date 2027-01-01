//! The download page counts the client's downloads (owner, 18.12.2026):
//! per system and architecture for the newest release and for all of them,
//! each system's together and the totals, and folded, every release in a
//! row of its own; with the plain word that an installed client's updates
//! are downloads too, so these are downloads, not people. The server reads
//! the counts with the release list (`central-web-server`'s `fetch.rs`) and
//! the page renders what it read: no page view asks GitHub.
#![forbid(unsafe_code)]

use central_web::data::{
    Counted, DownloadCounts, Downloads, Platform, ReleaseDownloads, Section, machine,
};
use central_web::site::{Assets, Context, Page, Snapshot, render};
use central_web::words::{self, Lang};

/// A release's counts, the desktop's six platforms in their order and no
/// Android, as every release before 0.4.4 has them.
fn release(tag: &str, date: &str, desktop: [u64; 6], other: u64) -> ReleaseDownloads {
    let mut platforms = [0; 7];
    platforms[..6].copy_from_slice(&desktop);
    ReleaseDownloads {
        tag: tag.into(),
        date: date.into(),
        counts: DownloadCounts { platforms, other },
    }
}

fn downloads(other: u64) -> Downloads {
    Downloads {
        releases: vec![
            release(
                "v0.4.2-beta.o1",
                "2026-12-18",
                [1234, 56, 789, 12, 345, 6],
                other,
            ),
            release(
                "v0.4.1-beta.o1",
                "2026-12-16",
                [2100, 40, 900, 30, 410, 9],
                0,
            ),
            release("v0.4.0-beta.o1", "2026-12-15", [700, 4, 300, 9, 120, 1], 0),
        ],
    }
}

fn download_page(lang: Lang, downloads: Option<Downloads>) -> String {
    page(Page::Download, lang, downloads)
}

fn page(page: Page, lang: Lang, downloads: Option<Downloads>) -> String {
    page_at("https://baylee.app", page, lang, downloads, false)
}

fn page_at(
    origin: &str,
    page: Page,
    lang: Lang,
    downloads: Option<Downloads>,
    browser: bool,
) -> String {
    let data = Snapshot {
        downloads,
        ..Snapshot::default()
    };
    render(
        page,
        &Context {
            lang,
            origin,
            assets: &Assets::default(),
            data: &data,
            machine: machine("", None, None, None),
            verification: None,
            browser,
        },
    )
}

/// Baylee in the browser is on the official gateway of the site's own deployment: the
/// button, the address beside it and the answer in the FAQ, in every language.
#[test]
fn a_site_sends_to_its_own_deployment_s_play_page() {
    const LIVE: &str = "gateway.baylee.app";
    const STAGING: &str = "gateway-staging.home.baylee.app";
    for (site, own, other) in [
        ("https://baylee.app", LIVE, STAGING),
        ("https://staging.home.baylee.app", STAGING, LIVE),
        ("http://127.0.0.1:5173", LIVE, STAGING),
    ] {
        for lang in Lang::ALL {
            for page in [Page::Download, Page::Faq] {
                let html = page_at(site, page, lang, None, true);
                assert!(html.contains(&format!("https://{own}/play/")), "{site}");
                assert!(html.contains(&format!(">{own}<")), "{site}");
                assert!(!html.contains(other), "{site}");
            }
        }
    }
}

/// The part of `html` from `from` to the next `until`.
fn part<'a>(html: &'a str, from: &str, until: &str) -> &'a str {
    let at = html.find(from).expect("the part");
    let rest = &html[at..];
    &rest[..rest.find(until).expect("its end")]
}

/// The text of each cell, with every tag inside it taken out.
fn cells(html: &str) -> Vec<Vec<String>> {
    html.split("<tr")
        .skip(1)
        .map(|row| {
            let row = &row[..row.find("</tr>").unwrap_or(row.len())];
            let mut out = Vec::new();
            for cell in row.split("<t").skip(1) {
                if !(cell.starts_with('h') || cell.starts_with('d')) || cell.starts_with("head") {
                    continue;
                }
                let inner = &cell[cell.find('>').map_or(0, |at| at + 1)..];
                let mut text = String::new();
                let mut in_tag = false;
                for ch in inner.chars() {
                    match ch {
                        '<' => in_tag = true,
                        '>' => in_tag = false,
                        _ if !in_tag => text.push(ch),
                        _ => {}
                    }
                }
                out.push(text);
            }
            out
        })
        .collect()
}

#[test]
fn the_counts_name_each_system_and_architecture_for_the_newest_release_and_all() {
    let html = download_page(Lang::En, Some(downloads(0)));
    let section = part(&html, "id=\"download-counts\"", "</section>");
    assert!(section.contains("downloads, not people"), "{section}");
    let first = part(section, "<table", "</table>");
    let table = cells(first);
    // the system, the newest release, all releases
    assert_eq!(table[0][0], "System");
    assert!(table[0][1].starts_with("This release"), "{:?}", table[0]);
    assert!(table[0][1].ends_with("v0.4.2-beta.o1"), "{:?}", table[0]);
    assert_eq!(table[0][2], "All releases");
    let expected = [
        ["Windows", "1,290", "4,134"],
        ["x64", "1,234", "4,034"],
        ["ARM64", "56", "100"],
        ["macOS", "801", "2,040"],
        ["Apple chip", "789", "1,989"],
        ["Intel", "12", "51"],
        ["Linux", "351", "891"],
        ["x64", "345", "875"],
        ["ARM64", "6", "16"],
        ["Total", "2,442", "7,065"],
    ];
    assert_eq!(table.len(), 1 + expected.len(), "{table:?}");
    for (row, want) in table[1..].iter().zip(expected) {
        assert_eq!(row, &want.map(str::to_owned), "{table:?}");
    }
    // "other" only where a release has such a file
    assert!(
        !section.contains(words::dl_count_other(Lang::En)),
        "{section}"
    );
    // grouped as the language writes numbers
    let german = download_page(Lang::De, Some(downloads(0)));
    let section = part(&german, "id=\"download-counts\"", "</section>");
    assert!(
        section.contains(">7.065<") && section.contains(">2.442<"),
        "{section}"
    );
}

#[test]
fn every_release_has_a_row_and_all_of_them_a_sum_with_other_where_there_is_any() {
    let html = download_page(Lang::En, Some(downloads(3)));
    let section = part(&html, "id=\"download-counts\"", "</section>");
    let folded = part(section, "<details class=\"dl-counts-every\">", "</details>");
    assert!(folded.contains(words::dl_count_every(Lang::En)), "{folded}");
    let table = cells(part(folded, "<table", "</table>"));
    // two heading rows: the systems, then each one's architectures
    assert_eq!(
        table[0],
        [
            "Release",
            "Windows",
            "macOS",
            "Linux",
            "Other files",
            "Total"
        ]
    );
    assert_eq!(
        table[1],
        [
            "x64",
            "ARM64",
            "together",
            "Apple chip",
            "Intel",
            "together",
            "x64",
            "ARM64",
            "together"
        ]
    );
    // newest first, each with the day it was published
    for (row, tag) in table[2..5]
        .iter()
        .zip(["v0.4.2-beta.o1", "v0.4.1-beta.o1", "v0.4.0-beta.o1"])
    {
        assert!(
            row[0].starts_with(tag) && row[0].ends_with("2026"),
            "{row:?}"
        );
    }
    assert_eq!(
        table[2][1..],
        [
            "1,234", "56", "1,290", "789", "12", "801", "345", "6", "351", "3", "2,445"
        ]
    );
    assert_eq!(
        table[5],
        [
            "All releases",
            "4,034",
            "100",
            "4,134",
            "1,989",
            "51",
            "2,040",
            "875",
            "16",
            "891",
            "3",
            "7,068"
        ]
    );
    // the first table names "other" too, and its total holds it
    let first = cells(part(section, "<table", "</table>"));
    assert!(
        first.iter().any(|row| row == &["Other files", "3", "3"]),
        "{first:?}"
    );
    assert_eq!(
        first.last().expect("the total"),
        &["Total", "2,445", "7,068"]
    );
}

#[test]
fn without_counts_the_page_has_no_counts_and_every_language_has_its_words() {
    let html = download_page(Lang::En, None);
    assert!(
        !html.contains("download-counts"),
        "nothing before the server has read them all"
    );
    let empty = download_page(Lang::En, Some(Downloads::default()));
    assert!(!empty.contains("download-counts"));
    for lang in Lang::ALL {
        let html = download_page(lang, Some(downloads(1)));
        let section = part(&html, "id=\"download-counts\"", "</section>");
        for words in [
            words::dl_count_title(lang),
            words::dl_count_this(lang),
            words::dl_count_all(lang),
            words::dl_count_total(lang),
            words::dl_count_other(lang),
            words::dl_count_every(lang),
        ] {
            assert!(section.contains(words), "{lang:?}: {words}");
        }
        assert!(
            section.contains(words::dl_count_hint(lang)),
            "{lang:?}: the hint"
        );
    }
}

/// Android's test version counts as a platform of its own, beside the
/// desktop's, in the totals and in both tables, on the download page and in
/// the administration alike; the Intel Mac keeps its place for the releases
/// that had files for it. Until something was downloaded there is no row
/// for it, so no table speaks of it before there is one.
#[test]
fn android_is_a_platform_of_its_own_and_the_intel_mac_keeps_its_history() {
    let mut counted = downloads(0);
    let before = download_page(Lang::En, Some(counted.clone()));
    assert!(!part(&before, "id=\"download-counts\"", "</section>").contains("Android"));
    let mut newest = release("v0.4.4-beta.o1", "2026-12-20", [10, 2, 30, 0, 4, 1], 0);
    newest
        .counts
        .add(Counted::Platform(Platform::AndroidArm64), 1234);
    counted.releases.insert(0, newest);
    let pages = [
        (
            download_page(Lang::En, Some(counted.clone())),
            "id=\"download-counts\"",
        ),
        (
            page(Page::Account(Section::AdminStats), Lang::En, Some(counted)),
            "class=\"card admin-only admin-downloads\"",
        ),
    ];
    for (html, marker) in &pages {
        let section = part(html, marker, "</section>");
        let first = cells(part(section, "<table", "</table>"));
        // one architecture: the system's row is all there is to say
        let at = first
            .iter()
            .position(|row| row[0] == "Android")
            .expect("its row");
        assert_eq!(first[at], ["Android", "1,234", "1,234"]);
        assert_eq!(first[at + 1], ["Total", "1,281", "8,346"]);
        assert!(
            first.contains(&["Intel", "0", "51"].map(str::to_owned).to_vec()),
            "{first:?}"
        );
        let every = cells(part(
            part(section, "<details", "</details>"),
            "<table",
            "</table>",
        ));
        assert_eq!(
            every[0],
            ["Release", "Windows", "macOS", "Linux", "Android", "Total"]
        );
        assert_eq!(every[1].last().expect("its heading"), "ARM64");
        assert_eq!(
            every[2][1..],
            [
                "10", "2", "12", "30", "0", "30", "4", "1", "5", "1,234", "1,281"
            ]
        );
        // the older releases have the Intel Mac's counts still
        assert_eq!(every[3][5], "12");
        assert_eq!(every.last().expect("the sums")[10], "1,234");
        assert!(
            part(section, "<details", "</details>").contains("<colgroup span=\"1\">"),
            "one column for it"
        );
    }
}

#[test]
fn a_count_adds_up_where_it_is_counted() {
    let mut counts = DownloadCounts::default();
    counts.add(Counted::Platform(Platform::MacX64), 4);
    counts.add(Counted::Platform(Platform::MacX64), 1);
    counts.add(Counted::Other, 2);
    counts.add(Counted::Other, u64::MAX);
    assert_eq!(counts.of(Platform::MacX64), 5);
    assert_eq!(counts.other, u64::MAX, "it saturates, never wraps");
    assert_eq!(counts.total(), u64::MAX);
}

/// The administration's statistics show the same counts beneath the
/// island, the table per release open, for an administrator alone (the
/// stylesheet hides `.admin-only` from anyone else, as it does the
/// administration's rubrics).
#[test]
fn the_administration_s_statistics_show_the_counts_to_an_administrator() {
    let html = page(
        Page::Account(Section::AdminStats),
        Lang::En,
        Some(downloads(0)),
    );
    let card = part(
        &html,
        "class=\"card admin-only admin-downloads\"",
        "</section>",
    );
    assert!(card.contains(words::dl_count_title(Lang::En)), "{card}");
    assert!(card.contains("downloads, not people"), "{card}");
    assert!(
        card.contains("<details open class=\"dl-counts-every\">"),
        "{card}"
    );
    let releases = cells(part(
        part(card, "<details", "</details>"),
        "<table",
        "</table>",
    ));
    assert_eq!(
        releases.last().expect("all releases"),
        &[
            "All releases",
            "4,034",
            "100",
            "4,134",
            "1,989",
            "51",
            "2,040",
            "875",
            "16",
            "891",
            "7,065"
        ]
    );
    // the download page keeps its table per release folded
    let download = download_page(Lang::En, Some(downloads(0)));
    assert!(download.contains("<details class=\"dl-counts-every\">"));
    // nothing before the server has read them, and on no other page
    let none = page(Page::Account(Section::AdminStats), Lang::En, None);
    assert!(!none.contains("admin-downloads"));
    let overview = page(
        Page::Account(Section::AdminOverview),
        Lang::En,
        Some(downloads(0)),
    );
    assert!(!overview.contains("admin-downloads"));
    let style = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("style/app.css"),
    )
    .expect("app.css");
    assert!(
        style.contains(":root:not([data-admin]) .admin-only,"),
        "hidden from anyone else"
    );
}
