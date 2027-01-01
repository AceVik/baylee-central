//! Signing in from Baylee's own page (`docs/accounts/page-sign-in.md`; migration
//! 000084): the codes the website approves a page session with, the page
//! session a redeemed one gives, and the one-use tickets for sockets.
//!
//! Central keeps a code's digest, the page's public key and challenge, and the
//! sealed master key until the redeem. It never sees the seal's one-time
//! secret, the page's private key or the master key. With the page session it
//! keeps a random half of what opens the master key the page put away, sealed by
//! the service before it comes here.
use super::{
    AccountStore, Error, Identity, Session, Token, identity,
    proof::{PROVEN, fresh},
    statement, uuid,
};
use central_api::page::{IDLE_MINUTES, PageSocket, TOTAL_HOURS};
use sea_orm::{
    ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait,
    prelude::{TimeDateTimeWithTimeZone, Uuid},
};
use subtle::ConstantTimeEq;

/// How old the website's password proof may be when a code is asked for.
const PROOF_MINUTES: i32 = 10;
/// Codes one account may have open at once.
pub const PAGE_CODES_PER_ACCOUNT: i64 = 3;
/// Codes open in all, whoever started them.
pub const PAGE_CODES_IN_ALL: i64 = 1_000;
/// Socket tickets one page session may have open at once.
pub const SOCKET_TICKETS_PER_SESSION: i64 = 8;

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, column: &str) -> Result<T, Error> {
    row.try_get("", column).map_err(unavailable)
}

fn bytes<const N: usize>(row: &QueryResult, column: &str) -> Result<[u8; N], Error> {
    get::<Vec<u8>>(row, column)?.try_into().map_err(unavailable)
}

