//! What people and AI players win and lose game after game, counted as
//! [`settle`] counts it but without a database: the price of the limits on a
//! person's loss (`docs/ranked.md`, "What a loss costs").

use super::super::rules::tests::placement_study::draw;
use super::players::{Prior, evidence, level};
use super::*;

/// The most games the reader hands out.
const RECENT: usize = 12;
/// Where the opponents stand.
const FIELD: i32 = 1500;

#[derive(Clone)]
struct Seat {
    id: Uuid,
    person: bool,
    player: Player,
    deck: Deck,
    /// The newest first.
    recent: Vec<Prior>,
}

fn seat(id: u32, person: bool, elo: i32) -> Seat {
    Seat {
        id: Uuid::from_u128(id.into()),
        person,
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

/// One game between two accounts that have not met lately.
fn play(seats: [&mut Seat; 2], mark: i16) {
    let players = seats.each_ref().map(|seat| seat.player);
    let decks = seats.each_ref().map(|seat| seat.deck);
    let ids = seats.each_ref().map(|seat| seat.id);
    let people = seats.each_ref().map(|seat| seat.person);
    let gap = public_elo(players[0]) - public_elo(players[1]);
    let upsets = [
        evidence(&seats[0].recent, gap, ids[1]),
        evidence(&seats[1].recent, -gap, ids[0]),
    ];
    let next = rules::settle(players, seen_by(mark), upsets, 0);
    for (at, seat) in seats.into_iter().enumerate() {
        let (gap, mark) = if at == 0 { (gap, mark) } else { (-gap, -mark) };
        let limits = Limits {
            guessed: false,
            lost: if seat.person {
                rules::most_lost(gap, level(&seat.recent))
            } else {
                None
            },
        };
        seat.player = limits.player(players[at], next[at]);
        seat.deck = limits.deck([decks[at], decks[1 - at]], gap, seen_by(mark), 0);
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

/// Wins, an AI's results and what both still owe of unequal points are the
/// same as in the same game without a limit.
#[test]
fn only_what_a_person_loses_changes() {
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
                    near(spared[0].player.score, full[0].player.score);
                    assert_eq!(spared[0].deck, full[0].deck);
                }
            }
        }
    }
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
fn points(rate: f64, below: i32, person: bool) -> f64 {
    // A game depends on those before it by the level and the streak alone.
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
        let of = |recent: &[Prior]| (level(recent), evidence(recent, below, Uuid::nil()));
        let kind = of(&recent);
        match cases.iter_mut().find(|(_, known)| of(known) == kind) {
            Some((sum, _)) => *sum += chance,
            None => cases.push((chance, recent)),
        }
    }
    let after = |recent: &[Prior], mark| {
        let mut me = Seat {
            recent: recent.to_vec(),
            ..seat(1, person, FIELD + below)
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
        let mean = points(0.5, below, true);
        assert!(mean < -2.5, "{mean} at {below}");
    }
    // Two of three, four of five, and nine of ten and more have a ceiling
    // above the same opponents. Above it they lose points.
    for (rate, ceiling) in [
        (0.5, 100),
        (0.67, 300),
        (0.8, 550),
        (0.9, 650),
        (0.95, 1100),
    ] {
        for below in [ceiling, ceiling + 100, 1500] {
            let mean = points(rate, below, true);
            assert!(mean < 0.0, "{mean} at {rate}, {below}");
        }
    }
}

/// How far above its opponents somebody stands after so many games.
fn climb(rate: f64, person: bool, games: [u32; 4]) -> [f64; 4] {
    const CAREERS: u32 = 200;
    let mut sums = [0.0; 4];
    for career in 0..CAREERS {
        let mut seed = (u64::from(career) << 32) + 581;
        let mut me = seat(1, person, FIELD);
        for game in 1..=games[3] {
            let mark = if draw(&mut seed) < rate { 1 } else { -1 };
            play([&mut me, &mut seat(1 + game, false, FIELD)], mark);
            for (sum, _) in sums.iter_mut().zip(games).filter(|(_, at)| *at == game) {
                *sum += me.player.score - f64::from(FIELD);
            }
        }
    }
    sums.map(|sum| sum / f64::from(CAREERS))
}

/// The mean Elo of a new deck after so many games among placed decks at 1,500,
/// its pilot always as strong as the other one.
fn new_deck(rate: f64, person: bool, games: [u32; 3]) -> [f64; 3] {
    const CAREERS: u32 = 1000;
    let mut sums = [0.0; 3];
    for career in 0..CAREERS {
        let mut seed = (u64::from(career) << 32) + 3299;
        let mut me = seat(1, person, FIELD);
        me.deck.elo = rules::UNRANKED_DECK;
        me.deck.progress = 0;
        for game in 1..=games[2] {
            me.player = seat(1, person, FIELD).player;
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
fn ladder(limited: bool, ais: bool, games: [u32; 4]) -> [Vec<Standing>; 4] {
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
                (ai, skill, seat(id, limited && !ai, FIELD))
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
#[ignore = "about ten million synthetic games; run explicitly with --ignored --nocapture"]
fn the_price_of_the_limits() {
    for person in [false, true] {
        println!("Points a game, limits: {person}; opponents 0, 100, 200, 300 and 400 below");
        for rate in [0.5, 0.67, 0.8, 0.9] {
            println!(
                "  {rate}: {:.1?}",
                [0, 100, 200, 300, 400].map(|below| points(rate, below, person))
            );
        }
        for below in [100, 200, 300, 400] {
            let lost = changes(&mut seat(1, person, FIELD), below, &[-1; 5]);
            println!("  five losses in a row to somebody {below} below: {lost:.1?}");
        }
        println!("Elo above the same opponents after 100, 300, 1,000, 3,000 games");
        for rate in [0.5, 0.67, 0.8, 0.9, 0.95] {
            println!(
                "  {rate}: {:.0?}",
                climb(rate, person, [100, 300, 1000, 3000])
            );
        }
        println!("A new deck among placed ones at 1,500 after 10, 100, 300 games");
        for rate in [0.3, 0.4, 0.5, 0.6] {
            println!("  {rate}: {:.0?}", new_deck(rate, person, [10, 100, 300]));
        }
        let endless = (50..100).find(|share| points(f64::from(*share) / 100.0, 3000, person) > 0.0);
        println!("Climbs without end from this share of wins on: {endless:?}");
        for ais in [false, true] {
            println!("A ladder after 100, 300, 1,000, 3,000 games each, with AIs: {ais}");
            for standing in ladder(person, ais, [100, 300, 1000, 3000]) {
                print_ladder(&standing);
            }
        }
    }
}
