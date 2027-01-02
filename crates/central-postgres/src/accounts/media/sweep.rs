//! Bounded maintenance. Repeated passes also reconcile a restored database.
use super::{AccountStore, ConnectionTrait, Error, Uuid, get, statement, unavailable, uuid};

/// Work taken at once, independently for each queue.
pub const BATCH: usize = 256;

impl AccountStore {
    /// Expire metadata and abandoned starts. Return the next live IDs to check.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn media_sweep(&self, after: Option<[u8; 16]>) -> Result<Vec<[u8; 16]>, Error> {
        for sql in [
            "DELETE FROM central_identity.chat_media WHERE id IN (SELECT id FROM central_identity.chat_media
              WHERE expires <= statement_timestamp() ORDER BY expires LIMIT 256)",
            "UPDATE central_identity.media_starts SET active=false WHERE id IN
             (SELECT id FROM central_identity.media_starts WHERE active AND started<=statement_timestamp()-interval '5 minutes' LIMIT 256)",
            "DELETE FROM central_identity.media_starts WHERE id IN (SELECT id FROM central_identity.media_starts
             WHERE started<=statement_timestamp()-interval '1 hour' ORDER BY started LIMIT 256)",
            "DELETE FROM central_identity.media_report_starts WHERE (account,started) IN
             (SELECT account,started FROM central_identity.media_report_starts
              WHERE started<=statement_timestamp()-interval '24 hours' ORDER BY started LIMIT 256)",
            &format!("DELETE FROM central_identity.media_report_days WHERE (account,day) IN
             (SELECT account,day FROM central_identity.media_report_days
              WHERE day < (statement_timestamp() AT TIME ZONE 'UTC')::date-{} ORDER BY day LIMIT 256)",
              central_api::reports::KEEP_DAYS),
            "DELETE FROM central_identity.media_days WHERE day < (statement_timestamp() AT TIME ZONE 'UTC')::date-29",
            "UPDATE central_identity.media_reports SET submitter=NULL,bytes=NULL,sha256=NULL
             WHERE report_id IN (SELECT m.report_id FROM central_identity.media_reports m
                JOIN central_identity.reports r ON r.id=m.report_id WHERE m.submitter IS NOT NULL
                AND r.created_at<=statement_timestamp()-interval '1 hour' LIMIT 256)",
        ] {
            self.db.execute_raw(statement(sql, vec![])).await.map_err(unavailable)?;
        }
        let sql = "SELECT id FROM central_identity.chat_media WHERE $1::uuid IS NULL OR id>$1 ORDER BY id LIMIT 256";
        let rows = self
            .db
            .query_all_raw(statement(sql, vec![after.map(uuid).into()]))
            .await
            .map_err(unavailable)?;
        rows.iter()
            .map(|r| Ok(*get::<Uuid>(r, "id")?.as_bytes()))
            .collect()
    }

    /// Reconcile missing files and return pending unlink jobs.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn media_missing(&self, missing: Vec<[u8; 16]>) -> Result<Vec<[u8; 16]>, Error> {
        if !missing.is_empty() {
            self.db
                .execute_raw(statement(
                    "DELETE FROM central_identity.chat_media WHERE id=ANY($1)",
                    vec![
                        missing
                            .into_iter()
                            .take(BATCH)
                            .map(uuid)
                            .collect::<Vec<_>>()
                            .into(),
                    ],
                ))
                .await
                .map_err(unavailable)?;
        }
        self.db
            .query_all_raw(statement(
                "SELECT id FROM central_identity.media_unlink ORDER BY id LIMIT 256",
                vec![],
            ))
            .await
            .map_err(unavailable)?
            .iter()
            .map(|r| Ok(*get::<Uuid>(r, "id")?.as_bytes()))
            .collect()
    }

    /// Acknowledge only files already absent.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn media_unlinked(&self, ids: Vec<[u8; 16]>) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.media_unlink WHERE id=ANY($1)",
                vec![
                    ids.into_iter()
                        .take(BATCH)
                        .map(uuid)
                        .collect::<Vec<_>>()
                        .into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    /// Look up a batch of directory entries in a single snapshot. A rename is
    /// protected by its reservation until the publication transaction commits.
    ///
    /// # Errors
    /// Storage failure. Never interpret a failed query as an empty result.
    pub async fn media_kept(&self, ids: Vec<[u8; 16]>) -> Result<Vec<[u8; 16]>, Error> {
        if ids.len() > BATCH {
            return Err(Error::Rejected);
        }
        self.db
            .query_all_raw(statement(
                "SELECT id FROM central_identity.chat_media WHERE id=ANY($1)
             UNION ALL SELECT id FROM central_identity.media_starts WHERE active AND id=ANY($1)",
                vec![ids.into_iter().map(uuid).collect::<Vec<_>>().into()],
            ))
            .await
            .map_err(unavailable)?
            .iter()
            .map(|r| Ok(*get::<Uuid>(r, "id")?.as_bytes()))
            .collect()
    }
}
