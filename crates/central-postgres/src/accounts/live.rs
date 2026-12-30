//! What the native push socket (`GET /v1/ws`, `docs/website/push-socket.md`) asks of the
//! store: which of the sessions it serves still stand, who an account's
//! friends are, and how the account chose to be shown. Only that choice is
//! written; whether an account is online, or what it does, is never stored.
use super::{AccountStore, Error, Session, statement, uuid};
use central_api::{presence::Choice, social::MAX_CONTACTS};
use sea_orm::{ConnectionTrait, QueryResult, prelude::Uuid};
use std::collections::BTreeSet;

/// The most session digests one check names: more than the push sockets one
/// listener holds at once (`central-http`'s `SOCKETS`), so the periodic check
/// of all of them is one statement.
pub const LIVE_CHECK: usize = 1_024;

impl AccountStore {
    /// Of `digests`, the sessions that stand now: not ended or replaced, not
    /// expired, and of an account whose credential is the one they were issued
    /// under. Exactly what `SessionStatus` asks ([`Self::session_status`]),
    /// which the client's own check reads, so a socket is never told its
    /// session ended while that check would still find it. One statement
    /// however many are named; a digest that is nobody's is simply absent (a
    /// browser session is stored under a digest of its own domain).
    ///
    /// # Errors
    /// `Rejected` for more than [`LIVE_CHECK`] digests; storage failure, which
    /// never reads as an ended session.
    pub async fn live_sessions(&self, digests: &[[u8; 32]]) -> Result<BTreeSet<[u8; 32]>, Error> {
        if digests.is_empty() {
            return Ok(BTreeSet::new());
        }
        if digests.len() > LIVE_CHECK {
            return Err(Error::Rejected);
        }
        let named: Vec<Vec<u8>> = digests.iter().map(|digest| digest.to_vec()).collect();
        let rows = self
            .db
            .query_all_raw(statement(
                "SELECT s.digest FROM central_identity.accounts a
                 JOIN central_identity.sessions s
                 ON s.account_id = a.id AND s.credential_revision = a.credential_revision
                 WHERE s.digest = ANY($1) AND s.expires_at > pg_catalog.clock_timestamp()",
                vec![named.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        rows.iter()
            .map(|row| {
                let digest: Vec<u8> = row.try_get("", "digest").map_err(|_| Error::Unavailable)?;
                digest.try_into().map_err(|_| Error::Unavailable)
            })
            .collect()
    }

    /// The accounts `account` is friends with: the accepted contacts, either
    /// side having asked. A block removes the contact, so a blocked account is
    /// never among them. At most [`MAX_CONTACTS`], which every acceptance checks.
    ///
    /// # Errors
    /// Storage failure, or more rows than an account can hold, which never
    /// reads as no friends.
    pub async fn live_friends(&self, account: [u8; 16]) -> Result<Vec<[u8; 16]>, Error> {
        let rows = self
            .db
            .query_all_raw(statement(
                "SELECT CASE WHEN low = $1 THEN high ELSE low END AS other
                 FROM central_identity.social_contacts
                 WHERE accepted AND (low = $1 OR high = $1) LIMIT $2",
                vec![uuid(account).into(), limit()?.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        if rows.len() > MAX_CONTACTS {
            return Err(Error::Unavailable);
        }
        rows.iter()
            .map(|row| {
                let other: Uuid = row.try_get("", "other").map_err(|_| Error::Unavailable)?;
                Ok(other.into_bytes())
            })
            .collect()
    }
}

/// The row's stored `presence`: a value the column's check does not allow is
/// a store that cannot be read, never a default.
pub(super) fn choice(row: &QueryResult) -> Result<Choice, Error> {
    let stored: String = row
        .try_get("", "presence")
        .map_err(|_| Error::Unavailable)?;
    Choice::named(&stored).ok_or(Error::Unavailable)
}

impl AccountStore {
    /// Store how the account behind `session` is shown to its friends, on
    /// either listener. Returns the account, whose sockets and friends are
    /// told. Needs a session that stands, as every account's own write does.
    ///
    /// The session is read at once and the write owns everything it needs,
    /// so the caller can run it in a task of its own that a dropped request
    /// does not cut short (`central-identity`'s registry does).
    ///
    /// # Errors
    /// `Rejected` for a session that does not stand; storage failure.
    pub fn set_presence<'a>(
        &self,
        session: impl Into<Session<'a>>,
        choice: Choice,
    ) -> impl Future<Output = Result<[u8; 16], Error>> + Send + 'static {
        let session = session.into();
        let digest = session.digest();
        let kind = session.kind();
        let store = self.clone();
        async move {
            let row = store
                .db
                .query_one_raw(statement(
                    "UPDATE central_identity.accounts a SET presence = $3
                     FROM central_identity.sessions s
                     WHERE s.digest = $1 AND s.kind = $2 AND s.account_id = a.id
                     AND s.credential_revision = a.credential_revision AND a.credential IS NOT NULL
                     AND s.expires_at > pg_catalog.clock_timestamp()
                     RETURNING a.id",
                    vec![digest.to_vec().into(), kind.into(), choice.name().into()],
                ))
                .await
                .map_err(|_| Error::Unavailable)?
                .ok_or(Error::Rejected)?;
            let account: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
            Ok(account.into_bytes())
        }
    }

    /// Account UUID bytes bound to a live enrolled session, if any, whether
    /// or not the account has a public tag yet (an account moved from the
    /// legacy store may not).
    ///
    /// # Errors
    /// Reports unavailable storage if PostgreSQL cannot be reached.
    pub async fn session_account<'a>(
        &self,
        session: impl Into<Session<'a>>,
    ) -> Result<Option<[u8; 16]>, Error> {
        let session = session.into();
        let digest = session.digest();
        let kind = session.kind();
        let Some(row) = self
            .db
            .query_one_raw(statement(
                "SELECT a.id
                 FROM central_identity.sessions s
                 JOIN central_identity.accounts a ON a.id = s.account_id
                 WHERE s.digest = $1 AND s.kind = $2
                 AND s.credential_revision = a.credential_revision
                 AND a.credential IS NOT NULL
                 AND s.expires_at > pg_catalog.clock_timestamp()",
                vec![digest.to_vec().into(), kind.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
        else {
            return Ok(None);
        };
        let account: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
        Ok(Some(account.into_bytes()))
    }

    /// Account UUID bytes and public tag bound to a live enrolled session, if any.
    ///
    /// # Errors
    /// Reports unavailable storage if PostgreSQL cannot be reached.
    pub async fn session_account_tag<'a>(
        &self,
        session: impl Into<Session<'a>>,
    ) -> Result<Option<([u8; 16], u32)>, Error> {
        let session = session.into();
        let digest = session.digest();
        let kind = session.kind();
        let Some(row) = self
            .db
            .query_one_raw(statement(
                "SELECT a.id, a.tag
                 FROM central_identity.sessions s
                 JOIN central_identity.accounts a ON a.id = s.account_id
                 WHERE s.digest = $1 AND s.kind = $2
                 AND s.credential_revision = a.credential_revision
                 AND a.credential IS NOT NULL AND a.tag IS NOT NULL
                 AND s.expires_at > pg_catalog.clock_timestamp()",
                vec![digest.to_vec().into(), kind.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
        else {
            return Ok(None);
        };
        let account: Uuid = row.try_get("", "id").map_err(|_| Error::Unavailable)?;
        let tag: i32 = row.try_get("", "tag").map_err(|_| Error::Unavailable)?;
        let tag = u32::try_from(tag).map_err(|_| Error::Unavailable)?;
        Ok(Some((account.into_bytes(), tag)))
    }
}

/// One row more than an account can hold, so that too many show.
fn limit() -> Result<i64, Error> {
    i64::try_from(MAX_CONTACTS + 1).map_err(|_| Error::Unavailable)
}

/// What changing the social graph concerns, as the push socket addresses it:
/// the accounts whose own view changed, each named once. A socket of an
/// account that is not named hears nothing of the change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Concerns {
    /// Accounts at least one of whose devices received a delivery (`chat`).
    pub chat: BTreeSet<[u8; 16]>,
    /// Accounts whose contacts, requests, blocks, groups, invitations or own
    /// devices changed (`social`).
    pub social: BTreeSet<[u8; 16]>,
    /// Two accounts whose friendship began or ended: their friend lists are
    /// read again if they hold a socket. Never set by a request, or by a block
    /// or its lifting between accounts that were no friends.
    pub pair: Option<([u8; 16], [u8; 16])>,
    /// Mutual friendship accepted via a friend invite: `(inviter_id, inviter_tag, invitee_id, invitee_tag)`.
    pub(super) friend_accept_invite: Option<([u8; 16], u32, [u8; 16], u32)>,
}

/// Two accounts paired as `(account_id, tag)` when a friend invite is accepted.
pub type AcceptedInvitePair = (([u8; 16], u32), ([u8; 16], u32));

impl Concerns {
    pub(super) fn social_of(accounts: impl IntoIterator<Item = Uuid>) -> Self {
        Self {
            social: accounts.into_iter().map(Uuid::into_bytes).collect(),
            ..Self::default()
        }
    }

    /// Social and live-presence notifications for two accounts that became
    /// mutual friends by redeeming a friend invite.
    #[must_use]
    pub fn friend_accept_invite(inviter: ([u8; 16], u32), peer: ([u8; 16], u32)) -> Self {
        Self {
            social: BTreeSet::from([inviter.0, peer.0]),
            pair: Some((inviter.0, peer.0)),
            friend_accept_invite: Some((inviter.0, inviter.1, peer.0, peer.1)),
            ..Self::default()
        }
    }

    /// Inviter and invitee `(account_id, tag)` recorded for an accepted friend invite.
    #[must_use]
    pub const fn invite_accepted(&self) -> Option<AcceptedInvitePair> {
        match self.friend_accept_invite {
            Some((inviter, inviter_tag, peer, peer_tag)) => {
                Some(((inviter, inviter_tag), (peer, peer_tag)))
            }
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_friends_query_reads_one_row_past_the_bound() {
        assert_eq!(
            super::limit(),
            Ok(i64::try_from(central_api::social::MAX_CONTACTS).unwrap() + 1)
        );
    }
}
