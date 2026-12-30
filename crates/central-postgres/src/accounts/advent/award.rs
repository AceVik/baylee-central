//! The Advent award: how many calendars an account opened completely.
//! Nothing is stored for it (`docs/play/advent.md` §"The award").
use super::{DatabaseTransaction, Error, Uuid, api, col, statement, unavailable};
use sea_orm::ConnectionTrait;

/// The years in which this account has all 24 doors recorded, whenever that
/// happened. A door is recorded once per account, year and number, only for
/// a door its campaign has, and stays recorded when its content is corrected.
pub(in crate::accounts) async fn complete_years(
    db: &DatabaseTransaction,
    account: Uuid,
) -> Result<u32, Error> {
    let row = db
        .query_one_raw(statement(
            "SELECT count(*) AS years FROM (
                 SELECT year FROM central_identity.advent_solutions
                 WHERE account_id=$1 GROUP BY year HAVING count(*)=$2
             ) complete",
            vec![account.into(), i64::from(api::DOORS).into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    u32::try_from(col::<i64>(&row, "years")?).map_err(unavailable)
}
