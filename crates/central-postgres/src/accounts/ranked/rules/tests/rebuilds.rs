//! A rebuilt deck is worth no more to its opponent than a new one. Two players
//! meet again and again, the winner with its placed deck, the loser with a
//! fresh list each time.

use super::{
    Deck, Line, Outcome, Player, Relative, UNRANKED_DECK, deck_after_match, enter, player, rounded,
    settle,
};

/// The list the loser brings.
#[derive(Clone, Copy)]
enum Fresh {
    /// A deck unlike every other.
    New,
    /// The placed deck with this many of its 75 cards exchanged.
    Rebuilt(i32),
}

/// One player's placed deck and its latest fresh list, with the game each was
/// last played in.
struct Side {
    placed: Deck,
    fresh: Option<Deck>,
    played: [i64; 2],
}

impl Side {
    /// Every rebuild exchanges the same cards, each time for others.
    fn build(&self, kind: Fresh) -> Deck {
        let Fresh::Rebuilt(changed) = kind else {
            return enter::<u8>(&[]).deck;
        };
        let relative = |id, deck, played| Relative {
            id,
            root: (id > 0).then_some(0),
            deck,
            anchor: None,
            played,
            shared: 75 - changed,
            copies: 75,
            // More than half is exchanged: every list is a deck of its own.
            line: Line {
                head: id,
                lost: 0,
                behind: 0,
            },
        };
        let mut known = vec![relative(0, self.placed, self.played[0])];
        known.extend(self.fresh.map(|deck| relative(1_u8, deck, self.played[1])));
        enter(&known).deck
    }
}

/// The first player's placed deck after 200, 1,000 and 5,000 games. Either it
/// wins them all or the two win in turns.
fn reached(kind: Fresh, turns: bool, start: [i32; 2]) -> Vec<i32> {
    let mut sides = start.map(|elo| Side {
        placed: Deck {
            elo,
            owed: 0,
            progress: 10,
        },
        fresh: None,
        played: [0, -1],
    });
    let mut pilots: [Player; 2] = start.map(|elo| player(elo, 30));
    let mut seen = Vec::new();
    for game in 1..=5000 {
        let winner = usize::from(turns && game % 2 == 0);
        let loser = 1 - winner;
        let (won, lost) = (sides[winner].placed, sides[loser].build(kind));
        let elos = pilots.map(|pilot| rounded(pilot.score));
        let gap = elos[winner] - elos[loser];
        sides[winner].placed = deck_after_match(won, lost, gap, Outcome::FirstWin);
        sides[loser].fresh = Some(deck_after_match(lost, won, -gap, Outcome::SecondWin));
        sides[winner].played[0] = game;
        sides[loser].played[1] = game;
        // Ten games an evening.
        let met = i32::try_from((game - 1) % 10).unwrap();
        let next = settle(
            [pilots[winner], pilots[loser]],
            Outcome::FirstWin,
            [0, 0],
            met,
        );
        (pilots[winner], pilots[loser]) = (next[0], next[1]);
        if [200, 1000, 5000].contains(&game) {
            seen.push(sides[0].placed.elo);
        }
    }
    seen
}

#[test]
fn a_rebuilt_deck_gives_no_more_than_a_new_one() {
    for start in [[1500, 1500], [1500, 2000], [2200, 2200]] {
        for turns in [false, true] {
            let new = reached(Fresh::New, turns, start);
            for changed in [38, 45, 56] {
                let rebuilt = reached(Fresh::Rebuilt(changed), turns, start);
                assert!(
                    rebuilt
                        .iter()
                        .zip(&new)
                        .all(|(rebuilt, new)| rebuilt <= new),
                    "{changed} of 75 from {start:?}, turns {turns}: {rebuilt:?} over {new:?}"
                );
            }
        }
    }
    // New decks stop giving points where a win against an Unranked deck
    // rounds to none.
    let end = reached(Fresh::New, true, [1500, 1500])[2];
    assert!(
        (UNRANKED_DECK + 600..UNRANKED_DECK + 700).contains(&end),
        "{end}"
    );
}
