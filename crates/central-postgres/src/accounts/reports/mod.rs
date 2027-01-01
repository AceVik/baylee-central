//! Bug and crash reports (migration 000018, `docs/operations/reports.md`): a gateway
//! files a report's metadata, then its gzip parts, which are stored as they
//! came once their length and SHA-256 equal the announcement and never
//! unpacked here; an administrator lists, reads and triages them
//! (`list.rs`, `triage.rs`). Before a list is read the sweep deletes what
//! the retention says is over. Private chat filings use a fresh reporter
//! reference and a separate, optional copy (`media/reports.rs`). A report token
//! (`report_tokens.rs`) may file, read and triage as its rights say; who
//! acts is `actor.rs`'s.
use super::bughunter;
use super::report_tokens::{ReportToken, still};
use super::tokens::LIVE_TOKEN;
use super::{AccountStore, Error, Token, statement, uuid};
use central_api::report_tokens::ReportScope;
use central_api::reports::{
    Channel, DONE_DAYS, KEEP_DAYS, PART_SECONDS, Part, RecordOrigin, ReportIntake, TRASH_DAYS,
};
use sea_orm::{ConnectionTrait, QueryResult, TransactionTrait, prelude::Uuid};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

mod actor;
mod import;
pub(super) mod level;
mod list;
mod triage;
use actor::Actor;
pub use actor::ReportCaller;
pub use import::{
    ImportedHistory, ImportedNote, ImportedReport, ReportImport, ReportImportRefusal,
};
pub use level::{ALL_STORED, GATEWAY_STORED, OFFICIAL_STORED, REPORT_BYTES};

/// What files a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilerKind {
    /// The official gateway, whose caller the bridge credential proved.
    Official,
    /// An approved registered gateway.
    Gateway,
    /// A report token that holds the right to file.
    Token,
}

/// Who files a report: the authenticated gateway or report token and its
/// name in Central then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filer {
    /// The gateway's id, or the token's.
    pub id: [u8; 16],
    /// Its name in Central.
    pub label: String,
    /// Which of them it is.
    pub kind: FilerKind,
}

impl From<ReportToken> for Filer {
    fn from(token: ReportToken) -> Self {
        Self {
            id: token.id,
            label: token.name,
            kind: FilerKind::Token,
        }
    }
}

impl Filer {
    /// Whether it files reports that came by `channel`: a direct one only
    /// the official gateway, a token's only a token and nothing else.
    fn files(&self, channel: Channel) -> bool {
        match (self.kind, channel) {
            (FilerKind::Official, Channel::Gateway | Channel::Direct)
            | (FilerKind::Gateway, Channel::Gateway)
            | (FilerKind::Token, Channel::Token) => true,
            (FilerKind::Official | FilerKind::Gateway, Channel::Token)
            | (FilerKind::Gateway, Channel::Direct)
            | (FilerKind::Token, Channel::Gateway | Channel::Direct) => false,
        }
    }

    /// A report token is asked again, in the transaction that stores what
    /// it sent: its body came after it was first asked, and a revocation
    /// answered meanwhile ends it.
    async fn again(&self, tx: &impl ConnectionTrait) -> Result<(), Error> {
        if self.kind == FilerKind::Token {
            still(tx, self.id, ReportScope::File).await?;
        }
        Ok(())
    }
}

fn filer(row: &QueryResult, kind: FilerKind) -> Result<Filer, Error> {
    let id: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
    Ok(Filer {
        id: *id.as_bytes(),
        label: row.try_get("", "name").map_err(|_| Error::Unavailable)?,
        kind,
    })
}

/// A line of a report's history that nobody wrote: what a fault an AI player
/// noticed did to it.
pub(super) async fn note_fault(
    db: &impl ConnectionTrait,
    report: Uuid,
    action: &str,
    detail: &str,
) -> Result<(), Error> {
    history(db, report, None, action, detail).await
}

