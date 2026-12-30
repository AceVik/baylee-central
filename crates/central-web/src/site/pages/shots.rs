//! The recordings of the game, and every place on the start page and the
//! features page that shows one.
//!
//! A place names what may stand there, best first, and shows the first one
//! the build has. The files come from a Baylee checkout (`cargo xtask site`
//! with `BAYLEE_SRC`: `web/site/img/shot-<name>.{avif,webp}` at 1200 × 703
//! and `shot-<name>-640.*` at 640 × 375) and never enter this repository.
//! So a new picture needs its files under the name a place asks for, and its
//! alt text (`shot-…-alt`); nothing else here changes, unless it begins or
//! ceases to show card images (`cards`).
//!
//! The rules hold for every place alike: the WebP is the poster, the AVIF
//! may be a loop and is offered only to a reader who has not asked for less
//! motion ([`LOOP_MEDIA`]), the box is held by width and height, a picture
//! below the first screen is fetched once it comes near, the
//! one on it stands still at once and moves later ([`Shot::first`]), and
//! one that shows card images has their credit beside it, whole, at one scale and with
//! nothing of ours on it (Baylee's `baylee:docs/legal.md` §3).

use leptos::prelude::*;

use crate::site::Assets;
use crate::words::{self, Lang};

/// One recording.
#[derive(Debug)]
pub struct Shot {
    /// Its files' name between `shot-` and the width.
    pub name: &'static str,
    /// Its AVIF's name where that is another: `<name>-still`, for a place
    /// that shows a loop's still to everyone.
    pub still: Option<&'static str>,
    /// What it shows.
    pub alt: fn(Lang) -> &'static str,
    /// Whether card images are in it, which need their credit beside them.
    pub cards: bool,
    /// What a reader has to know beside the picture, if anything.
    pub note: Option<fn(Lang) -> &'static str>,
}

/// What may stand at a place, best first.
pub type Place = &'static [&'static Shot];

/// A table of four in a Commander game.
pub const TABLE: Shot = shot("hero", words::hero_shot_alt, true);
/// Combat at the table.
pub const COMBAT: Shot = shot("combat", words::shot_combat_alt, true);
/// A duel against the house AI, as a loop.
pub const DUEL: Shot = shot("table-duel", words::shot_duel_alt, true);
/// The same duel, standing still for everyone.
pub const DUEL_STILL: Shot = Shot {
    still: Some("table-duel-still"),
    ..shot("table-duel", words::shot_duel_alt, true)
};
/// The duel with the game log open.
pub const LOG: Shot = shot("game-log", words::shot_log_alt, true);
/// Four seats around the battlefield.
pub const RING: Shot = shot("table-ring", words::shot_ring_alt, true);
/// The deck builder.
pub const DECK_BUILDER: Shot = shot("deck-builder", words::shot_builder_alt, true);
/// Sleeves and playmats, in designs made for the recording.
pub const SLEEVES: Shot = Shot {
    note: Some(words::shot_sleeves_note),
    ..shot("sleeves-playmats", words::new_cosmetics_alt, false)
};
/// The Adventure world.
pub const ADVENTURE: Shot = shot("adventure", words::new_adventure_alt, false);
/// The players lined up before a game.
pub const ENTRANCE: Shot = shot("table-entrance", words::new_table_alt, true);

const fn shot(name: &'static str, alt: fn(Lang) -> &'static str, cards: bool) -> Shot {
    Shot {
        name,
        still: None,
        alt,
        cards,
        note: None,
    }
}

/// The start page's first screen.
pub const HERO: Place = &[&TABLE, &DUEL_STILL];

/// A picture of the start page's gallery: what may stand there, each with
/// its caption.
pub type Framed = &'static [(&'static Shot, fn(Lang) -> Vec<words::Piece>)];

/// The start page's gallery, "Inside the game".
pub const GALLERY: [Framed; 4] = [
    &[(&COMBAT, words::shot_combat), (&DUEL, words::shot_duel)],
    &[(&ADVENTURE, words::shot_adventure), (&LOG, words::shot_log)],
    &[(&RING, words::shot_ring)],
    &[(&DECK_BUILDER, words::shot_builder)],
];

