//! What a deck's variants lose is carried to the next variant and nowhere
//! else (23.12.2026), through the real settlement and the preview before it.
use super::unranked::{as_previewed, list};
use super::{DbBackend, Outcome, PoolEntry, Statement, Table, api, field};
use sea_orm::{ConnectionTrait, DatabaseConnection};

/// The original with the cards from `at` on exchanged for new ones.
fn changed(at: u8, cards: u8) -> Vec<PoolEntry> {
    let own = |place| {
        if (at..at + cards).contains(&place) {
            150
        } else {
            60
        }
    };
    list(&std::array::from_fn::<_, 75, _>(|place| {
        let place = u8::try_from(place).unwrap();
        let mut card = [place; 32];
        card[0] = own(place) + at * u8::from(own(place) == 150);
        (card, 1)
    }))
}

/// What the variants of the first account's decks have lost, and how many
/// variants it has.
async fn lines(db: &DatabaseConnection, table: &Table<'_>) -> (Vec<i32>, i64) {
    let row = db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT COALESCE(ARRAY_AGG(lost ORDER BY lost) FILTER (WHERE lost>0),'{}') AS lost,
                 COUNT(*) FILTER (WHERE start IS NOT NULL) AS variants
             FROM central_identity.ranked_deck_lines WHERE account_id=$1",
            vec![table.accounts[0].into()],
        ))
        .await
        .unwrap()
        .unwrap();
    (field(&row, "lost"), field(&row, "variants"))
}

/// The first account's decks as its own download has them.
async fn exported(table: &Table<'_>) -> Vec<api::export::Deck> {
    let mut decks = Vec::new();
    let mut after = None;
    loop {
        let request = api::Request::Export {
            table: api::export::Table::Decks,
            after,
        };
        let answer = table.store.ranked(Some(table.owners[0].into()), request);
        let api::Response::Export {
            entries,
            after: next,
        } = answer.await.unwrap()
        else {
            panic!("a page of the download expected")
        };
        decks.extend(entries.into_iter().map(|entry| match entry {
            api::export::Entry::Deck { deck } => deck,
            other => panic!("a deck expected, not {other:?}"),
        }));
        if next.is_none() {
            return decks;
        }
        after = next;
    }
}

pub(super) async fn run(table: &Table<'_>) {
    let steady = || list(&[([1; 32], 100)]);
    let original = || changed(0, 0);
    let mut stands = 0;
    for _ in 0..10 {
        stands = as_previewed(table, [original(), steady()], Outcome::Draw).await[0];
    }
    let (before, variants) = lines(table.db, table).await;
    // What the account's other decks have open stays as it is.
    let with = |lost: i32| {
        let mut all = before.clone();
        all.extend((lost > 0).then_some(lost));
        all.sort_unstable();
        all
    };

    // Two cards changed: it starts a little lower, and loses three games.
    let first = table.preview_pool(0, changed(0, 2)).await;
    let mut fell = first.elo;
    for _ in 0..3 {
        fell = as_previewed(table, [changed(0, 2), steady()], Outcome::SecondWins).await[0];
    }
    let lost = first.elo - fell;
    assert!(lost >= 15, "{lost}");
    assert_eq!(lines(table.db, table).await, (with(lost), variants + 1));

    // Tried at once, the next one is priced from the list just played, whose
    // rating holds that loss already: it is not taken off twice.
    let at_once = table.preview_pool(0, changed(10, 2)).await;
    assert!((fell - 25..fell).contains(&at_once.elo), "{at_once:?}");

    // The owner's download names both ends of it.
    let decks = exported(table).await;
    let original_deck = decks
        .iter()
        .find(|deck| (deck.elo, deck.variants_lost) == (stands, Some(lost)))
        .unwrap();
    assert_eq!(original_deck.variant_of, None);
    let variant = decks
        .iter()
        .find(|deck| deck.variant_of == Some(original_deck.deck))
        .unwrap();
    assert_eq!(
        (variant.elo, variant.start, variant.variants_lost),
        (fell, Some(first.elo), None)
    );

    // The original has not moved, and what is open stays while it is played.
    let home = table.preview_pool(0, original()).await;
    assert_eq!((home.elo, home.edit_loss), (stands, 0));
    let stands = as_previewed(table, [original(), steady()], Outcome::Draw).await[0];
    let next = table.preview_pool(0, changed(10, 2)).await;
    assert_eq!(next.elo, stands - next.edit_loss);
    let edit = next.edit_loss - lost;
    assert!((1..15).contains(&edit), "{next:?}");
    // More than half of it rebuilt is no variant and carries nothing.
    let rebuilt = table.preview_pool(0, changed(10, 40)).await;
    let deduction = f64::from(stands - 150) * (40.0 / 75.0) * (0.2 + 0.8 * 40.0 / 75.0);
    assert!(
        (f64::from(rebuilt.edit_loss) - deduction).abs() < 1.0,
        "{rebuilt:?}"
    );

    // The next variant starts as the preview said and wins it back.
    let mut elo = next.elo;
    while elo < next.elo + lost {
        elo = as_previewed(table, [changed(10, 2), steady()], Outcome::FirstWins).await[0];
        let open = (next.elo + lost - elo).max(0);
        assert_eq!(lines(table.db, table).await, (with(open), variants + 2));
    }
    let stands = as_previewed(table, [original(), steady()], Outcome::Draw).await[0];
    let clean = table.preview_pool(0, changed(20, 2)).await;
    assert_eq!(clean.elo, stands - clean.edit_loss);
    assert!(
        (edit - 1..=edit + 1).contains(&clean.edit_loss),
        "{clean:?}"
    );

    // A list first played before this rule has no row: it is nobody's variant.
    table
        .db
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM central_identity.ranked_deck_lines WHERE account_id=$1",
            vec![table.accounts[0].into()],
        ))
        .await
        .unwrap();
    as_previewed(table, [changed(0, 2), steady()], Outcome::SecondWins).await;
    assert_eq!(lines(table.db, table).await, (Vec::new(), 0));
}
