//! Games between the same two accounts in a week count for their decks in full
//! up to the tenth, half up to the twentieth, a quarter up to the thirtieth and
//! then not at all, for the winner and the loser alike, but that a person's win
//! brings their deck one point always (`wins.rs`). One that counts nothing does
//! not count for a placement either.
use super::{
    DbBackend, DeckResult, League, Outcome, PoolEntry, PreviewSource, Statement, Table, api,
    entries, field, next_season, settlement,
};
use crate::config;
use sea_orm::{ConnectionTrait, TransactionTrait, Value};

/// The deck these tests are about.
const DECK: u8 = 0x7e;

/// A deck no other test plays, with this card in one of its 100 places.
fn own(card: u8) -> Vec<PoolEntry> {
    let entry = |card, copies| PoolEntry {
        card: [card; 32],
        copies,
    };
    if card == DECK {
        vec![entry(card, 100)]
    } else {
        vec![entry(card, 1), entry(DECK, 99)]
    }
}

/// The games the two accounts have behind them in this week.
#[derive(Clone, Copy)]
struct Earlier {
    games: i32,
    /// Settled this long before the week began; "0" is its first instant.
    before: &'static str,
    format: &'static str,
}

const fn earlier(games: i32) -> Earlier {
    Earlier {
        games,
        before: "0",
        format: "commander",
    }
}

async fn sql(table: &Table<'_>, text: &str, values: Vec<Value>) -> u64 {
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            text,
            values,
        ))
        .await
        .unwrap()
        .rows_affected()
}

/// Date the two accounts' latest games as told and all others to a week before.
async fn date(table: &Table<'_>, earlier: Earlier) {
    table.apart(0).await;
    let dated = sql(
        table,
        "UPDATE central_identity.ranked_receipts r
         SET settled_at=date_trunc('week',clock_timestamp(),'UTC')-$4::interval,format=$5
         WHERE match_id IN (SELECT match_id FROM central_identity.ranked_receipts
             WHERE account_id=$1 AND opponent_id=$2
             ORDER BY settled_at DESC,match_id DESC LIMIT $3)",
        vec![
            table.accounts[0].into(),
            table.accounts[1].into(),
            earlier.games.into(),
            earlier.before.into(),
            earlier.format.into(),
        ],
    )
    .await;
    assert_eq!(dated, 2 * u64::try_from(earlier.games).unwrap());
}

/// Measure within one week: once more if Monday midnight UTC passed meanwhile.
async fn in_one_week<T>(table: &Table<'_>, measure: impl AsyncFn() -> T) -> T {
    loop {
        let week = table.week().await;
        let seen = measure().await;
        if table.week().await == week {
            return seen;
        }
    }
}

/// The deck results of a game after these.
async fn after(
    table: &Table<'_>,
    earlier: Earlier,
    list: Vec<PoolEntry>,
    outcome: Outcome,
) -> [DeckResult; 2] {
    date(table, earlier).await;
    let running = table.start([list, entries(0)]).await;
    table.finish(running, outcome).await;
    [
        table.receipt_of(running.0, 0).await.2,
        table.receipt_of(running.0, 1).await.2,
    ]
}

/// A win of either deck after these games: together they gain this many points.
/// For placed decks counted in full that is 24, whatever both stand at. The
/// loser loses no more than the winner gains, a person less (`losses.rs`).
/// Returned is what winner and loser move by, for a win of the first seat and of
/// the second.
async fn moves(table: &Table<'_>, earlier: Earlier, points: i32) -> [[i32; 2]; 2] {
    let [first, second] = both_ways(table, earlier).await;
    let near = |by: i32| (by - points).abs() <= points.min(2);
    assert!(
        near(first[0] + second[0]),
        "{first:?} {second:?} and not {points} after {}",
        earlier.games
    );
    for [won, lost] in [first, second] {
        assert!((0..=won).contains(&-lost), "{won} {lost}");
        assert_eq!(won == 0, lost == 0, "{won} {lost}");
    }
    [first, second]
}

/// What winner and loser move by after these games, as [`moves`].
async fn both_ways(table: &Table<'_>, earlier: Earlier) -> [[i32; 2]; 2] {
    in_one_week(table, async || {
        let first = after(table, earlier, own(DECK), Outcome::FirstWins).await;
        let [loser, winner] = after(table, earlier, own(DECK), Outcome::SecondWins).await;
        [first, [winner, loser]].map(|game| game.map(|deck| deck.delta))
    })
    .await
}

