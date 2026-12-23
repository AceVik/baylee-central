//! What a deck counts, how it moves, and what a changed list starts with.

use super::*;

pub(super) fn placed(elo: i32) -> Deck {
    unranked(elo, 10)
}

fn unranked(elo: i32, progress: i32) -> Deck {
    Deck {
        elo,
        owed: 0,
        progress,
    }
}

fn elo_after(deck: Deck, against: Deck, gap: i32, outcome: Outcome) -> i32 {
    let after = deck_after_match(deck, against, gap, outcome);
    assert_eq!(after.progress, deck.progress + 1);
    after.elo
}

#[test]
fn deck_penalty_accelerates_and_deck_result_accounts_for_pilots() {
    assert_eq!(deck_start(2150, 0.0), 2150);
    assert_eq!(deck_start(151, 0.001), DECK_FLOOR);
    assert_eq!(deck_start(DECK_FLOOR, 0.01), DECK_FLOOR);
    assert_eq!(deck_start(2150, 0.25), 1950);
    assert_eq!(deck_start(2150, 0.50), 1550);
    assert_eq!(deck_start(2150, 0.75), 950);
    assert_eq!(deck_start(2150, 1.0), DECK_FLOOR);
    let even = placed(1500);
    assert_eq!(elo_after(even, even, 0, Outcome::FirstWin), 1512);
    assert_eq!(
        elo_after(unranked(1500, 9), even, 0, Outcome::FirstWin),
        1520
    );
    assert_eq!(elo_after(even, even, 0, Outcome::Draw), 1500);
    assert!(elo_after(even, even, 400, Outcome::FirstWin) < 1512);
    let floor = placed(DECK_FLOOR);
    assert_eq!(elo_after(floor, floor, 0, Outcome::SecondWin), DECK_FLOOR);
}

#[test]
fn an_unranked_deck_counts_as_1750_until_its_tenth_result() {
    // Win, draw and loss of a placed deck, whatever the Unranked deck's own Elo.
    for (elo, win, draw, loss) in [
        (1200, 1223, 1211, 1199),
        (1500, 1519, 1507, 1495),
        (1700, 1714, 1702, 1690),
        (1750, 1762, 1750, 1740),
        (2000, 2005, 1993, 1990),
        (2200, 2202, 2190, 2190),
    ] {
        for newcomer in [unranked(150, 0), unranked(1500, 5), unranked(2300, 9)] {
            assert_eq!(
                [Outcome::FirstWin, Outcome::Draw, Outcome::SecondWin].map(|outcome| elo_after(
                    placed(elo),
                    newcomer,
                    0,
                    outcome
                )),
                [win, draw, loss],
                "{elo} against {newcomer:?}"
            );
        }
    }
    // From the tenth result on its own Elo counts, and the cap is gone.
    assert_eq!(
        elo_after(placed(1500), placed(150), 0, Outcome::SecondWin),
        1476
    );
    // The far better pilot loses no more than ten to an Unranked deck either.
    assert_eq!(
        elo_after(placed(1500), unranked(1750, 0), 900, Outcome::SecondWin),
        1490
    );
}

#[test]
fn an_unranked_deck_moves_by_its_own_result_against_the_deck_it_met() {
    let new = unranked(UNRANKED_DECK, 0);
    for (against, win, loss) in [(1500, 1758, 1718), (1750, 1770, 1730), (2100, 1785, 1745)] {
        let against = placed(against);
        assert_eq!(elo_after(new, against, 0, Outcome::FirstWin), win);
        assert_eq!(elo_after(new, against, 0, Outcome::SecondWin), loss);
    }
    // Two Unranked decks each count the other as 1750, and neither is capped.
    let other = unranked(1400, 6);
    assert_eq!(elo_after(new, other, 0, Outcome::SecondWin), 1730);
    assert_eq!(elo_after(other, new, 0, Outcome::FirstWin), 1435);
    // Ten games against 1500 decks: every game lost, and every game won.
    for (outcome, end) in [(Outcome::SecondWin, 1487), (Outcome::FirstWin, 1816)] {
        let deck = (0..10).fold(new, |deck, _| {
            deck_after_match(deck, placed(1500), 0, outcome)
        });
        assert_eq!((deck.elo, deck.progress), (end, 10));
    }
}

/// A version of the account's, compared with the new list.
pub(super) fn version(id: u8, elo: i32, shared: i32, copies: i32) -> Relative<u8> {
    Relative {
        id,
        root: None,
        deck: placed(elo),
        anchor: Some(elo),
        played: 0,
        shared,
        copies,
        line: Line {
            head: id,
            lost: 0,
            behind: 0,
        },
    }
}

pub(super) fn edit_of(root: u8, version: Relative<u8>) -> Relative<u8> {
    Relative {
        root: Some(root),
        anchor: None,
        ..version
    }
}

