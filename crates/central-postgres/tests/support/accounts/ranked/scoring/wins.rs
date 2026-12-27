//! What a win counts for a person and their deck at least, and what a row of
//! wins over lower rated opponents adds, through the real settlement. An AI
//! player's win stays what the other rules make of it.
use super::{
    Outcome, Table,
    losses::{course, game, later, sql},
};

const WON: Outcome = Outcome::FirstWins;
const LOST: Outcome = Outcome::SecondWins;

/// What the first player gains by wins in a row at these ratings.
async fn row(table: &Table<'_>, elos: [i32; 2]) -> Vec<i32> {
    later(table, "15 days").await;
    let mut gained = Vec::new();
    for _ in 0..5 {
        gained.push(game(table, elos, WON).await[0][0]);
    }
    gained
}

pub(super) async fn run(table: &Table<'_>) {
    // Two people. The other rules give the player half a point here and the
    // deck none; the loser's receipt shows what it did before.
    later(table, "15 days").await;
    let [winner, loser] = game(table, [3500, 1500], WON).await;
    assert_eq!(winner, [1, 1]);
    assert!(
        loser.iter().all(|moved| (-1..=0).contains(moved)),
        "{loser:?}"
    );
    // The same person makes no row, however often they lose.
    assert_eq!(row(table, [1900, 1500]).await, [2; 5]);
    sql(
        table,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label)
         VALUES ($1,'house','house:wins','Wins')",
        vec![table.accounts[1].into()],
    )
    .await;
    // An AI player does. The deck wins what it did.
    assert_eq!(row(table, [1900, 1500]).await, [2, 3, 3, 4, 4]);
    later(table, "15 days").await;
    let mixed = course(table, 400, &[WON, WON, Outcome::Draw, WON, LOST, WON, WON]).await;
    assert_eq!(
        [0, 1, 3, 5, 6].map(|at| mixed[at]),
        [[2, 2], [3, 2], [3, 2], [2, 2], [3, 2]]
    );
    // The row is one format's and fourteen days long.
    later(table, "15 days").await;
    assert_eq!(course(table, 400, &[WON]).await, [[2, 2]]);
    // Half of it in the middle of Diamond, and none in Master.
    assert_eq!(row(table, [2120, 1720]).await, [2, 3, 3, 3, 3]);
    assert_eq!(row(table, [2240, 1840]).await, [2; 5]);
    // Equal or higher rated opponents are none of a row.
    assert_eq!(row(table, [1500, 1500]).await, [12; 5]);
    // The AI's own win over somebody far below brings its deck nothing.
    later(table, "15 days").await;
    let [person, ai] = game(table, [1500, 3500], LOST).await;
    assert_eq!(ai[1], 0);
    assert!(
        person.iter().all(|moved| (-5..=0).contains(moved)),
        "{person:?}"
    );
    sql(
        table,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
        vec![table.accounts[1].into()],
    )
    .await;
    later(table, "15 days").await;
}
