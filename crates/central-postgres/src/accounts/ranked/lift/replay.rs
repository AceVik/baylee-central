//! Every settled match of one format, played through again in its order:
//! which decks began at the residue of a complete replacement instead of as
//! the new decks they were, and where the rule of 22.12.2026 would have
//! brought them by the same results.

use super::super::rules::{self, Deck, Line, Outcome, PLACED_AFTER, Relative};
use std::collections::BTreeMap;

/// One account's decks of the format.
pub(super) struct Account {
    /// Its stored versions, in a fixed order; a version's key is its place.
    pub(super) versions: Vec<Version>,
    /// An AI player. Its decks count to their opponents as stored.
    pub(super) machine: bool,
}

/// A stored version.
pub(super) struct Version {
    /// Its first settlement and its last one of each season, in microseconds.
    pub(super) first: i64,
    pub(super) lasts: Vec<i64>,
    /// Shared and larger copies with the account's other versions, by place.
    pub(super) compared: BTreeMap<usize, (i32, i32)>,
}

/// One settled match, the oldest first.
pub(super) struct Game {
    pub(super) at: i64,
    /// When the season it was made in began, in microseconds.
    pub(super) season: i64,
    pub(super) sides: [Side; 2],
    /// The first pilot's Elo less the second's, and the result between them.
    pub(super) gap: i32,
    pub(super) outcome: Outcome,
    /// The two accounts' games in its week before it, as it was settled by;
    /// none under the rule before these counted.
    pub(super) earlier: i32,
}

/// One seat of a match, as it was settled.
pub(super) struct Side {
    /// Its account's place in the list.
    pub(super) account: usize,
    /// The commitment of the registered list. One version can have several (a
    /// card moved to the sideboard), one commitment has one version.
    pub(super) commitment: Vec<u8>,
    /// The deck before the match and its Elo after it.
    pub(super) before: Deck,
    pub(super) after: i32,
}

/// Where a version stands after the replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Replayed {
    pub(super) deck: Deck,
    pub(super) anchor: Option<i32>,
    /// Began as a new deck, or as an edit of one, under the present rule, but
    /// not when it was registered.
    pub(super) meant: bool,
    /// Its settled Elo before its first match.
    pub(super) began: i32,
    /// How many of its matches were found.
    pub(super) games: i32,
}

impl Replayed {
    /// The deck if the games of its record that the replay did not find were
    /// all lost, to decks of its own strength. So it is never lifted above what
    /// the known results allow.
    pub(super) fn with_lost(self, missing: i32) -> Self {
        let deck = (0..missing).fold(self.deck, |deck, _| {
            let even = Deck {
                elo: deck.elo,
                owed: 0,
                progress: PLACED_AFTER,
            };
            let lost = rules::deck_after_match(deck, even, 0, Outcome::SecondWin);
            Deck {
                progress: deck.progress,
                ..lost
            }
        });
        Self {
            deck,
            anchor: self.anchor.map(|anchor| anchor.min(deck.elo)),
            ..self
        }
    }
}

struct State {
    replayed: Replayed,
    root: Option<usize>,
    /// The season it began in, while its reference follows its Elo.
    follows: Option<i64>,
    season_games: i32,
    played: i64,
    /// Its Elo as settled, to recognize its next match by.
    settled: i32,
}

/// Every version that could be tied to a match, by account and version. The
/// same matches in the same order always give the same answer.
pub(super) fn replay(accounts: &[Account], games: &[Game]) -> Vec<Vec<Option<Replayed>>> {
    let mut books: Vec<_> = accounts.iter().map(Book::new).collect();
    for game in games {
        for side in &game.sides {
            books[side.account].learn(game.at, side);
        }
    }
    for game in games {
        let seats = game
            .sides
            .each_ref()
            .map(|side| books[side.account].sit(game, side));
        let counts = [0, 1].map(|seat| {
            let side = &game.sides[seat];
            books[side.account].counts(seats[seat], side)
        });
        for (seat, at) in seats.into_iter().enumerate() {
            if let Some(at) = at {
                books[game.sides[seat].account].play(at, game, seat, counts[1 - seat]);
            }
        }
    }
    books
        .into_iter()
        .map(|book| {
            let states = book.states.into_iter();
            states
                .map(|state| state.map(|state| state.replayed))
                .collect()
        })
        .collect()
}

/// One account's decks during the replay.
struct Book<'a> {
    account: &'a Account,
    /// The version of every commitment told so far.
    known: BTreeMap<Vec<u8>, usize>,
    states: Vec<Option<State>>,
    season: i64,
}

impl<'a> Book<'a> {
    fn new(account: &'a Account) -> Self {
        Self {
            account,
            known: BTreeMap::new(),
            states: account.versions.iter().map(|_| None).collect(),
            season: i64::MIN,
        }
    }

