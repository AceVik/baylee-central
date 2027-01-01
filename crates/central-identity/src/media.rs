//! Sealed files have no message or conversation reference.
use super::{Error, IdentityService, Place, Presented, Request, Response, Surface, Token};
use central_api::{
    admin::{AdminRequest, client::Ask},
    chat_media::{self as api, Answer, Limits, Stored, Upload},
};
use central_postgres::{AccountStore, AdminSession, media::PublishError};
use std::{fs::File, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

mod disk;
mod reports;
pub use reports::Evidence;

pub(super) struct Media {
    root: PathBuf,
    limits: Limits,
    scan: Mutex<disk::Scan>,
    samples: Arc<Mutex<disk::Samples>>,
    worker: Arc<tokio::sync::Semaphore>,
}

pub(super) const fn operation(request: &Request) -> bool {
    matches!(
        request,
        Request::ChatMedia { .. }
            | Request::AdminClient {
                request: Ask::ChatMedia {}
            }
            | Request::Admin {
                request: AdminRequest::ChatMedia {}
                    | AdminRequest::MediaReport { .. }
                    | AdminRequest::WithdrawMedia { .. }
            }
    )
}

/// A reservation and a temporary file. The writer holds the file lock through publication.
pub struct Writing {
    id: [u8; 16],
    file: Upload,
    store: AccountStore,
    path: PathBuf,
    lock: Option<File>,
    days: u32,
    finished: bool,
}

impl Drop for Writing {
    fn drop(&mut self) {
        if !self.finished
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(self.cleanup());
        }
    }
}

impl Writing {
    fn cleanup(&mut self) -> impl Future<Output = ()> + Send + 'static {
        self.finished = true;
        let store = self.store.clone();
        let id = self.id;
        let path = self.lock.take().map(|lock| (lock, self.path.clone()));
        let kind = self.file.kind;
        async move {
            if let Some((lock, path)) = path {
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = std::fs::remove_file(path);
                    drop(lock);
                })
                .await;
            }
            let _ = store.media_cancel(id).await;
            let _ = store.media_refused(kind).await;
        }
    }

    /// Remove a rejected body and release its reservation before replying.
    /// Cleanup continues if the caller is cancelled.
    pub async fn discard(mut self) {
        let _ = tokio::spawn(self.cleanup()).await;
    }

    /// Sync and rename the checked file, then make it visible to readers.
    ///
    /// # Errors
    /// The caller lost access, or disk or database failure.
    pub async fn publish(mut self, presented: &Presented) -> Result<Stored, Error> {
        let mut writing = tokio::task::spawn_blocking(move || {
            self.lock
                .as_ref()
                .ok_or_else(|| std::io::Error::other("missing file"))?
                .sync_all()?;
            let target = self.path.with_extension("");
            std::fs::rename(&self.path, &target)?;
            self.path = target;
            #[cfg(unix)]
            File::open(
                self.path
                    .parent()
                    .ok_or_else(|| std::io::Error::other("missing parent"))?,
            )?
            .sync_all()?;
            Ok::<_, std::io::Error>(self)
        })
        .await
        .map_err(unavailable)?
        .map_err(unavailable)?;
        // Once publication starts, keep the lock until we know the outcome,
        // including when the client has already disconnected.
        let token = Token::from_secret_bytes(presented.token().to_secret_bytes());
        tokio::spawn(async move {
            // From here only a definite refusal permits removal.
            writing.finished = true;
            match writing
                .store
                .media_publish(&token, writing.id, &writing.file, writing.days)
                .await
            {
                Ok(stored) => Ok(stored),
                Err(PublishError::Refused(error)) => {
                    writing.discard().await;
                    Err(error)
                }
                Err(PublishError::Unknown) => {
                    // The sweep checks both the reservation and the published row.
                    Err(Error::Unavailable)
                }
            }
        })
        .await
        .map_err(unavailable)?
    }
}

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

impl IdentityService {
    /// Enable after the operator has published the privacy notice. The folder
    /// must already belong to this service and have private permissions.
    ///
    /// # Errors
    /// Invalid bounds or state directory.
    pub fn with_chat_media(mut self, setting: Option<(PathBuf, Limits)>) -> Result<Self, Error> {
        self.media = if let Some((root, limits)) = setting {
            if !limits.valid() || !root.is_absolute() || !disk::private(&root) {
                return Err(Error::Rejected);
            }
            Some(Media {
                root,
                limits,
                scan: Mutex::default(),
                samples: Arc::default(),
                worker: Arc::new(tokio::sync::Semaphore::new(1)),
            })
        } else {
            None
        };
        Ok(self)
    }

