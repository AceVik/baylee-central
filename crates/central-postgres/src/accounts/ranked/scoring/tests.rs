//! What people and AI players win and lose game after game, counted as
//! [`settle`] counts it but without a database: the price of the limits on a
//! person's loss and of what their wins count at least (`docs/gateways/ranked.md`,
//! "What a loss costs a person" and "What a win counts").

use super::super::rules::tests::placement_study::draw;
use super::players::{Prior, evidence, level, row};
use super::*;

/// The most games the reader hands out.
const RECENT: usize = 12;
/// Where the opponents stand.
const FIELD: i32 = 1500;

/// What eases a seat's climb.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Eased {
    /// Nothing, as for an AI player.
    No,
    /// The limits on a loss alone, as for a person until 27.12.2026.
    Losses,
    /// What a win counts as well.
    Both,
}

#[derive(Clone)]
struct Seat {
    id: Uuid,
    person: bool,
    /// Whether the rule on what a win counts holds for this one.
    wins: bool,
    player: Player,
    deck: Deck,
    /// The newest first.
    recent: Vec<Prior>,
}

fn seat(id: u32, person: bool, elo: i32) -> Seat {
    Seat {
        id: Uuid::from_u128(id.into()),
        person,
        wins: person,
        player: Player {
            score: f64::from(elo),
            placement: f64::from(elo),
            allowance: 0.0,
            games: 20,
        },
        deck: Deck {
            elo,
            owed: 0,
            progress: 10,
        },
        recent: Vec::new(),
    }
}

/// Somebody whose climb is eased like this.
fn eased(id: u32, eased: Eased, elo: i32) -> Seat {
    Seat {
        wins: eased == Eased::Both,
        ..seat(id, eased != Eased::No, elo)
    }
}

/// One game between two accounts that have not met lately.
fn play(seats: [&mut Seat; 2], mark: i16) {
    play_after(seats, mark, 0, 0);
}

/// One game between two that have played `today` games within six hours and
/// `week` in this week.
fn play_after(seats: [&mut Seat; 2], mark: i16, today: i32, week: i32) {
    let players = seats.each_ref().map(|seat| seat.player);
    let decks = seats.each_ref().map(|seat| seat.deck);
    let ids = seats.each_ref().map(|seat| seat.id);
    let people = seats.each_ref().map(|seat| seat.person);
    let gap = public_elo(players[0]) - public_elo(players[1]);
    let upsets = [
        evidence(&seats[0].recent, gap, ids[1]),
        evidence(&seats[1].recent, -gap, ids[0]),
    ];
    let next = rules::settle(players, seen_by(mark), upsets, today);
    for (at, seat) in seats.into_iter().enumerate() {
        let (gap, mark) = if at == 0 { (gap, mark) } else { (-gap, -mark) };
        let limits = Limits {
            guessed: false,
            lost: if seat.person {
                rules::most_lost(gap, level(&seat.recent))
            } else {
                None
            },
            won: (seat.wins && mark == 1).then(|| {
                let against = people[1 - at].then_some(ids[1 - at]);
                row(&seat.recent, gap, against)
            }),
        };
        seat.player = limits.player(players[at], next[at]);
        seat.deck = limits.deck([decks[at], decks[1 - at]], gap, seen_by(mark), week);
        seat.recent.insert(
            0,
            Prior {
                opponent: ids[1 - at],
                person: people[1 - at],
                established: true,
                gap,
                result: mark,
            },
        );
        seat.recent.truncate(RECENT);
    }
}

/// What these results in a row change, each against another opponent this far
/// below: the player's points and the deck's.
fn changes(me: &mut Seat, below: i32, marks: &[i16]) -> Vec<(f64, i32)> {
    let step = |(number, mark): (u32, &i16)| {
        let before = (me.player.score, me.deck.elo);
        let mut you = seat(100 + number, false, public_elo(me.player) - below);
        you.deck.elo = me.deck.elo;
        play([&mut *me, &mut you], *mark);
        (me.player.score - before.0, me.deck.elo - before.1)
    };
    (0..).zip(marks).map(step).collect()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1.0e-8, "{got} and not {want}");
}

