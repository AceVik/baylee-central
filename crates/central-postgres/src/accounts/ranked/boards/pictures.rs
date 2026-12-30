//! The pictures of the players on a page of a board, for anybody who reads
//! the board (`docs/gateways/ranked.md` §"Pictures on the boards").
use super::super::{column, statement, unavailable, uuid};
use central_api::{
    Error,
    ranked::{BOARD_PICTURES, BoardPicture, Id},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// The current pictures of `accounts`, in their order. An account answers
/// under the conditions of its public profile (`profiles::shown`: enrolled,
/// named, its profile public) and only while it stands on a board, so the
/// answer names no picture the profile's page does not show; every other one
/// is absent, whatever the reason.
///
/// # Errors
/// `Rejected` for more accounts than a page holds; storage failure.
pub(super) async fn read(
    db: &DatabaseTransaction,
    accounts: &[Id],
) -> Result<Vec<BoardPicture>, Error> {
    if accounts.len() > BOARD_PICTURES {
        return Err(Error::Rejected);
    }
    let mut asked: Vec<Uuid> = accounts.iter().map(|id| uuid(*id)).collect();
    asked.sort_unstable();
    asked.dedup();
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let rows = db
        .query_all_raw(statement(
            "SELECT a.id,p.key,p.sequence IS NOT NULL AS moving
             FROM central_identity.accounts a
             JOIN central_identity.pictures p ON p.account_id=a.id
             WHERE a.id=ANY($1) AND a.credential IS NOT NULL AND a.public_profile
             AND a.display_name IS NOT NULL AND a.tag IS NOT NULL
             AND EXISTS (SELECT 1 FROM central_identity.ranked_ratings r WHERE r.account_id=a.id)",
            vec![asked.into()],
        ))
        .await
        .map_err(unavailable)?;
    let mut found = rows
        .iter()
        .map(|row| {
            Ok(BoardPicture {
                account: *column::<Uuid>(row, "id")?.as_bytes(),
                key: column::<Vec<u8>>(row, "key")?
                    .try_into()
                    .map_err(|_| Error::Unavailable)?,
                moving: column(row, "moving")?,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    found.sort_by_key(|picture| accounts.iter().position(|id| *id == picture.account));
    Ok(found)
}
