//! What a deck's variants lose stays with its variants.

use super::decks::{edit_of, placed, version};
use super::*;

/// The version a line began with, whose variants have lost this much.
fn original(elo: i32, shared: i32, lost: i32) -> Relative<u8> {
    let deck = version(1, elo, shared, 75);
    Relative {
        line: Line { lost, ..deck.line },
        ..deck
    }
}

/// A variant of version 1 that stands `behind` below its start.
fn variant(id: u8, elo: i32, shared: i32, lost: i32, behind: i32) -> Relative<u8> {
    Relative {
        line: Line {
            head: 1,
            lost,
            behind,
        },
        ..edit_of(1, version(id, elo, shared, 75))
    }
}

#[test]
fn a_variant_starts_lower_by_what_the_variants_before_it_lost() {
    let clean = enter(&[original(1500, 74, 0)]);
    assert_eq!(clean.deck.elo, 1496);
    assert_eq!(clean.variant, Some(Variant { of: 1, start: 1496 }));
    // The one before lost sixty. The original was played since, and is untouched.
    let mut home = original(1500, 74, 60);
    home.played = 2;
    let mut before = variant(2, 1436, 73, 60, 60);
    before.played = 1;
    let next = enter(&[home, before]);
    assert_eq!(next.deck.elo, 1436);
    assert_eq!(next.variant, Some(Variant { of: 1, start: 1496 }));
    let edit = next.edit.unwrap();
    assert_eq!((edit.from, edit.loss), (1, 64));
    // Its opponent counts it without the four points of the edit, not without
    // the sixty: those were results.
    assert_eq!(next.deck.owed, 4);
    // Nothing falls below the floor.
    assert_eq!(enter(&[original(1500, 74, 9000)]).deck.elo, DECK_FLOOR);
}

#[test]
fn a_variant_wins_back_what_it_took_over() {
    // It takes over sixty and wins them back; what it wins beyond is its own.
    assert_eq!(lost_after(60, 1496, 1436, 1448), 48);
    assert_eq!(lost_after(12, 1496, 1484, 1520), 0);
    assert_eq!(lost_after(0, 1496, 1520, 1550), 0);
    // Losing what it had won beyond its start costs the next one nothing.
    assert_eq!(lost_after(0, 1496, 1550, 1500), 0);
    assert_eq!(lost_after(0, 1496, 1500, 1488), 8);
    // Two variants took over the same sixty. Once one has won them back, the
    // other cannot bring in more than there is.
    assert_eq!(lost_after(0, 1496, 1436, 1496), 0);
}

#[test]
fn a_variant_of_a_variant_takes_over_the_whole_loss() {
    // Priced from the list played last, which lost all sixty itself: they are
    // in its price already, and the new list can win them back.
    let mut last = variant(2, 1430, 74, 60, 60);
    last.played = 1;
    let next = enter(&[original(1500, 73, 60), last]);
    assert_eq!(next.edit.unwrap().from, 2);
    assert_eq!(next.deck.elo, 1426);
    assert_eq!(next.variant, Some(Variant { of: 1, start: 1486 }));
    assert_eq!(lost_after(60, 1486, 1426, 1486), 0);
    // Won back by another variant since: this one's own loss is its own.
    last.line.lost = 0;
    let next = enter(&[original(1500, 73, 0), last]);
    assert_eq!(next.variant, Some(Variant { of: 1, start: 1426 }));
}

#[test]
fn a_deck_rebuilt_by_more_than_half_carries_nothing() {
    let rebuilt = enter(&[original(1500, 37, 200)]);
    assert_eq!(rebuilt.deck.elo, deck_start(1500, 38.0 / 75.0));
    assert_eq!(rebuilt.variant, None);
    // Half of it is still a variant.
    let half = Relative {
        copies: 74,
        ..original(1500, 37, 200)
    };
    let start = deck_start(1500, 0.5);
    assert_eq!(enter(&[half]).variant, Some(Variant { of: 1, start }));
    assert_eq!(enter(&[half]).deck.elo, start - 200);
}

#[test]
fn a_list_between_two_decks_is_a_variant_of_the_one_it_is_priced_from() {
    let other = Relative {
        id: 9,
        line: Line {
            head: 9,
            lost: 30,
            behind: 0,
        },
        ..version(9, 1700, 45, 75)
    };
    let between = enter(&[original(1500, 40, 200), other]);
    assert_eq!(between.edit.unwrap().from, 9);
    let start = deck_start(1700, 30.0 / 75.0);
    assert_eq!(between.variant, Some(Variant { of: 9, start }));
    assert_eq!(between.deck.elo, start - 30);
}

#[test]
fn one_bad_evening_is_won_back_in_as_many_wins() {
    // Five games lost against 1500 decks and five won with the next variant.
    let rival = placed(1500);
    let mut lost = 0;
    let mut stands = 0;
    for outcome in [Outcome::SecondWin, Outcome::FirstWin] {
        let entry = enter(&[original(1500, 74, lost)]);
        let start = entry.variant.unwrap().start;
        stands = (0..5)
            .fold(entry.deck, |deck, _| {
                let after = deck_after_match(deck, rival, 0, outcome);
                lost = lost_after(lost, start, deck.elo, after.elo);
                after
            })
            .elo;
    }
    assert_eq!((lost, stands), (0, 1507));
}
