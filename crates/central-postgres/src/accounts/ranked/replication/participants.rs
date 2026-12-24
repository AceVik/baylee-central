//! While their duel is live the two players may resolve their chairs to
//! public handles and deck summaries. Neither operation grants a watch
//! ticket or exposes host identities or stable account and deck identifiers.
use super::super::{boards, scoring};
use super::{Error, column, rpc, statement, unavailable};
use crate::accounts::ai::{SEAT_BADGE, SEAT_JOINS};
use central_api::profile;
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// What the two seats of a live match show each other of their decks. The
/// account fixes the chair: a caller supplies only its own display text, once.
/// The other seat's title waits for the game to start. Until then either
/// player can still leave the match unrated, and a title read before that
/// would let them pick their opponents by deck. The pools the records need
/// arrive with the start anyway.
///
/// The match row stays locked through every read, so a settlement cannot turn
/// a record from before the game into its result, nor end the match between
/// the check that it is live and the title written for it.
pub(super) async fn decks(
    db: &DatabaseTransaction,
    me: Uuid,
    id: Uuid,
    title: Option<&str>,
    placement_credit: bool,
) -> Result<rpc::SeatResponse, Error> {
    if title.is_some_and(|title| !rpc::valid_table_title(title)) {
        return Err(Error::Rejected);
    }
    let row = db
        .query_one_raw(statement(
            "SELECT m.season_id,m.format,m.account_a,m.account_b,m.state='playing' AS playing,
                m.deck_a::text,m.deck_b::text
         FROM central_identity.ranked_matches m
         WHERE m.id=$1 AND $2 IN (m.account_a,m.account_b)
           AND m.state IN ('reserved','playing') FOR SHARE OF m",
            vec![id.into(), me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let accounts = [
        column::<Uuid>(&row, "account_a")?,
        column::<Uuid>(&row, "account_b")?,
    ];
    let seat = i16::from(accounts[0] != me);
    if let Some(title) = title {
        db.execute_raw(statement(
            "INSERT INTO central_identity.ranked_table_titles(match_id,seat,title)
             VALUES ($1,$2,$3) ON CONFLICT (match_id,seat) DO NOTHING",
            vec![id.into(), seat.into(), title.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    let mut decks = [rpc::TableDeck::default(), rpc::TableDeck::default()];
    for shown in db
        .query_all_raw(statement(
            "SELECT seat,title FROM central_identity.ranked_table_titles
             WHERE match_id=$1 AND ($3 OR seat=$2)",
            vec![
                id.into(),
                seat.into(),
                column::<bool>(&row, "playing")?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
    {
        let seat = usize::try_from(column::<i16>(&shown, "seat")?).map_err(unavailable)?;
        decks.get_mut(seat).ok_or(Error::Unavailable)?.title = Some(column(&shown, "title")?);
    }
    let format = column::<String>(&row, "format")?
        .parse()
        .map_err(unavailable)?;
    let season = column::<Uuid>(&row, "season_id")?;
    for ((deck, account), pool) in decks.iter_mut().zip(accounts).zip(["deck_a", "deck_b"]) {
        if let Some(pool) = column::<Option<String>>(&row, pool)? {
            let version = scoring::table_version(&pool)?;
            // A reader rejects the entire response if progress falls below this
            // version's real match count, as after a game that counted nothing;
            // an older one also if it exceeds it. Both can still show the titles.
            deck.standing = boards::table_deck(db, season, account, format, version)
                .await?
                .filter(|s| {
                    let (progress, games) = (u32::from(s.placement_games), s.career.games.min(10));
                    progress == games || placement_credit && progress > games
                });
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
            &format!(
                "SELECT a.display_name, a.tag, {SEAT_BADGE}
         FROM central_identity.ranked_matches m
         CROSS JOIN LATERAL (VALUES (0,m.account_a),(1,m.account_b)) AS s(seat,account_id)
         JOIN central_identity.accounts a ON a.id=s.account_id
         LEFT JOIN central_identity.ai_players p ON p.account_id=s.account_id
         {SEAT_JOINS}
         WHERE m.id=$1 AND $2 IN (m.account_a,m.account_b)
           AND m.state IN ('reserved','playing')
         ORDER BY s.seat"
            ),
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
