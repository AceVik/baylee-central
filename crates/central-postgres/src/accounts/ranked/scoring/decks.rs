use super::{
    Career, ConnectionTrait, DatabaseTransaction, Error, Fixture, get, rules, statement,
    unavailable,
};
use central_api::ranked::PoolEntry;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt::Write};
mod basics;
mod valuation;
pub(in super::super) use valuation::preview;

/// A stored list compared with every version its account has played in the
/// format: shared and larger copies, without basic lands.
pub(in super::super) async fn compare(
    tx: &DatabaseTransaction,
    account: sea_orm::prelude::Uuid,
    format: &str,
    cards: &str,
) -> Result<BTreeMap<Vec<u8>, (i32, i32)>, Error> {
    let pool = Pool::from_entries(&super::super::export::cards(cards)?)?;
    let relatives = valuation::relatives(tx, account, format, &pool, None).await?;
    Ok(relatives
        .into_iter()
        .map(|r| (r.id.to_vec(), (r.shared, r.copies)))
        .collect())
}

/// Read the same internal pool key as settlement without allocating
/// the per-card reference map or making a rating registration.
pub(in super::super) fn table_version(text: &str) -> Result<Vec<u8>, Error> {
    let entries: Vec<PoolEntry> = central_api::decode(text.as_bytes()).map_err(unavailable)?;
    version(&entries).map_err(unavailable)
}

fn version(entries: &[PoolEntry]) -> Result<Vec<u8>, Error> {
    if !central_api::ranked::valid_pool(entries) {
        return Err(Error::Rejected);
    }
    let mut digest = Sha256::new();
    digest.update(b"Baylee ranked deck version v1\0");
    for entry in entries {
        digest.update(entry.card);
        digest.update(entry.copies.to_be_bytes());
    }
    Ok(digest.finalize().to_vec())
}

struct Pool {
    version: Vec<u8>,
    /// Copies by card key, as stored.
    counts: String,
    copies: i32,
    /// The same without basic lands, as two lists are compared.
    compared: String,
    compared_copies: i32,
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(64), |mut text, byte| {
            // Writing to a String cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        })
}

impl Pool {
    fn read(text: &str) -> Result<Self, Error> {
        let entries: Vec<PoolEntry> = central_api::decode(text.as_bytes()).map_err(unavailable)?;
        Self::from_entries(&entries).map_err(unavailable)
    }

