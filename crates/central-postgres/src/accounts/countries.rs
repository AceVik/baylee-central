//! Countries in the administration (`docs/administration.md` §"Countries
//! (18 December 2026)", migration 000070): one more registration or
//! password sign-in from a country this month, the administrator's read of
//! the months' counts, and the sweep's deletion of months past [`MONTHS`].
//! The store is handed a country's two letters and never an address; no
//! row names an account.
use super::{AccountStore, AdminSession, Error, statement};
use central_api::admin::countries::{Country, CountryCount, CountryEvent, MONTHS, Tally};
use sea_orm::{ConnectionTrait, DatabaseTransaction, TransactionTrait};

/// The running month's first day (UTC), as a statement writes it.
const THIS_MONTH: &str =
    "pg_catalog.date_trunc('month', pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date";

impl AccountStore {
    /// One more `event` from `country` this month. It never refuses what it
    /// counts: a failure here is the caller's to ignore.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn count_country(&self, country: Country, event: CountryEvent) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                &format!(
                    "INSERT INTO central_identity.country_counts (month, country, event, count)
                     VALUES ({THIS_MONTH}, $1, $2, 1)
                     ON CONFLICT (month, country, event)
                         DO UPDATE SET count = central_identity.country_counts.count + 1"
                ),
                vec![country.as_str().into(), event.as_str().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        Ok(())
    }

    /// The counts of the last [`MONTHS`] months for the administrator behind
    /// `session`, newest month first, then by country and event; a count
    /// below five without its number ([`Tally`]).
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage
    /// failure.
    pub async fn admin_countries(
        &self,
        session: impl Into<AdminSession<'_>>,
    ) -> Result<Vec<CountryCount>, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT (c.month - DATE '1970-01-01')::bigint AS month, c.country, c.event,
                         c.count::bigint AS count
                     FROM central_identity.country_counts c
                     WHERE c.month > {THIS_MONTH} - pg_catalog.make_interval(months => $1)
                     ORDER BY c.month DESC, c.country, c.event"
                ),
                vec![i32::from(MONTHS).into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let get = |row: &sea_orm::QueryResult, column: &str| {
            row.try_get::<String>("", column)
                .map_err(|_| Error::Unavailable)
        };
        let counts = rows
            .iter()
            .map(|row| {
                let code: [u8; 2] = get(row, "country")?
                    .as_bytes()
                    .try_into()
                    .map_err(|_| Error::Unavailable)?;
                let count: i64 = row.try_get("", "count").map_err(|_| Error::Unavailable)?;
                Ok(CountryCount {
                    month: row.try_get("", "month").map_err(|_| Error::Unavailable)?,
                    country: Country::from_code(code).ok_or(Error::Unavailable)?,
                    event: CountryEvent::from_key(&get(row, "event")?).ok_or(Error::Unavailable)?,
                    count: Tally::of(u64::try_from(count).map_err(|_| Error::Unavailable)?),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(counts)
    }
}

/// The sweep's part, in its transaction under the migrator login: the
/// months before the last [`MONTHS`] deleted, which it answers.
pub(super) async fn sweep(tx: &DatabaseTransaction) -> Result<u64, Error> {
    Ok(tx
        .execute_raw(statement(
            &format!(
                "DELETE FROM central_identity.country_counts
                 WHERE month <= {THIS_MONTH} - pg_catalog.make_interval(months => $1)"
            ),
            vec![i32::from(MONTHS).into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected())
}
