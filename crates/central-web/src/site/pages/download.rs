//! The download page: the file for this machine first, then every
//! platform's files with their checksums and signatures, then what a first
//! start needs. Links go straight to GitHub's files: a download is a
//! navigation the visitor chooses, not a request the page makes.

use leptos::prelude::*;
use serde_json::{Value, json};

use super::Built;
use crate::data::{
    DownloadCounts, Downloads, Kind, Os, Platform, Release, ReleaseDownloads, ReleaseFile,
};
use crate::format;
use crate::rich::{icon, plain, rich};
use crate::site::icons;
use crate::site::shell::{Meta, REPOSITORY};
use crate::site::{Context, Page};
use crate::solid;
use crate::words::{self, Lang};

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
    }
}

fn kind_name(lang: Lang, kind: Kind) -> &'static str {
    match kind {
        Kind::Installer => words::dl_installer(lang),
        Kind::Deb => words::dl_deb(lang),
        Kind::Archive => words::dl_archive(lang),
    }
}

fn releases_link(tag: &str) -> Option<String> {
    (tag == "releases").then(|| format!("{REPOSITORY}/releases"))
}

/// What a platform's build runs on, as the old site wrote it.
fn arch(platform: Platform) -> &'static str {
    match platform {
        Platform::MacArm64 => "Apple Silicon (ARM64)",
        Platform::MacX64 => "Intel (x64)",
        Platform::WindowsArm64 | Platform::LinuxArm64 => "ARM64",
        Platform::WindowsX64 | Platform::LinuxX64 => "x64",
    }
}

/// The x86-64 level a platform's build needs: v2, the one build of every
/// x86-64 system since Baylee 0.2.6 (Baylee `docs/releasing.md`, owner
/// 30.11.2026; v3 is gone, 02.12.2026). `None` for ARM.
fn cpu_level(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::WindowsX64 | Platform::MacX64 | Platform::LinuxX64 => Some("x86-64-v2"),
        _ => None,
    }
}

