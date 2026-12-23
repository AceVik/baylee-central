use super::*;

fn deck(elo: i32, progress: i32) -> Deck {
    Deck {
        elo,
        owed: 0,
        progress,
    }
}

/// A version whose games are at these times, sharing `shared` of 75 copies
/// with every other.
fn version(times: &[i64], shared: &[(usize, i32)]) -> Version {
    Version {
        first: times[0],
        lasts: vec![times[times.len() - 1]],
        compared: shared
            .iter()
            .map(|&(other, copies)| (other, (copies, 75)))
            .collect(),
    }
}

fn person(versions: Vec<Version>) -> Account {
    Account {
        versions,
        machine: false,
    }
}

/// An account no version is stored of: its decks count as they were settled.
fn stranger() -> Account {
    person(vec![])
}

fn side(account: usize, list: u8, before: Deck, after: i32) -> Side {
    Side {
        account,
        commitment: vec![list],
        before,
        after,
    }
}

/// A match of the first account's deck, which stood at `elo`, against a placed
/// 1500 deck of the second's, as the earlier rule settled it.
fn game(at: i64, list: u8, elo: i32, progress: i32, won: bool) -> Game {
    let outcome = if won {
        Outcome::FirstWin
    } else {
        Outcome::SecondWin
    };
    let (before, rival) = (deck(elo, progress), deck(1500, 10));
    let after = rules::deck_after_match(before, rival, 0, outcome).elo;
    Game {
        at,
        season: 1,
        sides: [side(0, list, before, after), side(1, 0, rival, 1500)],
        gap: 0,
        outcome,
        earlier: 0,
    }
}

/// The first deck at 1500, then a second one that began at 150.
fn two_decks() -> (Vec<Version>, Vec<Game>) {
    let versions = vec![version(&[1, 2], &[(1, 0)]), version(&[3, 5], &[(0, 0)])];
    let mut games = vec![game(1, 1, 1500, 0, true)];
    games.push(game(2, 1, games[0].sides[0].after, 1, false));
    games.push(game(3, 2, 150, 0, true));
    games.push(game(4, 2, games[2].sides[0].after, 1, true));
    games.push(game(5, 2, games[3].sides[0].after, 2, false));
    (versions, games)
}

/// The first account's decks after the replay.
fn replayed(versions: Vec<Version>, games: &[Game]) -> Vec<Option<Replayed>> {
    replay(&[person(versions), stranger()], games).swap_remove(0)
}

#[test]
fn a_second_deck_is_played_again_from_1750() {
    let (versions, games) = two_decks();
    let decks = replayed(versions, &games);
    let first = decks[0].unwrap();
    assert_eq!(
        (first.meant, first.deck.elo, first.games),
        (false, games[1].sides[0].after, 2)
    );
    let second = decks[1].unwrap();
    // Two wins and a loss against 1500 decks: 1750, 1758, 1765, 1732.
    assert_eq!((second.meant, second.began), (true, 150));
    assert_eq!((second.deck, second.games), (deck(1732, 3), 3));
    assert_eq!(second.anchor, Some(1732));
}

#[test]
fn an_edit_follows_the_deck_it_came_from() {
    let (mut versions, mut games) = two_decks();
    // Of the first deck: an established inheritance, however low it stands.
    versions.push(version(&[6], &[(0, 20), (1, 0)]));
    games.push(game(6, 3, 200, 10, true));
    // Of the second: it began at 150 only because that one did.
    versions.push(version(&[7], &[(0, 0), (1, 74), (2, 0)]));
    games.push(game(7, 4, 150, 3, true));
    let decks = replayed(versions, &games);
    let inherited = decks[2].unwrap();
    assert_eq!(
        (inherited.meant, inherited.deck.elo),
        (false, games[5].sides[0].after)
    );
    let edited = decks[3].unwrap();
    assert!(edited.meant && edited.deck.elo > 1700, "{edited:?}");
    assert_eq!(edited.anchor, None);
}

#[test]
fn a_game_is_tied_by_its_list_its_times_or_its_rating() {
    let (versions, mut games) = two_decks();
    // The middle game of the second deck with a card in the sideboard.
    games[3].sides[0].commitment = vec![9];
    let decks = replayed(versions, &games);
    let (versions, plain) = two_decks();
    assert_eq!(decks, replayed(versions, &plain));
    // Where nothing tells whose game it was it is left out, not guessed.
    games[3].sides[0].before.elo = 777;
    let (versions, _) = two_decks();
    let second = replayed(versions, &games)[1].unwrap();
    assert_eq!((second.deck.elo, second.games), (1725, 2));
}

