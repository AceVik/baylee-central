//! Sealed files have no message or conversation reference.
use super::{Error, IdentityService, Place, Presented, Request, Response, Surface, Token};
use central_api::{
    admin::{AdminRequest, client::Ask},
    chat_media::{self as api, Answer, Limits, Stored, Upload},
};
use central_postgres::{AccountStore, AdminSession};
use std::{fs::File, path::PathBuf, sync::Mutex};

mod disk;
mod reports;
pub use reports::Evidence;

pub(super) struct Media {
    root: PathBuf,
    limits: Limits,
    scan: Mutex<disk::Scan>,
    evidence: std::sync::Arc<tokio::sync::Semaphore>,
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
    temporary: PathBuf,
    lock: Option<File>,
    days: u32,
    finished: bool,
}

impl Drop for Writing {
    fn drop(&mut self) {
        if !self.finished {
            let store = self.store.clone();
            let id = self.id;
            let path = self.lock.as_ref().map(|_| self.temporary.clone());
            let kind = self.file.kind;
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    if let Some(path) = path {
                        let _ =
                            tokio::task::spawn_blocking(move || std::fs::remove_file(path)).await;
                    }
                    let _ = store.media_cancel(id).await;
                    let _ = store.media_refused(kind).await;
                });
            }
        }
    }
}

impl Writing {
    /// Remove a rejected body and release its reservation before replying.
    /// Drop retries cleanup if this future is cancelled.
    pub async fn discard(mut self) {
        let path = self.temporary.clone();
        let _ = tokio::task::spawn_blocking(move || std::fs::remove_file(path)).await;
        let _ = self.store.media_cancel(self.id).await;
        let _ = self.store.media_refused(self.file.kind).await;
        self.finished = true;
    }

    /// Sync and rename the checked file, then make it visible to readers.
    ///
    /// # Errors
    /// The caller lost access, or disk or database failure.
    pub async fn publish(self, presented: &Presented) -> Result<Stored, Error> {
        let mut writing = tokio::task::spawn_blocking(move || {
            self.lock
                .as_ref()
                .ok_or_else(|| std::io::Error::other("missing file"))?
                .sync_all()?;
            std::fs::rename(&self.temporary, self.temporary.with_extension(""))?;
            #[cfg(unix)]
            File::open(
                self.temporary
                    .parent()
                    .ok_or_else(|| std::io::Error::other("missing parent"))?,
            )?
            .sync_all()?;
            Ok::<_, std::io::Error>(self)
        })
        .await
        .map_err(unavailable)?
        .map_err(unavailable)?;
        // A lost commit reply cannot tell us whether the final file is needed.
        // Leave that decision to reconciliation.
        let stored = writing
            .store
            .media_publish(presented.token(), writing.id, &writing.file, writing.days)
            .await?;
        writing.finished = true;
        Ok(stored)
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
                evidence: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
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

    /// Count a signed native request and require an eligible session before its body.
    ///
    /// # Errors
    /// Disabled, wrong credential, terms, budget or storage failure.
    pub async fn admit_media(
        &self,
        presented: &Presented,
        place: Option<Place>,
    ) -> Result<Limits, Error> {
        let limits = self.media()?.limits;
        self.handle_from(Request::SessionStatus, Some(presented), place)
            .await?;
        self.require_terms(Some(presented.token()), Surface::Native, true)
            .await?;
        Ok(limits)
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
        if usize::try_from(file.bytes).ok() != length.checked_sub(api::PREFIX) {
            let _ = self.store.media_refused(file.kind).await;
            return Err(Error::Rejected);
        }
        let free = media.available();
        let id = match self
            .store
            .media_reserve(presented.token(), &file, media.limits, free)
            .await
        {
            Ok(id) => id,
            Err(error) => {
                let _ = self.store.media_refused(file.kind).await;
                return Err(error);
            }
        };
        let root = media.root.clone();
        let mut writing = Writing {
            id,
            file,
            store: self.store.clone(),
            temporary: disk::path(&root, id).with_extension("part"),
            lock: None,
            days: media.limits.days,
            finished: false,
        };
        tokio::task::spawn_blocking(move || {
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
            let file = File::open(path).map_err(unavailable)?;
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
                    .media_list(token, after, media.limits, media.available().await?)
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
            .media_totals(admin, media.limits, media.available().await?)
            .await
    }
}
