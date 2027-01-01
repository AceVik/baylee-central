//! Every page in every language, as a browser and a search engine get it:
//! status, headers, one `h1`, canonical address and languages, sharing
//! card, structured data that parses, no inline style or script, pictures
//! with their size, the Fan Content notice, and nothing from another origin;
//! and how a browser's cache revalidates them.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use central_web::data::{AndroidBefore, Kind, Platform, ReleaseFile, Section, machine};
use central_web::site::{Assets, Context, Page, render};
use central_web::words::{self, Lang};
use central_web_server::config::Config;
use central_web_server::fetch::{fallback, install};
use central_web_server::routes::router;
use tower::ServiceExt as _;

/// A throwaway site folder: an empty manifest and the root files.
fn site() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "central-web-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("temporary folder");
    std::fs::write(dir.join("manifest.json"), "{\"files\":{}}").expect("manifest");
    for name in central_web_server::files::ROOT {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("root file's folder");
        }
        std::fs::write(path, b"x").expect("root file");
    }
    // the BIMI mark as the build copies it
    std::fs::write(dir.join("bimi/baylee.svg"), bimi()).expect("BIMI mark");
    dir
}

/// The BIMI mark in the site's sources.
fn bimi() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../central-web/assets/bimi/baylee.svg"),
    )
    .expect("BIMI mark")
}

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

fn app(fallback: bool) -> axum::Router {
    let mut config = Config::development(site(), fallback.then(data));
    config.origin = "https://baylee.app".into();
    router(central_web_server::app(config).expect("app"))
}

async fn get(
    app: &axum::Router,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut request = Request::builder().uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.expect("body");
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

/// Every `<tag …>` opening tag of a kind.
fn tags<'a>(html: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at..];
        let end = after.find('>').unwrap_or(after.len());
        let candidate = &after[..end];
        if candidate[open.len()..].starts_with([' ', '>', '/']) || candidate.len() == open.len() {
            out.push(candidate);
        }
        rest = &after[end..];
    }
    out
}

/// The Fan Content notice in the page's language, and on a page a machine
/// translated, the note that says so.
fn check_notices(html: &str, lang: Lang, page: Page) {
    let code = lang.code();
    // the notice in the page's language, as the words have it: its
    // opening up to the policy's name
    let notice = central_web::words::fan_content(lang)
        .into_iter()
        .next()
        .map_or_default(|piece| piece.text);
    assert!(
        notice.contains("Baylee") && html.contains(notice.trim()),
        "{code} {page:?}: the Fan Content notice"
    );
    assert_eq!(
        html.contains("class=\"machine-note\""),
        lang.machine_translated(),
        "{code} {page:?}: the note on a machine's translation"
    );
}

fn check_page_links(html: &str, code: &str, page: Page) {
    // a link that leaves the site — or opens a legal policy document outside
    // the language switcher — opens a tab of its own and tells any external
    // site nothing about this one
    for anchor in tags(html, "a") {
        let away =
            anchor.contains(" href=\"https://") && !anchor.contains(" href=\"https://baylee.app/");
        let href = anchor
            .split_once(" href=\"")
            .and_then(|(_, rest)| rest.split('"').next())
            .unwrap_or("");
        let path = href.split(['#', '?']).next().unwrap_or(href);
        let legal = !anchor.contains(" hreflang=\"")
            && !path.contains("/account/")
            && [
                "/terms",
                "/privacy",
                "/impressum",
                "/fan-content",
                "/notices.txt",
            ]
            .iter()
            .any(|suffix| path.ends_with(suffix));
        if away || legal {
            assert!(
                anchor.contains(" target=\"_blank\"") && anchor.contains("noopener noreferrer"),
                "{code} {page:?}: a link away or legal page opens its own tab: {anchor}"
            );
        } else {
            assert!(
                !anchor.contains(" target=\""),
                "{code} {page:?}: a link within the site stays in the tab: {anchor}"
            );
        }
    }
}

fn check_page(html: &str, lang: Lang, page: Page) {
    let code = lang.code();
    assert!(
        html.starts_with("<!doctype html><html lang=\""),
        "{code} {page:?}: a doctype and html lang"
    );
    assert!(
        html.contains(&format!("<html lang=\"{}\"", lang.tag())),
        "{code} {page:?}: lang"
    );
    assert_eq!(count(html, "<h1"), 1, "{code} {page:?}: one h1");
    assert_eq!(count(html, "<title>"), 1, "{code} {page:?}: one title");
    assert!(
        html.contains("<meta name=\"description\" content=\""),
        "{code} {page:?}: description"
    );
    assert!(
        !html.contains(" style=\""),
        "{code} {page:?}: no inline style"
    );
    for script in tags(html, "script") {
        assert!(
            script.contains(" src=\"/assets/") || script.contains("type=\"application/ld+json\""),
            "{code} {page:?}: only external scripts and data blocks: {script}"
        );
    }
    for img in tags(html, "img") {
        assert!(img.contains(" alt=\""), "{code} {page:?}: alt: {img}");
        assert!(
            img.contains(" width=\"") && img.contains(" height=\""),
            "{code} {page:?}: size: {img}"
        );
    }
    for attribute in [" src=\"http", " href=\"http://", " srcset=\"http"] {
        assert!(
            !html.contains(attribute),
            "{code} {page:?}: nothing loaded from elsewhere ({attribute})"
        );
    }
    check_page_links(html, code, page);
    let canonical = format!(
        "<link rel=\"canonical\" href=\"https://baylee.app{}\"",
        page.path(lang)
    );
    assert!(html.contains(&canonical), "{code} {page:?}: canonical");
    for other in Lang::ALL {
        let alternate = format!(
            "hreflang=\"{}\" href=\"https://baylee.app{}\"",
            other.tag(),
            page.path(other)
        );
        assert!(
            html.contains(&alternate),
            "{code} {page:?}: hreflang {}",
            other.tag()
        );
    }
    assert!(
        html.contains("hreflang=\"x-default\""),
        "{code} {page:?}: x-default"
    );
    assert!(
        html.contains("property=\"og:image\" content=\"https://baylee.app/"),
        "{code} {page:?}: og:image"
    );
    assert!(
        html.contains("company.wizards.com/"),
        "{code} {page:?}: the Fan Content Policy link"
    );
    check_notices(html, lang, page);
    for block in html.split("<script type=\"application/ld+json\">").skip(1) {
        let json = block.split("</script>").next().unwrap_or("");
        let value: serde_json::Value = serde_json::from_str(json).expect("structured data parses");
        assert_eq!(
            value["@context"], "https://schema.org",
            "{code} {page:?}: schema.org"
        );
    }
}

#[tokio::test]
async fn every_page_in_every_language() {
    let app = app(true);
    for lang in Lang::ALL {
        for page in Page::LISTED {
            let (status, headers, html) = get(&app, &page.path(lang), &[]).await;
            assert_eq!(status, StatusCode::OK, "{page:?} {}", lang.code());
            assert_eq!(headers["content-type"], "text/html; charset=utf-8");
            assert!(
                headers["content-security-policy"]
                    .to_str()
                    .unwrap_or("")
                    .contains("default-src 'none'")
            );
            check_page(&html, lang, page);
            let noindex = html.contains("<meta name=\"robots\" content=\"noindex");
            assert_eq!(noindex, !page.indexed(), "{page:?}: robots");
        }
    }
}

#[tokio::test]
async fn pages_hold_up_without_any_data() {
    let app = app(false);
    for page in Page::LISTED {
        let (status, _, html) = get(&app, &page.path(Lang::En), &[]).await;
        assert_eq!(status, StatusCode::OK, "{page:?}");
        check_page(&html, Lang::En, page);
    }
    let (_, _, html) = get(&app, "/en/download", &[]).await;
    assert!(
        html.contains("github.com/AceVik/baylee/releases"),
        "the releases page is offered"
    );
}

/// The download page shows the counts the server read with the release list
/// (here `tests/data/downloads.json`), and none before it has read them.
#[tokio::test]
async fn the_download_page_shows_the_counts_the_server_read() {
    let (_, _, html) = get(&app(true), "/en/download", &[]).await;
    assert!(html.contains("id=\"download-counts\""));
    assert!(
        html.contains(">7,065<"),
        "all releases of the fixture together"
    );
    assert!(html.contains(">2,442<"), "its newest release");
    let (_, _, bare) = get(&app(false), "/en/download", &[]).await;
    assert!(!bare.contains("download-counts"));
}

#[tokio::test]
async fn the_download_follows_the_machine() {
    let app = app(true);
    let windows = [(
        "user-agent",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0",
    )];
    let (_, headers, html) = get(&app, "/en/download", &windows).await;
    assert!(html.contains("Download for Windows"), "the Windows button");
    assert!(
        html.contains("Baylee-Setup-0.2.0-beta.o1-x64.exe"),
        "the installer first"
    );
    assert!(headers.contains_key("accept-ch"));
    let arm = [
        (
            "user-agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0",
        ),
        ("sec-ch-ua-platform", "\"Windows\""),
        ("sec-ch-ua-arch", "\"arm\""),
        ("sec-ch-ua-bitness", "\"64\""),
    ];
    let (_, _, html) = get(&app, "/en/download", &arm).await;
    assert!(html.contains("href=\"https://github.com/AceVik/baylee/releases/download/v0.2.0-beta.o1/Baylee-Setup-0.2.0-beta.o1-arm64.exe\""));
    let phone = [(
        "user-agent",
        "Mozilla/5.0 (Linux; Android 15; Pixel 7) Mobile",
    )];
    let (_, _, html) = get(&app, "/de/download", &phone).await;
    // the fixture's release has no Android package: said, and no more
    assert!(html.contains("Dieses Release hat keine Datei für Android."));
    assert!(!html.contains("Testversion"), "nothing promises one");
    // one build for every x86-64 system, v2 (no v3 and no fallback any
    // more, owner 02.12.2026)
    assert!(html.contains(">x86-64-v2</span>"), "the level is said");
    for gone in [
        "x86-64-v3",
        "AVX2",
        "Ältere Prozessoren",
        "-v2.zip",
        "-v2.tar.gz",
    ] {
        assert!(!html.contains(gone), "{gone}");
    }
    for slug in ["windows-x64", "mac-arm64", "linux-x64", "linux-arm64"] {
        assert!(html.contains(&format!("id=\"{slug}\"")), "{slug} card");
    }
    // the fixture's release still had files for Intel Macs; none is offered
    assert!(!html.contains("id=\"mac-x64\""));
    assert!(!html.contains("x86_64.dmg") && !html.contains("x86_64-apple-darwin"));
    // the visitor's own system leads the cards
    let (_, _, html) = get(&app, "/en/download", &windows).await;
    let first = html
        .find("class=\"plat glass reveal mine\"")
        .or_else(|| html.find("plat glass reveal"));
    assert!(first.is_some());
    assert!(html.contains("There is no app for iPhone and iPad."));
    for gone in ["Coming later", "coming soon", "planned"] {
        assert!(!html.contains(gone), "{gone}: nothing is promised");
    }
}

/// What baylee.app says of the release `tag`, with Android's package where
/// `android`, and with the browser's Baylee where `browser`.
fn offering(android: bool, browser: bool) -> axum::Router {
    let mut config = Config::development(site(), Some(data()));
    config.origin = "https://baylee.app".into();
    config.browser = browser;
    let state = central_web_server::app(config).expect("app");
    if android {
        install(&state.data, |snapshot| {
            let release = snapshot.release.as_mut().expect("the fixture's release");
            release.files.push(apk());
        });
    }
    router(state)
}

/// Android's package as a release has it.
fn apk() -> ReleaseFile {
    let name = "Baylee-0.4.4-beta.o1-android-arm64-test.apk";
    let url = format!("https://github.com/AceVik/baylee/releases/download/v0.4.4-beta.o1/{name}");
    ReleaseFile {
        name: name.into(),
        platform: Platform::AndroidArm64,
        kind: Kind::Installer,
        size: 145_000_000,
        checksum: Some(format!("{url}.sha256")),
        signature: Some(format!("{url}.sig")),
        url,
    }
}

/// The newest release (the fixture's) has no package of its own yet, and an
/// older one has; `works` says whether that one still speaks its protocol.
fn behind(works: bool) -> axum::Router {
    let mut config = Config::development(site(), Some(data()));
    config.origin = "https://baylee.app".into();
    let state = central_web_server::app(config).expect("app");
    install(&state.data, |snapshot| {
        let release = snapshot.release.as_mut().expect("the fixture's release");
        release.android_before = Some(AndroidBefore {
            tag: "v0.4.4-beta.o1".into(),
            page: "https://github.com/AceVik/baylee/releases/tag/v0.4.4-beta.o1".into(),
            date: "2026-12-20".into(),
            file: apk(),
            works,
        });
    });
    router(state)
}

/// Between a release and its Android package the one before stays on offer,
/// under its own version, with the word that the new one follows; one that
/// the newest release's servers would refuse is not offered, and the page
/// says only that the new one is on its way.
#[tokio::test]
async fn until_its_own_package_is_there_a_release_offers_the_one_before() {
    let file = "v0.4.4-beta.o1/Baylee-0.4.4-beta.o1-android-arm64-test.apk\"";
    let (kept, coming) = (behind(true), behind(false));
    for lang in Lang::ALL {
        let code = lang.code();
        let follows = words::dl_android_before(lang, "v0.4.4-beta.o1", "v0.2.0-beta.o1");
        let on_its_way = words::dl_android_coming(lang, "v0.2.0-beta.o1");
        for said in [&follows, &on_its_way] {
            assert!(said.contains("v0.2.0-beta.o1"), "{code}: {said}");
        }
        for path in [format!("/{code}/"), format!("/{code}/download")] {
            let (_, _, html) = get(&kept, &path, &[PHONE]).await;
            assert!(html.contains(file), "{path}");
            assert!(
                html.contains("v0.4.4-beta.o1 · ARM64"),
                "{path}: its version"
            );
            assert!(html.contains(&follows), "{path}");
            assert!(html.contains(words::dl_android_hint(lang)), "{path}");
            assert!(!html.contains(&on_its_way), "{path}");

            let (_, _, html) = get(&coming, &path, &[PHONE]).await;
            assert!(!html.contains(".apk"), "{path}: nothing to download");
            assert!(html.contains(&on_its_way), "{path}");
            assert!(!html.contains(&follows), "{path}");
            assert!(!html.contains(words::dl_android_none(lang)), "{path}");
        }
        // on a desktop the card says the same, and every link to it arrives
        let (_, _, html) = get(&coming, &format!("/{code}/download"), &[]).await;
        assert_eq!(count(&html, "id=\"android-arm64\""), 1, "{code}");
        assert!(
            html.contains(&on_its_way) && !html.contains("<ol></ol>"),
            "{code}"
        );
        assert!(
            !html.contains(words::title_download_android(lang)),
            "{code}"
        );
        assert!(!html.contains(words::dl_howto_android_3(lang)), "{code}");
        let (_, _, home) = get(&coming, &format!("/{code}/"), &[]).await;
        assert!(!home.contains(words::dl_android_link(lang)), "{code}");
        assert!(
            !home.contains("Linux, Android\""),
            "{code}: the structured data"
        );
    }
    // the facts below the button are the older release's, its notes too
    let (_, _, html) = get(&kept, "/en/", &[PHONE]).await;
    let facts = html.find("class=\"dl-meta\"").expect("the facts");
    let facts = &html[facts..facts + html[facts..].find("</p>").expect("their end")];
    assert!(
        facts.contains("v0.4.4-beta.o1") && facts.contains("20 December 2026"),
        "{facts}"
    );
    assert!(facts.contains("releases/tag/v0.4.4-beta.o1"), "{facts}");
    assert!(!facts.contains("v0.2.0"), "{facts}");
}

const PHONE: (&str, &str) = (
    "user-agent",
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36",
);
const TABLET: (&str, &str) = (
    "user-agent",
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36",
);

/// Every public page in every language, and what it says: no page may speak
/// of Android before the release has its package, nor of the browser before
/// the deployment turns it on.
#[tokio::test]
async fn nothing_promises_android_or_the_browser_before_they_are_there() {
    let app = offering(false, false);
    for lang in Lang::ALL {
        let code = lang.code();
        for page in [
            "",
            "download",
            "features",
            "faq",
            "commander",
            "technology",
            "linux",
        ] {
            let (status, _, html) = get(&app, &format!("/{code}/{page}"), &[]).await;
            assert_eq!(status, StatusCode::OK);
            for (text, what) in [
                ("Android", "Android"),
                ("id=\"browser\"", "the browser's section"),
                ("#browser", "a link to it"),
                (words::br_button(lang), "its button"),
                (words::faq_browser_q(lang), "its question"),
                ("Web browser", "its structured data"),
            ] {
                assert!(!html.contains(text), "/{code}/{page}: {what}");
            }
            // the start page lists the gateways, this one's own address among them
            if !page.is_empty() {
                assert!(!html.contains("href=\"https://gateway.baylee.app/play/\""));
            }
        }
    }
}

/// The pages that say what there is hold to every rule of a page in every
/// state, as production will be in them: one heading, sized pictures,
/// structured data that parses, nothing inline, nothing foreign.
#[tokio::test]
async fn the_pages_keep_their_rules_whatever_is_on_offer() {
    for app in [offering(true, true), behind(true), behind(false)] {
        for lang in Lang::ALL {
            for page in [Page::Home, Page::Download, Page::Faq, Page::Features] {
                for headers in [&[PHONE][..], &[]] {
                    let (status, _, html) = get(&app, &page.path(lang), headers).await;
                    assert_eq!(status, StatusCode::OK);
                    check_page(&html, lang, page);
                }
            }
        }
    }
}

