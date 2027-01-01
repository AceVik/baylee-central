//! The administrator's list and counts use separate projections from the individual view.
use super::super::{admin, stats};
use super::{AccountStore, AdminSession, Error, TODAY, get, unavailable};
use central_api::{
    about::{Filter, Group, Person, SOURCES, Sort, language},
    admin::{AccountQuery, countries::Tally},
};
use sea_orm::{ConnectionTrait, TransactionTrait};

impl AccountStore {
    /// At most fifty rows with an id tie breaker for every sort order.
    /// # Errors
    /// Disabled, invalid filter, missing administrator role or storage failure.
    pub async fn people(
        &self,
        by: impl Into<AdminSession<'_>>,
        f: &Filter,
    ) -> Result<(Vec<Person>, bool), Error> {
        self.enabled()?;
        if f.country
            .as_ref()
            .is_some_and(|s| s.len() != 2 || !s.bytes().all(|c| c.is_ascii_uppercase()))
            || f.language.as_ref().is_some_and(|s| !language(s))
            || f.source.as_deref().is_some_and(|s| !SOURCES.contains(&s))
            || f.registered_by
                .as_deref()
                .is_some_and(|s| !matches!(s, "website" | "unknown"))
            || f.active.is_some_and(|n| !(1..=400).contains(&n))
        {
            return Err(Error::Rejected);
        }
        let (text, tag) = match f.query.as_deref().map(AccountQuery::parse).transpose()? {
            Some(AccountQuery::Text(s) | AccountQuery::Name(s)) => (Some(s), None),
            Some(AccountQuery::Tag(n)) => {
                (None, Some(i32::try_from(n).map_err(|_| Error::Rejected)?))
            }
            None => (None, None),
        };
        let order = match f.sort {
            Sort::Newest => "id DESC",
            Sort::Oldest => "id",
            Sort::Name => "lower(display_name),id",
            Sort::Recent => "last_sign_in_at DESC NULLS LAST,id DESC",
        };
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        let rows=stats::rows(&tx,&format!(
            "WITH candidates AS (
             SELECT {},p.country,p.page_language,p.source AS channel,p.registered_by,
             (SELECT max(day) FROM central_identity.account_days WHERE account_id=a.id AND day>{TODAY}-400) AS seen,
             (a.created_at AT TIME ZONE 'UTC')::date AS made,
             EXISTS(SELECT 1 FROM central_identity.ranked_bars b WHERE b.account_id=a.id AND b.until>CURRENT_TIMESTAMP) AS barred
             FROM central_identity.accounts a LEFT JOIN central_identity.account_about p ON p.account_id=a.id
             WHERE ($1::text IS NULL OR strpos(a.username_key,$1)>0 OR strpos(lower(a.display_name),$1)>0)
             AND ($2::int IS NULL OR a.tag=$2)
             AND ($3::text IS NULL OR p.country=$3)
             AND ($4::text IS NULL OR lower($4) IN (lower(p.page_language),lower(p.browser_language),lower(p.client_language)))
             AND ($5::text IS NULL OR p.source=$5)
             AND ($6::text IS NULL OR COALESCE(p.registered_by,'unknown')=$6))
             SELECT *,to_char(seen,'YYYY-MM-DD') AS last_active FROM candidates
             WHERE ($7::int IS NULL OR seen>{TODAY}-$7)
             AND (NOT $8 OR (registered_by IS NOT NULL AND enrolled AND made>{TODAY}-400 AND made<{TODAY} AND seen=made))
             AND (NOT $9 OR admin) AND (NOT $10 OR barred)
             ORDER BY {order} LIMIT 51 OFFSET $11",admin::ACCOUNT_COLUMNS),
            vec![text.into(),tag.into(),f.country.clone().into(),f.language.clone().into(),f.source.clone().into(),
                 f.registered_by.clone().into(),f.active.map(i32::from).into(),f.never_returned.into(),f.admin.into(),
                 f.barred.into(),i64::from(f.offset).into()]).await?;
        let people = rows
            .iter()
            .take(50)
            .map(|row| {
                Ok(Person {
                    account: admin::account(row)?,
                    country: get(row, "country")?,
                    language: get(row, "page_language")?,
                    source: get(row, "channel")?,
                    registered_by: get(row, "registered_by")?,
                    last_active: get(row, "last_active")?,
                    barred: get(row, "barred")?,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        Ok((people, rows.len() > 50))
    }

    /// Enrolled registrations observed while enabled. No individual answers leave the query.
    /// # Errors
    /// Disabled, out-of-range period, missing administrator role or storage failure.
    pub async fn registrations(
        &self,
        by: impl Into<AdminSession<'_>>,
        days: u16,
    ) -> Result<Vec<Group>, Error> {
        self.enabled()?;
        if !central_api::admin::stats::valid_days(days) {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        tx.execute_unprepared("SET LOCAL statement_timeout = '5s'")
            .await
            .map_err(unavailable)?;
        let rows = stats::rows(
            &tx,
            include_str!("groups.sql"),
            vec![i32::from(days).into()],
        )
        .await?;
        let groups = rows
            .iter()
            .map(|row| {
                Ok(Group {
                    dimension: get(row, "dimension")?,
                    value: get(row, "value")?,
                    count: Tally::of(stats::count(row, "n")?),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        Ok(groups)
    }
}
