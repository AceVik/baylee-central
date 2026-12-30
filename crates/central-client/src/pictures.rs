//! Profile pictures (`docs/accounts/profile-pictures.md`) for a client: its own
//! picture, which it reads, sets and removes, the keys of the pictures of
//! public tags, a report of one, and the path a picture is read at. Both
//! listeners answer [`Session::picture_keys`] by the same rules (on the
//! native one since M6, 19.11.2026); a report is the website's, and the
//! native listener answers it `Rejected`. The bytes of a stored picture are
//! never on this wire: a client reads one at its path on Central's
//! website, by its random key, with a plain `GET` that carries no bearer.
use super::{Error, Session, Transport};
use central_api::picture::{
    MAX_UPLOAD_BYTES, Picture, PictureKey, PictureNotice, PictureReason, PictureRefusal,
    PictureRequest, PictureUpload, TaggedPicture, UPLOAD_PATH, UploadBlock, key_hex, media_type,
};
use central_api::social::{SocialRequest, SocialResponse};
use central_api::wire::{Request, Response};

/// An account's own picture, and what an administrator said of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnPicture {
    /// The current picture, if any.
    pub picture: Option<Picture>,
    /// An administrator's last removal, if any: when and why.
    pub notice: Option<PictureNotice>,
    /// An upload block in force, if any.
    pub block: Option<UploadBlock>,
}

/// One of a picture's files, which share its key. Every picture has the
/// still's two; one that moves ([`TaggedPicture::moving`]) also has its
/// sequence. All are 256 px, 8 bits, BT.601 coefficients at full range with
/// BT.709 primaries and the sRGB curve (`docs/accounts/profile-pictures.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFile {
    /// The still as AVIF, 4:4:4; for a picture that moves, its first frame.
    Avif,
    /// The still as PNG: the fallback for clients without AVIF.
    Png,
    /// The AVIF image sequence (`avis`, 4:2:0, an alpha track when it has
    /// transparency), only when the picture moves.
    Sequence,
}

/// The path a picture is read at, relative to Central's website (its
/// origin, as `https://baylee.app`; not the native listener's): anyone may
/// read it, signed in or not, until it is replaced or removed. Send no
/// `Authorization` and no cookie: a read with either is the same `404` as
/// an unknown key. Answers carry `Cache-Control: private, max-age=3600`
/// and the digest as `ETag` (`If-None-Match` gives `304`); every refused or
/// unknown read is `404` with `no-store`. Each address may read 600 a
/// minute and 16 at once (`429` beyond).
#[must_use]
pub fn picture_path(key: &PictureKey, file: PictureFile) -> String {
    let extension = match file {
        PictureFile::Avif => "avif",
        PictureFile::Png => "png",
        PictureFile::Sequence => "sequence.avif",
    };
    format!("/api/v1/pictures/{}.{extension}", key_hex(key))
}

impl Session {
    /// This account's own picture. A Central from before 22.12.2026 answers
    /// it on the website alone, and this `Rejected`.
    ///
    /// # Errors
    /// `Rejected` without a session and for an unexpected answer.
    pub fn own_picture(&self, transport: &impl Transport) -> Result<OwnPicture, Error> {
        match self.picture(transport, PictureRequest::Mine)? {
            Response::MyPicture {
                picture,
                notice,
                block,
            } => Ok(OwnPicture {
                picture,
                notice,
                block,
            }),
            _ => Err(Error::Rejected),
        }
    }

    /// Remove this account's picture: its files answer `404` at once. Also
    /// without one.
    ///
    /// # Errors
    /// As [`Self::own_picture`].
    pub fn remove_picture(&self, transport: &impl Transport) -> Result<(), Error> {
        match self.picture(transport, PictureRequest::Remove)? {
            Response::Done => Ok(()),
            _ => Err(Error::Rejected),
        }
    }