#[test]
fn a_loss_to_a_stronger_or_an_equal_opponent_costs_five() {
    for (above, full) in [(45, 10.6), (0, 12.0)] {
        let [mut person, mut ai] = [true, false].map(|person| seat(1, person, 1500));
        // Not even losses to weaker opponents before it change that.
        for before in [&[][..], &[-1, -1, -1]] {
            changes(&mut person, 300, before);
            let lost = changes(&mut person, -above, &[-1])[0];
            near(lost.0, -5.0);
            assert_eq!(lost.1, -5);
        }
        let lost = changes(&mut ai, -above, &[-1])[0].0;
        assert!((lost + full).abs() < 0.1, "{lost}");
    }
}

#[test]
fn each_further_loss_to_a_weaker_opponent_costs_more() {
    for below in [300, 200, 100] {
        let [mut person, mut ai] = [true, false].map(|person| seat(1, person, 1500));
        let lost = changes(&mut person, below, &[-1; 5]);
        for (at, most) in [5.0, 10.0, 15.0].into_iter().enumerate() {
            near(lost[at].0, -most);
        }
        // Nobody pays more than an AI in their place.
        let full = changes(&mut ai, below, &[-1; 5]);
        for (person, ai) in lost.iter().zip(&full) {
            assert!(person.0 >= ai.0 && person.1 >= ai.1);
        }
        for at in [3, 4] {
            near(lost[at].0, full[at].0);
        }
        // The streak of surprises counts on beside the level.
        if below == 300 {
            assert!((lost[3].0 + 24.4).abs() < 0.1, "{lost:?}");
        }
    }
    // The deck pays the same number, or less where the rule for decks takes
    // less: beside a pilot 300 above, this one is to win five games of six.
    for (below, want) in [(300, [-5, -10, -15, -20]), (10, [-5, -10, -12, -12])] {
        let lost = changes(&mut seat(1, true, 1500), below, &[-1; 4]);
        let decks: Vec<_> = lost.into_iter().map(|(_, deck)| deck).collect();
        assert_eq!(decks, want);
    }
}

#[test]
fn a_win_between_losses_takes_back_one_step() {
    let mut person = seat(1, true, 1500);
    let game = changes(&mut person, 300, &[-1, -1, 1, -1, -1]);
    for (at, change) in [(0, -5.0), (1, -10.0), (3, -10.0), (4, -15.0)] {
        near(game[at].0, change);
    }
    assert!(game[2].0 > 0.0);
    // One loss after a run of wins costs the least there is.
    let mut person = seat(1, true, 1500);
    near(changes(&mut person, 300, &[1, 1, 1, 1, 1, -1])[5].0, -5.0);
}

/// Nobody holds their level down with one friend or a second account. Which AI
/// player somebody meets is not theirs to choose, so each win over one counts.
#[test]
fn the_same_person_takes_back_one_step_only() {
    // Loses to ever other AI players and in between beats these.
    let lost = |beaten: [(u32, bool); 2]| {
        let mut me = seat(1, true, FIELD);
        let mut lost = Vec::new();
        for at in 0..3 {
            me.player = seat(1, true, FIELD).player;
            changes(&mut me, 300, &[-1]);
            lost.push(f64::from(FIELD) - me.player.score);
            if let Some((id, person)) = beaten.get(at) {
                me.player = seat(1, true, FIELD).player;
                play([&mut me, &mut seat(*id, *person, FIELD - 300)], 1);
            }
        }
        lost
    };
    for (beaten, last) in [
        ([(7, true), (7, true)], 10.0),
        ([(7, true), (8, true)], 5.0),
        ([(7, false), (7, false)], 5.0),
    ] {
        let lost = lost(beaten);
        for (lost, want) in lost.iter().zip([5.0, 5.0, last]) {
            near(*lost, want);
        }
    }
}

