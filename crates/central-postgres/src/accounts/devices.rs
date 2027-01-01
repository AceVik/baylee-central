//! Signing in with a device's own key (`docs/accounts/device-sign-in.md`;
//! migration
//! 000087): the devices of an account, and the session one of them makes.
//!
//! Central keeps a device's public key, what its holder calls it, and a random
//! half of what opens the master key put away on it, sealed by the service before
//! it comes here. It never sees the device's secret, the master key, or anything
//! of a finger or a face.
//!
//! A row counts only at the credential revision and the epoch it was made at, and
//! only while the device was used in the last [`UNUSED_DAYS`]: every
//! statement here says so ([`WORKS`]), so a row that was not yet deleted signs
//! nobody in. A device's session is the account's one native session, and the one
//! kind that rests on no password (`proof.rs`).
//!
//! **One order of locks**, as everywhere: the account, its sessions, the devices.
use super::{
    AccountStore, Error, Identity, Session, Token, identity, number, proof::fresh, statement,
    tokens::owner, uuid,
};
use central_api::device::{DeviceInfo, DevicePlatform, PER_ACCOUNT, PROOF_MINUTES, UNUSED_DAYS};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

/// A device `d` of the account `a` that may sign in.
const WORKS: &str = "d.credential_revision = a.credential_revision AND d.epoch = a.vault_epoch
     AND a.credential IS NOT NULL
     AND COALESCE(d.last_used_at, d.created_at)
         > pg_catalog.clock_timestamp() - interval '90 days'
     AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players ai WHERE ai.account_id = a.id)";
const _: () = assert!(UNUSED_DAYS == 90, "`WORKS` says it in words");
/// [`PER_ACCOUNT`], as the database counts.
const PER_ACCOUNT_ROWS: i64 = 5;
const _: () = assert!(PER_ACCOUNT == 5, "`PER_ACCOUNT_ROWS` is the same number");

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, column: &str) -> Result<T, Error> {
    row.try_get("", column).map_err(unavailable)
}

/// What came of adding a device.
pub enum Enrolment {
    /// It may sign in from now on.
    Added {
        /// The device's id.
        device: [u8; 16],
        /// Whose device it is.
        identity: Identity,
        /// When the device was added, in UTC, for the notice.
        when: String,
        /// The confirmed address at the time of the addition.
        told: Option<super::email::Told>,
    },
    /// The session's password was proven too long ago, or never.
    ProveAgain,
}

/// A device that asks to sign in, for its signature to be checked against.
pub struct DeviceKey {
    /// Whose it is.
    pub account: [u8; 16],
    /// The public half of its key.
    pub public_key: [u8; 32],
}

/// A session a device just made.
pub struct DeviceSignIn {
    /// Whose it is, at the epoch the device was added at.
    pub identity: Identity,
    /// The account's canonical username.
    pub username: String,
    /// Its display name, if it chose one.
    pub display_name: Option<String>,
    /// Its tag beside the display name.
    pub tag: Option<u32>,
    /// The device's sealed half, as [`AccountStore::enrol_device`] was given it.
    pub half: Vec<u8>,
    /// The public key the half was sealed for.
    pub public_key: [u8; 32],
    /// Unix-seconds expiry, 30 minutes from now; renewed up to 12 hours.
    pub expires_at: i64,
}

