//! Signing in, registering and the signed-in area: the server renders the
//! frame, the headings and the navigation; the islands do the rest in the
//! browser, where the session and the crypto are.

use leptos::prelude::*;

use super::Built;
use crate::data::Section;
use crate::islands::{Account, Administration, Messenger};
use crate::rich::icon;
use crate::site::icons;
use crate::site::shell::Meta;
use crate::site::{Context, Page};
use crate::words::{self, Lang};

/// One of the three forms at its own address. The form is a dialog every
/// page carries (`shell::auth_dialogs`), so its address shows the start page
/// with that dialog standing open over it (`boot.js` opens the one the
/// document names in `data-auth`). The head is the form's own: its title and
/// its lead, and none of the start page's structured data, because these
/// addresses are in no index.
fn over_start(cx: &Context<'_>, title: &'static str, lead: &'static str) -> Built {
    let (_, body) = super::home::page(cx);
    let mut meta = Meta::new(format!("{title} – Baylee"), lead, "img/og.jpg");
    meta.islands = true;
    (meta, body)
}

pub fn sign_in(cx: &Context<'_>) -> Built {
    over_start(
        cx,
        words::signin_title(cx.lang),
        words::signin_lead(cx.lang),
    )
}

pub fn register(cx: &Context<'_>) -> Built {
    over_start(
        cx,
        words::register_title(cx.lang),
        words::register_lead(cx.lang),
    )
}

/// A new password with an administrator's reset code
/// (`docs/accounts/account-reset.md`): reached by its link from the sign-in form and
/// from the reset mail, in no navigation and no sitemap.
pub fn reset(cx: &Context<'_>) -> Built {
    over_start(cx, words::reset_title(cx.lang), words::reset_lead(cx.lang))
}

/// A section's title and its icon.
fn section_name(lang: Lang, section: Section) -> (&'static str, &'static str) {
    match section {
        Section::Home => (words::account_home(lang), icons::HOUSE),
        Section::Chat => (words::account_chat(lang), icons::MESSAGE_CIRCLE),
        Section::Contacts => (words::account_contacts(lang), icons::USERS),
        Section::Profile => (words::account_profile(lang), icons::USER),
        Section::Security => (words::account_security(lang), icons::SHIELD),
        Section::Privacy => (words::account_privacy(lang), icons::FILE_TEXT),
        Section::Gateways => (words::account_gateways(lang), icons::SERVER),
        Section::Notifications => (words::push_title(lang), icons::BELL),
        Section::Admin => (words::admin_reset_title(lang), icons::KEY_ROUND),
        Section::AdminOverview => (words::account_admin(lang), icons::LAYOUT_DASHBOARD),
        Section::AdminUsers => (words::admin_accounts(lang), icons::USERS),
        Section::AdminUser(_) => (words::admin_account(lang), icons::USER),
        Section::AdminGames => (words::admin_games_title(lang), icons::SWORDS),
        Section::AdminStats => (words::admin_stats_title(lang), icons::CHART_COLUMN),
        Section::AdminGateways => (words::gw_title(lang), icons::SERVER),
        Section::AdminAudit => (words::admin_audit(lang), icons::HISTORY),
        Section::AdminLegacy => (words::admin_legacy(lang), icons::FILE_ARCHIVE),
        Section::AdminAi => (words::admin_ai_title(lang), icons::BOT),
        Section::AdminAiPlayer(_) => (words::ai_one(lang), icons::BOT),
        Section::AdminAssistant => (words::admin_assistant_title(lang), icons::SPARKLES),
        Section::AdminPictures => (words::admin_pictures_title(lang), icons::FLAG),
        Section::Feedback => (words::fb_title(lang), icons::BUG),
        Section::FeedbackTokens => (words::rt_title(lang), icons::TICKET),
        Section::Report => (words::fb_report_title(lang), icons::FILE_TEXT),
    }
}

/// What the overview shows besides the account itself, the same for
/// everyone and so rendered here: where to go on playing (the start page's
/// download for the visitor's machine, and the gateways), and every part of
/// the account as a tile.
fn home_extras(cx: &Context<'_>) -> impl IntoView + use<> {
    let lang = cx.lang;
    let tiles = [
        (Section::Profile, words::account_profile_lead(lang)),
        (Section::Security, words::account_security_lead(lang)),
        (Section::Privacy, words::account_privacy_lead(lang)),
        (Section::Notifications, words::account_push_lead(lang)),
        (Section::Chat, words::account_chat_lead(lang)),
        (Section::Gateways, words::account_gateways_lead(lang)),
    ]
    .map(|(item, lead)| {
        let (name, glyph) = section_name(lang, item);
        view! {
            <li>
                <a class="tile card" href=Page::Account(item).path(lang)>
                    <span class="tile-sign" aria-hidden="true">{icon(glyph)}</span>
                    <span class="tile-text">
                        <span class="tile-name">{name}</span>
                        <span class="tile-lead">{lead}</span>
                    </span>
                </a>
            </li>
        }
    });
    view! {
        <section class="card play-card acc-play" aria-labelledby="play-title">
            <div class="play-text">
                <h2 id="play-title">{words::account_play_title(lang)}</h2>
                <p>{words::account_play_lead(lang)}</p>
                <p class="actions">
                    <a class="button button-ghost" href=Page::Gateways.path(lang)>
                        {icon(icons::SERVER)}
                        <span>{words::nav_gateways(lang)}</span>
                    </a>
                    <a class="button button-ghost" href=Page::Account(Section::Gateways).path(lang)>
                        {icon(icons::KEY_ROUND)}
                        <span>{words::account_gateways(lang)}</span>
                    </a>
                </p>
            </div>
            {super::download::download_block(cx, false)}
        </section>
        <ul class="tiles">{tiles}</ul>
    }
}

