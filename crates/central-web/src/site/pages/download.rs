//! The download page: the file for this machine first, then every
//! platform's files with their checksums and signatures, then what a first
//! start needs. Links go straight to GitHub's files: a download is a
//! navigation the visitor chooses, not a request the page makes.

use leptos::prelude::*;
use serde_json::{Value, json};

use super::Built;
use crate::data::{
    DownloadCounts, Downloads, Kind, LAST_INTEL_MAC, Os, Platform, Release, ReleaseDownloads,
    ReleaseFile,
};
use crate::format;
use crate::rich::{icon, plain, rich};
use crate::site::icons;
use crate::site::shell::{Meta, REPOSITORY};
use crate::site::{Context, Page};
use crate::solid;
use crate::words::{self, Lang, Piece};

/// Where the browser's Baylee lives: on the official gateway, below
/// `/play/`. Its bare address leads there too, but only once the gateway's
/// own proxy says so (Baylee's `scripts/server/start.caddy`).
pub(super) const PLAY: &str = "https://gateway.baylee.app/play/";
/// The address as people know it.
const PLAY_NAME: &str = "gateway.baylee.app";

/// A platform's name and its line beneath.
pub fn platform_name(lang: Lang, platform: Platform) -> (&'static str, &'static str) {
    match platform {
        Platform::WindowsX64 => (
            words::plat_windows_x64(lang),
            words::plat_windows_x64_sub(lang),
        ),
        Platform::WindowsArm64 => (
            words::plat_windows_arm64(lang),
            words::plat_windows_arm64_sub(lang),
        ),
        Platform::MacArm64 => (words::plat_mac_arm64(lang), words::plat_mac_arm64_sub(lang)),
        Platform::MacX64 => (words::plat_mac_x64(lang), words::plat_mac_x64_sub(lang)),
        Platform::LinuxX64 => (words::plat_linux_x64(lang), words::plat_linux_x64_sub(lang)),
        Platform::LinuxArm64 => (
            words::plat_linux_arm64(lang),
            words::plat_linux_arm64_sub(lang),
        ),
        Platform::AndroidArm64 => (
            words::plat_android_arm64(lang),
            words::plat_android_arm64_sub(lang),
        ),
    }
}

fn kind_name(lang: Lang, file: &ReleaseFile) -> &'static str {
    match file.kind {
        Kind::Installer if file.platform.os() == Os::Android => "APK",
        Kind::Installer => words::dl_installer(lang),
        Kind::Deb => words::dl_deb(lang),
        Kind::Archive => words::dl_archive(lang),
    }
}

fn releases_link(tag: &str) -> Option<String> {
    (tag == "releases").then(|| format!("{REPOSITORY}/releases"))
}

/// The last release that runs on an Intel Mac, where the words link it.
pub(super) fn intel_link(tag: &str) -> Option<String> {
    (tag == "last").then(|| format!("{REPOSITORY}/releases/tag/{LAST_INTEL_MAC}"))
}

/// What there is for Android now. Its package joins a release hours after
/// the others, so whatever the site says of Android it says with this in
/// hand, and with none of it nothing at all.
#[derive(Clone, Copy)]
pub(super) enum Android<'a> {
    /// The newest release's own package.
    Own(Offer<'a>),
    /// An older release's, which the newest release's servers still take,
    /// until the one of the release named here is there.
    Before(Offer<'a>, &'a str),
    /// The package of the release named here is on its way, and the one
    /// before it does not speak its protocol any more.
    Coming(&'a str),
}

/// A file and the release it belongs to.
#[derive(Clone, Copy)]
pub(super) struct Offer<'a> {
    tag: &'a str,
    page: &'a str,
    date: &'a str,
    file: &'a ReleaseFile,
}

impl<'a> Android<'a> {
    fn of(release: &'a Release) -> Option<Self> {
        if let Some(file) = release.best(Platform::AndroidArm64) {
            return Some(Android::Own(Offer {
                tag: &release.tag,
                page: &release.page,
                date: &release.date,
                file,
            }));
        }
        let before = release.android_before.as_ref()?;
        Some(if before.works {
            Android::Before(
                Offer {
                    tag: &before.tag,
                    page: &before.page,
                    date: &before.date,
                    file: &before.file,
                },
                &release.tag,
            )
        } else {
            Android::Coming(&release.tag)
        })
    }

    /// The file to download, if there is one.
    fn offer(self) -> Option<Offer<'a>> {
        match self {
            Android::Own(offer) | Android::Before(offer, _) => Some(offer),
            Android::Coming(_) => None,
        }
    }
}

/// What there is for Android now ([`Android`]), by the newest release.
pub(super) fn android<'a>(cx: &Context<'a>) -> Option<Android<'a>> {
    Android::of(cx.data.release.as_ref()?)
}

/// Whether there is a file for Android to download.
pub(super) fn android_offered(cx: &Context<'_>) -> bool {
    android(cx).and_then(Android::offer).is_some()
}

/// What a platform's build runs on, as the old site wrote it.
fn arch(platform: Platform) -> &'static str {
    match platform {
        Platform::MacArm64 => "Apple Silicon (ARM64)",
        Platform::MacX64 => "Intel (x64)",
        Platform::WindowsArm64 | Platform::LinuxArm64 | Platform::AndroidArm64 => "ARM64",
        Platform::WindowsX64 | Platform::LinuxX64 => "x64",
    }
}

/// The x86-64 level a platform's build needs: v2, the one build of every
/// x86-64 system since Baylee 0.2.6 (Baylee `baylee:docs/releasing.md`, owner
/// 30.11.2026; v3 is gone, 02.12.2026). `None` for ARM.
fn cpu_level(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::WindowsX64 | Platform::MacX64 | Platform::LinuxX64 => Some("x86-64-v2"),
        _ => None,
    }
}