/// What to say about the visitor's machine, if anything.
pub fn machine_note(cx: &Context<'_>) -> Option<&'static str> {
    let lang = cx.lang;
    match (cx.machine.mobile, cx.machine.platform, cx.machine.sure) {
        (true, _, _) => Some(words::dl_mobile(lang)),
        (false, None, _) => Some(words::dl_unknown(lang)),
        (false, Some(Platform::MacArm64), false) => Some(words::dl_mac_unsure(lang)),
        (false, Some(Platform::WindowsX64), false) => Some(words::dl_windows_unsure(lang)),
        (false, Some(Platform::LinuxX64), false) => Some(words::dl_linux_unsure(lang)),
        _ => None,
    }
}

fn sep() -> impl IntoView + use<> {
    view! { <span class="sep" aria-hidden="true">"·"</span> }
}

/// The download menu: every system under its mark, each architecture's
/// first file a row.
fn menu_items(lang: Lang, release: &Release, mine: Option<Platform>) -> impl IntoView + use<> {
    let systems: [(&'static str, solid::Mark, [Platform; 2]); 3] = [
        (
            "Windows",
            solid::WINDOWS,
            [Platform::WindowsX64, Platform::WindowsArm64],
        ),
        (
            "macOS",
            solid::APPLE,
            [Platform::MacArm64, Platform::MacX64],
        ),
        (
            "Linux",
            solid::LINUX,
            [Platform::LinuxX64, Platform::LinuxArm64],
        ),
    ];
    systems
        .into_iter()
        .filter_map(|(system, mark, platforms)| {
            let rows: Vec<(Platform, &ReleaseFile)> = platforms
                .into_iter()
                .filter_map(|platform| release.best(platform).map(|best| (platform, best)))
                .collect();
            if rows.is_empty() {
                return None;
            }
            let rows = rows
                .into_iter()
                .map(|(platform, file)| {
                    let is_mine = mine == Some(platform);
                    let title = arch(platform);
                    let kind = kind_name(lang, file.kind);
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

/// The big button, on the start page and the download page: the file for
/// this machine when there is one, else the release; its version and
/// architecture inside it, every other system in a menu beside it, and the
/// checksum, signature and release notes below. Every link goes straight to
/// GitHub. Without a release, the releases page.
/// The lines below the button: the release, the file and its size and
/// date; the checksum, the signature, the notes and the other systems.
fn lines(
    lang: Lang,
    release: &Release,
    file: Option<&ReleaseFile>,
    others: String,
) -> impl IntoView + use<> {
    let meta = file.map(|file| {
        view! {
            {sep()}
            {kind_name(lang, file.kind)}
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
                <span translate="no">{release.tag.clone()}</span>
                {meta}
                {sep()}
                <span class="dl-date">{format::date(lang, &release.date)}</span>
            </span>
            <span class="dl-sub">
                {checksum}
                {signature}
                <a href=release.page.clone() target="_blank" rel="noopener noreferrer">{words::dl_notes(lang)}</a>
                {sep()}
                <a href=others>{words::dl_others(lang)}</a>
            </span>
        </p>
    }
}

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
            </div>
        }
        .into_any();
    };
    let mine = cx.machine.platform;
    let best =
        mine.and_then(|platform| release.best(platform).map(|file| (platform, file.clone())));
    let (href, title, badge) = match &best {
        Some((platform, file)) => (
            file.url.clone(),
            words::dl_for(lang, platform_name(lang, *platform).0),
            format!("{} · {}", release.tag, arch(*platform)),
        ),
        None => (
            release.page.clone(),
            words::dl_button(lang).to_owned(),
            release.tag.clone(),
        ),
    };
    let items = menu_items(lang, release, mine);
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
                            <ul class="menu-groups">{items}</ul>
                        </div>
                        <p class="menu-foot">
                            <a href=others.clone()>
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
            </div>
            {lines(lang, release, best.as_ref().map(|(_, file)| file), others)}
            {note}
        </div>
    }
    .into_any()
}

/// Structured data for the game itself: a video game that is also a
/// downloadable application (Google reads `SoftwareApplication`, and the
/// game's own fields come from `VideoGame`). Its languages are the
/// client's, English and German, whatever the page's; no rating or review
/// is claimed, since there are none to show.
pub fn software(cx: &Context<'_>) -> Value {
    let origin = cx.origin;
    let mut app = json!({
        "@context": "https://schema.org",
        "@type": ["VideoGame", "SoftwareApplication"],
        "name": "Baylee",
        "applicationCategory": "GameApplication",
        "applicationSubCategory": "Card game",
        "genre": ["Card game", "Collectible card game", "Strategy"],
        "gamePlatform": ["Windows", "macOS", "Linux"],
        "operatingSystem": "Windows, macOS, Linux",
        "playMode": ["https://schema.org/SinglePlayer", "https://schema.org/MultiPlayer"],
        "numberOfPlayers": {"@type": "QuantitativeValue", "minValue": 1, "maxValue": 8},
        "url": format!("{origin}{}", Page::Download.path(cx.lang)),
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
        app["downloadUrl"] = json!(release.page);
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
    let kind = kind_name(lang, file.kind);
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
fn install(lang: Lang) -> impl IntoView + use<> {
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
                        <div class="about-arch-head install-card-head install-card-sub">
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
                            <li>{plain(words::install_mac(lang))}</li>
                            <li>{plain(words::install_linux(lang))}</li>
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

/// The systems of the page, in the order of the menu: the mark, the name,
/// what it needs, its two architectures and the steps of a first start.
type System = (
    &'static str,
    solid::Mark,
    fn(Lang) -> &'static str,
    [Platform; 2],
    [AnyView; 3],
);

fn systems(lang: Lang) -> [System; 3] {
    [
        (
            "Windows",
            solid::WINDOWS,
            words::dl_os_windows,
            [Platform::WindowsX64, Platform::WindowsArm64],
            [
                words::dl_howto_windows_1(lang).into_any(),
                plain(words::dl_howto_windows_2(lang)),
                words::dl_howto_windows_3(lang).into_any(),
            ],
        ),
        (
            "macOS",
            solid::APPLE,
            words::dl_os_mac,
            [Platform::MacArm64, Platform::MacX64],
            [
                plain(words::dl_howto_mac_1(lang)),
                plain(words::dl_howto_mac_2(lang)),
                plain(words::dl_howto_mac_3(lang)),
            ],
        ),
        (
            "Linux",
            solid::LINUX,
            words::dl_os_linux,
            [Platform::LinuxX64, Platform::LinuxArm64],
            [
                plain(words::dl_howto_linux_1(lang)),
                plain(words::dl_howto_linux_2(lang)),
                plain(words::dl_howto_linux_3(lang)),
            ],
        ),
    ]
}

/// One architecture of a system: its files (installer, package, archive).
fn arch_block(
    cx: &Context<'_>,
    release: &Release,
    platform: Platform,
) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let files = release.for_platform(platform);
    if files.is_empty() {
        return None;
    }
    let yours = cx.machine.platform == Some(platform);
    let mark = yours.then(|| view! { <span class="mine-tag">{words::dl_yours(lang)}</span> });
    let level = cpu_level(platform)
        .map(|level| view! { <span class="dl-level" translate="no">{level}</span> });
    let rows = files
        .into_iter()
        .map(|file| file_row(lang, file))
        .collect::<Vec<_>>();
    Some(view! {
        <div class="arch" id=platform.slug() class:mine=yours>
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
    let mut order = systems(lang);
    // the visitor's own system leads; the others keep the menu's order
    order.sort_by_key(|(_, _, _, platforms, _)| {
        cx.machine
            .platform
            .is_none_or(|mine| !platforms.contains(&mine))
    });
    let cards = order
        .into_iter()
        .map(|(name, mark, needs, platforms, steps)| {
            let yours = cx
                .machine
                .platform
                .is_some_and(|mine| platforms.contains(&mine));
            let blocks = platforms
                .into_iter()
                .filter_map(|platform| arch_block(cx, release, platform))
                .collect::<Vec<_>>();
            let body = if blocks.is_empty() {
                view! { <p class="plat-none">{words::plat_none(lang)}</p> }.into_any()
            } else {
                view! { <div class="archs">{blocks}</div> }.into_any()
            };
            let steps = steps
                .into_iter()
                .map(|step| view! { <li>{step}</li> })
                .collect::<Vec<_>>();
            view! {
                <li class="plat glass reveal" class:mine=yours>
                    <h3 class="plat-name">
                        {solid::mark(mark, "os")}
                        <span translate="no">{name}</span>
                    </h3>
                    <p class="plat-sub">{needs(lang)}</p>
                    {body}
                    <div class="howto">
                        <h4>{words::dl_howto_title(lang)}</h4>
                        <ol>{steps}</ol>
                    </div>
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
                {soon(lang)}
            </div>
        </section>
    }
}

/// What has no download yet: said, so that nobody looks for it.
fn soon(lang: Lang) -> impl IntoView + use<> {
    view! {
        <div class="soon glass reveal">
            <h3>{words::dl_soon_title(lang)}</h3>
            <ul class="soon-list">
                <li>{icon(icons::SMARTPHONE)}<span translate="no">"Android"</span></li>
                <li>{icon(icons::SMARTPHONE)}<span translate="no">"iOS"</span></li>
                <li>{icon(icons::GLOBE)}<span>{words::dl_soon_web(lang)}</span></li>
            </ul>
            <p>{words::dl_soon_text(lang)}</p>
        </div>
    }
}

/// The systems the counts name, each with its two architectures.
const SYSTEMS: [(Os, &str, [Platform; 2]); 3] = [
    (
        Os::Windows,
        "Windows",
        [Platform::WindowsX64, Platform::WindowsArm64],
    ),
    (Os::Mac, "macOS", [Platform::MacArm64, Platform::MacX64]),
    (
        Os::Linux,
        "Linux",
        [Platform::LinuxX64, Platform::LinuxArm64],
    ),
];

/// An architecture's short name under its system in the counts.
fn arch_label(lang: Lang, platform: Platform) -> &'static str {
    match platform {
        Platform::WindowsX64 | Platform::LinuxX64 => "x64",
        Platform::WindowsArm64 | Platform::LinuxArm64 => "ARM64",
        Platform::MacArm64 => words::dl_count_apple(lang),
        Platform::MacX64 => "Intel",
    }
}

/// One row of the table per release: its downloads per system and
/// architecture, each system's together, the "other" files where any
/// release has them, and its total.
fn count_cells(lang: Lang, counts: &DownloadCounts, other: bool) -> impl IntoView + use<> {
    let systems = SYSTEMS
        .iter()
        .map(|(os, _, platforms)| {
            let archs = platforms
                .iter()
                .map(|platform| view! { <td class="num">{words::number(lang, counts.of(*platform))}</td> })
                .collect_view();
            view! { {archs}<td class="num dl-count-sum">{words::number(lang, counts.os(*os))}</td> }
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
    let systems = SYSTEMS
        .iter()
        .map(|(os, name, platforms)| {
            let archs = platforms
                .iter()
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
                        <th scope="rowgroup" translate="no">{*name}</th>
                        <td class="num">{number(newest.counts.os(*os))}</td>
                        <td class="num">{number(all.os(*os))}</td>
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
    let heads = SYSTEMS
        .iter()
        .map(|(_, name, _)| view! { <th scope="colgroup" colspan="3" translate="no">{*name}</th> })
        .collect_view();
    let archs = SYSTEMS
        .iter()
        .map(|(_, _, platforms)| {
            let names = platforms
                .iter()
                .map(|platform| view! { <th scope="col" class="num">{arch_label(lang, *platform)}</th> })
                .collect_view();
            view! { {names}<th scope="col" class="num">{words::dl_count_together(lang)}</th> }
        })
        .collect_view();
    let groups = SYSTEMS
        .iter()
        .map(|_| view! { <colgroup span="3"></colgroup> })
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
                    {count_cells(lang, &release.counts, other)}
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
                        {count_cells(lang, &all, other)}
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
    let mut meta = Meta::new(
        words::title_download(lang),
        words::desc_download(lang),
        "img/og.jpg",
    );
    meta.trail
        .push((words::nav_download(lang).to_owned(), Page::Download));
    meta.data.push(software(cx));
    let (first, all) = match &cx.data.release {
        Some(release) => {
            let missing = cx
                .machine
                .platform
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
        {install(lang)}
        {download_counts(cx)}
    }
    .into_any();
    (meta, body)
}
