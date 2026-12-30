//! An AI's decks at Central (`docs/play/ai-setup.md` §11): each with its
//! versions, never changed once written. Central holds the lists and the
//! runner's check of them; it knows no card.
use super::{CHECK, format_of, json, line, parsed, touch};
use crate::accounts::ai::lifecycle::lock;
use crate::accounts::ai::{audit, get, unavailable};
use crate::accounts::{Action, Error, statement};
use central_api::admin::ai::{DeckLine, DeckSource, NewDeck};
use central_api::ranked::Format;
use central_api::ranked::ai::list::{DeckCard, moved, valid_cards};
use central_api::ranked::ai::setup::MAX_DECKS;
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// A deck and the version in force, read under its AI's lock.
pub(crate) struct Held {
    /// The deck.
    pub(crate) id: Uuid,
    /// Its AI.
    pub(crate) account: Uuid,
    pub(crate) format: Format,
    pub(crate) name: String,
    pub(crate) version: i32,
    pub(crate) in_draw: bool,
    pub(crate) cards: Vec<DeckCard>,
    /// Whether the host's check refused the version in force.
    pub(crate) refused: bool,
    /// What its model may put in.
    pub(crate) reserve: Vec<DeckCard>,
}

/// What the model of the deck `d` may put in, `[]` for none, in SQL.
pub(crate) const RESERVE: &str = "COALESCE((SELECT r.cards FROM central_identity.ai_deck_reserves r
       WHERE r.deck_id = d.id), '[]')";

/// Who wrote a version.
#[derive(Clone, Copy)]
pub(crate) enum Author<'a> {
    /// An administrator, or the operator without one.
    Administrator(Option<Uuid>),
    /// The language model that plays the deck, with its reason; a repair
    /// only takes out what is not allowed any more.
    Model { note: &'a str, repair: bool },
}

