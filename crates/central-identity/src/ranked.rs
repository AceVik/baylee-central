//! Public ladders, session-owned matchmaking and verified host operations.
use super::{Client, Error, IdentityService, Response, Surface, Token};
use central_api::{
    ranked::{HostRequest, Id, Request, replica::SeatRequest},
    wire,
};

/// The one operation behind [`IdentityService::with_table_decks`]. The
/// browser listener serves no seat at all (`browser_operation`).
pub(super) const fn table_decks(request: &wire::Request) -> bool {
    matches!(
        request,
        wire::Request::Ranked {
            request: Request::Replicate {
                request: SeatRequest::TableDecks { .. }
            }
        }
    )
}

impl IdentityService {
    pub(super) async fn ranked(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        let session = if request.is_public() {
            None
        } else {
            Some(surface.session(bearer)?)
        };
        if let Request::Replicate { request } = &request {
            request.validate(self.development)?;
        }
        Ok(Response::Ranked {
            response: self.store.ranked(session, request).await?,
        })
    }

    /// The host answered Central's relay whether it has the seat of this
    /// session's player in the game of `match_id`
    /// (`AccountStore::ranked_seat_answered`).
    ///
    /// # Errors
    /// Storage failure.
    pub async fn ranked_seat_answered(
        &self,
        client: Client,
        session: &Token,
        match_id: Id,
        seated: bool,
    ) -> Result<(), Error> {
        self.store
            .ranked_seat_answered(client.session(session), match_id, seated)
            .await
    }

    pub(super) async fn ranked_host(
        &self,
        request: HostRequest,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let credential = if self.bridge(bearer).is_ok() {
            central_postgres::RankedHostCredential::Official(
                self.official.first().ok_or(Error::Rejected)?,
            )
        } else {
            central_postgres::RankedHostCredential::Registered(bearer.ok_or(Error::Rejected)?)
        };
        if let HostRequest::Replicate { request } = &request {
            request.validate()?;
        }
        Ok(Response::RankedHost {
            response: self.store.ranked_host(credential, request).await?,
        })
    }
}