impl AccountStore {
    /// Add a device to the account of the live native session `client`, whose
    /// password was proven in the last ten minutes: its public key, its holder's
    /// `label` for it, and the half `seal` makes for the account once it is
    /// known. The same key again replaces the device it named, so a request whose
    /// answer was lost may be sent again. Devices that sign in no more are
    /// removed first.
    ///
    /// # Errors
    /// `Rejected` without such a session, and for an AI player's account;
    /// `Conflict` with [`PER_ACCOUNT`] already there; what `seal` says;
    /// storage failure.
    pub async fn enrol_device(
        &self,
        client: &Token,
        public_key: &[u8; 32],
        label: &str,
        platform: DevicePlatform,
        seal: impl FnOnce(Identity) -> Result<Vec<u8>, Error> + Send,
    ) -> Result<Enrolment, Error> {
        let session = Session::Native(client);
        let tx = self.db.begin().await.map_err(unavailable)?;
        // The account's row first, so two additions count one after the other;
        // then a fresh snapshot, which sees a session that ended meanwhile.
        super::objects::locked_owner(&tx, session, false).await?;
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id, a.vault_epoch, a.credential_revision, {} AS fresh
                     FROM central_identity.accounts a JOIN central_identity.sessions s
                         ON s.account_id = a.id AND s.credential_revision = a.credential_revision
                     WHERE s.digest = $1 AND s.kind = $2 AND a.credential IS NOT NULL
                     AND s.runner_token IS NULL AND s.expires_at > pg_catalog.clock_timestamp()
                     AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players ai
                         WHERE ai.account_id = a.id)",
                    fresh(PROOF_MINUTES.into())
                ),
                vec![session.digest().to_vec().into(), session.kind().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        if !get::<bool>(&row, "fresh")? {
            return Ok(Enrolment::ProveAgain);
        }
        let identity = identity(&row)?;
        let account = uuid(identity.account);
        tx.execute_raw(statement(
            &format!(
                "DELETE FROM central_identity.sign_in_devices d
                 USING central_identity.accounts a
                 WHERE d.account_id = $1 AND a.id = d.account_id
                 AND (d.public_key = $2 OR NOT ({WORKS}))"
            ),
            vec![account.into(), public_key.to_vec().into()],
        ))
        .await
        .map_err(unavailable)?;
        let added = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.sign_in_devices
                 (account_id, epoch, credential_revision, public_key, half, label, platform)
                 SELECT $1, $2, $3, $4, $5, $6, $7
                 WHERE (SELECT count(*) FROM central_identity.sign_in_devices
                     WHERE account_id = $1) < $8
                 RETURNING id, to_char(created_at AT TIME ZONE 'UTC',
                     'YYYY-MM-DD HH24:MI:SS \"UTC\"') AS added_at",
                vec![
                    account.into(),
                    number(identity.epoch)?.into(),
                    get::<i64>(&row, "credential_revision")?.into(),
                    public_key.to_vec().into(),
                    seal(identity)?.into(),
                    label.into(),
                    platform.as_str().into(),
                    PER_ACCOUNT_ROWS.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Conflict)?;
        let device = *get::<Uuid>(&added, "id")?.as_bytes();
        let when = get(&added, "added_at")?;
        let told = super::email::confirmed(&tx, account).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Enrolment::Added {
            device,
            identity,
            when,
            told,
        })
    }

    /// The key `device` would sign in with, or none for one that may not.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn device_key(&self, device: [u8; 16]) -> Result<Option<DeviceKey>, Error> {
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    "SELECT d.account_id, d.public_key FROM central_identity.sign_in_devices d
                     JOIN central_identity.accounts a ON a.id = d.account_id
                     WHERE d.id = $1 AND {WORKS}"
                ),
                vec![Uuid::from_bytes(device).into()],
            ))
            .await
            .map_err(unavailable)?;
        row.map(|row| {
            Ok(DeviceKey {
                account: *get::<Uuid>(&row, "account_id")?.as_bytes(),
                public_key: key(&row)?,
            })
        })
        .transpose()
    }

    /// The session of `device`, once its signature was checked against `known`:
    /// the account's native session, in place of the one before, as a password
    /// sign-in gives it, but with no password proven. The device is asked for
    /// again under the account's lock, so one removed meanwhile signs in no more.
    ///
    /// # Errors
    /// `Rejected` for a device that may not sign in any more; storage failure. The
    /// session before stays with either.
    pub async fn issue_device_session(
        &self,
        device: [u8; 16],
        known: &DeviceKey,
        token: &Token,
    ) -> Result<DeviceSignIn, Error> {
        let (device, account) = (Uuid::from_bytes(device), uuid(known.account));
        let tx = self.db.begin().await.map_err(unavailable)?;
        tx.query_one_raw(statement(
            "SELECT id FROM central_identity.accounts WHERE id = $1 FOR UPDATE",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id, a.vault_epoch, a.credential_revision, a.username_key,
                         a.display_name, a.tag, d.half, d.public_key
                     FROM central_identity.sign_in_devices d
                     JOIN central_identity.accounts a ON a.id = d.account_id
                     WHERE d.id = $1 AND a.id = $2 AND d.public_key = $3 AND {WORKS}"
                ),
                vec![
                    device.into(),
                    account.into(),
                    known.public_key.to_vec().into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        tx.execute_raw(statement(
            "DELETE FROM central_identity.sessions WHERE account_id = $1 AND kind = $2",
            vec![account.into(), Session::Native(token).kind().into()],
        ))
        .await
        .map_err(unavailable)?;
        let made = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.sessions
                 (digest, account_id, credential_revision, kind, device, created_at, proven_at,
                  expires_at)
                 SELECT $1, $2, $3, $4, $5, t, timestamptz '1970-01-01 00:00:00+00',
                     t + interval '30 minutes'
                 FROM (SELECT pg_catalog.clock_timestamp() AS t) clock
                 RETURNING floor(extract(epoch FROM expires_at))::bigint AS expires_at",
                vec![
                    Session::Native(token).digest().to_vec().into(),
                    account.into(),
                    get::<i64>(&row, "credential_revision")?.into(),
                    Session::Native(token).kind().into(),
                    device.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        self.signed_in(&tx, account, super::SessionOf::Native, None)
            .await?;
        for noted in [
            (
                "UPDATE central_identity.sign_in_devices
                 SET last_used_at = pg_catalog.clock_timestamp() WHERE id = $1",
                device,
            ),
            (
                "UPDATE central_identity.accounts
                 SET last_sign_in_at = pg_catalog.clock_timestamp() WHERE id = $1",
                account,
            ),
        ] {
            tx.execute_raw(statement(noted.0, vec![noted.1.into()]))
                .await
                .map_err(unavailable)?;
        }
        tx.commit().await.map_err(unavailable)?;
        let (display_name, tag) = super::profiles::columns(&row)?;
        Ok(DeviceSignIn {
            identity: identity(&row)?,
            username: get(&row, "username_key")?,
            display_name,
            tag,
            half: get(&row, "half")?,
            public_key: key(&row)?,
            expires_at: get(&made, "expires_at")?,
        })
    }

    /// The devices of the account behind `session` that may sign in, the newest
    /// first.
    ///
    /// # Errors
    /// `Rejected` without a live session; storage failure.
    pub async fn owner_devices(&self, session: Session<'_>) -> Result<Vec<DeviceInfo>, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (account, _) = owner(&tx, session, false).await?;
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT d.id, d.label, d.platform,
                         floor(extract(epoch FROM d.created_at))::bigint AS added_at,
                         floor(extract(epoch FROM d.last_used_at))::bigint AS last_used_at
                     FROM central_identity.sign_in_devices d
                     JOIN central_identity.accounts a ON a.id = d.account_id
                     WHERE d.account_id = $1 AND {WORKS} ORDER BY d.id DESC LIMIT $2"
                ),
                vec![account.into(), PER_ACCOUNT_ROWS.into()],
            ))
            .await
            .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        rows.iter()
            .map(|row| {
                Ok(DeviceInfo {
                    id: *get::<Uuid>(row, "id")?.as_bytes(),
                    label: get(row, "label")?,
                    platform: DevicePlatform::read(&get::<String>(row, "platform")?),
                    added_at: get(row, "added_at")?,
                    last_used_at: get(row, "last_used_at")?,
                })
            })
            .collect()
    }

    /// Remove `device` of the account behind `session`, or every one with none
    /// named, and with it the session it made and that session's `sid`s. One that
    /// is not there changes nothing. Answers the account.
    ///
    /// # Errors
    /// `Rejected` without a live session; storage failure.
    pub async fn remove_devices(
        &self,
        session: Session<'_>,
        device: Option<[u8; 16]>,
    ) -> Result<[u8; 16], Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let account = super::objects::locked_owner(&tx, session, false).await?;
        // Of this kind too: the lock above takes a session by its digest alone.
        owner(&tx, session, false).await?;
        match device {
            Some(device) => {
                tx.execute_raw(statement(
                    "DELETE FROM central_identity.sign_in_devices
                     WHERE account_id = $1 AND id = $2",
                    vec![account.into(), Uuid::from_bytes(device).into()],
                ))
                .await
                .map_err(unavailable)?;
            }
            None => {
                forget(&tx, account).await?;
            }
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(*account.as_bytes())
    }
}

