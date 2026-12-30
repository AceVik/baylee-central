//! The administration's statistics (`AdminRequest::Statistics`,
//! `docs/administration.md` §"Statistics (18 December 2026)"): counts from
//! what Central keeps already, read in one transaction that checks the
//! role first, and the activity counts the operator's sweep keeps
//! (migration 000069).
//!
//! Every statement here counts; none returns a row that names an account.
//! A match's day is the UTC day it was made, which its version 7 UUID carries, as
//! the list of ranked games counts its period: the period is a range of the
//! primary key.
use super::games::earliest_id;
use super::{AccountStore, AdminSession, Error, statement};
use central_api::admin::stats::{
    Accounts, ActivityDay, DayCount, Durations, GameDay, HOSTS, HostCount, LeagueCount, Outcomes,
    RETENTION_WEEKS, RetentionCell, Statistics, valid_days,
};
use central_api::ranked::{Format, League};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, Value};

/// Seconds in a day.
const DAY: i64 = 86_400;

/// How long the sweep keeps the activity counts, in months.
pub const ACTIVITY_MONTHS: i32 = 25;

/// A person's enrolled account, as a condition on `accounts a`: an AI
/// player has no password and is no person.
const PERSON: &str = "a.credential IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = a.id)";

pub(super) fn get<T: sea_orm::TryGetable>(row: &QueryResult, column: &str) -> Result<T, Error> {
    row.try_get("", column).map_err(|_| Error::Unavailable)
}

pub(super) fn count(row: &QueryResult, column: &str) -> Result<u64, Error> {
    u64::try_from(get::<i64>(row, column)?).map_err(|_| Error::Unavailable)
}

pub(super) fn format(row: &QueryResult) -> Result<Format, Error> {
    get::<String>(row, "format")?
        .parse()
        .map_err(|_| Error::Unavailable)
}

fn seconds(row: &QueryResult, column: &str) -> Result<u32, Error> {
    // a longer game than a u32 holds is no game
    Ok(u32::try_from(get::<i64>(row, column)?.max(0)).unwrap_or(u32::MAX))
}

pub(super) async fn rows(
    tx: &DatabaseTransaction,
    sql: &str,
    values: Vec<Value>,
) -> Result<Vec<QueryResult>, Error> {
    tx.query_all_raw(statement(sql, values))
        .await
        .map_err(|_| Error::Unavailable)
}

/// The day a match was made, as days since 1970, from `m.id`.
const MADE_DAY: &str = "((pg_catalog.uuid_extract_timestamp(m.id) AT TIME ZONE 'UTC')::date
    - DATE '1970-01-01')";

/// Today, as days since 1970 (UTC).
pub(super) async fn today(tx: &DatabaseTransaction) -> Result<i64, Error> {
    let row = rows(
        tx,
        "SELECT ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - DATE '1970-01-01')::bigint AS today",
        vec![],
    )
    .await?;
    get(row.first().ok_or(Error::Unavailable)?, "today")
}

async fn accounts(tx: &DatabaseTransaction) -> Result<Accounts, Error> {
    let found = rows(
        tx,
        &format!(
            "SELECT (SELECT count(*) FROM central_identity.accounts a WHERE {PERSON}) AS people,
                (SELECT count(*) FROM central_identity.ai_players) AS ai"
        ),
        vec![],
    )
    .await?;
    let row = found.first().ok_or(Error::Unavailable)?;
    Ok(Accounts {
        people: count(row, "people")?,
        ai: count(row, "ai")?,
    })
}