/// The gateways Baylee's own page may reach, by origin: approved and enabled,
/// official or not, in a fixed order. The page's content policy is written from
/// them (`docs/accounts/page-sign-in.md` §"Which gateways the page may reach").
///
/// # Errors
/// `Unavailable` for the database.
pub async fn page_gateways(db: &sea_orm::DatabaseConnection) -> Result<Vec<String>, Error> {
    db.query_all_raw(statement(
        "SELECT g.origin FROM central_identity.gateways g
         JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id AND p.enabled
         WHERE g.deleted_at IS NULL ORDER BY g.origin COLLATE \"C\"",
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| get(row, "origin"))
    .collect()
}

/// What an approval is checked against.
pub struct PageApproval {
    /// The account's key check.
    pub key_check: [u8; 32],
    /// The page's X25519 public key.
    pub public_key: [u8; 32],
    /// SHA-256 of the page's verifier.
    pub challenge: [u8; 32],
}

/// What a redeemed code gives the page.
pub struct PageRedeemed {
    /// The account at the code's epoch.
    pub identity: Identity,
    /// The account's canonical username.
    pub username: String,
    /// The display name other players see; none until the account chose one.
    pub display_name: Option<String>,
    /// The tag beside it; none until it was drawn or carried.
    pub tag: Option<u32>,
    /// The master key sealed to the page.
    pub sealed: Vec<u8>,
    /// The code's own end, which the seal is bound to.
    pub seal_until: i64,
    /// The new session's end unless renewed, in Unix seconds.
    pub expires_at: i64,
    /// The end no renewal moves, in Unix seconds.
    pub ends_at: i64,
}

impl AccountStore {
    /// Start a code for the page at `origin`, asked for by the website session
    /// `browser`, whose account must have a key check and whose password was
    /// typed in the last ten minutes: 60 seconds, at most
    /// [`PAGE_CODES_PER_ACCOUNT`] open for the account and
    /// [`PAGE_CODES_IN_ALL`] in all. Codes past their end are swept first.
    /// Returns the code's end, in Unix seconds.
    ///
    /// # Errors
    /// `Rejected` for a session that is not live or an account without a key
    /// check; `Conflict` for an older password proof; `Busy` past the caps;
    /// storage failure.
    pub async fn start_page_code(
        &self,
        browser: &Token,
        origin: &str,
        code: &Token,
        public_key: &[u8; 32],
        challenge: &[u8; 32],
    ) -> Result<i64, Error> {
        let session = Session::Browser(browser);
        // On its own, so that it waits for a redeem while it holds nothing.
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.page_codes
                 WHERE expires_at <= pg_catalog.clock_timestamp()",
                vec![],
            ))
            .await
            .map_err(unavailable)?;
        let tx = self.db.begin().await.map_err(unavailable)?;
        // The account's row serialises two starts of one account.
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id, a.vault_epoch, a.credential_revision,
                     {PROVEN} AS proven_at,
                     {} AS fresh
                 FROM central_identity.accounts a JOIN central_identity.sessions s
                     ON s.account_id = a.id AND s.credential_revision = a.credential_revision
                 WHERE s.digest = $1 AND s.kind = $2 AND a.credential IS NOT NULL
                 AND a.key_check IS NOT NULL AND s.expires_at > pg_catalog.clock_timestamp()
                 FOR UPDATE OF a",
                    fresh(PROOF_MINUTES)
                ),
                vec![session.digest().to_vec().into(), session.kind().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        if !get::<bool>(&row, "fresh")? {
            return Err(Error::Conflict);
        }
        let account: Uuid = get(&row, "id")?;
        let counts = tx
            .query_one_raw(statement(
                "SELECT count(*) FILTER (WHERE account_id = $1) AS mine, count(*) AS every
                 FROM central_identity.page_codes",
                vec![account.into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        if get::<i64>(&counts, "mine")? >= PAGE_CODES_PER_ACCOUNT
            || get::<i64>(&counts, "every")? >= PAGE_CODES_IN_ALL
        {
            return Err(Error::Busy);
        }
        let inserted = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.page_codes
                 (digest, account_id, session_digest, credential_revision, epoch, origin,
                  public_key, challenge, proven_at, created_at, expires_at)
                 SELECT $1, $2, s.digest, $4, $5, $6, $7, $8, $9, t, t + interval '60 seconds'
                 FROM central_identity.sessions s,
                      (SELECT pg_catalog.clock_timestamp() AS t) clock
                 WHERE s.digest = $3 AND s.kind = 'browser'
                 RETURNING floor(extract(epoch FROM expires_at))::bigint AS expires_at",
                vec![
                    code.digest().to_vec().into(),
                    account.into(),
                    session.digest().to_vec().into(),
                    get::<i64>(&row, "credential_revision")?.into(),
                    get::<i64>(&row, "vault_epoch")?.into(),
                    origin.into(),
                    public_key.to_vec().into(),
                    challenge.to_vec().into(),
                    get::<TimeDateTimeWithTimeZone>(&row, "proven_at")?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let expires_at = get(&inserted, "expires_at")?;
        tx.commit().await.map_err(unavailable)?;
        Ok(expires_at)
    }

    /// What an approval of this code is checked against: the account's key
    /// check at the code's epoch, and what the page sent. Only for the website
    /// session that started it, for the page at `origin`, before it was
    /// approved.
    ///
    /// # Errors
    /// `Rejected` for anything else; storage failure.
    pub async fn page_code_for_approval(
        &self,
        browser: &Token,
        origin: &str,
        code: &Token,
    ) -> Result<PageApproval, Error> {
        let session = Session::Browser(browser);
        let row = self
            .db
            .query_one_raw(statement(
                "SELECT a.key_check, c.public_key, c.challenge
                 FROM central_identity.page_codes c
                 JOIN central_identity.sessions s ON s.digest = c.session_digest
                 JOIN central_identity.accounts a ON a.id = c.account_id
                     AND a.vault_epoch = c.epoch AND a.credential_revision = c.credential_revision
                     AND a.credential_revision = s.credential_revision
                 WHERE c.digest = $1 AND s.digest = $2 AND s.kind = 'browser' AND c.origin = $3
                 AND s.expires_at > pg_catalog.clock_timestamp()
                 AND c.expires_at > pg_catalog.clock_timestamp()
                 AND c.sealed IS NULL AND a.credential IS NOT NULL AND a.key_check IS NOT NULL",
                vec![
                    code.digest().to_vec().into(),
                    session.digest().to_vec().into(),
                    origin.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        Ok(PageApproval {
            key_check: bytes(&row, "key_check")?,
            public_key: bytes(&row, "public_key")?,
            challenge: bytes(&row, "challenge")?,
        })
    }

    /// Store the sealed master key of a code whose approval was checked, under
    /// the same conditions as [`Self::page_code_for_approval`]; a second
    /// approval finds nothing to approve. With `sign_out` the website session
    /// ends with it, as [`Self::logout`] ends one, and this code alone outlives
    /// it: all of it or nothing.
    ///
    /// # Errors
    /// `Rejected` when the code is no longer approvable; storage failure.
    pub async fn approve_page_code(
        &self,
        browser: &Token,
        origin: &str,
        code: &Token,
        sealed: &[u8],
        sign_out: bool,
    ) -> Result<(), Error> {
        let session = Session::Browser(browser);
        let digest = session.digest().to_vec();
        let tx = self.db.begin().await.map_err(unavailable)?;
        // The account and its session before the code, as everything that ends
        // one takes them.
        for parent in [
            "SELECT 1 FROM central_identity.accounts WHERE id = (SELECT account_id
                 FROM central_identity.sessions WHERE digest = $1) FOR UPDATE",
            "SELECT 1 FROM central_identity.sessions WHERE digest = $1 FOR UPDATE",
        ] {
            tx.execute_raw(statement(parent, vec![digest.clone().into()]))
                .await
                .map_err(unavailable)?;
        }
        tx.query_one_raw(statement(
            "UPDATE central_identity.page_codes c SET sealed = $4,
                     session_digest = CASE WHEN $5 THEN NULL ELSE c.session_digest END
                 FROM central_identity.sessions s, central_identity.accounts a
                 WHERE c.digest = $1 AND s.digest = $2 AND s.kind = 'browser' AND c.origin = $3
                 AND c.session_digest = s.digest AND s.expires_at > pg_catalog.clock_timestamp()
                 AND a.id = c.account_id AND a.vault_epoch = c.epoch
                 AND a.credential_revision = c.credential_revision
                 AND a.credential_revision = s.credential_revision AND a.credential IS NOT NULL
                 AND c.sealed IS NULL AND c.expires_at > pg_catalog.clock_timestamp()
                 RETURNING c.digest",
            vec![
                code.digest().to_vec().into(),
                digest.clone().into(),
                origin.into(),
                sealed.to_vec().into(),
                sign_out.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
        if sign_out {
            super::web_play::signed_out(&tx, &digest).await?;
            super::sessions::delete_session_tx(&tx, &digest).await?;
        }
        tx.commit().await.map_err(unavailable)
    }

    /// End a code at once; idempotent, and only the website session that
    /// started it can.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn cancel_page_code(&self, browser: &Token, code: &Token) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.page_codes
                 WHERE digest = $1 AND session_digest = $2",
                vec![
                    code.digest().to_vec().into(),
                    Session::Browser(browser).digest().to_vec().into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    /// Redeem an approved code for the page at `origin`: the code is deleted
    /// whatever the redeem finds (not approved yet, a wrong verifier or none
    /// that could be one, another origin, an account at another epoch or
    /// credential, a website session no longer alive), and with everything right
    /// the page session is made, replacing the account's page session and no
    /// other. Its end counts from the password on the website, never from now.
    /// `half` is kept with it for as long as it lives ([`Self::page_half`]).
    /// Only a storage failure leaves the code as it was.
    ///
    /// # Errors
    /// `Rejected` for all of these alike; storage failure.
    pub async fn redeem_page_code(
        &self,
        code: &Token,
        origin: &str,
        challenge: Option<&[u8; 32]>,
        page: &Token,
        half: &[u8],
    ) -> Result<PageRedeemed, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        // Whose it is, read without a lock: it never changes, and the account and
        // its website session are locked before the code, as everything that ends
        // one does (a new password, a sign-out), so none waits on another in a
        // circle.
        let named = tx
            .query_one_raw(statement(
                "SELECT account_id FROM central_identity.page_codes WHERE digest = $1",
                vec![code.digest().to_vec().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        for parent in [
            "SELECT 1 FROM central_identity.accounts WHERE id = $1 FOR UPDATE",
            // The one website session an account has; its digest may be rotating.
            "SELECT 1 FROM central_identity.sessions
             WHERE account_id = $1 AND kind = 'browser' FOR SHARE",
        ] {
            tx.execute_raw(statement(
                parent,
                vec![get::<Uuid>(&named, "account_id")?.into()],
            ))
            .await
            .map_err(unavailable)?;
        }
        let spent = tx
            .query_one_raw(statement(
                "DELETE FROM central_identity.page_codes c WHERE c.digest = $1
                 RETURNING c.account_id, c.epoch, c.credential_revision, c.origin, c.challenge,
                     c.sealed, c.proven_at,
                     floor(extract(epoch FROM c.expires_at))::bigint AS seal_until,
                     c.expires_at > pg_catalog.clock_timestamp() AS live,
                     (c.session_digest IS NULL OR EXISTS (
                         SELECT 1 FROM central_identity.sessions s
                         WHERE s.digest = c.session_digest AND s.kind = 'browser'
                         AND COALESCE(s.refresh_expires_at, s.expires_at)
                             > pg_catalog.clock_timestamp())) AS approved_by_live",
                vec![code.digest().to_vec().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let stored = bytes::<32>(&spent, "challenge")?;
        let right = challenge.is_some_and(|sent| bool::from(stored.ct_eq(sent)))
            & (get::<String>(&spent, "origin")? == origin)
            & get::<bool>(&spent, "live")?
            & get::<bool>(&spent, "approved_by_live")?;
        let sealed: Option<Vec<u8>> = get(&spent, "sealed")?;
        let redeemed = match sealed.filter(|_| right) {
            Some(sealed) => {
                // In a savepoint: a refusal undoes the session's issue, never
                // the code's deletion.
                let issue = tx.begin().await.map_err(unavailable)?;
                match page_session(&issue, &spent, sealed, page, half).await {
                    Ok(redeemed) => {
                        self.signed_in(
                            &issue,
                            get(&spent, "account_id")?,
                            super::SessionOf::Page,
                            None,
                        )
                        .await?;
                        issue.commit().await.map_err(unavailable)?;
                        Ok(redeemed)
                    }
                    Err(Error::Rejected) => {
                        issue.rollback().await.map_err(unavailable)?;
                        Err(Error::Rejected)
                    }
                    Err(error) => return Err(error),
                }
            }
            None => Err(Error::Rejected),
        };
        tx.commit().await.map_err(unavailable)?;
        redeemed
    }

    /// The half kept with the live page session `page`, as it was given to
    /// [`Self::redeem_page_code`].
    ///
    /// # Errors
    /// `Rejected` without a live page session; storage failure.
    pub async fn page_half(&self, page: &Token) -> Result<Vec<u8>, Error> {
        let row = self
            .db
            .query_one_raw(statement(
                "SELECT s.page_half FROM central_identity.sessions s
                 JOIN central_identity.accounts a
                     ON a.id = s.account_id AND a.credential_revision = s.credential_revision
                 WHERE s.digest = $1 AND s.kind = 'page' AND a.credential IS NOT NULL
                 AND s.expires_at > pg_catalog.clock_timestamp()",
                vec![Session::Page(page).digest().to_vec().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        get(&row, "page_half")
    }

    /// Give the live page session `page` a ticket for one `socket` at
    /// `origin`: 30 seconds, one use, at most [`SOCKET_TICKETS_PER_SESSION`]
    /// open. Tickets past their end are swept first. Returns the ticket's end,
    /// in Unix seconds.
    ///
    /// # Errors
    /// `Rejected` without a live page session; `Busy` past the cap; storage.
    pub async fn issue_socket_ticket(
        &self,
        page: &Token,
        socket: PageSocket,
        origin: &str,
        ticket: &Token,
    ) -> Result<i64, Error> {
        let digest = Session::Page(page).digest().to_vec();
        // On its own, holding nothing while it waits for a redeem.
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.socket_tickets
                 WHERE expires_at <= pg_catalog.clock_timestamp()",
                vec![],
            ))
            .await
            .map_err(unavailable)?;
        let tx = self.db.begin().await.map_err(unavailable)?;
        tx.query_one_raw(statement(
            "SELECT s.digest FROM central_identity.sessions s JOIN central_identity.accounts a
                 ON a.id = s.account_id AND a.credential_revision = s.credential_revision
             WHERE s.digest = $1 AND s.kind = 'page' AND a.credential IS NOT NULL
             AND s.expires_at > pg_catalog.clock_timestamp() FOR UPDATE OF s",
            vec![digest.clone().into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
        let row = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.socket_tickets
                 (digest, session_digest, socket, origin, created_at, expires_at)
                 SELECT $1, $2, $3, $4, t, t + interval '30 seconds'
                 FROM (SELECT pg_catalog.clock_timestamp() AS t) clock
                 WHERE (SELECT count(*) FROM central_identity.socket_tickets
                     WHERE session_digest = $2) < $5
                 RETURNING floor(extract(epoch FROM expires_at))::bigint AS expires_at",
                vec![
                    ticket.digest().to_vec().into(),
                    digest.into(),
                    socket.as_str().into(),
                    origin.into(),
                    SOCKET_TICKETS_PER_SESSION.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Busy)?;
        let expires_at = get(&row, "expires_at")?;
        tx.commit().await.map_err(unavailable)?;
        Ok(expires_at)
    }

    /// Spend a socket ticket and name the live page session it belongs to, by
    /// its digest. The ticket is gone whatever this finds: one for another
    /// socket or origin opens nothing and cannot be tried again.
    ///
    /// # Errors
    /// `Rejected` for an unknown, spent, ended or misdirected ticket and for a
    /// session no longer live; storage failure.
    pub async fn redeem_socket_ticket(
        &self,
        ticket: &Token,
        socket: PageSocket,
        origin: &str,
    ) -> Result<[u8; 32], Error> {
        let spent = self
            .db
            .query_one_raw(statement(
                "DELETE FROM central_identity.socket_tickets t WHERE t.digest = $1
                 RETURNING t.session_digest,
                     t.socket = $2 AND t.origin = $3
                     AND t.expires_at > pg_catalog.clock_timestamp()
                     AND EXISTS (SELECT 1 FROM central_identity.sessions s
                         JOIN central_identity.accounts a ON a.id = s.account_id
                             AND a.credential_revision = s.credential_revision
                         WHERE s.digest = t.session_digest AND s.kind = 'page'
                         AND a.credential IS NOT NULL
                         AND s.expires_at > pg_catalog.clock_timestamp()) AS opens",
                vec![
                    ticket.digest().to_vec().into(),
                    socket.as_str().into(),
                    origin.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        if get(&spent, "opens")? {
            bytes(&spent, "session_digest")
        } else {
            Err(Error::Rejected)
        }
    }

    /// Exchange a ticket for the Tower service at `origin` for an ordinary
    /// Tower token of its session ([`Self::issue_tower_access`]).
    ///
    /// # Errors
    /// As [`Self::redeem_socket_ticket`] and [`Self::issue_tower_access`].
    pub async fn redeem_tower_ticket(
        &self,
        ticket: &Token,
        origin: &str,
        fresh: &Token,
    ) -> Result<i64, Error> {
        let session = self
            .redeem_socket_ticket(ticket, PageSocket::Tower, origin)
            .await?;
        self.issue_tower_access_to(session, origin, fresh).await
    }
}

/// Delete the codes of `account`, whose row and sessions the caller holds, that would
/// still open a page session: one that was approved may stand without the website
/// session that approved it. Returns how many went.
pub(super) async fn forget_codes(tx: &DatabaseTransaction, account: Uuid) -> Result<u64, Error> {
    let gone = tx
        .execute_raw(statement(
            "DELETE FROM central_identity.page_codes WHERE account_id = $1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
    Ok(gone.rows_affected())
}

/// Delete the page sessions that ran out, each with its half, and the codes and
/// tickets past their end (the operator's daily sweep), in its transaction.
/// Returns how many sessions went.
pub(super) async fn sweep(tx: &DatabaseTransaction) -> Result<u64, Error> {
    for ended in ["page_codes", "socket_tickets"] {
        tx.execute_raw(statement(
            &format!("DELETE FROM central_identity.{ended} WHERE expires_at <= pg_catalog.now()"),
            vec![],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(tx
        .execute_raw(statement(
            "DELETE FROM central_identity.sessions
             WHERE kind = 'page' AND expires_at <= pg_catalog.now()",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .rows_affected())
}

/// The page session a redeemed code gives, with at least a minute of its hours
/// left.
async fn page_session(
    tx: &DatabaseTransaction,
    code: &QueryResult,
    sealed: Vec<u8>,
    page: &Token,
    half: &[u8],
) -> Result<PageRedeemed, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT id, vault_epoch, username_key, display_name, tag, credential_revision
             FROM central_identity.accounts
             WHERE id = $1 AND vault_epoch = $2 AND credential_revision = $3
             AND credential IS NOT NULL FOR UPDATE",
            vec![
                get::<Uuid>(code, "account_id")?.into(),
                get::<i64>(code, "epoch")?.into(),
                get::<i64>(code, "credential_revision")?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let identity = identity(&row)?;
    tx.execute_raw(statement(
        "DELETE FROM central_identity.sessions WHERE account_id = $1 AND kind = 'page'",
        vec![uuid(identity.account).into()],
    ))
    .await
    .map_err(unavailable)?;
    let inserted = tx
        .query_one_raw(statement(
            "INSERT INTO central_identity.sessions
             (digest, account_id, credential_revision, kind, created_at, proven_at,
              expires_at, absolute_expires_at, page_half)
             SELECT $1, $2, $3, 'page', t, p,
                    LEAST(t + pg_catalog.make_interval(mins => $5), e), e, $7
             FROM (SELECT pg_catalog.clock_timestamp() AS t, $4::timestamptz AS p,
                       $4::timestamptz + pg_catalog.make_interval(hours => $6) AS e) clock
             WHERE e > t + interval '1 minute'
             RETURNING floor(extract(epoch FROM expires_at))::bigint AS expires_at,
                 floor(extract(epoch FROM absolute_expires_at))::bigint AS ends_at",
            vec![
                Session::Page(page).digest().to_vec().into(),
                uuid(identity.account).into(),
                get::<i64>(&row, "credential_revision")?.into(),
                get::<TimeDateTimeWithTimeZone>(code, "proven_at")?.into(),
                IDLE_MINUTES.into(),
                TOTAL_HOURS.into(),
                half.to_vec().into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let (display_name, tag) = super::profiles::columns(&row)?;
    Ok(PageRedeemed {
        identity,
        username: get(&row, "username_key")?,
        display_name,
        tag,
        sealed,
        seal_until: get(code, "seal_until")?,
        expires_at: get(&inserted, "expires_at")?,
        ends_at: get(&inserted, "ends_at")?,
    })
}