fn key(row: &QueryResult) -> Result<[u8; 32], Error> {
    get::<Vec<u8>>(row, "public_key")?
        .try_into()
        .map_err(unavailable)
}

/// Remove every device of `account`, whose row the caller has locked. Answers how
/// many there were.
pub(super) async fn forget(tx: &DatabaseTransaction, account: Uuid) -> Result<u64, Error> {
    Ok(tx
        .execute_raw(statement(
            "DELETE FROM central_identity.sign_in_devices WHERE account_id = $1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .rows_affected())
}

/// The operator's sweep, in its transaction: the devices that sign in no more,
/// unused for [`UNUSED_DAYS`] or older than their account's password. An
/// account somebody is signing in to now is left for the next one, so this waits
/// for nobody while it holds the streams. Answers how many went.
pub(super) async fn sweep(tx: &DatabaseTransaction) -> Result<u64, Error> {
    Ok(tx
        .execute_raw(statement(
            &format!(
                "DELETE FROM central_identity.sign_in_devices WHERE id IN (
                     SELECT d.id FROM central_identity.sign_in_devices d
                     JOIN central_identity.accounts a ON a.id = d.account_id
                     WHERE NOT ({WORKS}) ORDER BY a.id FOR UPDATE OF a SKIP LOCKED)"
            ),
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .rows_affected())
}