/// The deck, unless it was removed.
pub(crate) async fn held(db: &impl ConnectionTrait, deck: Uuid) -> Result<Option<Held>, Error> {
    db.query_one_raw(statement(
        &format!(
            "SELECT d.id, d.account_id, d.format, d.name, d.version, d.in_draw, v.cards::text AS cards,
               v.problems IS NOT NULL AS refused, {RESERVE}::text AS reserve
             FROM central_identity.ai_decks d
             JOIN central_identity.ai_deck_versions v ON v.deck_id = d.id AND v.version = d.version
             WHERE d.id = $1 AND d.removed_at IS NULL"
        ),
        vec![deck.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|row| {
        Ok(Held {
            id: get(&row, "id")?,
            account: get(&row, "account_id")?,
            format: format_of(&row)?,
            name: get(&row, "name")?,
            version: get(&row, "version")?,
            in_draw: get(&row, "in_draw")?,
            cards: parsed(&row, "cards")?,
            refused: get(&row, "refused")?,
            reserve: parsed(&row, "reserve")?,
        })
    })
    .transpose()
}

/// Write what a deck's model may put in; the caller holds the AI's row.
pub(crate) async fn set_reserve(
    tx: &DatabaseTransaction,
    deck: Uuid,
    reserve: &[DeckCard],
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_deck_reserves (deck_id, cards) VALUES ($1, $2::jsonb)
         ON CONFLICT (deck_id) DO UPDATE SET cards = EXCLUDED.cards",
        vec![deck.into(), json(&reserve)?.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// An administrator says what a deck's model may put in.
pub(super) async fn reserve(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    deck: [u8; 16],
    cards: &[DeckCard],
) -> Result<(), Error> {
    let now = locked(tx, deck, None).await?;
    set_reserve(tx, now.id, cards).await?;
    touch(tx, now.account).await?;
    audit(tx, actor, Action::AiDeckChanged, Some(now.account), None).await
}

/// The deck an administrator changes, its AI's row locked: read again under
/// the lock, `Conflict` where another version is in force than `base`.
async fn locked(
    tx: &DatabaseTransaction,
    deck: [u8; 16],
    base: Option<u32>,
) -> Result<Held, Error> {
    let deck = Uuid::from_bytes(deck);
    let account = held(tx, deck).await?.ok_or(Error::Conflict)?.account;
    lock(tx, account).await?;
    let now = held(tx, deck).await?.ok_or(Error::Conflict)?;
    if base.is_some_and(|base| i64::from(base) != i64::from(now.version)) {
        return Err(Error::Conflict);
    }
    Ok(now)
}

/// Withdraw the AI's offers in `format`: the drawn deck may be one that does
/// not count any more. Its runner offers again within seconds.
async fn withdraw(
    tx: &DatabaseTransaction,
    account: Uuid,
    format: Option<Format>,
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "DELETE FROM central_identity.ai_offers
         WHERE account_id = $1 AND ($2::text IS NULL OR format = $2)",
        vec![account.into(), format.map(Format::as_str).into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Give the AI `account`, whose row the caller locked or just wrote, a deck.
///
/// # Errors
/// `Conflict` at [`MAX_DECKS`] in the format and for a source that is gone;
/// storage failure.
pub(super) async fn add(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    deck: &NewDeck,
) -> Result<(), Error> {
    let (own, cards) = match &deck.source {
        DeckSource::List { cards } => (None, cards.clone()),
        DeckSource::Template { source, key } => {
            let found = super::template(tx, deck.format, *source, key)
                .await?
                .ok_or(Error::Conflict)?;
            (Some(found.name), found.cards)
        }
        DeckSource::Copy { deck } => {
            let found = held(tx, Uuid::from_bytes(*deck))
                .await?
                .ok_or(Error::Conflict)?;
            (Some(found.name), found.cards)
        }
    };
    let name = deck.name.clone().or(own).ok_or(Error::Rejected)?;
    let row = tx
        .query_one_raw(statement(
            "SELECT count(*) FILTER (WHERE format = $2) AS here, count(*) AS decks
             FROM central_identity.ai_decks WHERE account_id = $1 AND removed_at IS NULL",
            vec![account.into(), deck.format.as_str().into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    if usize::try_from(get::<i64>(&row, "here")?).map_err(unavailable)? >= MAX_DECKS {
        return Err(Error::Conflict);
    }
    if get::<i64>(&row, "decks")? == 0 {
        // From the first deck here on, only decks here count.
        withdraw(tx, account, None).await?;
    }
    give(tx, actor, account, deck.format, &name, &cards)
        .await
        .map(drop)
}

/// Write a new deck of the AI's with its first version, not yet checked.
pub(crate) async fn give(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    format: Format,
    name: &str,
    cards: &[DeckCard],
) -> Result<Uuid, Error> {
    let row = tx
        .query_one_raw(statement(
            "INSERT INTO central_identity.ai_decks (account_id, format, name, created_by)
             VALUES ($1, $2, $3, $4) RETURNING id",
            vec![
                account.into(),
                format.as_str().into(),
                name.into(),
                actor.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let id: Uuid = get(&row, "id")?;
    store(
        tx,
        id,
        1,
        cards,
        moved(&[], cards),
        Author::Administrator(actor),
    )
    .await?;
    touch(tx, account).await?;
    audit(tx, actor, Action::AiDeckAdded, Some(account), None).await?;
    Ok(id)
}

/// Write one version's row.
async fn store(
    tx: &DatabaseTransaction,
    deck: Uuid,
    version: i32,
    cards: &[DeckCard],
    moved: u32,
    author: Author<'_>,
) -> Result<(), Error> {
    if !valid_cards(cards) {
        return Err(Error::Rejected);
    }
    let (by, actor, note, repair) = match author {
        Author::Administrator(actor) => ("administrator", actor, None, false),
        Author::Model { note, repair } => ("model", None, Some(note.to_owned()), repair),
    };
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_deck_versions
           (deck_id, version, cards, moved, author, changed_by, note, repair)
         VALUES ($1, $2, $3::jsonb, $4, $5, $6, $7, $8)",
        vec![
            deck.into(),
            version.into(),
            json(&cards)?.into(),
            i32::try_from(moved).map_err(unavailable)?.into(),
            by.into(),
            actor.into(),
            note.into(),
            repair.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Put `cards` in force as the deck's next version, not yet checked, and
/// answer its number. The offers that may hold the version before go.
pub(crate) async fn replace(
    tx: &DatabaseTransaction,
    deck: &Held,
    cards: &[DeckCard],
    author: Author<'_>,
) -> Result<i32, Error> {
    let version = deck.version.checked_add(1).ok_or(Error::Conflict)?;
    store(
        tx,
        deck.id,
        version,
        cards,
        moved(&deck.cards, cards),
        author,
    )
    .await?;
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_decks SET version = $2 WHERE id = $1",
        vec![deck.id.into(), version.into()],
    ))
    .await
    .map_err(unavailable)?;
    withdraw(tx, deck.account, Some(deck.format)).await?;
    touch(tx, deck.account).await?;
    Ok(version)
}

pub(super) async fn change(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    deck: [u8; 16],
    base: u32,
    name: &str,
    cards: &[DeckCard],
) -> Result<(), Error> {
    let now = locked(tx, deck, Some(base)).await?;
    let renamed = now.name != name;
    let changed = moved(&now.cards, cards) > 0;
    if renamed {
        tx.execute_raw(statement(
            "UPDATE central_identity.ai_decks SET name = $2 WHERE id = $1",
            vec![now.id.into(), name.into()],
        ))
        .await
        .map_err(unavailable)?;
        touch(tx, now.account).await?;
    }
    if changed {
        replace(tx, &now, cards, Author::Administrator(actor)).await?;
    }
    if renamed || changed {
        audit(tx, actor, Action::AiDeckChanged, Some(now.account), None).await?;
    }
    Ok(())
}

pub(super) async fn restore(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    deck: [u8; 16],
    base: u32,
    version: u32,
) -> Result<(), Error> {
    let now = locked(tx, deck, Some(base)).await?;
    let row = tx
        .query_one_raw(statement(
            "SELECT cards::text AS cards FROM central_identity.ai_deck_versions
             WHERE deck_id = $1 AND version = $2",
            vec![
                now.id.into(),
                i32::try_from(version).map_err(|_| Error::Rejected)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Conflict)?;
    let cards: Vec<DeckCard> = parsed(&row, "cards")?;
    replace(tx, &now, &cards, Author::Administrator(actor)).await?;
    audit(tx, actor, Action::AiDeckChanged, Some(now.account), None).await
}

pub(super) async fn set_in_draw(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    deck: [u8; 16],
    in_draw: bool,
) -> Result<(), Error> {
    let now = locked(tx, deck, None).await?;
    if now.in_draw == in_draw {
        return Ok(());
    }
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_decks SET in_draw = $2 WHERE id = $1",
        vec![now.id.into(), in_draw.into()],
    ))
    .await
    .map_err(unavailable)?;
    if !in_draw {
        withdraw(tx, now.account, Some(now.format)).await?;
    }
    touch(tx, now.account).await?;
    audit(tx, actor, Action::AiDeckChanged, Some(now.account), None).await
}

pub(super) async fn remove(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    deck: [u8; 16],
) -> Result<(), Error> {
    let now = locked(tx, deck, None).await?;
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_decks SET removed_at = pg_catalog.clock_timestamp()
         WHERE id = $1",
        vec![now.id.into()],
    ))
    .await
    .map_err(unavailable)?;
    withdraw(tx, now.account, Some(now.format)).await?;
    touch(tx, now.account).await?;
    audit(tx, actor, Action::AiDeckRemoved, Some(now.account), None).await
}

/// Every AI's decks, by format and then oldest first.
pub(super) async fn lines(db: &impl ConnectionTrait) -> Result<Vec<(Uuid, DeckLine)>, Error> {
    db.query_all_raw(statement(
        &format!(
            "SELECT d.id, d.account_id, d.format, d.name, d.version, d.in_draw,
               (SELECT COALESCE(sum((c->>'count')::integer), 0)::integer
                  FROM pg_catalog.jsonb_array_elements(v.cards) c) AS copies,
               floor(extract(epoch FROM v.created_at))::bigint AS changed_at,
               v.author = 'model' AS by_model,
               (SELECT COALESCE(sum((c->>'count')::integer), 0)::integer
                  FROM pg_catalog.jsonb_array_elements({RESERVE}) c) AS reserve, {CHECK}
             FROM central_identity.ai_decks d
             JOIN central_identity.ai_deck_versions v ON v.deck_id = d.id AND v.version = d.version
             WHERE d.removed_at IS NULL
             ORDER BY pg_catalog.array_position(ARRAY['standard','highlander','commander'], d.format), d.id"
        ),
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(line)
    .collect()
}