    fn from_entries(entries: &[PoolEntry]) -> Result<Self, Error> {
        let version = version(entries)?;
        let mut counts = BTreeMap::new();
        let mut copies = 0;
        for entry in entries {
            copies += i32::from(entry.copies);
            counts.insert(hex(&entry.card), entry.copies);
        }
        let text = |counts: &BTreeMap<String, u16>| {
            String::from_utf8(central_api::encode(counts).map_err(unavailable)?)
                .map_err(unavailable)
        };
        let stored = text(&counts)?;
        let mut compared_copies = copies;
        for basic in basics::keys() {
            compared_copies -= i32::from(counts.remove(basic).unwrap_or(0));
        }
        Ok(Self {
            version,
            counts: stored,
            copies,
            compared: text(&counts)?,
            compared_copies,
        })
    }
}

pub(super) struct Standing {
    version: Vec<u8>,
    elo: i32,
    owed: i32,
    variant: Option<Variant>,
    career: Career,
    season_games: i32,
}

/// The deck a version is a variant of.
struct Variant {
    /// The version that deck's line began with.
    of: Vec<u8>,
    /// Where this one had started if no variant before it had lost.
    start: i32,
    /// What the line's variants have lost and not won back.
    lost: i32,
}

impl Standing {
    /// This deck as the rule sees it before the match.
    pub(super) fn deck(&self) -> rules::Deck {
        rules::Deck {
            elo: self.elo,
            owed: self.owed,
            progress: self.career.progress(),
        }
    }
}

async fn register(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
    pool: &Pool,
) -> Result<(rules::Deck, Option<Variant>), Error> {
    let relatives = valuation::relatives(tx, game.accounts[seat], &game.format, pool, None).await?;
    let entry = rules::enter(&relatives);
    // A deck that starts a family is its reference from the first game on; an
    // edit within one never is before its own forty games.
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_versions(account_id,format,version,cards,copies,elo,first_season,initial_pool,anchor,placement_root)
         VALUES ($1,$2,$3,$4::jsonb,$5,$6,$7,$8,CASE WHEN $9::bytea IS NULL THEN $6::integer END,$9)",
        vec![game.accounts[seat].into(),game.format.as_str().into(),pool.version.clone().into(),
        pool.counts.as_str().into(),pool.copies.into(),entry.deck.elo.into(),
        game.seasons[seat].into(),relatives.is_empty().into(),entry.root.map(|root| root.to_vec()).into()],
    )).await.map_err(unavailable)?;
    if entry.deck.owed > 0 {
        owe(
            tx,
            game.accounts[seat],
            &game.format,
            &pool.version,
            entry.deck.owed,
        )
        .await?;
    }
    let variant = entry.variant.map(|variant| Variant {
        of: variant.of.to_vec(),
        start: variant.start,
        lost: relatives
            .iter()
            .find(|relative| relative.line.head == variant.of)
            .map_or(0, |relative| relative.line.lost),
    });
    if let Some(variant) = &variant {
        tx.execute_raw(statement(
            "INSERT INTO central_identity.ranked_deck_lines(account_id,format,version,head,start)
             VALUES ($1,$2,$3,$4,$5)",
            vec![
                game.accounts[seat].into(),
                game.format.as_str().into(),
                pool.version.clone().into(),
                variant.of.clone().into(),
                variant.start.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok((entry.deck, variant))
}

/// What the variants of a deck have lost and not won back, kept with the
/// version its line began with.
async fn carry(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
    variant: &Variant,
    lost: i32,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_lines(account_id,format,version,head,lost)
         VALUES ($1,$2,$3,$3,$4)
         ON CONFLICT(account_id,format,version) DO UPDATE SET lost=EXCLUDED.lost",
        vec![
            game.accounts[seat].into(),
            game.format.as_str().into(),
            variant.of.clone().into(),
            lost.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// What a version still owes of its edit deduction. Without a row it owes nothing.
pub(in super::super) async fn owe(
    tx: &DatabaseTransaction,
    account: sea_orm::prelude::Uuid,
    format: &str,
    version: &[u8],
    owed: i32,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_deductions(account_id,format,version,owed)
         VALUES ($1,$2,$3,$4)
         ON CONFLICT(account_id,format,version) DO UPDATE SET owed=EXCLUDED.owed",
        vec![
            account.into(),
            format.into(),
            version.to_vec().into(),
            owed.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// The games that counted nothing before a version was placed, kept beside its
/// rating. Written before the rating, whose trigger reads them.
async fn uncounted(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
    deck: &Standing,
) -> Result<(), Error> {
    let mut values = game.key(seat);
    values.extend([deck.version.clone().into(), deck.career.uncounted.into()]);
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_uncounted(season_id,format,account_id,version,games)
         VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT(season_id,format,account_id,version) DO UPDATE SET games=EXCLUDED.games",
        values,
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

pub(super) async fn load(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
) -> Result<Standing, Error> {
    let pool = Pool::read(&game.decks[seat])?;
    let row = valuation::known(tx, game.accounts[seat], &game.format, &pool).await?;
    if let Some(row) = row {
        let same_season = get::<sea_orm::prelude::Uuid>(&row, "season_id")? == game.seasons[seat];
        return Ok(Standing {
            version: pool.version,
            elo: get(&row, "current_elo")?,
            owed: get(&row, "owed")?,
            variant: get::<Option<Vec<u8>>>(&row, "head")?
                .map(|of| {
                    Ok::<_, Error>(Variant {
                        of,
                        start: get(&row, "start")?,
                        lost: get(&row, "lost")?,
                    })
                })
                .transpose()?,
            career: Career::deck(&row)?,
            season_games: if same_season {
                get(&row, "season_games")?
            } else {
                0
            },
        });
    }
    let (start, variant) = register(tx, game, seat, &pool).await?;
    Ok(Standing {
        version: pool.version,
        elo: start.elo,
        owed: start.owed,
        variant,
        career: Career {
            credit: i16::try_from(start.progress).map_err(unavailable)?,
            ..Career::fresh(game.now)
        },
        season_games: 0,
    })
}

pub(super) async fn save(
    tx: &DatabaseTransaction,
    game: &Fixture,
    seat: usize,
    deck: &mut Standing,
    next: rules::Deck,
    mark: i16,
) -> Result<super::api::DeckResult, Error> {
    let elo = next.elo;
    let place = super::boards::deck_champion_place(
        tx,
        game.seasons[seat],
        &game.format,
        game.accounts[seat],
        &deck.version,
    )
    .await?;
    let before = super::published(&deck.career, deck.elo, game.now, place)?;
    let old = deck.deck();
    if !old.placed() {
        deck.career.uncounted += i32::from(next.progress == old.progress);
        if deck.career.uncounted > 0 {
            uncounted(tx, game, seat, deck).await?;
        }
    }
    deck.career.played(mark, elo, game.now)?;
    deck.season_games += 1;
    let mut values = game.key(seat);
    values.extend(deck.career.values()?);
    values.extend([
        elo.into(),
        deck.version.clone().into(),
        deck.season_games.into(),
        deck.career.credit.into(),
        deck.career.last.into(),
    ]);
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ranked_deck_ratings
         (season_id,format,account_id,games,wins,losses,draws,first_at,league,division,elo,version,season_games,placement_credit,last_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
         ON CONFLICT(season_id,format,account_id,version) DO UPDATE SET games=EXCLUDED.games,
         wins=EXCLUDED.wins,losses=EXCLUDED.losses,draws=EXCLUDED.draws,
         league=EXCLUDED.league,division=EXCLUDED.division,
         elo=EXCLUDED.elo,season_games=EXCLUDED.season_games,last_at=EXCLUDED.last_at",
        values,
    )).await.map_err(unavailable)?;
    // The first pool of a family sets the price of its edits, and that price
    // follows its results through its first season. It cannot be exchanged for
    // a new anchor by playing intermediate edited versions.
    tx.execute_raw(statement(
        "UPDATE central_identity.ranked_deck_versions SET elo=$4,
         anchor=CASE WHEN anchor IS NOT NULL AND first_season=$5 THEN $4 ELSE anchor END
         WHERE account_id=$1 AND format=$2 AND version=$3",
        vec![
            game.accounts[seat].into(),
            game.format.as_str().into(),
            deck.version.clone().into(),
            elo.into(),
            game.seasons[seat].into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    if next.owed != deck.owed {
        owe(
            tx,
            game.accounts[seat],
            &game.format,
            &deck.version,
            next.owed,
        )
        .await?;
    }
    if let Some(variant) = &deck.variant {
        let lost = rules::lost_after(variant.lost, variant.start, deck.elo, elo);
        if lost != variant.lost {
            carry(tx, game, seat, variant, lost).await?;
        }
    }
    Ok(super::api::DeckResult {
        before,
        after: super::published(&deck.career, elo, game.now, place)?,
        elo,
        delta: elo - deck.elo,
        placement_games: u8::try_from(deck.career.progress().min(10)).map_err(unavailable)?,
    })
}
