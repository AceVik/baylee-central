//! Settlements that meet: two at once for the same account, one that ends
//! after its season did, and the first one after a season's end, which freezes
//! what the account's decks pass on.
use super::{
    AccountStore, DbBackend, Outcome, PoolEntry, PreviewSource, Statement, Table, Uuid, api,
    entries, field, next_season,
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
    out_of_turn(table).await;
    after_the_season(table).await;
    season_cut(table).await;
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

/// What a match changed: player and deck Elo before and after, of both seats.
pub(super) async fn moves(table: &Table<'_>, id: Uuid) -> [[[i32; 2]; 2]; 2] {
    let mut seats = [[[0; 2]; 2]; 2];
    for (seat, moved) in seats.iter_mut().enumerate() {
        let row = table
            .db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT elo,delta,(deck_result->>'elo')::integer AS deck,(deck_result->>'delta')::integer AS deck_delta
                 FROM central_identity.ranked_receipts WHERE match_id=$1 AND account_id=$2",
                vec![id.into(), table.accounts[seat].into()],
            ))
            .await
            .unwrap()
            .unwrap();
        *moved = [("elo", "delta"), ("deck", "deck_delta")].map(|(elo, delta)| {
            let after: i32 = field(&row, elo);
            [after - field::<i32>(&row, delta), after]
        });
    }
    seats
}

/// Whether the first match was settled before the second, by their receipts.
async fn in_order(table: &Table<'_>, matches: [Uuid; 2]) -> bool {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT MAX(settled_at) FILTER (WHERE match_id=$1)
                 < MIN(settled_at) FILTER (WHERE match_id=$2) AS earlier
             FROM central_identity.ranked_receipts WHERE match_id IN ($1,$2)",
            matches.map(Into::into).to_vec(),
        ))
        .await
        .unwrap()
        .unwrap();
    field(&row, "earlier")
}

/// Wait until this many other transactions wait for a lock.
async fn waiting(table: &Table<'_>, transactions: i64) {
    for _ in 0..2000 {
        let row = table
            .db
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT COUNT(DISTINCT pid) AS n FROM pg_catalog.pg_locks WHERE NOT granted",
            ))
            .await
            .unwrap()
            .unwrap();
        if field::<i64>(&row, "n") >= transactions {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{transactions} settlements never met");
}

/// Two matches of the same accounts settle at once. Both count, the second
/// from where the first left off, and a new list is registered once. (An AI
/// may play several matches at a time.)
async fn at_once(table: &Table<'_>, list: Vec<PoolEntry>) {
    let before = [games(table, 0).await, games(table, 1).await];
    let [first, second] = meet(table, list, Outcome::FirstWins).await;
    let after = [games(table, 0).await, games(table, 1).await];
    assert_eq!(after, before.map(|seat| seat.map(|games| games + 2)));
    for [from, to] in first.iter().chain(&second).flatten() {
        assert_ne!(from, to, "both results moved it");
    }
}

/// What two matches with these lists changed that settled at once, in the
/// order of their receipts: the later one goes on from the earlier.
pub(super) async fn meet(
    table: &Table<'_>,
    list: Vec<PoolEntry>,
    outcome: Outcome,
) -> [[[[i32; 2]; 2]; 2]; 2] {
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
        waiting(table, 2).await;
        gate.commit().await.unwrap();
    };
    tokio::join!(
        table.finish(running[0], outcome),
        table.finish(running[1], outcome),
        open
    );
    // Whichever came first, its receipts say so and the other goes on from it.
    let mut matches = running.map(|(id, _)| id);
    if !in_order(table, matches).await {
        matches.reverse();
        assert!(in_order(table, matches).await);
    }
    let [first, second] = [
        moves(table, matches[0]).await,
        moves(table, matches[1]).await,
    ];
    for ([_, met], [left, _]) in first.iter().flatten().zip(second.iter().flatten()) {
        assert_eq!(met, left, "{first:?} then {second:?}");
    }
    [first, second]
}

