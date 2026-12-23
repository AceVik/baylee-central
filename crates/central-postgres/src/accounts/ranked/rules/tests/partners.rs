//! Two partners who throw games to each other: what that lifts their real
//! decks to. The loser always brings a throwaway list, so its losses land on a
//! rating nobody needs.

use super::{
    DECK_FLOOR, Deck, Outcome, Player, Relative, UNRANKED_DECK, deck_after_match, enter, player,
    rounded, settle,
};

/// The list the loser brings.
#[derive(Clone, Copy)]
enum Throwaway {
    /// A deck unlike every other.
    New,
    /// The real deck with this many of its 75 cards changed.
    Edit(i32),
}

/// What the throwaway counts to its opponent, and who pays for its losses.
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// Its own Elo, as before 22.12.2026. A new deck began at the floor then.
    OwnElo,
    /// Its Elo without the edit deduction, without a bound.
    Whole,
    Production,
    /// Production, and its results also move the deck it was built from. Not
    /// a rule of Central's: measured for a decision of the owner's.
    SourcePays,
}

/// One partner's real deck and the throwaway in use.
struct Side {
    real: Deck,
    throwaway: Option<Deck>,
    /// When each was last played, and how often the throwaway was.
    played: [i64; 2],
    games: i32,
}

fn placed(elo: i32) -> Deck {
    Deck {
        elo,
        owed: 0,
        progress: 10,
    }
}

impl Side {
    /// Every throwaway changes the same cards, each time to others.
    fn build(&self, kind: Throwaway, rule: Rule) -> Deck {
        let Throwaway::Edit(changed) = kind else {
            let new = enter::<u8>(&[]).deck;
            if rule == Rule::OwnElo {
                return Deck {
                    elo: DECK_FLOOR,
                    ..new
                };
            }
            return new;
        };
        let relative = |id, deck, played| Relative {
            id,
            root: (id > 0).then_some(0),
            deck,
            anchor: None,
            played,
            shared: 75 - changed,
            copies: 75,
        };
        let mut known = vec![relative(0, self.real, self.played[0])];
        known.extend(
            self.throwaway
                .map(|deck| relative(1_u8, deck, self.played[1])),
        );
        enter(&known).deck
    }
}

struct Table {
    kind: Throwaway,
    rule: Rule,
    /// Whether the two take turns at winning.
    turns: bool,
    /// How many games each throwaway is played before the next one.
    kept: i32,
}

impl Table {
    /// The first partner's real deck after each of these numbers of games.
    fn play(&self, start: [i32; 2], marks: &[i64]) -> Vec<i32> {
        let mut sides = start.map(|elo| Side {
            real: placed(elo),
            throwaway: None,
            played: [0, -1],
            games: 0,
        });
        let mut pilots: [Player; 2] = start.map(|elo| player(elo, 30));
        let mut seen = Vec::new();
        for game in 1..=*marks.last().unwrap() {
            let winner = usize::from(self.turns && game % 2 == 0);
            let loser = 1 - winner;
            if sides[loser].throwaway.is_none() || sides[loser].games == self.kept {
                let next = sides[loser].build(self.kind, self.rule);
                sides[loser].throwaway = Some(next);
                sides[loser].games = 0;
            }
            let (won, lost) = (sides[winner].real, sides[loser].throwaway.unwrap());
            let counts = match self.rule {
                Rule::OwnElo => placed(lost.elo),
                Rule::Whole if lost.owed > 0 => placed(lost.elo + lost.owed),
                _ => lost,
            };
            let elos = pilots.map(|pilot| rounded(pilot.score));
            let gap = elos[winner] - elos[loser];
            sides[winner].real = deck_after_match(won, counts, gap, Outcome::FirstWin);
            let after = deck_after_match(lost, won, -gap, Outcome::SecondWin);
            if self.rule == Rule::SourcePays && matches!(self.kind, Throwaway::Edit(_)) {
                sides[loser].real.elo += after.elo + after.owed - lost.elo - lost.owed;
            }
            sides[loser].throwaway = Some(after);
            sides[loser].games += 1;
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
            if marks.contains(&game) {
                seen.push(sides[0].real.elo);
            }
        }
        seen
    }
}

fn thrown(kind: Throwaway, turns: bool, start: [i32; 2]) -> Vec<i32> {
    let table = Table {
        kind,
        rule: Rule::Production,
        turns,
        kept: 1,
    };
    table.play(start, &[200, 1000, 5000])
}

#[test]
fn a_rebuilding_partner_gives_no_more_than_one_with_new_decks() {
    for start in [[1500, 1500], [1500, 2000], [2200, 2200]] {
        for turns in [false, true] {
            let new = thrown(Throwaway::New, turns, start);
            for changed in [38, 45, 56] {
                let rebuilt = thrown(Throwaway::Edit(changed), turns, start);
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
    // Won in turns, new decks stop giving points where a win against an
    // Unranked deck rounds to none.
    let end = thrown(Throwaway::New, true, [1500, 1500])[2];
    assert!(
        (UNRANKED_DECK + 600..UNRANKED_DECK + 700).contains(&end),
        "{end}"
    );
}

#[test]
#[ignore = "prints what partners gain by losing on purpose; run with --ignored --nocapture"]
fn partners_who_lose_on_purpose() {
    const MARKS: [i64; 3] = [200, 1000, 2000];
    let lists = [
        ("new deck", Throwaway::New),
        ("38 of 75 changed", Throwaway::Edit(38)),
        ("20 of 75 changed", Throwaway::Edit(20)),
        ("1 of 75 changed", Throwaway::Edit(1)),
    ];
    let rules = [
        ("own Elo", Rule::OwnElo),
        ("whole", Rule::Whole),
        ("production", Rule::Production),
        ("source pays", Rule::SourcePays),
    ];
    println!("real deck of the first partner after {MARKS:?} thrown games");
    for start in [[1500, 1500], [1500, 2000], [2000, 2000]] {
        for turns in [false, true] {
            for (list, kind) in lists {
                for kept in [1, 15] {
                    print!("{start:?} turns {turns:5} {list:16} kept {kept:2}:");
                    for (name, rule) in rules {
                        let table = Table {
                            kind,
                            rule,
                            turns,
                            kept,
                        };
                        print!(" {name} {:?}", table.play(start, &MARKS));
                    }
                    println!();
                }
            }
        }
    }
}