/// An AI's results and what both still owe of unequal points are the same as
/// in the same game without the rules for people, and a person's win is the
/// same but for what [`rules::won`] and [`rules::deck_won`] add.
#[test]
fn only_a_persons_own_points_change() {
    for gap in [-400, -100, 0, 45, 200, 300, 500] {
        for before in [&[][..], &[-1], &[-1, -1], &[-1, -1, -1], &[1, 1]] {
            for mark in [1, 0, -1] {
                let [spared, full] = [true, false].map(|person| {
                    let mut me = seat(1, person, FIELD + gap);
                    changes(&mut me, 300, before);
                    let level = me.recent.clone();
                    me = Seat {
                        recent: level,
                        ..seat(1, person, FIELD + gap)
                    };
                    let mut you = seat(2, false, FIELD);
                    play([&mut me, &mut you], mark);
                    [me, you]
                });
                near(spared[1].player.score, full[1].player.score);
                assert_eq!(spared[1].deck, full[1].deck);
                for (spared, full) in spared.iter().zip(&full) {
                    near(spared.player.allowance, full.player.allowance);
                    assert!(spared.player.score >= full.player.score);
                }
                if mark == 1 {
                    let mut old = seat(1, true, FIELD + gap);
                    changes(&mut old, 300, before);
                    let row = row(&old.recent, gap, None);
                    let me = seat(1, true, FIELD + gap);
                    let won = rules::won(me.player, full[0].player, row);
                    near(spared[0].player.score, won.score);
                    assert_eq!(spared[0].deck, rules::deck_won(me.deck, full[0].deck));
                }
            }
        }
    }
}

/// The second and the third win in a row over somebody lower rated bring a
/// person one point more than an AI player, each further one two, until a
/// loss. Whoever loses to them, an AI or a person, loses what they did.
#[test]
fn a_row_of_wins_adds_a_little() {
    let more = |marks: &[i16]| {
        let [person, ai] = [true, false].map(|person| {
            // Always from the same rating, so that nothing else differs.
            let mut me = seat(1, person, FIELD);
            let step = |(at, mark): (u32, &i16)| {
                me = Seat {
                    recent: me.recent.clone(),
                    ..seat(1, person, FIELD)
                };
                let mut you = seat(100 + at, at.is_multiple_of(2), FIELD - 400);
                play([&mut me, &mut you], *mark);
                (me.player.score, you.player.score)
            };
            (0..).zip(marks).map(step).collect::<Vec<_>>()
        });
        let mut more = Vec::new();
        for (person, ai) in person.into_iter().zip(ai) {
            near(person.1, ai.1);
            more.push(person.0 - ai.0);
        }
        more
    };
    for (at, want) in [0.0, 1.0, 1.0, 2.0, 2.0, 2.0].into_iter().enumerate() {
        near(more(&[1; 6])[at], want);
    }
    let broken = more(&[1, 1, 1, 1, -1, 1, 1]);
    for (at, want) in [(3, 2.0), (5, 0.0), (6, 1.0)] {
        near(broken[at], want);
    }
}

/// Two friends do not keep a row up between them, and a win over the same
/// person once more brings no bonus after other wins either.
#[test]
fn the_same_person_lengthens_a_row_once() {
    let gain = |before: &[(u32, bool)], last: (u32, bool)| {
        let mut me = seat(1, true, FIELD);
        for (id, person) in before.iter().chain([&last]) {
            me.player = seat(1, true, FIELD).player;
            play([&mut me, &mut seat(*id, *person, FIELD - 400)], 1);
        }
        me.player.score - f64::from(FIELD)
    };
    let one = gain(&[], (7, true));
    near(gain(&[(7, true); 5], (7, true)), one);
    near(gain(&[(7, true), (8, true)], (9, true)), one + 1.0);
    near(gain(&[(7, true), (8, false), (9, false)], (7, true)), one);
    near(gain(&[(7, false); 3], (7, false)), one + 2.0);
}