pub(super) async fn run(table: &Table<'_>) {
    // Ten games that count in full place the first deck; the other one is.
    for _ in 0..10 {
        table.play([own(DECK), entries(0)], Outcome::Draw).await;
    }
    for (games, points) in [(9, 24), (10, 12), (19, 12), (20, 6), (29, 6)] {
        moves(table, earlier(games), points).await;
    }
    // From there on nobody loses, and a person's win brings its one point.
    assert_eq!(both_ways(table, earlier(30)).await, [[1, 0], [1, 0]]);
    // A game settled at Monday 00:00:00 UTC belongs to the week, as above. One
    // settled a microsecond before does not.
    let sunday = Earlier {
        before: "1 microsecond",
        ..earlier(10)
    };
    moves(table, sunday, 24).await;
    // The count takes in all formats.
    let standard = Earlier {
        format: "standard",
        ..earlier(10)
    };
    moves(table, standard, 12).await;
    sql(
        table,
        "UPDATE central_identity.ranked_receipts r SET format=m.format
         FROM central_identity.ranked_matches m WHERE m.id=r.match_id AND r.account_id=ANY($1)",
        vec![table.accounts.to_vec().into()],
    )
    .await;
    an_ai(table).await;
    half_carried(table).await;
    at_once(table).await;
    placement(table).await;
    // The suites after this one begin their week anew.
    table.apart(0).await;
}

/// An AI player's games count as anyone's, and it loses what the winner gains.
/// Its win brings its deck nothing where the game counts nothing.
async fn an_ai(table: &Table<'_>) {
    let account = || vec![table.accounts[1].into()];
    sql(
        table,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label)
         VALUES ($1,'house','house:repeats','Repeats')",
        account(),
    )
    .await;
    let [[won, lost], _] = moves(table, earlier(10), 12).await;
    assert_eq!(won, -lost);
    assert_eq!(both_ways(table, earlier(30)).await, [[1, 0], [0, 0]]);
    sql(
        table,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
        account(),
    )
    .await;
}

/// The next variant starts lower by what this one really lost.
async fn half_carried(table: &Table<'_>) {
    let start = table.preview_pool(0, own(0x7d)).await;
    let lost = in_one_week(table, async || {
        after(table, earlier(10), own(0x7d), Outcome::SecondWins).await[0].delta
    })
    .await;
    assert!((-12..0).contains(&lost), "{lost}");
    let next = variant_after_the_original(table, 0x7c).await;
    assert_eq!(next, start.elo + lost);
    // A game that counts nothing takes nothing from the next one either.
    let none = in_one_week(table, async || {
        after(table, earlier(30), own(0x7c), Outcome::SecondWins).await[0].delta
    })
    .await;
    assert_eq!(none, 0);
    assert_eq!(variant_after_the_original(table, 0x7b).await, next);
}

/// Where this variant starts once the original was played last and did not
/// move: only what the variants before it lost lowers its start then.
async fn variant_after_the_original(table: &Table<'_>, card: u8) -> i32 {
    let still = in_one_week(table, async || {
        after(table, earlier(30), own(DECK), Outcome::Draw).await[0].delta
    })
    .await;
    assert_eq!(still, 0);
    table.preview_pool(0, own(card)).await.elo
}

/// Of two results that settle at once one is the earlier game of the other.
async fn at_once(table: &Table<'_>) {
    let own_elo = table.preview_pool(0, own(DECK)).await.elo;
    // The weaker deck wins, so that even a quarter moves both.
    let outcome = if own_elo < table.preview_pool(1, entries(0)).await.elo {
        Outcome::FirstWins
    } else {
        Outcome::SecondWins
    };
    let met = async |games: i32| {
        in_one_week(table, async || {
            date(table, earlier(games)).await;
            settlement::meet(table, own(DECK), outcome).await
        })
        .await
        .map(|seats| seats.map(|[_, [from, to]]| (to - from).abs()))
    };
    let [full, half] = met(9).await;
    // What the loser pays has a limit of its own.
    let winner = usize::from(outcome == Outcome::SecondWins);
    let (full, half) = (full[winner], half[winner]);
    assert!((full - 2 * half).abs() <= 2 && half > 2, "{full} {half}");
    let [quarter, none] = met(29).await;
    assert!(quarter.iter().all(|by| *by > 0), "{quarter:?}");
    assert_eq!([none[winner], none[1 - winner]], [1, 0]);
}

/// The new deck's row on the board of its league.
async fn on_the_board(table: &Table<'_>, league: League, elo: i32) -> Vec<api::Standing> {
    let request = api::Request::Board {
        season: None,
        format: api::Format::Commander,
        track: api::Track::Deck,
        league,
        division: None,
        after: None,
        players: api::ai::BoardPlayers::Everyone,
    };
    let api::Response::Board { entries, .. } = table.store.ranked(None, request).await.unwrap()
    else {
        panic!("expected a board")
    };
    entries
        .into_iter()
        .filter(|row| row.account == *table.accounts[0].as_bytes() && row.standing.elo == elo)
        .map(|row| row.standing)
        .collect()
}

/// The badges the first account's decks have earned in the lowest league,
/// which is what the store keeps for an Unranked deck.
async fn lowest_badges(table: &Table<'_>) -> i64 {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT count(*) AS n FROM central_identity.ranked_badge_peaks
             WHERE account_id=$1 AND track='deck' AND format='commander' AND league=0",
            vec![table.accounts[0].into()],
        ))
        .await
        .unwrap()
        .unwrap();
    field(&row, "n")
}

