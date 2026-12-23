//! Staged edits never beat the direct one, and returns resume the version.

use super::{
    Deck, Line, Outcome, Relative, SEEDS, UNRANKED_DECK, Variant, deck_after_match, deck_start,
    draw, enter, lost_after,
};
use std::{cmp::Ordering, collections::BTreeMap};

// First 60 slots are main, last 15 are sideboard. Repeated identities exercise copy-counting.
type List = [u16; 75];
type Record = (i32, i32);

fn base() -> List {
    std::array::from_fn(|i| u16::try_from(i / 3).unwrap())
}

fn edited(count: usize) -> List {
    let mut cards = base();
    for card in &mut cards[..count] {
        *card += 100;
    }
    cards
}

fn key(mut list: List) -> List {
    list.sort_unstable();
    list
}

fn shared(first: List, second: List) -> u16 {
    let (first, second) = (key(first), key(second));
    let (mut i, mut j, mut common) = (0, 0, 0);
    while i < first.len() && j < second.len() {
        match first[i].cmp(&second[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => {
                common += 1;
                i += 1;
                j += 1;
            }
        }
    }
    common
}

fn distance(first: List, second: List) -> f64 {
    f64::from(75 - shared(first, second)) / 75.0
}

/// One account's versions around a reference that is never rebased.
struct Book {
    anchor: i32,
    versions: BTreeMap<List, Version>,
    /// What the variants of a deck have lost, by the version its line began with.
    lost: BTreeMap<List, i32>,
    played: i64,
}

struct Version {
    deck: Deck,
    played: i64,
    root: Option<List>,
    variant: Option<Variant<List>>,
}

impl Book {
    fn new(anchor: i32) -> Self {
        Self {
            anchor,
            versions: BTreeMap::from([(
                key(base()),
                Version {
                    deck: Deck {
                        elo: anchor,
                        owed: 0,
                        progress: 40,
                    },
                    played: 0,
                    root: None,
                    variant: None,
                },
            )]),
            lost: BTreeMap::new(),
            played: 0,
        }
    }

    fn open(&mut self, list: List) -> Record {
        let list = key(list);
        if !self.versions.contains_key(&list) {
            let relatives: Vec<_> = self
                .versions
                .iter()
                .map(|(id, version)| {
                    let head = version.variant.map_or(*id, |variant| variant.of);
                    let start = version.variant.map_or(0, |variant| variant.start);
                    Relative {
                        id: *id,
                        root: version.root,
                        deck: version.deck,
                        anchor: (*id == key(base())).then_some(self.anchor),
                        played: version.played,
                        shared: i32::from(shared(*id, list)),
                        copies: 75,
                        line: Line {
                            head,
                            lost: self.lost.get(&head).copied().unwrap_or(0),
                            behind: (start - version.deck.elo).max(0),
                        },
                    }
                })
                .collect();
            let entry = enter(&relatives);
            self.versions.insert(
                list,
                Version {
                    deck: entry.deck,
                    played: 0,
                    root: entry.root,
                    variant: entry.variant,
                },
            );
        }
        let deck = self.versions[&list].deck;
        (deck.elo, deck.progress)
    }

    fn play(&mut self, list: List, against: i32, outcome: Outcome) -> Record {
        self.open(list);
        self.played += 1;
        let version = self.versions.get_mut(&key(list)).unwrap();
        let before = version.deck.elo;
        version.deck = deck_after_match(version.deck, placed(against), 0, outcome);
        version.played = self.played;
        if let Some(variant) = version.variant {
            let carried = self.lost.entry(variant.of).or_default();
            *carried = lost_after(*carried, variant.start, before, version.deck.elo);
        }
        (version.deck.elo, version.deck.progress)
    }
}

fn placed(elo: i32) -> Deck {
    Deck {
        elo,
        owed: 0,
        progress: 10,
    }
}

fn result(seed: &mut u64) -> Outcome {
    if draw(seed) < 0.5 {
        Outcome::FirstWin
    } else {
        Outcome::SecondWin
    }
}

#[test]
#[ignore = "run alongside the production placement population study"]
fn staged_edits_and_returns() {
    let (mut resumes, mut matches, mut controls) = (0, 0, Vec::new());
    for mut seed in SEEDS {
        for anchor in [1000, 1500, 1900] {
            for changes in 1..=75 {
                let (mut direct, mut staged) = (Book::new(anchor), Book::new(anchor));
                for _ in 0..10 {
                    let outcome = result(&mut seed);
                    direct.play(base(), 1500, outcome);
                    staged.play(base(), 1500, outcome);
                    matches += 2;
                }
                let original = direct.open(base());
                let (mut previous_list, mut previous_elo) = (base(), anchor.min(original.0));
                for changed in (1..changes).step_by(3) {
                    let list = edited(changed);
                    let outcome = result(&mut seed);
                    staged.play(list, 1500, outcome);
                    let naive_start = deck_start(previous_elo, distance(previous_list, list));
                    let naive = Deck {
                        elo: naive_start,
                        owed: 0,
                        progress: 0,
                    };
                    previous_elo = deck_after_match(naive, placed(1500), 0, outcome).elo;
                    previous_list = list;
                    matches += 1;
                }
                let final_list = edited(changes);
                let inherited = direct.open(final_list);
                // Steps on the way never start the final list higher.
                assert!(staged.open(final_list).0 <= inherited.0);
                if changes == 75 {
                    // A deck of its own at once, the same deck card by card.
                    assert_eq!(inherited, (UNRANKED_DECK, 0));
                    controls.push(
                        deck_start(previous_elo, distance(previous_list, final_list))
                            - staged.open(final_list).0,
                    );
                }
                for _ in 0..10 {
                    let outcome = result(&mut seed);
                    assert!(
                        staged.play(final_list, 1500, outcome).0
                            <= direct.play(final_list, 1500, outcome).0
                    );
                    matches += 2;
                }
                let saved = direct.open(final_list);
                let mut sideboard_swap = final_list;
                sideboard_swap.rotate_right(15);
                assert_eq!(staged.open(base()), original);
                assert_eq!(direct.open(sideboard_swap), saved);
                assert!(saved.1 >= 10);
                resumes += 2;
            }
        }
    }
    controls.sort_unstable();
    println!(
        "{matches} match outcomes, {resumes} verified returns / sideboard swaps. Median full-rebuild advantage of naive predecessor scoring: {} Elo",
        controls[controls.len() / 2]
    );
}
