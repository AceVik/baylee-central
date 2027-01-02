//! Only a separately announced report part can reach the picture worker.
use super::{Error, IdentityService, Presented, Token};
use central_api::chat_media::Kind;
use central_picture::{Format, MAX_WHOLE, WHOLE_SIDE};
use sha2::{Digest, Sha256};

const _: () = assert!(
    MAX_WHOLE == central_api::chat_media::MAX_SHOWN as usize
        && WHOLE_SIDE == central_api::chat_media::SHOWN_SIDE
);

/// One announced, session-bound part. The listener holds the upload slot.
pub struct Evidence {
    report: [u8; 16],
    kind: Kind,
    digest: [u8; 32],
    account: [u8; 16],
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
        self.media()?;
        let (kind, digest, account) = self
            .store
            .media_expected(presented.token(), report, bytes)
            .await?;
        Ok(Evidence {
            report,
            kind,
            digest,
            account,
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
        // A video is announced with a sheet of its pictures.
        let data = if matches!(part.kind, Kind::Picture | Kind::Video) {
            let Some(format @ (Format::Png | Format::Jpeg | Format::Webp)) = Format::sniff(&bytes)
            else {
                return Err(Error::Rejected);
            };
            self.whole_picture(part.account, format, bytes)
                .await
                .map_err(|_| Error::Rejected)?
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
