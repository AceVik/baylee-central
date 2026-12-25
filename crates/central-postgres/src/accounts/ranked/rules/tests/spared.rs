//! What a loss costs a person and their deck at most.

use super::decks::placed;
use super::*;

const LOST: i16 = -1;
const WON: i16 = 1;
const DRAWN: i16 = 0;

fn level_after(results: &[(i32, i16)]) -> u8 {
    level(results.iter().map(|(gap, result)| (*gap, *result, None)))
}

#[test]
fn repeated_losses_to_lower_rated_opponents_raise_the_level() {
    let lower = |results: &[i16]| {
        let games: Vec<_> = results.iter().map(|result| (300, *result)).collect();
        level_after(&games)
    };
    assert_eq!(lower(&[]), 0);
    for (losses, want) in [(1, 1), (2, 2), (3, 3), (4, 3), (12, 3)] {
        assert_eq!(lower(&vec![LOST; losses]), want, "{losses}");
    }
    // A win takes one step back and no more; below none there is nothing.
    assert_eq!(lower(&[LOST, LOST, WON]), 1);
    assert_eq!(lower(&[LOST, LOST, LOST, LOST, WON]), 2);
    assert_eq!(lower(&[WON, WON, WON, LOST]), 1);
    // The order counts: the oldest comes first.
    assert_eq!(lower(&[WON, LOST]), 1);
    assert_eq!(lower(&[LOST, WON]), 0);
    // A draw and a stronger or an equal opponent leave it where it is.
    let others = [
        (300, LOST),
        (300, DRAWN),
        (0, LOST),
        (-1, LOST),
        (-300, WON),
        (0, WON),
    ];
    assert_eq!(level_after(&others), 1);
    // One point below is below.
    assert_eq!(level_after(&[(1, LOST), (1, LOST)]), 2);
}

#[test]
fn the_most_a_loss_costs_follows_the_opponent_and_the_level() {
    for level in 0..=3 {
        for gap in [0, -1, -45, -800] {
            assert_eq!(most_lost(gap, level), Some(5), "{gap} at {level}");
        }
    }
    for gap in [1, 100, 800] {
        assert_eq!(
            [0, 1, 2, 3].map(|level| most_lost(gap, level)),
            [Some(5), Some(10), Some(15), None],
            "{gap}"
        );
    }
}

/// The player's score alone changes, and only where it fell further.
#[test]
fn a_limit_touches_neither_a_win_nor_the_allowance() {
    let before = Player {
        allowance: 3.0,
        ..established(1500)
    };
    let after = |change: f64| Player {
        score: before.score + change,
        placement: 1400.0,
        allowance: 6.0,
        games: 21,
    };
    for (change, want) in [(32.0, 32.0), (0.0, 0.0), (-4.9, -4.9), (-5.1, -5.0)] {
        let next = spared(before, after(change), 5);
        near(next.score - before.score, want);
        near(next.allowance, 6.0);
        near(next.placement, 1400.0);
        assert_eq!(next.games, 21);
    }
    // Shown is what is booked, whatever fraction the score carries.
    for tenth in 0..10 {
        let score = 1500.0 + f64::from(tenth) / 10.0;
        let next = spared(Player { score, ..before }, after(-30.0), 5);
        assert_eq!(rounded(score) - rounded(next.score), 5, "{score}");
    }
}

#[test]
fn a_deck_loses_no_more_than_its_pilot_may() {
    let even = placed(1500);
    let lost = |most: Option<i32>, earlier: i32| {
        let after = deck_after_repeat(even, even, 0, Outcome::SecondWin, earlier);
        even.elo
            - most
                .map_or(after, |most| deck_spared(even, after, most))
                .elo
    };
    assert_eq!(
        [None, Some(15), Some(10), Some(5)].map(|most| lost(most, 0)),
        [12, 12, 10, 5]
    );
    // A game that counts half or a quarter costs less already.
    assert_eq!(
        [10, 20, 30].map(|earlier| lost(Some(5), earlier)),
        [5, 3, 0]
    );
    let won = deck_after_match(even, even, 0, Outcome::FirstWin);
    assert_eq!(deck_spared(even, won, 5), won);
}