/// People's accounts made on each day from `since` (Unix seconds) on, or
/// in each week where `weeks`.
async fn made(tx: &DatabaseTransaction, since: i64, weeks: bool) -> Result<Vec<DayCount>, Error> {
    let unit = if weeks { "week" } else { "day" };
    rows(
        tx,
        &format!(
            "SELECT (pg_catalog.date_trunc('{unit}', a.created_at AT TIME ZONE 'UTC')::date
                    - DATE '1970-01-01')::bigint AS day, count(*) AS n
             FROM central_identity.accounts a
             WHERE {PERSON} AND a.created_at >= pg_catalog.to_timestamp($1::bigint)
             GROUP BY 1 ORDER BY 1"
        ),
        vec![since.into()],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(DayCount {
            day: get(row, "day")?,
            count: count(row, "n")?,
        })
    })
    .collect()
}

async fn games(tx: &DatabaseTransaction, from: Value) -> Result<Vec<GameDay>, Error> {
    rows(
        tx,
        &format!(
            "SELECT {MADE_DAY}::bigint AS day, m.format,
                count(*) FILTER (WHERE m.state = 'finished') AS finished,
                count(*) FILTER (WHERE m.state = 'void') AS void,
                count(*) FILTER (WHERE m.state = 'finished' AND x.arranged = 'fill_in') AS fill_in,
                count(*) FILTER (WHERE m.state = 'finished' AND x.arranged = 'carousel') AS carousel
             FROM central_identity.ranked_matches m
             LEFT JOIN central_identity.ai_matches x ON x.match_id = m.id
             WHERE m.id >= $1 AND m.state IN ('finished', 'void')
             GROUP BY 1, 2 ORDER BY 1, 2"
        ),
        vec![from],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(GameDay {
            day: get(row, "day")?,
            format: format(row)?,
            finished: count(row, "finished")?,
            void: count(row, "void")?,
            fill_in: count(row, "fill_in")?,
            carousel: count(row, "carousel")?,
        })
    })
    .collect()
}

/// How the period's games between a person and an AI ended for the person,
/// from the person's receipt.
async fn people_against_ai(tx: &DatabaseTransaction, from: Value) -> Result<Outcomes, Error> {
    let found = rows(
        tx,
        "SELECT count(*) FILTER (WHERE r.outcome = 1) AS wins,
            count(*) FILTER (WHERE r.outcome = -1) AS losses,
            count(*) FILTER (WHERE r.outcome = 0) AS draws
         FROM central_identity.ranked_matches m
         JOIN central_identity.ai_matches x ON x.match_id = m.id AND x.arranged = 'fill_in'
         JOIN central_identity.ranked_receipts r ON r.match_id = m.id
         WHERE m.id >= $1 AND m.state = 'finished'
         AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = r.account_id)",
        vec![from],
    )
    .await?;
    let row = found.first().ok_or(Error::Unavailable)?;
    Ok(Outcomes {
        wins: count(row, "wins")?,
        losses: count(row, "losses")?,
        draws: count(row, "draws")?,
    })
}

/// The league a stored number names, -1 for the placement games.
fn league(number: i16) -> Result<League, Error> {
    if number < 0 {
        return Ok(League::Unranked);
    }
    usize::try_from(number)
        .ok()
        .and_then(|at| League::PLACED.get(at).copied())
        .ok_or(Error::Unavailable)
}

/// The running season's players by format and league.
async fn leagues(tx: &DatabaseTransaction) -> Result<Vec<LeagueCount>, Error> {
    rows(
        tx,
        "SELECT r.format, CASE WHEN r.games < 10 THEN (-1)::smallint ELSE r.league END AS league,
            count(*) FILTER (WHERE p.account_id IS NULL) AS people,
            count(*) FILTER (WHERE p.account_id IS NOT NULL) AS ai
         FROM central_identity.ranked_ratings r
         LEFT JOIN central_identity.ai_players p ON p.account_id = r.account_id
         WHERE r.season_id = (SELECT s.id FROM central_identity.ranked_seasons s
             WHERE s.starts_at <= pg_catalog.clock_timestamp()
             AND (s.ends_at IS NULL OR s.ends_at > pg_catalog.clock_timestamp()))
         GROUP BY 1, 2 ORDER BY 1, 2",
        vec![],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(LeagueCount {
            format: format(row)?,
            league: league(get::<i16>(row, "league")?)?,
            people: count(row, "people")?,
            ai: count(row, "ai")?,
        })
    })
    .collect()
}