    /// Make `file` (a PNG, JPEG, GIF, WebP, AVIF or BMP as it is on disk) this
    /// account's picture. Central keeps its centred square, so send the square
    /// the person chose. It converts the file and answers what became of it;
    /// each upload counts against the account's budget, stored or not.
    /// Another kind of file and one over [`MAX_UPLOAD_BYTES`] are refused here
    /// and not sent.
    ///
    /// # Errors
    /// `TermsRequired` before Central's terms are accepted, `Busy` when the
    /// budget is spent or Central converts others' pictures, `Conflict` when a
    /// block began meanwhile, `Rejected` without a session.
    pub fn upload_picture(
        &self,
        transport: &impl Transport,
        file: &[u8],
    ) -> Result<PictureUpload, Error> {
        self.same_endpoint(transport)?;
        let Some(kind) = media_type(file) else {
            return Ok(PictureUpload::Refused {
                reason: PictureRefusal::Unsupported,
            });
        };
        if file.len() > MAX_UPLOAD_BYTES {
            return Ok(PictureUpload::Refused {
                reason: PictureRefusal::TooLarge,
            });
        }
        central_api::decode(&transport.upload(UPLOAD_PATH, kind, file, (&self.token).into())?)
    }

    fn picture(
        &self,
        transport: &impl Transport,
        request: PictureRequest,
    ) -> Result<Response, Error> {
        self.same_endpoint(transport)?;
        transport.exchange(&Request::Picture { request }, Some((&self.token).into()))
    }

    /// The current picture keys of `tags`, in their order; tags without a
    /// picture, unknown ones and accounts with a block between them and
    /// this one are absent. Its own tag, its contacts' and its groups'
    /// members' are free; every other tag spends a unit of its lookup
    /// budget (120 an hour), all of them or none.
    ///
    /// # Errors
    /// `Rejected` for more than [`central_api::picture::MAX_PICTURE_TAGS`]
    /// tags, without a session, and for an unexpected answer; `Busy` once
    /// the lookup budget is spent.
    pub fn picture_keys(
        &self,
        transport: &impl Transport,
        tags: Vec<u32>,
    ) -> Result<Vec<TaggedPicture>, Error> {
        if tags.len() > central_api::picture::MAX_PICTURE_TAGS {
            return Err(Error::Rejected);
        }
        match self.social(transport, SocialRequest::Pictures { tags })? {
            SocialResponse::Pictures { pictures } => Ok(pictures),
            _ => Err(Error::Rejected),
        }
    }

