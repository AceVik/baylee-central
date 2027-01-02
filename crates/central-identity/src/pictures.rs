//! Profile pictures (`docs/accounts/profile-pictures.md`): an account's own picture
//! and reports, the upload's admission and conversion, and the public read.
//!
//! An upload is admitted on its headers' session alone, before its body is
//! read: Central's terms accepted, no block in force, room in the budget.
//! Only once its whole body has arrived does it take one of [`SLOTS`]
//! conversion slots (one per account), so bodies that stall or trickle hold
//! no slot (they are bounded by the listener's places per address); the
//! slot then lives as long as the conversion itself, on its blocking
//! thread, even past a request that was dropped. It spends a unit of the
//! budget, stored or not; the picture worker
//! converts it in a fresh process ([`central_picture::Worker`]), the
//! service checks the answer and computes the digest, and one transaction
//! stores it under a new random key.
use super::{Client, Error, IdentityService, Place, Presented, Request, Response, Surface, Token};
use central_api::admin::AdminAnswer;
use central_api::picture::{
    PictureAdmin, PictureDigest, PictureKey, PictureRefusal, PictureRequest, PictureUpload,
};
use central_picture::{Converted, Format, Motion, Refusal, Worker};
use central_postgres::Session;
use central_postgres::pictures::{Encoding, OwnPicture, PictureFiles};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Uploads converted at once in all; the production socket's
/// `MaxConnections` is the same.
pub const SLOTS: usize = 2;

/// Why an upload was not stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadRefusal {
    /// The account vocabulary: no session (`Rejected`), the terms
    /// (`TermsRequired`), the budget or every slot taken (`Busy`), the
    /// worker not configured or the store away (`Unavailable`), or a block
    /// that began meanwhile (`Conflict`).
    Account(Error),
    /// An administrator's block is in force.
    Blocked,
    /// The picture itself was refused.
    Picture(Refusal),
}

impl UploadRefusal {
    /// What the native listener makes of it: a refused picture and a block
    /// are answers a client has words for, the rest its account vocabulary.
    ///
    /// # Errors
    /// The account's refusal.
    pub fn native(self) -> Result<PictureUpload, Error> {
        match self {
            Self::Account(error) => Err(error),
            Self::Blocked => Ok(PictureUpload::Blocked),
            Self::Picture(refusal) => Ok(PictureUpload::Refused {
                reason: match refusal {
                    Refusal::Unsupported => PictureRefusal::Unsupported,
                    Refusal::WrongType => PictureRefusal::WrongType,
                    Refusal::TooLarge => PictureRefusal::TooLarge,
                    Refusal::TooManyPixels => PictureRefusal::TooManyPixels,
                    Refusal::TooSmall => PictureRefusal::TooSmall,
                    Refusal::Malformed => PictureRefusal::Malformed,
                    Refusal::Failed => PictureRefusal::Failed,
                },
            }),
        }
    }
}

impl From<Error> for UploadRefusal {
    fn from(error: Error) -> Self {
        Self::Account(error)
    }
}

/// The worker and the upload slots.
#[derive(Default)]
pub(super) struct Pictures {
    worker: Option<Worker>,
    slots: Arc<Mutex<BTreeSet<[u8; 16]>>>,
}

/// Animations kept as their stills since start, which the operator should
/// see: an ffmpeg that is missing or fails in the worker's sandbox turns
/// every animation into a still and nothing else would show it.
static KEPT_STILL: AtomicU64 = AtomicU64::new(0);

/// A fixed line for an animation kept as its still: why, and how many since
/// start; nothing of the picture or its account.
fn kept_still(motion: &Motion) {
    if matches!(motion, Motion::Still | Motion::Sequence(_)) {
        return;
    }
    let count = KEPT_STILL.fetch_add(1, Ordering::Relaxed).saturating_add(1);
    eprintln!(
        "central: an animation was kept as its still ({}); {count} since start \
         (docs/operations.md, \"Profile pictures\")",
        motion.as_str()
    );
}

/// An admitted upload: its account (and target group for a group picture).
/// It holds no conversion slot.
pub struct Admitted {
    account: [u8; 16],
    group: Option<[u8; 16]>,
}

