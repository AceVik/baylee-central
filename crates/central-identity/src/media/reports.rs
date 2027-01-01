//! Only a separately announced report part can reach the picture worker.
use super::{Error, IdentityService, Presented, Token};
use central_api::chat_media::Kind;
use central_picture::Format;
use sha2::{Digest, Sha256};
use tokio::sync::OwnedSemaphorePermit;

/// One announced, session-bound part and its memory slot.
pub struct Evidence {
    report: [u8; 16],
    kind: Kind,
    digest: [u8; 32],
    account: [u8; 16],
    _slot: OwnedSemaphorePermit,
}

impl IdentityService {
    /// Admit a report part before reading the opened copy.
    ///
    /// # Errors
    /// Missing consent, wrong session, time, size or budget.
    pub async fn admit_evidence(
        &self,
        presented: &Presented,
        report: [u8; 16],
        bytes: u32,
    ) -> Result<Evidence, Error> {
        let slot = self
            .media()?
            .evidence
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Busy)?;
        let (kind, digest, account) = self
            .store
            .media_expected(presented.token(), report, bytes)
            .await?;
        Ok(Evidence {
            report,
            kind,
            digest,
            account,
            _slot: slot,
        })
    }

    /// Validate the part and save it once under the report's retention.
    ///
    /// # Errors
    /// Digest, conversion, session or storage failure.
    pub async fn attach_evidence(
        &self,
        presented: &Presented,
        part: Evidence,
        bytes: Vec<u8>,
    ) -> Result<(), Error> {
        self.media()?;
        if <[u8; 32]>::from(Sha256::digest(&bytes)) != part.digest {
            return Err(Error::Rejected);
        }
        let data = if part.kind == Kind::Picture {
            let Some(format @ (Format::Png | Format::Jpeg | Format::Webp)) = Format::sniff(&bytes)
            else {
                return Err(Error::Rejected);
            };
            self.convert_admitted(part.account, format, bytes)
                .await
                .map_err(|_| Error::Rejected)?
                .1
                .png
        } else {
            bytes
        };
        self.store
            .media_attach(presented.token(), part.report, data)
            .await
    }

    /// A deliberate website read of a report's opened copy.
    ///
    /// # Errors
    /// No current administrator session, missing part or storage failure.
    pub async fn report_evidence(
        &self,
        cookie: Option<&Token>,
        report: [u8; 16],
    ) -> Result<(Kind, Vec<u8>), Error> {
        self.media()?;
        self.require_terms(cookie, super::Surface::Browser, true)
            .await?;
        self.store
            .media_evidence(cookie.ok_or(Error::Rejected)?, report)
            .await
    }
}