/// What to say about the visitor's machine, if anything.
fn machine_note(cx: &Context<'_>) -> Option<AnyView> {
    let lang = cx.lang;
    let machine = cx.machine;
    Some(match (machine.platform, machine.mobile, machine.sure) {
        (Some(Platform::AndroidArm64), _, _) => match android(cx) {
            // its own hint says more ([`test_version`])
            Some(Android::Own(_) | Android::Before(..)) => return None,
            Some(Android::Coming(newest)) => words::dl_android_coming(lang, newest).into_any(),
            None => words::dl_android_none(lang).into_any(),
        },
        (_, true, _) => words::dl_mobile(lang).into_any(),
        (None, _, _) => words::dl_unknown(lang).into_any(),
        (Some(Platform::MacX64), _, _) => rich(words::dl_mac_intel(lang), intel_link),
        (Some(Platform::MacArm64), _, false) => rich(words::dl_mac_unsure(lang), intel_link),
        (Some(Platform::WindowsX64), _, false) => words::dl_windows_unsure(lang).into_any(),
        (Some(Platform::LinuxX64), _, false) => words::dl_linux_unsure(lang).into_any(),
        _ => return None,
    })
}

/// What a test version is, beside every way to download it: the words the
/// Android app itself says at its first start (the owner's, 19.12.2026;
/// Baylee's `TestVersionNotice`, in its eleven languages); and where it is
/// an older release's, which one it is and that the newest one's follows.
fn test_version(lang: Lang, android: Android<'_>) -> impl IntoView + use<> {
    let state = match android {
        Android::Own(_) => None,
        Android::Before(offer, newest) => Some(words::dl_android_before(lang, offer.tag, newest)),
        Android::Coming(newest) => Some(words::dl_android_coming(lang, newest)),
    };
    let state = state.map(|state| view! { <p class="dl-test-state">{state}</p> });
    view! {
        <div class="dl-test">
            <p class="dl-test-tag">{icon(icons::SMARTPHONE)}<span>{words::dl_test_tag(lang)}</span></p>
            <p>{words::dl_android_hint(lang)}</p>
            {state}
        </div>
    }
}

fn sep() -> impl IntoView + use<> {
    view! { <span class="sep" aria-hidden="true">"·"</span> }
}

