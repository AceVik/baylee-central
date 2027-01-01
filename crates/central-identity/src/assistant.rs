//! The assistant (`docs/website/assistant.md`): who may ask, the desk that answers,
//! and the settings an administrator saves for it (§8). The desk itself (its
//! jobs, budgets, model and fetches) lives outside this crate, which holds no
//! transport; without one nothing is offered and no job starts.
use super::drafts::DraftAsk;
use super::{Error, IdentityService, Response, Surface, Token};
use central_api::admin::ai::draft::Reply;
use central_api::admin::{AdminAnswer, AdminRequest};
use central_api::assistant::settings::{KeyChange, KeyState, ProviderKey, Settings, Usage};
use central_api::assistant::{self as api, Ask, Declined, Language, Offer, Tier};
use central_crypto::sealed::SealKey;
use central_postgres::assistant::{KeyWrite, SealedKey};

/// The HKDF salt of the key that seals the provider's key
/// (`docs/security/crypto-protocol.md` §"Sealed settings").
const SEAL_PURPOSE: &[u8] = b"baylee-central/assistant-key/v1";

/// What the desk is to use from now on: the settings an administrator saved
/// and the provider's key, opened. No `Debug`, since it holds the key.
pub struct Configuration {
    /// Raised by every save; the desk keeps the newest it was given.
    pub revision: i64,
    /// The settings.
    pub settings: Settings,
    /// The key, for the settings' host only; none where none is set (a server
    /// that wants none). A stored one that does not open under this
    /// service's setup switches the settings off instead.
    pub key: Option<ProviderKey>,
}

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
    /// Start a job that drafts changes of AI players for the administrator
    /// `account`: [`Reply::Asked`] or [`Reply::Declined`]. It counts as an
    /// ask of the account's. A desk that drafts none declines it.
    fn draft(&self, account: [u8; 16], ask: DraftAsk) -> Reply {
        let _ = (account, ask);
        Reply::Declined {
            reason: Declined::NotOffered,
        }
    }
    /// How `account`'s `job` of drafts stands: pending, done, failed or
    /// gone. A player's job is gone here, and one of drafts is gone in
    /// [`Self::poll`].
    fn poll_drafts(&self, account: [u8; 16], job: [u8; 16]) -> Reply {
        let _ = (account, job);
        Reply::Gone
    }
    /// The revision of the configuration the desk holds; none before the
    /// first, and always none for a desk that takes none.
    fn revision(&self) -> Option<i64> {
        None
    }
    /// Use `configuration` for every new ask, if it is newer than what the
    /// desk holds; jobs already running finish under what they began with.
    fn configure(&self, configuration: Configuration) {
        drop(configuration);
    }
    /// What the desk did today, for the administration's page; none for a
    /// desk that counts nothing.
    fn usage(&self) -> Option<Usage> {
        None
    }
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
    /// The assistant's operations: for a client, not the website, for the
    /// account of a live enrolled session; the dispatch has already
    /// refused an AI account and one that has not accepted the terms.
    pub(super) async fn assistant(
        &self,
        request: api::Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        if surface == Surface::Browser {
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
                let reply = desk.ask(account, tier, language, ask);
                self.diagnostics.assistant(desk.usage());
                reply
            }
            api::Request::Poll { job } => desk.poll(account, job),
            api::Request::Cancel { job } => desk.cancel(account, job),
        };
        Ok(Response::Assistant { response })
    }
}

impl IdentityService {
    /// The assistant's settings (`docs/website/assistant-settings.md` §8): the store checks
    /// the administrator, the save's fresh sign-in and the key's host, and
    /// writes the audit. A new key is sealed here for the base URL's host,
    /// so the store never holds it in the clear; the desk takes the saved
    /// settings at once.
    pub(super) async fn assistant_admin(
        &self,
        request: AdminRequest,
        cookie: &Token,
    ) -> Result<Response, Error> {
        match request {
            AdminRequest::AssistantSettings => {
                let stored = self.store.admin_assistant_settings(cookie).await?;
                let key = stored
                    .key
                    .as_ref()
                    .map_or_else(KeyState::default, |key| KeyState {
                        host: Some(key.host.clone()),
                        set_at: Some(key.set_at),
                        unreadable: self.open_provider_key(key).is_none(),
                    });
                Ok(Response::Admin {
                    answer: AdminAnswer::AssistantSettings {
                        settings: stored.settings,
                        key,
                        changed_at: stored.changed_at,
                        usage: self.assistant.usage(),
                    },
                })
            }
            AdminRequest::SetAssistantSettings { settings, key } => {
                self.change_assistant(cookie, &settings, key).await?;
                Ok(Response::Done)
            }
            _ => Err(Error::Rejected),
        }
    }

    pub(super) async fn change_assistant(
        &self,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
        settings: &central_api::assistant::settings::Settings,
        key: KeyChange,
    ) -> Result<(), Error> {
        settings.check().map_err(|_| Error::Rejected)?;
        let host = settings.host().ok_or(Error::Rejected)?;
        let write = match key {
            KeyChange::Keep => KeyWrite::Keep,
            KeyChange::Set { value } => KeyWrite::Set {
                sealed: self
                    .seal_key()?
                    .seal(value.expose().as_bytes(), host.as_bytes())
                    .map_err(|_| Error::Unavailable)?,
                host: host.to_owned(),
            },
            KeyChange::Remove => KeyWrite::Remove,
        };
        self.store
            .set_assistant_settings(cookie, settings, write)
            .await?;
        // Saved is saved: a desk that cannot take it now takes it at
        // its next reload.
        let _ = self.reload_assistant().await;
        Ok(())
    }

    /// Hand the desk the saved settings and the opened key when they are
    /// newer than what it holds: at the start, after a save, and on the
    /// service's schedule (`docs/website/assistant-settings.md` §8). A stored key that does not
    /// open, or was entered for another host than the settings', switches the
    /// assistant off for the desk: no key at all is a server that wants none.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn reload_assistant(&self) -> Result<(), Error> {
        let stored = self.store.assistant_settings().await?;
        if self
            .assistant
            .revision()
            .is_some_and(|held| held >= stored.revision)
        {
            return Ok(());
        }
        // No key is a server that wants none; a stored one that does not
        // open, or was entered for another host, is a key that cannot be
        // sent, so nothing is offered until it is entered again.
        let mut settings = stored.settings;
        let key = match stored.key.as_ref() {
            None => None,
            Some(key) => {
                let opened = (Some(key.host.as_str()) == settings.host())
                    .then(|| self.open_provider_key(key))
                    .flatten();
                if opened.is_none() {
                    settings.enabled = false;
                }
                opened
            }
        };
        self.assistant.configure(Configuration {
            revision: stored.revision,
            settings,
            key,
        });
        Ok(())
    }

    fn seal_key(&self) -> Result<SealKey, Error> {
        SealKey::derive(&self.keys, SEAL_PURPOSE).map_err(|_| Error::Unavailable)
    }

    /// The stored key, opened under this service's setup for the host it was
    /// sealed for; none when it does not open (a database restored under
    /// another installation's setup) or is no longer a key's shape.
    fn open_provider_key(&self, key: &SealedKey) -> Option<ProviderKey> {
        let opened = self
            .seal_key()
            .ok()?
            .open(&key.sealed, key.host.as_bytes())
            .ok()?;
        ProviderKey::new(std::str::from_utf8(&opened).ok()?.to_owned()).ok()
    }
}