/// One link of the sidebar: where it leads, its words, its icon, and whether
/// the page shown is it (`page`) or under it (`true`).
struct NavLink {
    href: String,
    name: &'static str,
    glyph: &'static str,
    here: Option<&'static str>,
}

/// A rubric of the sidebar: its name, where it has one, and its links.
struct NavGroup {
    name: Option<&'static str>,
    links: Vec<NavLink>,
}

/// The account's own rubrics: the account itself, social playing
/// (chat/contacts), and gateways/operations. The administration is not
/// among them: the overview leads an administrator to it.
fn account_groups(lang: Lang, section: Section) -> Vec<NavGroup> {
    let link = |item: Section| {
        let (name, glyph) = section_name(lang, item);
        let here = item == section || (item == Section::Chat && section == Section::Contacts);
        NavLink {
            href: Page::Account(item).path(lang),
            name,
            glyph,
            here: here.then_some("page"),
        }
    };
    let group = |name: &'static str, items: &[Section]| NavGroup {
        name: Some(name),
        links: items.iter().copied().map(link).collect(),
    };
    vec![
        group(
            words::account_group_account(lang),
            &[
                Section::Home,
                Section::Profile,
                Section::Security,
                Section::Privacy,
                Section::Notifications,
            ],
        ),
        group(words::account_play_title(lang), &[Section::Chat]),
        group(words::account_nav_ops(lang), &[Section::Gateways]),
    ]
}

/// The administration's rubrics, which an administrator sees on its pages
/// in place of the account's: the way back to the account, then every page
/// of the administration by what it is for. A page under a list (one
/// account, one AI player, one report) marks its list.
fn admin_groups(lang: Lang, section: Section) -> Vec<NavGroup> {
    let link = |item: Section, name: &'static str| {
        let (_, glyph) = section_name(lang, item);
        let here = if item == section {
            Some("page")
        } else if (item == Section::AdminUsers && matches!(section, Section::AdminUser(_)))
            || (item == Section::AdminAi && matches!(section, Section::AdminAiPlayer(_)))
            || (item == Section::Feedback && section == Section::Report)
        {
            Some("true")
        } else {
            None
        };
        NavLink {
            href: Page::Account(item).path(lang),
            name,
            glyph,
            here,
        }
    };
    let group = |name: &'static str, links: Vec<NavLink>| NavGroup {
        name: Some(name),
        links,
    };
    vec![
        NavGroup {
            name: None,
            links: vec![NavLink {
                href: Page::Account(Section::Home).path(lang),
                name: words::account_nav(lang),
                glyph: icons::ARROW_LEFT,
                here: None,
            }],
        },
        group(
            words::account_admin(lang),
            vec![
                link(Section::AdminOverview, words::account_home(lang)),
                link(Section::AdminStats, words::admin_stats_title(lang)),
                link(Section::AdminAudit, words::admin_audit(lang)),
            ],
        ),
        group(
            words::admin_nav_people(lang),
            vec![
                link(Section::AdminUsers, words::admin_accounts(lang)),
                link(Section::AdminGames, words::admin_games_title(lang)),
                link(Section::Admin, words::admin_reset_title(lang)),
                link(Section::AdminLegacy, words::admin_legacy(lang)),
                link(Section::AdminPictures, words::admin_nav_pictures(lang)),
            ],
        ),
        group(
            words::admin_nav_services(lang),
            vec![
                link(Section::AdminGateways, words::gw_title(lang)),
                link(Section::AdminAi, words::admin_ai_title(lang)),
                link(Section::AdminAssistant, words::admin_assistant_title(lang)),
            ],
        ),
        group(
            words::admin_feedback(lang),
            vec![
                link(Section::Feedback, words::fb_reports(lang)),
                link(Section::FeedbackTokens, words::rt_title(lang)),
            ],
        ),
    ]
}

