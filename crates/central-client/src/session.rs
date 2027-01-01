use super::{
    Document, Endpoint, Error, Identity, MasterKey, ObjectContext, Request, Response, SignedToken,
    Transport, context,
};
use central_crypto::vault::WrappedMasterKey;
use zeroize::Zeroizing;

/// An authenticated native account. Tokens and keys stay private and cannot be cloned or printed.
pub struct Session {
    pub(crate) endpoint: Endpoint,
    pub(crate) identity: Identity,
    pub(crate) token: SignedToken,
    /// None for an AI runner's session, which no password opened
    /// ([`crate::ai_runner_session`]).
    master: Option<MasterKey>,
    /// The master key as Baylee's own page keeps it across a reload, wrapped
    /// under Central's half; none for every other session.
    pub(crate) kept: Option<WrappedMasterKey>,
    revision: u64,
    document: Document,
    confirmed: bool,
}

impl Session {
    pub(super) fn new(
        endpoint: Endpoint,
        identity: Identity,
        token: SignedToken,
        master: MasterKey,
    ) -> Self {
        Self {
            endpoint,
            identity,
            token,
            master: Some(master),
            kept: None,
            revision: 0,
            document: Zeroizing::new(Vec::new()),
            confirmed: false,
        }
    }

    /// An AI runner's session: no master key, no document, and no restore
    /// confirmed, so every operation that needs one of them refuses.
    pub(crate) fn runner(endpoint: Endpoint, identity: Identity, token: SignedToken) -> Self {
        Self {
            endpoint,
            identity,
            token,
            master: None,
            kept: None,
            revision: 0,
            document: Zeroizing::new(Vec::new()),
            confirmed: false,
        }
    }

    /// The master key, which a runner's session does not have. Every
    /// operation that needs it asks before it sends anything.
    pub(crate) fn master(&self) -> Result<&MasterKey, Error> {
        self.master.as_ref().ok_or(Error::Rejected)
    }

    /// Whether this is an AI runner's session, opened with a runner token
    /// ([`crate::ai_runner_session`]) and holding no master key.
    #[must_use]
    pub const fn is_runner(&self) -> bool {
        self.master.is_none()
    }

    pub(crate) fn same_endpoint(&self, transport: &impl Transport) -> Result<(), Error> {
        if transport.endpoint() != &self.endpoint {
            return Err(Error::Rejected);
        }
        Ok(())
    }
    fn object(&self, revision: u64) -> Result<ObjectContext, Error> {
        ObjectContext::new(
            context(&self.endpoint, self.identity)?,
            self.identity.account,
            revision,
        )
        .map_err(|_| Error::Rejected)
    }

    /// Immutable account metadata; not an authorization credential.
    #[must_use]
    pub const fn identity(&self) -> Identity {
        self.identity
    }

    /// The stable account chat identity shared by browser and native clients.
    ///
    /// # Errors
    /// Refuses a runner's session, an invalid account context or failed key
    /// derivation.
    pub fn chat_identity(&self) -> Result<central_crypto::chat::DeviceSecrets, Error> {
        self.master()?
            .chat_identity(context(&self.endpoint, self.identity)?)
            .map_err(|_| Error::Rejected)
    }

    /// The key of this device's local chat vault whose 32-byte scope is
    /// `scope` (Baylee's `password.vault`), derived one way from the master
    /// key (`docs/security/crypto-protocol.md` §"Derived from the master key"), so the
    /// vault opens without the password. The master key stays inside.
    ///
    /// # Errors
    /// A runner's session, which has no master key, and an identity this
    /// endpoint cannot bind (never for a live session).
    pub fn local_vault_key(&self, scope: &[u8; 32]) -> Result<Zeroizing<[u8; 32]>, Error> {
        let master = self.master()?;
        let context = context(&self.endpoint, self.identity)?;
        master
            .local_vault_key(context, scope)
            .map(central_crypto::vault::LocalVaultKey::into_bytes)
            .map_err(|_| Error::Rejected)
    }

    /// Check whether this is still the account's single active session. Never
    /// renews expiry ([`Session::renew`] does).
    ///
    /// # Errors
    /// Rejects superseded/revoked sessions, identity substitution and transport failure.
    pub fn check_active(&self, transport: &impl Transport) -> Result<(), Error> {
        self.migration_closed(transport).map(|_| ())
    }