    /// A version's first match and its last of a season carry its own times,
    /// so their lists are known at once.
    fn learn(&mut self, at: i64, side: &Side) {
        for (place, version) in self.account.versions.iter().enumerate() {
            if at == version.first || version.lasts.contains(&at) {
                self.known.insert(side.commitment.clone(), place);
            }
        }
    }

    /// The version a seat played, ready for the match; None if nothing tells it.
    fn sit(&mut self, game: &Game, side: &Side) -> Option<usize> {
        if game.season > self.season {
            for state in self.states.iter_mut().flatten() {
                if state.season_games >= 40 {
                    state.replayed.anchor = Some(state.replayed.deck.elo);
                }
                state.season_games = 0;
            }
            self.season = game.season;
        }
        let at = self
            .known
            .get(&side.commitment)
            .copied()
            .or_else(|| self.recognize(game.at, side))?;
        self.known.insert(side.commitment.clone(), at);
        let mut state = self.states[at]
            .take()
            .unwrap_or_else(|| self.begin(at, side));
        // Progress as it was then: an inherited one was frozen at registration.
        state.replayed.deck.progress = side.before.progress;
        self.states[at] = Some(state);
        Some(at)
    }

    /// The one version in play that stood where this match found it.
    fn recognize(&self, now: i64, side: &Side) -> Option<usize> {
        let mut found = self.states.iter().enumerate().filter(|(at, state)| {
            state.as_ref().is_some_and(|state| {
                state.settled == side.before.elo
                    && state.replayed.deck.progress.min(PLACED_AFTER) == side.before.progress
                    && self.account.versions[*at]
                        .lasts
                        .iter()
                        .any(|last| *last > now)
            })
        });
        let (at, _) = found.next()?;
        found.next().is_none().then_some(at)
    }

    fn begin(&self, at: usize, side: &Side) -> State {
        let relatives: Vec<_> = self
            .states
            .iter()
            .enumerate()
            .filter_map(|(id, state)| {
                let state = state.as_ref()?;
                let (shared, copies) = *self.account.versions[at].compared.get(&id)?;
                Some(Relative {
                    id,
                    root: state.root,
                    deck: state.replayed.deck,
                    anchor: state.replayed.anchor,
                    played: state.played,
                    shared,
                    copies,
                    // A deck that is lifted was first played before variants carried losses.
                    line: Line {
                        head: id,
                        lost: 0,
                        behind: 0,
                    },
                })
            })
            .collect();
        let entry = rules::enter(&relatives);
        // The account's first deck in a format always started as one, and a
        // list that began no lower than it would now lost nothing.
        let meant = !relatives.is_empty()
            && side.before.elo < entry.deck.elo
            && entry.edit.is_none_or(|edit| {
                self.states[edit.from]
                    .as_ref()
                    .is_some_and(|state| state.replayed.meant)
            });
        let deck = if meant { entry.deck } else { side.before };
        State {
            replayed: Replayed {
                deck,
                anchor: entry.root.is_none().then_some(deck.elo),
                meant,
                began: side.before.elo,
                games: 0,
            },
            root: entry.root,
            follows: entry.root.is_none().then_some(self.season),
            season_games: 0,
            played: 0,
            settled: side.before.elo,
        }
    }

    /// What a seat's deck is to its opponent: where the replay has it if it
    /// is one of those that began too low, else as it was settled.
    fn counts(&self, at: Option<usize>, side: &Side) -> Deck {
        at.and_then(|at| self.states[at].as_ref())
            .map(|state| state.replayed)
            .filter(|replayed| replayed.meant && !self.account.machine)
            .map_or(side.before, |replayed| replayed.deck)
    }

    fn play(&mut self, at: usize, game: &Game, seat: usize, against: Deck) {
        let Some(state) = self.states[at].as_mut() else {
            return;
        };
        let (gap, outcome) = match (seat, game.outcome) {
            (0, outcome) => (game.gap, outcome),
            (_, Outcome::FirstWin) => (-game.gap, Outcome::SecondWin),
            (_, Outcome::SecondWin) => (-game.gap, Outcome::FirstWin),
            (_, Outcome::Draw) => (-game.gap, Outcome::Draw),
        };
        let side = &game.sides[seat];
        let replayed = &mut state.replayed;
        replayed.deck = if replayed.meant {
            rules::deck_after_repeat(replayed.deck, against, gap, outcome, game.earlier)
        } else {
            Deck {
                elo: side.after,
                owed: 0,
                progress: side.before.progress + rules::placement_step(game.earlier),
            }
        };
        if state.follows == Some(self.season) {
            replayed.anchor = Some(replayed.deck.elo);
        }
        replayed.games += 1;
        state.season_games += 1;
        state.played = game.at;
        state.settled = side.after;
    }
}

#[cfg(test)]
mod tests;