/// With the package in the release, Android is offered: on a phone and on a
/// tablet by the big button, everywhere else from the menu and the page,
/// and beside every way to it the owner's words on what a test version is.
#[tokio::test]
async fn android_is_offered_with_the_release_that_has_it() {
    let app = offering(true, false);
    let apk = "href=\"https://github.com/AceVik/baylee/releases/download/v0.4.4-beta.o1/Baylee-0.4.4-beta.o1-android-arm64-test.apk\"";
    for (lang, hint) in [
        (
            Lang::En,
            "This is a test version for Android. It isn't as far along as the desktop version, touch controls above all. Some things that work on the desktop may not work properly here yet. For the full experience, use Baylee on Windows, Linux or Mac.",
        ),
        (
            Lang::De,
            "Das ist eine Testversion für Android. Sie ist noch nicht so weit wie die Desktop-Version, vor allem bei der Touch-Bedienung. Manches, was am Desktop funktioniert, läuft hier vielleicht noch nicht richtig. Das volle Erlebnis bekommst du mit Baylee unter Windows, Linux oder auf dem Mac.",
        ),
    ] {
        assert_eq!(words::dl_android_hint(lang), hint, "the owner's words");
    }
    for lang in Lang::ALL {
        let code = lang.code();
        let hint = words::dl_android_hint(lang);
        for device in [PHONE, TABLET] {
            for (path, hints) in [(format!("/{code}/"), 1), (format!("/{code}/download"), 2)] {
                let (_, _, html) = get(&app, &path, &[device]).await;
                let button = html.find("button-big dl-main").expect("the button");
                let tag = &html[..html[button..].find('>').expect("its end") + button];
                assert!(
                    tag[tag.rfind("<a").expect("a link")..].contains(apk),
                    "{path}: the button is the package"
                );
                // the hint stands right after the button, never folded away
                assert_eq!(count(&html, hint), hints, "{path}");
                let after = &html[button..];
                let said = after.find(hint).expect("the hint");
                let next = after.find("class=\"dl-meta\"").expect("the facts");
                assert!(said < next, "{path}");
                assert!(!html.contains(words::dl_android_none(lang)), "{path}");
            }
        }
        // a desktop: its own file, and the way to the test version
        let (_, _, home) = get(&app, &format!("/{code}/"), &[]).await;
        let card = format!("href=\"/{code}/download#android-arm64\"");
        assert_eq!(
            count(&home, &card),
            3,
            "{code}: the menu, the line below and what is new"
        );
        assert!(home.contains(words::dl_android_link(lang)));
        assert!(home.contains(words::new_android_title(lang)));
        let (_, _, page) = get(&app, &format!("/{code}/download"), &[]).await;
        assert!(page.contains("id=\"android-arm64\""), "{code}");
        assert!(page.contains(apk) && page.contains(hint), "{code}");
        assert!(page.contains(&format!(
            "<title>{}",
            escaped(words::title_download_android(lang))
        )));
        let (_, _, faq) = get(&app, &format!("/{code}/faq"), &[]).await;
        // in the answer and in the structured data alike
        assert!(faq.contains(&card), "{code}: the FAQ leads there");
        let (_, _, features) = get(&app, &format!("/{code}/features"), &[]).await;
        assert!(features.contains(&card), "{code}: so do the features");
    }
    let (_, _, html) = get(&app, "/en/download", &[PHONE]).await;
    for said in [
        ".apk.sha256",
        ".apk.sig",
        "Android 8 or later on a 64-bit ARM device",
        "Android asks once whether your browser may install apps",
        "href=\"#check\"",
        "id=\"check\"",
        "\"operatingSystem\":\"Windows, macOS, Linux, Android\"",
    ] {
        assert!(html.contains(said), "{said}");
    }
    // the visitor's own system leads the cards
    let first = html.find("class=\"plat glass").expect("a card");
    assert!(html[first..].starts_with("class=\"plat glass reveal mine plat-wide\""));
    // an iPhone and an iPad: no button of theirs, and the plain word
    for agent in [
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1",
        "Mozilla/5.0 (iPad; CPU OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/16.6 Mobile/15E148 Safari/604.1",
    ] {
        let (_, _, html) = get(&app, "/en/", &[("user-agent", agent)]).await;
        assert!(html.contains(words::dl_mobile(Lang::En)), "{agent}");
        assert!(!html.contains(words::dl_android_hint(Lang::En)), "{agent}");
    }
}

/// The deployment's one switch brings the browser's Baylee: the button on
/// the start page, its section on the download page with what is there and
/// what is not, the question, and the structured data.
#[tokio::test]
async fn the_browser_is_offered_where_the_deployment_says_so() {
    let app = offering(false, true);
    for lang in Lang::ALL {
        let code = lang.code();
        let (_, _, home) = get(&app, &format!("/{code}/"), &[]).await;
        assert!(
            home.contains(&format!("href=\"/{code}/download#browser\"")),
            "{code}"
        );
        assert!(home.contains(words::br_button(lang)), "{code}");
        let (_, _, page) = get(&app, &format!("/{code}/download"), &[]).await;
        assert_eq!(count(&page, "id=\"browser\""), 1, "{code}");
        assert_eq!(count(&page, "href=\"https://gateway.baylee.app/play/\""), 1);
        for said in [
            words::br_lead(lang),
            words::br_yes_tables(lang),
            words::br_yes_watch(lang),
            words::br_yes_decks(lang),
            words::br_no_ranked(lang),
            words::br_no_social(lang),
            words::br_no_decks(lang),
            words::br_no_modes(lang),
        ] {
            assert!(page.contains(&escaped(said)), "{code}: {said}");
        }
        assert!(!page.contains(words::dl_android_hint(lang)), "{code}");
        let (_, _, faq) = get(&app, &format!("/{code}/faq"), &[]).await;
        let question = words::faq_browser_q(lang);
        assert!(faq.contains(question), "{code}");
        assert!(
            faq.contains(&format!("\"name\":\"{question}\"")),
            "{code}: in the structured data too"
        );
    }
    let (_, _, html) = get(&app, "/en/download", &[]).await;
    assert!(html.contains("\"gamePlatform\":[\"Windows\",\"macOS\",\"Linux\",\"Web browser\"]"));
    assert!(html.contains("\"operatingSystem\":\"Windows, macOS, Linux\""));
}

/// An Intel Mac is told that it is no longer supported and led to the last
/// release that runs there; a Mac whose browser does not name its chip gets
/// the Apple silicon file and the same sentence; nothing claims a build for
/// Macs on x64 any more.
#[tokio::test]
async fn an_intel_mac_is_led_to_the_last_release_that_runs_there() {
    let app = app(true);
    let safari = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
    let last = "href=\"https://github.com/AceVik/baylee/releases/tag/v0.4.3-beta.o1\"";
    let intel = [
        ("user-agent", safari),
        ("sec-ch-ua-platform", "\"macOS\""),
        ("sec-ch-ua-arch", "\"x86\""),
        ("sec-ch-ua-bitness", "\"64\""),
    ];
    for path in ["/en/", "/en/download"] {
        let (_, _, html) = get(&app, path, &intel).await;
        let button = html.find("button-big dl-main").expect("the button");
        let start = html[..button].rfind("<a").expect("a link");
        let tag = &html[start..start + html[start..].find('>').expect("its end")];
        assert!(tag.contains(last), "{path}: {tag}");
        assert!(
            html.contains("Your Mac has an Intel processor, and those are no longer supported."),
            "{path}"
        );
        assert!(
            !html.contains("This release has no file for your system"),
            "{path}"
        );
        let (_, _, html) = get(&app, path, &[("user-agent", safari)]).await;
        assert!(html.contains("-aarch64.dmg"), "{path}");
        assert!(
            html.contains("This browser does not say which chip your Mac has.")
                && html.contains(last),
            "{path}"
        );
    }
    for lang in Lang::ALL {
        for page in ["download", "faq"] {
            let (_, _, html) = get(&app, &format!("/{}/{page}", lang.code()), &[]).await;
            assert!(html.contains(last), "{lang:?} {page}");
        }
    }
    assert!(
        central_web::data::LAST_INTEL_MAC.starts_with("v0.4.3-"),
        "as the words say"
    );
}

/// Text as the pages write it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
}

#[tokio::test]
async fn operator_text_is_never_markup() {
    let app = app(true);
    let (_, _, html) = get(&app, "/en/gateways", &[]).await;
    assert!(
        html.contains("Kitchen &lt;Table&gt;"),
        "a gateway's name is text"
    );
    assert!(!html.contains("Kitchen <Table>"));
    // the recommended order: the gateways online before those that are
    // not, among them the origin Central's API calls official first, then
    // the busier before the quieter
    let at = |name: &str| {
        html.find(name)
            .unwrap_or_else(|| panic!("{name} is listed"))
    };
    let order = [
        "Sanctuary",
        "Tavern of the Seven Lands",
        "Commander Night",
        "Mondschein-Runde",
        "猫の卓",
        "Kitchen",
        "Atelier",
    ];
    for pair in order.windows(2) {
        assert!(at(pair[0]) < at(pair[1]), "{} before {}", pair[0], pair[1]);
    }
}

/// A gateway's card says what Central has, and nothing it has not: the
/// client's link only while the gateway is online, the share of its players
/// in a game only while it reports players, "current" only for the version
/// of the newest release, and a line in words where there are no figures.
#[tokio::test]
async fn a_gateway_card_shows_what_central_has() {
    let app = app(true);
    let (_, _, html) = get(&app, "/en/gateways", &[]).await;
    // seven listed, five online, each a card with a heading of its own
    assert_eq!(count(&html, "<li data-find=\""), 7);
    assert_eq!(count(&html, "class=\"gw-name\""), 7);
    assert_eq!(count(&html, "class=\"gw reveal\""), 5);
    assert_eq!(count(&html, "class=\"gw reveal gw-off\""), 2);
    // the client's link: the origin percent-encoded, a port with it, and
    // none for a gateway that is offline
    assert_eq!(count(&html, "href=\"baylee://gateway/add?origin="), 5);
    assert!(html.contains("href=\"baylee://gateway/add?origin=https%3A%2F%2Fgateway.baylee.app\""));
    assert!(html.contains("origin=https%3A%2F%2Fmondschein.example%3A8443\""));
    assert!(!html.contains("origin=https%3A%2F%2Fmagic.example.org"));
    // 8 of 12, 22 of 27 and 4 of 5 players in a game; nobody on a fourth
    for (share, steps) in [("67%", "13"), ("81%", "16"), ("80%", "16")] {
        assert!(
            html.contains(&format!("{share} of its players are in a game")),
            "{share}"
        );
        assert!(html.contains(&format!("data-load=\"{steps}\"")), "{steps}");
    }
    assert_eq!(count(&html, "class=\"gw-load-bar\""), 3);
    assert_eq!(count(&html, "Nobody is here right now."), 1);
    // one online reports nothing, two are offline: said in words
    assert_eq!(count(&html, "Reports no figures."), 1);
    assert_eq!(count(&html, "Central has not heard from it lately."), 2);
    // the newest release is v0.2.0-beta.o1: four run exactly that
    assert_eq!(count(&html, "data-current=\"true\""), 4);
    assert_eq!(count(&html, "pill ok gw-current"), 4);
    // every card copies its whole address and links its website safely
    assert_eq!(count(&html, "data-copy=\"https://"), 7);
    assert_eq!(count(&html, "rel=\"noopener noreferrer nofollow\""), 7);
    // where to get the client, for whoever has none
    assert!(html.contains("href=\"/en/download\">Download Baylee</a>"));

    // without a release nothing is called current, and no chip offers it
    let state = central_web_server::app(Config::development(site(), Some(data()))).expect("app");
    let app = router(Arc::clone(&state));
    install(&state.data, |snapshot| snapshot.release = None);
    let (_, _, html) = get(&app, "/en/gateways", &[]).await;
    assert!(!html.contains("gw-current"));
    assert!(!html.contains("data-show=\"current\""));
    assert_eq!(count(&html, "data-current=\"false\""), 7);
}

/// There are no official gateways (owner, 12.11.2026): no card, list,
/// chip or count says that one is, although Central's directory still
/// names an official origin.
#[tokio::test]
async fn no_gateway_is_marked_official() {
    let app = app(true);
    for path in ["/en/", "/en/gateways", "/de/", "/de/gateways"] {
        let (_, _, html) = get(&app, path, &[]).await;
        assert!(html.contains("Sanctuary"), "{path}: the gateway is listed");
        for never in [
            ">Official<",
            ">Offiziell<",
            "gw-official",
            "gw-is-official",
            "data-official",
            "data-show=\"official\"",
            "marked official",
            "als offiziell markierte",
        ] {
            assert!(!html.contains(never), "{path}: {never}");
        }
    }
}

/// An address, the request's headers, the status and where it sends to.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    StatusCode,
    Option<&'static str>,
);

