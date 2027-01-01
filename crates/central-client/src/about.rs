//! Optional account questions. A refusal from an older service leaves the session alone.
use super::{Error, Session, Transport, book::known};
use central_api::{
    about::{Age, Answers, ClientInfo, Details},
    wire::{Request, Response},
};

impl Session {
    /// Read voluntary answers. None means unavailable, including on an older service.
    /// # Errors
    /// Endpoint mismatch, invalid response or transport failure.
    pub fn about_you(&self, transport: &impl Transport) -> Result<Option<Answers>, Error> {
        self.same_endpoint(transport)?;
        known(
            transport.exchange(&Request::AboutYou {}, Some((&self.token).into())),
            |r| match r {
                Response::AboutYou { answers } => Some(answers),
                _ => None,
            },
        )
    }

    /// Replace all answers, or clear them with empty answers. Only Valid means saved.
    /// # Errors
    /// Endpoint mismatch, invalid response or transport failure.
    pub fn save_about(
        &self,
        transport: &impl Transport,
        answers: Answers,
    ) -> Result<Option<Age>, Error> {
        self.same_endpoint(transport)?;
        known(
            transport.exchange(&Request::SaveAbout { answers }, Some((&self.token).into())),
            |r| match r {
                Response::Done => Some(Age::Valid),
                Response::TooYoung {} => Some(Age::TooYoung),
                Response::InvalidAnswer {} => Some(Age::Invalid),
                _ => None,
            },
        )
    }

    /// Submit a bounded report only after the service opts in.
    /// # Errors
    /// Endpoint mismatch, invalid report or response, transport failure.
    pub fn report_client(
        &self,
        transport: &impl Transport,
        client: ClientInfo,
    ) -> Result<Option<()>, Error> {
        self.same_endpoint(transport)?;
        if !client.valid() {
            return Err(Error::Rejected);
        }
        let enabled = known(
            transport.exchange(&Request::AboutOffered {}, None),
            |r| match r {
                Response::AboutOffered { enabled } => Some(enabled),
                _ => None,
            },
        )?;
        if enabled != Some(true) {
            return Ok(None);
        }
        known(
            transport.exchange(&Request::ClientInfo { client }, Some((&self.token).into())),
            |r| matches!(r, Response::Done).then_some(()),
        )
    }

    /// Supplement the account download after a fresh password proof.
    /// # Errors
    /// Endpoint mismatch, invalid response or transport failure.
    pub fn download_about(&self, transport: &impl Transport) -> Result<Option<Details>, Error> {
        self.same_endpoint(transport)?;
        known(
            transport.exchange(&Request::DownloadAbout {}, Some((&self.token).into())),
            |r| match r {
                Response::DownloadAbout { details } if details.days.len() <= 400 => Some(*details),
                _ => None,
            },
        )
    }
}
