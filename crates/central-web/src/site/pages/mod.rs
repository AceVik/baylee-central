//! Every page: its head (`Meta`) and its body.

use leptos::prelude::*;

use super::pictures::{self, Picture, When};
use super::shell::{self, Meta};
use super::{Context, Page};

mod account;
mod authorize;
mod authorize_page;
mod changelog;
mod donate;
mod download;
mod errors;
pub(crate) mod guide;
mod home;
mod info;
mod invite;
mod legal;
mod player;
mod ranked;
mod security;
pub mod shots;

/// The document for `page`.
pub fn document(page: Page, cx: &Context<'_>) -> impl IntoView + use<> {
    let (meta, body) = match page {
        Page::Home => home::page(cx),
        Page::Download => download::page(cx),
        Page::Gateways => info::gateways(cx),
        Page::Ranked => ranked::page(cx),
        Page::Commander => guide::page(cx, &guide::COMMANDER),
        Page::PlayVsAi => guide::page(cx, &guide::PLAY_VS_AI),
        Page::Formats => guide::page(cx, &guide::FORMATS),
        Page::Rules => guide::page(cx, &guide::RULES),
        Page::DeckBuilder => guide::page(cx, &guide::DECK_BUILDER),
        Page::Cards => guide::page(cx, &guide::CARDS),
        Page::Linux => guide::page(cx, &guide::LINUX),
        Page::Standard => guide::page(cx, &guide::STANDARD),
        Page::Highlander => guide::page(cx, &guide::HIGHLANDER),
        Page::Minigames => guide::page(cx, &guide::MODES),
        Page::Technology => guide::page(cx, &guide::TECHNOLOGY),
        Page::Features => guide::page(cx, &guide::FEATURES),
        Page::Changelog => changelog::page(cx),
        Page::Faq => info::faq(cx),
        Page::Security => security::page(cx),
        Page::Contact => info::contact(cx),
        Page::Donate => donate::page(cx),
        Page::Impressum => legal::impressum(cx),
        Page::Privacy => legal::privacy(cx),
        Page::Terms => legal::terms(cx),
        Page::FanContent => legal::fan_content(cx),
        Page::SignIn => account::sign_in(cx),
        Page::Register => account::register(cx),
        Page::Reset => account::reset(cx),
        Page::Account(section) => account::area(cx, section),
        Page::Player => player::page(cx),
        Page::Invite => invite::page(cx),
        Page::Authorize => authorize::page(cx),
        Page::AuthorizePage => authorize_page::page(cx),
        Page::NotFound => errors::not_found(cx),
        Page::Gone => errors::gone(cx),
        Page::Offline => errors::offline(cx),
    };
    shell::document(page, cx, &meta, body)
}

/// A page's head and body.
pub type Built = (Meta, AnyView);

/// A section's heading block: a small eyebrow above the title.
pub fn section_head(eyebrow: &str, title: &str, id: &str) -> impl IntoView + use<> {
    view! {
        <p class="eyebrow">{eyebrow.to_owned()}</p>
        <h2 id=id.to_owned()>{title.to_owned()}</h2>
    }
}

/// A painting of Baylee's own on a page (`docs/website/assets-sunlight.md`, "Game
/// art on the website") and what it shows. Paintings, never card art: no
/// credit is owed beside them.
pub struct Art {
    /// Its files.
    pub picture: &'static Picture,
    /// What the painting shows.
    pub alt: fn(crate::words::Lang) -> &'static str,
}

/// The lobby: the tavern.
pub const TAVERN: Art = Art {
    picture: &pictures::TAVERN,
    alt: crate::words::art_tavern_alt,
};

/// A player's profile, a picture of the running client without a card in it.
pub const BOOK: Art = Art {
    picture: &pictures::BOOK,
    alt: crate::words::art_book_alt,
};

/// Sonnenhain, the Adventure world's first village.
pub const SONNENHAIN: Art = Art {
    picture: &pictures::SONNENHAIN,
    alt: crate::words::art_sonnenhain_alt,
};

/// The Tower, from its run's lobby scene.
pub const TOWER: Art = Art {
    picture: &pictures::TOWER,
    alt: crate::words::art_tower_alt,
};

/// The stone table ranked games are played at.
pub const COLOSSEUM: Art = Art {
    picture: &pictures::COLOSSEUM,
    alt: crate::words::art_colosseum_alt,
};

/// A painting as a picture, at the width `sizes` says it is drawn at;
/// fetched once it comes near.
pub fn art_picture(
    assets: &super::Assets,
    lang: crate::words::Lang,
    art: &Art,
    sizes: &'static str,
    class: &'static str,
) -> impl IntoView + use<> {
    art.picture
        .view(assets, sizes, (class, None), (art.alt)(lang), When::Near)
}
