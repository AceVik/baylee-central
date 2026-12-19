//! While their duel is live the two players may resolve their chairs to
//! public handles and deck summaries. Neither operation grants a watch
//! ticket or exposes host identities or stable account and deck identifiers.
use super::super::{boards, scoring};
use super::{Error, column, rpc, statement, unavailable};
use central_api::profile;
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// Authenticate both operations against the same live match. A client
/// supplies only its own display text. Retries can never overwrite it.
/// The match row remains locked through both exact-version lookups, so
/// a concurrent settlement cannot turn a pre-game record into the result.
pub(super) async fn decks(
    db: &DatabaseTransaction,
    me: Uuid,
    id: Uuid,
    title: Option<&str>,
) -> Result<rpc::SeatResponse, Error> {
    if let Some(title) = title {
        if !rpc::valid_table_title(title) {
            return Err(Error::Rejected);
        }
        db.execute_raw(statement(
            "UPDATE central_identity.ranked_matches
             SET title_a=CASE WHEN account_a=$2 THEN $3 ELSE title_a END,
                 title_b=CASE WHEN account_b=$2 THEN $3 ELSE title_b END
             WHERE id=$1 AND state IN ('reserved','playing')
               AND ((account_a=$2 AND title_a IS NULL) OR (account_b=$2 AND title_b IS NULL))",
            vec![id.into(), me.into(), title.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    let row = db
        .query_one_raw(statement(
            "SELECT m.season_id,m.format,m.account_a,m.account_b,m.title_a,m.title_b,
                m.deck_a::text,m.deck_b::text
         FROM central_identity.ranked_matches m
         WHERE m.id=$1 AND $2 IN (m.account_a,m.account_b)
           AND m.state IN ('reserved','playing') FOR SHARE OF m",
            vec![id.into(), me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let format = column::<String>(&row, "format")?
        .parse()
        .map_err(unavailable)?;
    let season = column::<Uuid>(&row, "season_id")?;
    let mut decks = [rpc::TableDeck::default(), rpc::TableDeck::default()];
    for (deck, (title, account, pool)) in decks.iter_mut().zip([
        ("title_a", "account_a", "deck_a"),
        ("title_b", "account_b", "deck_b"),
    ]) {
        deck.title = column(&row, title)?;
        if let Some(pool) = column::<Option<String>>(&row, pool)? {
            deck.standing = boards::table_deck(
                db,
                season,
                column(&row, account)?,
                format,
                scoring::table_version(&pool)?,
            )
            .await?;
        }
    }
    Ok(rpc::SeatResponse::TableDecks {
        match_id: id.into_bytes(),
        format,
        decks,
    })
}

pub(super) async fn read(
    db: &DatabaseTransaction,
    me: Uuid,
    id: Uuid,
) -> Result<rpc::SeatResponse, Error> {
    let rows = db
        .query_all_raw(statement(
            "SELECT a.display_name, a.tag, p.kind AS ai_kind, p.label AS ai_label
         FROM central_identity.ranked_matches m
         CROSS JOIN LATERAL (VALUES (0,m.account_a),(1,m.account_b)) AS s(seat,account_id)
         JOIN central_identity.accounts a ON a.id=s.account_id
         LEFT JOIN central_identity.ai_players p ON p.account_id=s.account_id
         WHERE m.id=$1 AND $2 IN (m.account_a,m.account_b)
           AND m.state IN ('reserved','playing')
         ORDER BY s.seat",
            vec![id.into(), me.into()],
        ))
        .await
        .map_err(unavailable)?;
    let [first, second] = rows.as_slice() else {
        return Err(Error::Rejected);
    };
    let handle = |row| -> Result<Option<String>, Error> {
        let (name, tag) = super::super::super::profiles::columns(row)?;
        Ok(name.zip(tag).map(|(name, tag)| profile::handle(&name, tag)))
    };
    Ok(rpc::SeatResponse::Participants {
        match_id: *id.as_bytes(),
        seats: [handle(first)?, handle(second)?],
        ai: [
            crate::accounts::ai::badge_of(first)?,
            crate::accounts::ai::badge_of(second)?,
        ],
    })
}