#[test]
fn a_rebuilt_deck_counts_for_its_opponent_without_the_deduction() {
    // Half the list replaced: 1500 becomes 1095, and 405 stay owed.
    let entry = enter(&[version(1, 1500, 50, 100)]);
    let rebuilt = entry.deck;
    assert_eq!(
        rebuilt,
        Deck {
            elo: 1095,
            owed: 405,
            progress: 10
        }
    );
    assert_eq!(entry.root, Some(1));
    // For its opponent it is a 1500 deck, not a 1095 one.
    for outcome in [Outcome::FirstWin, Outcome::Draw, Outcome::SecondWin] {
        assert_eq!(
            deck_after_match(placed(1500), rebuilt, 0, outcome),
            deck_after_match(placed(1500), placed(1500), 0, outcome)
        );
    }
    assert_eq!(
        elo_after(placed(1500), rebuilt, 0, Outcome::SecondWin),
        1488
    );
    // Its own Elo moves from where the deduction put it.
    let won = deck_after_match(rebuilt, placed(1500), 0, Outcome::FirstWin);
    assert_eq!((won.elo, won.owed), (1117, 395));
    let lost = deck_after_match(rebuilt, placed(1500), 0, Outcome::SecondWin);
    assert_eq!((lost.elo, lost.owed), (1093, 395));
    // Winning half its games against 1500 decks it wins the deduction back,
    // all but fourteen points in two hundred games.
    let mut deck = rebuilt;
    for game in 0..200 {
        let before = deck.owed;
        let outcome = if game % 2 == 0 {
            Outcome::FirstWin
        } else {
            Outcome::SecondWin
        };
        deck = deck_after_match(deck, placed(1500), 0, outcome);
        assert!(deck.owed <= before);
    }
    assert!(
        deck.owed < 20 && (1480..=1520).contains(&deck.elo),
        "{deck:?}"
    );
    // A half rebuilt 2000 deck counts like an Unranked one and no more, and one
    // whose own Elo is higher counts that.
    for (source, elo, counts) in [(2000, 1445, 1750), (2600, 1865, 1865)] {
        let rebuilt = enter(&[version(1, source, 50, 100)]).deck;
        assert_eq!((rebuilt.elo, rebuilt.owed), (elo, source - elo));
        assert_eq!(
            deck_after_match(placed(1500), rebuilt, 0, Outcome::FirstWin),
            deck_after_match(placed(1500), placed(counts), 0, Outcome::FirstWin)
        );
    }
    // A deck that keeps losing takes the value for its opponent along.
    let losing = (0..60).fold(rebuilt, |deck, _| {
        deck_after_match(deck, placed(1500), 0, Outcome::SecondWin)
    });
    assert!(losing.elo + losing.owed < 1200, "{losing:?}");
}

#[test]
fn a_list_that_shares_less_than_a_quarter_is_a_new_deck() {
    let new = Entry {
        deck: unranked(UNRANKED_DECK, 0),
        root: None,
        edit: None,
        variant: None,
    };
    assert_eq!(enter::<u8>(&[]), new);
    assert_eq!(enter(&[version(1, 1900, 24, 100)]), new);
    let edited = enter(&[version(1, 1900, 25, 100)]);
    assert_eq!((edited.root, edited.deck.progress), (Some(1), 10));
    assert_eq!(edited.deck.elo, deck_start(1900, 0.75));
    // Changed bit by bit: 90 cards from the reference, ten from an edit of it.
    // It leaves the family and its progress, and is priced from that edit.
    let drifted = enter(&[
        version(1, 1900, 10, 100),
        edit_of(1, version(2, 900, 90, 100)),
    ]);
    assert_eq!((drifted.root, drifted.deck.progress), (None, 0));
    assert_eq!(drifted.deck.elo, deck_start(900, 0.1));
}

#[test]
fn few_cards_beside_basic_lands_do_not_make_a_new_deck() {
    // Four spells beside basics, all four exchanged: four of thirty.
    let burn = enter(&[version(1, 1600, 0, 4)]);
    assert_eq!(
        burn.edit,
        Some(Edit {
            from: 1,
            loss: 1600 - deck_start(1600, 4.0 / 30.0),
            changed: 4,
            copies: 30
        })
    );
    // Only basics on both sides: nothing changed that is compared.
    let lands = enter(&[version(1, 1600, 0, 0)]);
    assert_eq!((lands.deck.elo, lands.edit.unwrap().loss), (1600, 0));
    // Two real decks of one colour, 36 cards each beside the same Mountains.
    assert_eq!(enter(&[version(1, 1600, 4, 36)]).edit, None);
}

