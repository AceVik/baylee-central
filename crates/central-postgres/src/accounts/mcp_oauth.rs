//! Account MCP consent has one immutable scope: reading the owner's display
//! name, tag and the date their display name was set. It has no target selector.
use super::{AccountStore, Error, Session, Token, profiles, statement};
use sea_orm::{ConnectionTrait, QueryResult, TransactionTrait, Value};
use sha2::{Digest, Sha256};

/// Resource and public-client registration supplied by the service at startup.
#[derive(Clone, Copy)]
pub struct Registration<'a> {
    /// Canonical MCP endpoint.
    pub resource: &'a str,
    /// Operator-registered public client.
    pub client_id: &'a str,
    /// Exact pre-registered redirect URI.
    pub redirect_uri: &'a str,
}
impl Registration<'_> {
    fn values(self) -> Vec<Value> {
        vec![
            self.resource.into(),
            self.client_id.into(),
            self.redirect_uri.into(),
        ]
    }
}
/// Private self-read projection. Excludes user IDs, login names and credentials.
pub struct SelfView {
    /// Player's chosen name, when set.
    pub display_name: Option<String>,
    /// Global public discriminator, when assigned.
    pub tag: Option<u32>,
    /// When the player set the name, in Unix seconds.
    pub display_name_set_at: Option<i64>,
}
/// Only the operations used by this resource and its authorization server.
pub struct Grants<'a>(&'a AccountStore);
impl AccountStore {
    /// Restricted OAuth authority for the private account MCP resource.
    #[must_use]
    pub const fn mcp_grants(&self) -> Grants<'_> {
        Grants(self)
    }
}

const OWNER: &str = "JOIN central_identity.accounts a ON a.id=s.account_id
 AND a.credential_revision=s.credential_revision AND a.credential IS NOT NULL";
const LIVE: &str = "s.kind='browser' AND s.expires_at > statement_timestamp()";
const BINDING: &str = "g.resource=$1 AND g.client_id=$2 AND g.redirect_uri=$3";
const UPSERT: &str = "ON CONFLICT(session_digest,phase) DO UPDATE SET
 digest=EXCLUDED.digest, resource=EXCLUDED.resource, client_id=EXCLUDED.client_id,
 redirect_uri=EXCLUDED.redirect_uri, challenge=EXCLUDED.challenge, redeemed_proof=EXCLUDED.redeemed_proof,
 client_state=EXCLUDED.client_state, created_at=EXCLUDED.created_at, expires_at=EXCLUDED.expires_at";

