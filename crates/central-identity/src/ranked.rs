//! Public ladders, session-owned matchmaking and verified host operations.
use super::{Client, Error, IdentityService, Response, Surface, Token};
use central_api::{
    ranked::{HostRequest, Id, Request, WatchRequest, replica::SeatRequest},
    wire,
};
use central_postgres::RankedHostCredential;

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

    fn ranked_credential<'a>(
        &'a self,
        bearer: Option<&'a Token>,
    ) -> Result<RankedHostCredential<'a>, Error> {
        if self.bridge(bearer).is_ok() {
            Ok(RankedHostCredential::Official(
                self.official.first().ok_or(Error::Rejected)?,
            ))
        } else {
            Ok(RankedHostCredential::Registered(
                bearer.ok_or(Error::Rejected)?,
            ))
        }
    }

    pub(super) async fn ranked_watch(
        &self,
        request: &WatchRequest,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let credential = self.ranked_credential(bearer)?;
        let _visit = self.ranked_visits.try_acquire().map_err(|_| Error::Busy)?;
        self.store
            .ranked_watch(credential, request)
            .await
            .map(Response::RankedWatch)
    }

    pub(super) async fn ranked_host(
        &self,
        request: HostRequest,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let credential = self.ranked_credential(bearer)?;
        if let HostRequest::Replicate { request } = &request {
            request.validate()?;
        }
        Ok(Response::RankedHost {
            response: self.store.ranked_host(credential, request).await?,
        })
    }
}
