use super::*;
use crate::ranked::{AwardKind, Format, League, Record};
use crate::wire::{Request, Response};

fn rank(league: League, division: Option<u8>, champion_place: Option<u8>) -> Rank {
    Rank {
        league,
        division,
        champion_place,
    }
}

fn standing(track: Track, elo: i32, rank: Rank) -> Standing {
    Standing {
        career: Record::default(),
        placement_games: 10,
        format: Format::Standard,
        track,
        deck: (track == Track::Deck).then_some([1; 32]),
        elo,
        games: 12,
        wins: 6,
        losses: 6,
        draws: 0,
        rank,
    }
}

fn distinction(kind: AwardKind, track: Track, rank: Rank) -> ranked::Award {
    ranked::Award {
        kind,
        format: Format::Highlander,
        track,
        season: [1; 16],
        rank,
    }
}

/// A player with something on every track, given in the store's order.
fn badges() -> PublicBadges {
    let gold = rank(League::Gold, Some(2), None);
    PublicBadges {
        ranked_season: None,
        ranked_standings: vec![
            standing(Track::Deck, 2100, rank(League::Master, None, None)),
            standing(Track::Player, 0, rank(League::Unranked, None, None)),
            standing(Track::Player, 1500, gold),
            standing(Track::Player, 1510, rank(League::Gold, Some(1), None)),
            standing(Track::Player, 1490, gold),
        ],
        ranked_awards: vec![
            distinction(AwardKind::SeasonFinish, Track::Deck, gold),
            distinction(
                AwardKind::Peak,
                Track::Player,
                rank(League::Champion, None, Some(3)),
            ),
            distinction(
                AwardKind::Peak,
                Track::Player,
                rank(League::Champion, None, Some(1)),
            ),
        ],
        best_rank: Some(gold),
        challenge_badges: vec![
            TaskKind::Daily.progress(1),
            TaskKind::Weekly.progress(0),
            TaskKind::Tactician.progress(20),
            TaskKind::FirstTry.progress(0),
            TaskKind::Regular.progress(1),
        ],
        tower_badges: vec![
            TowerKind::Pathfinder.progress(50),
            TowerKind::Summit.progress(0),
            TowerKind::Unbroken.progress(0),
        ],
        echoes_badges: vec![
            EchoesKind::Victories.progress(9),
            EchoesKind::Ascents.progress(1),
            EchoesKind::Unbroken.progress(0),
        ],
        social_badges: vec![
            SocialBadgeKind::Recruiter.progress(3),
            SocialBadgeKind::BugHunter.progress(12),
        ],
    }
}

#[test]
fn sections_and_metals_stand_in_the_owners_order() {
    use MedalKind as K;
    let awards = Awards::new(badges(), 2);
    let shown: Vec<_> = awards
        .groups()
        .map(|(group, medals)| {
            let kinds: Vec<_> = medals.iter().map(|m| m.kind).collect();
            (group, kinds)
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                Group::Challenges,
                vec![K::Tactician, K::Daily, K::Regular, K::Weekly, K::FirstTry]
            ),
            (
                Group::Tower,
                vec![
                    K::TowerPathfinder,
                    K::EchoesVictories,
                    K::EchoesAscents,
                    K::EchoesUnbroken,
                    K::TowerSummit,
                    K::TowerUnbroken
                ]
            ),
            (Group::Advent, vec![K::Advent]),
            (Group::Community, vec![K::BugHunter, K::Recruiter]),
        ]
    );
    let ladder: Vec<_> = awards.standings.iter().map(|s| (s.track, s.elo)).collect();
    assert_eq!(
        ladder,
        [
            (Track::Deck, 2100),
            (Track::Player, 1510),
            (Track::Player, 1500),
            (Track::Player, 1490),
            (Track::Player, 0),
        ]
    );
    let places: Vec<_> = awards
        .distinctions
        .iter()
        .map(|a| a.rank.champion_place)
        .collect();
    assert_eq!(places, [Some(1), Some(3), None]);
    // Four placed standings of five, three distinctions, nine medals.
    assert_eq!(awards.earned(), 4 + 3 + 9);
    assert_eq!(awards.placed().count(), 4);
}

/// The figures beside the awards count the player's games, never a deck's.
#[test]
fn a_career_adds_up_the_formats_of_the_player_alone() {
    let mut badges = badges();
    for (standing, games) in badges.ranked_standings.iter_mut().zip([100, 0, 30, 4, 6]) {
        standing.career.games = games;
        standing.career.wins = games / 2;
    }
    assert_eq!(Awards::new(badges, 0).career(), (40, 20));
    assert_eq!(Awards::default().career(), (0, 0));
}

#[test]
fn an_advent_medal_steps_at_one_two_three_five_and_ten_years() {
    let steps = [
        (0, None, Some(1)),
        (1, Some(Tier::Bronze), Some(2)),
        (2, Some(Tier::Silver), Some(3)),
        (3, Some(Tier::Gold), Some(5)),
        (4, Some(Tier::Gold), Some(5)),
        (5, Some(Tier::Platinum), Some(10)),
        (9, Some(Tier::Platinum), Some(10)),
        (10, Some(Tier::Obsidian), None),
        (u32::MAX, Some(Tier::Obsidian), None),
    ];
    for (years, tier, next) in steps {
        let medal = Medal::advent(years);
        assert_eq!((medal.tier, medal.next), (tier, next), "{years}");
        assert_eq!(medal.count, u64::from(years));
        assert_eq!(medal.earned(), years > 0);
    }
}