/// A conversion slot: its account, given back when dropped.
struct Slot {
    account: [u8; 16],
    slots: Arc<Mutex<BTreeSet<[u8; 16]>>>,
}

impl Slot {
    /// One of [`SLOTS`] slots for `account`, which may hold one at a time.
    fn take(slots: &Arc<Mutex<BTreeSet<[u8; 16]>>>, account: [u8; 16]) -> Option<Self> {
        let mut held = slots.lock().unwrap_or_else(PoisonError::into_inner);
        (held.len() < SLOTS && held.insert(account)).then(|| Self {
            account,
            slots: Arc::clone(slots),
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        // The set is whole at every step, so a poisoned lock's is too.
        self.slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.account);
    }
}

fn answer(own: OwnPicture) -> Response {
    Response::MyPicture {
        picture: own.picture,
        notice: own.notice,
        block: own.block,
    }
}

impl IdentityService {
    /// Convert pictures with `worker` (`docs/accounts/profile-pictures.md`). Without
    /// one every upload is `Unavailable`; reading, removing and serving
    /// pictures work without it.
    #[must_use]
    pub fn with_pictures(mut self, worker: Worker) -> Self {
        self.pictures.worker = Some(worker);
        self
    }

    /// The account's own picture requests, on either listener; the reports it
    /// filed belong to the website's download alone.
    pub(super) async fn picture_request(
        &self,
        request: PictureRequest,
        session: Session<'_>,
    ) -> Result<Response, Error> {
        match (request, session) {
            (PictureRequest::Mine, _) => Ok(answer(self.store.my_picture(session).await?)),
            (PictureRequest::Remove, _) => {
                self.store.remove_picture(session).await?;
                Ok(Response::Done)
            }
            (PictureRequest::Reports, Session::Browser(cookie)) => Ok(Response::MyPictureReports {
                reports: self.store.my_picture_reports(cookie).await?,
            }),
            (
                PictureRequest::Reports,
                Session::Native(_) | Session::Page(_) | Session::PageOf(_),
            ) => Err(Error::Rejected),
        }
    }

    /// The administrators' picture requests: the store checks the
    /// administrator, a decision's fresh sign-in, and writes the audit.
    pub(super) async fn picture_admin(
        &self,
        request: PictureAdmin,
        cookie: &Token,
    ) -> Result<Response, Error> {
        let answer = match request {
            PictureAdmin::Reports { state, before } => {
                let (reports, more) = self
                    .store
                    .admin_picture_reports(cookie, state, before)
                    .await?;
                AdminAnswer::PictureReports { reports, more }
            }
            PictureAdmin::Case { account } => {
                let case = self.store.admin_picture_case(cookie, account).await?;
                AdminAnswer::PictureCase {
                    account: case.account,
                    picture: case.own.picture,
                    reports: case.reports,
                    notice: case.own.notice,
                    block: case.own.block,
                }
            }
            PictureAdmin::Decide {
                account,
                sha256,
                decision,
            } => {
                self.store
                    .decide_picture(cookie, account, sha256, &decision)
                    .await?;
                return Ok(Response::Done);
            }
            PictureAdmin::LiftBlock { account } => {
                self.store.lift_picture_block(cookie, account).await?;
                return Ok(Response::Done);
            }
        };
        Ok(Response::Admin { answer })
    }

    /// Admit an upload by the browser session `cookie`, before its body is
    /// read.
    ///
    /// # Errors
    /// `Account(Rejected)` without a live browser session,
    /// `Account(TermsRequired)` before Central's terms are accepted,
    /// `Blocked` while an administrator's block is in force,
    /// `Account(Busy)` when the budget is spent or no slot is free, and
    /// `Account(Unavailable)` without a worker.
    pub async fn admit_picture(&self, cookie: &Token) -> Result<Admitted, UploadRefusal> {
        self.require_worker()?;
        self.require_terms(Some(cookie), Surface::Browser, true)
            .await?;
        self.admitted(Session::Browser(cookie)).await
    }

