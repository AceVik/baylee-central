//! A deck ladder whose pilots keep bringing new decks, under the rule before
//! 22.12.2026 and under the production one.

use super::{Deck, Outcome, SEEDS, UNRANKED_DECK, deck_after_match, deck_start, draw, player};
use super::{Player, queue_elo, rounded, settle};

const PILOTS: usize = 60;
const ROUNDS: usize = 100;
const SEASONS: usize = 8;
const POPULATIONS: u64 = 20;

#[derive(Clone, Copy)]
enum Rule {
    /// The first deck of an account at 1500, every later one at the residue of
    /// a complete replacement; its own Elo counts from the first game on.
    Before,
    Production,
}

impl Rule {
    fn start(self, first: bool) -> i32 {
        match (self, first) {
            (Self::Production, _) => UNRANKED_DECK,
            (Self::Before, true) => 1500,
            (Self::Before, false) => deck_start(1500, 1.0),
        }
    }

    fn after(self, deck: Deck, against: Deck, gap: i32, outcome: Outcome) -> Deck {
        // The earlier rule knew only one kind of opponent.
        let against = match self {
            Self::Production => against,
            Self::Before => Deck {
                progress: 10,
                ..against
            },
        };
        deck_after_match(deck, against, gap, outcome)
    }
}

struct Pilot {
    skill: f64,
    rating: Player,
    /// Each deck with its strength beside the pilot's.
    decks: Vec<(Deck, f64)>,
    current: usize,
}

/// A roughly normal deviate: the sum of twelve uniform draws.
fn deviate(seed: &mut u64) -> f64 {
    (0..12).map(|_| draw(seed)).sum::<f64>() - 6.0
}

fn index(seed: &mut u64, len: usize) -> usize {
    let place = draw(seed) * f64::from(u32::try_from(len).unwrap());
    usize::try_from(rounded(place.floor()))
        .unwrap()
        .min(len - 1)
}

fn round(rule: Rule, pilots: &mut [Pilot], seed: &mut u64) {
    for pilot in &mut *pilots {
        let choice = draw(seed);
        if pilot.decks.is_empty() || choice < 0.02 {
            let elo = rule.start(pilot.decks.is_empty());
            let strength = 90.0 * deviate(seed);
            pilot.current = pilot.decks.len();
            let deck = Deck {
                elo,
                owed: 0,
                progress: 0,
            };
            pilot.decks.push((deck, strength));
        } else if choice < 0.04 {
            pilot.current = index(seed, pilot.decks.len());
        }
    }
    let mut order: Vec<_> = pilots
        .iter()
        .enumerate()
        .map(|(at, pilot)| {
            let near = f64::from(queue_elo(pilot.rating)) + 150.0 * deviate(seed);
            (near, at)
        })
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in order.as_chunks::<2>().0 {
        let seats = [pair[0].1, pair[1].1];
        let strength = seats.map(|at| pilots[at].skill + pilots[at].decks[pilots[at].current].1);
        let expected = 1.0 / (1.0 + 10_f64.powf((strength[1] - strength[0]) / 400.0));
        let outcomes = if draw(seed) < expected {
            [Outcome::FirstWin, Outcome::SecondWin]
        } else {
            [Outcome::SecondWin, Outcome::FirstWin]
        };
        let ratings = seats.map(|at| pilots[at].rating);
        let gap = rounded(ratings[0].score) - rounded(ratings[1].score);
        let settled = settle(ratings, outcomes[0], [0; 2], 0);
        let decks = seats.map(|at| pilots[at].decks[pilots[at].current].0);
        for seat in 0..2 {
            let gap = if seat == 0 { gap } else { -gap };
            let deck = rule.after(decks[seat], decks[1 - seat], gap, outcomes[seat]);
            let pilot = &mut pilots[seats[seat]];
            pilot.rating = settled[seat];
            pilot.decks[pilot.current].0 = deck;
        }
    }
}

/// The mean Elo of placed decks after each season.
fn seasons(rule: Rule) -> Vec<f64> {
    let mut sums = vec![(0.0, 0.0); SEASONS];
    for base in SEEDS {
        for population in 0..POPULATIONS {
            let mut seed = base << 40 | population;
            let mut pilots: Vec<_> = (0..PILOTS)
                .map(|_| Pilot {
                    skill: 1500.0 + 210.0 * deviate(&mut seed),
                    rating: player(1500, 0),
                    decks: Vec::new(),
                    current: 0,
                })
                .collect();
            for sum in &mut sums {
                for _ in 0..ROUNDS {
                    round(rule, &mut pilots, &mut seed);
                }
                for (deck, _) in pilots.iter().flat_map(|pilot| &pilot.decks) {
                    if deck.progress >= 10 {
                        sum.0 += f64::from(deck.elo);
                        sum.1 += 1.0;
                    }
                }
            }
        }
    }
    sums.into_iter().map(|(elo, decks)| elo / decks).collect()
}

#[test]
#[ignore = "2 x 5,760,000 synthetic games; run explicitly with --ignored --nocapture"]
fn new_decks_neither_sink_nor_inflate_the_ladder() {
    let [before, production] = [Rule::Before, Rule::Production].map(seasons);
    println!("mean Elo of placed decks by season, before: {before:.0?}");
    println!("mean Elo of placed decks by season, production: {production:.0?}");
    assert!(before[SEASONS - 1] < before[0] / 2.0);
    assert!(
        production
            .iter()
            .all(|mean| (1600.0..f64::from(UNRANKED_DECK) + 20.0).contains(mean))
    );
}