#[test]
fn a_season_cut_freezes_what_was_played_forty_times() {
    let times: Vec<i64> = (3..43).collect();
    let versions = vec![
        Version {
            lasts: vec![1, 50],
            ..version(&[1], &[(1, 0)])
        },
        version(&times, &[(0, 0)]),
    ];
    let mut games = vec![game(1, 1, 1500, 0, true)];
    let mut elo = 150;
    for (played, at) in (0..).zip(times) {
        games.push(game(at, 2, elo, played.min(10), played % 2 == 0));
        elo = games.last().unwrap().sides[0].after;
    }
    let mut next = game(50, 1, games[0].sides[0].after, 1, true);
    next.season = 2;
    games.push(next);
    let second = replayed(versions, &games)[1].unwrap();
    assert_eq!(second.anchor, Some(second.deck.elo));
    assert!((1480..1650).contains(&second.deck.elo), "{second:?}");
}

/// Two decks at the floor look alike, and a loss there changes neither: sixty
/// of them under a list only one of the two had are nobody's. Then they count
/// as lost, or the deck would rise on the four games that are known.
#[test]
fn a_deck_is_not_lifted_above_what_its_known_games_allow() {
    let versions = vec![
        version(&[1], &[(1, 0), (2, 0)]),
        version(&[2, 70], &[(0, 0), (2, 0)]),
        version(&[3, 71], &[(0, 0), (1, 0)]),
    ];
    let mut games = vec![
        game(1, 1, 1500, 0, true),
        game(2, 2, 150, 10, false),
        game(3, 3, 150, 10, false),
    ];
    games.extend((4..64).map(|at| game(at, 9, 150, 10, false)));
    games.push(game(70, 2, 150, 10, false));
    games.push(game(71, 3, 150, 10, false));
    let second = replayed(versions, &games)[1].unwrap();
    assert_eq!((second.meant, second.games), (true, 2));
    assert!(second.deck.elo > 1700, "{second:?}");
    let bounded = second.with_lost(62 - second.games);
    assert_eq!(bounded.deck.elo, second.deck.elo - 60 * 12);
    assert_eq!(bounded.anchor, Some(bounded.deck.elo));
    assert_eq!(bounded.deck.progress, second.deck.progress);
    assert_eq!(second.with_lost(0), second);
}

#[test]
fn a_repeated_game_counts_as_it_was_settled() {
    let (versions, mut games) = two_decks();
    // The first deck's second game and the second deck's third counted
    // nothing, and the second deck's second one half.
    (games[1].earlier, games[3].earlier, games[4].earlier) = (30, 10, 30);
    let decks = replayed(versions, &games);
    assert_eq!(decks[0].unwrap().deck.progress, 1);
    let second = decks[1].unwrap();
    assert_eq!((second.deck, second.games), (deck(1762, 2), 3));
}

/// Two placed second decks meet after both began at 150: each counts to the
/// other what the replay makes of it. An AI player's counts as stored.
#[test]
fn a_lifted_opponent_counts_with_its_replayed_rating() {
    let low = |account: usize, list: u8| side(account, list, deck(300, 10), 300);
    let versions = || vec![version(&[1], &[(1, 0)]), version(&[2, 3], &[(0, 0)])];
    let first = |account: usize| side(account, 1, deck(1500, 0), 1500);
    let games = [
        Game {
            at: 1,
            season: 1,
            sides: [first(0), first(1)],
            gap: 0,
            outcome: Outcome::Draw,
            earlier: 0,
        },
        Game {
            at: 2,
            season: 1,
            sides: [low(0, 2), low(1, 2)],
            gap: 0,
            outcome: Outcome::FirstWin,
            earlier: 0,
        },
        Game {
            at: 3,
            season: 1,
            sides: [low(0, 2), low(1, 2)],
            gap: 0,
            outcome: Outcome::SecondWin,
            earlier: 0,
        },
    ];
    let elo = |machine| {
        let accounts = [
            person(versions()),
            Account {
                machine,
                ..person(versions())
            },
        ];
        let decks = replay(&accounts, &games);
        [0, 1].map(|account| decks[account][1].unwrap().deck.elo)
    };
    // Even decks: twelve up and twelve down, then nearly the reverse.
    assert_eq!(elo(false), [1749, 1751]);
    // Against an AI player's 300 the win gives nothing and the loss costs all
    // 24; the AI player's own deck meets a person's as replayed.
    assert_eq!(elo(true), [1726, 1750]);
}