/// Between the migration and its grants the service before it still settles,
/// without a right to the table it does not know.
async fn before_the_grants(table: &Table<'_>, elo: i32) {
    let table_right = async |change: &str| {
        let text = format!("{change} central_runtime");
        table.db.execute_unprepared(&text).await.unwrap();
    };
    let service =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    let settling = service.begin().await.unwrap();
    // Nothing between the two can panic, so the right always comes back.
    table_right("REVOKE SELECT ON central_identity.ranked_deck_uncounted FROM").await;
    let settled = settling
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.ranked_deck_ratings SET games=games+1,draws=draws+1
             WHERE account_id=$1 AND format='commander' AND elo=$2",
            vec![table.accounts[0].into(), elo.into()],
        ))
        .await;
    let ended = settling.rollback().await;
    table_right("GRANT SELECT ON central_identity.ranked_deck_uncounted TO").await;
    ended.unwrap();
    assert!(settled.unwrap().rows_affected() > 0);
}

/// A game that counts nothing is among a deck's games but not among the ten of
/// its placement, wherever that is read and across the end of a season.
async fn placement(table: &Table<'_>) {
    let list = |copies: u16| {
        let entry = |card, copies| PoolEntry {
            card: [card; 32],
            copies,
        };
        let mut list = vec![entry(0x6c, copies)];
        if copies < 100 {
            list.push(entry(0x6d, 100 - copies));
        }
        list
    };
    let badges = lowest_badges(table).await;
    let first = in_one_week(table, async || {
        after(table, earlier(30), list(100), Outcome::SecondWins).await[0]
    })
    .await;
    assert_eq!(
        (first.elo, first.delta, first.placement_games),
        (1750, 0, 0)
    );
    assert_eq!(first.after.league, League::Unranked);
    for counted in 1..10 {
        if counted == 5 {
            next_season(table.db, "Scoring era five").await;
        }
        let id = table.play([list(100), entries(0)], Outcome::Draw).await;
        let deck = table.receipt_of(id, 0).await.2;
        assert_eq!(deck.placement_games, counted);
        assert_eq!(deck.after.league, League::Unranked);
    }
    let shown = table.preview_pool(0, list(100)).await;
    assert_eq!(
        (shown.source, shown.placement_games, shown.rank.league),
        (PreviewSource::Recorded, 9, League::Unranked)
    );
    // An edit takes over the nine.
    let edit = table.preview_pool(0, list(90)).await;
    assert_eq!(
        (edit.placement_games, edit.rank.league),
        (9, League::Unranked)
    );
    let row = on_the_board(table, League::Unranked, shown.elo).await;
    let [row] = row.as_slice() else {
        panic!("one row expected: {row:?}")
    };
    assert!(row.career.games >= 10, "{row:?}");
    assert_eq!(
        (row.placement_games, row.rank.league),
        (9, League::Unranked)
    );
    // Neither a new rank nor a badge is due.
    let due = central_postgres::rerank(table.db, false).await.unwrap();
    assert!(due.iter().all(|rank| {
        (rank.track, rank.account, rank.elo) != ("deck", table.accounts[0], shown.elo)
    }));
    assert_eq!(lowest_badges(table).await, badges);

    before_the_grants(table, shown.elo).await;
    let id = table.play([list(100), entries(0)], Outcome::Draw).await;
    let tenth = table.receipt_of(id, 0).await.2;
    assert_eq!(tenth.placement_games, 10);
    assert!(
        ![League::Unranked, League::Paper].contains(&tenth.after.league),
        "{tenth:?}"
    );
    assert_eq!(lowest_badges(table).await, badges);
    let row = on_the_board(table, tenth.after.league, tenth.elo).await;
    assert_eq!(row.len(), 1, "{row:?}");
    assert_eq!(row[0].placement_games, 10);
    // A placed deck stays placed, and the row counts this one too.
    let further = in_one_week(table, async || {
        after(table, earlier(30), list(100), Outcome::SecondWins).await[0]
    })
    .await;
    assert_eq!(
        (further.elo, further.delta, further.placement_games),
        (tenth.elo, 0, 10)
    );
    assert_eq!(further.after, tenth.after);
    let kept = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT u.games>=2 AND d.games-u.games=10 AS kept
             FROM central_identity.ranked_deck_uncounted u
             JOIN central_identity.ranked_deck_ratings d USING (season_id,format,account_id,version)
             JOIN central_identity.ranked_seasons s ON s.id=u.season_id
             WHERE u.account_id=$1 AND d.elo=$2 AND s.ends_at IS NULL",
            vec![table.accounts[0].into(), tenth.elo.into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert!(field::<bool>(&kept, "kept"));
}
