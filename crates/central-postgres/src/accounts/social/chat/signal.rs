//! Who may signal whom about a call, and with which devices
//! (`docs/accounts/calls.md`). Nothing is written: a signal is checked as a
//! message is and handed back to be passed on.
use super::{
    super::super::{AccountStore, Token, media},
    DEVICE_COLUMNS, Error, Session, Uuid, account_tag, by_tag, decode, person, public, rejected,
    statement, unavailable,
};
use central_api::{
    call::{KIND, Signal},
    chat::{MAX_DEVICES, Sealed},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, TransactionTrait};
use std::collections::BTreeSet;

/// How far the sender's clock may be off.
const CLOCK: u64 = 600_000;

/// A signal that may be passed on.
pub struct CallSignal {
    /// The sender's account.
    pub from: [u8; 16],
    /// The friend's.
    pub to: [u8; 16],
    /// One for each of the friend's devices it names.
    pub signals: Vec<(String, Signal)>,
}

impl AccountStore {
    /// Checks a signal for a friend: the session, the friendship, both block
    /// lists, the signature of a current device and every device it is for.
    ///
    /// # Errors
    /// `Rejected` for a signal that may not be passed on, `Conflict` if it
    /// names a device the friend no longer has; storage failure.
    pub async fn call_signal(
        &self,
        token: &Token,
        conv: &str,
        sealed: Sealed,
    ) -> Result<CallSignal, Error> {
        let parsed = super::send::Parsed::read(conv, &sealed, KIND)?;
        if sealed.wraps.is_empty() || sealed.wraps.len() > MAX_DEVICES {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (me, own, peer) = pair(&tx, token, conv).await?;
        let header = parsed.header();
        if header.from != own || header.ts.abs_diff(clock(&tx).await?) > CLOCK {
            return Err(Error::Rejected);
        }
        super::send::proven(&tx, me, &own, &parsed).await?;
        let sender = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.tag, a.display_name, {DEVICE_COLUMNS}
                     FROM central_identity.accounts a
                     JOIN central_identity.chat_devices d ON d.account_id = a.id
                     WHERE a.id = $1 AND d.fingerprint = $2"
                ),
                vec![me.into(), header.dev.clone().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let (sender, device) = (person(&sender)?, public(&sender)?);
        let theirs = devices(&tx, peer).await?;
        let mut named = BTreeSet::new();
        let mut signals = Vec::new();
        for wrap in &sealed.wraps {
            decode::<48>(&wrap.k)?;
            if !named.insert(&wrap.device) {
                return Err(Error::Rejected);
            }
            if !theirs.contains(&wrap.device) {
                return Err(Error::Conflict);
            }
            let sealed = Sealed {
                wraps: vec![wrap.clone()],
                ..sealed.clone()
            };
            let signal = Signal {
                seq: 0,
                sender: sender.clone(),
                device: device.clone(),
                sealed,
            };
            signals.push((wrap.device.clone(), signal));
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(CallSignal {
            from: me.into_bytes(),
            to: peer.into_bytes(),
            signals,
        })
    }

    /// The session's account and the friend it may call in this conversation:
    /// checked as for a signal.
    ///
    /// # Errors
    /// `Rejected` if it may not; storage failure.
    pub async fn call_pair(&self, token: &Token, conv: &str) -> Result<[[u8; 16]; 2], Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (me, _, peer) = pair(&tx, token, conv).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok([me.into_bytes(), peer.into_bytes()])
    }

    /// Whether the session's account has this device now.
    ///
    /// # Errors
    /// `Rejected` if it has not, or for a session that does not stand;
    /// storage failure.
    pub async fn call_device(&self, token: &Token, device: &str) -> Result<(), Error> {
        let me = super::super::caller(&self.db, Session::Native(token), false).await?;
        if devices(&self.db, me).await?.contains(device) {
            Ok(())
        } else {
            Err(Error::Rejected)
        }
    }
}

/// The session's account with its tag, and the friend of this conversation: the
/// session stands, and the two may call each other.
async fn pair(
    tx: &DatabaseTransaction,
    token: &Token,
    conv: &str,
) -> Result<(Uuid, String, Uuid), Error> {
    let me = media::standing(tx, token).await?;
    let own = account_tag(tx, me).await?;
    let peer: Uuid = by_tag(tx, super::send::partner(conv, &own)?)
        .await?
        .ok_or(Error::Rejected)?
        .try_get("", "id")
        .map_err(unavailable)?;
    super::send::authorize(tx, me, peer).await?;
    Ok((me, own, peer))
}

async fn devices(db: &impl ConnectionTrait, account: Uuid) -> Result<BTreeSet<String>, Error> {
    db.query_all_raw(statement(
        "SELECT d.fingerprint FROM central_identity.chat_devices d
         JOIN central_identity.accounts a ON a.id = d.account_id
         WHERE d.account_id = $1 AND d.vault_epoch = a.vault_epoch",
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| row.try_get("", "fingerprint").map_err(unavailable))
    .collect()
}

async fn clock(db: &impl ConnectionTrait) -> Result<u64, Error> {
    let at: i64 = db
        .query_one_raw(statement(
            "SELECT floor(extract(epoch FROM pg_catalog.clock_timestamp()) * 1000)::bigint AS at",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?
        .try_get("", "at")
        .map_err(unavailable)?;
    u64::try_from(at).map_err(rejected)
}
