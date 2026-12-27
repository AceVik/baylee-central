//! What a loss costs a person, by the opponent and by the losses to weaker
//! ones before it, through the real settlement: at most five points, then
//! ten, then fifteen, then all of it. An AI player pays in full.
use super::{DbBackend, Outcome, Statement, Table, entries, settlement};
use sea_orm::{ConnectionTrait, Value};

pub(super) async fn sql(table: &Table<'_>, text: &str, values: Vec<Value>) {
    let statement = Statement::from_sql_and_values(DbBackend::Postgres, text, values);
    table.db.execute_raw(statement).await.unwrap();
}

/// Date the two accounts' games this much further back.
pub(super) async fn later(table: &Table<'_>, time: &str) {
    sql(
        table,
        "UPDATE central_identity.ranked_receipts SET settled_at=settled_at-$2::interval
         WHERE account_id=ANY($1)",
        vec![table.accounts.to_vec().into(), time.into()],
    )
    .await;
}

/// A game between the two at these ratings, their decks at 1500 each, hours
/// after the one before: what it moves each player and each deck by.
pub(super) async fn game(table: &Table<'_>, elos: [i32; 2], outcome: Outcome) -> [[i32; 2]; 2] {
    for (account, elo) in table.accounts.into_iter().zip(elos) {
        for text in [
            "UPDATE central_identity.ranked_ratings SET elo=$2,queue_elo=$2,score=$2,placement=$2,allowance=0
             WHERE account_id=$1 AND format='commander'",
            "UPDATE central_identity.ranked_deck_versions SET elo=$2
             WHERE account_id=$1 AND format='commander'",
        ] {
            let elo = if text.contains("deck") { 1500 } else { elo };
            sql(table, text, vec![account.into(), elo.into()]).await;
        }
    }
    let running = table.start([entries(0), entries(0)]).await;
    table.finish(running, outcome).await;
    let moved = settlement::moves(table, running.0).await;
    later(table, "7 hours").await;
    moved.map(|seat| seat.map(|[from, to]| to - from))
}

/// What the first seat loses by these results against somebody this far below.
pub(super) async fn course(table: &Table<'_>, below: i32, results: &[Outcome]) -> Vec<[i32; 2]> {
    let mut moved = Vec::new();
    for outcome in results {
        moved.push(game(table, [1500 + below, 1500], *outcome).await[0]);
    }
    moved
}

pub(super) async fn run(table: &Table<'_>) {
    const WON: Outcome = Outcome::FirstWins;
    const LOST: Outcome = Outcome::SecondWins;
    // Nothing from before this suite is within the fourteen days.
    later(table, "15 days").await;
    // To somebody 45 above it costs five and not eleven, for the deck as well.
    let [loser, winner] = game(table, [1500, 1545], LOST).await;
    assert_eq!(loser, [-5, -5]);
    assert!(winner.iter().all(|won| *won >= 10), "{winner:?}");
    // That was no loss to a weaker opponent, so the next is the first.
    let lost = course(table, 200, &[LOST; 4]).await;
    assert_eq!(lost, [[-5, -5], [-10, -10], [-15, -15], [-18, -18]]);
    // The losses count in their format alone, in both directions.
    let format = "UPDATE central_identity.ranked_receipts SET format=$2 WHERE account_id=ANY($1)";
    let named = |format: &str| vec![table.accounts.to_vec().into(), format.into()];
    sql(table, format, named("standard")).await;
    assert_eq!(course(table, 200, &[LOST]).await, [[-5, -5]]);
    sql(table, format, named("commander")).await;
    assert_eq!(course(table, 200, &[LOST]).await, [[-18, -18]]);
    // Fourteen days later they are forgotten.
    later(table, "15 days").await;
    let mixed = course(table, 200, &[LOST, LOST, WON, LOST]).await;
    assert_eq!(
        [mixed[0], mixed[1], mixed[3]],
        [[-5, -5], [-10, -10], [-10, -10]]
    );
    assert!(mixed[2].iter().all(|won| *won > 0), "{mixed:?}");
    // The same person takes back one step only.
    later(table, "15 days").await;
    let lost = course(table, 200, &[LOST, WON, LOST, WON, LOST]).await;
    assert_eq!([0, 2, 4].map(|at| lost[at][0]), [-5, -5, -10]);
    // A draw with somebody far below costs no more than the loss.
    later(table, "15 days").await;
    assert_eq!(course(table, 300, &[Outcome::Draw]).await[0][0], -5);
    an_ai(table).await;
    later(table, "15 days").await;
}

/// An AI in the second seat loses all of it by the first game, while the person
/// beside it is spared; and a person wins the same from either. Every win over
/// an AI takes back a step.
async fn an_ai(table: &Table<'_>) {
    later(table, "15 days").await;
    let account = || vec![table.accounts[1].into()];
    let [won, _] = game(table, [1500, 1700], Outcome::FirstWins).await;
    sql(
        table,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label)
         VALUES ($1,'house','house:losses','Losses')",
        account(),
    )
    .await;
    later(table, "15 days").await;
    let [person, ai] = game(table, [1500, 1700], Outcome::FirstWins).await;
    assert_eq!((person, ai), (won, [-18, -18]));
    let [person, ai] = game(table, [1500, 1500], Outcome::SecondWins).await;
    assert_eq!((person, ai), ([-5, -5], [12, 12]));
    let [person, ai] = game(table, [1500, 1500], Outcome::FirstWins).await;
    assert_eq!((person, ai), ([12, 12], [-12, -12]));
    later(table, "15 days").await;
    let results = [1, 0, 1, 0, 1].map(|seat| [Outcome::FirstWins, Outcome::SecondWins][seat]);
    let lost = course(table, 200, &results).await;
    assert_eq!([0, 2, 4].map(|at| lost[at][0]), [-5, -5, -5]);
    sql(
        table,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
        account(),
    )
    .await;
}
