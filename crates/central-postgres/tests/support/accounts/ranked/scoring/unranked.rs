//! New, changed and rebuilt decks through the real settlement (22.12.2026):
//! what they start with, what they count to the opponent, and that the
//! preview says exactly what the settlement then does.
use super::{Outcome, PoolEntry, PreviewSource, Table, Uuid};
use sha2::{Digest, Sha256};

/// A list of these cards, in the canonical order a client sends.
pub(super) fn list(cards: &[([u8; 32], u16)]) -> Vec<PoolEntry> {
    let mut pool: Vec<_> = cards
        .iter()
        .map(|&(card, copies)| PoolEntry { card, copies })
        .collect();
    pool.sort_by_key(|entry| entry.card);
    pool
}

/// A basic land as the gateway keys it, from its Oracle identity.
fn basic(oracle: u128) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(b"baylee-ranked-pool-card-v1\0");
    digest.update(Uuid::from_u128(oracle).as_bytes());
    digest.update([0]);
    digest.finalize().into()
}

/// Play one match and hold both receipts against both previews: the rating
/// and rank before it, and the progress after it.
pub(super) async fn as_previewed(
    table: &Table<'_>,
    pools: [Vec<PoolEntry>; 2],
    outcome: Outcome,
) -> [i32; 2] {
    let previews = [
        table.preview_pool(0, pools[0].clone()).await,
        table.preview_pool(1, pools[1].clone()).await,
    ];
    let id = table.play(pools, outcome).await;
    let mut after = [0; 2];
    for (seat, preview) in previews.into_iter().enumerate() {
        let (_, _, deck) = table.receipt_of(id, seat).await;
        assert_eq!(
            (deck.elo - deck.delta, deck.before),
            (preview.elo, preview.rank),
            "seat {seat}: {preview:?}"
        );
        assert_eq!(deck.placement_games, (preview.placement_games + 1).min(10));
        after[seat] = deck.elo;
    }
    after
}

pub(super) async fn run(table: &Table<'_>) {
    let placed = || list(&[([1; 32], 100)]);
    let new = |swapped: u16| list(&[([10; 32], 60 - swapped), ([11; 32], 15 + swapped)]);
    // Both pilots have only drawn so far, so their Elo gap is zero. The placed
    // 1750 deck loses five points to the new one, as its pilot does.
    let first = table.preview_pool(0, new(0)).await;
    assert_eq!(
        (first.source, first.elo, first.edit_loss),
        (PreviewSource::New, 1750, 0)
    );
    assert_eq!(
        as_previewed(table, [new(0), placed()], Outcome::FirstWins).await,
        [1770, 1745]
    );
    // It loses three, and one swapped card does not bring them back.
    for _ in 0..3 {
        as_previewed(table, [new(0), placed()], Outcome::SecondWins).await;
    }
    let fallen = table.preview_pool(0, new(0)).await;
    assert!(fallen.elo <= 1755, "{fallen:?}");
    let swapped = table.preview_pool(0, new(1)).await;
    assert_eq!(
        (swapped.source, swapped.placement_games),
        (PreviewSource::Inherited, 4)
    );
    assert!(swapped.elo < fallen.elo, "{swapped:?}");
    as_previewed(table, [new(1), placed()], Outcome::SecondWins).await;
    as_previewed(table, [new(1), placed()], Outcome::SecondWins).await;
    let fallen = table.preview_pool(0, new(1)).await;
    let swapped = table.preview_pool(0, new(2)).await;
    assert!(swapped.elo < fallen.elo, "{swapped:?} after {fallen:?}");
    as_previewed(table, [new(2), placed()], Outcome::Draw).await;

    lands(table).await;
}

/// Basic lands are no part of the comparison; nonbasic lands are.
async fn lands(table: &Table<'_>) {
    let mountain = basic(0xa3fb_7228_e76b_4e96_a40e_20b5_fed7_5685);
    let snowy = basic(0xca9f_660b_e07d_4f42_a46e_abd0_ca72_510c);
    let burn = list(&[([20; 32], 36), (mountain, 24)]);
    let goblins = list(&[([21; 32], 36), (mountain, 24)]);
    let other = || list(&[([1; 32], 100)]);
    as_previewed(table, [burn, other()], Outcome::FirstWins).await;
    // Two decks of one colour share 24 of 60 cards and are two decks.
    let second = table.preview_pool(0, goblins.clone()).await;
    assert_eq!((second.source, second.elo), (PreviewSource::New, 1750));
    let [elo, _] = as_previewed(table, [goblins, other()], Outcome::FirstWins).await;
    // Snow-covered lands for Mountains, or one land fewer, change nothing.
    let snow = list(&[([21; 32], 36), (snowy, 24)]);
    let fewer = list(&[([21; 32], 36), (mountain, 20), (snowy, 3)]);
    for same in [&snow, &fewer] {
        let same = table.preview_pool(0, same.clone()).await;
        assert_eq!(
            (same.source, same.elo, same.edit_loss),
            (PreviewSource::Inherited, elo, 0)
        );
        assert_eq!((same.changed_copies, same.compared_copies), (0, 36));
    }
    let [elo, _] = as_previewed(table, [snow, other()], Outcome::SecondWins).await;
    assert_eq!(table.preview_pool(0, fewer).await.elo, elo);
    // Four nonbasic lands for four Mountains are an edit of four cards.
    let dual = list(&[([21; 32], 36), (mountain, 20), ([22; 32], 4)]);
    let edited = table.preview_pool(0, dual).await;
    assert_eq!((edited.changed_copies, edited.compared_copies), (4, 40));
    assert!(edited.edit_loss > 0 && edited.elo < elo);
}