/// However far above, however often the two have met: the person's receipt
/// shows a point for the player and one for the deck, and the other one's what
/// it did before. An AI player's win stays as it is.
#[test]
fn every_win_of_a_person_shows() {
    let moved = |person, below, [today, week]: [i32; 2]| {
        let mut seats = [seat(1, person, FIELD), seat(2, true, FIELD - below)];
        // The better deck on the winner's side as well.
        seats[1].deck.elo = FIELD - 1000;
        let before = seats.clone();
        let [me, you] = &mut seats;
        play_after([me, you], 1, today, week);
        [0, 1].map(|at| {
            let elo = |seat: &Seat| (public_elo(seat.player), seat.deck.elo);
            let (from, to) = (elo(&before[at]), elo(&seats[at]));
            (to.0 - from.0, to.1 - from.1)
        })
    };
    for below in [0, 300, 600, 2000] {
        for met in [[0, 0], [2, 12], [4, 29], [4, 30], [4, 300]] {
            let [person, ai] = [true, false].map(|person| moved(person, below, met));
            assert!(person[0].0 >= 1 && person[0].1 >= 1, "{person:?}");
            assert_eq!(person[0].0, ai[0].0.max(1), "{below} {met:?}");
            assert_eq!(person[0].1, ai[0].1.max(1), "{below} {met:?}");
            assert_eq!(person[1], ai[1]);
        }
    }
    // Past the week's games neither deck moves by the rule.
    assert_eq!(moved(false, 2000, [4, 30]), [(0, 0), (0, 0)]);
    assert_eq!(moved(true, 2000, [4, 30]), [(1, 1), (0, 0)]);
}

/// A rating that is still a guess brings ten points at most, in a row too.
#[test]
fn a_guessed_opponent_brings_no_more_in_a_row() {
    let me = seat(1, true, FIELD);
    let won = |guessed, full: f64, row| {
        let limits = Limits {
            guessed,
            lost: Some(5),
            won: Some(row),
        };
        let after = Player {
            score: me.player.score + full,
            ..me.player
        };
        limits.player(me.player, after).score - me.player.score
    };
    near(won(true, 9.5, 4), 10.0);
    near(won(false, 9.5, 4), 11.5);
    near(won(true, 11.0, 4), 10.0);
    near(won(true, 3.0, 4), 5.0);
    near(won(true, 0.1, 1), 1.0);
}

/// Who the rule holds for: a person, for a win alone.
#[test]
fn only_a_win_of_a_person_counts_for_the_row() {
    let recent = &[changes_of(&[1, 1]), changes_of(&[1, 1])];
    let ids = [1, 2].map(Uuid::from_u128);
    let won = |people, seat, gap, mark| {
        let table = league::Table {
            people,
            league: [false; 2],
            capped: [false; 2],
            house: None,
        };
        Limits::of(&table, ids, seat, gap, mark, recent).won
    };
    assert_eq!(won([true, false], 0, 300, 1), Some(3));
    assert_eq!(won([true, true], 0, 300, 1), Some(3));
    assert_eq!(won([true, true], 0, 0, 1), Some(0));
    assert_eq!(won([true, true], 0, 300, 0), None);
    assert_eq!(won([true, true], 0, 300, -1), None);
    assert_eq!(won([true, false], 1, 300, 1), None);
    assert_eq!(won([false, true], 1, 300, 1), Some(3));
}

/// The games behind a person with these results against weaker AI players.
fn changes_of(marks: &[i16]) -> Vec<Prior> {
    let mut me = seat(1, true, FIELD);
    changes(&mut me, 300, marks);
    me.recent
}

/// Over Diamond the relief fades, and from Master on a person loses exactly
/// what an AI player in their place does, so an even game makes no new points.
#[test]
fn from_master_on_a_person_loses_in_full() {
    let lost = |person, elo, below, before: &[i16]| {
        let mut me = seat(1, person, elo);
        changes(&mut me, 300, before);
        let recent = me.recent;
        changes(
            &mut Seat {
                recent,
                ..seat(1, person, elo)
            },
            below,
            &[-1],
        )[0]
    };
    for before in [&[][..], &[-1], &[-1, -1], &[-1, -1, -1]] {
        for below in [-300, 0, 10, 200, 400] {
            for elo in [2240, 2241, 2490, 3000] {
                assert_eq!(
                    lost(true, elo, below, before),
                    lost(false, elo, below, before)
                );
            }
            // The two in the middle of Diamond meet halfway.
            let [low, middle, full] = [(true, 2000), (true, 2120), (false, 2120)]
                .map(|(person, elo)| lost(person, elo, below, before));
            near(middle.0, low.0.midpoint(full.0));
            assert!(full.1 <= middle.1 && middle.1 <= low.1);
        }
    }
    let [mut me, mut you] = [1, 2].map(|id| seat(id, true, 2240));
    play([&mut me, &mut you], 1);
    near(me.player.score + you.player.score, 4480.0);
}