#[tokio::test]
async fn addresses_and_status_codes() {
    let app = app(true);
    let cases: [Case; 14] = [
        (
            "/",
            &[("accept-language", "de-DE,de;q=0.9,en;q=0.5")],
            StatusCode::FOUND,
            Some("/de/"),
        ),
        ("/", &[], StatusCode::FOUND, Some("/en/")),
        // the start page has one address per language, its canonical one
        ("/en", &[], StatusCode::MOVED_PERMANENTLY, Some("/en/")),
        (
            "/de?ref=x",
            &[],
            StatusCode::MOVED_PERMANENTLY,
            Some("/de/?ref=x"),
        ),
        ("/de/", &[], StatusCode::OK, None),
        (
            "/download?lang=de",
            &[],
            StatusCode::FOUND,
            Some("/de/download"),
        ),
        (
            "/account/chat?with=3fa2&lang=de",
            &[],
            StatusCode::FOUND,
            Some("/de/account/chat?with=3fa2"),
        ),
        (
            "/register",
            &[("accept-language", "en")],
            StatusCode::FOUND,
            Some("/en/register"),
        ),
        (
            "/cards",
            &[("accept-language", "de")],
            StatusCode::FOUND,
            Some("/de/cards"),
        ),
        ("/de/cards", &[], StatusCode::OK, None),
        (
            "/de/cards/lea",
            &[],
            StatusCode::MOVED_PERMANENTLY,
            Some("/de/cards"),
        ),
        (
            "/en/faq/",
            &[],
            StatusCode::MOVED_PERMANENTLY,
            Some("/en/faq"),
        ),
        ("/en/no-such-page", &[], StatusCode::NOT_FOUND, None),
        (
            "/wp-login.php",
            &[("accept-language", "de")],
            StatusCode::NOT_FOUND,
            None,
        ),
    ];
    for (path, headers, status, location) in cases {
        let (got, response_headers, _) = get(&app, path, headers).await;
        assert_eq!(got, status, "{path}");
        if let Some(location) = location {
            let to = response_headers["location"].to_str().unwrap_or("");
            assert!(to == location || to.ends_with(location), "{path} → {to}");
        }
    }
    let (_, headers, html) = get(&app, "/de/nope", &[]).await;
    assert!(html.contains("<html lang=\"de\""));
    assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
    // The unprefixed card address is chosen by the visitor's language: no
    // cache may keep one visitor's answer for another, nor for good.
    let (status, headers, _) = get(&app, "/cards", &[("accept-language", "en")]).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/en/cards");
    assert_eq!(headers["vary"], "Accept-Language");
    assert_eq!(headers["cache-control"], "no-cache");
    // Under a language the old card pages lead to the cards' guide, for good.
    let (status, headers, _) = get(&app, "/de/cards/lea", &[("accept-language", "en")]).await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(headers["location"], "/de/cards");
    assert!(!headers.contains_key("vary"));
    // An address under no language is not found in the language the
    // browser asks for, and the answer says that it depends on it; under
    // a language it depends on nothing.
    for (wanted, lang) in [("de", "de"), ("en", "en"), ("fr", "fr")] {
        let (status, headers, html) =
            get(&app, "/wp-login.php", &[("accept-language", wanted)]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(html.contains(&format!("<html lang=\"{lang}\"")), "{wanted}");
        assert_eq!(headers["vary"], "Accept-Language");
        secured(&headers);
    }
    let (status, headers, _) = get(&app, "/en/no-such-page", &[("accept-language", "de")]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(!headers.contains_key("vary"));
}

/// The challenges page left the site for good (Daily and Weekly tasks and
/// the Tower are the game client's): its address says so in the reader's
/// language instead of leading somewhere else, and nothing the site sends
/// still leads to it.
#[tokio::test]
async fn the_removed_challenges_page_is_gone_and_linked_from_nowhere() {
    let app = app(true);
    assert!(Page::REMOVED.contains(&"challenges"));
    for lang in Lang::ALL {
        let path = format!("/{}/challenges", lang.code());
        let (status, headers, html) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::GONE, "{path}");
        assert!(!headers.contains_key("location"), "{path}: no redirect");
        assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
        secured(&headers);
        assert!(
            html.contains(&format!("<html lang=\"{}\"", lang.tag())),
            "{path}: in its language"
        );
        assert_eq!(count(&html, "<h1"), 1, "{path}: one h1");
        assert!(html.contains(">410<"), "{path}: says what it is");
        let home = format!(" href=\"{}\"", Page::Home.path(lang));
        assert!(
            tags(&html, "a")
                .iter()
                .any(|a| a.contains("class=\"button primary\"") && a.contains(&home)),
            "{path}: leads to the start page"
        );
        assert!(
            !html.contains("rel=\"canonical\"") && !html.contains("hreflang=\"x-default\""),
            "{path}: no address of its own for a search engine"
        );
    }
    // It never had an address without a language, and has none now.
    let (status, _, _) = get(&app, "/challenges", &[("accept-language", "de")]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for lang in Lang::ALL {
        for page in Page::LISTED {
            let (_, _, html) = get(&app, &page.path(lang), &[]).await;
            assert!(
                !html.contains("/challenges"),
                "{page:?} {}: a link to the removed page",
                lang.code()
            );
        }
    }
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert!(!sitemap.contains("challenges"), "the sitemap");
}

#[tokio::test]
async fn generated_documents() {
    let app = app(true);
    let (status, headers, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "application/xml; charset=utf-8");
    assert!(
        sitemap.contains("<lastmod>2026-11-08</lastmod>"),
        "the release's date"
    );
    let (_, _, robots) = get(&app, "/robots.txt", &[]).await;
    assert!(robots.contains("Sitemap: https://baylee.app/sitemap.xml"));
    let (_, headers, manifest) = get(&app, "/de/manifest.webmanifest", &[]).await;
    assert_eq!(headers["content-type"], "application/manifest+json");
    let manifest: serde_json::Value = serde_json::from_str(&manifest).expect("json");
    assert_eq!(manifest["id"], "/");
    assert_eq!(manifest["start_url"], "/de/account/chat");
    let (status, headers, _) = get(&app, "/sw.js", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cache-control"], "no-cache");
}

#[tokio::test]
async fn only_get_and_head() {
    let app = app(false);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/en/")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    let response = app
        .oneshot(
            Request::builder()
                .method("HEAD")
                .uri("/en/")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn forms_and_the_account_area_are_islands_and_not_indexed() {
    let app = app(false);
    for path in [
        "/en/signin",
        "/de/register",
        "/en/reset",
        "/de/reset",
        "/en/account",
        "/de/account/profile",
        "/en/account/security",
        "/en/account/privacy",
        "/de/account/gateways",
        "/en/account/admin",
    ] {
        let (status, headers, html) = get(&app, path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(count(&html, "<h1"), 1, "{path}: one h1");
        assert!(html.contains("<leptos-island"), "{path}: an island");
        // the administration's page loads its own module (below)
        let script = if path.contains("/account/admin") {
            "admin-islands.js"
        } else {
            "islands.js"
        };
        assert!(
            html.contains(&format!("<script type=\"module\" src=\"/assets/{script}\"")),
            "{path}: the islands' script"
        );
        assert!(
            html.contains("<meta name=\"robots\" content=\"noindex"),
            "{path}: not indexed"
        );
        assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
        assert!(!html.contains(" style=\""), "{path}: no inline style");
        assert!(
            html.contains("/assets/crypto-worker.js"),
            "{path}: the crypto Worker's address"
        );
    }
}

/// The administration's islands are a module of their own
/// (`docs/decisions/website-moderation.md` §27): every page under
/// `/{lang}/account/admin` (the feedback's among them) has the
/// administration's island and loads the administration's module and no
/// other; every other page with islands (the forms, the account area, the
/// messenger, a page that opens the sign-in over itself) loads the public
/// module, which has no administration's island to draw, and names neither.
#[tokio::test]
async fn only_the_administration_s_pages_load_its_module() {
    const ID: &str = "019a2b3c4d5e708090a0b0c0d0e0f0ff";
    const PUBLIC: &str = "<script type=\"module\" src=\"/assets/islands.js\"";
    const ADMIN: &str = "<script type=\"module\" src=\"/assets/admin-islands.js\"";
    let app = app(true);
    for lang in Lang::ALL {
        let code = lang.code();
        let mut admin: Vec<String> = Section::ROUTED
            .into_iter()
            .filter(|section| section.administration())
            .map(|section| Page::Account(section).path(lang))
            .collect();
        admin.push(format!("/{code}/account/admin/users/{ID}"));
        admin.push(format!("/{code}/account/admin/feedback/{ID}"));
        for path in &admin {
            let (status, _, html) = get(&app, path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(
                count(&html, ADMIN),
                1,
                "{path}: the administration's module"
            );
            assert!(!html.contains(PUBLIC), "{path}: the public module");
            assert_eq!(count(&html, "<leptos-island"), 1, "{path}: one island");
            assert!(
                html.contains("data-component=\"Administration_"),
                "{path}: the administration's island"
            );
        }
        let public = [
            Page::Home.path(lang),
            Page::Contact.path(lang),
            Page::Download.path(lang),
            Page::SignIn.path(lang),
            Page::Register.path(lang),
            Page::Reset.path(lang),
        ]
        .into_iter()
        .chain(
            Section::ROUTED
                .into_iter()
                .filter(|section| !section.administration())
                .map(|section| Page::Account(section).path(lang)),
        );
        for path in public {
            let (status, _, html) = get(&app, &path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(count(&html, PUBLIC), 1, "{path}: the public module");
            assert!(
                !html.contains("admin-islands"),
                "{path}: the administration's module"
            );
            assert!(
                !html.contains("data-component=\"Administration_"),
                "{path}: the administration's island"
            );
        }
    }
    // a page of the administration is one exactly when it is under its address
    for section in Section::ROUTED {
        assert_eq!(
            section.administration(),
            section.slug().starts_with("account/admin"),
            "{section:?}"
        );
    }
}

/// The administration's page that makes a reset code
/// (`docs/accounts/account-reset.md`): an address under a language, never Caddy's
/// `/admin…` of the old build; a page of the account area, not indexed and
/// in no sitemap. The server cannot know the role, so it renders every
/// page the same for everyone: no page outside the administration links to
/// it, and the administration's own pages hold its rubrics beside the
/// account's, of which the style sheet shows one set (the test after this).
#[tokio::test]
async fn the_administration_s_page_is_linked_from_its_own_pages_alone() {
    let app = app(true);
    for lang in Lang::ALL {
        let path = format!("/{}/account/admin", lang.code());
        let (status, headers, html) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
        assert!(
            html.contains("<leptos-island"),
            "{lang:?}: the account island"
        );
        assert!(!html.contains(" style=\""), "{lang:?}: no inline style");
        // the island renders "loading" on the server: nothing of the tool
        assert!(!html.contains("id=\"admin-search\""), "{lang:?}");
    }
    let (_, _, html) = get(&app, "/en/account/admin", &[]).await;
    assert!(html.contains("<h1>Reset a login</h1>"));
    assert!(html.contains("Reset a login – Baylee"));
    // its address is the account area's: Caddy's `/admin*` is the old build's
    assert_eq!(
        Page::Account(Section::Admin).path(Lang::En),
        "/en/account/admin"
    );
    assert!(!Page::Account(Section::Admin).indexed());
    assert!(!Section::ALL.contains(&Section::Admin));
    both_sets(&html, Lang::En, "/en/account/admin");
    for page in Section::ALL.map(Page::Account) {
        let (_, _, html) = get(&app, &page.path(Lang::De), &[]).await;
        assert!(!html.contains("/account/admin"), "{page:?}: a link to it");
        assert!(!html.contains("frame-admin"), "{page:?}: its rubrics");
        assert!(!html.contains("frame-own"), "{page:?}: one set only");
    }
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert!(!sitemap.contains("/account"));
    // as every page of the area, the address without a language is moved
    let (status, headers, _) = get(&app, "/account/admin", &[("accept-language", "de")]).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/de/account/admin");
}

/// The administration's other pages (the overview, the accounts, one
/// account, the gateways, the audit log, the legacy store): under the
/// account area in every language, islands, not indexed, in no sitemap.
/// Their navigation is the sidebar's: every page of the administration
/// holds its rubrics (`frame-admin`) and the account's (`frame-own`), the
/// same for every visitor, and no page outside it holds a link to it. One
/// account's page answers its id as 32 lowercase hex digits only, and is
/// never kept, so that requests for ids cannot fill the table of rendered
/// pages.
#[tokio::test]
async fn the_administration_s_other_pages_are_islands_with_both_sets_of_rubrics() {
    const ID: &str = "019a2b3c4d5e708090a0b0c0d0e0f0ff";
    let mut config = Config::development(site(), Some(data()));
    config.origin = "https://baylee.app".into();
    let state = central_web_server::app(config).expect("app");
    let app = router(Arc::clone(&state));
    let user = format!("users/{ID}");
    let titles = [
        ("overview", "Administration", "Administration"),
        ("users", "Accounts", "Accounts"),
        (user.as_str(), "An account", "Ein Account"),
        ("gateways", "Gateways", "Gateways"),
        ("audit", "Audit log", "Protokoll"),
        ("legacy", "Legacy accounts", "Alte Konten"),
    ];
    for (tail, english, german) in titles {
        for lang in Lang::ALL {
            let path = format!("/{}/account/admin/{tail}", lang.code());
            let (status, headers, html) = get(&app, &path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
            assert!(
                html.contains("<meta name=\"robots\" content=\"noindex"),
                "{path}"
            );
            assert_eq!(count(&html, "<h1"), 1, "{path}: one h1");
            assert!(
                html.contains("<leptos-island"),
                "{path}: the account island"
            );
            assert!(!html.contains(" style=\""), "{path}: no inline style");
            // the island renders "loading" on the server, and the sidebar
            // holds both sets of rubrics whoever asks: the administration's
            // with a link to each of its pages, and the account's
            both_sets(&html, lang, &path);
            // the language menu leads to the same page, the same account
            let menu = format!("href=\"/de/account/admin/{tail}\"");
            assert!(html.contains(&menu), "{path}: {menu}");
        }
        let (_, _, html) = get(&app, &format!("/en/account/admin/{tail}"), &[]).await;
        assert!(html.contains(&format!("<h1>{english}</h1>")), "{tail}");
        assert!(html.contains(&format!("{english} – Baylee")), "{tail}");
        let (_, _, html) = get(&app, &format!("/de/account/admin/{tail}"), &[]).await;
        assert!(html.contains(&format!("<h1>{german}</h1>")), "{tail}");
    }
    let id = central_web::data::id_from_hex(ID).expect("an id");
    let page = Page::Account(Section::AdminUser(id));
    assert_eq!(page.path(Lang::Fr), format!("/fr/account/admin/users/{ID}"));
    assert_eq!(
        Page::from_slug(&format!("account/admin/users/{ID}")),
        Some(page)
    );
    assert!(!page.indexed());
    assert!(!page.kept());
    for section in Section::ROUTED.into_iter().filter(|s| s.admin()) {
        assert!(!Page::Account(section).indexed(), "{section:?}");
        assert!(Page::Account(section).kept(), "{section:?}");
    }
    // one account's page has one address
    for bad in [
        ID.to_uppercase(),
        ID[..31].to_owned(),
        format!("{ID}0"),
        format!("{ID}/x"),
        format!("{}g", &ID[..31]),
        format!("{ID}x"),
    ] {
        let path = format!("/en/account/admin/users/{bad}");
        let (status, _, _) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let (status, headers, _) = get(&app, &format!("/en/account/admin/users/{ID}/"), &[]).await;
    assert_eq!(status, StatusCode::MOVED_PERMANENTLY);
    assert_eq!(headers["location"], format!("/en/account/admin/users/{ID}"));
    // rendered for each request, never kept: other pages are
    let kept = state.pages.kept();
    for n in 0..20_u8 {
        let path = format!("/en/account/admin/users/{ID:.30}{n:02x}");
        let (status, _, html) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(html.contains(&format!("href=\"/de/account/admin/users/{ID:.30}{n:02x}\"")));
    }
    assert_eq!(state.pages.kept(), kept);
    // no page of the area links to the administration's pages
    for page in Section::ALL.map(Page::Account) {
        let (_, _, html) = get(&app, &page.path(Lang::En), &[]).await;
        assert!(!html.contains("/account/admin"), "{page:?}: a link to it");
    }
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert!(!sitemap.contains("/admin"));
    let (status, headers, _) = get(
        &app,
        "/account/admin/gateways",
        &[("accept-language", "de")],
    )
    .await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/de/account/admin/gateways");
}
/// The two sets of rubrics a page of the administration holds
/// (`site/pages/account.rs`): the administration's five (the way back, the
/// administration, people, services, feedback) with a link to each of its
/// pages, and the account's three. Which one shows is the style sheet's,
/// by `html[data-admin]`; the markup is the same for every visitor.
fn both_sets(html: &str, lang: Lang, path: &str) {
    let code = lang.code();
    assert_eq!(count(html, " frame-admin"), 5, "{path}: its rubrics");
    assert_eq!(count(html, " frame-own"), 3, "{path}: the account's");
    assert_eq!(count(html, " frame-lead"), 2, "{path}: one first of each");
    for tail in [
        "",
        "/overview",
        "/audit",
        "/users",
        "/legacy",
        "/pictures",
        "/gateways",
        "/ai",
        "/assistant",
        "/feedback",
        "/feedback-tokens",
    ] {
        let link = format!("href=\"/{code}/account/admin{tail}\"");
        assert!(html.contains(&link), "{path}: {link}");
    }
    for own in ["", "/profile", "/security", "/gateways"] {
        let link = format!("href=\"/{code}/account{own}\"");
        assert!(html.contains(&link), "{path}: {link}");
    }
}

/// The feedback moderation: the list and one report's page, under the
/// account area as the reset code's page is, not indexed, in no sitemap
/// and linked from no page outside the administration. Every report's
/// address is one page: the id is the island's to read, so the server
/// neither keeps nor varies a page by it, and anything but 32 lowercase hex
/// digits is no report's address.
#[tokio::test]
async fn the_feedback_moderation_is_two_pages_of_the_administration() {
    let app = app(true);
    let id = "0192d0c57b3e7a1f8c2d3e4f5a6b7c8d";
    for lang in Lang::ALL {
        for path in [
            format!("/{}/account/admin/feedback", lang.code()),
            format!("/{}/account/admin/feedback/{id}", lang.code()),
        ] {
            let (status, headers, html) = get(&app, &path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
            assert_eq!(count(&html, "<h1"), 1, "{path}: one h1");
            assert!(
                html.contains("<leptos-island"),
                "{path}: the account island"
            );
            assert!(!html.contains(" style=\""), "{path}: no inline style");
            // the island renders "loading" on the server: nothing of the tool
            assert!(!html.contains("id=\"fb-search\""), "{path}");
            assert!(!html.contains(id), "{path}: the id is not in the page");
        }
    }
    let (_, _, list) = get(&app, "/en/account/admin/feedback", &[]).await;
    assert!(list.contains("<h1>Feedback and crash reports</h1>"));
    let (_, _, one) = get(&app, &format!("/de/account/admin/feedback/{id}"), &[]).await;
    assert!(one.contains("<h1>Bericht</h1>"));
    assert_eq!(
        Page::from_slug(&format!("account/admin/feedback/{id}")),
        Some(Page::Account(Section::Report))
    );
    assert_eq!(
        Page::Account(Section::Feedback).path(Lang::En),
        "/en/account/admin/feedback"
    );
    assert!(!Page::Account(Section::Feedback).indexed());
    assert!(!Page::Account(Section::Report).indexed());
    assert!(!Section::ALL.contains(&Section::Feedback));
    assert!(!Section::ALL.contains(&Section::Report));
    for bad in [
        format!("/en/account/admin/feedback/{}", id.to_uppercase()),
        format!("/en/account/admin/feedback/{}", &id[1..]),
        format!("/en/account/admin/feedback/{id}0"),
        format!("/en/account/admin/feedback/{id}/x"),
        "/en/account/admin/feedback/%3Cscript%3E".to_owned(),
    ] {
        let (status, _, _) = get(&app, &bad, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{bad}");
    }
    for page in Section::ALL.map(Page::Account) {
        let (_, _, html) = get(&app, &page.path(Lang::De), &[]).await;
        assert!(
            !html.contains("/account/admin/feedback"),
            "{page:?}: a link to it"
        );
    }
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert!(!sitemap.contains("feedback"));
    // as every page of the area, the address without a language is moved
    let (status, headers, _) = get(
        &app,
        "/account/admin/feedback?status=new",
        &[("accept-language", "de")],
    )
    .await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/de/account/admin/feedback?status=new");
}

/// The reset form (`docs/accounts/account-reset.md`): a dialog as signing in is, at
/// an address of its own that shows the start page with it open; complete
/// in the first response with every field labelled and the warning before a
/// new vault; reached by a plain link from the sign-in form and from the
/// FAQ; in no sitemap. Without script its address says that it needs
/// script, of the recovery code too.
#[tokio::test]
async fn the_reset_page_is_linked_from_signing_in_and_listed_nowhere() {
    let app = app(true);
    let (status, _, html) = get(&app, "/en/reset", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("Set a new password – Baylee"));
    for id in [
        "reset-mail-name",
        "reset-name",
        "reset-code",
        "reset-keep",
        "reset-new",
        "reset-recovery",
        "reset-confirm",
        "reset-password",
        "reset-repeat",
    ] {
        assert_eq!(count(&html, &format!(" id=\"{id}\"")), 1, "{id}");
        assert_eq!(count(&html, &format!(" for=\"{id}\"")), 1, "{id}: a label");
    }
    // the data is kept unless the person says otherwise, and the choice
    // that loses it is described by the warning
    let radios: Vec<&str> = tags(&html, "input")
        .into_iter()
        .filter(|tag| tag.contains("type=\"radio\""))
        .collect();
    assert_eq!(radios.len(), 2);
    assert!(radios[0].contains("id=\"reset-keep\"") && radios[0].contains(" checked"));
    assert!(
        radios[1].contains("id=\"reset-new\"")
            && radios[1].contains("aria-describedby=\"reset-warning\"")
            && !radios[1].contains(" checked")
    );
    assert_eq!(count(&html, " id=\"reset-warning\""), 1);
    assert!(html.contains("your encrypted data is lost for good"));
    // the block for someone without a code stands before the form that
    // redeems one, in the first response, and nothing typed has a name
    let block = html
        .find("aria-labelledby=\"reset-mail-title\"")
        .expect("the block");
    let steps = html.find("id=\"reset-steps\"").expect("the form");
    assert!(block < steps);
    assert_eq!(count(&html, " id=\"reset-mail-title\""), 1);
    assert!(html.contains("Send a code by e-mail"));
    let named: Vec<&str> = tags(&html[block..], "input")
        .into_iter()
        .filter(|tag| tag.contains(" name=") && !tag.contains("type=\"radio\""))
        .collect();
    assert_eq!(named, Vec::<&str>::new());
    let noscript = html.split("<noscript>").nth(1).expect("a noscript");
    assert!(noscript.starts_with(
        "<p class=\"notice auth-noscript wrap\">Setting a new password needs JavaScript"
    ));
    // the address is the start page with this dialog named as the open one;
    // the three dialogs are each there once, and it stays out of the index
    assert!(html.contains("<html lang=\"en\" dir=\"ltr\" data-auth=\"reset\">"));
    assert!(html.contains("id=\"hero-title\""));
    for id in ["auth-signin", "auth-register", "auth-reset"] {
        assert_eq!(count(&html, &format!(" id=\"{id}\"")), 1, "{id}");
    }
    assert!(html.contains("<meta name=\"robots\" content=\"noindex"));
    assert!(!html.contains("rel=\"canonical\""));

    let (status, headers, _) = get(&app, "/reset", &[("accept-language", "de")]).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], "/de/reset");

    // the other two forms' addresses likewise, and a page that is not a
    // form names none
    for (path, form) in [("/de/signin", "signin"), ("/de/register", "register")] {
        let (status, _, html) = get(&app, path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(
            html.contains(&format!(
                "<html lang=\"de\" dir=\"ltr\" data-auth=\"{form}\">"
            )),
            "{path}"
        );
        assert!(html.contains("id=\"hero-title\""), "{path}");
        assert!(
            html.contains("<meta name=\"robots\" content=\"noindex"),
            "{path}"
        );
    }

    // the sign-in form's link, in the dialog every page carries
    let (_, _, signin) = get(&app, "/de/signin", &[]).await;
    assert_eq!(count(&signin, "href=\"/de/reset\""), 1);
    let (_, _, home) = get(&app, "/de/", &[]).await;
    assert_eq!(count(&home, "href=\"/de/reset\""), 1, "in the dialog");
    assert!(home.contains("<html lang=\"de\" dir=\"ltr\">"));
    assert_eq!(count(&home, " id=\"auth-reset\""), 1);
    // the FAQ's answer, beside the dialog's
    let (_, _, faq) = get(&app, "/en/faq", &[]).await;
    assert_eq!(count(&faq, "href=\"/en/reset\""), 2);
    assert!(!faq.contains("cannot be redeemed"));

    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert!(!sitemap.contains("/reset"));
    for lang in Lang::ALL {
        let (status, _, html) = get(&app, &format!("/{}/reset", lang.code()), &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        assert_eq!(count(&html, " id=\"reset-warning\""), 1, "{lang:?}");
    }
}

/// The consent to a browser's sign-in at a gateway: an address gateways link for
/// good, a page of its own with its island, framed by nobody, listed nowhere, and
/// without script it says that nothing was passed on.
#[tokio::test]
async fn the_consent_to_a_gateway_s_sign_in_is_a_page_listed_nowhere() {
    let app = app(true);
    // The page itself and no redirect, in the visitor's language, and for this visit
    // alone: beside it goes what the browser said of the site it came from.
    let (_, _, german) = get(&app, "/de/authorize", &[]).await;
    for word in ["none", "same-origin", "same-site", "cross-site"] {
        let said = [("accept-language", "de"), ("sec-fetch-site", word)];
        for address in ["/authorize", "/de/authorize"] {
            let (status, headers, html) = get(&app, address, &said).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(html, german, "{address}");
            assert_eq!(headers["server-timing"], format!("came;desc=\"{word}\""));
            assert_eq!(headers["cache-control"], "no-store");
        }
        let (_, headers, _) = get(&app, "/de/security", &said).await;
        assert!(!headers.contains_key("server-timing"));
    }
    let (_, headers, _) = get(&app, "/authorize", &[]).await;
    assert_eq!(headers["vary"], "Accept-Language");
    assert!(!headers.contains_key("server-timing"));
    for unknown in [
        &[("sec-fetch-site", "same-site\", x;desc=\"")][..],
        &[("sec-fetch-site", "Same-Site")],
        &[("sec-fetch-site", "same-site"), ("sec-fetch-site", "none")],
    ] {
        let (_, headers, _) = get(&app, "/authorize", unknown).await;
        assert!(!headers.contains_key("server-timing"), "{unknown:?}");
    }
    for lang in Lang::ALL {
        let (status, headers, html) = get(&app, &format!("/{}/authorize", lang.code()), &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        secured(&headers);
        assert_eq!(headers["x-frame-options"], "DENY");
        assert_eq!(headers["referrer-policy"], "no-referrer");
        assert!(
            headers["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("frame-ancestors 'none'")
        );
        assert!(html.contains("<meta name=\"robots\" content=\"noindex"));
        assert!(!html.contains("rel=\"canonical\""));
        assert_eq!(count(&html, " id=\"authorize-steps\""), 1, "{lang:?}");
        assert!(html.contains(words::authorize_noscript(lang)), "{lang:?}");
        // the question, the way on and any gateway's name come from Central alone
        assert_eq!(count(&html, " id=\"authorize-go\""), 0, "{lang:?}");
        // the script that takes the request out of the address comes before
        // the one that starts the islands
        let boot = html.find("/assets/boot.").expect("the first script");
        let islands = html.find("/assets/islands.").expect("the islands");
        assert!(boot < islands, "{lang:?}");
    }
    for listing in ["/sitemap.xml", "/en/", "/en/gateways"] {
        let (_, _, body) = get(&app, listing, &[]).await;
        assert!(!body.contains("/authorize"), "{listing}");
    }
}

/// The consent to signing in Baylee's own page: a page of its own with its island, framed
/// by nobody, listed nowhere, and without script it says that nothing was passed on.
#[tokio::test]
async fn the_consent_to_signing_in_baylee_s_page_is_a_page_listed_nowhere() {
    let app = app(true);
    let (status, headers, _) = get(&app, "/authorize-page", &[("accept-language", "de")]).await;
    assert_eq!(status, StatusCode::FOUND);
    // without a fragment of its own, so the browser keeps the request's
    assert_eq!(headers["location"], "/de/authorize-page");
    // the request's mark goes along, and where the browser came from
    let mark = "0f".repeat(32);
    let marked = format!("/authorize-page?request={mark}");
    let (_, headers, _) = get(&app, &marked, &[("accept-language", "de")]).await;
    assert_eq!(
        headers["location"],
        format!("/de/authorize-page?request={mark}")
    );
    assert_eq!(headers["referrer-policy"], "origin");
    let (_, headers, _) = get(&app, "/authorize", &[]).await;
    assert_eq!(headers["referrer-policy"], "no-referrer");
    for lang in Lang::ALL {
        let (status, headers, html) =
            get(&app, &format!("/{}/authorize-page", lang.code()), &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        secured(&headers);
        assert_eq!(headers["x-frame-options"], "DENY");
        assert_eq!(headers["referrer-policy"], "no-referrer");
        assert!(html.contains("<meta name=\"robots\" content=\"noindex"));
        assert!(!html.contains("rel=\"canonical\""));
        assert_eq!(count(&html, " id=\"authorize-steps\""), 1, "{lang:?}");
        assert!(html.contains(words::authorize_noscript(lang)), "{lang:?}");
        // the question, the page's name and the password box come from Central's answer
        assert_eq!(count(&html, " id=\"authorize-go\""), 0, "{lang:?}");
        assert_eq!(count(&html, " id=\"authorize-secret\""), 0, "{lang:?}");
        let boot = html.find("/assets/boot.").expect("the first script");
        let islands = html.find("/assets/islands.").expect("the islands");
        assert!(boot < islands, "{lang:?}");
    }
    for listing in ["/sitemap.xml", "/en/", "/en/gateways"] {
        let (_, _, body) = get(&app, listing, &[]).await;
        assert!(!body.contains("/authorize-page"), "{listing}");
    }
}

/// The privacy notice tells of the optional e-mail address in a part of
/// its own, after the account's, in the contents too; the account's part
/// still says that no account needs one.
#[tokio::test]
async fn the_privacy_notice_has_a_part_for_the_e_mail_address() {
    let app = app(true);
    for lang in Lang::ALL {
        let (status, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        assert_eq!(count(&html, "<h2 id=\"email\">"), 1, "{lang:?}");
        assert_eq!(count(&html, "href=\"#email\""), 1, "{lang:?}");
        let at = |id: &str| html.find(&format!("<h2 id=\"{id}\">")).expect("a part");
        assert!(
            at("account") < at("email") && at("email") < at("cookie"),
            "{lang:?}"
        );
        // the processor by its names, in every language
        assert!(
            html.contains("mailbox.org") && html.contains("Heinlein Hosting GmbH"),
            "{lang:?}"
        );
    }
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(english.contains("An e-mail address is optional. An account needs none."));
    assert!(english.contains("you need no e-mail address"));
    assert!(english.contains("As of 1 January 2027"));
    // The minimum age (owner, 25.11.2026), and a consent under 16 (Art. 8).
    assert!(english.contains("You may create an account from the age of 13."));
    assert!(english.contains("If you are under 16, a consent counts only with"));
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(german.contains("Eine E-Mail-Adresse ist freiwillig. Ein Account braucht keine."));
    assert!(german.contains("eine E-Mail-Adresse brauchst du nicht"));
    assert!(german.contains("Einen Account darfst du ab 13 Jahren anlegen."));
    assert!(german.contains("Bist du jünger als 16, gilt eine Einwilligung nur mit"));
}

#[tokio::test]
async fn the_privacy_notice_covers_sign_in_and_recipients_in_every_language() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        assert_eq!(count(&html, "__Host-baylee-play"), 1, "{lang:?}");
        assert_eq!(count(&html, "play.baylee.app"), 2, "{lang:?}");
        assert!(
            words::privacy_telegram(lang).contains("Telegram"),
            "{lang:?}"
        );
        for paragraph in [
            words::privacy_page(lang),
            words::privacy_device_sign_in(lang),
            words::privacy_admin(lang),
            words::privacy_assistant(lang),
            words::privacy_telegram(lang),
            words::privacy_transfers_end(lang),
        ] {
            assert_eq!(count(&html, paragraph), 1, "{lang:?}: {paragraph}");
        }
        assert!(words::privacy_device_sign_in(lang).contains("90"));
        // the parts beside others with a legal basis name theirs; Spanish,
        // French and Portuguese call the GDPR "RGPD"
        for paragraph in [
            words::privacy_page(lang),
            words::privacy_device_sign_in(lang),
            words::privacy_about(lang),
            words::privacy_about_answers(lang),
        ] {
            assert!(
                ["GDPR", "DSGVO", "RGPD"]
                    .iter()
                    .any(|law| paragraph.contains(law)),
                "{lang:?}: {paragraph}"
            );
        }
        // what the site and what play.baylee.app keep in the browser
        let (_, rest) = html.split_once("<h2 id=\"device\">").expect("a part");
        let (device, _) = rest.split_once("</section>").expect("its end");
        let (site, play) = device.split_once("play.baylee.app").expect("the game");
        assert!(site.contains("TDDDG") && play.contains("TDDDG"), "{lang:?}");
        for limit in ["60", "30", "12"] {
            assert!(words::privacy_page(lang).contains(limit), "{lang:?}");
        }
    }
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(english.contains("A one-time code is valid for 60 seconds."));
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(german.contains("30 Minuten nach der letzten Erneuerung"));
    assert!(german.contains("mit ihrem Passwort oder einem Gerät angemeldet"));
    assert!(german.contains("ein Gerät zur Anmeldung hinzugefügt hast"));
    assert!(german.contains("Standardvertragsklauseln der EU-Kommission"));
}

/// The website's own session is two cookies: access for 15 minutes, and its
/// renewal, which ends after three days without use and 30 days after the
/// sign-in (`docs/accounts/browser.md` §"Session cookies"). The 12 hours are
/// the Baylee app's and a gateway's.
#[tokio::test]
async fn the_privacy_notice_names_both_session_cookies_and_their_times() {
    let app = app(true);
    let three_and_thirty_days =
        |text: &str| text.contains("30") && text.replace("30", "").contains('3');
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        let html = html.replace(" translate=\"no\"", "");
        let (_, rest) = html.split_once("<h2 id=\"cookie\">").expect("a part");
        let (part, _) = rest.split_once("</section>").expect("its end");
        let (own, _) = part.split_once("TDDDG").expect("the legal basis");
        assert_eq!(count(own, "<code>__Host-central</code>"), 1, "{lang:?}");
        assert_eq!(
            count(own, "<code>__Host-central-refresh</code>"),
            1,
            "{lang:?}"
        );
        assert!(own.contains("15"), "{lang:?}");
        assert!(three_and_thirty_days(own), "{lang:?}");
        assert!(!own.contains("12"), "{lang:?}");
        // the account's part ends with the app's times, then the website's
        let (_, website) = words::privacy_account(lang)
            .rsplit_once("12")
            .expect("the app's hours");
        assert!(three_and_thirty_days(website), "{lang:?}");
    }
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    let german = german.replace(" translate=\"no\"", "");
    assert!(german.contains("Die Sitzungscookies</h2>"));
    assert!(german.contains(
        "Beim Anmelden setzt die Webseite zwei Cookies: <code>__Host-central</code> kennzeichnet \
         deine Sitzung und gilt 15 Minuten. <code>__Host-central-refresh</code> verlängert sie, \
         solange du die Webseite nutzt. Es endet nach 3 Tagen ohne Nutzung, spätestens 30 Tage \
         nach der Anmeldung. Beide werden nur an baylee.app gesendet und sind für Skripte nicht \
         lesbar. Sie sind unbedingt erforderlich, damit du angemeldet bleibst, und brauchen \
         dafür keine Einwilligung. Rechtsgrundlage: § 25 Abs. 2 Nr. 2 TDDDG und Art. 6 Abs. 1 \
         lit. b DSGVO."
    ));
}

/// The privacy notice says who sees that an account is online (its friends,
/// while the Baylee app is connected, `docs/website/push-socket.md`), what else they
/// see of its status, that it can appear offline, and that Central keeps
/// only that choice; and, in every language, on what basis the push
/// providers carry notifications to the USA.
#[tokio::test]
async fn the_privacy_notice_says_who_sees_an_account_online() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        assert!(html.contains("Data Privacy Framework"), "{lang:?}");
    }
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(english.contains("your friends (contacts you both accepted) see that you are online"));
    assert!(english.contains("whether you are away, playing"));
    assert!(english.contains("With “offline” they never see you online."));
    assert!(english.contains("Central keeps only in memory while the connection is open"));
    assert!(
        english.contains("Your choice (online, away, offline) Central stores with your account")
    );
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(german.contains(
        "sehen deine Freunde (Kontakte, die ihr beide angenommen habt), dass du online bist"
    ));
    assert!(german.contains("ob du abwesend bist, spielst"));
    assert!(german.contains("Bei „offline“ sehen sie dich nie online."));
    assert!(german.contains("hält Central nur im Arbeitsspeicher, solange die Verbindung besteht"));
    assert!(
        german.contains(
            "Deine Wahl (online, abwesend, offline) speichert Central mit deinem Account"
        )
    );
    assert!(german.contains("Stand: 1. Januar 2027"));
}

#[tokio::test]
async fn the_privacy_notice_explains_how_signed_in_bugs_count() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        assert_eq!(count(&html, "href=\"#bughunter\""), 1, "{lang:?}");
        let (_, rest) = html
            .split_once("<h2 id=\"bughunter\">Bughunter</h2>")
            .expect("badge section");
        let (body, _) = rest.split_once("</section>").expect("notice");
        assert!(body.contains("2027"), "{lang:?}");
        if lang == Lang::De {
            assert!(body.contains("Sitzungskennung"));
            assert!(body.contains("bis zur Löschung deines Kontos"));
        } else if lang == Lang::En {
            assert!(body.contains("session identifier"));
            assert!(body.contains("until you delete your account"));
        }
    }
}

/// The privacy notice says what opening the replays asks Central and what the
/// game server keeps of the answer, and names the language models' providers
/// among the recipients outside the European Economic Area, both in the
/// owner's words of 24.12.2026.
#[tokio::test]
async fn the_privacy_notice_tells_of_replays_and_of_models_outside_the_eea() {
    let app = app(true);
    let part = |html: &str, id: &str| {
        let (_, rest) = html
            .split_once(&format!("<h2 id=\"{id}\">"))
            .expect("a part");
        rest.split_once("</section>").expect("its end").0.to_owned()
    };
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(part(&german, "ranked").contains(
        "Wenn du deine Replays öffnest, fragt unser Spielserver bei Baylee Central nach, welche \
         Ranked-Partien deine waren. Er speichert das nur, wenn du eine davon archivierst. \
         Spielst du gegen ein Sprachmodell, erhält dessen Anbieter den Verlauf der Partie, aber \
         nicht deinen Namen."
    ));
    // the basis is the push services' alone, so it stands before the models
    assert!(part(&german, "recipients").contains(
        "Länder außerhalb des Europäischen Wirtschaftsraums: Wenn du Benachrichtigungen \
         einschaltest, überbringt sie der Push-Dienst deines Browsers (Google, Mozilla oder \
         Apple, USA). Grundlage ist der Angemessenheitsbeschluss der EU-Kommission zum \
         EU-US-Datenschutzrahmen (Data Privacy Framework), soweit der Anbieter danach \
         zertifiziert ist. Spielst du gegen ein Sprachmodell, kann dessen Anbieter den Verlauf \
         der Partie, ohne deinen Namen, auch dort verarbeiten."
    ));
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(part(&english, "ranked").contains(
        "When you open your replays, our game server asks Baylee Central which ranked games were \
         yours. It stores that only if you archive one of them."
    ));
    assert!(part(&english, "recipients").contains(
        "as far as the provider is certified under it. If you play against a language model, its \
         provider may process the course of the game, without your name, outside the European \
         Economic Area too."
    ));
}

/// The privacy notice tells of ranked play in a part of its own, after the
/// Tower's, in the contents too: that its boards are public whether or not
/// the player profile is, that a game's gateways see an alias and the relay,
/// and how long a game's private replay material stays (`docs/gateways/ranked.md`).
#[tokio::test]
async fn the_privacy_notice_has_a_part_for_ranked_play() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        assert_eq!(count(&html, "<h2 id=\"ranked\">"), 1, "{lang:?}");
        assert_eq!(count(&html, "href=\"#ranked\""), 1, "{lang:?}");
        let at = |id: &str| html.find(&format!("<h2 id=\"{id}\">")).expect("a part");
        assert!(
            at("tower") < at("ranked") && at("ranked") < at("email"),
            "{lang:?}"
        );
        // Russian writes the rating "Эло"
        assert!(html.contains("Elo") || html.contains("Эло"), "{lang:?}");
    }
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(english.contains("once the game has started"));
    assert!(english.contains("its figures from the deck board"));
    assert!(english.contains("even with their player profile turned off"));
    assert!(english.contains("so the gateway does not see your IP address"));
    assert!(english.contains("usually within minutes, at the latest the following day"));
    assert!(english.contains("Central deletes queue entries daily once they are a day old"));
    assert!(english.contains("These data are part of your account"));
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(german.contains("sobald die Partie begonnen hat, den Namen deines Decks"));
    assert!(german.contains("Den Eintrag für den Tisch löscht Central bei Spielende."));
    assert!(german.contains("auch wenn sein Spielerprofil abgeschaltet ist"));
    assert!(german.contains("das Gateway sieht dabei nicht deine IP-Adresse"));
    assert!(german.contains("meist nach wenigen Minuten, spätestens am folgenden Tag"));
}

/// Public results, covers, spectator access and Advent each have their own
/// paragraph. German and English use the wording of the full notice.
#[tokio::test]
async fn the_privacy_notice_says_what_a_public_profile_shows() {
    let app = app(true);
    let paragraphs = |html: &str| -> Vec<String> {
        let (_, rest) = html.split_once("<h2 id=\"ranked\">").expect("the part");
        let (part, _) = rest.split_once("</section>").expect("its end");
        let texts = part.split("<p>").skip(1);
        texts
            .map(|text| text.split("</p>").next().unwrap_or_default().to_owned())
            .collect()
    };
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        let parts = paragraphs(&html);
        assert_eq!(parts.len(), 5, "{lang:?}");
        assert_eq!(parts[2], words::privacy_book(lang), "{lang:?}");
        assert_eq!(parts[3], words::privacy_spectators(lang), "{lang:?}");
        let since = match lang {
            Lang::En => "on or after 1 January 2027",
            Lang::De => "ab dem 1. Januar 2027",
            Lang::Fr => "à partir du 1er janvier 2027",
            Lang::It => "dal 1º gennaio 2027 in poi",
            Lang::Es => "a partir del 1 de enero de 2027",
            Lang::PtBr => "a partir de 1º de janeiro de 2027",
            Lang::Ru => "с 1 января 2027 года",
            Lang::Ja => "2027年1月1日以降",
            Lang::Ko => "2027년 1월 1일부터",
            Lang::ZhHans | Lang::ZhHant => "2027 年 1 月 1 日起",
        };
        assert!(parts[3].contains(since), "{lang:?}");
        assert!(
            !html.contains("[DATE]") && !html.contains("[DATUM]"),
            "{lang:?}"
        );
        let games = words::privacy_ranked_profile(lang);
        assert!(
            games.contains("AI")
                || games.contains("IA")
                || games.contains("KI")
                || games.contains("ИИ"),
            "{lang:?}"
        );
        assert!(
            words::privacy_profile_advent(lang).contains("24"),
            "{lang:?}"
        );
    }
    let german = [
        "Ist dein Profil öffentlich, zeigt es auch deine beendeten Ranglistenpartien: Tag, Saison, \
         Format, Ergebnis und deine Elo-Zahl mit ihrer Änderung. Menschliche Gegner nennt es nur, \
         wenn auch deren Profil öffentlich ist, KI-Gegner immer. Umgekehrt steht die Partie auch im \
         öffentlichen Profil deines Gegners, mit deinem Namen nur, wenn dein Profil öffentlich ist.",
        "In deinem öffentlichen Profil sieht jeder deine Medaillen und Abzeichen. Es zeigt auch \
         deine Ränge aus den letzten zwölf Saisons, in denen du Ranglistenpartien gespielt hast. \
         Für vergangene Saisons sind nur einzelne Platzierungen bekannt. Du entscheidest für jedes \
         Deck einzeln, ob du sein Cover zeigst. Darauf stehen Name, Format und Farben, je nach \
         Deck auch Commander, Kartenmotiv, Wertung und letzter Spieltag. Die Kartenliste bleibt \
         verborgen. Central löscht das Cover, wenn du es ausblendest, dein Profil auf privat \
         stellst oder dein Konto löschst.",
        "Über dein öffentliches Profil können angemeldete Spieler beendete Partien ansehen, die \
         ab dem 1. Januar 2027 begonnen haben. Das gilt für Ranglistenpartien und für offene \
         Tische, die Zuschauer zulassen. Sie sehen die Partie aus Zuschauersicht. Verdeckte Karten \
         bleiben verborgen. Partien an privaten Tischen erscheinen nie. Das gilt auch für Partien, \
         die wegen einer Meldung oder durch die Moderation abgebrochen wurden. Stellst du dein \
         Profil auf privat, verschwindet deine Partieliste innerhalb einer Minute. In dieser Zeit \
         verschwindet auch dein Name aus den Partielisten der anderen Spieler. Über das \
         öffentliche Profil eines Mitspielers kann die Partie weiter zu sehen sein.",
        "Ist dein Profil öffentlich, zeigt es auch, in wie vielen Jahren du alle 24 Türchen des \
         Adventskalenders geöffnet hast.",
    ];
    let (_, _, html) = get(&app, "/de/privacy", &[]).await;
    assert_eq!(paragraphs(&html)[1..], german);
    assert!(!html.contains("einen Decknamen nur, solange eine Partie läuft"));
    assert!(!html.contains("Replays und Partien an privaten Tischen zeigt es nie"));
}

#[tokio::test]
async fn the_privacy_notice_distinguishes_account_details_from_counts() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/privacy", lang.code()), &[]).await;
        let date = match lang {
            Lang::De => "Stand: 1. Januar 2027",
            Lang::En => "As of 1 January 2027",
            Lang::Es => "A fecha de 1 de enero de 2027",
            Lang::Fr => "En date du 1er janvier 2027",
            Lang::It => "Aggiornata al 1º gennaio 2027",
            Lang::PtBr => "Em 1º de janeiro de 2027",
            Lang::Ru => "По состоянию на 1 января 2027 года",
            Lang::Ja => "2027年1月1日現在",
            Lang::Ko => "2027년 1월 1일 기준",
            Lang::ZhHans | Lang::ZhHant => "截至 2027 年 1 月 1 日",
        };
        assert_eq!(words::privacy_updated(lang), date, "{lang:?}");
        assert!(html.contains(date), "{lang:?}");
        let title = words::privacy_about_title(lang);
        assert_eq!(count(&html, &format!("href=\"#about\">{title}</a>")), 1);
        let (before, rest) = html
            .split_once(&format!("<h2 id=\"about\">{title}</h2>"))
            .expect("account details");
        assert!(before.contains("<h2 id=\"account\">"), "{lang:?}");
        let (body, after) = rest.split_once("</section>").expect("end of section");
        assert!(after.contains("<h2 id=\"challenges\">"), "{lang:?}");
        let answers = words::privacy_about_answers(lang);
        let access = words::privacy_about_access(lang);
        let details = words::privacy_about(lang);
        assert_eq!(
            body,
            format!("<p>{details}</p><p>{answers}</p><p>{access}</p>"),
            "{lang:?}"
        );
        assert!(answers.contains("13") && access.contains("400"), "{lang:?}");
        assert!(answers.contains(words::about_you_title(lang)), "{lang:?}");
        assert!(access.contains(words::about_you_title(lang)), "{lang:?}");
        assert!(words::privacy_recipients(lang).contains(title), "{lang:?}");
        assert!(words::privacy_counts(lang).contains("25"), "{lang:?}");
    }
}

#[test]
fn both_full_notices_fit_and_agree_with_the_website() {
    for (lang, record) in [
        (Lang::De, include_str!("../../../legal/privacy.de.md")),
        (Lang::En, include_str!("../../../legal/privacy.en.md")),
    ] {
        assert!(record.len() <= central_api::terms::MAX_TEXT_BYTES);
        assert!(record.starts_with("<!-- version: 2027-01-01 -->\n<!-- updated: 2027-01-01 -->\n"));
        let about = format!(
            "- **{}**\n  {}\n\n  {}\n\n  {}\n",
            words::privacy_about_title(lang),
            words::privacy_about(lang),
            words::privacy_about_answers(lang),
            words::privacy_about_access(lang),
        );
        assert_eq!(count(record, &about), 1, "{lang:?}");
        let mail = match lang {
            Lang::De => "schickt Central eine E-Mail an deine bestätigte Adresse.",
            _ => "Central sends an e-mail to your confirmed address.",
        };
        assert!(record.contains(mail));
        let record = record.split_whitespace().collect::<Vec<_>>().join(" ");
        for text in [
            words::privacy_ranked_profile(lang),
            words::privacy_book(lang),
            words::privacy_spectators(lang),
            words::privacy_profile_advent(lang),
            words::privacy_assistant(lang),
            words::privacy_telegram(lang),
        ] {
            assert!(record.contains(text), "{lang:?}: {text}");
        }
        // the website writes this legal basis as a sentence, the notice in
        // italics behind the entry
        let (basis, telegram) = match lang {
            Lang::De => (
                " Rechtsgrundlage: ",
                "Art. 6 Abs. 1 lit. f DSGVO (unser Interesse, auf Nachrichten und Fehler schnell \
                 zu reagieren)",
            ),
            _ => (
                " Legal basis: ",
                "Art. 6(1)(f) GDPR (our interest in responding quickly to messages and bugs)",
            ),
        };
        let (said, law) = words::privacy_device_sign_in(lang)
            .rsplit_once(basis)
            .expect("a legal basis");
        let law = law.trim_end_matches('.');
        // the website's part on recipients names none
        for (said, law) in [
            (said, law),
            (words::privacy_assistant(lang), law),
            (words::privacy_telegram(lang), telegram),
        ] {
            let entry = format!("{said} *{law}*");
            assert!(record.contains(&entry), "{lang:?}: {entry}");
        }
    }
}

/// The privacy notice tells of the encrypted backups in Google Drive in a
/// part of its own, before the recipients, in the contents too, and the
/// recipients name Google; the security page has a block about them that
/// leads to that part. Google's brand check reads both (`legal/README.md`).
#[tokio::test]
async fn the_backups_have_a_part_in_privacy_and_a_block_on_security() {
    let app = app(true);
    for lang in Lang::ALL {
        let code = lang.code();
        let (_, _, html) = get(&app, &format!("/{code}/privacy"), &[]).await;
        assert_eq!(count(&html, "<h2 id=\"backups\">"), 1, "{lang:?}");
        assert_eq!(count(&html, "href=\"#backups\""), 1, "{lang:?}");
        let at = |id: &str| html.find(&format!("<h2 id=\"{id}\">")).expect("a part");
        assert!(
            at("impressum") < at("backups") && at("backups") < at("recipients"),
            "{lang:?}"
        );
        assert!(html.contains("Google Ireland Limited"), "{lang:?}");
        assert!(html.contains("drive.file"), "{lang:?}");
        assert!(html.contains("Limited Use"), "{lang:?}");
        let (_, _, html) = get(&app, &format!("/{code}/security"), &[]).await;
        assert_eq!(count(&html, " id=\"backup\""), 1, "{lang:?}");
        assert!(html.contains("Baylee Backup"), "{lang:?}");
        assert!(
            html.contains(&format!("href=\"/{code}/privacy#backups\"")),
            "{lang:?}"
        );
    }
    let (_, _, german) = get(&app, "/de/privacy", &[]).await;
    assert!(german.contains("Google kann die Sicherungen nicht lesen."));
    assert!(german.contains("Stündliche Sicherungen bleiben höchstens 14 Tage"));
    let (_, _, english) = get(&app, "/en/privacy", &[]).await;
    assert!(english.contains("Google cannot read the backups."));
}

/// Central's figures (the accounts, and what a gateway says is happening
/// on it): in the strip and on the gateway's card while a source reports
/// them, and nowhere when nobody does. A number nobody reported is never
/// drawn as a zero.
#[tokio::test]
async fn the_figures_are_shown_only_while_a_source_reports_them() {
    let reported = app(true);
    let (_, _, home) = get(&reported, "/de/", &[]).await;
    // the strip adds up what the four reporting gateways say, each group
    // a short label and its figures, each figure its glyph and number with
    // its name for a screen reader
    // (the last two stand beside the gateways too, for a phone, whose strip
    // leaves them out)
    for (label, figures, times) in [
        ("Spieler", &["44", "34", "9"][..], 1),
        ("Partien", &["12", "4"][..], 1),
        ("Konten", &["1.180", "54"][..], 2),
        ("Aufrufe", &["48.213"][..], 2),
    ] {
        assert_eq!(
            count(
                &home,
                &format!("<span class=\"strip-label\">{label}</span>")
            ),
            times,
            "{label}"
        );
        for figure in figures {
            assert_eq!(
                count(
                    &home,
                    &format!("<span>{figure}</span><span class=\"visually-hidden\">")
                ),
                times,
                "{label}: {figure}"
            );
        }
    }
    // the accounts' sum, people's and the AIs' together
    assert_eq!(
        count(
            &home,
            "Σ</span>1.234<span class=\"visually-hidden\"> insgesamt</span>"
        ),
        2
    );
    // the gateways online, of all that are listed
    assert_eq!(
        count(&home, "<span>5</span><span class=\"strip-of\">/ 7</span>"),
        1
    );
    assert!(home.contains("title=\"Gateways: 5 online, 2 offline\""));
    // the section's four tiles: 5 of 7 online, and the same sums
    assert_eq!(count(&home, "class=\"dir-stat glass\""), 4);
    assert!(home.contains("<span class=\"num\">5</span><span class=\"dir-stat-of\">/ 7</span>"));
    assert_eq!(count(&home, "<span class=\"num\">44</span>"), 1);
    // its first four gateways, each with its counts
    assert_eq!(count(&home, "<li data-find=\""), 4);
    assert_eq!(count(&home, "class=\"gw-now\""), 4);
    let (_, _, gateways) = get(&reported, "/en/gateways", &[]).await;
    // the online gateways that report, not the silent and the offline ones
    assert_eq!(count(&gateways, "class=\"gw-now\""), 4);
    assert_eq!(count(&gateways, "class=\"dir-stat glass\""), 4);
    assert_eq!(count(&gateways, "<span class=\"num\">44</span>"), 1);
    assert_eq!(count(&gateways, "<dt>Players</dt>"), 4);

    let silent = app(false);
    for path in ["/de/", "/en/", "/en/gateways"] {
        let (_, _, html) = get(&silent, path, &[]).await;
        for never in [
            "gw-now",
            "Konten",
            "Im Spiel<",
            "strip-label\">Online",
            "strip-label\">In game",
            "strip-label\">Online",
            "strip-label\">Accounts",
            "strip-label\">Partien",
            "strip-label\">Games",
            "strip-label\">Offene Tische",
            "strip-label\">Open tables",
            "<dd class=\"num\">0</dd>",
        ] {
            assert!(!html.contains(never), "{path}: {never}");
        }
    }
}

/// The strip under the bar, for every set of silent sources: nothing of
/// GitHub's, a group a cell in the owner's order (the gateways, the
/// players, the games, the accounts, the views), each group with the
/// figures its sources report and none for one that is silent, a group
/// with none left out, and the number of cells written where the
/// stylesheet reads it (`data-count`, by which it lays them out in even
/// lines).
#[tokio::test]
async fn the_strip_has_a_cell_for_each_reported_group_and_nothing_of_github() {
    for silent in 0_u8..16 {
        let mut config = Config::development(site(), Some(data()));
        config.origin = "https://baylee.app".into();
        let state = central_web_server::app(config).expect("app");
        let app = router(Arc::clone(&state));
        let live = silent & 1 == 0;
        let population = silent & 2 == 0;
        let accounts = silent & 4 == 0;
        let views = silent & 8 == 0;
        install(&state.data, |snapshot| {
            if !live {
                for gateway in snapshot.gateways.iter_mut().flatten() {
                    gateway.activity = None;
                }
            }
            if !population {
                snapshot.population = None;
            }
            if !accounts {
                snapshot.accounts = None;
            }
            if !views {
                snapshot.views = None;
            }
        });
        let (_, _, home) = get(&app, "/en/", &[]).await;
        let mark = home.find("class=\"strip\"").expect("the strip");
        let start = home[..mark].rfind("<section").expect("its section");
        let strip = &home[start..start + home[start..].find("</section>").expect("its end")];
        let players = live || population;
        let counted = population || accounts;
        let cells = 1
            + usize::from(players)
            + usize::from(live)
            + usize::from(counted)
            + usize::from(views);
        assert_eq!(count(strip, "class=\"strip-cell"), cells, "{silent:04b}");
        // what a phone's one line leaves out stands beside the gateways
        let later = usize::from(counted) + usize::from(views);
        assert_eq!(count(strip, "class=\"strip-cell is-later\""), later);
        assert_eq!(
            count(&home, "class=\"strip-cell is-later\""),
            2 * later,
            "{silent:04b}"
        );
        assert_eq!(
            count(&home, "class=\"strip-list strip-rest\""),
            usize::from(later > 0)
        );
        assert!(
            strip.contains(&format!("data-count=\"{cells}\"")),
            "{silent:04b}"
        );
        assert!(strip.contains("aria-label=\"Baylee in numbers\""));
        // the groups in the owner's order, each where its sources speak
        let order: Vec<usize> = [
            (true, "<span class=\"strip-label\">Gateways</span>"),
            (true, "<a href=\"/en/gateways\"><span>5</span><span class=\"strip-of\">/ 7</span></a>"),
            (players, "<span aria-hidden=\"true\" class=\"dot ok live\"></span><span class=\"strip-label\">Players</span>"),
            (live, "<span title=\"People online\" class=\"strip-fig\">"),
            (live, "<span>44</span><span class=\"visually-hidden\"> People online</span>"),
            (live, "<span>34</span><span class=\"visually-hidden\"> People playing</span>"),
            (population, "<span>9</span><span class=\"visually-hidden\"> AIs online</span>"),
            (live, "<span aria-hidden=\"true\" class=\"dot ok live\"></span><span class=\"strip-label\">Games</span>"),
            (live, "<span>12</span><span class=\"visually-hidden\"> Games</span>"),
            (live, "<span>4</span><span class=\"visually-hidden\"> Open tables</span>"),
            (counted, "<span class=\"strip-label\">Accounts</span>"),
            (population, "<span>1,180</span><span class=\"visually-hidden\"> Human accounts</span>"),
            (population, "<span>54</span><span class=\"visually-hidden\"> AI accounts</span>"),
            (population, "<span class=\"strip-sigma\" aria-hidden=\"true\">Σ</span>1,234<span class=\"visually-hidden\"> in total</span>"),
            (!population && accounts, "<span>1,234</span><span class=\"visually-hidden\"> Accounts at Baylee Central</span>"),
            (views, "<span class=\"strip-label\">Views</span>"),
            (views, "<span>48,213</span><span class=\"visually-hidden\"> Views</span>"),
        ]
        .iter()
        .map(|(shown, words)| {
            assert_eq!(strip.contains(words), *shown, "{silent:04b}: {words}");
            strip.find(words).unwrap_or(0)
        })
        .filter(|at| *at > 0)
        .collect();
        assert!(order.is_sorted(), "{silent:04b}: {order:?}");
        for never in [
            "github.com",
            "<code",
            "v0.2.0",
            "passing",
            "Build",
            "Commit",
            "Stars",
            "GitHub",
            // the cards' numbers stand in their own section (18.11.2026)
            "8,348",
            "cards",
            "in a game",
        ] {
            assert!(!strip.contains(never), "{silent:04b}: {never}");
        }
    }
}

/// The count of page views: shown in the strip and told in the privacy
/// notice only where a deployment counts (here the fixture stands in for
/// one), and nowhere else.
#[tokio::test]
async fn page_views_are_shown_and_told_only_where_they_are_counted() {
    let counted = app(true);
    let (_, _, home) = get(&counted, "/de/", &[]).await;
    assert_eq!(
        count(
            &home,
            "<span class=\"strip-label\">Aufrufe</span></dt><dd translate=\"no\" class=\"num\"><span class=\"strip-fig\">"
        ),
        2
    );
    assert!(home.contains("<span>48.213</span><span class=\"visually-hidden\"> Aufrufe</span>"));
    assert!(home.contains("Seitenaufrufe seit 1. November 2026"));
    let (_, _, english) = get(&counted, "/en/", &[]).await;
    assert_eq!(
        count(
            &english,
            "<span class=\"strip-label\">Views</span></dt><dd translate=\"no\" class=\"num\"><span class=\"strip-fig\">"
        ),
        2
    );
    let (_, _, privacy) = get(&counted, "/de/privacy", &[]).await;
    assert_eq!(count(&privacy, "id=\"views\""), 1);
    assert_eq!(count(&privacy, "href=\"#views\""), 1);
    assert!(privacy.contains("keine IP-Adresse, kein Cookie, keine Kennung"));

    let silent = app(false);
    for path in ["/de/", "/en/", "/de/privacy", "/en/privacy"] {
        let (_, _, html) = get(&silent, path, &[]).await;
        for never in ["Aufruf", ">Views<", "id=\"views\"", "#views"] {
            assert!(!html.contains(never), "{path}: {never}");
        }
    }
}

/// Counting itself: a browser opening a page that exists adds one; a
/// script's fetch, a page fetched ahead, a missing page and a file do not.
/// The page shows the number as it stood when the data was last installed,
/// never per request: its bytes and its entity tag stay the same between
/// two visits.
#[tokio::test]
async fn a_visit_counts_once_and_never_changes_the_page_it_gets() {
    let folder = site();
    let file = folder.join("views.json");
    std::fs::write(&file, "{\"views\":41,\"since\":\"2026-11-01\"}").expect("the count");
    let mut config = Config::development(site(), None);
    config.origin = "https://baylee.app".into();
    config.views = Some(file.clone());
    let state = central_web_server::app(config).expect("app");
    let app = router(Arc::clone(&state));
    let views = state.views.clone().expect("counting");
    assert_eq!(views.now().count, 41);

    let visit = [
        ("sec-fetch-mode", "navigate"),
        ("sec-fetch-dest", "document"),
    ];
    let (status, first_headers, first) = get(&app, "/en/", &visit).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(views.now().count, 42);
    assert_eq!(
        count(
            &first,
            "<span>41</span><span class=\"visually-hidden\"> Views</span>"
        ),
        1
    );
    // the second visit counts, and gets the very same page
    let (_, again_headers, again) = get(&app, "/en/", &visit).await;
    assert_eq!(views.now().count, 43);
    assert!(first == again, "a visit changed the page");
    assert_eq!(first_headers.get("etag"), again_headers.get("etag"));
    // a revalidation that finds the page unchanged is a visit too
    let tag = first_headers
        .get("etag")
        .and_then(|tag| tag.to_str().ok())
        .expect("an entity tag")
        .to_owned();
    let mut revisit = visit.to_vec();
    revisit.push(("if-none-match", &tag));
    let (status, _, _) = get(&app, "/en/", &revisit).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert_eq!(views.now().count, 44);

    // not a person opening a page
    get(&app, "/en/", &[]).await;
    get(
        &app,
        "/en/faq",
        &[("sec-fetch-mode", "cors"), ("sec-fetch-dest", "empty")],
    )
    .await;
    let mut ahead = visit.to_vec();
    ahead.push(("sec-purpose", "prefetch"));
    get(&app, "/en/faq", &ahead).await;
    let (status, _, _) = get(&app, "/en/nope", &visit).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    get(&app, "/robots.txt", &visit).await;
    get(&app, "/sitemap.xml", &visit).await;
    assert_eq!(views.now().count, 44);

    // installed, the pages show it; saved, the file holds it and no more
    install(&state.data, |snapshot| snapshot.views = Some(views.now()));
    let (_, _, later) = get(&app, "/en/", &[]).await;
    assert_eq!(
        count(
            &later,
            "<span>44</span><span class=\"visually-hidden\"> Views</span>"
        ),
        1
    );
    views.save();
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file").trim(),
        "{\"views\":44,\"since\":\"2026-11-01\"}"
    );
}

/// A views file that is not the count's stops the server at start.
#[test]
fn a_views_file_that_cannot_be_used_stops_the_start() {
    let folder = site();
    let file = folder.join("views.json");
    std::fs::write(&file, "not the count").expect("written");
    let mut config = Config::development(site(), None);
    config.views = Some(file);
    let Err(broken) = central_web_server::app(config) else {
        panic!("a malformed views file was accepted");
    };
    assert_eq!(broken.0, "the views file is malformed");
}

/// The Impressum as the server writes it holds none of the operator's
/// details and no way to them but the puzzle, and the bait for robots that
/// the rewrite once lost: one link no person sees, hears or reaches, on this
/// page only, which nothing on the site may follow or load ahead.
#[tokio::test]
async fn the_impressum_holds_no_detail_and_keeps_its_bait() {
    const BAIT: &str = "href=\"/site/impressum/kontakt\"";
    let app = app(false);
    for lang in Lang::ALL {
        let path = format!("/{}/impressum", lang.code());
        let (status, headers, html) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers["x-robots-tag"], "noindex, noarchive, nosnippet");
        assert_eq!(count(&html, BAIT), 1, "{path}: the bait, once");
        let link = tags(&html, "a")
            .into_iter()
            .find(|tag| tag.contains(BAIT))
            .expect("the bait is a link");
        for attribute in [
            "class=\"bait\"",
            "tabindex=\"-1\"",
            "aria-hidden=\"true\"",
            "rel=\"nofollow\"",
            " hidden",
        ] {
            assert!(link.contains(attribute), "{path}: {attribute} in {link}");
        }
        for never in [
            "mailto:",
            "tel:",
            "rel=\"prefetch\"",
            "rel=\"prerender\"",
            "speculationrules",
        ] {
            assert!(!html.contains(never), "{path}: {never}");
        }
        for other in ["", "contact", "privacy", "faq"] {
            let path = format!("/{}/{other}", lang.code());
            let (_, _, html) = get(&app, &path, &[]).await;
            assert!(!html.contains("/site/impressum/kontakt"), "{path}");
        }
    }
    let (_, _, robots) = get(&app, "/robots.txt", &[]).await;
    assert!(robots.contains("Disallow: /site/\n"));
}

/// The security headers every answer carries, a 304 among them.
fn secured(headers: &axum::http::HeaderMap) {
    for name in [
        "content-security-policy",
        "permissions-policy",
        "cross-origin-opener-policy",
        "cross-origin-resource-policy",
        "referrer-policy",
        "x-content-type-options",
        "x-frame-options",
        "strict-transport-security",
    ] {
        assert!(headers.contains_key(name), "{name}");
    }
}

#[tokio::test]
async fn a_page_is_revalidated_by_its_entity_tag() {
    let app = app(true);
    let (status, headers, html) = get(&app, "/en/faq", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cache-control"], "no-cache");
    let etag = headers["etag"].to_str().expect("an entity tag").to_owned();
    assert!(
        etag.starts_with('"') && etag.ends_with('"') && etag.len() == 34,
        "{etag}"
    );
    let weak = format!("W/{etag}");
    let listed = format!("\"0000\", {etag}");
    for asked in [etag.as_str(), weak.as_str(), listed.as_str(), "*"] {
        let (status, headers, body) = get(&app, "/en/faq", &[("if-none-match", asked)]).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED, "{asked}");
        assert_eq!(body, "");
        assert_eq!(headers["etag"], etag.as_str());
        assert_eq!(headers["cache-control"], "no-cache");
        assert_eq!(headers.contains_key("x-robots-tag"), !Page::Faq.indexed());
        assert!(!headers.contains_key("content-type"));
        secured(&headers);
    }
    // Another tag, or another language's page, is the page itself.
    let (status, _, again) = get(&app, "/en/faq", &[("if-none-match", "\"0000\"")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again, html);
    let (status, headers, _) = get(&app, "/de/faq", &[("if-none-match", etag.as_str())]).await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(headers["etag"], etag.as_str());
    // A page for another machine has its own tag: a cache's copy for one
    // visitor is never confirmed for another.
    let windows = (
        "user-agent",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0",
    );
    let linux = ("user-agent", "Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0");
    let (_, headers, _) = get(&app, "/en/download", &[windows]).await;
    let tag = headers["etag"].to_str().expect("tag").to_owned();
    let (status, _, _) = get(
        &app,
        "/en/download",
        &[linux, ("if-none-match", tag.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, headers, _) = get(
        &app,
        "/en/download",
        &[windows, ("if-none-match", tag.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(
        headers["vary"]
            .to_str()
            .unwrap_or("")
            .contains("User-Agent")
    );
    // Only a 200 is ever confirmed: not the error pages, not a redirect.
    for path in ["/en/no-such-page", "/download"] {
        let (status, _, _) = get(&app, path, &[("if-none-match", "*")]).await;
        assert!(
            status == StatusCode::NOT_FOUND || status == StatusCode::FOUND,
            "{path}"
        );
    }
}

#[tokio::test]
async fn the_documents_the_server_writes_are_revalidated_too() {
    let app = app(true);
    for path in [
        "/sw.js",
        "/favicon.ico",
        "/robots.txt",
        "/sitemap.xml",
        "/.well-known/tdmrep.json",
        "/de/manifest.webmanifest",
    ] {
        let (status, headers, _) = get(&app, path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers["cache-control"], "no-cache", "{path}");
        let etag = headers["etag"].to_str().expect("tag").to_owned();
        let (status, headers, body) = get(&app, path, &[("if-none-match", etag.as_str())]).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED, "{path}");
        assert_eq!(body, "");
        assert_eq!(headers["etag"], etag.as_str());
        secured(&headers);
        if path == "/sw.js" {
            assert_eq!(headers["service-worker-allowed"], "/");
        }
    }
}

/// The old React build's administration is gone (12.11.2026): its
/// bookmarks lead to the account area's pages in the visitor's language,
/// by a redirect that is not kept, the feedback's list with its query.
#[tokio::test]
async fn the_old_administrations_addresses_lead_to_its_new_pages() {
    let app = app(true);
    let id = "0123456789abcdef0123456789abcdef";
    for (old, new) in [
        ("/admin", "/de/account/admin/overview".to_owned()),
        ("/admin/", "/de/account/admin/overview".to_owned()),
        ("/admin/users", "/de/account/admin/users".to_owned()),
        (
            &format!("/admin/users/{id}") as &str,
            format!("/de/account/admin/users/{id}"),
        ),
        ("/admin/gateways", "/de/account/admin/gateways".to_owned()),
        ("/admin/audit/", "/de/account/admin/audit".to_owned()),
        ("/admin/legacy", "/de/account/admin/legacy".to_owned()),
        (
            "/admin/feedback?status=new&kind=crash",
            "/de/account/admin/feedback?status=new&kind=crash".to_owned(),
        ),
        ("/admin/reports", "/de/account/admin/feedback".to_owned()),
        (
            &format!("/admin/feedback/{id}") as &str,
            format!("/de/account/admin/feedback/{id}"),
        ),
    ] {
        let (status, headers, _) = get(&app, old, &[("accept-language", "de-DE,de;q=0.9")]).await;
        assert_eq!(status, StatusCode::FOUND, "{old}");
        assert_eq!(headers["location"], new.as_str(), "{old}");
        assert_eq!(headers["cache-control"], "no-cache", "{old}");
        assert_eq!(headers["vary"], "Accept-Language", "{old}");
    }
    // nothing else under it leads into the account area, and nothing that
    // only begins alike (the site's rule for an address without a language
    // may still send it to `/{lang}/…`, where it is no page)
    for path in [
        "/administration",
        "/admin/users/XYZ",
        "/admin/users/0123",
        "/admin/feedback/0123456789ABCDEF0123456789ABCDEF",
        "/admin/settings",
        "/admin/users/0123456789abcdef0123456789abcdef/more",
    ] {
        let (_, headers, _) = get(&app, path, &[]).await;
        let location = headers
            .get("location")
            .and_then(|l| l.to_str().ok())
            .unwrap_or("");
        assert!(!location.contains("/account/admin"), "{path} -> {location}");
    }
}

/// Mail providers fetch the BIMI mark at its fixed address: a 200, as an
/// SVG, its bytes exactly, no redirect to a language, revalidated, without
/// a session and in either mode.
#[tokio::test]
async fn the_bimi_mark_answers_at_its_fixed_address_as_it_is() {
    for fallback in [true, false] {
        let app = app(fallback);
        let (status, headers, body) = get(&app, "/bimi/baylee.svg", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["content-type"], "image/svg+xml");
        assert_eq!(headers["cache-control"], "no-cache");
        assert!(headers.get("location").is_none());
        assert!(headers.get("set-cookie").is_none());
        assert_eq!(body.as_bytes(), bimi().as_slice());
        secured(&headers);
        // only that address: no language before it, nothing beside it
        for path in [
            "/en/bimi/baylee.svg",
            "/bimi/",
            "/bimi/baylee.svg/",
            "/bimi/other.svg",
        ] {
            let (status, _, body) = get(&app, path, &[]).await;
            assert_ne!(status, StatusCode::OK, "{path}");
            assert_ne!(body.as_bytes(), bimi().as_slice(), "{path}");
        }
    }
}

/// A site folder whose service worker the build also compressed.
fn compressed_site() -> PathBuf {
    let dir = site();
    std::fs::write(dir.join("sw.js"), b"plain").expect("plain");
    std::fs::write(dir.join("sw.js.br"), b"brotli").expect("brotli");
    std::fs::write(dir.join("sw.js.gz"), b"gzip").expect("gzip");
    dir
}

#[tokio::test]
async fn an_encoding_is_sent_only_where_the_browser_takes_it() {
    let config = Config::development(compressed_site(), None);
    let app = router(central_web_server::app(config).expect("app"));
    let mut tags = Vec::new();
    for (accepts, sent) in [
        ("br, gzip", "brotli"),
        ("gzip, br", "brotli"),
        ("br;q=0, gzip", "gzip"),
        ("br;q=0", "plain"),
        ("br;q=0.0, gzip;q=0.000", "plain"),
        ("gzip;q=0.9, br;q=0.4", "gzip"),
        ("*", "brotli"),
        ("*;q=0", "plain"),
        ("gzip, *;q=0", "gzip"),
        ("BR", "brotli"),
        ("brotli", "plain"),
        ("x-gzip", "gzip"),
        ("gzip;q=2", "plain"),
        ("identity", "plain"),
        ("", "plain"),
    ] {
        let (status, headers, body) = get(&app, "/sw.js", &[("accept-encoding", accepts)]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, sent, "{accepts}");
        let encoding = headers
            .get("content-encoding")
            .map(|v| v.to_str().unwrap_or(""));
        let expected = match sent {
            "brotli" => Some("br"),
            "gzip" => Some("gzip"),
            _ => None,
        };
        assert_eq!(encoding, expected, "{accepts}");
        assert_eq!(headers["vary"], "Accept-Encoding");
        tags.push((sent, headers["etag"].to_str().expect("tag").to_owned()));
    }
    // Each form has its own tag; a tag confirms only the form it names.
    let tag = |form: &str| {
        tags.iter()
            .find(|(sent, _)| *sent == form)
            .map(|(_, tag)| tag.clone())
            .expect("form")
    };
    assert_ne!(tag("brotli"), tag("gzip"));
    assert_ne!(tag("brotli"), tag("plain"));
    let brotli = tag("brotli");
    let (status, _, body) = get(
        &app,
        "/sw.js",
        &[
            ("accept-encoding", "gzip"),
            ("if-none-match", brotli.as_str()),
        ],
    )
    .await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "gzip"));
    let (status, headers, _) = get(
        &app,
        "/sw.js",
        &[
            ("accept-encoding", "br"),
            ("if-none-match", brotli.as_str()),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(!headers.contains_key("content-encoding"));
    assert_eq!(headers["vary"], "Accept-Encoding");
}

#[tokio::test]
async fn only_the_pages_with_a_download_are_kept_per_machine() {
    let mut config = Config::development(site(), Some(data()));
    config.origin = "https://baylee.app".into();
    let state = central_web_server::app(config).expect("app");
    let app = router(Arc::clone(&state));
    let windows = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
    let phone = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Mobile";
    // a page that is the same for every machine: one copy, whoever asks
    let (_, headers, first) = get(&app, "/fr/faq", &[("user-agent", windows)]).await;
    let (_, _, second) = get(&app, "/fr/faq", &[("user-agent", phone)]).await;
    assert_eq!(first, second);
    let varies = |headers: &axum::http::HeaderMap| {
        headers
            .get_all("vary")
            .iter()
            .any(|value| value.to_str().unwrap_or("").contains("User-Agent"))
    };
    assert!(!varies(&headers));
    assert_eq!(state.pages.kept(), 1);
    // the download is written for the machine, and says so to caches
    let (_, headers, first) = get(&app, "/fr/download", &[("user-agent", windows)]).await;
    let (_, _, second) = get(&app, "/fr/download", &[("user-agent", phone)]).await;
    assert_ne!(first, second);
    assert!(varies(&headers));
    assert_eq!(state.pages.kept(), 3);
}

#[tokio::test]
async fn a_translated_language_says_what_exists_in_german_and_english_only() {
    let app = app(true);
    // Central's terms: the English text, marked as English, under a note
    let (status, _, terms) = get(&app, "/ja/terms", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(terms.contains("<html lang=\"ja\""));
    assert!(
        terms.contains("<div lang=\"en\">"),
        "the terms are marked as English"
    );
    assert!(
        terms.contains("href=\"/de/terms\""),
        "the German text is one link away"
    );
    let (_, _, german) = get(&app, "/de/terms", &[]).await;
    assert!(german.contains("<div lang=\"de\">") && !german.contains("role=\"note\">Central"));
    // the privacy notice, the legal notice and the Fan Content page are a
    // machine's translation there and say which texts apply
    for page in ["privacy", "impressum", "fan-content"] {
        let (_, _, html) = get(&app, &format!("/zh-hant/{page}"), &[]).await;
        assert!(
            html.contains(&format!("href=\"/de/{page}\""))
                && html.contains(&format!("href=\"/en/{page}\"")),
            "{page}: the German and the English text are named"
        );
        let (_, _, english) = get(&app, &format!("/en/{page}"), &[]).await;
        assert!(!english.contains("class=\"machine-note\""), "{page}");
    }
}

#[tokio::test]
async fn new_data_drops_the_pages_rendered_from_the_old() {
    let mut config = Config::development(site(), Some(data()));
    config.origin = "https://baylee.app".into();
    let state = central_web_server::app(config).expect("app");
    let app = router(Arc::clone(&state));
    let (_, headers, before) = get(&app, "/en/gateways", &[]).await;
    assert!(before.contains("Kitchen"));
    let tag = headers["etag"].to_str().expect("tag").to_owned();
    assert_eq!(state.pages.kept(), 1);
    // The same page again is the kept one.
    let (_, headers, again) = get(&app, "/en/gateways", &[]).await;
    assert_eq!(again, before);
    assert_eq!(headers["etag"], tag.as_str());
    assert_eq!(state.pages.kept(), 1);
    let (_, _, _) = get(&app, "/de/gateways", &[]).await;
    assert_eq!(state.pages.kept(), 2);
    // The same data installed again keeps them.
    install(&state.data, |_| {});
    let (_, _, _) = get(&app, "/en/gateways", &[]).await;
    assert_eq!(state.pages.kept(), 2);
    // New data: the page shows it at once, under another tag, and a cache's
    // copy of the old page is no longer confirmed.
    install(&state.data, |snapshot| {
        if let Some(gateways) = &mut snapshot.gateways {
            gateways.retain(|gateway| gateway.official);
        }
    });
    let (status, headers, after) =
        get(&app, "/en/gateways", &[("if-none-match", tag.as_str())]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!after.contains("Kitchen"));
    assert!(after.contains("Sanctuary"));
    assert_ne!(headers["etag"], tag.as_str());
    assert_eq!(state.pages.kept(), 1, "the old pages are gone");
}

#[test]
fn a_page_is_a_pure_function_of_what_it_is_rendered_from() {
    // The kept pages rest on this: the same page, language, machine, data
    // and settings render the same bytes, again and on another thread.
    let data = fallback(Some(&data()));
    let assets = Assets::default();
    let machines = [
        machine("", None, None, None),
        machine(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0",
            Some("\"Windows\""),
            Some("\"arm\""),
            Some("\"64\""),
        ),
        machine(
            "Mozilla/5.0 (Linux; Android 15; Pixel 7) Mobile",
            None,
            None,
            None,
        ),
    ];
    let pages: Vec<Page> = Page::LISTED
        .into_iter()
        .chain([
            Page::SignIn,
            Page::Register,
            Page::Reset,
            Page::Offline,
            Page::NotFound,
            Page::Gone,
        ])
        .chain(Section::ROUTED.map(Page::Account))
        .collect();
    for page in pages {
        for lang in Lang::ALL {
            for machine in machines {
                let render_once = || {
                    render(
                        page,
                        &Context {
                            lang,
                            origin: "https://baylee.app",
                            assets: &assets,
                            data: &data,
                            machine,
                            verification: Some("synthetic-value"),
                            browser: false,
                        },
                    )
                };
                let first = render_once();
                let again = render_once();
                let elsewhere =
                    std::thread::scope(|scope| scope.spawn(render_once).join().expect("thread"));
                assert!(first == again, "{page:?} {lang:?} {machine:?}: again");
                assert!(
                    first == elsewhere,
                    "{page:?} {lang:?} {machine:?}: elsewhere"
                );
            }
        }
    }
}

/// The donation page: the goal with what the platforms said, the three
/// places as links that tell the other site nothing about where the reader
/// came from, each with its code as a file of this site, and the sentences
/// every place a donation is asked for must carry (Baylee `baylee:docs/legal.md`,
/// "Donations"): nothing is bought, nobody is named, not tax-deductible,
/// and Wizards is not put beside the request.
#[tokio::test]
async fn the_donation_page_names_three_places_and_sells_nothing() {
    let with = app(true);
    for lang in Lang::ALL {
        let (status, _, html) = get(&with, &format!("/{}/donate", lang.code()), &[]).await;
        assert_eq!(status, StatusCode::OK, "{lang:?}");
        let (_, own) = html
            .split_once("id=\"donate-title\"")
            .unwrap_or_else(|| panic!("{lang:?}: the page's head"));
        let own = own.split_once("</main>").map_or(own, |(own, _)| own);
        for (name, address) in central_web::data::GIVING {
            assert_eq!(
                count(
                    own,
                    &format!("href=\"{address}\" target=\"_blank\" rel=\"noopener noreferrer\"")
                ),
                2,
                "{lang:?}: {name} is linked from its code and its button"
            );
            assert!(
                own.contains(address.trim_start_matches("https://")),
                "{lang:?}: {name}'s address is in sight"
            );
        }
        assert_eq!(count(own, "class=\"way card glass\""), 3, "{lang:?}");
        for code in [
            "img/qr-github.svg",
            "img/qr-liberapay.svg",
            "img/qr-ko-fi.svg",
        ] {
            assert_eq!(count(own, code), 1, "{lang:?}: {code}");
        }
        assert!(!own.contains("Wizards"), "{lang:?}");
        assert!(!own.contains("Magic"), "{lang:?}");
        // the bar and the footer lead here from every page
        let (_, _, home) = get(&with, &format!("/{}/", lang.code()), &[]).await;
        assert!(
            count(&home, &format!("href=\"/{}/donate\"", lang.code())) >= 2,
            "{lang:?}"
        );
    }
    let (_, _, en) = get(&with, "/en/donate", &[]).await;
    for said in [
        "not tax-deductible",
        "no name on a list",
        "about €800 a month",
        // the three platforms' months added up: 46 + 100.10 + 15
        "€161 of €800 a month",
        "20 % covered",
        "Supporters: 6.",
        // what was given once is a figure of its own
        "One-time donations",
        "<strong class=\"num\">€235</strong>",
        "since 18 November 2026",
        "Donations: 12",
    ] {
        assert!(en.contains(said), "{said}");
    }
    assert_eq!(count(&en, "class=\"give-meter\""), 1);
    // the bar has a part for each platform, and the amounts stand under it
    for (key, name, amount) in [
        ("github", "GitHub Sponsors", "€46"),
        ("liberapay", "Liberapay", "€100"),
        ("kofi", "Ko-fi", "€15"),
    ] {
        assert_eq!(
            count(&en, &format!("class=\"give-part give-part-{key}\"")),
            1,
            "{key}"
        );
        assert!(
            en.contains(&format!(
                "<span>{name}</span><strong class=\"num\">{amount}</strong>"
            )),
            "{key}"
        );
    }
    assert!(!en.contains("Not counted yet"));
    let (_, _, de) = get(&with, "/de/donate", &[]).await;
    for said in [
        "steuerlich nicht absetzbar",
        "161\u{a0}€ von 800\u{a0}€ im Monat",
        "Einmalige Spenden",
    ] {
        assert!(de.contains(said), "{said}");
    }
    // a figure nobody reported is not drawn as a zero
    let (_, _, bare) = get(&app(false), "/en/donate", &[]).await;
    assert_eq!(count(&bare, "class=\"give-meter\""), 0);
    assert!(bare.contains("not told us a figure yet"));
    assert!(!bare.contains("One-time donations"));
    assert!(bare.contains("about €800 a month"));
    // the privacy notice has its part
    let (_, _, privacy) = get(&with, "/en/privacy", &[]).await;
    assert!(privacy.contains("<h2 id=\"donate\">"));
    assert!(privacy.contains("href=\"#donate\""));
}

/// `/funding.json`: the goal and what is covered, for the game client; and
/// the short address a program or a printed line can name.
#[tokio::test]
async fn the_goal_s_figures_are_a_small_document() {
    let (status, headers, body) = get(&app(true), "/funding.json", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "application/json");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    let json: serde_json::Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(
        json,
        serde_json::json!({
            "version": 1,
            "currency": "EUR",
            "goal": 80_000,
            "covered": 16_110,
            "percent": 20,
            "supporters": 6,
            "counted": ["github", "liberapay", "kofi"],
            "platforms": [
                { "name": "github", "month": 4600, "supporters": 2 },
                { "name": "liberapay", "month": 10_010, "supporters": 3 },
                { "name": "kofi", "month": 1500, "supporters": 1 },
            ],
            "once": { "total": 23_500, "count": 12, "since": "2026-11-18" },
            "page": "https://baylee.app/donate",
            "ways": [
                { "name": "GitHub Sponsors", "address": "https://github.com/sponsors/AceVik" },
                { "name": "Liberapay", "address": "https://liberapay.com/AceVik" },
                { "name": "Ko-fi", "address": "https://ko-fi.com/acevik" },
            ],
        })
    );
    let (_, _, bare) = get(&app(false), "/funding.json", &[]).await;
    let bare: serde_json::Value = serde_json::from_str(&bare).expect("JSON");
    assert_eq!(bare.get("covered"), None);
    assert_eq!(bare.get("percent"), None);
    assert_eq!(bare["counted"], serde_json::json!([]));
    assert_eq!(bare["platforms"], serde_json::json!([]));
    assert_eq!(bare.get("once"), None);
    assert_eq!(bare["goal"], 80_000);
    let (status, headers, _) = get(&app(true), "/donate", &[("accept-language", "de")]).await;
    assert!(status.is_redirection());
    assert_eq!(headers["location"], "/de/donate");
}

/// The goal's card with less than everything known: one platform alone
/// is one part of the bar and the others are named as not counted; before
/// anybody gives, the card invites and does not count nobody; a goal more
/// than met is drawn full, not beyond; and nothing given once is no block.
#[test]
fn the_goal_s_card_draws_only_what_is_known() {
    use central_web::data::{Funding, Monthly};
    let mut data = fallback(Some(&data()));
    let assets = Assets::default();
    let mut page = |month, supporters| {
        data.funding = Some(Funding {
            liberapay: Some(Monthly { month, supporters }),
            ..Funding::default()
        });
        render(
            Page::Donate,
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
    };
    let none = page(0, 0);
    assert!(none.contains("€0 of €800 a month"));
    assert!(none.contains("Yours would be the first."));
    assert!(none.contains("Not counted yet: GitHub Sponsors, Ko-fi."));
    assert!(!none.contains("Supporters:"));
    assert!(!none.contains("One-time donations"));
    assert_eq!(count(&none, "class=\"give-meter\""), 1);
    assert_eq!(
        count(&none, "class=\"give-part give-part-"),
        0,
        "nothing given is no part of the bar"
    );
    let some = page(10_010, 3);
    assert!(some.contains("€100 of €800 a month"));
    assert!(some.contains("12 % covered"));
    assert!(some.contains("Supporters: 3."));
    assert!(some.contains("width=\"1251\""), "an eighth of the bar");
    assert_eq!(count(&some, "class=\"give-part give-part-liberapay\""), 1);
    assert_eq!(count(&some, "give-part-github"), 0);
    // a goal more than met fills the bar and no more
    let over = page(216_666, 40);
    assert!(over.contains("100 % covered"));
    assert!(over.contains("Supporters: 40."));
    assert!(over.contains("width=\"10000\""));
    assert!(!over.contains("Yours would be the first."));
}

/// What Baylee Central says with nothing configured but Liberapay, and what
/// it says before any platform answered: the page with Liberapay's part and
/// the other two not counted yet, and the goal without a bar. The figures
/// come from Central's answer (`PublicFunding`), never from a platform the
/// site asks itself.
#[test]
fn central_s_figures_are_drawn_as_they_come() {
    use central_web::data::{Funding, Monthly};
    let mut data = fallback(Some(&data()));
    let assets = Assets::default();
    let mut page = |funding: Option<Funding>| {
        data.funding = funding;
        render(
            Page::Donate,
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
    };
    // a Central with Liberapay alone: one part, the others not counted yet,
    // no sum of what was given once
    let liberapay = page(Some(Funding {
        liberapay: Some(Monthly {
            month: 10_010,
            supporters: 3,
        }),
        ..Funding::default()
    }));
    assert_eq!(
        count(&liberapay, "class=\"give-part give-part-liberapay\""),
        1
    );
    assert!(liberapay.contains("Not counted yet: GitHub Sponsors, Ko-fi."));
    assert!(!liberapay.contains("One-time donations"));
    // a Central that knows the figures and has none yet, and a Central from
    // before them: the goal without a bar, alike
    for nothing in [Some(Funding::default()), None] {
        let html = page(nothing);
        assert!(html.contains("€800"));
        assert_eq!(count(&html, "class=\"give-meter\""), 0);
        assert_eq!(count(&html, "give-part-"), 0);
    }
}

/// The start page asks once, after the open-source section, and leads to
/// the donation page; it names the amount and nothing a donation would buy.
#[tokio::test]
async fn the_start_page_asks_once_and_leads_to_the_donation_page() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, home) = get(&app, &format!("/{}/", lang.code()), &[]).await;
        assert_eq!(count(&home, "id=\"support\""), 1, "{lang:?}");
        let at = |id: &str| home.find(&format!("id=\"{id}\"")).expect("a section");
        assert!(at("trust") < at("support"), "{lang:?}");
        let (_, band) = home.split_at(at("support"));
        let band = band.split_once("</section>").expect("its end").0;
        assert_eq!(
            count(band, &format!("href=\"/{}/donate\"", lang.code())),
            1,
            "{lang:?}"
        );
        assert!(!band.contains("Wizards"), "{lang:?}");
    }
    let (_, _, english) = get(&app, "/en/", &[]).await;
    assert!(english.contains("cost about €800 a month"));
    let (_, _, german) = get(&app, "/de/", &[]).await;
    assert!(german.contains("kosten etwa 800\u{a0}€ im Monat"));
}

/// The account's overview shows Baylee in numbers: the public figures the
/// site holds, the same for every reader, and only those a source
/// reported. Without any, the part is not there.
#[tokio::test]
async fn the_account_s_overview_shows_the_public_figures() {
    let (_, _, html) = get(&app(true), "/en/account", &[]).await;
    assert_eq!(count(&html, "id=\"numbers-title\""), 0);
    assert_eq!(count(&html, "class=\"strip\""), 1);
    assert!(html.contains(">Gateways</span>"));
    assert!(html.contains(">Players</span>"));
    assert!(html.contains("> People playing</span>"));
    assert!(html.contains("> People online</span>"));
    assert!(html.contains(">Games</span>"));
    assert!(html.contains("> AIs online</span>"));
    assert!(html.contains("> Open tables</span>"));
    assert!(html.contains("34"));
    assert!(html.contains("44"));
    assert!(html.contains("1,234"));
    assert!(html.contains("12"));
    assert!(html.contains('4'));
    assert!(html.contains("48,213"));
    let (_, _, bare) = get(&app(false), "/en/account", &[]).await;
    assert_eq!(count(&bare, "id=\"numbers-title\""), 0);
    assert_eq!(count(&bare, "class=\"strip\""), 1);
    assert_eq!(count(&bare, "class=\"strip-cell\""), 1);
}

/// A page's title says the site's name after its own, unless its own
/// already does; the preview a link gets elsewhere keeps the bare title,
/// since it names the site in a field of its own. And the footer's three
/// columns are lists with a name under one landmark, not three landmarks
/// more on every page.
#[tokio::test]
async fn a_title_names_the_site_and_the_footer_is_one_landmark() {
    let app = app(true);
    for (path, title, bare) in [
        ("/en/contact", "Contact – Baylee", "Contact"),
        (
            "/de/terms",
            "Nutzungsbedingungen – Baylee",
            "Nutzungsbedingungen",
        ),
        (
            "/en/download",
            "Download Baylee free for Windows, macOS and Linux",
            "Download Baylee free for Windows, macOS and Linux",
        ),
        // the account area names the site itself, and so its title stays
        ("/en/account", "Overview – Baylee", "Overview – Baylee"),
    ] {
        let (_, _, html) = get(&app, path, &[]).await;
        assert!(html.contains(&format!("<title>{title}</title>")), "{path}");
        assert!(
            html.contains(&format!("property=\"og:title\" content=\"{bare}\"")),
            "{path}"
        );
        let (_, foot) = html.split_once("<footer").expect("the footer");
        let foot = foot.split_once("</footer>").expect("its end").0;
        assert_eq!(count(foot, "<section"), 0, "{path}");
        assert_eq!(count(foot, "<nav"), 1, "{path}");
        for id in ["foot-guides", "foot-play", "foot-project", "foot-legal"] {
            assert_eq!(
                count(
                    foot,
                    &format!("<ul aria-labelledby=\"{id}\" class=\"foot-list\">")
                ),
                1,
                "{path}: {id}"
            );
        }
    }
    for lang in Lang::ALL {
        for page in ["", "faq", "privacy", "donate", "account"] {
            let (_, _, html) = get(&app, &format!("/{}/{page}", lang.code()), &[]).await;
            let (_, rest) = html.split_once("<title>").expect("a title");
            let title = rest.split_once("</title>").expect("its end").0;
            assert_eq!(count(title, "Baylee"), 1, "{lang:?} {page}: {title}");
        }
    }
}

/// What a search result is made of: the start page's title and
/// description say what Baylee is for in every language (the game's name
/// only as what the fan game is for), the structured data describes the
/// game as a video game without claiming a rating, and the icon a result
/// shows stands at a fixed address in a format Google reads.
#[tokio::test]
async fn a_search_result_says_what_baylee_is() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, html) = get(&app, &format!("/{}/", lang.code()), &[]).await;
        let (_, rest) = html.split_once("<title>").expect("a title");
        let title = rest.split_once("</title>").expect("its end").0;
        let (_, rest) = html
            .split_once("<meta name=\"description\" content=\"")
            .expect("a description");
        let description = rest.split_once('"').expect("its end").0;
        assert!(title.starts_with("Baylee"), "{lang:?}: {title}");
        assert!(
            description.contains("Magic: The Gathering") || description.contains("MTG"),
            "{lang:?}: {description}"
        );
        assert!(
            html.contains("\"@type\":[\"VideoGame\",\"SoftwareApplication\"]"),
            "{lang:?}"
        );
        assert!(html.contains("\"numberOfPlayers\""), "{lang:?}");
        assert!(!html.contains("aggregateRating"), "{lang:?}");
        assert!(!html.contains("\"review\""), "{lang:?}");
        assert!(
            html.contains(
                "<link rel=\"icon\" href=\"/icon-192.png\" type=\"image/png\" sizes=\"192x192\""
            ),
            "{lang:?}"
        );
    }
    let (status, headers, _) = get(&app, "/icon-192.png", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "image/png");
}

/// The guides answer what players search for: each in every language,
/// indexed, in the sitemap with its translations, leading to the download
/// and to the other guides, and linked from the start page and every
/// page's footer, so a crawler finds them from anywhere.
#[tokio::test]
async fn the_guides_are_pages_of_their_own_and_linked_from_everywhere() {
    let app = app(true);
    let guides = [
        ("commander", "Commander"),
        ("play-vs-ai", "PlayVsAi"),
        ("formats", "Formats"),
        ("rules", "Rules"),
        ("deck-builder", "DeckBuilder"),
        ("cards", "Cards"),
        ("linux", "Linux"),
        ("standard", "Standard"),
        ("highlander", "Highlander"),
        ("minigames", "Minigames"),
        ("technology", "Technology"),
        ("features", "Features"),
    ];
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    for lang in Lang::ALL {
        let code = lang.code();
        let (_, _, home) = get(&app, &format!("/{code}/"), &[]).await;
        let (_, _, faq) = get(&app, &format!("/{code}/faq"), &[]).await;
        for (slug, name) in guides {
            let path = format!("/{code}/{slug}");
            let (status, headers, html) = get(&app, &path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert!(headers.get("x-robots-tag").is_none(), "{path}");
            assert!(html.contains("content=\"index, follow"), "{path}");
            assert_eq!(count(&html, "<h1"), 1, "{path}");
            assert!(
                count(&html, &format!("href=\"/{code}/download\"")) >= 2,
                "{path}: the download, above and below"
            );
            for (other, _) in guides.iter().filter(|(other, _)| *other != slug) {
                assert!(
                    html.contains(&format!("href=\"/{code}/{other}\"")),
                    "{path}: {other}"
                );
            }
            assert!(html.contains("\"@type\":\"WebPage\""), "{path}");
            assert!(html.contains("\"@type\":\"BreadcrumbList\""), "{path}");
            assert!(
                sitemap.contains(&format!("<loc>https://baylee.app{path}</loc>")),
                "{path}: {name} in the sitemap"
            );
            for page in [&home, &faq] {
                let (_, foot) = page.split_once("<footer").expect("the footer");
                assert!(foot.contains(&format!("href=\"{path}\"")), "{path}");
            }
            let (_, about) = home.split_once("id=\"about\"").expect("the about band");
            assert!(about.contains(&format!("href=\"{path}\"")), "{path}");
            // the rules engine's guide and the cards' show the release's
            // card numbers, the cards' every set of it
            assert_eq!(
                html.contains("id=\"cards-title\""),
                matches!(slug, "rules" | "cards"),
                "{path}"
            );
            assert_eq!(
                html.contains("id=\"sets-table-title\""),
                slug == "cards",
                "{path}"
            );
        }
    }
}

/// The cards' guide lists every set the release named, newest first, with
/// how many of its cards play and the complete ones marked; without the
/// sets it shows no table, and a set's name is text, never markup.
#[tokio::test]
async fn the_cards_guide_lists_every_set_newest_first() {
    let bare = app(false);
    let app = app(true);
    let (_, _, html) = get(&app, "/en/cards", &[]).await;
    let (_, table) = html.split_once("<tbody>").expect("the sets");
    let table = table.split_once("</tbody>").expect("their end").0;
    let names: Vec<&str> = [
        "Synthetic Test Set",
        "Synthetic Winter Set",
        "Synthetic First Set",
    ]
    .into_iter()
    .filter(|name| table.contains(name))
    .collect();
    assert_eq!(names.len(), 3);
    let at = |name: &str| table.find(name).expect("listed");
    assert!(at("Synthetic Test Set") < at("Synthetic Winter Set"));
    assert!(at("Synthetic Winter Set") < at("Synthetic First Set"));
    assert_eq!(
        count(table, "class=\"set-done\""),
        1,
        "only the first set is complete"
    );
    assert!(
        table.contains("203 of 260"),
        "playable, the partial ones counted"
    );
    assert!(table.contains("<time datetime=\"1993-08-05\">5 August 1993</time>"));
    let (_, _, bare) = get(&bare, "/en/cards", &[]).await;
    assert!(!bare.contains("sets-table-title"));
}

/// The changelog is written in English, as the release notes are: one
/// address, in the sitemap once and without translations, every other
/// language's address leading there, and every page's footer linking it.
#[tokio::test]
async fn the_changelog_is_one_english_page() {
    let bare = app(false);
    let app = app(true);
    let (status, headers, html) = get(&app, "/en/changelog", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.get("x-robots-tag").is_none());
    assert!(html.contains("<link rel=\"canonical\" href=\"https://baylee.app/en/changelog\""));
    assert!(!html.contains("hreflang=\"x-default\""), "no translations");
    assert_eq!(count(&html, "<h1"), 1);
    assert!(html.contains("<h2 id=\"v0-2-0-beta-o1\">Baylee v0.2.0-beta.o1</h2>"));
    assert!(html.contains("href=\"https://github.com/AceVik/baylee/pull/101\""));
    assert!(html.contains("<li>Synthetic change without a link</li>"));
    check_page_links(&html, "en", Page::Changelog);
    for code in ["de", "ja", "pt-br"] {
        let (status, headers, _) = get(&app, &format!("/{code}/changelog"), &[]).await;
        assert_eq!(status, StatusCode::MOVED_PERMANENTLY, "{code}");
        assert_eq!(headers["location"], "/en/changelog", "{code}");
        let (_, _, page) = get(&app, &format!("/{code}/faq"), &[]).await;
        assert!(
            page.contains("href=\"/en/changelog\" hreflang=\"en\""),
            "{code}: the footer leads to the English page and says so"
        );
    }
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    assert_eq!(count(&sitemap, "/changelog</loc>"), 1);
    assert!(
        sitemap.contains(
            "<loc>https://baylee.app/en/changelog</loc>\n    <lastmod>2026-11-08</lastmod>"
        )
    );
    let (_, _, bare) = get(&bare, "/en/changelog", &[]).await;
    assert!(bare.contains("class=\"notice\""), "no notes read yet");
}

#[tokio::test]
async fn the_player_profile_page_renders_with_clean_url() {
    let app = app(true);
    for path in ["/de/player/Synthetic-0001", "/en/player/Synthetic-0001"] {
        let (status, _, html) = get(&app, path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(html.contains("class=\"nav-progress\""), "{path}");
        // the renderer of badges and frames comes with this page
        assert!(html.contains("src=\"/assets/badges."), "{path}");
        assert!(html.contains("PlayerProfile"), "{path}");
        assert!(!html.contains("(Quellcode einsehbar)"), "{path}");
    }
}

/// The leaderboards (`/{lang}/ranked`) are a listed, indexed page in the
/// bar and the footer: their head is the server's, the board an island
/// that says without script that it needs script, and the sitemap lists
/// the page in every language.
#[tokio::test]
async fn the_leaderboards_are_a_listed_island_page() {
    let app = app(true);
    for lang in [Lang::En, Lang::De] {
        let path = Page::Ranked.path(lang);
        let (status, _, html) = get(&app, &path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(html.contains("RankedLadder"), "{path}: the island");
        assert!(html.contains("<leptos-island"), "{path}: an island");
        let trophy = html
            .split("<a")
            .find(|tag| tag.contains("ranked-in-bar"))
            .and_then(|tag| tag.split('>').next())
            .unwrap_or_default();
        assert!(
            trophy.contains(&format!("href=\"{path}\""))
                && trophy.contains("aria-current=\"page\"")
                && trophy.contains(&format!(
                    "aria-label=\"{}\"",
                    central_web::words::nav_ranked(lang)
                )),
            "{path}: the bar's trophy, current: {trophy}"
        );
        assert!(
            html.contains(central_web::words::ranked_script(lang)),
            "{path}: the line without script"
        );
        assert!(
            html.contains("\"@type\":\"CollectionPage\""),
            "{path}: structured data"
        );
        assert!(
            !html.contains("<meta name=\"robots\" content=\"noindex"),
            "{path}: indexed"
        );
    }
    let (_, _, home) = get(&app, "/en/", &[]).await;
    assert!(
        home.contains("href=\"/en/ranked\""),
        "linked from every page's bar"
    );
    let (_, _, sitemap) = get(&app, "/sitemap.xml", &[]).await;
    for lang in Lang::ALL {
        assert!(
            sitemap.contains(&format!("https://baylee.app{}", Page::Ranked.path(lang))),
            "the sitemap in {}",
            lang.code()
        );
    }
}

/// Every page leads home by the words that say what Baylee is (the
/// footer's summary, besides the bar's mark and the breadcrumb), so a
/// search engine knows the start page as the site's answer for the name and
/// for "MTG rules engine"; the rules engine's guide says so in its first
/// words and its structured data points at the start page; the sitemap dates
/// the start page by its own words even before any data was read; and a
/// shared link's picture is described as the picture it is.
#[tokio::test]
async fn every_page_leads_home_and_the_start_page_is_the_answer() {
    let bare = app(false);
    let app = app(true);
    for lang in Lang::ALL {
        let code = lang.code();
        let home = format!("href=\"/{code}/\"");
        for page in Page::LISTED {
            let path = page.path(lang);
            let (status, _, html) = get(&app, &path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            let summary = html
                .split_once("<p class=\"foot-summary\">")
                .and_then(|(_, rest)| rest.split_once("</p>"))
                .expect("the footer's summary")
                .0;
            assert!(summary.contains(&home), "{path}: {summary}");
            assert!(
                tags(&html, "a")
                    .iter()
                    .any(|a| a.contains("class=\"brand\"") && a.contains(&home)),
                "{path}: the bar's mark"
            );
            let alt = central_web::words::og_alt(lang)
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            assert_eq!(
                count(&html, &format!("content=\"{alt}\"")),
                2,
                "{path}: the sharing picture's own description, for both cards"
            );
        }
        let (_, _, rules) = get(&app, &format!("/{code}/rules"), &[]).await;
        let (_, body) = rules
            .split_once("id=\"rules-what\"")
            .expect("the first part");
        let first = body.split_once("</p>").expect("its first paragraph").0;
        assert!(first.contains(&home), "{code}: {first}");
        assert!(
            rules.contains(&format!("\"url\":\"https://baylee.app/{code}/\"")),
            "{code}: the guide is about the start page's game"
        );
    }
    let (_, _, sitemap) = get(&bare, "/sitemap.xml", &[]).await;
    let (_, entry) = sitemap
        .split_once("<loc>https://baylee.app/en/</loc>")
        .expect("the start page in the sitemap");
    let entry = entry.split_once("</url>").expect("its end").0;
    assert!(entry.contains("<lastmod>2026-12-25</lastmod>"), "{entry}");
    // the start page is indexed and not refused to any crawler
    let (status, headers, html) = get(&app, "/en/", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.get("x-robots-tag").is_none());
    assert!(html.contains("<meta name=\"robots\" content=\"index, follow"));
    assert!(html.contains("<link rel=\"canonical\" href=\"https://baylee.app/en/\""));
    let (_, _, robots) = get(&app, "/robots.txt", &[]).await;
    assert!(
        !robots
            .lines()
            .any(|line| line == "Disallow: /" || line == "Disallow: /en/")
    );
}

/// The start page's `x-default` is the root that chooses the reader's
/// language (owner, 18.12.2026); every other page's stays its English one.
#[tokio::test]
async fn the_start_page_s_x_default_is_the_root_that_chooses_the_language() {
    let app = app(true);
    for lang in Lang::ALL {
        let (_, _, home) = get(&app, &format!("/{}/", lang.code()), &[]).await;
        assert!(
            home.contains(
                "<link rel=\"alternate\" hreflang=\"x-default\" href=\"https://baylee.app/\""
            ),
            "{lang:?}"
        );
        let (_, _, faq) = get(&app, &format!("/{}/faq", lang.code()), &[]).await;
        assert!(
            faq.contains(
                "<link rel=\"alternate\" hreflang=\"x-default\" href=\"https://baylee.app/en/faq\""
            ),
            "{lang:?}"
        );
    }
    let (status, headers, _) = get(&app, "/", &[]).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["vary"], "Accept-Language");
}