#[test]
fn an_edit_is_priced_from_the_closest_reference_of_its_family() {
    let relatives = [
        version(1, 1500, 60, 75),
        version(2, 1800, 70, 75),
        edit_of(1, version(3, 2000, 74, 75)),
    ];
    let entry = enter(&relatives);
    assert_eq!(entry.root, Some(2));
    assert_eq!(entry.deck.elo, deck_start(1800, 5.0 / 75.0));
    // A reference passes on the lesser of its frozen and its current rating.
    let fallen = Relative {
        anchor: Some(1700),
        ..relatives[1]
    };
    assert_eq!(enter(&[fallen]).deck.elo, deck_start(1700, 5.0 / 75.0));
    // A family without a reference is priced from the version it began with.
    let old = Relative {
        anchor: None,
        ..version(4, 700, 73, 75)
    };
    let entry = enter(&[version(1, 1500, 0, 75), old]);
    assert_eq!(entry.root, Some(4));
    assert_eq!(entry.deck.elo, deck_start(700, 2.0 / 75.0));
}

#[test]
fn a_changed_list_starts_no_higher_than_the_list_played_last() {
    let reference = version(1, 1557, 73, 75);
    assert_eq!(enter(&[reference]).deck.elo, 1549);
    // The edit played last fell to 1480: one more card does not undo that.
    let mut last = edit_of(1, version(2, 1480, 74, 75));
    last.played = 1;
    assert_eq!(enter(&[reference, last]).deck.elo, 1476);
    // Once the reference itself was played again it is the list played last.
    let mut returned = reference;
    returned.played = 2;
    assert_eq!(enter(&[returned, last]).deck.elo, 1549);
    // A list that did better than its reference passes nothing on.
    last.deck.elo = 1700;
    assert_eq!(enter(&[reference, last]).deck.elo, 1549);
}

fn change(deck: Deck, against: Deck, outcome: Outcome, earlier: i32) -> i32 {
    deck_after_repeat(deck, against, 0, outcome, earlier).elo - deck.elo
}

#[test]
fn ten_games_count_in_full_ten_half_ten_a_quarter_and_no_more() {
    let even = placed(1500);
    for (earlier, points) in [
        (0, 12),
        (9, 12),
        (10, 6),
        (19, 6),
        (20, 3),
        (29, 3),
        (30, 0),
    ] {
        assert_eq!(change(even, even, Outcome::FirstWin, earlier), points);
        assert_eq!(change(even, even, Outcome::SecondWin, earlier), -points);
        assert_eq!(change(even, even, Outcome::Draw, earlier), 0);
    }
    // Nothing is counted beyond the last step.
    assert_eq!(REPEATS_COUNTED, 30);
}

#[test]
fn a_repeated_game_is_the_same_share_of_every_change() {
    let new = Deck {
        elo: UNRANKED_DECK,
        owed: 0,
        progress: 0,
    };
    // The cap of a placed deck's loss to an Unranked one shrinks with it.
    let lost =
        [0, 10, 20, 30].map(|earlier| change(placed(1750), new, Outcome::SecondWin, earlier));
    assert_eq!(lost, [-10, -5, -3, 0]);
    let won = [0, 10, 20, 30].map(|earlier| change(new, placed(1750), Outcome::FirstWin, earlier));
    assert_eq!(won, [20, 10, 5, 0]);
    // So does what a rebuilt deck wins back of its deduction.
    let rebuilt = Deck {
        elo: 1095,
        owed: 405,
        progress: 10,
    };
    let full = deck_after_match(rebuilt, placed(1500), 0, Outcome::FirstWin);
    let quarter = deck_after_repeat(rebuilt, placed(1500), 0, Outcome::FirstWin, 20);
    assert_eq!((full.elo, full.owed), (1117, 395));
    assert_eq!((quarter.elo, quarter.owed), (1100, 403));
    let none = deck_after_repeat(rebuilt, placed(1500), 0, Outcome::FirstWin, 30);
    assert_eq!((none.elo, none.owed), (rebuilt.elo, rebuilt.owed));
}

#[test]
fn a_game_that_counts_nothing_does_not_count_for_the_placement() {
    let new = Deck {
        elo: UNRANKED_DECK,
        owed: 0,
        progress: 8,
    };
    for outcome in [Outcome::FirstWin, Outcome::SecondWin, Outcome::Draw] {
        let after = |earlier| deck_after_repeat(new, placed(1500), 0, outcome, earlier).progress;
        assert_eq!([0, 10, 20, 29, 30, 31].map(after), [9, 9, 9, 9, 8, 8]);
    }
}

#[test]
fn a_week_begins_on_monday_at_midnight_utc() {
    // 21.12.2026, 00:00:00 UTC.
    const MONDAY: i64 = 1_797_811_200;
    const WEEK: i64 = 604_800;
    assert_eq!(week_start(MONDAY - 1), MONDAY - WEEK);
    assert_eq!(week_start(MONDAY), MONDAY);
    assert_eq!(week_start(MONDAY + 1), MONDAY);
    assert_eq!(week_start(MONDAY + WEEK - 1), MONDAY);
    assert_eq!(week_start(MONDAY + WEEK), MONDAY + WEEK);
}