#[test]
fn a_bug_hunters_medal_names_no_metal_and_shows_from_the_first_report() {
    let hunter = |count| {
        let badges = PublicBadges {
            social_badges: vec![SocialBadgeKind::BugHunter.progress(count)],
            ..PublicBadges::default()
        };
        Awards::new(badges, 0)
            .medals
            .into_iter()
            .find(|m| m.kind == MedalKind::BugHunter)
    };
    assert_eq!(hunter(0), None);
    let medal = hunter(7).unwrap();
    assert_eq!((medal.count, medal.tier, medal.next), (7, None, None));
    assert!(medal.earned());
}

#[test]
fn a_later_medal_is_left_out_and_everything_else_stays_strict() {
    let awards = Awards::new(badges(), 1);
    let wire = String::from_utf8(crate::encode(&awards).unwrap()).unwrap();
    assert_eq!(crate::decode::<Awards>(wire.as_bytes()).unwrap(), awards);
    let with = |entry: &str| wire.replacen("\"medals\":[", &format!("\"medals\":[{entry},"), 1);
    let later = with(r#"{"kind":"something_new","count":4,"tier":"gold","next":null}"#);
    assert_eq!(crate::decode::<Awards>(later.as_bytes()).unwrap(), awards);
    for refused in [
        r#"{"kind":"advent","count":4,"tier":"tin","next":null}"#,
        r#"{"kind":"advent","count":-1,"tier":null,"next":null}"#,
        r#"{"kind":"advent","count":4,"tier":null,"next":null,"doors":3}"#,
        r#"{"count":4,"tier":null,"next":null}"#,
    ] {
        assert!(crate::decode::<Awards>(with(refused).as_bytes()).is_err());
    }
    assert!(crate::decode::<Awards>(wire.replacen('{', "{\"doors\":[],", 1).as_bytes()).is_err());
}

#[test]
fn the_questions_and_their_answers_keep_their_shape() {
    let text = |bytes: Result<Vec<u8>, crate::Error>| String::from_utf8(bytes.unwrap()).unwrap();
    assert_eq!(
        text(crate::encode(&Request::OwnAwards {})),
        r#"{"operation":"own_awards"}"#
    );
    assert_eq!(
        text(crate::encode(&Request::PlayerAwards {
            handle: "Alice#0007".into()
        })),
        r#"{"operation":"player_awards","handle":"Alice#0007"}"#
    );
    let mut answer = Response::PlayerAwards {
        player: Box::new(PlayerAwards {
            display_name: "KI-Haus-Expert".into(),
            tag: 7,
            picture: None,
            ai: Some(ranked::ai::AiBadge {
                kind: ranked::ai::AiKind::House,
                label: "Haus-KI · Expert".into(),
            }),
            awards: Awards {
                medals: vec![Medal::advent(1)],
                ..Awards::default()
            },
        }),
    };
    answer.omit_ai();
    assert_eq!(
        text(crate::encode(&answer)),
        concat!(
            r#"{"result":"player_awards","player":{"display_name":"KI-Haus-Expert","tag":7,"#,
            r#""picture":null,"ai":null,"awards":{"season":null,"best_rank":null,"standings":[],"#,
            r#""distinctions":[],"medals":[{"kind":"advent","count":1,"tier":"bronze","next":2}]}}}"#
        )
    );
}

/// The season's rank and the highest ever are two things, and a deck's rank is
/// neither.
#[test]
fn the_highest_rank_counts_peaks_and_finishes_and_no_deck() {
    let awards = Awards::new(badges(), 0);
    assert_eq!(awards.best_rank, Some(rank(League::Gold, Some(2), None)));
    let champion = rank(League::Champion, None, Some(1));
    assert_eq!(awards.highest_rank(), Some(champion));
    // without a distinction it is the best standing, not the deck's Master
    let running = Awards {
        distinctions: Vec::new(),
        ..awards
    };
    let gold = rank(League::Gold, Some(1), None);
    assert_eq!(running.highest_rank(), Some(gold));
    // a peak lower than what is held now changes nothing
    let lower = Awards {
        distinctions: vec![distinction(
            AwardKind::Peak,
            Track::Player,
            rank(League::Silver, Some(1), None),
        )],
        ..running
    };
    assert_eq!(lower.highest_rank(), Some(gold));
    assert_eq!(Awards::default().highest_rank(), None);
}

/// What a released client and a website module kept by a browser read stays
/// the text it was: neither the Advent medal nor its order reaches them.
#[test]
fn the_answers_from_before_awards_do_not_change() {
    let badges = PublicBadges {
        challenge_badges: vec![TaskKind::Daily.progress(1)],
        social_badges: vec![SocialBadgeKind::Recruiter.progress(3)],
        ..PublicBadges::default()
    };
    let answer = Response::OwnBadges {
        badges: Box::new(badges),
    };
    assert_eq!(
        String::from_utf8(crate::encode(&answer).unwrap()).unwrap(),
        concat!(
            r#"{"result":"own_badges","badges":{"ranked_season":null,"ranked_standings":[],"#,
            r#""ranked_awards":[],"best_rank":null,"#,
            r#""challenge_badges":[{"kind":"daily","count":1,"tier":"bronze","next":10}],"#,
            r#""tower_badges":[],"echoes_badges":[],"#,
            r#""social_badges":[{"kind":"recruiter","count":3,"tier":"silver","next":10}]}}"#
        )
    );
}