/// With the opponent as far away, a higher rating never makes a loss cheaper.
/// (Against one who stays where they are the full loss itself falls a little
/// from some 220 points on, because a first surprise counts less there.)
#[test]
fn no_loss_gets_cheaper_as_the_rating_rises() {
    for below in [-300, 0, 10, 200, 400] {
        for before in [&[][..], &[-1], &[-1, -1], &[-1, -1, -1]] {
            let mut me = seat(1, true, FIELD);
            changes(&mut me, 300, before);
            let recent = me.recent;
            let mut last = (0.0, 0);
            for elo in 1900..=2300 {
                let mut me = Seat {
                    recent: recent.clone(),
                    ..seat(1, true, elo)
                };
                let (player, deck) = changes(&mut me, below, &[-1])[0];
                assert!(player < last.0 + 1.0e-8, "{player} at {elo}");
                assert!(deck <= last.1, "{deck} at {elo}");
                last = (player, deck);
            }
        }
    }
}

/// The mean points a game of somebody who wins this share of their games
/// against ever new opponents this far below, over every course the twelve
/// games before it can have taken.
fn points(rate: f64, below: i32, ease: Eased) -> f64 {
    // A game depends on those before it by the level, the streak of surprises
    // and the row of wins alone. A row of more than four adds what four do.
    let mut cases: Vec<(f64, Vec<Prior>)> = Vec::new();
    for course in 0..1_u32 << RECENT {
        let mut chance = 1.0;
        let recent: Vec<_> = (0..12_u32)
            .map(|at| {
                let won = course >> at & 1 == 1;
                chance *= if won { rate } else { 1.0 - rate };
                Prior {
                    opponent: Uuid::from_u128(u128::from(10 + at)),
                    person: false,
                    established: true,
                    gap: below,
                    result: if won { 1 } else { -1 },
                }
            })
            .collect();
        let of = |recent: &[Prior]| {
            let streak = evidence(recent, below, Uuid::nil());
            (level(recent), streak, row(recent, below, None).min(4))
        };
        let kind = of(&recent);
        match cases.iter_mut().find(|(_, known)| of(known) == kind) {
            Some((sum, _)) => *sum += chance,
            None => cases.push((chance, recent)),
        }
    }
    let after = |recent: &[Prior], mark| {
        let mut me = Seat {
            recent: recent.to_vec(),
            ..eased(1, ease, FIELD + below)
        };
        play([&mut me, &mut seat(2, false, FIELD)], mark);
        me.player.score - f64::from(FIELD + below)
    };
    cases
        .iter()
        .map(|(chance, recent)| {
            chance * (rate * after(recent, 1) + (1.0 - rate) * after(recent, -1))
        })
        .sum()
}

/// What the rule must not give up: whoever is rated too high comes down.
#[test]
fn nobody_stays_up_without_winning() {
    // Half the games won against opponents far below: clearly down.
    for below in [200, 300, 400] {
        let mean = points(0.5, below, Eased::Both);
        assert!(mean < -2.0, "{mean} at {below}");
    }
    // Two of three, four of five, and nine of ten and a few more have a
    // ceiling above the same opponents. Above it they lose points.
    for (rate, ceiling) in [(0.5, 100), (0.67, 350), (0.8, 600), (0.9, 700), (0.93, 750)] {
        for below in [ceiling, ceiling + 100, 1500] {
            let mean = points(rate, below, Eased::Both);
            assert!(mean < 0.0, "{mean} at {rate}, {below}");
        }
    }
    // With a whole point for the most certain win the ceiling ends here; until
    // 27.12.2026 it did at 96 of a hundred.
    assert!(points(0.94, 1500, Eased::Both) > 0.0);
    assert!(points(0.95, 1500, Eased::Losses) < 0.0);
}

