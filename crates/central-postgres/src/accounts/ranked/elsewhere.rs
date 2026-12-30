//! One place, two clients. An account has one place in the ranked queue and one
//! match, and since Baylee's own page it may be signed in twice: in the
//! installed client and in the page. Whoever queues first has the place until
//! the ticket or the match ends; the other is told so and can neither cancel,
//! claim nor play it (`docs/gateways/ranked.md` §"One place, two clients").
//!
//! The place belongs to the kind of client, never to a session's digest: a
//! person who signs in again on the same kind goes on with their match. When
//! the client that has it is signed in no more, the other takes it over, so a
//! lost browser or computer costs no match.
use super::{Error, Session, api, column, statement, unavailable};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// The account's open ticket: waiting in the queue, or assigned to a match that
/// goes on. `page` says whether the page has it.
const OPEN: &str = "SELECT t.request_id, t.format, t.match_id, t.state = 'assigned' AS assigned,
       p.request_id IS NOT NULL AS page,
       EXISTS (SELECT 1 FROM central_identity.sessions s
           JOIN central_identity.accounts a ON a.id = s.account_id
               AND a.credential_revision = s.credential_revision
           WHERE s.account_id = t.account_id
           AND s.kind = CASE WHEN p.request_id IS NULL THEN 'native' ELSE 'page' END
           AND s.expires_at > pg_catalog.clock_timestamp()) AS there
     FROM central_identity.ranked_tickets t
     LEFT JOIN central_identity.ranked_page_tickets p
         ON p.account_id = t.account_id AND p.request_id = t.request_id
     WHERE t.account_id = $1 AND (
         (t.state = 'waiting' AND t.expires_at > pg_catalog.clock_timestamp())
         OR (t.state = 'assigned' AND EXISTS (SELECT 1 FROM central_identity.ranked_matches m
             WHERE m.id = t.match_id AND m.state IN ('reserved', 'playing'))))";

/// The open ticket when it is not `session`'s kind of client that has it. The
/// website plays nothing and is never in anybody's way.
async fn other(
    db: &DatabaseTransaction,
    me: Uuid,
    session: Session<'_>,
) -> Result<Option<QueryResult>, Error> {
    let page = match session {
        Session::Page(_) => true,
        Session::Native(_) => false,
        Session::Browser(_) | Session::PageOf(_) => return Ok(None),
    };
    let row = db
        .query_one_raw(statement(OPEN, vec![me.into()]))
        .await
        .map_err(unavailable)?;
    match row {
        Some(row) if column::<bool>(&row, "page")? != page => Ok(Some(row)),
        _ => Ok(None),
    }
}

/// Whether the account's other client has its place and is still signed in.
pub(in crate::accounts) async fn held(
    db: &DatabaseTransaction,
    me: Uuid,
    session: Session<'_>,
) -> Result<bool, Error> {
    Ok(told(db, me, session).await?.is_some())
}

/// What the other client has, for the answer to the person's question.
pub(super) async fn told(
    db: &DatabaseTransaction,
    me: Uuid,
    session: Session<'_>,
) -> Result<Option<api::Elsewhere>, Error> {
    let Some(row) = other(db, me, session).await? else {
        return Ok(None);
    };
    if !column::<bool>(&row, "there")? {
        return Ok(None);
    }
    Ok(Some(api::Elsewhere {
        client: if column(&row, "page")? {
            api::Client::Page
        } else {
            api::Client::Installed
        },
        format: column::<String>(&row, "format")?
            .parse()
            .map_err(unavailable)?,
        assigned: column(&row, "assigned")?,
    }))
}

/// Refuse a request about the ranked match `about` while the other client has
/// it, and take the place over when that client is signed in no more. A match
/// that is over is anybody's to read.
pub(super) async fn admit(
    db: &DatabaseTransaction,
    me: Uuid,
    session: Session<'_>,
    about: Option<Uuid>,
) -> Result<(), Error> {
    let Some(row) = other(db, me, session).await? else {
        return Ok(());
    };
    if about.is_some_and(|about| column::<Option<Uuid>>(&row, "match_id") != Ok(Some(about))) {
        return Ok(());
    }
    if column(&row, "there")? {
        return Err(Error::Conflict);
    }
    take(db, me, column(&row, "request_id")?, session).await
}

/// `session`'s kind of client has the ticket `key` from now on. No row is the
/// installed client's.
pub(super) async fn take(
    db: &DatabaseTransaction,
    me: Uuid,
    key: Uuid,
    session: Session<'_>,
) -> Result<(), Error> {
    let sql = match session {
        Session::Page(_) => {
            "INSERT INTO central_identity.ranked_page_tickets(account_id, request_id)
             VALUES ($1, $2) ON CONFLICT DO NOTHING"
        }
        Session::Native(_) => {
            "DELETE FROM central_identity.ranked_page_tickets
             WHERE account_id = $1 AND request_id = $2"
        }
        Session::Browser(_) | Session::PageOf(_) => return Ok(()),
    };
    db.execute_raw(statement(sql, vec![me.into(), key.into()]))
        .await
        .map_err(unavailable)?;
    Ok(())
}