    /// Report the picture `key` of the account `tag` to Central's
    /// administrators, with a reason and an optional note. The reported
    /// person is never told who reported it.
    ///
    /// # Errors
    /// `Rejected` on the native listener, which takes no reports, for one's
    /// own picture, one that is not the account's current one or not
    /// visible, and a note out of bounds; `Conflict` for
    /// a second open report of the same picture; `Busy` past the reporting
    /// rate.
    pub fn report_picture(
        &self,
        transport: &impl Transport,
        tag: u32,
        key: PictureKey,
        reason: PictureReason,
        note: Option<String>,
    ) -> Result<(), Error> {
        if note.as_deref().is_some_and(|note| {
            !central_api::picture::valid_note(note, central_api::picture::MAX_REPORT_NOTE)
        }) {
            return Err(Error::Rejected);
        }
        let request = SocialRequest::ReportPicture {
            tag,
            key,
            reason,
            note,
        };
        match self.social(transport, request)? {
            SocialResponse::Done => Ok(()),
            _ => Err(Error::Rejected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::wire::Identity;
    use central_api::{Bearer, Endpoint, SignedToken};
    use central_crypto::vault::MasterKey;
    use std::cell::RefCell;

    struct Answering {
        endpoint: Endpoint,
        answer: Vec<u8>,
        asked: RefCell<Vec<String>>,
    }

    impl Transport for Answering {
        fn endpoint(&self) -> &Endpoint {
            &self.endpoint
        }
        fn exchange(
            &self,
            request: &Request,
            bearer: Option<Bearer<'_>>,
        ) -> Result<Response, Error> {
            assert!(bearer.is_some());
            self.asked
                .borrow_mut()
                .push(String::from_utf8(central_api::encode(request)?).unwrap());
            central_api::decode(&self.answer)
        }
    }

    fn central(answer: &Response) -> Answering {
        Answering {
            endpoint: Endpoint::live(),
            answer: central_api::encode(answer).unwrap(),
            asked: RefCell::default(),
        }
    }

    fn session() -> Session {
        Session::new(
            Endpoint::live(),
            Identity {
                account: [7; 16],
                epoch: 1,
            },
            SignedToken::new(zeroize::Zeroizing::new("synthetic.signed.token".into())).unwrap(),
            MasterKey::generate().unwrap(),
        )
    }

    #[test]
    fn keys_and_reports_are_asked_as_designed() {
        let found = TaggedPicture {
            tag: 0x1234,
            key: [0xab; 16],
            moving: true,
        };
        let keys = central(&Response::Social {
            response: SocialResponse::Pictures {
                pictures: vec![found.clone()],
            },
        });
        assert_eq!(
            session().picture_keys(&keys, vec![0x1234, 0x9999]).unwrap(),
            vec![found]
        );
        assert_eq!(
            keys.asked.borrow()[0],
            r#"{"operation":"social","request":{"action":"pictures","tags":[4660,39321]}}"#
        );
        assert_eq!(
            session().picture_keys(&keys, vec![1; 301]),
            Err(Error::Rejected)
        );
        let done = central(&Response::Social {
            response: SocialResponse::Done,
        });
        session()
            .report_picture(
                &done,
                7,
                [1; 16],
                PictureReason::Private,
                Some("my address".into()),
            )
            .unwrap();
        assert!(done.asked.borrow()[0].contains(r#""action":"report_picture","tag":7"#));
        assert!(done.asked.borrow()[0].contains(r#""reason":"private","note":"my address""#));
        assert_eq!(
            session().report_picture(&done, 7, [1; 16], PictureReason::Other, Some(" ".into())),
            Err(Error::Rejected)
        );
        // a picture's answer where a report's is due is refused
        assert_eq!(
            session().report_picture(&keys, 7, [1; 16], PictureReason::Other, None),
            Err(Error::Rejected)
        );
    }

    /// A transport that keeps what is uploaded.
    struct Taking {
        endpoint: Endpoint,
        sent: RefCell<Vec<(&'static str, &'static str, usize)>>,
    }

    impl Transport for Taking {
        fn endpoint(&self) -> &Endpoint {
            &self.endpoint
        }
        fn exchange(&self, _: &Request, _: Option<Bearer<'_>>) -> Result<Response, Error> {
            panic!("an upload is no exchange")
        }
        fn upload(
            &self,
            path: &'static str,
            kind: &'static str,
            file: &[u8],
            _: Bearer<'_>,
        ) -> Result<Vec<u8>, Error> {
            self.sent.borrow_mut().push((path, kind, file.len()));
            Ok(br#"{"upload":"refused","reason":"too_small"}"#.to_vec())
        }
    }

    /// One's own picture is asked for, removed and sent as a file of its own
    /// kind; what no Central takes stays here.
    #[test]
    fn one_s_own_picture_is_read_removed_and_sent() {
        let mine = central(&Response::MyPicture {
            picture: None,
            notice: None,
            block: Some(UploadBlock::UntilLifted),
        });
        let own = session().own_picture(&mine).unwrap();
        assert_eq!(own.block, Some(UploadBlock::UntilLifted));
        assert_eq!(
            mine.asked.borrow()[0],
            r#"{"operation":"picture","request":{"action":"mine"}}"#
        );
        assert_eq!(session().remove_picture(&mine), Err(Error::Rejected));
        session().remove_picture(&central(&Response::Done)).unwrap();

        let taking = Taking {
            endpoint: Endpoint::live(),
            sent: RefCell::default(),
        };
        let refused = |reason| Ok(PictureUpload::Refused { reason });
        let send = |file: &[u8]| session().upload_picture(&taking, file);
        assert_eq!(send(b"%PDF-1.7"), refused(PictureRefusal::Unsupported));
        let mut large = b"GIF89a".to_vec();
        large.resize(MAX_UPLOAD_BYTES + 1, 0);
        assert_eq!(send(&large), refused(PictureRefusal::TooLarge));
        assert!(taking.sent.borrow().is_empty());
        assert_eq!(send(b"GIF89a...."), refused(PictureRefusal::TooSmall));
        assert_eq!(
            *taking.sent.borrow(),
            [("/v1/picture", "image/gif", 10_usize)]
        );
        // A transport from before sends no files and says so.
        assert_eq!(
            session().upload_picture(&mine, b"GIF89a...."),
            Err(Error::Unavailable)
        );
    }

    #[test]
    fn a_picture_s_path_names_its_key_and_encoding_only() {
        let key = [0x0f; 16];
        assert_eq!(
            picture_path(&key, PictureFile::Avif),
            format!("/api/v1/pictures/{}.avif", "0f".repeat(16))
        );
        assert_eq!(
            picture_path(&key, PictureFile::Png),
            format!("/api/v1/pictures/{}.png", "0f".repeat(16))
        );
        assert_eq!(
            picture_path(&key, PictureFile::Sequence),
            format!("/api/v1/pictures/{}.sequence.avif", "0f".repeat(16))
        );
    }
}