/// One line of a report's history, in `db`'s transaction: who (none for
/// the gateway that filed it or the sweep), what, the change in short.
async fn history(
    db: &impl ConnectionTrait,
    report: Uuid,
    actor: Option<&Actor>,
    action: &str,
    detail: &str,
) -> Result<(), Error> {
    db.execute_raw(statement(
        "INSERT INTO central_identity.report_audit (report_id, actor, token_name, action, detail)
         VALUES ($1, $2, $3, $4, $5)",
        vec![
            report.into(),
            actor.map(|actor| actor.id).into(),
            actor.and_then(|actor| actor.token_name.clone()).into(),
            format!("report.{action}").into(),
            detail.into(),
        ],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// Opens again, in `db`'s transaction, the duplicates of the reports in
/// `going` that do not go with them: a duplicate needs its original, so it
/// becomes `triaged`, with a line in its history.
async fn release(
    db: &impl ConnectionTrait,
    going: &[Uuid],
    actor: Option<&Actor>,
) -> Result<(), Error> {
    if going.is_empty() {
        return Ok(());
    }
    let ids = going
        .iter()
        .map(Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let freed = db
        .query_all_raw(statement(
            "UPDATE central_identity.reports SET status = 'triaged', duplicate_of = NULL, done_at = NULL,
                 revision = revision + 1, updated_at = pg_catalog.clock_timestamp()
             WHERE duplicate_of = ANY(pg_catalog.string_to_array($1::text, ',')::uuid[])
               AND NOT id = ANY(pg_catalog.string_to_array($1::text, ',')::uuid[])
             RETURNING id",
            vec![ids.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
    for row in &freed {
        let id: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
        history(db, id, actor, "duplicate", "none: its original is gone").await?;
    }
    Ok(())
}

/// Deletes, in `db`'s transaction, every report done for [`DONE_DAYS`], in
/// the trash for [`TRASH_DAYS`] or older than [`KEEP_DAYS`], with its parts,
/// notes and opened marks; its history stays, with a line saying so, and a
/// duplicate of it that stays is opened again ([`release`]). Returns how many went.
pub(super) async fn sweep(db: &impl ConnectionTrait) -> Result<u64, Error> {
    let going = db
        .query_all_raw(statement(
            &format!(
                "SELECT id FROM central_identity.reports
                 WHERE done_at < pg_catalog.clock_timestamp() - interval '{DONE_DAYS} days'
                    OR deleted_at < pg_catalog.clock_timestamp() - interval '{TRASH_DAYS} days'
                    OR created_at < pg_catalog.clock_timestamp() - interval '{KEEP_DAYS} days'
                 FOR UPDATE"
            ),
            vec![],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .iter()
        .map(|row| {
            row.try_get::<Uuid>("", "id")
                .map_err(|_| Error::Unavailable)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if going.is_empty() {
        return Ok(0);
    }
    release(db, &going, None).await?;
    let ids = going
        .iter()
        .map(Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",");
    db.execute_raw(statement(
        "DELETE FROM central_identity.reports WHERE id = ANY(pg_catalog.string_to_array($1::text, ',')::uuid[])",
        vec![ids.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    for id in &going {
        history(db, *id, None, "swept", "").await?;
    }
    Ok(going.len() as u64)
}

impl AccountStore {
    /// The approved registered gateway behind `credential`: its credential
    /// pair, or a live token with the `sso` scope. A pending, disabled or
    /// official gateway files nothing this way (the official one files
    /// through the bridge, [`Self::official_filer`]).
    ///
    /// # Errors
    /// `Rejected` for any other credential; storage failure.
    pub async fn report_filer(&self, credential: &Token) -> Result<Filer, Error> {
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT g.id, g.name FROM central_identity.gateways g
                     JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
                     WHERE g.credential_digest = $1 AND NOT g.official
                     UNION ALL
                     SELECT g.id, g.name FROM central_identity.gateway_tokens t
                     JOIN central_identity.gateways g ON g.id = t.gateway_id
                     JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
                     WHERE t.digest = $1 AND t.sso AND {LIVE_TOKEN} AND NOT g.official
                     LIMIT 1"
                ),
                vec![credential.digest().to_vec().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        filer(&row, FilerKind::Gateway)
    }

    /// The report token behind `token` as a report's filer.
    ///
    /// # Errors
    /// `Rejected` for anything but a live report token that may file;
    /// storage failure.
    pub async fn report_token_filer(&self, token: &Token) -> Result<Filer, Error> {
        Ok(self.report_token(token, ReportScope::File).await?.into())
    }

    /// The official gateway as a report's filer; its caller proved the bridge credential.
    ///
    /// # Errors
    /// `Unavailable` without an official row; storage failure.
    pub async fn official_filer(&self) -> Result<Filer, Error> {
        let row = self
            .db
            .query_one_raw(statement(
                "SELECT g.id, g.name FROM central_identity.gateways g WHERE g.official LIMIT 1",
                vec![],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?;
        filer(&row, FilerKind::Official)
    }

    /// File `report` for `filer`, its parts announced. `direct` only from the
    /// official gateway and `token` only from a report token, and only while
    /// the filer's reports and everyone's stay within what they may take
    /// (`level.rs`). Returns the report's id.
    ///
    /// # Errors
    /// `Rejected` for a report out of its bounds, one by a channel that is
    /// not the filer's, or a report token that no longer may file; `Busy`
    /// past what the filer's reports or all reports may take, or while
    /// another filing is weighed; storage failure.
    pub async fn file_report(
        &self,
        filer: &Filer,
        report: &ReportIntake,
    ) -> Result<[u8; 16], Error> {
        report.validate()?;
        if !filer.files(report.channel) {
            return Err(Error::Rejected);
        }
        // A token's report is stored as any caller's with a credential is,
        // and says in a column of its own that a token filed it: the binary
        // before this one knows two channels.
        let (channel, filed_by) = match report.channel {
            Channel::Token => (Channel::Gateway, "token"),
            channel => (channel, "gateway"),
        };
        let record = report.record.as_ref();
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        filer.again(&tx).await?;
        let mut human = report.bughunter.is_some();
        if let Some(seat) = report.human {
            if filer.kind != FilerKind::Official {
                return Err(Error::Rejected);
            }
            // Only a notice depends on it. A seat that ended meanwhile, or that
            // is no person's, costs the notice and never the report.
            human = match bughunter::submission(&tx, uuid(filer.id), seat).await {
                Ok(_) => true,
                Err(Error::Rejected) => false,
                Err(error) => return Err(error),
            };
        }
        let submission = if let Some(credit) = report.bughunter {
            if filer.kind != FilerKind::Official {
                return Err(Error::Rejected);
            }
            let key = bughunter::submission(&tx, uuid(filer.id), credit).await?;
            if let Some(existing) = bughunter::existing(&tx, &key).await? {
                tx.commit().await.map_err(|_| Error::Unavailable)?;
                return Ok(*existing.as_bytes());
            }
            Some(key)
        } else {
            None
        };
        level::admit(&tx, filer, report).await?;
        let row = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.reports (gateway_id, gateway_label, gateway_says, gateway_url,
                     gateway_version, channel, reporter, kind, text, game_id, build_version, build_commit,
                     crash_message, crash_location, signature, client_bytes, client_sha256, record_bytes,
                     record_sha256, record_complete, record_origin, filed_by, bughunter_key)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)
                 RETURNING id",
                vec![
                    uuid(filer.id).into(),
                    filer.label.clone().into(),
                    report.gateway.name.clone().into(),
                    report.gateway.url.clone().into(),
                    report.gateway.version.clone().into(),
                    channel.as_str().into(),
                    report.reporter.clone().into(),
                    report.kind.as_str().into(),
                    report.text.clone().into(),
                    report.game_id.clone().into(),
                    report.build.as_ref().map(|b| b.version.clone()).into(),
                    report.build.as_ref().and_then(|b| b.commit.clone()).into(),
                    report.crash.as_ref().map(|c| c.message.clone()).into(),
                    report.crash.as_ref().map(|c| c.location.clone()).into(),
                    report.signature().into(),
                    report.client.as_ref().map(|p| i32::try_from(p.bytes).unwrap_or(i32::MAX)).into(),
                    report.client.as_ref().map(|p| p.sha256.to_vec()).into(),
                    record.map(|r| i32::try_from(r.bytes).unwrap_or(i32::MAX)).into(),
                    record.map(|r| r.sha256.to_vec()).into(),
                    record.map(|r| r.complete).into(),
                    record.map(|r| r.origin.as_str()).into(),
                    filed_by.into(),
                    submission.into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?;
        let id: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
        if let Some(credit) = report.bughunter {
            bughunter::record(&tx, id, credit).await?;
        }
        if human {
            super::telegram::report(&tx, report).await?;
        }
        let by_token = (filer.kind == FilerKind::Token).then(|| Actor {
            id: uuid(filer.id),
            token_name: Some(filer.label.clone()),
        });
        history(
            &tx,
            id,
            by_token.as_ref(),
            "filed",
            &format!("by {}", filer.label),
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(*id.as_bytes())
    }

    /// The announced length of a part `filer` may still upload for `report`:
    /// its own report, filed within [`PART_SECONDS`], the part announced and
    /// not stored yet. Asked before a body is read, so nothing unannounced
    /// is read at all.
    ///
    /// # Errors
    /// `Rejected` for another gateway's report, one too old or a part not
    /// announced; `Conflict` for a part stored already; storage failure.
    pub async fn report_part_expected(
        &self,
        filer: &Filer,
        report: [u8; 16],
        part: Part,
    ) -> Result<u32, Error> {
        let bytes = match part {
            Part::Client => "client_bytes",
            Part::Record => "record_bytes",
        };
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT r.{bytes} AS bytes, EXISTS (SELECT 1 FROM central_identity.report_parts p
                         WHERE p.report_id = r.id AND p.part = $3) AS stored
                     FROM central_identity.reports r
                     WHERE r.id = $1 AND r.gateway_id = $2
                       AND r.created_at > pg_catalog.clock_timestamp() - interval '{PART_SECONDS} seconds'"
                ),
                vec![uuid(report).into(), uuid(filer.id).into(), part.as_str().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        if row
            .try_get::<bool>("", "stored")
            .map_err(|_| Error::Unavailable)?
        {
            return Err(Error::Conflict);
        }
        let announced: Option<i32> = row.try_get("", "bytes").map_err(|_| Error::Unavailable)?;
        announced
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(Error::Rejected)
    }

    /// Store one announced part of a report `filer` filed within
    /// [`PART_SECONDS`]: once, and only when `gzip` starts as gzip and its
    /// length and SHA-256 equal the announcement (compared in constant time).
    ///
    /// # Errors
    /// `Rejected` for another gateway's report, one too old, a part it did
    /// not announce, bytes other than announced or a report token that no
    /// longer may file; `Conflict` when the part is stored already; storage
    /// failure.
    pub async fn file_report_part(
        &self,
        filer: &Filer,
        report: [u8; 16],
        part: Part,
        gzip: &[u8],
    ) -> Result<(), Error> {
        let (bytes, sha) = match part {
            Part::Client => ("client_bytes", "client_sha256"),
            Part::Record => ("record_bytes", "record_sha256"),
        };
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        filer.again(&tx).await?;
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT r.{bytes} AS bytes, r.{sha} AS sha256 FROM central_identity.reports r
                     WHERE r.id = $1 AND r.gateway_id = $2
                       AND r.created_at > pg_catalog.clock_timestamp() - interval '{PART_SECONDS} seconds'"
                ),
                vec![uuid(report).into(), uuid(filer.id).into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let announced: Option<i32> = row.try_get("", "bytes").map_err(|_| Error::Unavailable)?;
        let digest: Option<Vec<u8>> = row.try_get("", "sha256").map_err(|_| Error::Unavailable)?;
        let (Some(announced), Some(digest)) = (announced, digest) else {
            return Err(Error::Rejected);
        };
        let same = usize::try_from(announced).is_ok_and(|n| n == gzip.len())
            && gzip.starts_with(&[0x1f, 0x8b])
            && bool::from(Sha256::digest(gzip).as_slice().ct_eq(&digest));
        if !same {
            return Err(Error::Rejected);
        }
        let stored = tx
            .execute_raw(statement(
                "INSERT INTO central_identity.report_parts (report_id, part, gzip) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
                vec![uuid(report).into(), part.as_str().into(), gzip.to_vec().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        if stored.rows_affected() == 0 {
            return Err(Error::Conflict);
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }
    /// Read up to 128 KiB without inflating the report. Each page rechecks the role.
    /// # Errors
    /// Invalid offset, missing right or part, or database failure.
    pub async fn report_chunk(
        &self,
        caller: ReportCaller<'_>,
        report: [u8; 16],
        part: Part,
        offset: u32,
    ) -> Result<(Vec<u8>, u32), Error> {
        let start = i32::try_from(offset)
            .ok()
            .and_then(|n| n.checked_add(1))
            .ok_or(Error::Rejected)?;
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Actor::check(&tx, caller, ReportScope::Read).await?;
        let row=tx.query_one_raw(statement(
            "SELECT substring(gzip FROM $3 FOR 131072) AS bytes,octet_length(gzip) AS total FROM central_identity.report_parts
             WHERE report_id=$1 AND part=$2 AND $3<=octet_length(gzip)",vec![uuid(report).into(),part.as_str().into(),start.into()])).await.map_err(|_|Error::Unavailable)?.ok_or(Error::Rejected)?;
        let bytes = row.try_get("", "bytes").map_err(|_| Error::Unavailable)?;
        let total: i32 = row.try_get("", "total").map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok((bytes, u32::try_from(total).map_err(|_| Error::Unavailable)?))
    }

    /// One part of a report as stored, for `caller`: the gzip and, for a
    /// record, who wrote it.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live browser session or a
    /// report token that may read, for an unknown report or a part that has
    /// not arrived; storage failure.
    pub async fn report_part(
        &self,
        caller: ReportCaller<'_>,
        report: [u8; 16],
        part: Part,
    ) -> Result<(Vec<u8>, Option<RecordOrigin>), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Actor::check(&tx, caller, ReportScope::Read).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT p.gzip, r.record_origin FROM central_identity.report_parts p
                 JOIN central_identity.reports r ON r.id = p.report_id
                 WHERE p.report_id = $1 AND p.part = $2",
                vec![uuid(report).into(), part.as_str().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let gzip: Vec<u8> = row.try_get("", "gzip").map_err(|_| Error::Unavailable)?;
        let origin: Option<String> = row
            .try_get("", "record_origin")
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        let origin = match part {
            Part::Record => origin
                .as_deref()
                .map(RecordOrigin::from_stored)
                .transpose()?,
            Part::Client => None,
        };
        Ok((gzip, origin))
    }

    /// The operator's daily sweep of reports (and the one before each list).
    ///
    /// # Errors
    /// Storage failure.
    pub async fn sweep_reports(&self) -> Result<u64, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        let gone = sweep(&tx).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(gone)
    }
}