    /// Admit an upload by a `client`'s session, before its body is read. It asks
    /// for the account's picture first, so the bearer's kind, its budgets at
    /// `place` and the refusal of an AI player's session are those of every
    /// other request.
    ///
    /// # Errors
    /// As [`Self::admit_picture`]; a credential that is no session is
    /// `Account(Rejected)`.
    pub async fn admit_client_picture(
        &self,
        client: Client,
        presented: Option<&Presented>,
        place: Option<Place>,
    ) -> Result<Admitted, UploadRefusal> {
        let mine = Request::Picture {
            request: PictureRequest::Mine,
        };
        self.handle_client(client, mine, presented, place).await?;
        self.require_worker()?;
        let bearer = presented.map(Presented::token);
        let surface = client.surface();
        self.require_terms(bearer, surface, true).await?;
        self.admitted(surface.session(bearer)?).await
    }

    /// Without a worker no upload is admitted.
    fn require_worker(&self) -> Result<(), UploadRefusal> {
        if self.pictures.worker.is_none() {
            return Err(Error::Unavailable.into());
        }
        Ok(())
    }

    /// The account of `session`, unless a block is in force or its budget is
    /// spent.
    async fn admitted(&self, session: Session<'_>) -> Result<Admitted, UploadRefusal> {
        let admission = self.store.picture_admission(session).await?;
        if admission.block.is_some() {
            return Err(UploadRefusal::Blocked);
        }
        if !admission.room {
            return Err(Error::Busy.into());
        }
        Ok(Admitted {
            account: admission.account,
            group: None,
        })
    }

    /// Admit a group picture upload by the browser session `cookie` for
    /// `group`, before its body is read.
    ///
    /// # Errors
    /// `Account(Rejected)` without a live browser session or joined group
    /// admin role, `Account(TermsRequired)` before Central's terms are
    /// accepted, `Blocked` while an administrator's block is in force,
    /// `Account(Busy)` when the budget is spent, and `Account(Unavailable)`
    /// without a worker.
    pub async fn admit_group_picture(
        &self,
        cookie: &Token,
        group: [u8; 16],
    ) -> Result<Admitted, UploadRefusal> {
        self.require_worker()?;
        self.require_terms(Some(cookie), Surface::Browser, true)
            .await?;
        let admission = self.store.group_picture_admission(cookie, group).await?;
        if admission.block.is_some() {
            return Err(UploadRefusal::Blocked);
        }
        if !admission.room {
            return Err(Error::Busy.into());
        }
        Ok(Admitted {
            account: admission.account,
            group: Some(group),
        })
    }

