//! Reusable avatar disc paired with the player's highest current-season
//! ranked border, rendered via `badges.js` (WebGL2 shader + 2D fallback) and
//! matching Baylee's exact tier cutout scale ratios.

use std::collections::BTreeMap;

use central_api::picture::PictureKey;
use central_api::ranked::ai::AiKind;
use central_api::ranked::{League, Rank};
use leptos::prelude::*;

use super::super::central;
use super::super::chat::glyph::{self, glyph};
use super::super::chat::model::{hue, initials};
use super::super::picture;
use super::super::session;
use super::ai_badge::{kind_glyph, kind_key};

/// Pixel size presets for ranked avatar discs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarSize {
    /// Small avatar (`48px`, a leaderboard's row).
    Small,
    /// Medium avatar (`64px`, player preview overlay, a leaderboard's first
    /// three).
    Medium,
    /// Large avatar (`96px`, overview / profile / public player).
    Large,
}

impl AvatarSize {
    const fn px(self) -> u32 {
        match self {
            Self::Small => 48,
            Self::Medium => 64,
            Self::Large => 96,
        }
    }

    const fn class(self) -> &'static str {
        match self {
            Self::Small => "rank-avatar rank-avatar-sm",
            Self::Medium => "rank-avatar rank-avatar-md",
            Self::Large => "rank-avatar rank-avatar-lg",
        }
    }
}

/// Reactive map of peer tags to their highest current-season player rank,
/// shared via Leptos context (`provide` + `read`) just like [`picture::Keys`].
#[derive(Clone, Copy)]
pub struct Ranks(RwSignal<BTreeMap<u32, Option<Rank>>>);

impl Ranks {
    /// Provides an empty [`Ranks`] map in the current reactive scope.
    pub fn provide() -> Self {
        let ranks = Self(RwSignal::new(BTreeMap::new()));
        provide_context(ranks);
        ranks
    }

    /// Queries Baylee Central for the highest current-season ranks of `tags`.
    pub fn read(self, mut tags: Vec<u32>) {
        tags.sort_unstable();
        tags.dedup();
        tags.truncate(central_api::picture::MAX_PICTURE_TAGS);
        if tags.is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(list) = central::social_ranks(tags).await {
                self.0.update(|held| {
                    for entry in list {
                        held.insert(entry.tag, Some(entry.rank));
                    }
                });
            }
        });
    }
}

/// Reads a peer's cached highest current-season rank from context, if loaded.
#[must_use]
pub fn rank_of(tag: u32) -> Option<Rank> {
    use_context::<Ranks>().and_then(|ranks| ranks.0.with(|held| held.get(&tag).copied().flatten()))
}

/// CSS cutout scaling class matching `Baylee`'s `RankArt::portrait_scale()`.
#[must_use]
pub const fn rank_scale_class(rank: Option<&Rank>) -> &'static str {
    let Some(rank) = rank else {
        return "";
    };
    match rank.league {
        League::Paper | League::Wood => "rank-scale-p",
        League::Iron | League::Bronze | League::Silver => "rank-scale-i",
        League::Gold | League::Platinum | League::Diamond => "rank-scale-g",
        League::Master | League::Grandmaster | League::Champion => "rank-scale-m",
        League::Unranked => "rank-scale-u",
    }
}

/// Overlay `<canvas>` driven by `badges.js` for a ranked frame or badge.
pub fn rank_canvas(kind: &'static str, rank: Rank, deck: bool, px: u32) -> AnyView {
    let (tier, div, podium) = session::rank_parts(rank);
    let track = if deck { "1" } else { "0" };
    let cls = if kind == "frame" {
        "rank-frame-overlay"
    } else {
        "rank-badge-canvas"
    };
    view! {
        <canvas
            class=cls
            width=px
            height=px
            aria-hidden="true"
            data-rank-kind=kind
            data-rank-tier=tier.to_string()
            data-rank-div=div.to_string()
            data-rank-podium=podium.to_string()
            data-rank-track=track
        ></canvas>
    }
    .into_any()
}

/// The picture of every AI account: no person's initials, but the mark an AI
/// has everywhere, framed as anybody's.
pub fn ai_avatar(seed: &str, rank: Option<Rank>, size: AvatarSize) -> AnyView {
    framed(
        glyph(glyph::BOT),
        "rank-avatar-plate is-ai",
        seed,
        rank,
        size,
    )
}

/// An AI account's mark by its kind, as the game client's lists draw it: a
/// robot for the house AI, sparks for a language model, a chip for a net.
pub fn ai_disc(kind: AiKind, rank: Rank, size: AvatarSize) -> AnyView {
    let mark = view! {
        <span class="ai-disc" data-kind=kind_key(kind)>{glyph(kind_glyph(kind))}</span>
    };
    framed(
        mark.into_any(),
        "rank-avatar-plate is-ai",
        "",
        Some(rank),
        size,
    )
}

/// What a page knows of somebody's picture that it asks for after the rows
/// stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Not answered yet: the disc keeps its colour alone, so no initials
    /// flash before a picture.
    Asked,
    /// There is none to show: the initials stand.
    Absent,
    /// The picture's key, and whether it moves.
    Shown(PictureKey, bool),
}

/// The avatar of somebody whose picture arrives after the page stands. The
/// disc and its frame are drawn once; `face` changes what is on the disc.
pub fn asked_avatar(
    display_name: String,
    seed: &str,
    face: impl Fn() -> Face + Send + 'static,
    rank: Rank,
    size: AvatarSize,
) -> AnyView {
    let content = move || match face() {
        Face::Asked => None,
        Face::Absent => Some(monogram(&display_name)),
        // hidden from a reader, as the name stands beside it: no words of its own
        Face::Shown(key, moving) => Some(picture::face(&key, moving, String::new()).into_any()),
    };
    framed(
        content.into_any(),
        "rank-avatar-plate",
        seed,
        Some(rank),
        size,
    )
}

fn monogram(display_name: &str) -> AnyView {
    view! { <span class="rank-avatar-initials">{initials(display_name)}</span> }.into_any()
}

/// Avatar disc (`picture` or monogram initials) framed with `rank`'s shader
/// border.
pub fn rank_avatar(
    display_name: String,
    seed: &str,
    picture_key: Option<(PictureKey, bool)>,
    rank: Option<Rank>,
    size: AvatarSize,
) -> AnyView {
    let content: AnyView = match picture_key {
        Some((key, moving)) => picture::face(&key, moving, display_name).into_any(),
        None => monogram(&display_name),
    };
    framed(content, "rank-avatar-plate", seed, rank, size)
}

fn framed(
    content: AnyView,
    plate: &'static str,
    seed: &str,
    rank: Option<Rank>,
    size: AvatarSize,
) -> AnyView {
    let px = size.px();
    let scale = rank_scale_class(rank.as_ref());
    let outer_class = if scale.is_empty() {
        size.class().to_owned()
    } else {
        format!("{} has-rank {scale}", size.class())
    };
    let overlay = rank.map(|r| rank_canvas("frame", r, false, px));
    view! {
        <span class=outer_class aria-hidden="true">
            <span class=plate data-hue=hue(seed).to_string()>
                {content}
            </span>
            {overlay}
        </span>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An AI's picture is the mark of an AI and holds no letter of its name.
    #[test]
    fn an_ais_picture_is_no_persons() {
        let owner = Owner::new();
        let html = owner.with(|| ai_avatar("Mira-Quell#1a2b", None, AvatarSize::Small).to_html());
        assert!(html.contains("rank-avatar-plate is-ai") && html.contains("<svg"));
        assert!(!html.contains("rank-avatar-initials"));
    }
}