/// The rubrics of one set as the list's items. `set` is the set's class
/// where a page holds two (`frame-admin`, `frame-own`); the set's first
/// rubric is marked (`frame-lead`), since the other set may stand hidden
/// before it.
fn nav_groups(groups: Vec<NavGroup>, set: &'static str) -> impl IntoView + use<> {
    groups
        .into_iter()
        .enumerate()
        .map(|(at, group)| {
            let links = group
                .links
                .into_iter()
                .map(|link| {
                    view! {
                        <li>
                            <a href=link.href aria-current=link.here title=link.name data-tip=link.name>
                                {icon(link.glyph)}
                                <span class="frame-nav-label">{link.name}</span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            let head = group
                .name
                .map(|name| view! { <p class="frame-nav-head">{name}</p> });
            let lead = if at == 0 { " frame-lead" } else { "" };
            let class = if set.is_empty() {
                "frame-group acc-nav-group".to_owned()
            } else {
                format!("frame-group acc-nav-group {set}{lead}")
            };
            view! {
                <li class=class>
                    {head}
                    <ul>{links}</ul>
                </li>
            }
        })
        .collect_view()
}

/// The signed-in area's sidebar navigation in rubrics: the account's
/// (`account_groups`). A page of the administration holds the
/// administration's too (`admin_groups`), and the style sheet shows one set:
/// the administration's to an administrator (`html[data-admin]`, which the
/// island sets once Central said so and `boot.js` remembers for the next
/// page), the account's to anyone else, as on every other page of the area.
/// The server cannot tell which visitor it renders for.
fn nav_sidebar(lang: Lang, section: Section) -> impl IntoView + use<> {
    let own = account_groups(lang, section);
    let groups = if section.administration() {
        view! {
            {nav_groups(admin_groups(lang, section), "frame-admin")}
            {nav_groups(own, "frame-own")}
        }
        .into_any()
    } else {
        nav_groups(own, "").into_any()
    };
    let label = words::account_nav(lang);
    view! {
        <nav class="frame-nav" aria-label=label>
            <div class="frame-nav-bar">
                <button
                    type="button"
                    class="frame-nav-toggle"
                    data-nav-toggle=""
                    data-collapse=words::account_nav_collapse(lang)
                    data-expand=words::account_nav_expand(lang)
                    aria-expanded="true"
                    aria-controls="frame-nav-groups"
                    aria-label=words::account_nav_collapse(lang)
                    title=words::account_nav_collapse(lang)
                >
                    {icon(icons::PANEL_LEFT_CLOSE)}
                </button>
            </div>
            <ul class="frame-groups" id="frame-nav-groups">{groups}</ul>
            // shown by pwa.js where the browser offers to install the app
            <div class="install" data-install-box="" hidden>
                <button
                    type="button"
                    class="button"
                    data-install=""
                    data-pwa-install=""
                    title=words::pwa_install_tooltip(lang)
                    data-tip=words::pwa_install_tooltip(lang)
                >
                    {icon(icons::DOWNLOAD)}
                    <span>{words::install_app(lang)}</span>
                </button>
                <p class="small install-hint">{words::pwa_install_tooltip(lang)}</p>
            </div>
        </nav>
    }
}

/// The client's downloads under the administration's statistics: the same
/// counts as the download page's ([`super::download::download_tables`]),
/// read with the release list by the server and rendered by it, the table
/// per release open. Shown to an administrator alone, as the rubrics are
/// (`.admin-only`, `html[data-admin]`); the figures are public anyway.
fn admin_downloads(cx: &Context<'_>) -> Option<impl IntoView + use<>> {
    let lang = cx.lang;
    let tables = super::download::download_tables(lang, cx.data.downloads.as_ref(), true)?;
    Some(view! {
        <section class="card admin-only admin-downloads" aria-labelledby="admin-downloads-title">
            <h2 id="admin-downloads-title">{words::dl_count_title(lang)}</h2>
            <p class="meta">{words::dl_count_hint(lang)}</p>
            {tables}
        </section>
    })
}

/// Renders the signed-in account area (`/{lang}/account/*`) with sidebar
/// navigation and the active Leptos island.
pub fn area(cx: &Context<'_>, section: Section) -> Built {
    let lang = cx.lang;
    let (title, _) = section_name(lang, section);
    let mut meta = Meta::new(
        format!("{title} – Baylee"),
        words::account_lead(lang),
        "img/og.jpg",
    );
    meta.islands = true;
    let extras = match section {
        Section::Home => Some(home_extras(cx).into_any()),
        Section::AdminStats => admin_downloads(cx).map(IntoAny::into_any),
        _ => None,
    };
    let worker = cx.assets.url("crypto-worker.js");
    let messenger = matches!(section, Section::Chat | Section::Contacts);
    // the administration's pages have an island of their own, in a module
    // of their own (`shell::islands_script`)
    let island = if messenger {
        view! { <Messenger lang=lang section=section worker=worker /> }.into_any()
    } else if section.administration() {
        view! { <Administration lang=lang section=section worker=worker /> }.into_any()
    } else {
        view! { <Account lang=lang section=section worker=worker /> }.into_any()
    };
    let body = view! {
        <div class="frame" class:frame-messenger=messenger>
            {nav_sidebar(lang, section)}
            <div class="frame-main">
                <header class="frame-head" class:visually-hidden=messenger>
                    <p class="eyebrow">{words::acct_eyebrow(lang)}</p>
                    <h1>{title}</h1>
                </header>
                {island}
                {extras}
            </div>
        </div>
    }
    .into_any();
    (meta, body)
}