/// How many points somebody has gained after so many games who begins at this
/// Elo and whose opponents all stay this far below it.
fn climb(rate: f64, ease: Eased, [start, below]: [i32; 2], games: [u32; 4]) -> [f64; 4] {
    const CAREERS: u32 = 200;
    let mut sums = [0.0; 4];
    for career in 0..CAREERS {
        let mut seed = (u64::from(career) << 32) + 581;
        let mut me = eased(1, ease, start);
        for game in 1..=games[3] {
            let mark = if draw(&mut seed) < rate { 1 } else { -1 };
            let mut you = seat(1 + game, false, start - below);
            play([&mut me, &mut you], mark);
            for (sum, _) in sums.iter_mut().zip(games).filter(|(_, at)| *at == game) {
                *sum += me.player.score - f64::from(start);
            }
        }
    }
    sums.map(|sum| sum / f64::from(CAREERS))
}

/// The mean Elo of a new deck after so many games among placed decks at 1,500,
/// its pilot always as strong as the other one.
fn new_deck(rate: f64, ease: Eased, games: [u32; 3]) -> [f64; 3] {
    const CAREERS: u32 = 1000;
    let mut sums = [0.0; 3];
    for career in 0..CAREERS {
        let mut seed = (u64::from(career) << 32) + 3299;
        let mut me = eased(1, ease, FIELD);
        me.deck.elo = rules::UNRANKED_DECK;
        me.deck.progress = 0;
        for game in 1..=games[2] {
            me.player = seat(1, true, FIELD).player;
            let mark = if draw(&mut seed) < rate { 1 } else { -1 };
            play([&mut me, &mut seat(1 + game, false, FIELD)], mark);
            for (sum, _) in sums.iter_mut().zip(games).filter(|(_, at)| *at == game) {
                *sum += f64::from(me.deck.elo);
            }
        }
    }
    sums.map(|sum| sum / f64::from(CAREERS))
}

/// Somebody on a ladder: an AI or not, how strong in truth, and their Elo.
type Standing = (bool, f64, i32);

/// Twenty ladders of 60 people each, and with `ais` of as many AI players
/// among them, after so many games each, everybody against somebody near.
fn ladder(ease: Eased, ais: bool, games: [u32; 4]) -> [Vec<Standing>; 4] {
    const SEATS: u32 = 60;
    const LADDERS: u32 = 20;
    let mut standings = [const { Vec::new() }; 4];
    for ladder in 0..LADDERS {
        let mut seed = (u64::from(ladder) << 32) + 1901;
        let deviate = |seed: &mut u64| (0..12).map(|_| draw(seed)).sum::<f64>() - 6.0;
        let kinds = if ais { 2 } else { 1 };
        let mut seats: Vec<_> = (0..SEATS * kinds)
            .map(|id| {
                let skill = f64::from(FIELD) + 210.0 * deviate(&mut seed);
                let ai = id >= SEATS;
                let ease = if ai { Eased::No } else { ease };
                (ai, skill, eased(id, ease, FIELD))
            })
            .collect();
        for game in 1..=games[3] {
            let mut order: Vec<_> = seats
                .drain(..)
                .map(|one| (one.2.player.score + 150.0 * deviate(&mut seed), one))
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            seats.extend(order.into_iter().map(|(_, one)| one));
            for [a, b] in seats.as_chunks_mut::<2>().0 {
                let expected = 0.04 + 0.92 / (1.0 + 10_f64.powf((b.1 - a.1) / 400.0));
                let mark = if draw(&mut seed) < expected { 1 } else { -1 };
                play([&mut a.2, &mut b.2], mark);
            }
            let at = standings.iter_mut().zip(games).find(|(_, at)| *at == game);
            if let Some((standing, _)) = at {
                let elo = |seat: &Seat| public_elo(seat.player);
                standing.extend(
                    seats
                        .iter()
                        .map(|(ai, skill, seat)| (*ai, *skill, elo(seat))),
                );
            }
        }
    }
    standings
}

