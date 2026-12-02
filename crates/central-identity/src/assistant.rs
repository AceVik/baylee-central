//! The assistant (`docs/assistant.md`): who may ask, and the desk that
//! answers. The desk itself (its jobs, budgets, model and fetches) lives
//! outside this crate, which holds no transport; without one nothing is
//! offered and no job starts.
use super::{Error, IdentityService, Response, Surface, Token};
use central_api::assistant::{self as api, Ask, Declined, Language, Offer, Tier};

/// What answers the assistant's operations for one account. The service
/// has already resolved `account` from a live native session of an
/// enrolled person's account that accepted the terms, and held every ask
/// to its bounds ([`Ask::check`]); the desk holds its answers to theirs
/// ([`api::Answer::check`]) and keeps one account's jobs from another's.
pub trait Desk: Send + Sync {
    /// What is offered to `account` now.
    fn offer(&self, account: [u8; 16]) -> Offer;
    /// Start a job for `account`, its notes in `language`:
    /// [`api::Response::Asked`] or [`api::Response::Declined`].
    fn ask(&self, account: [u8; 16], tier: Tier, language: Language, ask: Ask) -> api::Response;
    /// How `account`'s `job` stands: pending, done, failed or gone.
    fn poll(&self, account: [u8; 16], job: [u8; 16]) -> api::Response;
    /// Drop `account`'s `job`: [`api::Response::Cancelled`] or
    /// [`api::Response::Gone`].
    fn cancel(&self, account: [u8; 16], job: [u8; 16]) -> api::Response;
}

/// No desk: nothing is offered, no job starts, every job is gone.
pub struct Absent;

impl Desk for Absent {
    fn offer(&self, _: [u8; 16]) -> Offer {
        Offer::none()
    }

    fn ask(&self, _: [u8; 16], _: Tier, _: Language, _: Ask) -> api::Response {
        api::Response::Declined {
            reason: Declined::NotOffered,
        }
    }

    fn poll(&self, _: [u8; 16], _: [u8; 16]) -> api::Response {
        api::Response::Gone
    }

    fn cancel(&self, _: [u8; 16], _: [u8; 16]) -> api::Response {
        api::Response::Gone
    }
}

impl IdentityService {
    /// The assistant's operations: on the native listener only, for the
    /// account of a live enrolled session; the dispatch has already
    /// refused an AI account and one that has not accepted the terms.
    pub(super) async fn assistant(
        &self,
        request: api::Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        if surface != Surface::Native {
            return Err(Error::Rejected);
        }
        let account = self
            .store
            .session_account(surface.session(bearer)?)
            .await?
            .ok_or(Error::Rejected)?;
        let desk = &self.assistant;
        let response = match request {
            api::Request::Offer {} => api::Response::Offer {
                offer: desk.offer(account),
            },
            api::Request::Ask {
                tier,
                language,
                ask,
            } => {
                // The client holds an ask to the same bounds before it
                // sends one, so only a broken or hostile one is refused.
                ask.check().map_err(|_| Error::Rejected)?;
                desk.ask(account, tier, language, ask)
            }
            api::Request::Poll { job } => desk.poll(account, job),
            api::Request::Cancel { job } => desk.cancel(account, job),
        };
        Ok(Response::Assistant { response })
    }
}
