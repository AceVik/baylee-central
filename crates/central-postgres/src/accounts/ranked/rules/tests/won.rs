//! What a win counts at least, and what a row of wins adds.

use super::super::won::{EVEN, bonus};
use super::decks::placed;
use super::*;
use sea_orm::prelude::Uuid;

const LOST: i16 = -1;
const WON: i16 = 1;
const DRAWN: i16 = 0;

/// How long a row these results against AI players make.
fn row_of(results: &[(i32, i16)]) -> u8 {
    row(results.iter().map(|(gap, result)| (*gap, *result, None)))
}

/// What a win that gains `full` by the other rules counts at this score, the
/// `row`th of a row.
fn gained(score: f64, full: f64, row: u8) -> f64 {
    let before = Player {
        score,
        ..established(1500)
    };
    let after = Player {
        score: score + full,
        ..before
    };
    won(before, after, row).score - score
}

#[test]
fn a_row_counts_wins_over_lower_rated_opponents_up_to_a_loss() {
    for wins in 1..=13 {
        let games = vec![(400, WON); wins];
        assert_eq!(usize::from(row_of(&games)), wins);
    }
    assert_eq!(row_of(&[]), 0);
    // Any loss ends it, to whomever.
    for gap in [400, 1, 0, -400] {
        assert_eq!(
            row_of(&[(400, WON), (400, WON), (gap, LOST), (400, WON)]),
            1
        );
    }
    // A draw and a stronger or an equal opponent leave it alone.
    for between in [(400, DRAWN), (-400, DRAWN), (0, WON), (-1, WON)] {
        assert_eq!(row_of(&[(400, WON), between, (1, WON)]), 2, "{between:?}");
        // Such a game itself is none of the row.
        assert_eq!(row_of(&[(400, WON), (400, WON), between]), 0, "{between:?}");
    }
}

#[test]
fn the_same_person_counts_once_in_a_row() {
    let [friend, other] = [1, 2].map(|id| Some(Uuid::from_u128(id)));
    let won = |opponents: &[Option<Uuid>]| row(opponents.iter().map(|who| (300, WON, *who)));
    assert_eq!(won(&[friend, other]), 2);
    assert_eq!(won(&[friend, friend]), 0);
    assert_eq!(won(&[None, None, None, friend]), 4);
    assert_eq!(won(&[friend, None, None, None, friend]), 0);
    // A win that does not count takes nothing from the next one.
    assert_eq!(won(&[friend, friend, friend, other]), 2);
    // A win over them as the stronger one is none of the row either.
    assert_eq!(row([(-300, WON, friend), (300, WON, friend)]), 1);
    // After a loss everybody counts anew.
    assert_eq!(
        row([(300, WON, friend), (300, LOST, friend), (300, WON, friend)]),
        1
    );
}

#[test]
fn the_bonus_grows_in_steps_to_a_low_top() {
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 13, 255].map(bonus),
        [0, 0, 1, 1, 2, 2, 2, 2]
    );
    for (row, more) in [(0, 0.0), (1, 0.0), (2, 1.0), (3, 1.0), (4, 2.0), (12, 2.0)] {
        near(gained(1500.0, 1.7, row), 1.7 + more);
    }
    // It never lifts a win past one over an equal, and takes nothing off one
    // that is worth more.
    let even = [established(1500); 2];
    near(
        settle(even, Outcome::FirstWin, [0, 0], 0)[0].score - 1500.0,
        EVEN,
    );
    for (full, want) in [
        (9.9, 11.9),
        (10.5, 12.0),
        (11.9, 12.0),
        (12.0, 12.0),
        (12.8, 12.8),
    ] {
        near(gained(1500.0, full, 4), want);
    }
}

#[test]
fn the_bonus_fades_over_diamond_and_the_least_stays() {
    for (elo, share) in [
        (150, 1.0),
        (1999, 1.0),
        (2000, 1.0),
        (2060, 0.75),
        (2120, 0.5),
        (2239, 1.0 / 240.0),
        (2240, 0.0),
        (2700, 0.0),
    ] {
        near(gained(f64::from(elo), 2.0, 4), 2.0 + 2.0 * share);
        near(gained(f64::from(elo), 2.0, 2), 2.0 + share);
        near(gained(f64::from(elo), 0.2, 1), 1.0);
        assert!(gained(f64::from(elo), 0.0, 4) >= 1.0 - EPSILON);
    }
}

