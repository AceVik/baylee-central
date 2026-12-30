use super::*;
use central_api::challenges::{BadgeKind as TaskKind, Tier};
use central_api::profile::PublicBadges;
use central_api::ranked::{Format, Record};
use central_api::social::SocialBadgeKind;

fn standing(track: Track, league: League, played: u8) -> Standing {
    Standing {
        career: Record::default(),
        placement_games: played,
        format: Format::Standard,
        track,
        deck: (track == Track::Deck).then_some([1; 32]),
        elo: 1700,
        games: 12,
        wins: 7,
        losses: 5,
        draws: 0,
        rank: Rank {
            league,
            division: (league == League::Gold).then_some(2),
            champion_place: None,
        },
    }
}

fn collected(reports: u32, years: u32) -> Awards {
    let honour = |kind, season| ranked::Award {
        kind,
        format: Format::Standard,
        track: Track::Player,
        season,
        rank: standing(Track::Player, League::Gold, 10).rank,
    };
    let badges = PublicBadges {
        ranked_season: Some(ranked::Season {
            id: [7; 16],
            name: "Autumn".into(),
            starts: 0,
            ends: None,
        }),
        ranked_awards: vec![
            honour(AwardKind::Peak, [7; 16]),
            honour(AwardKind::SeasonFinish, [6; 16]),
        ],
        ranked_standings: vec![
            standing(Track::Player, League::Unranked, 3),
            standing(Track::Player, League::Gold, 10),
        ],
        challenge_badges: vec![TaskKind::Daily.progress(0), TaskKind::Weekly.progress(5)],
        social_badges: vec![
            SocialBadgeKind::Recruiter.progress(0),
            SocialBadgeKind::BugHunter.progress(reports),
        ],
        ..PublicBadges::default()
    };
    Awards::new(badges, years)
}

fn html(view: impl FnOnce() -> AnyView) -> String {
    Owner::new().with(|| view().to_html())
}

/// Where each of `parts` stands in `html`, in their order.
fn in_order(html: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = html[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part} is missing after {from}: {html}"));
        from += at + part.len();
    }
}

#[test]
fn the_sections_stand_in_one_order_with_what_is_held_first() {
    let shown = html(|| awards(Lang::En, &collected(3, 2)));
    in_order(
        &shown,
        &[
            r#"data-group="ranked""#,
            "Gold II",
            r#"data-group="challenges""#,
            "1 of 2",
            "Weekly",
            "Daily",
            r#"data-group="advent""#,
            r#"data-group="community""#,
            "Bug Hunter",
            "Recruiter",
        ],
    );
    let ahead = shown.matches("award is-ahead").count();
    assert_eq!(ahead, 2, "daily and recruiter: {shown}");
    assert!(!shown.contains("Unranked"), "the season is not in it");
}

/// The running season has every format, one without a rank last and quiet.
#[test]
fn the_season_stands_apart_with_the_unplaced_last() {
    let shown = html(|| season(Lang::En, &collected(0, 0)).unwrap());
    in_order(
        &shown,
        &["This season", "Autumn", "Gold II", "1,700 Elo", "is-ahead"],
    );
    in_order(&shown, &["is-ahead", "Unranked", "3 / 10"]);
    assert!(season(Lang::En, &Awards::default()).is_none());
}

/// Metal, count, next step and what it counts, the last one as the button's
/// description and in its hint.
#[test]
fn an_award_says_what_it_is_and_how_it_is_earned() {
    for lang in Lang::ALL {
        let shown = html(|| awards(lang, &collected(0, 2)));
        for part in [
            words::badge_advent(lang).to_owned(),
            words::badge_tier_silver(lang).to_owned(),
            "2 / 3".to_owned(),
            words::badges_next(lang, words::badge_tier_gold(lang), "3"),
            words::how_advent(lang).to_owned(),
            words::how_weekly(lang, "5"),
            words::badges_not_yet(lang).to_owned(),
            words::how_peak(lang, "Autumn", "Standard"),
            words::how_finish(lang, words::badges_earlier_season(lang), "Standard"),
        ] {
            assert!(shown.contains(&part), "{lang:?}: {part}");
        }
        in_order(
            &shown,
            &[
                r#"popovertarget="awards-advent-0""#,
                r#"aria-describedby="awards-advent-0-how""#,
                r#"id="awards-advent-0""#,
                r#"id="awards-advent-0-how""#,
            ],
        );
    }
}

/// `docs/play/bughunter.md`: from the first report on, with the whole count, and
/// never a metal or a goal.
#[test]
fn a_bug_hunters_medal_has_a_count_and_neither_a_metal_nor_a_goal() {
    assert!(!html(|| awards(Lang::En, &collected(0, 0))).contains("Bug Hunter"));
    for lang in Lang::ALL {
        for count in [1, 12_345] {
            let total = words::badge_bug_hunter_total(lang, u64::from(count));
            assert!(total.contains(&words::number(lang, u64::from(count))));
            let shown = html(|| awards(lang, &collected(count, 0)));
            let medal = shown
                .split("<li")
                .find(|item| item.contains("bug-hunter-medal"))
                .unwrap();
            let short = words::badge_bug_hunter_count(lang, u64::from(count));
            assert!(medal.contains(&total), "{lang:?}: {medal}");
            assert!(medal.contains(&short), "{lang:?}: {medal}");
            assert!(!medal.contains(words::badges_top(lang)), "{medal}");
            assert!(!medal.contains("<progress") && !medal.contains("data-tier="));
        }
    }
}

/// A preview has the same order and only what is held.
#[test]
fn a_preview_shows_what_is_held_and_counts_the_rest() {
    let shown = html(|| preview(Lang::En, &collected(1, 1)));
    in_order(&shown, &["Gold II", "Weekly · Silver", "Advent · Bronze"]);
    in_order(&shown, &["Advent · Bronze", "Bug Hunter"]);
    assert!(!shown.contains("Unranked") && !shown.contains("Daily"));
    assert!(!shown.contains("award-more"));
    let mut many = collected(1, 1);
    let medal = Medal {
        kind: MedalKind::Weekly,
        count: 4,
        tier: Some(Tier::Silver),
        next: Some(12),
    };
    many.medals = vec![medal; 10];
    assert!(html(|| preview(Lang::En, &many)).contains("+4"));
    // one number for both rows, also where there is only one
    many.distinctions.push(many.distinctions[0].clone());
    assert!(html(|| preview(Lang::En, &many)).contains("+5"));
    many.medals.clear();
    assert!(html(|| preview(Lang::En, &many)).contains("+1"));
    let nothing = html(|| preview(Lang::En, &Awards::default()));
    assert!(nothing.contains(words::badges_empty(Lang::En)));
}

#[test]
fn the_figures_wait_as_dashes_and_count_what_is_held() {
    let waiting = html(|| figures(Lang::En, None));
    assert_eq!(waiting.matches("–").count(), 4, "{waiting}");
    let held = collected(1, 1);
    assert_eq!(held.earned(), 6);
    let shown = html(|| figures(Lang::En, Some(&held)));
    assert!(shown.contains("<dd translate=\"no\">6</dd>"), "{shown}");
}
