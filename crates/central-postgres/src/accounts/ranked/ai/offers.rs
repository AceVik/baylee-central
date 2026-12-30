//! Offers of several decks (`docs/play/ai-setup.md` §11). Central draws one deck
//! evenly for the next match when the offer is made, before any opponent is
//! known, and again in the transaction whose match used it. The drawn one is
//! `ai_offers.commitment`, which fill-in and the carousel read as ever, so
//! the seat is bound to one frozen deck exactly as a person's is.
use super::{Error, OFFER_SECONDS, column, statement, unavailable};
use central_api::ranked::{
    Format,
    ai::{Response, setup::DeckOffer},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// One deck of the offer's set, each as likely: ordered by 122 random bits of
/// the server's strong generator.
const DRAWN: &str = "SELECT d.commitment FROM central_identity.ai_offer_decks d
    WHERE d.account_id = $1 AND d.format = $2 ORDER BY pg_catalog.gen_random_uuid() LIMIT 1";

/// Replace the account's offers by these sets of decks, under this session;
/// the caller holds the AI's row. A format offered before keeps its drawn
/// deck while the set still holds it, so asking again never draws again.
///
/// # Errors
/// `Rejected` for sets out of bounds and for an AI that is switched off;
/// `Conflict` where Central holds the account's decks and one offered is not
/// a version in the draw that passed: the runner reads the setup again;
/// storage failure.
pub(super) async fn offer(
    db: &DatabaseTransaction,
    me: Uuid,
    session: [u8; 32],
    enabled: bool,
    offers: &[DeckOffer],
) -> Result<Response, Error> {
    if !DeckOffer::all_valid(offers) || (!enabled && !offers.is_empty()) {
        return Err(Error::Rejected);
    }
    let formats: Vec<String> = offers
        .iter()
        .map(|o| o.format.as_str().to_owned())
        .collect();
    db.execute_raw(statement(
        "DELETE FROM central_identity.ai_offers
         WHERE account_id = $1 AND NOT format = ANY(string_to_array($2, ','))",
        vec![me.into(), formats.join(",").into()],
    ))
    .await
    .map_err(unavailable)?;
    let mut until = None;
    for offer in offers {
        allowed(db, me, offer.format, &offer.decks).await?;
        until = Some(renew(db, me, session, offer).await?);
    }
    if until.is_some() {
        db.execute_raw(statement(
            "UPDATE central_identity.ai_setups SET problem = NULL, problem_at = NULL
             WHERE account_id = $1 AND problem IS NOT NULL",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(Response::Offered { until })
}

fn hexed(decks: &[[u8; 32]]) -> String {
    decks
        .iter()
        .map(|deck| central_api::reports::hex(deck))
        .collect::<Vec<_>>()
        .join(",")
}

/// The commitments `$3` names, as rows.
const SET: &str = "SELECT pg_catalog.decode(x, 'hex') AS commitment
    FROM pg_catalog.unnest(pg_catalog.string_to_array($3, ',')) x";

/// Whether the account may offer these decks: any while Central holds none of
/// its decks, else only versions in force that are in the draw and passed.
///
/// # Errors
/// `Conflict` where one of them is not; storage failure.
pub(super) async fn allowed(
    db: &DatabaseTransaction,
    me: Uuid,
    format: Format,
    decks: &[[u8; 32]],
) -> Result<(), Error> {
    let row = db
        .query_one_raw(statement(
            &format!(
                "SELECT NOT EXISTS (SELECT 1 FROM central_identity.ai_decks d
                     WHERE d.account_id = $1 AND d.removed_at IS NULL)
                   OR NOT EXISTS (SELECT 1 FROM ({SET}) s WHERE NOT EXISTS (
                     SELECT 1 FROM central_identity.ai_decks d
                     JOIN central_identity.ai_deck_versions v
                       ON v.deck_id = d.id AND v.version = d.version
                     WHERE d.account_id = $1 AND d.format = $2 AND d.removed_at IS NULL
                       AND d.in_draw AND v.commitment = s.commitment)) AS allowed"
            ),
            vec![me.into(), format.as_str().into(), hexed(decks).into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    if column(&row, "allowed")? {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}

/// Write one format's offer and its set, and answer when it ends.
async fn renew(
    db: &DatabaseTransaction,
    me: Uuid,
    session: [u8; 32],
    offer: &DeckOffer,
) -> Result<i64, Error> {
    let first = offer.decks.first().ok_or(Error::Rejected)?;
    let row = db
        .query_one_raw(statement(
            "INSERT INTO central_identity.ai_offers AS o
               (account_id, format, session_digest, commitment, renewed_at, expires_at)
             SELECT $1, $2, $3, $4, c.at, c.at + pg_catalog.make_interval(secs => $5)
             FROM (SELECT pg_catalog.clock_timestamp() AS at) c
             ON CONFLICT (account_id, format) DO UPDATE SET session_digest = EXCLUDED.session_digest,
               renewed_at = EXCLUDED.renewed_at, expires_at = EXCLUDED.expires_at
             RETURNING floor(extract(epoch FROM expires_at))::bigint AS until",
            vec![
                me.into(),
                offer.format.as_str().into(),
                session.to_vec().into(),
                first.to_vec().into(),
                OFFER_SECONDS.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let until = column(&row, "until")?;
    let format = offer.format.as_str();
    // Whether this format had a drawn deck of a set that it may keep: the row
    // written just now holds the first deck, which nobody drew.
    let had = db
        .query_one_raw(statement(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM central_identity.ai_offers o
                   JOIN central_identity.ai_offer_decks d USING (account_id, format, commitment)
                   WHERE o.account_id = $1 AND o.format = $2
                     AND o.commitment IN (SELECT s.commitment FROM ({SET}) s)) AS had"
            ),
            vec![me.into(), format.into(), hexed(&offer.decks).into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    db.execute_raw(statement(
        "DELETE FROM central_identity.ai_offer_decks WHERE account_id = $1 AND format = $2",
        vec![me.into(), format.into()],
    ))
    .await
    .map_err(unavailable)?;
    db.execute_raw(statement(
        &format!(
            "INSERT INTO central_identity.ai_offer_decks (account_id, format, commitment)
             SELECT $1, $2, s.commitment FROM ({SET}) s"
        ),
        vec![me.into(), format.into(), hexed(&offer.decks).into()],
    ))
    .await
    .map_err(unavailable)?;
    if !column::<bool>(&had, "had")? {
        draw(db, me, format).await?;
    }
    Ok(until)
}

/// Draw the deck of the AI's next match in `format`. An offer of one deck
/// from a runner before sets has no set, and keeps its deck.
pub(in crate::accounts::ranked) async fn draw(
    db: &DatabaseTransaction,
    account: Uuid,
    format: &str,
) -> Result<(), Error> {
    db.execute_raw(statement(
        &format!(
            "UPDATE central_identity.ai_offers o SET commitment = n.commitment
             FROM ({DRAWN}) n WHERE o.account_id = $1 AND o.format = $2"
        ),
        vec![account.into(), format.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}