    /// Check live session status and whether legacy authorization has been permanently retired.
    /// Completed accounts no longer need the legacy gateway online during ordinary login.
    ///
    /// # Errors
    /// Rejects revoked sessions, wrong identity and unavailable transport; never authorizes fallback.
    pub fn migration_closed(&self, transport: &impl Transport) -> Result<bool, Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(&Request::SessionStatus, Some((&self.token).into()))? {
            Response::SessionStatus {
                identity,
                expires_at,
                migration_closed,
            } if identity.account == self.identity.account
                && identity.epoch == self.identity.epoch
                && expires_at > 0 =>
            {
                Ok(migration_closed)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Renew this session: it expires 30 minutes from now, never later than 12
    /// hours after the password sign-in, and the gateway leases delegated from
    /// it follow. Returns the new absolute Unix-seconds expiry. Renew well
    /// before it; [`Session::check_active`] still says whether it lives.
    ///
    /// # Errors
    /// Rejects an expired, superseded or revoked session (and a Central that
    /// does not renew yet) and reports transport failure; a failed renewal
    /// ends nothing by itself.
    pub fn renew(&self, transport: &impl Transport) -> Result<i64, Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(&Request::RenewSession, Some((&self.token).into()))? {
            Response::Renewed { expires_at } if expires_at > 0 => Ok(expires_at),
            _ => Err(Error::Rejected),
        }
    }

    /// Successfully decrypted document. The application must validate its own version/schema.
    #[must_use]
    pub fn document(&self) -> &[u8] {
        &self.document
    }

    /// Last successfully authenticated document revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Refresh with account/revision authentication; retain the prior copy on every failure.
    ///
    /// # Errors
    /// Rejects a runner's session, transport changes, unavailable/corrupt content or a
    /// revision older than this device saw.
    pub fn refresh(&mut self, transport: &impl Transport) -> Result<(), Error> {
        self.same_endpoint(transport)?;
        self.master()?;
        let Response::Document { revision, document } =
            transport.exchange(&Request::ReadDocument, Some((&self.token).into()))?
        else {
            return Err(Error::Rejected);
        };
        if revision < self.revision {
            return Err(Error::Conflict);
        }
        let plaintext = self
            .master()?
            .open_object(self.object(revision)?, &document)
            .map_err(|_| Error::Rejected)?;
        self.document = plaintext;
        self.revision = revision;
        Ok(())
    }

    /// Confirm only after application validation/restoration succeeds. This enables bridge cutover.
    ///
    /// # Errors
    /// Rejects a runner's session, which restores no document, changed revisions, wrong
    /// endpoint, expired sessions or unavailable storage.
    pub fn confirm_restored(&mut self, transport: &impl Transport) -> Result<(), Error> {
        self.same_endpoint(transport)?;
        self.master()?;
        match transport.exchange(
            &Request::ConfirmRestore {
                revision: self.revision,
            },
            Some((&self.token).into()),
        )? {
            Response::Done => {
                self.confirmed = true;
                Ok(())
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Encrypt and atomically save a new application-validated document.
    /// On a lost response, refresh before retrying; never blindly overwrite another device's data.
    ///
    /// # Errors
    /// Rejects a runner's session, oversized input, exhausted revisions, concurrent edits
    /// or transport/storage failure.
    pub fn save(&mut self, transport: &impl Transport, plaintext: &[u8]) -> Result<(), Error> {
        self.same_endpoint(transport)?;
        let revision = self.revision.checked_add(1).ok_or(Error::Rejected)?;
        let document = self
            .master()?
            .seal_object(self.object(revision)?, plaintext)
            .map_err(|_| Error::Rejected)?;
        match transport.exchange(
            &Request::WriteDocument {
                expected_revision: self.revision,
                document,
            },
            Some((&self.token).into()),
        )? {
            Response::Done => {
                self.revision = revision;
                self.document = Zeroizing::new(plaintext.to_vec());
                Ok(())
            }
            _ => Err(Error::Rejected),
        }
    }

    /// A token may be asked for: the account is restored, and `gateway` is not a
    /// name of the other deployment, for which this Central has none.
    fn gateway_here(&self, gateway: &str) -> Result<(), Error> {
        if self.confirmed && !self.endpoint.is_foreign(gateway) {
            Ok(())
        } else {
            Err(Error::Rejected)
        }
    }

    /// Ask for a token for one gateway after restoration, without exposing the Central token.
    /// The same call refreshes it. The answer is the token and its absolute expiry in Unix
    /// seconds; hand the token to that gateway and to no one else.
    ///
    /// # Errors
    /// Rejects unsupported gateways, unconfirmed restoration, expiry or transport failure.
    pub fn gateway_token(
        &self,
        transport: &impl Transport,
        gateway: String,
        purpose: central_api::wire::GatewayPurpose,
    ) -> Result<(SignedToken, i64), Error> {
        self.try_gateway_token(transport, gateway, purpose)?
            .ok_or(Error::Rejected)
    }

    /// As [`Self::gateway_token`], returning `None` if Central asks for the password
    /// to administer this gateway.
    ///
    /// # Errors
    /// As [`Self::gateway_token`].
    pub fn try_gateway_token(
        &self,
        transport: &impl Transport,
        gateway: String,
        purpose: central_api::wire::GatewayPurpose,
    ) -> Result<Option<(SignedToken, i64)>, Error> {
        self.same_endpoint(transport)?;
        self.gateway_here(&gateway)?;
        match transport.exchange(
            &Request::GatewayToken { gateway, purpose },
            Some((&self.token).into()),
        )? {
            Response::GatewayToken { token, expires_at } => Ok(Some((token, expires_at))),
            Response::ProveAgain {} if purpose == central_api::wire::GatewayPurpose::Admin => {
                Ok(None)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Ask for a token for one act on one game at a gateway this session administers. A
    /// token of purpose `admin` for that gateway comes first: this one names the same
    /// session there and opens none. The answer is the token and its absolute expiry in
    /// Unix seconds, a minute ahead at most; hand it to that gateway and to no one else.
    ///
    /// # Errors
    /// Rejects unconfirmed restoration, a gateway this session does not administer, expiry
    /// or transport failure; `Conflict` for a game of the asker's own ranked match.
    pub fn gateway_act_token(
        &self,
        transport: &impl Transport,
        gateway: String,
        act: central_api::wire::GatewayAct,
        game: [u8; 16],
    ) -> Result<(SignedToken, i64), Error> {
        self.try_gateway_act_token(transport, gateway, act, game)?
            .ok_or(Error::Rejected)
    }

    /// As [`Self::gateway_act_token`], returning `None` if Central asks for the password.
    ///
    /// # Errors
    /// As [`Self::gateway_act_token`].
    pub fn try_gateway_act_token(
        &self,
        transport: &impl Transport,
        gateway: String,
        act: central_api::wire::GatewayAct,
        game: [u8; 16],
    ) -> Result<Option<(SignedToken, i64)>, Error> {
        self.same_endpoint(transport)?;
        self.gateway_here(&gateway)?;
        match transport.exchange(
            &Request::GatewayActToken { gateway, act, game },
            Some((&self.token).into()),
        )? {
            Response::GatewayToken { token, expires_at } => Ok(Some((token, expires_at))),
            Response::ProveAgain {} => Ok(None),
            _ => Err(Error::Rejected),
        }
    }

    /// Ask for a token for one order at a gateway this session administers, on the terms of
    /// [`Self::gateway_act_token`]. None where Central wants a new password sign-in first
    /// (`GatewayOrder::fresh`), and then nothing was signed. A Central from before orders,
    /// or from before this one, answers `Rejected`.
    ///
    /// # Errors
    /// As [`Self::gateway_act_token`]; `Conflict` for an order about a game of the asker's
    /// own ranked match.
    pub fn gateway_order_token(
        &self,
        transport: &impl Transport,
        gateway: String,
        order: central_api::wire::GatewayOrder,
    ) -> Result<Option<(SignedToken, i64)>, Error> {
        self.same_endpoint(transport)?;
        self.gateway_here(&gateway)?;
        match transport.exchange(
            &Request::GatewayOrderToken { gateway, order },
            Some((&self.token).into()),
        )? {
            Response::GatewayToken { token, expires_at } => Ok(Some((token, expires_at))),
            Response::ProveAgain {} => Ok(None),
            _ => Err(Error::Rejected),
        }
    }

    /// Ask one of an administrator's questions at Central
    /// (`central_api::admin::client`). The answer is plain JSON: the client reads the
    /// fields it knows, so one that is new breaks nothing. Check
    /// [`central_api::admin::client::prove_again`] even for a read.
    ///
    /// # Errors
    /// `Rejected` where the account does not administer Central, where the question is out
    /// of its bounds and at a Central from before it: all three mean "nothing to show", none
    /// that the session ended. Transport failure.
    pub fn administration(
        &self,
        transport: &impl Transport,
        ask: central_api::admin::client::Ask,
    ) -> Result<central_api::admin::client::Json, Error> {
        self.same_endpoint(transport)?;
        if !self.confirmed {
            return Err(Error::Rejected);
        }
        match transport.exchange(
            &Request::AdminClient { request: ask },
            Some((&self.token).into()),
        )? {
            Response::AdminClient { answer } => Ok(answer),
            _ => Err(Error::Rejected),
        }
    }

    /// Make one change at Central as an administrator: ask for its permit and carry it out
    /// with that, once. `false` where Central wants a new password sign-in first, and then
    /// nothing was done.
    ///
    /// # Errors
    /// As [`Self::administration`]; `Conflict` for a change against what is in force now, and
    /// `Busy` for too many in a minute. When the transport fails the change may have been
    /// made: read again, never repeat.
    pub fn administer(
        &self,
        transport: &impl Transport,
        change: central_api::admin::client::Change,
    ) -> Result<bool, Error> {
        use central_api::admin::client::Change;
        // A caller expecting only an acknowledgement must never spend a one-time reply.
        if matches!(
            &change,
            Change::ResetLogin { .. }
                | Change::CreateReportToken { .. }
                | Change::CreateAiRunnerToken { .. }
                | Change::CreateAiPlayer { .. }
                | Change::Ai { .. }
                | Change::Telegram { .. }
                | Change::ReportsBulk { .. }
                | Change::Announce { .. }
                | Change::BeginSeason { .. }
        ) {
            return Err(Error::Rejected);
        }
        let Some(answer) = self.administer_with_reply(transport, change)? else {
            return Ok(false);
        };
        if answer
            .get("answer")
            .and_then(central_api::admin::client::Json::as_str)
            != Some("done")
        {
            return Err(Error::Rejected);
        }
        Ok(true)
    }

    /// Return the carry reply once, including a newly issued code or token.
    /// Never log the reply or repeat the change following a transport failure.
    /// # Errors
    /// As [`Self::administration`]. None requests a new password proof.
    pub fn administer_with_reply(
        &self,
        transport: &impl Transport,
        change: central_api::admin::client::Change,
    ) -> Result<Option<central_api::admin::client::Json>, Error> {
        use central_api::admin::client::{Ask, permit, prove_again};
        let given = self.administration(
            transport,
            Ask::Permit {
                change: change.clone(),
            },
        )?;
        if prove_again(&given) {
            return Ok(None);
        }
        let permit = permit(&given).ok_or(Error::Rejected)?;
        let answer = self.administration(transport, Ask::Carry { permit, change })?;
        Ok((!prove_again(&answer)).then_some(answer))
    }

    /// Obtain scoped identity access after restoration. Only the returned trusted
    /// Tower origin may receive this credential; it is not a Central session.
    /// # Errors
    /// Unconfirmed restoration, disabled Tower, dead session or invalid destination.
    pub fn tower_token(
        &self,
        transport: &impl Transport,
    ) -> Result<central_api::tower_access::Grant, Error> {
        self.same_endpoint(transport)?;
        if !self.confirmed {
            return Err(Error::Rejected);
        }
        match transport.exchange(&Request::TowerToken {}, Some((&self.token).into()))? {
            Response::TowerToken { grant } => {
                crate::tower_access::destination(&self.endpoint, &grant.origin)?;
                Ok(grant)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Revoke the session remotely. Callers drop this SDK object afterward to wipe local secrets.
    ///
    /// # Errors
    /// Reports failure to confirm revocation; local disposal still remains available.
    pub fn logout(&self, transport: &impl Transport) -> Result<(), Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(&Request::Logout, Some((&self.token).into()))? {
            Response::Done => Ok(()),
            _ => Err(Error::Rejected),
        }
    }
}

#[cfg(test)]
mod deployments;
