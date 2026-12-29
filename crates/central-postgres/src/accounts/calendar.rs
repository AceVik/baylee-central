//! The ladder's seasons and the tasks' calendar for an administrator
//! (`docs/administration.md` §"From the game client (25 December 2026)"): read, never
//! written.
use super::{AccountStore, AdminSession, Error, statement};
use central_api::admin::calendar::{
    CALENDAR_AHEAD, CALENDAR_BACK, Calendar, Entry, LadderSeason, MAX_ENTRIES, MAX_SEASONS,
    Standing, stock,
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

const DAY: i64 = 86_400;

fn unavailable<E>(_: E) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

fn limit(most: usize) -> sea_orm::Value {
    i64::try_from(most).unwrap_or(i64::MAX).into()
}

async fn ladder(tx: &DatabaseTransaction) -> Result<Vec<LadderSeason>, Error> {
    tx.query_all_raw(statement(
        "SELECT s.id, floor(extract(epoch FROM s.starts_at))::bigint AS starts_at,
             floor(extract(epoch FROM s.ends_at))::bigint AS ends_at,
             (SELECT count(DISTINCT r.account_id) FROM central_identity.ranked_ratings r
              WHERE r.season_id = s.id AND r.games > 0)::bigint AS players,
             (SELECT count(*) FROM central_identity.ranked_matches m
              WHERE m.season_id = s.id AND m.state = 'finished')::bigint AS matches
         FROM (SELECT * FROM central_identity.ranked_seasons
               ORDER BY starts_at DESC LIMIT $1) s
         ORDER BY s.starts_at DESC",
        vec![limit(MAX_SEASONS)],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        let count = |name| u64::try_from(get::<i64>(row, name)?).map_err(unavailable);
        Ok(LadderSeason {
            id: get::<Uuid>(row, "id")?.into_bytes(),
            starts_at: get(row, "starts_at")?,
            ends_at: get(row, "ends_at")?,
            players: count("players")?,
            matches: count("matches")?,
        })
    })
    .collect()
}

/// When each published Daily and Weekly task begins that is not over at `now`, by kind.
async fn begins(tx: &DatabaseTransaction, now: i64) -> Result<Vec<(String, i64)>, Error> {
    tx.query_all_raw(statement(
        "SELECT kind, starts_at FROM central_identity.challenges
         WHERE scope = 0 AND NOT withdrawn AND ends_at > $1",
        vec![now.into()],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| Ok((get(row, "kind")?, get(row, "starts_at")?)))
    .collect()
}

/// The Daily and the Weekly tasks and the Tower's weeks about `now`.
async fn entries(tx: &DatabaseTransaction, now: i64) -> Result<Vec<Entry>, Error> {
    tx.query_all_raw(statement(
        "SELECT id, kind, starts_at, ends_at, withdrawn, published FROM (
             SELECT id, kind, starts_at, ends_at, withdrawn, true AS published
             FROM central_identity.challenges
             WHERE scope = 0 AND ends_at > $1 AND starts_at < $2
             UNION ALL
             SELECT id, 'tower', starts_at, ends_at, withdrawn, published
             FROM central_identity.tower_seasons WHERE ends_at > $1 AND starts_at < $2) t
         ORDER BY starts_at DESC, kind LIMIT $3",
        vec![
            (now - CALENDAR_BACK * DAY).into(),
            (now + CALENDAR_AHEAD * DAY).into(),
            limit(MAX_ENTRIES),
        ],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        Ok(Entry {
            id: get::<Uuid>(row, "id")?.into_bytes(),
            kind: get(row, "kind")?,
            starts_at: get(row, "starts_at")?,
            ends_at: get(row, "ends_at")?,
            standing: if get(row, "withdrawn")? {
                Standing::Withdrawn
            } else if get(row, "published")? {
                Standing::Published
            } else {
                Standing::Prepared
            },
        })
    })
    .collect()
}

impl AccountStore {
    /// The seasons, the calendar, and until when there are tasks without a gap.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn admin_calendar(&self, session: AdminSession<'_>) -> Result<Calendar, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, session).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint AS now",
                vec![],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        let now: i64 = get(&row, "now")?;
        let ladder = ladder(&tx).await?;
        let entries = entries(&tx, now).await?;
        let begins = begins(&tx, now).await?;
        tx.commit().await.map_err(unavailable)?;
        let ready = |kind: &'static str, step| {
            let begins: Vec<i64> = begins
                .iter()
                .filter(|(of, _)| of == kind)
                .map(|(_, begin)| *begin)
                .collect();
            stock(kind, step, now, &begins)
        };
        Ok(Calendar {
            ladder,
            stock: vec![ready("daily", DAY), ready("weekly", 7 * DAY)],
            entries,
        })
    }
}
