//! Accounts an administrator keeps out of ranked play until a day (migration 000085,
//! `docs/administration.md` §"From the game client (25 December 2026)"). A bar keeps an
//! account from new matches: its waiting search ends with it, a match that runs goes on
//! and counts.
use super::admin::{audit, hold};
use super::{AccountStore, Action, AdminSession, Error, statement};
use central_api::admin::client::Change;
use central_api::ranked::bar::{Bar, MAX_BAR_DAYS, valid_reason};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};
use std::collections::BTreeMap;

const COLUMNS: &str = "account_id, reason,
    floor(extract(epoch FROM set_at))::bigint AS since,
    floor(extract(epoch FROM until))::bigint AS until";

fn unavailable<E>(_: E) -> Error {
    Error::Unavailable
}

fn bar(row: &QueryResult) -> Result<Bar, Error> {
    Ok(Bar {
        since: row.try_get("", "since").map_err(unavailable)?,
        until: row.try_get("", "until").map_err(unavailable)?,
        reason: row.try_get("", "reason").map_err(unavailable)?,
    })
}

/// What keeps `account` out of ranked matches now.
pub(super) async fn of(db: &impl ConnectionTrait, account: Uuid) -> Result<Option<Bar>, Error> {
    db.query_one_raw(statement(
        &format!(
            "SELECT {COLUMNS} FROM central_identity.ranked_bars
             WHERE account_id = $1 AND until > pg_catalog.clock_timestamp()"
        ),
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?
    .as_ref()
    .map(bar)
    .transpose()
}

/// Deletes those that are over, for the operator's daily sweep.
pub(super) async fn sweep(tx: &DatabaseTransaction) -> Result<u64, Error> {
    tx.execute_unprepared(
        "DELETE FROM central_identity.ranked_bars WHERE until <= pg_catalog.clock_timestamp()",
    )
    .await
    .map(|done| done.rows_affected())
    .map_err(unavailable)
}

/// Locks a person's account that can sign in: a search holds a share of the same row
/// while it joins, so it is over before this or sees what this wrote.
async fn lock(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    tx.query_one_raw(statement(
        "SELECT a.id FROM central_identity.accounts a
         WHERE a.id = $1 AND a.credential IS NOT NULL AND NOT EXISTS (
             SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = a.id)
         FOR NO KEY UPDATE OF a",
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|_| ())
    .ok_or(Error::Rejected)
}

impl AccountStore {
    /// The bars that hold now on `accounts`, for an administrator.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn admin_bars(
        &self,
        session: AdminSession<'_>,
        accounts: &[[u8; 16]],
    ) -> Result<BTreeMap<[u8; 16], Bar>, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, session).await?;
        let ids: Vec<Uuid> = accounts.iter().copied().map(Uuid::from_bytes).collect();
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {COLUMNS} FROM central_identity.ranked_bars
                     WHERE account_id = ANY($1) AND until > pg_catalog.clock_timestamp()"
                ),
                vec![ids.into()],
            ))
            .await
            .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        rows.iter()
            .map(|row| {
                let account: Uuid = row.try_get("", "account_id").map_err(unavailable)?;
                Ok((account.into_bytes(), bar(row)?))
            })
            .collect()
    }

    /// Keep a person's account out of new ranked matches for `days` from now, in place of
    /// what stood, and end its waiting search. A match that runs is not touched. Audited
    /// without the reason.
    ///
    /// # Errors
    /// `Rejected` without an administrator, for another administrator's account without a
    /// password sign-in less than 30 minutes old, for values out of bounds, for an AI
    /// player and an account that cannot sign in; storage failure.
    pub async fn bar_ranked(
        &self,
        session: AdminSession<'_>,
        account: [u8; 16],
        days: u16,
        reason: &str,
    ) -> Result<(), Error> {
        if !(1..=MAX_BAR_DAYS).contains(&days) || !valid_reason(reason) {
            return Err(Error::Rejected);
        }
        let change = Change::BarRanked {
            account,
            days,
            reason: reason.to_owned(),
        };
        let account = Uuid::from_bytes(account);
        let (tx, actor) = self
            .acting_administrator_for(session, change.sign_in())
            .await?;
        lock(&tx, account).await?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.ranked_bars AS b (account_id, set_at, until, reason)
             SELECT $1, now.at, now.at + pg_catalog.make_interval(days => $2), $3
             FROM (SELECT pg_catalog.clock_timestamp() AS at) now
             ON CONFLICT (account_id) DO UPDATE
                 SET set_at = EXCLUDED.set_at, until = EXCLUDED.until, reason = EXCLUDED.reason",
            vec![account.into(), i32::from(days).into(), reason.trim().into()],
        ))
        .await
        .map_err(unavailable)?;
        tx.execute_raw(statement(
            "UPDATE central_identity.ranked_tickets SET state = 'closed'
             WHERE account_id = $1 AND state = 'waiting'",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
        audit(&tx, Some(actor), Action::RankedBarred, account).await?;
        tx.commit().await.map_err(unavailable)
    }

    /// Let an account into ranked matches again. One that is not kept out is left as it
    /// is, without a line in the audit.
    ///
    /// # Errors
    /// `Rejected` without an administrator whose password sign-in is less than 30
    /// minutes old; storage failure.
    pub async fn lift_ranked_bar(
        &self,
        session: AdminSession<'_>,
        account: [u8; 16],
    ) -> Result<(), Error> {
        let account = Uuid::from_bytes(account);
        let (tx, actor) = self.acting_administrator_fresh(session, true).await?;
        hold(&tx, account).await?;
        let lifted = tx
            .execute_raw(statement(
                "DELETE FROM central_identity.ranked_bars
                 WHERE account_id = $1 AND until > pg_catalog.clock_timestamp()",
                vec![account.into()],
            ))
            .await
            .map_err(unavailable)?
            .rows_affected();
        if lifted > 0 {
            audit(&tx, Some(actor), Action::RankedBarLifted, account).await?;
        }
        tx.commit().await.map_err(unavailable)
    }
}
