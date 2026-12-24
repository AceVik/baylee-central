//! The words and symbols of ranks, metals and medals, and the invitation
//! dialog's own medal. The view of all awards is [`super::awards`].

pub mod bug_hunter;

use central_api::challenges::Tier;
use central_api::ranked::{League, Rank};
use central_api::social::{RECRUITER_THRESHOLDS, SocialBadge};
use leptos::prelude::*;

use crate::words::{self, Lang};

/// Human-readable localized name for a ranked [`League`].
#[must_use]
pub fn league_name(lang: Lang, league: League) -> &'static str {
    match league {
        League::Unranked => words::rank_league_unranked(lang),
        League::Paper => words::rank_league_paper(lang),
        League::Wood => words::rank_league_wood(lang),
        League::Iron => words::rank_league_iron(lang),
        League::Bronze => words::rank_league_bronze(lang),
        League::Silver => words::rank_league_silver(lang),
        League::Gold => words::rank_league_gold(lang),
        League::Platinum => words::rank_league_platinum(lang),
        League::Diamond => words::rank_league_diamond(lang),
        League::Master => words::rank_league_master(lang),
        League::Grandmaster => words::rank_league_grandmaster(lang),
        League::Champion => words::rank_league_champion(lang),
    }
}

/// Formats a [`Rank`] as e.g. `"Gold II"` or `"Champion #1"`.
#[must_use]
pub fn rank_title(lang: Lang, rank: Rank) -> String {
    let base = league_name(lang, rank.league);
    if rank.league == League::Champion
        && let Some(place) = rank.champion_place
    {
        return format!("{base} #{place}");
    }
    if let Some(div) = rank.division {
        let roman = match div {
            1 => "I",
            2 => "II",
            3 => "III",
            4 => "IV",
            _ => "",
        };
        if !roman.is_empty() {
            return format!("{base} {roman}");
        }
    }
    base.to_owned()
}

/// A metal's word; none is a medal still locked.
#[must_use]
pub fn tier_name(lang: Lang, tier: Option<Tier>) -> &'static str {
    match tier {
        None => words::badges_locked(lang),
        Some(Tier::Bronze) => words::badge_tier_bronze(lang),
        Some(Tier::Silver) => words::badge_tier_silver(lang),
        Some(Tier::Gold) => words::badge_tier_gold(lang),
        Some(Tier::Platinum) => words::badge_tier_platinum(lang),
        Some(Tier::Obsidian) => words::badge_tier_obsidian(lang),
    }
}

fn tier_num(tier: Option<Tier>) -> &'static str {
    match tier {
        None => "0",
        Some(Tier::Bronze) => "1",
        Some(Tier::Silver) => "2",
        Some(Tier::Gold) => "3",
        Some(Tier::Platinum) => "4",
        Some(Tier::Obsidian) => "5",
    }
}

/// A metal's name in the style sheet.
#[must_use]
pub const fn tier_slug(tier: Option<Tier>) -> &'static str {
    match tier {
        None => "locked",
        Some(Tier::Bronze) => "bronze",
        Some(Tier::Silver) => "silver",
        Some(Tier::Gold) => "gold",
        Some(Tier::Platinum) => "platinum",
        Some(Tier::Obsidian) => "obsidian",
    }
}

/// A format's name, the same in every language.
#[must_use]
pub const fn format_name(format: central_api::ranked::Format) -> &'static str {
    match format {
        central_api::ranked::Format::Standard => "Standard",
        central_api::ranked::Format::Highlander => "Highlander",
        central_api::ranked::Format::Commander => "Commander",
    }
}

/// A medal's symbol for `badges.js`.
pub struct Insignia {
    /// What it shows (`INSIGNIA_MOTIFS`).
    pub motif: &'static str,
    /// Its metal; none is a medal still ahead.
    pub tier: Option<Tier>,
    /// Its size in device-independent pixels.
    pub px: u32,
}

/// The canvas `badges.js` draws a medal in. Decoration: the name beside it
/// says what it is.
pub fn insignia(of: Insignia) -> AnyView {
    view! {
        <canvas
            class="rank-badge-canvas"
            width=of.px
            height=of.px
            aria-hidden="true"
            data-rank-kind="insignia"
            data-rank-motif=of.motif
            data-rank-tier=tier_num(of.tier)
        ></canvas>
    }
    .into_any()
}

/// The metal after `tier`.
#[must_use]
pub fn next_tier(tier: Option<Tier>) -> Option<Tier> {
    match tier {
        None => Tier::ALL.first().copied(),
        Some(tier) => Tier::ALL.into_iter().find(|next| *next > tier),
    }
}

/// Ingress-inspired tiered medal banner shown inside the Invite Friends modal.
pub fn recruiter_medal_banner(lang: Lang, badge: &SocialBadge) -> AnyView {
    let tier = badge.tier;
    let tier_label = tier_name(lang, tier);
    let count_str = badge.count.to_string();
    let status_text = match (badge.next, next_tier(tier)) {
        (Some(target), Some(upcoming)) => words::invite_badge_next(
            lang,
            &count_str,
            &target.to_string(),
            tier_name(lang, Some(upcoming)),
        ),
        _ => words::invite_badge_max(lang, &count_str),
    };
    let bar = match badge.next {
        Some(target) if target > 0 => (
            "badge-bar invite-medal-bar",
            badge.count.min(target).to_string(),
            target.to_string(),
        ),
        _ => (
            "badge-bar invite-medal-bar is-max",
            "1".to_owned(),
            "1".to_owned(),
        ),
    };
    let pips: Vec<AnyView> = RECRUITER_THRESHOLDS
        .into_iter()
        .zip(Tier::ALL)
        .map(|(threshold, step_tier)| {
            let earned = badge.count >= threshold;
            let current = tier == Some(step_tier);
            let pip_label = format!("{}: {threshold}", tier_name(lang, Some(step_tier)));
            view! {
                <span
                    class="invite-medal-pip"
                    data-tier=tier_slug(Some(step_tier))
                    data-earned=earned.then_some("true")
                    data-current=current.then_some("true")
                    title=pip_label.clone()
                    aria-label=pip_label
                    translate="no"
                >
                    {threshold}
                </span>
            }
            .into_any()
        })
        .collect();

    view! {
        <section
            class="invite-medal-banner"
            data-tier=tier_slug(tier)
            aria-label=words::invite_badge_title(lang)
        >
            <div class="invite-medal-art">
                {insignia(Insignia { motif: "recruiter", tier, px: 84 })}
            </div>
            <div class="invite-medal-body">
                <div class="invite-medal-head">
                    <strong class="invite-medal-title">{words::invite_badge_title(lang)}</strong>
                    <span class="invite-medal-tier">{tier_label}</span>
                </div>
                <progress class=bar.0 value=bar.1 max=bar.2 aria-hidden="true"></progress>
                <div class="invite-medal-foot">
                    <span class="invite-medal-sub">{status_text}</span>
                    <div class="invite-medal-pips">{pips}</div>
                </div>
            </div>
        </section>
    }
    .into_any()
}