    async fn convert_admitted(
        &self,
        account: [u8; 16],
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<(PictureKey, Converted), UploadRefusal> {
        let converted = self
            .worked(account, move |worker| worker.convert(format, &bytes))
            .await?;
        kept_still(&converted.motion);
        let mut key: PictureKey = [0; 16];
        getrandom::fill(&mut key).map_err(|_| UploadRefusal::Account(Error::Unavailable))?;
        Ok((key, converted))
    }

    /// All of a picture, for somebody who judges a report.
    pub(super) async fn whole_picture(
        &self,
        account: [u8; 16],
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<Vec<u8>, UploadRefusal> {
        self.worked(account, move |worker| worker.whole(format, &bytes))
            .await
    }

    /// One use of the worker, in one of its slots and charged to `account`.
    async fn worked<T: Send + 'static>(
        &self,
        account: [u8; 16],
        work: impl FnOnce(&central_picture::Worker) -> Result<T, Refusal> + Send + 'static,
    ) -> Result<T, UploadRefusal> {
        let worker = self
            .pictures
            .worker
            .clone()
            .ok_or(UploadRefusal::Account(Error::Unavailable))?;
        // The whole body is here: only now a slot, and it goes with the
        // conversion onto its thread, so it is held until the worker ended.
        let slot =
            Slot::take(&self.pictures.slots, account).ok_or(UploadRefusal::Account(Error::Busy))?;
        self.store.charge_picture(account).await?;
        tokio::task::spawn_blocking(move || {
            let made = work(&worker);
            drop(slot);
            made
        })
        .await
        .map_err(|_| UploadRefusal::Picture(Refusal::Failed))?
        .map_err(UploadRefusal::Picture)
    }

    /// Convert and store an admitted upload of `bytes`, declared `format`.
    /// The upload counts against the budget from here, stored or not.
    ///
    /// # Errors
    /// `Account(Busy)` when the budget ran out meanwhile, `Picture` with the
    /// worker's or the service's refusal, `Account(Conflict)` when a block
    /// began meanwhile, `Account(Rejected)` when the session ended.
    pub async fn store_picture(
        &self,
        admitted: Admitted,
        cookie: &Token,
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<Response, UploadRefusal> {
        self.stored(admitted, Session::Browser(cookie), format, bytes)
            .await
            .map(answer)
    }

    /// [`Self::store_picture`] for the `client`'s session `presented`, admitted
    /// with [`Self::admit_client_picture`].
    ///
    /// # Errors
    /// As [`Self::store_picture`].
    pub async fn store_client_picture(
        &self,
        client: Client,
        admitted: Admitted,
        presented: &Presented,
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<PictureUpload, UploadRefusal> {
        self.stored(admitted, client.session(presented.token()), format, bytes)
            .await?
            .picture
            .map(|picture| PictureUpload::Stored { picture })
            .ok_or(UploadRefusal::Account(Error::Unavailable))
    }

    async fn stored(
        &self,
        admitted: Admitted,
        session: Session<'_>,
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<OwnPicture, UploadRefusal> {
        if admitted.group.is_some() {
            return Err(UploadRefusal::Account(Error::Rejected));
        }
        let (key, converted) = self
            .convert_admitted(admitted.account, format, bytes)
            .await?;
        let own = self
            .store
            .set_picture(
                session,
                admitted.account,
                key,
                PictureFiles {
                    avif: &converted.avif,
                    png: &converted.png,
                    sequence: converted.sequence(),
                    sha256: converted.sha256,
                },
            )
            .await?;
        Ok(own)
    }

    /// Convert and store an admitted group picture upload of `bytes`, declared
    /// `format`, notifying live social push listeners for all members and
    /// invitees. Returns the new key and whether the picture moves.
    ///
    /// # Errors
    /// As [`Self::store_picture`], plus `Account(Rejected)` if the caller is
    /// no longer a joined group administrator.
    pub async fn store_group_picture(
        &self,
        admitted: Admitted,
        cookie: &Token,
        format: Format,
        bytes: Vec<u8>,
    ) -> Result<(PictureKey, bool), UploadRefusal> {
        let Some(group) = admitted.group else {
            return Err(UploadRefusal::Account(Error::Rejected));
        };
        let (key, converted) = self
            .convert_admitted(admitted.account, format, bytes)
            .await?;
        let moving = converted.sequence().is_some();
        let concerns = self
            .store
            .set_group_picture(
                cookie,
                admitted.account,
                group,
                key,
                PictureFiles {
                    avif: &converted.avif,
                    png: &converted.png,
                    sequence: converted.sequence(),
                    sha256: converted.sha256,
                },
            )
            .await?;
        self.tell(&concerns);
        Ok((key, moving))
    }

    /// A picture's bytes by its key, for anyone, with the PNG master's
    /// digest; `None` for a key that names no current picture.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn picture_bytes(
        &self,
        key: PictureKey,
        encoding: Encoding,
    ) -> Result<Option<(Vec<u8>, PictureDigest)>, Error> {
        self.store.picture_bytes(key, encoding).await
    }
}

#[cfg(test)]
mod slot_tests {
    use super::{SLOTS, Slot};
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    #[test]
    fn slots_are_taken_only_for_conversions_and_one_per_account() {
        // Admission takes none (`Admitted` holds no slot): uploads whose
        // bodies stall keep nobody out. Conversions share the slots.
        let slots = Arc::new(Mutex::new(BTreeSet::new()));
        let first = Slot::take(&slots, [1; 16]).unwrap();
        assert!(Slot::take(&slots, [1; 16]).is_none(), "one per account");
        let second = Slot::take(&slots, [2; 16]).unwrap();
        assert_eq!(SLOTS, 2);
        assert!(Slot::take(&slots, [3; 16]).is_none(), "all taken");
        drop(first);
        let third = Slot::take(&slots, [3; 16]).unwrap();
        drop((second, third));
        assert!(slots.lock().unwrap().is_empty());
    }
}
