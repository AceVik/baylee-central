//! Games between the same two accounts in a week count for their decks in full
//! up to the tenth, half up to the twentieth, a quarter up to the thirtieth and
//! then not at all, for the winner and the loser alike.
use super::{Outcome, PoolEntry, Table, entries};

/// A deck no other test plays, with this card in one of its 100 places.
fn own(card: u8) -> Vec<PoolEntry> {
    let entry = |card, copies| PoolEntry {
        card: [card; 32],
        copies,
    };
    if card == 0x7e {
        vec![entry(card, 100)]
    } else {
        vec![entry(card, 1), entry(0x7e, 99)]
    }
}

async fn play(table: &Table<'_>, card: u8, outcome: Outcome) -> [i32; 2] {
    let running = table.start([own(card), entries(0)]).await;
    table.finish(running, outcome).await;
    let mut moved = [0; 2];
    for (seat, moved) in moved.iter_mut().enumerate() {
        *moved = table.receipt_of(running.0, seat).await.2.delta;
    }
    moved
}

/// What each deck moves in a win and a loss together. For a placed deck counted
/// in full that is its 24 points, whatever the two stand at.
async fn both(table: &Table<'_>) -> [i32; 2] {
    let won = play(table, 0x7e, Outcome::FirstWins).await;
    let lost = play(table, 0x7e, Outcome::SecondWins).await;
    [0, 1].map(|seat| won[seat].abs() + lost[seat].abs())
}

pub(super) async fn run(table: &Table<'_>) {
    // Ten games that count in full place the first deck; the other one is.
    for _ in 0..10 {
        table.play([own(0x7e), entries(0)], Outcome::Draw).await;
    }
    table.apart(0).await;
    let week = table.week().await;
    let mut seen = Vec::new();
    for _ in 0..16 {
        seen.push(both(table).await);
    }
    // A variant that loses now loses nothing, so the next one carries nothing.
    let first = table.preview_pool(0, own(0x7d)).await;
    let none = play(table, 0x7d, Outcome::SecondWins).await;
    let next = table.preview_pool(0, own(0x7c)).await;
    // A run across Monday midnight UTC has seen two weeks: it proves nothing.
    if table.week().await == week {
        let points = [&[24; 5][..], &[12; 5], &[6; 5], &[0; 1]].concat();
        for (moved, points) in seen.iter().zip(points) {
            assert!(
                moved.iter().all(|by| (by - points).abs() <= points.min(2)),
                "{moved:?} and not {points}"
            );
        }
        assert_eq!(none, [0, 0]);
        assert!(first.elo - next.elo <= first.edit_loss + 1, "{next:?}");
    }
    // The next week begins in full.
    table.apart(0).await;
    let again = both(table).await;
    assert!(again.iter().all(|by| (by - 24).abs() <= 2), "{again:?}");
}
