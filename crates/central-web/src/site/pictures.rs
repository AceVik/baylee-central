//! The site's own pictures, as `cargo xtask pictures` makes them from
//! `pictures.json`: AVIF at a constant quality in several widths, the browser
//! taking the one it can show, and one WebP for a browser without AVIF
//! (`docs/website-design.md` §"Pictures"). `tests/pictures.rs` holds these
//! lists against that file and against the files themselves.

use leptos::prelude::*;

use super::Assets;

/// A picture's files `img/<name>-<width>.avif` and `img/<name>-<fallback>.webp`.
pub struct Picture {
    /// The files' name before the width.
    pub name: &'static str,
    /// The AVIF widths, smallest first.
    pub widths: &'static [u32],
    /// The WebP's width.
    pub fallback: u32,
    /// The size the page's layout knows it by: the largest file's.
    pub size: (u32, u32),
}

/// When a picture is fetched.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// The page's largest paint: at once, before the rest.
    First,
    /// With the page, after what matters more.
    Page,
    /// Once it comes near.
    Near,
}

/// Baylee's world: the start page's sky, and quiet behind every other page.
pub const WORLD: Picture = Picture {
    name: "world",
    widths: &[480, 828, 1200, 1600],
    fallback: 960,
    size: (1600, 900),
};

/// The world behind every other page, faint: the smaller files are enough.
pub const QUIET_WORLD: Picture = Picture {
    widths: &[480, 828],
    ..WORLD
};

/// The wordmark with the cat, transparent.
pub const LOGO: Picture = Picture {
    name: "logo",
    widths: &[480, 640, 960],
    fallback: 480,
    size: (960, 400),
};

/// Baylee on her cloud, transparent.
pub const CLOUD: Picture = Picture {
    name: "cloud",
    widths: &[300, 600],
    fallback: 600,
    size: (600, 400),
};

/// The lobby: the tavern, painted.
pub const TAVERN: Picture = Picture {
    name: "art-tavern",
    widths: &[480, 800, 1200],
    fallback: 800,
    size: (1200, 703),
};

/// A player's profile as a book, from the running client.
pub const BOOK: Picture = Picture {
    name: "profile-book",
    widths: &[480, 800, 1200],
    fallback: 800,
    size: (1200, 703),
};

/// Sonnenhain, the Adventure world's first village.
pub const SONNENHAIN: Picture = Picture {
    name: "art-sonnenhain",
    widths: &[480, 900],
    fallback: 900,
    size: (900, 300),
};

/// The Tower, from its run's lobby scene.
pub const TOWER: Picture = Picture {
    name: "art-tower",
    widths: &[480, 960, 1536],
    fallback: 960,
    size: (1536, 1024),
};

/// The stone table ranked games are played at.
pub const COLOSSEUM: Picture = Picture {
    name: "art-colosseum",
    widths: &[480, 960, 1536],
    fallback: 960,
    size: (1536, 1024),
};

/// Every picture, for the tests.
pub const ALL: [&Picture; 8] = [
    &WORLD,
    &LOGO,
    &CLOUD,
    &TAVERN,
    &BOOK,
    &SONNENHAIN,
    &TOWER,
    &COLOSSEUM,
];

impl Picture {
    /// The AVIF files with their widths, as `srcset` and a preload's
    /// `imagesrcset` say them.
    #[must_use]
    pub fn set(&self, assets: &Assets) -> String {
        self.widths
            .iter()
            .map(|width| {
                let file = assets.url(&format!("img/{}-{width}.avif", self.name));
                format!("{file} {width}w")
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The WebP's address.
    #[must_use]
    pub fn webp(&self, assets: &Assets) -> String {
        assets.url(&format!("img/{}-{}.webp", self.name, self.fallback))
    }

    /// The picture on a page: `sizes` is the width it is drawn at, `on` the
    /// class of the `picture` and of its `img`.
    #[must_use]
    pub fn view(
        &self,
        assets: &Assets,
        sizes: &'static str,
        on: (&'static str, Option<&'static str>),
        alt: &'static str,
        when: When,
    ) -> impl IntoView + use<> {
        let (width, height) = self.size;
        let class = (!on.0.is_empty()).then_some(on.0);
        view! {
            <picture class=class>
                <source type="image/avif" srcset=self.set(assets) sizes=sizes />
                <img
                    class=on.1
                    src=self.webp(assets)
                    width=width.to_string()
                    height=height.to_string()
                    alt=alt
                    loading=(when == When::Near).then_some("lazy")
                    decoding=(when != When::First).then_some("async")
                    fetchpriority=match when {
                        When::First => Some("high"),
                        When::Page => Some("low"),
                        When::Near => None,
                    }
                />
            </picture>
        }
    }
}
