//! A reporter discloses an incident and optionally one opened copy.
//! The delivery check confers no authority to open any other message.
use super::{
    AccountStore, ConnectionTrait, Error, Kind, Token, TransactionTrait, Uuid, actor, get, kind,
    statement, unavailable, uuid,
};
use crate::accounts::reports::{GATEWAY_STORED, REPORT_BYTES, level};
use central_api::{
    admin::AdminAnswer,
    chat_media::{Answer, MAX_SHOWN, Request},
    picture::valid_note,
    reports::MAX_CLIENT_RECORD_GZIP,
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const ACCOUNT_BYTES: u64 = GATEWAY_STORED / 8;
/// An account's sum says how much room it took, not which copies.
const STEP: u64 = 1024 * 1024;

/// What the copy of a file may take: a recording is kept as it comes, a
/// picture or a video's sheet of pictures as Central's own PNG.
const fn reserved(what: Kind, bytes: u32) -> u32 {
    if matches!(what, Kind::Voice) || bytes > MAX_SHOWN {
        bytes
    } else {
        MAX_SHOWN
    }
}

// The account lock covers both rolling counts and the daily byte totals.
// Neither has a report or file ID. A separate fingerprint is unique to
// this account and file and goes away with the original.
async fn charge(
    tx: &impl ConnectionTrait,
    me: Uuid,
    id: [u8; 16],
    secret: &Token,
    bytes: u64,
) -> Result<(), Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT count(*) FILTER(WHERE started>statement_timestamp()-interval '1 hour') < 5
           AND count(*) < 20 AS allowed,
           (SELECT coalesce(sum(bytes),0)::bigint FROM central_identity.media_report_days
             WHERE account=$1) AS spent
         FROM central_identity.media_report_starts
         WHERE account=$1 AND started>statement_timestamp()-interval '24 hours'",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    if !get::<bool>(&row, "allowed")?
        || super::count(&row, "spent")?.saturating_add(bytes) > ACCOUNT_BYTES
    {
        return Err(Error::Busy);
    }
    let fingerprint = Sha256::new()
        .chain_update(me.as_bytes())
        .chain_update(id)
        .chain_update(secret.to_secret_bytes().as_slice())
        .finalize();
    let inserted = tx
        .execute_raw(statement(
            "INSERT INTO central_identity.media_reported(original,fingerprint) VALUES($1,$2)
         ON CONFLICT DO NOTHING",
            vec![uuid(id).into(), fingerprint.to_vec().into()],
        ))
        .await
        .map_err(unavailable)?;
    if inserted.rows_affected() != 1 {
        return Err(Error::Rejected);
    }
    tx.execute_raw(statement(
        "INSERT INTO central_identity.media_report_starts(account) VALUES($1)",
        vec![me.into()],
    ))
    .await
    .map_err(unavailable)?;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.media_report_days(account,day,bytes)
         VALUES($1,(statement_timestamp() AT TIME ZONE 'UTC')::date,$2)
         ON CONFLICT(account,day) DO UPDATE SET bytes=media_report_days.bytes+excluded.bytes",
        vec![me.into(), i64::try_from(bytes).map_err(unavailable)?.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

impl AccountStore {
    /// File under the usual report budget. Check delivery and capability without
    /// retaining the cursor, conversation, message key or sender's identity.
    ///
    /// # Errors
    /// No delivery, no capability, invalid report, exhausted budget or storage failure.
    pub async fn media_report(&self, token: &Token, request: Request) -> Result<Answer, Error> {
        let Request::Report {
            seq,
            id,
            secret,
            note,
            evidence,
        } = request
        else {
            return Err(Error::Rejected);
        };
        if !valid_note(&note, 4000)
            || evidence
                .as_ref()
                .is_some_and(|e| !(1..=MAX_CLIENT_RECORD_GZIP).contains(&e.bytes))
        {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, false).await?;
        let sql = "SELECT f.kind,f.access_hash FROM central_identity.chat_deliveries d
             JOIN central_identity.chat_devices k ON k.fingerprint=d.device
             JOIN central_identity.chat_messages m ON m.id=d.message_id
             JOIN central_identity.chat_media f ON f.owner=m.sender
             WHERE d.seq=$1 AND k.account_id=$2 AND m.sender<>$2 AND f.id=$3 AND f.expires>clock_timestamp()";
        let row = tx
            .query_one_raw(statement(
                sql,
                vec![
                    i64::try_from(seq).map_err(|_| Error::Rejected)?.into(),
                    me.into(),
                    uuid(id).into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        let expected = row
            .as_ref()
            .map(|r| get::<Vec<u8>>(r, "access_hash"))
            .transpose()?
            .unwrap_or_else(|| vec![0; 32]);
        if !bool::from(expected.as_slice().ct_eq(&secret.digest())) {
            return Err(Error::Rejected);
        }
        let what = kind(&row.ok_or(Error::Rejected)?)?;
        let source = self_source(&tx).await?;
        let reserved = evidence
            .as_ref()
            .map_or(0, |e| u64::from(reserved(what, e.bytes)));
        let room = (REPORT_BYTES + reserved).next_multiple_of(STEP);
        charge(&tx, me, id, &secret, room).await?;
        level::reserve(
            &tx,
            *source.as_bytes(),
            REPORT_BYTES + reserved,
            GATEWAY_STORED,
        )
        .await?;
        let report = get::<Uuid>(&tx.query_one_raw(statement(
            "INSERT INTO central_identity.reports(gateway_id,gateway_label,channel,reporter,kind,text)
             SELECT $1,'Central','direct',encode(uuid_send(uuidv7()),'hex'),'other',$2
             WHERE (SELECT count(*) FROM central_identity.reports WHERE gateway_id=$1
               AND created_at>statement_timestamp()-interval '1 hour')<120 RETURNING id",
            vec![source.into(),note.into()])).await.map_err(unavailable)?.ok_or(Error::Busy)?,"id")?;
        let sql = "INSERT INTO central_identity.media_reports(report_id,original,kind,bytes,sha256,submitter)
             VALUES($1,$2,$3,$4,$5,$6)";
        tx.execute_raw(statement(
            sql,
            vec![
                report.into(),
                uuid(id).into(),
                i16::from(what.byte()).into(),
                evidence
                    .as_ref()
                    .map(|e| i32::try_from(e.bytes))
                    .transpose()
                    .map_err(unavailable)?
                    .into(),
                evidence.as_ref().map(|e| e.sha256.to_vec()).into(),
                evidence.map(|_| token.digest().to_vec()).into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Answer::Reported {
            report: *report.as_bytes(),
        })
    }

    /// Check the announcement and the session before taking the evidence bytes.
    ///
    /// # Errors
    /// Not this reporter's outstanding part or storage failure.
    pub async fn media_expected(
        &self,
        token: &Token,
        report: [u8; 16],
        bytes: u32,
    ) -> Result<(Kind, [u8; 32], [u8; 16]), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let me = actor(&tx, token, false).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT m.kind,m.sha256 FROM central_identity.media_reports m
             JOIN central_identity.reports r ON r.id=m.report_id
             WHERE r.id=$1 AND m.submitter=$2 AND m.bytes=$3 AND r.deleted_at IS NULL
             AND r.created_at>clock_timestamp()-interval '1 hour' AND m.evidence IS NULL",
                vec![
                    uuid(report).into(),
                    token.digest().to_vec().into(),
                    i32::try_from(bytes).map_err(unavailable)?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        tx.commit().await.map_err(unavailable)?;
        Ok((
            kind(&row)?,
            get::<Vec<u8>>(&row, "sha256")?
                .try_into()
                .map_err(unavailable)?,
            *me.as_bytes(),
        ))
    }

    /// Commit the checked evidence once. A picture has been through the picture worker.
    ///
    /// # Errors
    /// Closed upload window, wrong session, duplicate or storage failure.
    pub async fn media_attach(
        &self,
        token: &Token,
        report: [u8; 16],
        bytes: Vec<u8>,
    ) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        actor(&tx, token, false).await?;
        let sql = "UPDATE central_identity.media_reports m SET evidence=$3,submitter=NULL
             FROM central_identity.reports r WHERE r.id=m.report_id AND r.id=$1 AND m.submitter=$2
             AND m.evidence IS NULL AND r.deleted_at IS NULL AND r.created_at>clock_timestamp()-interval '1 hour'
             AND CASE WHEN m.kind=2 THEN octet_length($3::bytea)=m.bytes ELSE octet_length($3::bytea)<=2097152 END
             RETURNING m.report_id";
        tx.query_one_raw(statement(
            sql,
            vec![
                uuid(report).into(),
                token.digest().to_vec().into(),
                bytes.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
        tx.commit().await.map_err(unavailable)
    }

    /// No file bytes or owner in the desk's preliminary read.
    ///
    /// # Errors
    /// Missing report or administrator rights, or storage failure.
    pub async fn media_review(
        &self,
        cookie: &Token,
        report: [u8; 16],
    ) -> Result<AdminAnswer, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, cookie).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT kind,evidence IS NOT NULL AS ready,EXISTS (
               SELECT FROM central_identity.chat_media WHERE id=original AND expires>statement_timestamp()
             ) AS live FROM central_identity.media_reports WHERE report_id=$1",
                vec![uuid(report).into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(AdminAnswer::MediaReport {
            evidence: get::<bool>(&row, "ready")?.then_some(kind(&row)?),
            live: get(&row, "live")?,
        })
    }

    /// Read one report attachment, on the website only.
    ///
    /// # Errors
    /// Missing evidence or administrator rights, or storage failure.
    pub async fn media_evidence(
        &self,
        cookie: &Token,
        report: [u8; 16],
    ) -> Result<(Kind, Vec<u8>), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (admin, _) = Self::administrator(&tx, cookie).await?;
        let sql = "SELECT kind,evidence FROM central_identity.media_reports WHERE report_id=$1 AND evidence IS NOT NULL";
        let row = tx
            .query_one_raw(statement(sql, vec![uuid(report).into()]))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let copy = (kind(&row)?, get(&row, "evidence")?);
        tx.execute_raw(statement(
            "INSERT INTO central_identity.report_audit(report_id,actor,action,detail)
             VALUES($1,$2,'report.media_opened','')",
            vec![uuid(report).into(), admin.into()],
        ))
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(copy)
    }

    /// A recent administrator sign-in may withdraw only the reported original.
    ///
    /// # Errors
    /// Missing report, stale sign-in, lost role or storage failure.
    pub async fn media_withdraw(
        &self,
        cookie: &Token,
        report: [u8; 16],
    ) -> Result<[u8; 16], Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (admin, _) = Self::administrator(&tx, cookie).await?;
        super::social::lock_accounts(&tx, vec![admin]).await?;
        if Self::administrator(&tx, cookie).await? != (admin, true) {
            return Err(Error::Rejected);
        }
        let row = tx
            .query_one_raw(statement(
                "DELETE FROM central_identity.chat_media f USING central_identity.media_reports m
             WHERE m.report_id=$1 AND m.original=f.id RETURNING f.id",
                vec![uuid(report).into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let sql = "INSERT INTO central_identity.report_audit(report_id,actor,action,detail)
             VALUES($1,$2,'report.media_withdrawn','')";
        tx.execute_raw(statement(sql, vec![uuid(report).into(), admin.into()]))
            .await
            .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(*get::<Uuid>(&row, "id")?.as_bytes())
    }
}

async fn self_source(db: &impl ConnectionTrait) -> Result<Uuid, Error> {
    get(
        &db.query_one_raw(statement(
            "SELECT id FROM central_identity.media_desk",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?,
        "id",
    )
}