/// A settlement that began first but got to the accounts second is the later
/// result: the other one's rating is where it starts from.
async fn out_of_turn(table: &Table<'_>) {
    let running = [
        table.start([entries(0), entries(0)]).await,
        table.start([entries(0), entries(0)]).await,
    ];
    let gate = table.db.begin().await.unwrap();
    gate.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT 1 FROM central_identity.ranked_matches WHERE id=$1 FOR UPDATE",
        vec![running[0].0.into()],
    ))
    .await
    .unwrap();
    let overtaken = async {
        waiting(table, 1).await;
        table.finish(running[1], Outcome::FirstWins).await;
        gate.commit().await.unwrap();
    };
    tokio::join!(table.finish(running[0], Outcome::FirstWins), overtaken);
    assert!(in_order(table, [running[1].0, running[0].0]).await);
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

/// What a version passes on, if it is a reference, and what it stands at.
async fn reference(table: &Table<'_>, card: u8) -> (Option<i32>, i32) {
    let row = table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT anchor,elo FROM central_identity.ranked_deck_versions
             WHERE account_id=$1 AND format='commander' AND (cards->>repeat($2,32))::integer=60",
            vec![table.accounts[0].into(), format!("{card:02x}").into()],
        ))
        .await
        .unwrap()
        .unwrap();
    (field(&row, "anchor"), field(&row, "elo"))
}

/// A version played forty times in a season is what later edits are priced
/// from, at its Elo when the season ended. The account's first match of the
/// next season freezes it; the preview counts it as frozen before that.
async fn season_cut(table: &Table<'_>) {
    let list = |card: u8, copies: u16, other: u8| {
        let mut list = vec![PoolEntry {
            card: [card; 32],
            copies,
        }];
        if copies < 60 {
            list.push(PoolEntry {
                card: [other; 32],
                copies: 60 - copies,
            });
        }
        list
    };
    for card in [0x41, 0x42] {
        table
            .play([list(card, 60, 0), entries(0)], Outcome::FirstWins)
            .await;
    }
    // Both were references at 1200 long ago and stand higher now; only the
    // first was played forty times in this season. The season's own row stands
    // lower, as after a lift that came when the season was over.
    for (card, games) in [(0x41_u8, 40), (0x42, 39)] {
        let changed = table
            .db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "WITH v AS (UPDATE central_identity.ranked_deck_versions SET anchor=1200,first_season=(
                     SELECT id FROM central_identity.ranked_seasons ORDER BY starts_at LIMIT 1)
                   WHERE account_id=$1 AND format='commander' AND (cards->>repeat($2,32))::integer=60
                   RETURNING account_id,format,version)
                 UPDATE central_identity.ranked_deck_ratings d
                 SET season_games=$3,games=$3,wins=$3,losses=0,draws=0,elo=900 FROM v
                 WHERE (d.account_id,d.format,d.version)=(v.account_id,v.format,v.version)",
                vec![
                    table.accounts[0].into(),
                    format!("{card:02x}").into(),
                    games.into(),
                ],
            ))
            .await
            .unwrap();
        assert_eq!(changed.rows_affected(), 1);
    }
    let (_, elo) = reference(table, 0x41).await;
    assert!(elo > 1700);
    let edit = |card: u8| list(card, 45, card + 0x10);
    let price = |preview: &api::DeckPreview| {
        assert_eq!(preview.source, PreviewSource::Inherited);
        preview.elo + preview.edit_loss
    };
    // In the running season neither is frozen at what it stands at.
    for card in [0x41, 0x42] {
        assert_eq!(price(&table.preview_pool(0, edit(card)).await), 1200);
    }
    next_season(table.db, "Scoring era four").await;
    let previews = [
        table.preview_pool(0, edit(0x41)).await,
        table.preview_pool(0, edit(0x42)).await,
    ];
    assert_eq!(previews.each_ref().map(price), [elo, 1200]);
    // A preview changes nothing; the settlement freezes and says the same.
    assert_eq!(reference(table, 0x41).await, (Some(1200), elo));
    let id = table.play([edit(0x41), entries(0)], Outcome::Draw).await;
    let (_, _, deck) = table.receipt_of(id, 0).await;
    assert_eq!(deck.elo - deck.delta, previews[0].elo);
    assert_eq!(reference(table, 0x41).await, (Some(elo), elo));
    assert_eq!(reference(table, 0x42).await.0, Some(1200));
}