async fn hosts(tx: &DatabaseTransaction, from: Value) -> Result<Vec<HostCount>, Error> {
    rows(
        tx,
        "SELECT m.origin, count(*) AS n FROM central_identity.ranked_matches m
         WHERE m.id >= $1 AND m.state = 'finished'
         GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT $2",
        vec![from, super::admin::limit(HOSTS)],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(HostCount {
            origin: get(row, "origin")?,
            games: count(row, "n")?,
        })
    })
    .collect()
}

async fn durations(tx: &DatabaseTransaction, from: Value) -> Result<Vec<Durations>, Error> {
    rows(
        tx,
        "SELECT m.format, count(*) AS n,
            pg_catalog.percentile_disc(0.5) WITHIN GROUP (ORDER BY t.seconds) AS median,
            pg_catalog.percentile_disc(0.9) WITHIN GROUP (ORDER BY t.seconds) AS p90
         FROM central_identity.ranked_matches m,
             LATERAL (SELECT GREATEST(0, floor(extract(epoch FROM m.finished_at - m.created_at)))::bigint AS seconds) t
         WHERE m.id >= $1 AND m.state = 'finished'
         GROUP BY 1 ORDER BY 1",
        vec![from],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(Durations {
            format: format(row)?,
            games: count(row, "n")?,
            median: seconds(row, "median")?,
            p90: seconds(row, "p90")?,
        })
    })
    .collect()
}

async fn activity(tx: &DatabaseTransaction, first_day: i64) -> Result<Vec<ActivityDay>, Error> {
    rows(
        tx,
        "SELECT (d.day - DATE '1970-01-01')::bigint AS day, d.daily::bigint AS daily, d.weekly::bigint AS weekly
         FROM central_identity.activity_days d
         WHERE d.day >= DATE '1970-01-01' + $1::integer ORDER BY d.day",
        vec![i32::try_from(first_day).map_err(|_| Error::Unavailable)?.into()],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(ActivityDay {
            day: get(row, "day")?,
            daily: count(row, "daily")?,
            weekly: count(row, "weekly")?,
        })
    })
    .collect()
}

async fn retention(
    tx: &DatabaseTransaction,
    first_cohort: i64,
) -> Result<Vec<RetentionCell>, Error> {
    rows(
        tx,
        "SELECT (w.cohort - DATE '1970-01-01')::bigint AS cohort, (w.week - DATE '1970-01-01')::bigint AS week,
            w.accounts::bigint AS accounts
         FROM central_identity.activity_weeks w
         WHERE w.cohort >= DATE '1970-01-01' + $1::integer ORDER BY w.cohort, w.week",
        vec![i32::try_from(first_cohort).map_err(|_| Error::Unavailable)?.into()],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(RetentionCell {
            cohort: get(row, "cohort")?,
            week: get(row, "week")?,
            accounts: count(row, "accounts")?,
        })
    })
    .collect()
}

/// The Monday of the week of `day` (days since 1970, a Thursday).
const fn monday(day: i64) -> i64 {
    day - (day + 3).rem_euclid(7)
}

