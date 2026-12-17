//! A single community award. Its total counts submissions since tracking began.
//! The API's earned marker is never a visible metal tier or a next goal.

use crate::words::{self, Lang};
use leptos::prelude::*;

// Binding the enamel colours keeps every individual SVG element on Leptos'
// DOM path, including when a chat preview is created after hydration.
const SHADOW: &str = "#180f20";
const BASE: &str = "#341022";
const GARNET: &str = "#7e101b";
const RED: &str = "#ef2717";
const FLAME: &str = "#ff751b";
const AMBER: &str = "#d97d27";
const GOLD: &str = "#ffca60";
const LIGHT: &str = "#fff1a4";

/// One side of the enamel beetle and its setting. The two halves share
/// their drawing without document-global SVG IDs in repeated profiles.
fn flank(transform: &'static str) -> impl IntoView {
    view! {
        <g transform=transform stroke-linejoin="round" stroke-linecap="round">
            // Engraved outer rim, ember and a gold diamond at the equator.
            <path d="M56 5A51 51 0 0 0 6 46L10 43A48 48 0 0 1 56 9Z" fill=LIGHT />
            <path d="M6 66A51 51 0 0 0 56 107L56 103A48 48 0 0 1 10 69Z" fill=AMBER />
            <path d="M8 47L15 56L8 65L2 56Z" fill=GOLD stroke=BASE />
            <path d="M8 51L11 56L8 61L5 56Z" fill=RED />
            <path d="M38 92Q8 79 21 54Q19 67 27 68Q22 52 34 31Q25 52 43 56Z" fill=GARNET />
            <path d="M36 88Q18 79 23 68Q25 74 31 73L30 63L41 75Z" fill=FLAME />
            // Three folded legs and the hooked, forked mandible.
            <path d="M43 52L24 42L22 32M39 61L23 57L19 64M41 74L28 82L29 90"
                fill="none" stroke=BASE stroke-width="6" />
            <path d="M43 52L24 42L22 32M39 61L23 57L19 64M41 74L28 82L29 90"
                fill="none" stroke=GOLD stroke-width="3" />
            <path d="M45 42Q22 25 46 12Q37 21 41 27L48 22L45 31L53 38Z"
                fill=AMBER stroke=LIGHT stroke-width="1.6" />
            <path d="M45 14Q28 26 46 39Q34 25 45 14Z" fill=LIGHT />
            // The wing case, its flame-shaped facets and reflected edge.
            <path d="M55 51Q32 47 33 67Q34 88 55 96Z"
                fill=GARNET stroke=GOLD stroke-width="2" />
            <path d="M54 55Q36 51 36 66Q37 78 51 89Q47 75 54 68Z" fill=RED />
            <path d="M51 58Q35 55 40 72L43 67Q43 73 47 78Q45 67 51 58Z" fill=FLAME />
            <path d="M48 58Q39 58 40 66Z" fill=LIGHT />
            <path d="M52 72L55 62V91Q49 84 52 72Z" fill=GARNET />
        </g>
    }
}

/// Original vector artwork, sharp at both the small chat and profile sizes.
/// The adjacent text describes the award without any GPU dependency.
fn medal() -> impl IntoView {
    view! {
        <svg class="bug-hunter-medal" viewBox="0 0 112 112" aria-hidden="true" focusable="false">
            <circle cx="56" cy="56" r="51" fill=BASE stroke=AMBER stroke-width="3" />
            <circle cx="56" cy="56" r="46" fill=SHADOW stroke=GOLD stroke-width="1.5" />
            <circle cx="56" cy="56" r="41" fill=BASE stroke=AMBER stroke-dasharray="2 4" />
            <path d="M56 1L61 8L56 17L51 8ZM56 99L62 105L56 111L50 105Z" fill=GOLD />
            <path d="M56 18Q54 28 48 29Q54 30 56 36Q58 30 64 29Q58 28 56 18Z" fill=FLAME />
            {flank("translate(0 0)")}
            {flank("translate(112 0) scale(-1 1)")}
            <path d="M43 42Q56 28 69 42L67 54L56 61L45 54Z"
                fill=BASE stroke=GOLD stroke-width="2" />
            <path d="M45 44L53 47L49 50ZM67 44L59 47L63 50Z" fill=LIGHT />
            <path d="M56 39L60 42L56 46L52 42Z" fill=FLAME />
            <path d="M46 52L56 55L66 52L56 59Z" fill=AMBER />
            <path d="M56 55L60 60L56 70L52 60Z" fill=GOLD />
            <path d="M56 57L58 60L56 65L54 60Z" fill=RED />
        </svg>
    }
}

pub(super) fn card(lang: Lang, title: &'static str, count: u64) -> AnyView {
    view! {
        <li class="badge-card badge-bug-hunter">
            <div class="badge-art">{medal()}</div>
            <div class="badge-meta">
                <strong class="badge-title" translate="no">{title}</strong>
                <span class="badge-sub">{words::badge_bug_hunter_total(lang, count)}</span>
            </div>
        </li>
    }
    .into_any()
}

pub(super) fn preview(lang: Lang, title: &'static str, count: u64) -> AnyView {
    let total = words::badge_bug_hunter_total(lang, count);
    let label = format!("{title} · {total}");
    view! {
        <li class="preview-trophy-item badge-bug-hunter" title=label.clone() aria-label=label>
            {medal()}
        </li>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::challenges::Tier;
    use central_api::profile::PublicBadges;
    use central_api::social::{SocialBadge, SocialBadgeKind};

    fn profile(count: u32, tier: Option<Tier>) -> PublicBadges {
        PublicBadges {
            social_badges: vec![SocialBadge {
                kind: SocialBadgeKind::BugHunter,
                count,
                tier,
                next: None,
            }],
            ..PublicBadges::default()
        }
    }

    #[test]
    fn requires_both_a_positive_count_and_an_earned_badge() {
        for badges in [profile(0, Some(Tier::Bronze)), profile(1, None)] {
            assert!(super::super::trophy_entries(Lang::En, &badges).is_empty());
        }
    }

    #[test]
    fn the_first_report_and_the_full_total_are_visible_without_a_tier_or_goal() {
        let owner = Owner::new();
        for lang in Lang::ALL {
            for count in [1, 12_345] {
                let badges = profile(count, Some(Tier::Bronze));
                let total = words::badge_bug_hunter_total(lang, u64::from(count));
                assert!(total.contains(&words::number(lang, u64::from(count))));
                for html in owner.with(|| {
                    [
                        super::super::badge_wall(lang, &badges).to_html(),
                        super::super::preview_badges_showcase(lang, &badges).to_html(),
                    ]
                }) {
                    assert!(
                        html.contains("Bughunter") && html.contains(&total),
                        "{lang:?}"
                    );
                    assert!(html.contains("bug-hunter-medal"));
                    assert!(!html.contains("<progress") && !html.contains("data-tier="));
                }
            }
        }
    }
}