enum GrantOwner<'a> {
    Browser(&'a Token),
    Code(&'a Token, &'a [u8; 32]),
}
impl Grants<'_> {
    async fn one(&self, sql: &str, values: Vec<Value>) -> Result<QueryResult, Error> {
        self.0
            .db
            .query_one_raw(statement(sql, values))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)
    }
    // Each phase transition and owner withdrawal locks the same parent first.
    // Read Committed then takes a fresh snapshot for the mutation: a withdrawal
    // racing a code exchange can never leave a newly inserted access row alive.
    async fn change(
        &self,
        sql: &str,
        values: Vec<Value>,
        owner: GrantOwner<'_>,
    ) -> Result<QueryResult, Error> {
        let tx = self.0.db.begin().await.map_err(|_| Error::Unavailable)?;
        let (lookup, bindings) = match owner {
            GrantOwner::Browser(t) => (
                "SELECT s.digest FROM central_identity.sessions s WHERE s.kind='browser' AND s.digest=$1 FOR UPDATE OF s",
                vec![Session::Browser(t).digest().to_vec().into()],
            ),
            GrantOwner::Code(t, proof) => (
                "SELECT s.digest FROM central_identity.sessions s JOIN central_identity.mcp_account_grants g ON g.session_digest=s.digest WHERE (g.phase='code' AND g.digest=$1) OR g.redeemed_proof=$2 FOR UPDATE OF s",
                vec![t.digest().to_vec().into(), proof.to_vec().into()],
            ),
        };
        tx.query_one_raw(statement(lookup, bindings))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let row = tx
            .query_one_raw(statement(sql, values))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(row)
    }
    /// Begin a five-minute consent prompt for a live password-authenticated browser.
    ///
    /// # Errors
    /// Invalid browser session or unavailable storage.
    pub async fn begin(
        &self,
        reg: Registration<'_>,
        browser: &Token,
        pending: &Token,
        challenge: [u8; 32],
        state: Option<&str>,
    ) -> Result<(), Error> {
        let mut v = reg.values();
        v.extend([
            Session::Browser(browser).digest().to_vec().into(),
            pending.digest().to_vec().into(),
            challenge.to_vec().into(),
            state.into(),
        ]);
        self.change(&format!("INSERT INTO central_identity.mcp_account_grants
            (session_digest,phase,digest,resource,client_id,redirect_uri,challenge,client_state,created_at,expires_at)
            SELECT s.digest,'pending',$5,$1,$2,$3,$6,$7,statement_timestamp(),
            least(s.expires_at,statement_timestamp()+interval '5 minutes')
            FROM central_identity.sessions s {OWNER} WHERE s.digest=$4 AND {LIVE}
            {UPSERT} RETURNING 1"),v,GrantOwner::Browser(browser)).await.map(|_|())
    }
    /// Consume the session-bound prompt. Approval creates one short-lived code.
    /// Both decisions return only the client state previously stored in this row.
    ///
    /// # Errors
    /// Missing, stale, concurrently consumed or cross-session prompt, or storage failure.
    pub async fn decide(
        &self,
        reg: Registration<'_>,
        browser: &Token,
        pending: &Token,
        code: Option<&Token>,
    ) -> Result<Option<String>, Error> {
        let mut v = reg.values();
        v.extend([
            Session::Browser(browser).digest().to_vec().into(),
            pending.digest().to_vec().into(),
        ]);
        let take=format!("DELETE FROM central_identity.mcp_account_grants g USING central_identity.sessions s {OWNER}
         WHERE {BINDING} AND s.digest=$4 AND g.session_digest=s.digest AND g.digest=$5
         AND g.phase='pending' AND g.expires_at>statement_timestamp() AND {LIVE}
         RETURNING g.session_digest,g.challenge,g.client_state,s.expires_at");
        let sql = if let Some(code) = code {
            v.push(code.digest().to_vec().into());
            format!("WITH p AS ({take}), issued AS (INSERT INTO central_identity.mcp_account_grants
            (session_digest,phase,digest,resource,client_id,redirect_uri,challenge,created_at,expires_at)
            SELECT session_digest,'code',$6,$1,$2,$3,challenge,statement_timestamp(),
            least(expires_at,statement_timestamp()+interval '1 minute') FROM p
            {UPSERT} RETURNING 1) SELECT p.client_state FROM p,issued")
        } else {
            take
        };
        self.change(&sql, v, GrantOwner::Browser(browser))
            .await?
            .try_get("", "client_state")
            .map_err(|_| Error::Unavailable)
    }
    /// Atomically redeem the code exactly once with its matching PKCE proof.
    ///
    /// # Errors
    /// Invalid registration, code or proof, stale owner or unavailable storage.
    pub async fn exchange(
        &self,
        reg: Registration<'_>,
        code: &Token,
        challenge: [u8; 32],
        access: &Token,
    ) -> Result<i64, Error> {
        // Bind a spent code to its proof without retaining either credential.
        // Replacing an access grant also replaces its marker.
        let proof: [u8; 32] = Sha256::new()
            .chain_update(b"baylee-central/mcp-code-redemption/v1\0")
            .chain_update(code.digest())
            .chain_update(challenge)
            .finalize()
            .into();
        let mut v = reg.values();
        v.extend([
            code.digest().to_vec().into(),
            challenge.to_vec().into(),
            access.digest().to_vec().into(),
            proof.to_vec().into(),
        ]);
        let row=self.change(&format!("WITH p AS (DELETE FROM central_identity.mcp_account_grants g USING central_identity.sessions s {OWNER}
         WHERE {BINDING} AND s.digest=g.session_digest AND g.phase='code' AND g.digest=$4 AND g.challenge=$5
         AND g.expires_at>statement_timestamp() AND {LIVE} RETURNING g.session_digest,s.expires_at),
         replayed AS (DELETE FROM central_identity.mcp_account_grants g WHERE {BINDING}
           AND g.phase='access' AND g.redeemed_proof=$7 AND NOT EXISTS (SELECT 1 FROM p)),
         issued AS (INSERT INTO central_identity.mcp_account_grants
         (session_digest,phase,digest,resource,client_id,redirect_uri,redeemed_proof,created_at,expires_at)
         SELECT session_digest,'access',$6,$1,$2,$3,$7,statement_timestamp(),
         least(expires_at,statement_timestamp()+interval '10 minutes') FROM p
         {UPSERT} RETURNING floor(extract(epoch FROM expires_at-created_at))::bigint AS seconds)
         SELECT (SELECT seconds FROM issued) AS seconds"),v,GrantOwner::Code(code, &proof)).await?;
        row.try_get::<Option<i64>>("", "seconds")
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)
    }
    /// Resolve only the account behind the live grant and its current parent.
    ///
    /// # Errors
    /// Unknown, stale or wrong-audience token, or unavailable storage.
    pub async fn read(&self, reg: Registration<'_>, access: &Token) -> Result<SelfView, Error> {
        let mut v = reg.values();
        v.push(access.digest().to_vec().into());
        let row=self.one(&format!("SELECT a.display_name,a.tag,floor(extract(epoch FROM a.display_name_at))::bigint AS set_at
         FROM central_identity.mcp_account_grants g JOIN central_identity.sessions s ON s.digest=g.session_digest {OWNER}
         WHERE {BINDING} AND g.phase='access' AND g.digest=$4 AND g.expires_at>statement_timestamp() AND {LIVE}"),v).await?;
        let (display_name, tag) = profiles::columns(&row)?;
        Ok(SelfView {
            display_name,
            tag,
            display_name_set_at: row.try_get("", "set_at").map_err(|_| Error::Unavailable)?,
        })
    }
    /// Revoke a matching client's bearer, with the same result for unknown tokens.
    ///
    /// # Errors
    /// Storage unavailable.
    pub async fn revoke(&self, reg: Registration<'_>, access: &Token) -> Result<(), Error> {
        let mut v = reg.values();
        v.push(access.digest().to_vec().into());
        self.0
            .db
            .execute_raw(statement(
                &format!(
                    "DELETE FROM central_identity.mcp_account_grants g
         WHERE {BINDING} AND g.phase='access' AND g.digest=$4"
                ),
                v,
            ))
            .await
            .map(|_| ())
            .map_err(|_| Error::Unavailable)
    }
    /// Withdraw this browser's pending consent, codes and issued grant together.
    ///
    /// # Errors
    /// Invalid session or unavailable storage.
    pub async fn withdraw(&self, reg: Registration<'_>, browser: &Token) -> Result<(), Error> {
        let mut v = reg.values();
        v.push(Session::Browser(browser).digest().to_vec().into());
        self.change(&format!("WITH owner AS (SELECT s.digest FROM central_identity.sessions s {OWNER}
         WHERE s.digest=$4 AND {LIVE} FOR UPDATE OF s), removed AS (DELETE FROM central_identity.mcp_account_grants g
         USING owner WHERE g.session_digest=owner.digest AND {BINDING}) SELECT 1 FROM owner"),v,GrantOwner::Browser(browser)).await.map(|_|())
    }
}