    /// The listener checks the switch before reading any frame.
    #[must_use]
    pub const fn media_enabled(&self) -> bool {
        self.media.is_some()
    }

    fn media(&self) -> Result<&Media, Error> {
        self.media.as_ref().ok_or(Error::Rejected)
    }

    /// One periodic maintenance job for the service, held until shutdown.
    #[must_use]
    pub fn media_worker(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        self.media.as_ref()?.worker.clone().try_acquire_owned().ok()
    }

    /// Bounds for parsing the fixed upload announcement.
    #[must_use]
    pub fn media_limits(&self) -> Option<Limits> {
        self.media.as_ref().map(|media| media.limits)
    }

    /// Count a signed native request and check its session before transfer.
    ///
    /// # Errors
    /// Disabled, wrong credential, terms, budget or storage failure.
    pub async fn admit_media(
        &self,
        presented: &Presented,
        place: Option<Place>,
    ) -> Result<[u8; 16], Error> {
        self.media()?;
        let Response::SessionStatus { identity, .. } = self
            .handle_from(Request::SessionStatus, Some(presented), place)
            .await?
        else {
            return Err(Error::Rejected);
        };
        self.require_terms(Some(presented.token()), Surface::Native, true)
            .await?;
        Ok(identity.account)
    }

    /// Take a slot before reading ciphertext. No connection is held while writing.
    ///
    /// # Errors
    /// Authorization, capacity or storage failure.
    pub async fn start_media(
        &self,
        presented: &Presented,
        file: Upload,
        length: usize,
    ) -> Result<(Writing, File), Error> {
        let media = self.media()?;
        if !media.limits.allows(&file)
            || usize::try_from(file.bytes).ok() != length.checked_sub(api::PREFIX)
        {
            return Err(Error::Rejected);
        }
        let free = media.available(&self.store).await?;
        let root = media.root.clone();
        let limits = media.limits;
        let store = self.store.clone();
        let token = Token::from_secret_bytes(presented.token().to_secret_bytes());
        // A committed reservation always passes to a guard, even on cancellation.
        let mut writing = tokio::spawn(async move {
            let id = match store.media_reserve(&token, &file, limits, free).await {
                Ok(id) => id,
                Err(error) => {
                    let _ = store.media_refused(file.kind).await;
                    return Err(error);
                }
            };
            Ok(Writing {
                id,
                file,
                store,
                path: disk::path(&root, id).with_extension("part"),
                lock: None,
                days: limits.days,
                finished: false,
            })
        })
        .await
        .map_err(unavailable)??;
        let root = media.root.clone();
        tokio::task::spawn_blocking(move || {
            let id = writing.id;
            let lock = disk::create(&root, id).map_err(unavailable)?;
            let writer = writing.lock.insert(lock).try_clone().map_err(unavailable)?;
            Ok((writing, writer))
        })
        .await
        .map_err(unavailable)?
    }

    /// Open a signed-in reader's file only after checking the capability.
    ///
    /// # Errors
    /// Every file refusal is the same at the listener.
    pub async fn read_media(
        &self,
        presented: &Presented,
        request: api::Download,
    ) -> Result<(File, u32), Error> {
        let media = self.media()?;
        let bytes = self
            .store
            .media_download(presented.token(), request.id, &request.secret)
            .await?;
        let path = disk::path(&media.root, request.id);
        tokio::task::spawn_blocking(move || {
            let file = File::open(path).map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Error::Rejected,
                _ => unavailable(error),
            })?;
            let info = file.metadata().map_err(unavailable)?;
            (info.is_file() && info.len() == u64::from(bytes))
                .then_some((file, bytes))
                .ok_or(Error::Rejected)
        })
        .await
        .map_err(unavailable)?
    }

    pub(super) async fn media_request(
        &self,
        token: &Token,
        request: api::Request,
    ) -> Result<Response, Error> {
        let media = self.media()?;
        let answer = match request {
            api::Request::List { after } => {
                self.store
                    .media_list(
                        token,
                        after,
                        media.limits,
                        media.available(&self.store).await?,
                    )
                    .await?
            }
            api::Request::Delete { id } => {
                self.store.media_delete(token, id).await?;
                self.unlink(vec![id]).await?;
                Answer::Deleted
            }
            report @ api::Request::Report { .. } => self.store.media_report(token, report).await?,
        };
        Ok(Response::ChatMedia { answer })
    }

    pub(super) async fn media_totals(&self, admin: AdminSession<'_>) -> Result<api::Totals, Error> {
        let media = self.media()?;
        self.store
            .media_totals(admin, media.limits, media.available(&self.store).await?)
            .await
    }
}