impl AccountStore {
    /// The statistics of the last `days` UTC days, today among them, for the
    /// administrator behind `session`.
    ///
    /// # Errors
    /// `Rejected` for a period that is no real one or without an
    /// administrator's live session; storage failure.
    pub async fn admin_statistics(
        &self,
        session: impl Into<AdminSession<'_>>,
        days: u16,
    ) -> Result<Statistics, Error> {
        if !valid_days(days) {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let today = today(&tx).await?;
        let first_day = today - i64::from(days) + 1;
        let from = || Value::from(earliest_id(first_day * DAY));
        let first_cohort = monday(today) - 7 * i64::from(RETENTION_WEEKS - 1);
        let statistics = Statistics {
            first_day,
            accounts: accounts(&tx).await?,
            new_accounts: made(&tx, first_day * DAY, false).await?,
            games: games(&tx, from()).await?,
            people_against_ai: people_against_ai(&tx, from()).await?,
            leagues: leagues(&tx).await?,
            hosts: hosts(&tx, from()).await?,
            durations: durations(&tx, from()).await?,
            activity: activity(&tx, first_day).await?,
            retention: retention(&tx, first_cohort).await?,
            cohorts: made(&tx, first_cohort * DAY, true).await?,
        };
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(statistics)
    }
}

/// The sweep's part, in its transaction under the migrator login: where
/// `count` (the operator's switch, off by default), today's activity counts
/// written (again) and this week's retention counts grown; always, counts
/// older than [`ACTIVITY_MONTHS`] deleted, which it answers.
pub(super) async fn sweep(tx: &DatabaseTransaction, count: bool) -> Result<u64, Error> {
    if count {
        counted(tx).await?;
    }
    let mut deleted = 0;
    for sql in [
        "DELETE FROM central_identity.activity_days
         WHERE day < ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - pg_catalog.make_interval(months => $1))",
        "DELETE FROM central_identity.activity_weeks
         WHERE week < ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date - pg_catalog.make_interval(months => $1))",
    ] {
        deleted += tx
            .execute_raw(statement(sql, vec![ACTIVITY_MONTHS.into()]))
            .await
            .map_err(|_| Error::Unavailable)?
            .rows_affected();
    }
    Ok(deleted)
}

/// Today's activity counts and this week's retention, written.
async fn counted(tx: &DatabaseTransaction) -> Result<(), Error> {
    // the people with a password sign-in in the day and the week before now
    tx.execute_raw(statement(
        &format!(
            "WITH t AS (SELECT pg_catalog.clock_timestamp() AS now)
             INSERT INTO central_identity.activity_days (day, daily, weekly)
             SELECT (t.now AT TIME ZONE 'UTC')::date,
                 count(a.id) FILTER (WHERE a.last_sign_in_at > t.now - interval '1 day'),
                 count(a.id)
             FROM t LEFT JOIN central_identity.accounts a
                 ON {PERSON} AND a.last_sign_in_at > t.now - interval '7 days'
             GROUP BY t.now
             ON CONFLICT (day) DO UPDATE SET daily = EXCLUDED.daily, weekly = EXCLUDED.weekly"
        ),
        vec![],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    // of the last 26 weeks' accounts, those signed in this week so far; a
    // count only grows within its week, since a last sign-in only moves on
    tx.execute_raw(statement(
        &format!(
            "WITH t AS (SELECT pg_catalog.date_trunc('week',
                 pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date AS week)
             INSERT INTO central_identity.activity_weeks (cohort, week, accounts)
             SELECT pg_catalog.date_trunc('week', a.created_at AT TIME ZONE 'UTC')::date, t.week, count(*)
             FROM t JOIN central_identity.accounts a
                 ON {PERSON}
                 AND a.last_sign_in_at >= (t.week::timestamp AT TIME ZONE 'UTC')
                 AND a.created_at >= ((t.week - 175)::timestamp AT TIME ZONE 'UTC')
             GROUP BY 1, 2
             ON CONFLICT (cohort, week)
                 DO UPDATE SET accounts = GREATEST(central_identity.activity_weeks.accounts, EXCLUDED.accounts)"
        ),
        vec![],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::monday;

    #[test]
    fn a_week_begins_on_its_monday() {
        // 1970-01-01 was a Thursday; 1969-12-29 the Monday before it
        assert_eq!(monday(0), -3);
        assert_eq!(monday(4), 4); // 1970-01-05, a Monday
        assert_eq!(monday(10), 4);
        assert_eq!(monday(11), 11);
        assert_eq!(monday(20_805), 20_801); // 2026-12-18, a Friday; the 14th
        assert_eq!(monday(-4), -10);
    }
}