/// A changed deck and its rating without the deduction have the same limit:
/// a loss never makes the deduction larger, and wins still pay it off.
#[test]
fn a_deduction_never_grows_by_a_loss() {
    for elo in (150..2600).step_by(35) {
        for owed in [0, 1, 40, 405, 900] {
            for against in [150, 900, 1500, 1750, 2300] {
                for gap in [-400, 0, 400] {
                    for most in [5, 10, 15] {
                        let deck = Deck {
                            owed,
                            ..placed(elo)
                        };
                        let full = deck_after_match(deck, placed(against), gap, Outcome::SecondWin);
                        let next = deck_spared(deck, full, most);
                        assert!((0..=owed).contains(&next.owed), "{deck:?} {next:?}");
                        // No rating moves further than the limit below Diamond,
                        // and none further than without one.
                        for (at, next, full) in [
                            (deck.elo, next.elo, full.elo),
                            (deck.strength(), next.strength(), full.strength()),
                        ] {
                            let most = if at <= 2000 { most } else { at - full };
                            assert!((0..=most).contains(&(at - next)), "{deck:?}");
                            assert!(next >= full, "{deck:?}");
                        }
                        assert_eq!(next.progress, full.progress);
                    }
                }
            }
        }
    }
    let mut deck = Deck {
        elo: 1095,
        owed: 405,
        progress: 10,
    };
    for game in 0..200 {
        let won = game % 2 == 0;
        let outcome = if won {
            Outcome::FirstWin
        } else {
            Outcome::SecondWin
        };
        let after = deck_after_match(deck, placed(1500), 0, outcome);
        deck = deck_spared(deck, after, 5);
    }
    assert!(deck.owed < 20, "{deck:?}");
}

/// What a loss of `full` points costs a player and a deck at this Elo.
fn costs(elo: i32, full: i32, most: i32) -> (f64, i32) {
    let me = established(elo);
    let after = Player {
        score: me.score - f64::from(full),
        ..me
    };
    let deck = placed(elo);
    let lost = Deck {
        elo: elo - full,
        ..deck
    };
    (
        me.score - spared(me, after, most).score,
        deck.elo - deck_spared(deck, lost, most).elo,
    )
}

#[test]
fn the_relief_fades_over_diamond_and_ends_at_master() {
    let league = |elo| rank(elo, PLACED_AFTER, i64::from(ELITE_AGE_DAYS), 0).league;
    assert_eq!([1999, 2000, 2239, 2240].map(league), [6, 7, 7, 8]);
    for (elo, share, deck) in [
        (150, 0.0, 5),
        (1999, 0.0, 5),
        (2000, 0.0, 5),
        (2060, 0.25, 8),
        (2120, 0.5, 11),
        (2239, 239.0 / 240.0, 17),
        (2240, 1.0, 17),
        (2700, 1.0, 17),
    ] {
        let (player, lost) = costs(elo, 17, 5);
        near(player, 5.0 + 12.0 * share);
        assert_eq!(lost, deck, "{elo}");
        // One that costs less than the limit costs the same everywhere.
        assert_eq!(costs(elo, 3, 5), (3.0, 3));
    }
    // The deck goes by its own Elo and a changed one's rating without the
    // deduction by where it stands itself.
    let deck = Deck {
        owed: 240,
        ..placed(2000)
    };
    let lost = Deck {
        elo: 1983,
        owed: 238,
        ..deck
    };
    let next = deck_spared(deck, lost, 5);
    assert_eq!((next.elo, next.strength()), (1995, 2221));
}

#[test]
fn no_loss_gets_cheaper_as_the_rating_rises() {
    for most in [5, 10, 15] {
        for full in 0..=40 {
            let mut before = (0.0, 0);
            for elo in 1900..=2300 {
                let now = costs(elo, full, most);
                assert!(now.0 >= before.0 - EPSILON && now.1 >= before.1);
                assert!(now.0 <= f64::from(full) + EPSILON && now.1 <= full);
                before = now;
            }
        }
    }
    // The same for a deck among opponents who stay where they are.
    for against in [placed(1500), placed(2100), placed(2500)] {
        let lost = |elo| {
            let deck = placed(elo);
            let after = deck_after_match(deck, against, 0, Outcome::SecondWin);
            elo - deck_spared(deck, after, 5).elo
        };
        assert!((200..2700).all(|elo| lost(elo) <= lost(elo + 1)));
    }
}

/// No draw costs more than the loss would, whoever plays and whatever is
/// still open between the two.
#[test]
fn a_draw_costs_no_more_than_a_loss() {
    for gap in (-900..=900).step_by(25) {
        for allowance in [-64.0, -3.0, 0.0, 3.0, 64.0] {
            for upsets in [[0, 0], [3, 0], [0, 3]] {
                for games in [0, 20] {
                    let me = Player {
                        allowance,
                        ..established(1500 + gap)
                    };
                    let you = Player {
                        games,
                        ..established(1500)
                    };
                    let left = |outcome| {
                        let after = settle([me, you], outcome, upsets, 0)[0];
                        [None, Some(5), Some(10), Some(15)]
                            .map(|most| most.map_or(after, |most| spared(me, after, most)).score)
                    };
                    let (drawn, lost) = (left(Outcome::Draw), left(Outcome::SecondWin));
                    for (drawn, lost) in drawn.into_iter().zip(lost) {
                        assert!(drawn >= lost, "{gap} {allowance} {drawn} {lost}");
                    }
                }
            }
        }
    }
}
