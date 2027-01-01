//! Central's 1v1 reservation ledger. Queue admission and routing never accept a player identity
//! or a host location from a player. The verified host alone freezes the engine game and result.

use super::{AccountStore, Error, Session, statement, uuid};
use central_api::ranked as api;
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

mod ai;
pub(super) mod boards;
pub(super) mod by_hand;
mod carousel;
mod credentials;
pub(super) mod elsewhere;
mod export;
mod fill_in;
pub(super) mod history;
mod host;
pub(super) mod league;
mod matchmaking;
mod placement;
mod played;
pub(super) mod privacy;
mod queue;
pub use queue::CLOSED_TICKET_HOURS;
pub(super) use queue::sweep as sweep_tickets;
mod lift;
pub(super) mod replication;
mod rerank;
pub use lift::{DeckLift, DeckLifts, lift_decks, unlift_decks};
pub use rerank::{Rerank, rerank};
mod rules;
mod scoring;
mod seated;
mod watch;

/// Host identity evidence supplied by the authenticated service.
#[derive(Clone, Copy)]
pub enum RankedHostCredential<'a> {
    /// Configured official origin after verification of the service's bridge secret.
    Official(&'a str),
    /// Registered full gateway credential or explicitly ranked-scoped token.
    Registered(&'a central_api::Token),
}

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn column<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

async fn actor(db: &DatabaseTransaction, session: Session<'_>, write: bool) -> Result<Uuid, Error> {
    // Share both rows through commit, permitting concurrent FK checks for the other seat.
    // The session kind, credential revision and expiry all have to agree on this connection.
    let row = db
        .query_one_raw(statement(
            &format!(
                "SELECT a.id FROM central_identity.accounts a JOIN central_identity.sessions s
         ON s.account_id=a.id AND s.credential_revision=a.credential_revision
         WHERE s.digest=$1 AND s.kind=$2 AND s.expires_at>pg_catalog.clock_timestamp()
         AND a.credential IS NOT NULL AND a.restored AND (a.legacy_id IS NULL OR a.legacy_closed)
         {}",
                if write { "FOR SHARE OF a,s" } else { "" }
            ),
            vec![session.digest().to_vec().into(), session.kind().into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    column(&row, "id")
}

impl AccountStore {
    /// Read a public competition view or update the authenticated account's single queue ticket.
    ///
    /// # Errors
    /// Rejects invalid requests or sessions, concurrent incompatible tickets and storage failures.
    pub async fn ranked(
        &self,
        session: Option<Session<'_>>,
        request: api::Request,
    ) -> Result<api::Response, Error> {
        if let api::Request::PreviewDeck { format, pool } = &request {
            let db = self
                .db
                .begin_with_config(
                    Some(sea_orm::IsolationLevel::RepeatableRead),
                    Some(sea_orm::AccessMode::ReadOnly),
                )
                .await
                .map_err(unavailable)?;
            let me = actor(&db, session.ok_or(Error::Rejected)?, false).await?;
            let preview = scoring::preview(&db, me, *format, pool).await?;
            db.commit().await.map_err(unavailable)?;
            return Ok(api::Response::DeckPreview { preview });
        }
        if let api::Request::Export { table, after } = request {
            // One snapshot for the page and the rows its parents own.
            let db = self
                .db
                .begin_with_config(
                    Some(sea_orm::IsolationLevel::RepeatableRead),
                    Some(sea_orm::AccessMode::ReadOnly),
                )
                .await
                .map_err(unavailable)?;
            let me = export::owner(&db, session.ok_or(Error::Rejected)?).await?;
            let response = export::page(&db, me, table, after).await?;
            db.commit().await.map_err(unavailable)?;
            return Ok(response);
        }
        let db = self.db.begin().await.map_err(unavailable)?;
        let response = match request {
            api::Request::Join { .. } | api::Request::Status | api::Request::Cancel { .. } => {
                let session = session.ok_or(Error::Rejected)?;
                let me = actor(&db, session, true).await?;
                let caller = queue::Caller { me, session };
                api::Response::Queue {
                    state: queue::handle(&db, caller, &request, false, api::ai::AiOpponents::None)
                        .await?,
                }
            }
            api::Request::Barred => {
                let me = actor(&db, session.ok_or(Error::Rejected)?, false).await?;
                api::Response::Barred {
                    bar: super::bars::of(&db, me).await?,
                }
            }
            api::Request::Elsewhere => {
                let session = session.ok_or(Error::Rejected)?;
                let me = actor(&db, session, false).await?;
                api::Response::Elsewhere {
                    held: elsewhere::told(&db, me, session).await?,
                }
            }
            api::Request::Ai { request } => {
                let Some(session @ Session::Native(_)) = session else {
                    return Err(Error::Rejected);
                };
                // An offer writes under the session and the carousel writes a
                // match; the work only reads.
                let write = !matches!(request, api::ai::Request::Work);
                let me = actor(&db, session, write).await?;
                api::Response::Ai {
                    response: ai::handle(&db, me, session.digest(), &request).await?,
                }
            }
            api::Request::Replicate { request } => {
                let Some(session @ (Session::Native(_) | Session::Page(_))) = session else {
                    return Err(Error::Rejected);
                };
                let me = actor(&db, session, true).await?;
                api::Response::Replica {
                    response: replication::seat(&db, queue::Caller { me, session }, request)
                        .await?,
                }
            }
            api::Request::OwnProfile { .. } => {
                let me = actor(&db, session.ok_or(Error::Rejected)?, false).await?;
                boards::read(&db, &request, Some(me)).await?
            }
            _ => boards::read(&db, &request, None).await?,
        };
        db.commit().await.map_err(unavailable)?;
        Ok(response)
    }

    /// The host of a game without a second host told Central's relay whether it
    /// has this player's seat in the game Central holds for the match. A host
    /// that plays the game seats the player, and one that restarts answers only
    /// once it has its games back, so without a seat the game is gone or over.
    /// Its result has five minutes left to arrive; then the match ends unrated
    /// and both players are free (`docs/gateways/ranked.md`). A seat after all, for
    /// either player, takes that back.
    ///
    /// Only the host's own word counts: a seat whose proof had run out would
    /// have been refused for that. Nothing happens to it, or to a match with
    /// two hosts, whose leases decide.
    ///
    /// # Errors
    /// Database failures.
    pub async fn ranked_seat_answered(
        &self,
        session: Session<'_>,
        match_id: api::Id,
        seated: bool,
    ) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "UPDATE central_identity.ranked_matches m
                  SET lease_until=CASE WHEN $3 THEN m.created_at+interval '12 hours'
                   ELSE LEAST(m.lease_until,clock_timestamp()+interval '5 minutes') END
                  FROM central_identity.gateway_sids k
                  JOIN central_identity.sessions s ON s.digest=k.session_digest
                  JOIN central_identity.gateways g ON g.origin=k.stream
                  WHERE m.id=$1 AND m.state='playing' AND m.host_id=g.id
                   AND (NOT $3 OR m.lease_until<m.created_at+interval '12 hours')
                   AND k.session_digest=$2 AND k.purpose='ranked' AND k.ranked_match=m.id
                   AND k.ranked_proof_until>clock_timestamp() AND s.expires_at>clock_timestamp()
                   AND s.account_id IN (m.account_a,m.account_b) AND NOT EXISTS
                    (SELECT 1 FROM central_identity.ranked_replicas r WHERE r.match_id=m.id)",
                vec![
                    Uuid::from_bytes(match_id).into(),
                    session.digest().to_vec().into(),
                    seated.into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    /// Operate an assigned game as the configured official bridge or a registered host.
    /// The transaction resolves the registered credential to its gateway and locks the
    /// verification grant, scope and reservation before accepting the operation.
    ///
    /// # Errors
    /// Rejects unverified, stale or foreign hosts, conflicting retries and database failures.
    pub async fn ranked_host(
        &self,
        credential: RankedHostCredential<'_>,
        request: api::HostRequest,
    ) -> Result<api::HostResponse, Error> {
        let db = self.db.begin().await.map_err(unavailable)?;
        let authority = credentials::authorize(&db, credential).await?;
        let response = host::handle(&db, &authority.host, &request).await?;
        authority.check_expiry(&db).await?;
        db.commit().await.map_err(unavailable)?;
        Ok(response)
    }
}
