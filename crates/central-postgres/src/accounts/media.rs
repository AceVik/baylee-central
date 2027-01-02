//! Private chat files. A start holds bytes and a slot, never a connection.
use super::{AccountStore, AdminSession, Error, Session, Token, social, statement, uuid};
use central_api::chat_media::{
    ACCOUNT_FILES, Answer, Day, File, Kind, Limits, PAGE, Stored, Totals, Upload,
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};
use subtle::ConstantTimeEq;

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

fn count(row: &QueryResult, name: &str) -> Result<u64, Error> {
    u64::try_from(get::<i64>(row, name)?).map_err(unavailable)
}

fn kind(row: &QueryResult) -> Result<Kind, Error> {
    Kind::read(u8::try_from(get::<i16>(row, "kind")?).map_err(unavailable)?)
        .ok_or(Error::Unavailable)
}

async fn actor(tx: &DatabaseTransaction, token: &Token, sending: bool) -> Result<Uuid, Error> {
    let session = Session::Native(token);
    let me = social::caller(tx, session, false).await?;
    if sending {
        // Finish a reserved upload even when an inventory read is in progress.
        social::lock_accounts(tx, vec![me]).await?;
    } else {
        tx.query_one_raw(statement(
            "SELECT id FROM central_identity.accounts WHERE id=$1 FOR UPDATE SKIP LOCKED",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Busy)?;
    }
    if standing(tx, token).await? != me {
        return Err(Error::Rejected);
    }
    if sending && !may_send(tx, me).await? {
        return Err(Error::Rejected);
    }
    Ok(me)
}

/// The account of a session that stands: a person's, and not suspended.
pub(super) async fn standing(tx: &DatabaseTransaction, token: &Token) -> Result<Uuid, Error> {
    let me = social::caller(tx, Session::Native(token), true).await?;
    let sql =
        "SELECT 1 WHERE NOT EXISTS (SELECT FROM central_identity.ai_players WHERE account_id=$1)
           AND NOT EXISTS (SELECT FROM central_identity.suspensions WHERE account_id=$1
             AND (until_day IS NULL OR until_day > (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date))";
    tx.query_one_raw(statement(sql, vec![me.into()]))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    Ok(me)
}

async fn may_send(tx: &DatabaseTransaction, me: Uuid) -> Result<bool, Error> {
    let row = tx.query_one_raw(statement(
        "SELECT EXISTS (SELECT FROM central_identity.social_contacts WHERE accepted AND (low=$1 OR high=$1))
         OR EXISTS (SELECT FROM central_identity.chat_members WHERE accepted AND account_id=$1) AS eligible",
        vec![me.into()],
    )).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
    get(&row, "eligible")
}

/// Whether a renamed file can be removed after a publication error.
#[derive(Debug, PartialEq, Eq)]
pub enum PublishError {
    /// Publication ended before commit.
    Refused(Error),
    /// The commit outcome must be reconciled with the database.
    Unknown,
}

impl From<Error> for PublishError {
    fn from(error: Error) -> Self {
        Self::Refused(error)
    }
}

/// Disk space with the cumulative published total read just before sampling.
#[derive(Clone, Copy)]
pub struct Space {
    /// Free bytes on the file system.
    pub free: u64,
    /// Stored and queued bytes at the start of the sample.
    pub stored: u64,
    /// Published bytes at the start of the sample.
    pub published: u64,
}

impl Space {
    // Lists and administrator totals may show reclaimed space one sample
    // later. Admission always checks the current transactional total.
    fn snapshot_room(self, limits: Limits, published: u64, pending: u64) -> u64 {
        self.free
            .saturating_sub(limits.floor_bytes)
            .min(limits.store_bytes.saturating_sub(self.stored))
            .saturating_sub(published.saturating_sub(self.published))
            .saturating_sub(pending)
    }

    fn remaining(self, published: u64) -> u64 {
        self.free
            .saturating_sub(published.saturating_sub(self.published))
    }
}

struct Usage {
    files: u64,
    published: u64,
    total: u64,
    own: u64,
    pending: u64,
    slots: u64,
    mine: u64,
}

impl Usage {
    fn room(&self, limits: Limits, sample: Space) -> u64 {
        if self.files >= ACCOUNT_FILES {
            return 0;
        }
        let free = sample.remaining(self.published);
        limits
            .store_bytes
            .saturating_sub(self.total)
            .min(limits.account_bytes.saturating_sub(self.own))
            .min(
                free.saturating_sub(limits.floor_bytes)
                    .saturating_sub(self.pending),
            )
    }

    fn fits(&self, limits: Limits, free: Space, file: &Upload) -> bool {
        limits.allows(file)
            && u64::from(file.bytes) <= self.room(limits, free)
            && self.slots < u64::from(limits.uploads)
            && self.mine < u64::from(limits.account_uploads)
    }
}

async fn usage(tx: &DatabaseTransaction, me: Uuid) -> Result<Usage, Error> {
    let sql = "WITH held AS MATERIALIZED (SELECT owner,bytes FROM central_identity.media_starts WHERE active),
          mine AS (SELECT bytes FROM central_identity.chat_media
                     WHERE owner=$1 AND expires>statement_timestamp()
                   UNION ALL SELECT bytes FROM held WHERE owner=$1),
          pending AS (SELECT coalesce(sum(bytes),0) AS bytes, count(*) AS slots,
                      count(*) FILTER(WHERE owner=$1) AS mine FROM held)
         SELECT stored+p.bytes AS total, published, p.bytes AS pending, p.slots, p.mine,
           (SELECT count(*) FROM mine) AS files, (SELECT coalesce(sum(bytes),0) FROM mine) AS own
         FROM central_identity.media_space CROSS JOIN pending p";
    let row = tx
        .query_one_raw(statement(sql, vec![me.into()]))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    Ok(Usage {
        total: count(&row, "total")?,
        own: count(&row, "own")?,
        pending: count(&row, "pending")?,
        slots: count(&row, "slots")?,
        mine: count(&row, "mine")?,
        files: count(&row, "files")?,
        published: count(&row, "published")?,
    })
}

async fn record(db: &impl ConnectionTrait, what: Kind, ok: bool) -> Result<(), Error> {
    db.execute_raw(statement(
        "INSERT INTO central_identity.media_days(day,kind,uploads,refusals)
         VALUES ((statement_timestamp() AT TIME ZONE 'UTC')::date,$1,$2,$3)
         ON CONFLICT(day,kind) DO UPDATE SET uploads=media_days.uploads+excluded.uploads,
           refusals=media_days.refusals+excluded.refusals",
        vec![
            i16::from(what.byte()).into(),
            i64::from(ok).into(),
            i64::from(!ok).into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

impl AccountStore {
    /// Count a refused declaration, without retaining its owner.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn media_refused(&self, what: Kind) -> Result<(), Error> {
        record(&self.db, what, false).await
    }

    /// Stored and cumulative published bytes before sampling free space.
    ///
    /// # Errors
    /// Missing counter or storage failure.
    pub async fn media_space(&self) -> Result<(u64, u64), Error> {
        let row = self
            .db
            .query_one_raw(statement(
                "SELECT stored,published FROM central_identity.media_space",
                vec![],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        Ok((count(&row, "stored")?, count(&row, "published")?))
    }

    /// Take a slot and reserve the whole length, including for competing processes.
    ///
    /// # Errors
    /// No eligible native session, insufficient room or storage failure.
    pub async fn media_reserve(
        &self,
        token: &Token,
        file: &Upload,
        limits: Limits,
        free: Space,
    ) -> Result<[u8; 16], Error> {
        if !limits.allows(file) {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, false).await?;
        // The account row serializes charging. Only successful reservations
        // hold bytes. A refusal still spends one of this hour's starts.
        let row = tx
            .query_one_raw(statement(
                "SELECT count(*) < $2 AS allowed FROM central_identity.media_starts
             WHERE owner=$1 AND started>statement_timestamp()-interval '1 hour'",
                vec![me.into(), i64::from(limits.hourly).into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        if !get::<bool>(&row, "allowed")? {
            return Err(Error::Busy);
        }
        let eligible = may_send(&tx, me).await?;
        let alone = eligible
            && get::<bool>(
                &tx.query_one_raw(statement(
                    "SELECT pg_catalog.pg_try_advisory_xact_lock(1862384219,93) AS alone",
                    vec![],
                ))
                .await
                .map_err(unavailable)?
                .ok_or(Error::Unavailable)?,
                "alone",
            )?;
        // This fresh snapshot sees all previous admissions. Publication moves
        // the same bytes from pending to stored in one transaction.
        let active = alone && usage(&tx, me).await?.fits(limits, free, file);
        let row = tx.query_one_raw(statement(
            "INSERT INTO central_identity.media_starts(owner,bytes,active) VALUES($1,$2,$3) RETURNING id",
            vec![me.into(),i32::try_from(file.bytes).map_err(unavailable)?.into(),active.into()],
        )).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
        let id = get::<Uuid>(&row, "id")?;
        tx.commit().await.map_err(unavailable)?;
        if !eligible {
            return Err(Error::Rejected);
        }
        active.then_some(*id.as_bytes()).ok_or(Error::Busy)
    }

    /// Release a failed start. Its hourly charge remains.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn media_cancel(&self, id: [u8; 16]) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "UPDATE central_identity.media_starts SET active=false WHERE id=$1 AND active",
                vec![uuid(id).into()],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    /// Publish after the rename, rechecking session and relationship under lock.
    ///
    /// # Errors
    /// As for admission, including a lost or expired reservation.
    pub async fn media_publish(
        &self,
        token: &Token,
        id: [u8; 16],
        file: &Upload,
        days: u32,
    ) -> Result<Stored, PublishError> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, true).await?;
        let sql = "WITH taken AS (UPDATE central_identity.media_starts SET active=false
                WHERE id=$1 AND owner=$2 AND active AND bytes=$3
                AND started > clock_timestamp()-interval '5 minutes' RETURNING id,owner,bytes)
             INSERT INTO central_identity.chat_media(id,owner,bytes,kind,sha256,access_hash,expires)
               SELECT id,owner,bytes,$4,$5,$6,clock_timestamp()+$7::int*interval '24 hours' FROM taken
             RETURNING floor(extract(epoch FROM expires))::bigint AS expires";
        let row = tx
            .query_one_raw(statement(
                sql,
                vec![
                    uuid(id).into(),
                    me.into(),
                    i32::try_from(file.bytes).map_err(unavailable)?.into(),
                    i16::from(file.kind.byte()).into(),
                    file.sha256.to_vec().into(),
                    file.access.to_vec().into(),
                    i32::try_from(days).map_err(unavailable)?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let expires = get(&row, "expires")?;
        record(&tx, file.kind, true).await?;
        tx.commit().await.map_err(|_| PublishError::Unknown)?;
        Ok(Stored { id, expires })
    }

    /// Owner inventory, also after a friendship ends.
    ///
    /// # Errors
    /// No native session or storage failure.
    pub async fn media_list(
        &self,
        token: &Token,
        after: Option<[u8; 16]>,
        limits: Limits,
        free: Space,
    ) -> Result<Answer, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, false).await?;
        let rows = tx
            .query_all_raw(statement(
                "SELECT id,kind,bytes,floor(extract(epoch FROM expires))::bigint AS expires
             FROM central_identity.chat_media WHERE owner=$1 AND expires>statement_timestamp()
             AND ($2::uuid IS NULL OR id>$2) ORDER BY id LIMIT $3",
                vec![
                    me.into(),
                    after.map(uuid).into(),
                    i64::try_from(PAGE + 1).map_err(unavailable)?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        let mut files = Vec::new();
        for row in rows.iter().take(PAGE) {
            files.push(File {
                stored: Stored {
                    id: *get::<Uuid>(row, "id")?.as_bytes(),
                    expires: get(row, "expires")?,
                },
                bytes: u32::try_from(get::<i32>(row, "bytes")?).map_err(unavailable)?,
                kind: kind(row)?,
            });
        }
        let used = usage(&tx, me).await?;
        let room =
            used.room(limits, free)
                .min(free.snapshot_room(limits, used.published, used.pending));
        tx.commit().await.map_err(unavailable)?;
        Ok(Answer::List {
            files,
            more: rows.len() > PAGE,
            room,
        })
    }

    /// Withdraw only a file the caller owns.
    ///
    /// # Errors
    /// Wrong owner, missing session or storage failure.
    pub async fn media_delete(&self, token: &Token, id: [u8; 16]) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, false).await?;
        let sql = "DELETE FROM central_identity.chat_media WHERE id=$1 AND owner=$2 RETURNING id";
        tx.query_one_raw(statement(sql, vec![uuid(id).into(), me.into()]))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        tx.commit().await.map_err(unavailable)
    }

    /// One statement, one fixed width result and one digest comparison for every lookup.
    ///
    /// # Errors
    /// All negative decisions are indistinguishable to the caller.
    pub async fn media_download(
        &self,
        token: &Token,
        id: [u8; 16],
        secret: &Token,
    ) -> Result<u32, Error> {
        let sql = "WITH lookup AS MATERIALIZED (
               SELECT coalesce(f.access_hash,decode(repeat('00',32),'hex')) AS expected,
                  coalesce(f.bytes,0) AS bytes,coalesce(f.expires>statement_timestamp(),false) AS live,
                  coalesce(f.owner,$1) AS owner,coalesce(a.id,$1) AS reader,a.id IS NOT NULL AS signed_in
               FROM (VALUES(1)) dummy(x)
               LEFT JOIN central_identity.chat_media f ON f.id=$1
               LEFT JOIN central_identity.sessions s ON s.digest=$2 AND s.kind='native' AND s.expires_at>statement_timestamp()
               LEFT JOIN central_identity.accounts a ON a.id=s.account_id AND a.credential_revision=s.credential_revision
                  AND a.credential IS NOT NULL AND a.tag IS NOT NULL AND a.display_name IS NOT NULL
             ), checks AS MATERIALIZED (
               SELECT l.*,
                 EXISTS (SELECT FROM central_identity.social_blocks
                   WHERE (owner=l.owner AND blocked=l.reader) OR (owner=l.reader AND blocked=l.owner)) AS blocked,
                 EXISTS (SELECT FROM central_identity.social_contacts WHERE accepted
                   AND low=least(l.reader,l.owner) AND high=greatest(l.reader,l.owner)) AS contact,
                 EXISTS (SELECT FROM central_identity.chat_members m JOIN central_identity.chat_members n USING(group_id)
                   WHERE m.account_id=l.reader AND n.account_id=l.owner AND m.accepted AND n.accepted) AS member,
                 EXISTS (SELECT FROM central_identity.ai_players WHERE account_id=l.reader) AS ai,
                 EXISTS (SELECT FROM central_identity.suspensions WHERE account_id=l.reader AND
                   (until_day IS NULL OR until_day>(CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date)) AS suspended
               FROM lookup l)
             SELECT expected,bytes,live AND signed_in AND NOT ai AND NOT suspended AND NOT blocked
               AND (owner=reader OR contact OR member) AS allowed FROM checks";
        let row = self
            .db
            .query_one_raw(statement(
                sql,
                vec![uuid(id).into(), token.digest().to_vec().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        let expected: [u8; 32] = get::<Vec<u8>>(&row, "expected")?
            .try_into()
            .map_err(unavailable)?;
        let valid = bool::from(expected.ct_eq(&secret.digest()));
        let bytes = u32::try_from(get::<i32>(&row, "bytes")?).map_err(unavailable)?;
        (valid & get::<bool>(&row, "allowed")?)
            .then_some(bytes)
            .ok_or(Error::Rejected)
    }

    /// Current aggregate and 30 UTC days, for an administrator.
    ///
    /// # Errors
    /// No administrator session or storage failure.
    pub async fn media_totals(
        &self,
        session: AdminSession<'_>,
        limits: Limits,
        free: Space,
    ) -> Result<Totals, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, session).await?;
        let sql = "SELECT count(*) FILTER(WHERE expires>statement_timestamp()) AS files,
              coalesce(sum(bytes) FILTER(WHERE expires>statement_timestamp()),0) AS bytes,
              (SELECT published FROM central_identity.media_space) AS published,
              (SELECT coalesce(sum(bytes),0) FROM central_identity.media_starts WHERE active) AS pending
             FROM central_identity.chat_media";
        let row = tx
            .query_one_raw(statement(sql, vec![]))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        let pending = count(&row, "pending")?;
        let room = free.snapshot_room(limits, count(&row, "published")?, pending);
        let mut days = Vec::new();
        let sql = "SELECT to_char(day,'YYYY-MM-DD') AS day,kind,uploads,refusals
            FROM central_identity.media_days WHERE day >= (statement_timestamp() AT TIME ZONE 'UTC')::date-29
            ORDER BY day DESC,kind LIMIT 90";
        for row in tx
            .query_all_raw(statement(sql, vec![]))
            .await
            .map_err(unavailable)?
        {
            days.push(Day {
                day: get(&row, "day")?,
                kind: kind(&row)?,
                uploads: count(&row, "uploads")?,
                refusals: count(&row, "refusals")?,
            });
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(Totals {
            files: count(&row, "files")?,
            bytes: count(&row, "bytes")?,
            room,
            days,
        })
    }
}

mod reports;
mod sweep;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reservation_consumes_the_last_slot_and_byte_only_once() {
        let limits = Limits::default();
        for kind in [Kind::Picture, Kind::Voice, Kind::Video] {
            let file = Upload {
                kind,
                bytes: limits.maximum(kind),
                sha256: [0; 32],
                access: [0; 32],
            };
            let size = u64::from(file.bytes);
            let edge = Usage {
                total: limits.store_bytes - size,
                own: limits.account_bytes - size,
                pending: 42,
                slots: u64::from(limits.uploads) - 1,
                mine: u64::from(limits.account_uploads) - 1,
                files: ACCOUNT_FILES - 1,
                published: 10,
            };
            let free = Space {
                free: limits.floor_bytes + edge.pending + size,
                stored: edge.total,
                published: 10,
            };
            assert!(edge.fits(limits, free, &file));
            assert_eq!(free.snapshot_room(limits, edge.published, 0), size);
            assert_eq!(free.snapshot_room(limits, edge.published + 1, 0), size - 1);
            assert!(!edge.fits(
                limits,
                Space {
                    free: free.free - 1,
                    ..free
                },
                &file
            ));
            assert!(!edge.fits(
                limits,
                Space {
                    free: limits.floor_bytes - 1,
                    ..free
                },
                &file
            ));
            for bytes in [0, central_api::chat_media::MIN_FILE - 1, file.bytes + 1] {
                assert!(
                    !Usage {
                        total: 0,
                        own: 0,
                        ..edge
                    }
                    .fits(
                        limits,
                        Space {
                            free: u64::MAX,
                            ..free
                        },
                        &Upload { bytes, ..file }
                    )
                );
            }
            for over in [
                Usage {
                    total: edge.total + 1,
                    ..edge
                },
                Usage {
                    own: edge.own + 1,
                    ..edge
                },
                Usage {
                    pending: edge.pending + 1,
                    ..edge
                },
                Usage {
                    slots: edge.slots + 1,
                    ..edge
                },
                Usage {
                    mine: edge.mine + 1,
                    ..edge
                },
                Usage {
                    files: ACCOUNT_FILES,
                    ..edge
                },
                Usage {
                    published: edge.published + 1,
                    ..edge
                },
            ] {
                assert!(!over.fits(limits, free, &file));
            }
        }
    }
}