fn mean(numbers: impl Iterator<Item = f64>) -> f64 {
    let (count, sum) = numbers.fold((0.0, 0.0), |(count, sum), one| (count + 1.0, sum + one));
    sum / count
}

fn print_ladder(standing: &[Standing]) {
    let of = |ai| standing.iter().filter(move |one| one.0 == ai);
    let elo = |ai| mean(of(ai).map(|one| f64::from(one.2)));
    print!("    people {:.0}, AIs {:.0}", elo(false), elo(true));
    for bound in [2240, 2490] {
        let share = |weak: bool| {
            let half = of(false).filter(|one| (one.1 < f64::from(FIELD)) == weak);
            100.0 * mean(half.map(|one| f64::from(u8::from(one.2 >= bound))))
        };
        let skill = mean(of(false).filter(|one| one.2 >= bound).map(|one| one.1));
        print!(
            "; from {bound} on {:.1} % of the stronger half, {:.1} % of the weaker, true {skill:.0}",
            share(false),
            share(true)
        );
    }
    println!();
}

#[test]
#[ignore = "about fifteen million synthetic games; run explicitly with --ignored --nocapture"]
fn the_price_of_the_rules_for_people() {
    const MARKS: [u32; 4] = [100, 300, 1000, 3000];
    for ease in [Eased::No, Eased::Losses, Eased::Both] {
        println!("Points a game, eased: {ease:?}; opponents 0, 100, 200, 300, 400 and 600 below");
        for rate in [0.5, 0.67, 0.8, 0.85, 0.9, 0.95] {
            println!(
                "  {rate}: {:.1?}",
                [0, 100, 200, 300, 400, 600].map(|below| points(rate, below, ease))
            );
        }
        for below in [100, 200, 300, 400] {
            let lost = changes(&mut eased(1, ease, FIELD), below, &[-1; 5]);
            println!("  five losses in a row to somebody {below} below: {lost:.1?}");
        }
        for below in [100, 200, 400, 600, 1000] {
            let won = changes(&mut eased(1, ease, FIELD), below, &[1; 5]);
            println!("  five wins in a row over somebody {below} below: {won:.1?}");
        }
        println!("Elo above the same opponents after {MARKS:?} games");
        for rate in [0.5, 0.67, 0.8, 0.9, 0.95] {
            println!("  {rate}: {:.0?}", climb(rate, ease, [FIELD, 0], MARKS));
        }
        println!("Gained from 1,700 on against opponents who stay this far below that");
        for (below, expected) in [(200, 0.739), (400, 0.876), (600, 0.932)] {
            for rate in [0.85, 0.9, 0.95, expected] {
                let gained = climb(rate, ease, [1700, below], MARKS);
                println!("  {below} below, {rate}: {gained:.0?}");
            }
        }
        println!("A new deck among placed ones at 1,500 after 10, 100, 300 games");
        for rate in [0.3, 0.4, 0.5, 0.6] {
            println!("  {rate}: {:.0?}", new_deck(rate, ease, [10, 100, 300]));
        }
        for rate in [0.5, 0.67, 0.8, 0.85, 0.9, 0.93, 0.95] {
            let stop = (0..60).find(|at| points(rate, 50 * at, ease) < 0.0);
            let stop = stop.map(|at| 50 * at);
            println!("  {rate} stops this far above opponents at 1,500: {stop:?}");
        }
        let endless = (50..100).find(|share| points(f64::from(*share) / 100.0, 3000, ease) > 0.0);
        println!("Climbs without end from this share of wins on: {endless:?}");
        for ais in [false, true] {
            println!("A ladder after {MARKS:?} games each, with AIs: {ais}");
            for standing in ladder(ease, ais, MARKS) {
                print_ladder(&standing);
            }
        }
    }
}
