//! Settlements that meet: two at once for the same account, one that ends
//! after its season did, and a streak whose opponents include the current one.
use super::{
    AccountStore, DbBackend, Outcome, PoolEntry, Statement, Table, Uuid, api, entries, field,
    next_season,
};
use central_api::ranked::Response;
use sea_orm::{ConnectionTrait, TransactionTrait};
use std::time::Duration;

pub(super) async fn run(table: &Table<'_>) {
    // A list with a record, whose second result would overwrite the first, and
    // one neither match has registered yet.
    at_once(table, entries(0)).await;
    let new = PoolEntry {
        card: [31; 32],
        copies: 60,
    };
    at_once(table, vec![new]).await;
    after_the_season(table).await;
}

async fn games(table: &Table<'_>, seat: usize) -> [i32; 2] {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT (SELECT MAX(games) FROM central_identity.ranked_ratings
                     WHERE account_id=$1 AND format='commander') AS pilot,
                    (SELECT SUM(games)::integer FROM (SELECT MAX(games) AS games
                     FROM central_identity.ranked_deck_ratings
                     WHERE account_id=$1 AND format='commander' GROUP BY version) d) AS decks",
            vec![table.accounts[seat].into()],
        ))
        .await
        .unwrap()
        .unwrap();
    [field(&row, "pilot"), field(&row, "decks")]
}

/// Two matches of the same accounts settle at once. Both count, and a new list
/// is registered once. (An AI may play several matches at a time.)
async fn at_once(table: &Table<'_>, list: Vec<PoolEntry>) {
    let before = [games(table, 0).await, games(table, 1).await];
    let running = [
        table.start([list.clone(), entries(0)]).await,
        table.start([list, entries(0)]).await,
    ];
    // Hold both at their first receipt, so that neither can commit before the
    // other has read what it needs.
    let gate = table.db.begin().await.unwrap();
    gate.execute_unprepared("LOCK TABLE central_identity.ranked_receipts IN SHARE MODE")
        .await
        .unwrap();
    let open = async {
        tokio::time::sleep(Duration::from_millis(700)).await;
        gate.commit().await.unwrap();
    };
    tokio::join!(
        table.finish(running[0], Outcome::FirstWins),
        table.finish(running[1], Outcome::FirstWins),
        open
    );
    let after = [games(table, 0).await, games(table, 1).await];
    assert_eq!(after, before.map(|seat| seat.map(|games| games + 2)));
}

async fn standing(store: &AccountStore, account: Uuid) -> api::Standing {
    let Response::Profile { formats, .. } = store
        .ranked(
            None,
            api::Request::Profile {
                target: api::ProfileTarget::Account(*account.as_bytes()),
                season: None,
            },
        )
        .await
        .expect("a season's figures are never negative")
    else {
        panic!("expected a profile")
    };
    formats
        .into_iter()
        .find(|s| s.format == api::Format::Commander && s.deck.is_none())
        .unwrap()
}

/// The account's row on the running season's board of players.
async fn on_the_board(store: &AccountStore, account: Uuid) -> api::Standing {
    let mut found = Vec::new();
    for league in [
        api::League::Paper,
        api::League::Wood,
        api::League::Iron,
        api::League::Bronze,
        api::League::Silver,
        api::League::Gold,
    ] {
        let request = api::Request::Board {
            season: None,
            format: api::Format::Commander,
            track: api::Track::Player,
            league,
            division: None,
            after: None,
            players: api::ai::BoardPlayers::Everyone,
        };
        let Response::Board { entries, .. } = store
            .ranked(None, request)
            .await
            .expect("one account's figures never close the board to everyone")
        else {
            panic!("expected a board")
        };
        let rows = entries
            .into_iter()
            .filter(|row| row.account == *account.as_bytes());
        found.extend(rows.map(|row| row.standing));
    }
    assert_eq!(found.len(), 1);
    found.remove(0)
}

/// A match that ends after its account has already played in the next season
/// counts there. Counted in the season it began in, the closed season had
/// more results than the running one. The profile then showed no game of the
/// running season, and the board, whose figures are the career less the season
/// before, fell below zero and answered nobody.
async fn after_the_season(table: &Table<'_>) {
    let late = table.start([entries(0), entries(0)]).await;
    next_season(table.db, "Scoring era three").await;
    table.play([entries(0), entries(0)], Outcome::Draw).await;
    let career = standing(table.store, table.accounts[0]).await.career.games;
    table.finish(late, Outcome::FirstWins).await;
    assert_eq!(
        on_the_board(table.store, table.accounts[0]).await,
        standing(table.store, table.accounts[0]).await
    );
    let now = standing(table.store, table.accounts[0]).await;
    assert_eq!((now.games, now.wins, now.draws), (2, 1, 1));
    assert_eq!(now.career.games, career + 1);
}