/// The download menu: every system under its mark, each architecture's
/// first file a row.
fn menu_items(lang: Lang, release: &Release, mine: Option<Platform>) -> impl IntoView + use<> {
    let systems: [(&'static str, solid::Mark, &[Platform]); 3] = [
        (
            "Windows",
            solid::WINDOWS,
            &[Platform::WindowsX64, Platform::WindowsArm64],
        ),
        ("macOS", solid::APPLE, &[Platform::MacArm64]),
        (
            "Linux",
            solid::LINUX,
            &[Platform::LinuxX64, Platform::LinuxArm64],
        ),
    ];
    systems
        .into_iter()
        .filter_map(|(system, mark, platforms)| {
            let rows: Vec<(Platform, &ReleaseFile)> = platforms
                .iter()
                .filter_map(|platform| release.best(*platform).map(|best| (*platform, best)))
                .collect();
            if rows.is_empty() {
                return None;
            }
            let rows = rows
                .into_iter()
                .map(|(platform, file)| {
                    let is_mine = mine == Some(platform);
                    let title = arch(platform);
                    let kind = kind_name(lang, file);
                    let yours = is_mine
                        .then(|| view! { <span class="mine-tag">{words::dl_yours(lang)}</span> });
                    let level = cpu_level(platform).map(|level| view! { <span class="dl-level" translate="no">{level}</span> });
                    view! {
                        <li>
                            <a class="menu-item dl-item" class:is-mine=is_mine href=file.url.clone() target="_blank" rel="noopener noreferrer">
                                <span class="dl-plat">
                                    <strong>{title}{level}</strong>
                                    <span class="dl-file num">
                                        {kind}
                                        {sep()}
                                        {words::dl_size(lang, &format::megabytes(lang, file.size))}
                                    </span>
                                    <span class="dl-name" translate="no">{file.name.clone()}</span>
                                </span>
                                {yours}
                                {solid::icon_as(solid::DOWNLOAD, "dl-get")}
                            </a>
                        </li>
                    }
                })
                .collect_view();
            Some(view! {
                <li class="menu-group">
                    <p class="menu-group-name">{solid::mark(mark, "os")}<span translate="no">{system}</span></p>
                    <ul aria-label=system>{rows}</ul>
                </li>
            })
        })
        .collect_view()
}

/// Android's row in the download menu. It leads to its card on the download
/// page, not to the file: what a test version is stands beside the file
/// there, and so do the steps to install it.
fn menu_android(
    lang: Lang,
    release: &Release,
    mine: Option<Platform>,
) -> Option<impl IntoView + use<>> {
    let file = Android::of(release)?.offer()?.file;
    let is_mine = mine == Some(Platform::AndroidArm64);
    let yours = is_mine.then(|| view! { <span class="mine-tag">{words::dl_yours(lang)}</span> });
    let card = format!(
        "{}#{}",
        Page::Download.path(lang),
        Platform::AndroidArm64.slug()
    );
    Some(view! {
        <li class="menu-group">
            <p class="menu-group-name">{icon(icons::SMARTPHONE)}<span translate="no">"Android"</span></p>
            <ul aria-label="Android">
                <li>
                    <a class="menu-item dl-item" class:is-mine=is_mine href=card>
                        <span class="dl-plat">
                            <strong>{arch(Platform::AndroidArm64)}<span class="dl-level">{words::dl_test_tag(lang)}</span></strong>
                            <span class="dl-file num">
                                {kind_name(lang, file)}
                                {sep()}
                                {words::dl_size(lang, &format::megabytes(lang, file.size))}
                            </span>
                            <span class="dl-name" translate="no">{file.name.clone()}</span>
                        </span>
                        {yours}
                        {icon(icons::ARROW_RIGHT)}
                    </a>
                </li>
            </ul>
        </li>
    })
}

/// The menu beside the big button: the newest release's files for every
/// system, and the way to all of them and to its notes.
fn menu(
    lang: Lang,
    release: &Release,
    mine: Option<Platform>,
    others: &str,
) -> impl IntoView + use<> {
    let items = menu_items(lang, release, mine);
    let android_item = menu_android(lang, release, mine);
    view! {
        <details class="dl-more" data-menu="">
            <summary class="button" aria-label=words::dl_quick(lang) title=words::dl_quick(lang)>
                {solid::icon_as(solid::DOWN, "chevron")}
            </summary>
            <div class="menu">
                <div class="menu-head">
                    <p class="menu-title">{words::dl_menu_title(lang)}</p>
                    <p class="menu-release">
                        <code translate="no">{release.tag.clone()}</code>
                        <span class="dl-date">{format::date(lang, &release.date)}</span>
                    </p>
                </div>
                <div class="menu-scroll">
                    <ul class="menu-groups">{items}{android_item}</ul>
                </div>
                <p class="menu-foot">
                    <a href=others.to_owned()>
                        {icon(icons::DOWNLOAD)}
                        <span>{words::dl_others(lang)}</span>
                    </a>
                    <a href=release.page.clone() target="_blank" rel="noopener noreferrer">
                        {icon(icons::FILE_TEXT)}
                        <span>{words::dl_notes(lang)}</span>
                    </a>
                </p>
            </div>
        </details>
    }
}

/// The lines below the button: the release, the file and its size and
/// date; the checksum, the signature, the notes and the other systems.
fn lines(
    lang: Lang,
    (tag, page, date): (&str, &str, &str),
    file: Option<&ReleaseFile>,
    others: String,
) -> impl IntoView + use<> {
    let meta = file.map(|file| {
        view! {
            {sep()}
            {kind_name(lang, file)}
            {sep()}
            <span class="num">{words::dl_size(lang, &format::megabytes(lang, file.size))}</span>
        }
    });
    let checksum = file.and_then(|file| file.checksum.clone()).map(|url| {
        view! { <a href=url target="_blank" rel="noopener noreferrer">{words::dl_checksum(lang)}</a>{sep()} }
    });
    let signature = file.and_then(|file| file.signature.clone()).map(|url| {
        view! { <a href=url target="_blank" rel="noopener noreferrer">{words::dl_signature(lang)}</a>{sep()} }
    });
    view! {
        <p class="dl-meta">
            <span class="dl-facts">
                <span translate="no">{tag.to_owned()}</span>
                {meta}
                {sep()}
                <span class="dl-date">{format::date(lang, date)}</span>
            </span>
            <span class="dl-sub">
                {checksum}
                {signature}
                <a href=page.to_owned() target="_blank" rel="noopener noreferrer">{words::dl_notes(lang)}</a>
                {sep()}
                <a href=others>{words::dl_others(lang)}</a>
            </span>
        </p>
    }
}

/// The big button, on the start page and the download page: the file for
/// this machine when there is one, else the release; its version and
/// architecture inside it, every other system in a menu beside it, and the
/// checksum, signature and release notes below. Every link goes straight to
/// GitHub. Without a release, the releases page. An Intel Mac gets the last
/// release that runs there, and Android's button what a test version is.
pub fn download_block(cx: &Context<'_>, on_page: bool) -> impl IntoView + use<> {
    let lang = cx.lang;
    let others = if on_page {
        "#platforms".to_owned()
    } else {
        format!("{}#platforms", Page::Download.path(lang))
    };
    let Some(release) = cx.data.release.as_ref() else {
        let fallback = words::dl_button(lang);
        return view! {
            <div class="dl">
                <div class="dl-split">
                    <a class="button button-big dl-main" href=format!("{REPOSITORY}/releases") target="_blank" rel="noopener noreferrer">
                        {solid::icon(solid::DOWNLOAD)}
                        <span class="dl-text"><span class="dl-title">{fallback}</span></span>
                    </a>
                </div>
                <p class="dl-meta">{rich(words::dl_none(lang), releases_link)}</p>
                {(!on_page).then(|| elsewhere(cx))}
            </div>
        }
        .into_any();
    };
    let mine = cx.machine.platform;
    let intel = mine == Some(Platform::MacX64);
    // the file for this machine and the release it is from: for Android that
    // may be an older one ([`Android::Before`])
    let android = android(cx).filter(|_| mine == Some(Platform::AndroidArm64));
    let best = match mine {
        Some(Platform::AndroidArm64) => android.and_then(Android::offer),
        Some(platform) => release.best(platform).map(|file| Offer {
            tag: &release.tag,
            page: &release.page,
            date: &release.date,
            file,
        }),
        None => None,
    };
    let (href, title, badge) = match &best {
        Some(offer) => (
            offer.file.url.clone(),
            words::dl_for(lang, platform_name(lang, offer.file.platform).0),
            format!("{} · {}", offer.tag, arch(offer.file.platform)),
        ),
        None if intel => (
            format!("{REPOSITORY}/releases/tag/{LAST_INTEL_MAC}"),
            words::dl_for(lang, platform_name(lang, Platform::MacX64).0),
            format!("{LAST_INTEL_MAC} · {}", arch(Platform::MacX64)),
        ),
        None => (
            release.page.clone(),
            words::dl_button(lang).to_owned(),
            release.tag.clone(),
        ),
    };
    let hint = android
        .filter(|android| android.offer().is_some())
        .map(|android| test_version(lang, android));
    let facts = best.map_or((&*release.tag, &*release.page, &*release.date), |offer| {
        (offer.tag, offer.page, offer.date)
    });
    let menu = menu(lang, release, mine, &others);
    // the newest release's facts are not those of the one an Intel Mac is
    // led to
    let lines = (!intel).then(|| lines(lang, facts, best.map(|offer| offer.file), others));
    let note = machine_note(cx).map(|note| view! { <p class="dl-arch">{note}</p> });
    view! {
        <div class="dl">
            <div class="dl-split">
                <a class="button button-big dl-main" href=href target="_blank" rel="noopener noreferrer">
                    {solid::icon(solid::DOWNLOAD)}
                    <span class="dl-text">
                        <span class="dl-title">{title}</span>
                        <span class="dl-badge">{badge}</span>
                    </span>
                </a>
                {menu}
            </div>
            {hint}
            {lines}
            {note}
            {(!on_page).then(|| elsewhere(cx))}
        </div>
    }
    .into_any()
}

/// Where else Baylee runs, a line below the start page's button: Android
/// while there is a test version to download (unless the button is that
/// already), and the browser where the deployment says so.
fn elsewhere(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let android = (android_offered(cx) && cx.machine.platform != Some(Platform::AndroidArm64))
        .then(|| {
            let card = format!(
                "{}#{}",
                Page::Download.path(lang),
                Platform::AndroidArm64.slug()
            );
            view! { <a class="button button-ghost button-sm" href=card>{icon(icons::SMARTPHONE)}<span>{words::dl_android_link(lang)}</span></a> }
        });
    let browser = cx.browser.then(|| {
        view! { <a class="button button-ghost button-sm" href=format!("{}#browser", Page::Download.path(lang))>{icon(icons::GLOBE)}<span>{words::br_button(lang)}</span></a> }
    });
    (android.is_some() || browser.is_some())
        .then(|| view! { <p class="dl-elsewhere">{browser}{android}</p> })
}

/// What to say where the site says which systems Baylee runs on, after the
/// desktop's: Android once there is a test version, the
/// browser where the deployment says so, and that there is nothing for an
/// iPhone. A message each, whose tags [`reach_link`] answers.
pub(super) fn reach(cx: &Context<'_>) -> Vec<Vec<Piece>> {
    let lang = cx.lang;
    let mut sentences = Vec::new();
    if android(cx).is_some() {
        sentences.push(words::reach_android(lang));
    }
    if cx.browser {
        sentences.push(words::reach_browser(lang));
    }
    sentences.push(vec![Piece {
        tag: None,
        text: words::dl_ios_text(lang).to_owned(),
    }]);
    sentences
}

/// Where the tags of [`reach`]'s messages lead.
pub(super) fn reach_link(lang: Lang, tag: &str) -> Option<String> {
    let page = Page::Download.path(lang);
    match tag {
        "android" => Some(format!("{page}#{}", Platform::AndroidArm64.slug())),
        "browser" => Some(format!("{page}#browser")),
        "play" => Some(PLAY.to_owned()),
        _ => intel_link(tag),
    }
}

/// Structured data for the game itself: a video game that is also a
/// downloadable application (Google reads `SoftwareApplication`, and the
/// game's own fields come from `VideoGame`). Its address is the
/// start page wherever it stands: that page says what Baylee is, the
/// download only where to get it. No rating or review is claimed, since
/// there are none to show.
pub fn software(cx: &Context<'_>) -> Value {
    let origin = cx.origin;
    let mut systems = vec!["Windows", "macOS", "Linux"];
    if android_offered(cx) {
        systems.push("Android");
    }
    let operating = systems.join(", ");
    if cx.browser {
        systems.push("Web browser");
    }
    let mut app = json!({
        "@context": "https://schema.org",
        "@type": ["VideoGame", "SoftwareApplication"],
        "name": "Baylee",
        "applicationCategory": "GameApplication",
        "applicationSubCategory": "Card game",
        "genre": ["Card game", "Collectible card game", "Strategy"],
        "gamePlatform": systems,
        "operatingSystem": operating,
        "playMode": ["https://schema.org/SinglePlayer", "https://schema.org/MultiPlayer"],
        "numberOfPlayers": {"@type": "QuantitativeValue", "minValue": 1, "maxValue": 8},
        "url": format!("{origin}{}", Page::Home.path(cx.lang)),
        "downloadUrl": format!("{origin}{}", Page::Download.path(cx.lang)),
        "image": format!("{origin}{}", cx.assets.url("img/og.jpg")),
        "license": "https://www.gnu.org/licenses/agpl-3.0.html",
        "isAccessibleForFree": true,
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"},
        // the client speaks the site's eleven languages (Baylee 0.4.0 and later)
        "inLanguage": Lang::ALL.iter().map(|lang| lang.tag()).collect::<Vec<_>>(),
        "keywords": words::software_keywords(cx.lang),
        "author": {"@type": "Organization", "name": "Baylee", "url": format!("{origin}/")},
        "sameAs": [REPOSITORY],
        "description": words::desc_home(cx.lang),
    });
    if let Some(release) = &cx.data.release {
        app["softwareVersion"] = json!(release.tag.trim_start_matches('v'));
        app["datePublished"] = json!(release.date);
    }
    app
}

/// One file of an architecture's list: its name, what it is and how large,
/// and its checksum and signature where the release has them.
fn file_row(lang: Lang, file: &ReleaseFile) -> impl IntoView + use<> {
    let checksum = file.checksum.clone().map(|url| {
        view! { <a href=url target="_blank" rel="noopener noreferrer" translate="no">".sha256"</a> }
    });
    let signature = file.signature.clone().map(|url| {
        view! { <a href=url target="_blank" rel="noopener noreferrer" translate="no">".sig"</a> }
    });
    let aux = (checksum.is_some() || signature.is_some())
        .then(|| view! { <span class="aux">{checksum}{signature}</span> });
    let kind = kind_name(lang, file);
    view! {
        <li>
            <a class="file" href=file.url.clone() target="_blank" rel="noopener noreferrer" translate="no">
                {solid::icon_as(solid::DOWNLOAD, "dl-get")}
                <span class="file-name">{file.name.clone()}</span>
            </a>
            <span class="kind">{kind}</span>
            <span class="size num">{words::dl_size(lang, &format::megabytes(lang, file.size))}</span>
            {aux}
        </li>
    }
}

/// What a first start needs.
fn install(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let android = android(cx).map(|_| view! { <li>{plain(words::install_android(lang))}</li> });
    view! {
        <section class="band alt" id="install" aria-labelledby="install-title">
            <div class="wrap">
                <p class="eyebrow">{words::install_eyebrow(lang)}</p>
                <h2 id="install-title">{words::install_title(lang)}</h2>
                <div class="two-col">
                    <div class="card glass install-card reveal">
                        <div class="about-arch-head install-card-head">
                            <span class="feat-icon" aria-hidden="true">{icon(icons::PLAY)}</span>
                            <h3>{words::install_first_title(lang)}</h3>
                        </div>
                        <p>{plain(words::install_first(lang))}</p>
                        <div class="about-arch-head install-card-head install-card-sub" id="check">
                            <span class="feat-icon" aria-hidden="true">{icon(icons::SHIELD_CHECK)}</span>
                            <h3>{words::install_check_title(lang)}</h3>
                        </div>
                        <p>{plain(words::install_check(lang))}</p>
                    </div>
                    <div class="card glass install-card reveal">
                        <div class="about-arch-head install-card-head">
                            <span class="feat-icon" aria-hidden="true">{icon(icons::CPU)}</span>
                            <h3>{words::install_needs_title(lang)}</h3>
                        </div>
                        <ul class="plain">
                            <li>{plain(words::install_windows(lang))}</li>
                            <li>{rich(words::install_mac(lang), intel_link)}</li>
                            <li>{plain(words::install_linux(lang))}</li>
                            {android}
                            <li>{plain(words::install_cpu(lang))}</li>
                        </ul>
                        <p class="install-card-foot">
                            <a class="button button-ghost button-sm" href=format!("{REPOSITORY}/releases") target="_blank" rel="noopener noreferrer">
                                {icon(icons::HARD_DRIVE_DOWNLOAD)}
                                <span>{words::install_releases(lang)}</span>
                            </a>
                        </p>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// A system of the page: its name and mark, what it needs, its
/// architectures and the steps of a first start.
struct System {
    name: &'static str,
    mark: AnyView,
    needs: &'static str,
    platforms: &'static [Platform],
    /// What stands between its needs and its files.
    note: Option<AnyView>,
    steps: Vec<AnyView>,
}

impl System {
    fn is(&self, platform: Option<Platform>) -> bool {
        platform.is_some_and(|platform| self.platforms.contains(&platform))
    }
}

/// The systems, in the order of the menu; Android once there is a test
/// version, and while only the next one is on its way, that and no steps.
fn systems(cx: &Context<'_>, release: &Release) -> Vec<System> {
    let lang = cx.lang;
    let mut systems = vec![
        System {
            name: "Windows",
            mark: solid::mark(solid::WINDOWS, "os").into_any(),
            needs: words::dl_os_windows(lang),
            platforms: &[Platform::WindowsX64, Platform::WindowsArm64],
            note: None,
            steps: vec![
                words::dl_howto_windows_1(lang).into_any(),
                plain(words::dl_howto_windows_2(lang)),
                words::dl_howto_windows_3(lang).into_any(),
            ],
        },
        System {
            name: "macOS",
            mark: solid::mark(solid::APPLE, "os").into_any(),
            needs: words::dl_os_mac(lang),
            platforms: &[Platform::MacArm64],
            note: None,
            steps: vec![
                plain(words::dl_howto_mac_1(lang)),
                plain(words::dl_howto_mac_2(lang)),
                plain(words::dl_howto_mac_3(lang)),
            ],
        },
        System {
            name: "Linux",
            mark: solid::mark(solid::LINUX, "os").into_any(),
            needs: words::dl_os_linux(lang),
            platforms: &[Platform::LinuxX64, Platform::LinuxArm64],
            note: None,
            steps: vec![
                plain(words::dl_howto_linux_1(lang)),
                plain(words::dl_howto_linux_2(lang)),
                plain(words::dl_howto_linux_3(lang)),
            ],
        },
    ];
    if let Some(android) = Android::of(release) {
        let check = |tag: &str| (tag == "check").then(|| "#check".to_owned());
        let steps = if android.offer().is_some() {
            vec![
                plain(words::dl_howto_android_1(lang)),
                rich(words::dl_howto_android_2(lang), check),
                words::dl_howto_android_3(lang).into_any(),
                plain(words::dl_howto_android_4(lang)),
                words::dl_howto_android_5(lang).into_any(),
            ]
        } else {
            Vec::new()
        };
        systems.push(System {
            name: "Android",
            mark: view! { <span class="os os-line">{icon(icons::SMARTPHONE)}</span> }.into_any(),
            needs: words::dl_os_android(lang),
            platforms: &[Platform::AndroidArm64],
            note: Some(test_version(lang, android).into_any()),
            steps,
        });
    }
    systems
}

/// One architecture of a system: its files (installer, package, archive).
fn arch_block(
    cx: &Context<'_>,
    release: &Release,
    platform: Platform,
) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let files = if platform == Platform::AndroidArm64 {
        let offer = Android::of(release).and_then(Android::offer);
        offer.map(|offer| offer.file).into_iter().collect()
    } else {
        release.for_platform(platform)
    };
    if files.is_empty() {
        return None;
    }
    // Android's card is the anchor, not the file in it
    let anchor = (platform != Platform::AndroidArm64).then(|| platform.slug());
    let yours = cx.machine.platform == Some(platform);
    let mark = yours.then(|| view! { <span class="mine-tag">{words::dl_yours(lang)}</span> });
    let level = cpu_level(platform)
        .map(|level| view! { <span class="dl-level" translate="no">{level}</span> });
    let rows = files
        .into_iter()
        .map(|file| file_row(lang, file))
        .collect::<Vec<_>>();
    Some(view! {
        <div class="arch" id=anchor class:mine=yours>
            <h4 class="arch-name">
                <span>{arch(platform)}</span>
                {level}
                {mark}
            </h4>
            <p class="arch-sub">{platform_name(lang, platform).1}</p>
            <ul class="plat-files">{rows}</ul>
        </div>
    })
}

/// Every file of the release, a card per system, the visitor's first and
/// in gold; in it an architecture each, with its files, and the steps of a
/// first start.
fn platforms(cx: &Context<'_>, release: &Release) -> impl IntoView + use<> {
    let lang = cx.lang;
    let mine = cx.machine.platform;
    let mut order = systems(cx, release);
    // the visitor's own system leads; the others keep the menu's order
    order.sort_by_key(|system| !system.is(mine));
    let cards = order
        .into_iter()
        .map(|system| {
            let yours = system.is(mine);
            let blocks = system
                .platforms
                .iter()
                .filter_map(|platform| arch_block(cx, release, *platform))
                .collect::<Vec<_>>();
            // the three of the desktop stand side by side; a test version
            // takes a row of its own, its words beside its steps
            let wide = system.note.is_some();
            // a link to the test version arrives at the whole card, where what
            // it is stands above its file
            let anchor = wide.then(|| Platform::AndroidArm64.slug());
            let body = match (blocks.is_empty(), wide) {
                (false, _) => view! { <div class="archs">{blocks}</div> }.into_any(),
                // its note says why
                (true, true) => ().into_any(),
                (true, false) => {
                    view! { <p class="plat-none">{words::plat_none(lang)}</p> }.into_any()
                }
            };
            let steps = system
                .steps
                .into_iter()
                .map(|step| view! { <li>{step}</li> })
                .collect::<Vec<_>>();
            let howto = (!steps.is_empty()).then(|| {
                view! {
                    <div class="howto">
                        <h4>{words::dl_howto_title(lang)}</h4>
                        <ol>{steps}</ol>
                    </div>
                }
            });
            view! {
                <li id=anchor class="plat glass reveal" class:mine=yours class:plat-wide=wide>
                    <div class="plat-main">
                        <h3 class="plat-name">
                            {system.mark}
                            <span translate="no">{system.name}</span>
                        </h3>
                        <p class="plat-sub">{system.needs}</p>
                        {system.note}
                        {body}
                    </div>
                    {howto}
                </li>
            }
        })
        .collect_view();
    let prerelease = release
        .prerelease
        .then(|| view! { <span class="tag">{words::dl_prerelease(lang)}</span> });
    view! {
        <section class="band" id="platforms" aria-labelledby="platforms-title">
            <div class="wrap">
                <p class="eyebrow">{words::dl_page_files_eyebrow(lang)}</p>
                <h2 id="platforms-title">{words::dl_page_files_title(lang)}</h2>
                <div class="release-head">
                    <span class="ver" translate="no">{release.tag.clone()}</span>
                    {prerelease}
                    <span class="pill release-date">
                        {icon(icons::CLOCK)}
                        <span class="dl-date">{format::date(lang, &release.date)}</span>
                    </span>
                    <a class="button button-ghost button-sm" href=release.page.clone() target="_blank" rel="noopener noreferrer">
                        {icon(icons::FILE_TEXT)}
                        <span>{words::release_notes(lang)}</span>
                    </a>
                    <a class="button button-ghost button-sm" href=format!("{REPOSITORY}/releases") target="_blank" rel="noopener noreferrer">
                        {icon(icons::HARD_DRIVE_DOWNLOAD)}
                        <span>{words::release_all(lang)}</span>
                    </a>
                </div>
                <ul class="platforms stagger">{cards}</ul>
                {unavailable(lang)}
            </div>
        </section>
    }
}

/// What there is nothing for: said, so that nobody looks for it.
fn unavailable(lang: Lang) -> impl IntoView + use<> {
    view! {
        <div class="soon glass reveal">
            <h3>{icon(icons::SMARTPHONE)}<span>{words::dl_ios_title(lang)}</span></h3>
            <p>{words::dl_ios_text(lang)}</p>
        </div>
    }
}

/// Baylee in the browser: where it is, what of the game is there and what
/// is not yet. Only where the deployment says so ([`Context::browser`]).
fn browser(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    if !cx.browser {
        return None;
    }
    let lang = cx.lang;
    let list = |items: &[&'static str]| {
        items
            .iter()
            .map(|item| view! { <li>{*item}</li> })
            .collect_view()
    };
    let there = list(&[
        words::br_yes_tables(lang),
        words::br_yes_watch(lang),
        words::br_yes_decks(lang),
    ]);
    let missing = list(&[
        words::br_no_ranked(lang),
        words::br_no_social(lang),
        words::br_no_decks(lang),
        words::br_no_modes(lang),
    ]);
    Some(view! {
        <section class="band" id="browser" aria-labelledby="browser-title">
            <div class="wrap">
                <p class="eyebrow">{words::br_eyebrow(lang)}</p>
                <h2 id="browser-title">{words::br_title(lang)}</h2>
                <p class="lead">{words::br_lead(lang)}</p>
                <p class="br-go">
                    <a class="button button-big" href=PLAY target="_blank" rel="noopener noreferrer">
                        {icon(icons::GLOBE)}
                        <span>{words::br_button(lang)}</span>
                    </a>
                    <span class="small" translate="no">{PLAY_NAME}</span>
                </p>
                <div class="two-col">
                    <div class="card glass install-card reveal">
                        <div class="about-arch-head install-card-head">
                            <span class="feat-icon" aria-hidden="true">{icon(icons::SHIELD_CHECK)}</span>
                            <h3>{words::br_yes_title(lang)}</h3>
                        </div>
                        <ul class="plain">{there}</ul>
                    </div>
                    <div class="card glass install-card reveal">
                        <div class="about-arch-head install-card-head">
                            <span class="feat-icon" aria-hidden="true">{icon(icons::CLOCK)}</span>
                            <h3>{words::br_no_title(lang)}</h3>
                        </div>
                        <ul class="plain">{missing}</ul>
                    </div>
                </div>
            </div>
        </section>
    })
}

/// A system the counts name, with its architectures.
type Counted = (Os, &'static str, &'static [Platform]);

/// The systems of the counts. The Intel Mac keeps its place, for the
/// releases that had files for it.
const SYSTEMS: [Counted; 4] = [
    (
        Os::Windows,
        "Windows",
        &[Platform::WindowsX64, Platform::WindowsArm64],
    ),
    (Os::Mac, "macOS", &[Platform::MacArm64, Platform::MacX64]),
    (
        Os::Linux,
        "Linux",
        &[Platform::LinuxX64, Platform::LinuxArm64],
    ),
    (Os::Android, "Android", &[Platform::AndroidArm64]),
];

/// The systems a table shows: the desktop's always, Android once a file of
/// it was downloaded (as the "other" files only where there are any).
fn counted_systems(all: &DownloadCounts) -> Vec<Counted> {
    SYSTEMS
        .into_iter()
        .filter(|(os, _, _)| *os != Os::Android || all.os(*os) > 0)
        .collect()
}

/// An architecture's short name under its system in the counts.
fn arch_label(lang: Lang, platform: Platform) -> &'static str {
    match platform {
        Platform::WindowsX64 | Platform::LinuxX64 => "x64",
        Platform::WindowsArm64 | Platform::LinuxArm64 | Platform::AndroidArm64 => "ARM64",
        Platform::MacArm64 => words::dl_count_apple(lang),
        Platform::MacX64 => "Intel",
    }
}

/// One row of the table per release: its downloads per system and
/// architecture, each system's together (where it has two), the "other"
/// files where any release has them, and its total.
fn count_cells(
    lang: Lang,
    shown: &[Counted],
    counts: &DownloadCounts,
    other: bool,
) -> impl IntoView + use<> {
    let systems = shown
        .iter()
        .map(|(os, _, platforms)| {
            let archs = platforms
                .iter()
                .map(|platform| view! { <td class="num">{words::number(lang, counts.of(*platform))}</td> })
                .collect_view();
            let sum = (platforms.len() > 1).then(|| {
                view! { <td class="num dl-count-sum">{words::number(lang, counts.os(*os))}</td> }
            });
            view! { {archs}{sum} }
        })
        .collect_view();
    let other = other.then(|| view! { <td class="num">{words::number(lang, counts.other)}</td> });
    view! { {systems}{other}<td class="num dl-count-total">{words::number(lang, counts.total())}</td> }
}

/// The counts per system: each architecture, each system together and the
/// total, for the newest release and for all releases.
fn systems_table(
    lang: Lang,
    downloads: &Downloads,
    newest: &ReleaseDownloads,
) -> impl IntoView + use<> {
    let all = downloads.all();
    let number = |n: u64| words::number(lang, n);
    let systems = counted_systems(&all)
        .into_iter()
        .map(|(os, name, platforms)| {
            // a system with one architecture is its own sum
            let archs = platforms
                .iter()
                .filter(|_| platforms.len() > 1)
                .map(|platform| {
                    view! {
                        <tr class="dl-count-arch">
                            <th scope="row">{arch_label(lang, *platform)}</th>
                            <td class="num">{number(newest.counts.of(*platform))}</td>
                            <td class="num">{number(all.of(*platform))}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <tbody>
                    <tr class="dl-count-os">
                        <th scope="rowgroup" translate="no">{name}</th>
                        <td class="num">{number(newest.counts.os(os))}</td>
                        <td class="num">{number(all.os(os))}</td>
                    </tr>
                    {archs}
                </tbody>
            }
        })
        .collect_view();
    let other = (all.other > 0).then(|| {
        view! {
            <tbody>
                <tr class="dl-count-os">
                    <th scope="row">{words::dl_count_other(lang)}</th>
                    <td class="num">{number(newest.counts.other)}</td>
                    <td class="num">{number(all.other)}</td>
                </tr>
            </tbody>
        }
    });
    view! {
        <div class="dl-counts" tabindex="0" role="region" aria-label=words::dl_count_table(lang)>
            <table>
                <thead>
                    <tr>
                        <th scope="col">{words::dl_count_system(lang)}</th>
                        <th scope="col" class="num">
                            {words::dl_count_this(lang)}
                            <span class="dl-count-tag" translate="no">{newest.tag.clone()}</span>
                        </th>
                        <th scope="col" class="num">{words::dl_count_all(lang)}</th>
                    </tr>
                </thead>
                {systems}
                {other}
                <tfoot>
                    <tr>
                        <th scope="row">{words::dl_count_total(lang)}</th>
                        <td class="num">{number(newest.counts.total())}</td>
                        <td class="num">{number(all.total())}</td>
                    </tr>
                </tfoot>
            </table>
        </div>
    }
}

/// The counts per release, newest first: a row each, its systems'
/// architectures and their sums, "other" where any release has such files,
/// its total; and all releases together at the foot.
fn releases_table(lang: Lang, downloads: &Downloads) -> impl IntoView + use<> {
    let all = downloads.all();
    let other = all.other > 0;
    let shown = counted_systems(&all);
    // its architectures and, where it has two, their sum
    let columns = |platforms: &[Platform]| match platforms.len() {
        1 => 1,
        many => many + 1,
    };
    let heads = shown
        .iter()
        .map(|(_, name, platforms)| {
            view! { <th scope="colgroup" colspan=columns(platforms).to_string() translate="no">{*name}</th> }
        })
        .collect_view();
    let archs = shown
        .iter()
        .map(|(_, _, platforms)| {
            let names = platforms
                .iter()
                .map(|platform| view! { <th scope="col" class="num">{arch_label(lang, *platform)}</th> })
                .collect_view();
            let sum = (platforms.len() > 1).then(|| {
                view! { <th scope="col" class="num">{words::dl_count_together(lang)}</th> }
            });
            view! { {names}{sum} }
        })
        .collect_view();
    let groups = shown
        .iter()
        .map(|(_, _, platforms)| {
            view! { <colgroup span=columns(platforms).to_string()></colgroup> }
        })
        .collect_view();
    let other_head = other.then(|| {
        view! { <th scope="col" rowspan="2" class="num">{words::dl_count_other(lang)}</th> }
    });
    let rows = downloads
        .releases
        .iter()
        .map(|release| {
            let date = (!release.date.is_empty()).then(|| {
                view! { <span class="dl-count-date">{format::date(lang, &release.date)}</span> }
            });
            view! {
                <tr>
                    <th scope="row"><span class="dl-count-tag" translate="no">{release.tag.clone()}</span>{date}</th>
                    {count_cells(lang, &shown, &release.counts, other)}
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="dl-counts" tabindex="0" role="region" aria-label=words::dl_count_matrix(lang)>
            <table>
                <colgroup><col /></colgroup>
                {groups}
                <thead>
                    <tr>
                        <th scope="col" rowspan="2">{words::dl_count_release(lang)}</th>
                        {heads}
                        {other_head}
                        <th scope="col" rowspan="2" class="num">{words::dl_count_total(lang)}</th>
                    </tr>
                    <tr>{archs}</tr>
                </thead>
                <tbody>{rows}</tbody>
                <tfoot>
                    <tr>
                        <th scope="row">{words::dl_count_all(lang)}</th>
                        {count_cells(lang, &shown, &all, other)}
                    </tr>
                </tfoot>
            </table>
        </div>
    }
}

/// How often the client was downloaded, as GitHub counts its release
/// files ([`Downloads`]): the table per system for the newest release and
/// all of them, and the table per release, folded unless `open`. `None`
/// where the server has not read every release yet.
pub fn download_tables(
    lang: Lang,
    downloads: Option<&Downloads>,
    open: bool,
) -> Option<impl IntoView + use<>> {
    let downloads = downloads?;
    let newest = downloads.releases.first()?;
    Some(view! {
        {systems_table(lang, downloads, newest)}
        <details class="dl-counts-every" open=open>
            <summary>{words::dl_count_every(lang)}</summary>
            {releases_table(lang, downloads)}
        </details>
    })
}

/// The download page's counts, at its foot, with the plain word beside
/// them that an installed client's updates are downloads too: downloads,
/// not people.
fn download_counts(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let tables = download_tables(lang, cx.data.downloads.as_ref(), false)?;
    Some(view! {
        <section class="band" id="download-counts" aria-labelledby="download-counts-title">
            <div class="wrap">
                <p class="eyebrow">{words::dl_count_eyebrow(lang)}</p>
                <h2 id="download-counts-title">{words::dl_count_title(lang)}</h2>
                <p class="lead">{words::dl_count_hint(lang)}</p>
                {tables}
            </div>
        </section>
    })
}

pub fn page(cx: &Context<'_>) -> Built {
    let lang = cx.lang;
    let (title, description) = if android_offered(cx) {
        (
            words::title_download_android(lang),
            words::desc_download_android(lang),
        )
    } else {
        (words::title_download(lang), words::desc_download(lang))
    };
    let mut meta = Meta::new(title, description, "img/og.jpg");
    meta.trail
        .push((words::nav_download(lang).to_owned(), Page::Download));
    meta.data.push(software(cx));
    let (first, all) = match &cx.data.release {
        Some(release) => {
            let missing = cx
                .machine
                .platform
                // an Intel Mac and an Android device without a file have
                // their own words beside the button (`machine_note`)
                .filter(|platform| platform.offered() && platform.os() != Os::Android)
                .filter(|platform| release.best(*platform).is_none())
                .map(|_| view! { <p class="notice">{rich(words::dl_missing(lang), releases_link)}</p> });
            (
                view! { <div class="page-dl">{download_block(cx, true)}</div>{missing} }.into_any(),
                Some(platforms(cx, release)),
            )
        }
        None => (
            view! { <p class="notice">{rich(words::dl_none(lang), releases_link)}</p> }.into_any(),
            None,
        ),
    };
    let body = view! {
        <section class="page-head wrap" aria-labelledby="download-title">
            <p class="eyebrow">{words::dl_page_eyebrow(lang)}</p>
            <h1 id="download-title">{words::dl_page_title(lang)}</h1>
            <p class="lead">{words::dl_page_lead(lang)}</p>
            {first}
        </section>
        {all}
        {browser(cx)}
        {install(cx)}
        {download_counts(cx)}
    }
    .into_any();
    (meta, body)
}