/// The features page: which recordings stand under a part's heading, by
/// the part's anchor. Where none is made yet the part keeps its painting
/// (`guide::figure_of`) or its words alone.
#[must_use]
pub fn features(part: &str) -> &'static [Place] {
    match part {
        "table" => &[&[&COMBAT, &DUEL], &[&ENTRANCE], &[&SLEEVES]],
        "rules" => &[&[&LOG]],
        "decks" => &[&[&DECK_BUILDER]],
        _ => &[],
    }
}

/// The media condition every recording's AVIF is offered under: it may
/// move. A reader who has asked for less motion gets the WebP poster.
pub const LOOP_MEDIA: &str = "(prefers-reduced-motion: no-preference)";

impl Shot {
    /// The address's name of its still at `width`, 640 or 1200.
    #[must_use]
    pub fn poster(&self, width: u32) -> String {
        format!("media/shot-{}-{width}.webp", self.name)
    }

    /// The address's name of its AVIF at `width`.
    #[must_use]
    pub fn avif(&self, width: u32) -> String {
        format!(
            "media/shot-{}-{width}.avif",
            self.still.unwrap_or(self.name)
        )
    }

    /// Whether the build has its poster at both widths.
    #[must_use]
    pub fn made(&self, assets: &Assets) -> bool {
        [640, 1200]
            .iter()
            .all(|width| assets.has(&self.poster(*width)))
    }

    /// The picture of the first screen: its still at once and before the
    /// rest, so that it waits for neither a script nor the recording. The
    /// still is Baylee's poster, before it an AVIF still
    /// (`shot-<name>-still`) where the build has one. The recording, several
    /// times its size, is named for `home.js`, which asks for it once the
    /// page has loaded.
    pub fn first(&self, assets: &Assets, lang: Lang, sizes: &'static str) -> impl IntoView + use<> {
        let both = |file: &dyn Fn(u32) -> String| {
            let made = [640, 1200].iter().all(|width| assets.has(&file(*width)));
            made.then(|| {
                format!(
                    "{} 640w, {} 1200w",
                    assets.url(&file(640)),
                    assets.url(&file(1200))
                )
            })
        };
        let name = self.name;
        let still = both(&|width| format!("media/shot-{name}-still-{width}.avif"));
        let moving = both(&|width| self.avif(width)).filter(|_| self.still.is_none());
        view! {
            <picture data-movings=moving data-sizes=sizes>
                {still.map(|set| view! { <source type="image/avif" srcset=set sizes=sizes /> })}
                <img
                    src=assets.url(&self.poster(1200))
                    srcset=both(&|width| self.poster(width))
                    sizes=sizes
                    width="1200"
                    height="703"
                    alt=(self.alt)(lang)
                    fetchpriority="high"
                />
            </picture>
        }
    }

    /// The picture further down: the AVIF at both widths where the build has
    /// them, then the poster at both.
    pub fn picture(
        &self,
        assets: &Assets,
        lang: Lang,
        sizes: &'static str,
        class: Option<&'static str>,
    ) -> impl IntoView + use<> {
        let set = |file: &dyn Fn(u32) -> String| {
            format!(
                "{} 640w, {} 1200w",
                assets.url(&file(640)),
                assets.url(&file(1200))
            )
        };
        let moving = [640, 1200]
            .iter()
            .all(|width| assets.has(&self.avif(*width)));
        // a still of its own is offered whatever motion a reader asked for
        let offered = moving.then(|| set(&|width| self.avif(width)));
        let avif = offered.map(|set| {
            let media = self.still.is_none().then_some(LOOP_MEDIA);
            view! { <source type="image/avif" media=media srcset=set sizes=sizes /> }
        });
        view! {
            <picture class=class>
                {avif}
                <img
                    src=assets.url(&self.poster(1200))
                    srcset=set(&|width| self.poster(width))
                    sizes=sizes
                    width="1200"
                    height="703"
                    alt=(self.alt)(lang)
                    loading="lazy"
                    decoding="async"
                />
            </picture>
        }
    }
}

/// What stands at `place` in this build, if anything does.
#[must_use]
pub fn at(place: Place, assets: &Assets) -> Option<&'static Shot> {
    place.iter().copied().find(|shot| shot.made(assets))
}