/// At least one more is shown, wherever the fraction of the score stands.
#[test]
fn a_win_always_shows() {
    for score in [
        1499.5,
        1500.0,
        1500.49,
        1_500.499_999,
        1500.5,
        1_023.499_999,
        2239.5,
        2240.1,
    ] {
        for full in [0.0, 0.01, 0.145, 0.499, 0.58, 0.999, 1.0, 1.3] {
            for row in [0, 1, 2, 4] {
                let shown = rounded(score + gained(score, full, row)) - rounded(score);
                assert!(shown >= 1, "{shown} for {full} at {score}");
            }
        }
        for step in 0..1000 {
            let score = score + f64::from(step) / 1000.0;
            assert!(rounded(score + gained(score, 0.0, 1)) > rounded(score));
        }
    }
    // Only the points move: nothing is booked as an allowance.
    let before = Player {
        allowance: 3.0,
        ..established(1500)
    };
    let after = Player {
        placement: 1510.0,
        allowance: 2.5,
        games: 21,
        ..before
    };
    let next = won(before, after, 4);
    near(next.allowance, 2.5);
    near(next.placement, 1510.0);
    assert_eq!(next.games, 21);
}

/// After the balance and the weight of repeated games as well, against an
/// opponent of any rating.
#[test]
fn every_settled_win_shows() {
    for gap in (-900..=3000).step_by(50) {
        for allowance in [-64.0, 0.0, 0.4, 64.0] {
            for repeats in [0, 2, 4] {
                let me = Player {
                    allowance,
                    ..established(1500 + gap)
                };
                let next = settle([me, established(1500)], Outcome::FirstWin, [0, 0], repeats)[0];
                let next = won(me, next, 1);
                assert!(
                    rounded(next.score) > 1500 + gap,
                    "{gap} {allowance} {repeats}"
                );
            }
        }
    }
}

#[test]
fn a_winning_deck_gains_one_at_least() {
    // Far above the other deck, and in a game past the week's limit.
    for (elo, against, earlier) in [(2600, 1500, 0), (1500, 1500, 30), (150, 2000, 31)] {
        let deck = placed(elo);
        let full = deck_after_repeat(deck, placed(against), 0, Outcome::FirstWin, earlier);
        assert_eq!(full.elo, elo, "the rule gives none");
        let next = deck_won(deck, full);
        assert_eq!(
            next,
            Deck {
                elo: elo + 1,
                ..full
            }
        );
    }
    // Such a game still does not count for a placement.
    let new = Deck {
        progress: 4,
        ..placed(1750)
    };
    let full = deck_after_repeat(new, placed(1500), 0, Outcome::FirstWin, REPEATS_COUNTED);
    assert_eq!(deck_won(new, full).progress, 4);
    // A win that is worth more stays what it was.
    let full = deck_after_match(placed(1500), placed(1500), 0, Outcome::FirstWin);
    assert_eq!(deck_won(placed(1500), full), full);
}

#[test]
fn a_deduction_never_grows_by_a_win() {
    for elo in (150..2600).step_by(35) {
        for owed in [0, 1, 40, 405, 900] {
            for against in [150, 900, 1500, 1750, 2300] {
                for (gap, earlier) in [(-400, 0), (0, 0), (400, 0), (0, 15), (0, 30)] {
                    let deck = Deck {
                        owed,
                        ..placed(elo)
                    };
                    let full =
                        deck_after_repeat(deck, placed(against), gap, Outcome::FirstWin, earlier);
                    let next = deck_won(deck, full);
                    assert!(next.elo > deck.elo && next.elo >= full.elo, "{deck:?}");
                    assert!((0..=owed).contains(&next.owed), "{deck:?} {next:?}");
                    assert!(next.strength() > deck.strength(), "{deck:?} {next:?}");
                }
            }
        }
    }
}
