//! Faults of the program that AIs notice (`docs/play/ai-setup.md` §14). One
//! fault is one report among the players' own, whoever saw it and how often;
//! each time it was seen is a line beside it. The texts of the first few are
//! kept, later ones count.
use super::{Error, column, statement, unavailable};
use crate::accounts::ai::TODAY;
use crate::accounts::reports::note_fault;
use central_api::ranked::Format;
use central_api::ranked::ai::Response;
use central_api::ranked::ai::fault::{
    Fault, KEPT_WHOLE, LABEL, MISREAD, PER_DAY, PER_DAY_ALL, PER_MATCH,
};
use central_api::reports::hex;
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// The AI's match a fault is about.
struct Played {
    host: Uuid,
    gateway: String,
    game: Option<Uuid>,
    format: Format,
    own: String,
    opponent: String,
}

async fn played(db: &DatabaseTransaction, me: Uuid, id: Uuid) -> Result<Played, Error> {
    let row = db
        .query_one_raw(statement(
            "SELECT m.host_id, m.origin, m.game_id, m.format, COALESCE(a.display_name, '') AS own,
               COALESCE(o.display_name, '') AS opponent
             FROM central_identity.ranked_matches m
             JOIN central_identity.accounts a ON a.id = $1
             JOIN central_identity.accounts o
               ON o.id = CASE WHEN m.account_a = $1 THEN m.account_b ELSE m.account_a END
             WHERE m.id = $2 AND $1 IN (m.account_a, m.account_b)
               AND m.created_at > pg_catalog.clock_timestamp() - interval '2 days'",
            vec![me.into(), id.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    Ok(Played {
        host: column(&row, "host_id")?,
        gateway: column(&row, "origin")?,
        game: column(&row, "game_id")?,
        format: column::<String>(&row, "format")?
            .parse()
            .map_err(unavailable)?,
        own: column(&row, "own")?,
        opponent: column(&row, "opponent")?,
    })
}

/// Keep a fault the account's model noticed, without either player's name.
///
/// # Errors
/// `Rejected` for a match that is not the account's or is over for days, and
/// for a report out of bounds; `Busy` past the match's, the day's and all AIs'
/// number; storage failure.
pub(super) async fn file(
    db: &DatabaseTransaction,
    me: Uuid,
    fault: &Fault,
) -> Result<Response, Error> {
    if !fault.valid() {
        return Err(Error::Rejected);
    }
    let id = Uuid::from_bytes(fault.match_id);
    let played = played(db, me, id).await?;
    let signature = fault.signature();
    let fault = &fault.nameless(&played.own, &played.opponent);
    // One at a time: the counts hold, and of two AIs that see one fault at once
    // the second finds the first one's report.
    db.execute_raw(statement(
        "SELECT pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtextextended('ai_fault', 0))",
        vec![],
    ))
    .await
    .map_err(unavailable)?;
    let counted = db
        .query_one_raw(statement(
            &format!(
                "SELECT count(*) FILTER (WHERE s.match_id = $2) AS here,
                   count(*) FILTER (WHERE s.seen_at >= {TODAY}) AS today,
                   (SELECT count(*) FROM central_identity.ai_fault_sightings a
                     WHERE a.seen_at >= {TODAY}) AS everyone
                 FROM central_identity.ai_fault_sightings s WHERE s.account_id = $1"
            ),
            vec![me.into(), id.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    if column::<i64>(&counted, "here")? >= i64::from(PER_MATCH)
        || column::<i64>(&counted, "today")? >= i64::from(PER_DAY)
        || column::<i64>(&counted, "everyone")? >= i64::from(PER_DAY_ALL)
    {
        return Err(Error::Busy);
    }
    let text = fault.text(played.format);
    let report = match known(db, &signature).await? {
        Some(report) => {
            again(db, report, fault).await?;
            report
        }
        None => first(db, me, fault, &played, &signature, &text).await?,
    };
    db.execute_raw(statement(
        "INSERT INTO central_identity.ai_fault_sightings
           (report_id, match_id, account_id, turn, model, version, text)
         SELECT $1, $2, $3, $4, $5, $6, CASE WHEN (SELECT count(*)
             FROM central_identity.ai_fault_sightings s WHERE s.report_id = $1) < $8 THEN $7 END",
        vec![
            report.into(),
            id.into(),
            me.into(),
            i32::try_from(fault.turn)
                .map_err(|_| Error::Rejected)?
                .into(),
            fault.model.clone().into(),
            fault.version.clone().into(),
            text.into(),
            i64::from(KEPT_WHOLE).into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(Response::Noted)
}

/// The report that stands for this fault: where an administrator joined it
/// to another, that one.
async fn known(db: &DatabaseTransaction, signature: &str) -> Result<Option<Uuid>, Error> {
    db.query_one_raw(statement(
        "SELECT COALESCE(r.duplicate_of, r.id) AS id FROM central_identity.ai_faults f
         JOIN central_identity.reports r ON r.id = f.report_id
         WHERE f.signature = $1 AND r.deleted_at IS NULL",
        vec![signature.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|row| column(&row, "id"))
    .transpose()
}

/// A version as numbers; what is none counts as the oldest.
fn numbers(version: &str) -> Vec<u32> {
    version
        .split(['.', '-', '+'])
        .map_while(|part| part.parse().ok())
        .collect()
}

/// A fault seen again. One that was called done and shows in a newer version
/// than any before is open again; a misread rule never is, nor a person's
/// report that an administrator joined it to.
async fn again(db: &DatabaseTransaction, report: Uuid, fault: &Fault) -> Result<(), Error> {
    let done = db
        .query_one_raw(statement(
            "SELECT 1 AS one FROM central_identity.reports r
             WHERE r.id = $1 AND r.status = 'resolved' AND $2 = ANY(r.labels)
               AND NOT $3 = ANY(r.labels) FOR UPDATE",
            vec![report.into(), LABEL.into(), MISREAD.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some();
    if !done {
        return Ok(());
    }
    let seen = db
        .query_all_raw(statement(
            "SELECT DISTINCT version FROM central_identity.ai_fault_sightings WHERE report_id = $1",
            vec![report.into()],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| Ok(numbers(&column::<String>(row, "version")?)))
        .collect::<Result<Vec<_>, Error>>()?;
    if seen.iter().max() >= Some(&numbers(&fault.version)) {
        return Ok(());
    }
    db.execute_raw(statement(
        "UPDATE central_identity.reports SET status = 'new', done_at = NULL,
           revision = revision + 1, updated_at = pg_catalog.clock_timestamp() WHERE id = $1",
        vec![report.into()],
    ))
    .await
    .map_err(unavailable)?;
    note_fault(
        db,
        report,
        "reopened",
        &format!("seen in {}", fault.version),
    )
    .await
}

/// The first time a fault is seen: a report as any other, labelled.
async fn first(
    db: &DatabaseTransaction,
    me: Uuid,
    fault: &Fault,
    played: &Played,
    signature: &str,
    text: &str,
) -> Result<Uuid, Error> {
    let labels = if fault.untested {
        format!("{LABEL},untested")
    } else {
        LABEL.to_owned()
    };
    let row = db
        .query_one_raw(statement(
            "INSERT INTO central_identity.reports (gateway_id, gateway_label, channel, reporter,
               kind, text, game_id, build_version, filed_by, labels)
             VALUES ($1, pg_catalog.left($2, 256), 'gateway', $3, 'bug', $4, $5, $6, 'gateway',
               pg_catalog.string_to_array($7, ',')) RETURNING id",
            vec![
                played.host.into(),
                played.gateway.clone().into(),
                hex(me.as_bytes()).into(),
                text.into(),
                played.game.map(|game| game.to_string()).into(),
                fault.version.clone().into(),
                labels.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let report: Uuid = column(&row, "id")?;
    db.execute_raw(statement(
        "INSERT INTO central_identity.ai_faults (signature, report_id) VALUES ($1, $2)
         ON CONFLICT (signature) DO UPDATE SET report_id = EXCLUDED.report_id",
        vec![signature.into(), report.into()],
    ))
    .await
    .map_err(unavailable)?;
    note_fault(db, report, "filed", "by an AI player").await?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(numbers("0.5.10") > numbers("0.5.9"));
        assert!(numbers("0.5.0") < numbers("0.5.1"));
        assert_eq!(numbers("0.5.0-beta.1"), [0, 5, 0]);
        assert_eq!(numbers("dev"), Vec::<u32>::new());
    }
}
