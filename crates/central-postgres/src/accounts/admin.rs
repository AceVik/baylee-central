//! Central administration (`docs/administration.md`, migration 000012): an
//! administrator's reads and changes, each checking the role in the statement
//! or transaction that acts, and the operator's appointment and sweep. The
//! queries name their columns and never read a credential, a wrapper or a
//! document.
use super::tokens::{LIVE_TOKEN, STATE, TOKEN_COLUMNS, metadata, state, token_info};
use super::{
    AccountStore, Error, Session, Token, live::Concerns, proof::fresh, statement, username, uuid,
};
use central_api::admin::client::{Change, SignIn};
use central_api::admin::{
    ACCOUNT_LIST, AccountQuery, AccountState, AdminAccount, AdminGateway, AuditEvent, NamedAccount,
    NamedGateway, OwnedGateway, PAGE, RankedHosting, TokenEvent,
};
use central_api::gateway::GatewayState;
use central_api::owner::TokenInfo;
use central_api::profile::valid_tag;
use central_api::reports::NamedToken;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, QueryResult, TransactionTrait, Value, prelude::Uuid,
};
use std::collections::BTreeMap;

/// The closed list of audited actions. Each is `subject.verb`, as the
/// schema's CHECK requires; later steps add theirs here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// An account was given the administrator role.
    AdminGranted,
    /// An administrator changed their own Telegram settings.
    TelegramChanged,
    /// A one-time code was redeemed.
    TelegramLinked,
    /// Telegram ended delivery.
    TelegramRemoved,
    /// An account's administrator role was removed.
    AdminRemoved,
    /// A reset code was made for an account.
    ResetIssued,
    /// The operator erased an account by its id (`--erase-accounts-stdin`);
    /// the event names no account.
    AccountErased,
    /// An account was given another tag; the detail holds both.
    TagChanged,
    /// A gateway was approved, or enabled again.
    GatewayApproved,
    /// A gateway was disabled.
    GatewayDisabled,
    /// A gateway was explicitly trusted to host ranked matches.
    RankedVerified,
    /// A gateway's ranked hosting authority was withdrawn.
    RankedRevoked,
    /// A gateway token was revoked by an administrator.
    GatewayTokenRevoked,
    /// Every session of an account was ended.
    SignedOut,
    /// An account is kept out of ranked matches for a while.
    RankedBarred,
    /// An account may play ranked matches again.
    RankedBarLifted,
    /// An administrator made a report token.
    ReportTokenCreated,
    /// An administrator revoked a report token.
    ReportTokenRevoked,
    /// An administrator closed registration.
    RegistrationClosed,
    /// An administrator opened registration again.
    RegistrationOpened,
    /// An administrator kept a reported profile picture.
    PictureKept,
    /// An administrator removed a profile picture; the detail holds the
    /// reason code.
    PictureRemoved,
    /// An administrator blocked an account's picture uploads.
    PictureBlocked,
    /// An administrator lifted an account's upload block.
    PictureUnblocked,
    /// An administrator created an AI player (`docs/play/ai-players.md`).
    AiCreated,
    /// An administrator removed an AI player before its first match.
    AiRemoved,
    /// An AI player was switched on.
    AiEnabled,
    /// An AI player was switched off.
    AiDisabled,
    /// An AI player's label, name or caps changed.
    AiChanged,
    /// An administrator set an AI player's rating by hand; the detail holds the
    /// format and the ratings before and after.
    AiRatingSet,
    /// An AI player got another deck.
    AiDeckAdded,
    /// An AI player's deck changed, was taken back or left or joined the draw.
    AiDeckChanged,
    /// An AI player lost a deck.
    AiDeckRemoved,
    /// A language model's prompt changed; the detail holds its version.
    AiPromptChanged,
    /// What a language model may change in its decks changed.
    AiDeckRulesChanged,
    /// The models, leagues or limits of league AIs changed, or who holds a
    /// place.
    AiLeagueChanged,
    /// The settings for every AI changed; the detail holds the new numbers.
    AiSettingsChanged,
    /// An administrator made an AI runner token; the event names it by id.
    AiRunnerTokenCreated,
    /// An administrator revoked an AI runner token and ended its sessions.
    AiRunnerTokenRevoked,
    /// Central signed an administrator's order for the official gateway; the detail holds
    /// the order and its value, never the account it is about. Whether the gateway carried
    /// it out is in the gateway's own audit.
    OrderSigned,
    /// The assistant's settings changed; the detail holds the numbers, the
    /// switches, the kind, the host and what became of the key, never the key.
    AssistantSettingsChanged,
    /// Saved search or personal report mark.
    ReportViewChanged,
    /// An administrator changed a display name.
    Renamed,
    /// Access suspended.
    Suspended,
    /// Access restored.
    Reinstated,
    /// New service notice.
    Announced,
    /// Service notice withdrawn.
    Recalled,
    /// Ranked play opened.
    SeasonStarted,
    /// Ranked play closed.
    SeasonEnded,
    /// A published task withdrawn.
    TaskWithdrawn,
}

impl Action {
    /// The stored name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Renamed => "account.renamed",
            Self::Suspended => "account.suspended",
            Self::Reinstated => "account.reinstated",
            Self::Announced => "service.announced",
            Self::Recalled => "service.recalled",
            Self::SeasonStarted => "ranked.season_started",
            Self::SeasonEnded => "ranked.season_ended",
            Self::TaskWithdrawn => "challenge.withdrawn",
            Self::ReportViewChanged => "report.view_changed",
            Self::TelegramChanged => "telegram.changed",
            Self::TelegramLinked => "telegram.linked",
            Self::TelegramRemoved => "telegram.removed",
            Self::AdminGranted => "account.admin_granted",
            Self::AdminRemoved => "account.admin_removed",
            Self::ResetIssued => "account.reset_issued",
            Self::AccountErased => "account.erased",
            Self::TagChanged => "account.tag_changed",
            Self::GatewayApproved => "gateway.approved",
            Self::GatewayDisabled => "gateway.disabled",
            Self::RankedVerified => "gateway.ranked_verified",
            Self::RankedRevoked => "gateway.ranked_revoked",
            Self::GatewayTokenRevoked => "gateway.token_revoked",
            Self::SignedOut => "account.signed_out",
            Self::RankedBarred => "account.ranked_barred",
            Self::RankedBarLifted => "account.ranked_bar_lifted",
            Self::ReportTokenCreated => "report_token.created",
            Self::ReportTokenRevoked => "report_token.revoked",
            Self::RegistrationClosed => "registration.closed",
            Self::RegistrationOpened => "registration.opened",
            Self::PictureKept => "picture.kept",
            Self::PictureRemoved => "picture.removed",
            Self::PictureBlocked => "picture.blocked",
            Self::PictureUnblocked => "picture.unblocked",
            Self::AiCreated => "ai.created",
            Self::AiRemoved => "ai.removed",
            Self::AiEnabled => "ai.enabled",
            Self::AiDisabled => "ai.disabled",
            Self::AiChanged => "ai.changed",
            Self::AiRatingSet => "ai.rating_set",
            Self::AiDeckAdded => "ai.deck_added",
            Self::AiDeckChanged => "ai.deck_changed",
            Self::AiDeckRemoved => "ai.deck_removed",
            Self::AiPromptChanged => "ai.prompt_changed",
            Self::AiDeckRulesChanged => "ai.deck_rules_changed",
            Self::AiLeagueChanged => "ai.league_changed",
            Self::AiSettingsChanged => "ai.settings_changed",
            Self::AiRunnerTokenCreated => "ai.runner_token_created",
            Self::AiRunnerTokenRevoked => "ai.runner_token_revoked",
            Self::OrderSigned => "gateway.order_signed",
            Self::AssistantSettingsChanged => "assistant.settings_changed",
        }
    }
}

/// How long the audit keeps an event, as the privacy notice says; the
/// operator's [`sweep`] deletes older ones.
pub const AUDIT_YEARS: i32 = 3;

/// What the operator's appointment found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appointed {
    /// The account holds the role now.
    Appointed,
    /// It held it already; nothing changed.
    Already,
}

/// The columns of an [`AdminAccount`], from `accounts a`.
pub(super) const ACCOUNT_COLUMNS: &str = "a.id, a.username_key, a.display_name, a.tag, a.source,
    a.credential IS NOT NULL AS enrolled, a.restored,
    floor(extract(epoch FROM a.created_at))::bigint AS created_at,
    floor(extract(epoch FROM a.last_sign_in_at))::bigint AS last_sign_in_at,
    EXISTS (SELECT 1 FROM central_identity.account_roles r
        WHERE r.account_id = a.id AND r.role = 'admin') AS admin,
    CASE WHEN a.reset_expires > pg_catalog.clock_timestamp()
        THEN floor(extract(epoch FROM a.reset_expires))::bigint END AS reset_until";

/// The columns of an [`AuditEvent`], from `audit_events e`.
pub(super) const EVENT_COLUMNS: &str = "e.id, floor(extract(epoch FROM e.at))::bigint AS at,
    e.actor_account, e.action, e.account_id, e.gateway_id, e.beta_key_id";

/// An administrator's session and the door it came through. A bare token is the
/// website's cookie: what the website alone may do takes `&Token` and can ask about
/// nothing else, so it does not compile with the game client's session. What the game
/// client may ask as well (`central_api::admin::client`) takes either.
#[derive(Clone, Copy)]
pub enum AdminSession<'a> {
    /// The website's cookie, on the browser listener.
    Website(&'a Token),
    /// The game client's bearer, on the native listener.
    Client(&'a Token),
}

impl<'a> From<&'a Token> for AdminSession<'a> {
    fn from(browser: &'a Token) -> Self {
        Self::Website(browser)
    }
}

impl<'a> From<AdminSession<'a>> for Session<'a> {
    fn from(session: AdminSession<'a>) -> Self {
        match session {
            AdminSession::Website(browser) => Self::Browser(browser),
            AdminSession::Client(token) => Self::Native(token),
        }
    }
}

/// Every administrator read and change, including the spectator view, needs a
/// password session. The caller can still ask for a more recent proof.
pub(super) fn admin_session() -> &'static str {
    static CONDITION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        format!(
            "s.digest = $1 AND s.kind = $2 AND {}
    AND s.expires_at > pg_catalog.clock_timestamp() AND a.credential IS NOT NULL
    AND EXISTS (SELECT 1 FROM central_identity.account_roles r
        WHERE r.account_id = a.id AND r.role = 'admin')",
            super::proof::BY_PASSWORD
        )
    });
    &CONDITION
}

pub(super) fn id(row: &QueryResult, column: &str) -> Result<[u8; 16], Error> {
    let id: Uuid = row.try_get("", column).map_err(|_| Error::Unavailable)?;
    Ok(*id.as_bytes())
}

pub(super) fn optional_id(row: &QueryResult, column: &str) -> Result<Option<[u8; 16]>, Error> {
    let id: Option<Uuid> = row.try_get("", column).map_err(|_| Error::Unavailable)?;
    Ok(id.map(|id| *id.as_bytes()))
}

pub(super) fn account(row: &QueryResult) -> Result<AdminAccount, Error> {
    let (display_name, tag) = super::profiles::columns(row)?;
    let get = |column| {
        row.try_get::<bool>("", column)
            .map_err(|_| Error::Unavailable)
    };
    Ok(AdminAccount {
        id: id(row, "id")?,
        username: row
            .try_get("", "username_key")
            .map_err(|_| Error::Unavailable)?,
        display_name,
        tag,
        source: super::recovery::source(
            &row.try_get::<String>("", "source")
                .map_err(|_| Error::Unavailable)?,
        )?,
        state: match (get("enrolled")?, get("restored")?) {
            (false, _) => AccountState::Pending,
            (true, false) => AccountState::Enrolled,
            (true, true) => AccountState::Restored,
        },
        created_at: row
            .try_get("", "created_at")
            .map_err(|_| Error::Unavailable)?,
        last_sign_in_at: row
            .try_get("", "last_sign_in_at")
            .map_err(|_| Error::Unavailable)?,
        admin: get("admin")?,
        reset_until: row
            .try_get("", "reset_until")
            .map_err(|_| Error::Unavailable)?,
    })
}

pub(super) fn event(row: &QueryResult) -> Result<AuditEvent, Error> {
    Ok(AuditEvent {
        id: id(row, "id")?,
        at: row.try_get("", "at").map_err(|_| Error::Unavailable)?,
        actor: optional_id(row, "actor_account")?,
        action: row.try_get("", "action").map_err(|_| Error::Unavailable)?,
        account: optional_id(row, "account_id")?,
        gateway: optional_id(row, "gateway_id")?,
        beta_key: optional_id(row, "beta_key_id")?,
    })
}

/// An [`OwnedGateway`] from `id`, `origin` and `approved`.
pub(super) fn owned_gateway(row: &QueryResult) -> Result<OwnedGateway, Error> {
    Ok(OwnedGateway {
        id: id(row, "id")?,
        origin: row.try_get("", "origin").map_err(|_| Error::Unavailable)?,
        approved: row
            .try_get("", "approved")
            .map_err(|_| Error::Unavailable)?,
    })
}

/// A page of the audit log, with today's names of what it names.
pub struct AuditPage {
    /// At most [`PAGE`] events, newest first.
    pub events: Vec<AuditEvent>,
    /// Another page follows.
    pub more: bool,
    /// The accounts the events name that still exist, each once.
    pub accounts: Vec<NamedAccount>,
    /// The gateways the events name that still exist, each once.
    pub gateways: Vec<NamedGateway>,
    /// The report tokens the events made or revoked.
    pub report_tokens: Vec<TokenEvent>,
}

/// A page of at most [`PAGE`] rows, and whether another follows.
pub(super) fn page<T>(
    rows: &[QueryResult],
    read: impl Fn(&QueryResult) -> Result<T, Error>,
) -> Result<(Vec<T>, bool), Error> {
    let items = rows
        .iter()
        .take(PAGE)
        .map(read)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((items, rows.len() > PAGE))
}

pub(super) fn limit(n: usize) -> Value {
    i64::try_from(n).unwrap_or(i64::MAX).into()
}

/// Keep `account` from being deleted until `db`'s transaction ends. An act on what
/// belongs to an account holds it before that, as a deletion does, so that neither waits
/// for the other in turn, and so that its audit event is not written behind a deletion
/// that takes the account out of the audit.
pub(super) async fn hold(db: &impl ConnectionTrait, account: Uuid) -> Result<(), Error> {
    db.query_one_raw(statement(
        "SELECT id FROM central_identity.accounts WHERE id = $1 FOR KEY SHARE",
        vec![account.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// Write one audit event about `account` in `db`'s transaction. One that is deleted by
/// then, as an erased one is, is not named (`leave_audit` in migration 000085).
pub(super) async fn audit(
    db: &impl ConnectionTrait,
    actor: Option<Uuid>,
    action: Action,
    account: Uuid,
) -> Result<(), Error> {
    db.execute_raw(statement(
        "INSERT INTO central_identity.audit_events (actor_kind, actor_account, action, account_id)
         VALUES (CASE WHEN $1::uuid IS NULL THEN 'operator' ELSE 'admin' END, $1, $2,
             (SELECT id FROM central_identity.accounts WHERE id = $3 FOR KEY SHARE))",
        vec![actor.into(), action.as_str().into(), account.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// Whether `needs` asks `actor` for a password sign-in less than 30 minutes old.
async fn needs_young(db: &impl ConnectionTrait, actor: Uuid, needs: SignIn) -> Result<bool, Error> {
    let target = match needs {
        SignIn::Any => return Ok(false),
        SignIn::Young => return Ok(true),
        SignIn::YoungAgainstAdministrator(target) => uuid(target),
    };
    Ok(actor != target && super::streams::holds_admin(db, target).await?)
}

/// Write one audit event about a gateway in `db`'s transaction.
async fn audit_gateway(
    db: &impl ConnectionTrait,
    actor: Uuid,
    action: Action,
    gateway: Uuid,
) -> Result<(), Error> {
    db.execute_raw(statement(
        "INSERT INTO central_identity.audit_events (actor_kind, actor_account, action, gateway_id)
         VALUES ('admin', $1, $2, $3)",
        vec![actor.into(), action.as_str().into(), gateway.into()],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    Ok(())
}

/// The columns of an [`AdminGateway`], from `gateways g` with `gateway_approvals p`
/// left-joined and the owner `accounts o` left-joined.
const GATEWAY_COLUMNS: &str = "g.id, g.origin, g.name, g.version, g.website, g.official, g.owner_id,
    o.display_name AS owner_name, o.tag AS owner_tag, COALESCE(p.ranked_verified, false) AS ranked_verified,
    CASE WHEN p.gateway_id IS NULL THEN 'pending' WHEN p.enabled THEN 'approved' ELSE 'disabled' END AS state,
    COALESCE(g.last_seen > pg_catalog.clock_timestamp() - interval '90 seconds', false) AS online,
    floor(extract(epoch FROM g.last_seen))::bigint AS last_seen,
    floor(extract(epoch FROM g.created_at))::bigint AS created_at,
    g.credential_digest IS NOT NULL AS credential_pair";

/// The joins under [`GATEWAY_COLUMNS`].
const GATEWAY_FROM: &str = "central_identity.gateways g
    LEFT JOIN central_identity.gateway_approvals p ON p.gateway_id = g.id
    LEFT JOIN central_identity.accounts o ON o.id = g.owner_id";

fn admin_gateway(row: &QueryResult) -> Result<AdminGateway, Error> {
    let owner_tag: Option<i32> = row
        .try_get("", "owner_tag")
        .map_err(|_| Error::Unavailable)?;
    let live: i64 = row
        .try_get("", "live_tokens")
        .map_err(|_| Error::Unavailable)?;
    Ok(AdminGateway {
        id: id(row, "id")?,
        origin: row.try_get("", "origin").map_err(|_| Error::Unavailable)?,
        metadata: metadata(row)?,
        official: row
            .try_get("", "official")
            .map_err(|_| Error::Unavailable)?,
        owner: optional_id(row, "owner_id")?,
        owner_name: row
            .try_get("", "owner_name")
            .map_err(|_| Error::Unavailable)?,
        owner_tag: owner_tag
            .map(u32::try_from)
            .transpose()
            .map_err(|_| Error::Unavailable)?,
        state: state(row)?,
        ranked_hosting: if row
            .try_get("", "ranked_verified")
            .map_err(|_| Error::Unavailable)?
        {
            RankedHosting::Verified
        } else {
            RankedHosting::Unverified
        },
        online: row.try_get("", "online").map_err(|_| Error::Unavailable)?,
        last_seen: row
            .try_get("", "last_seen")
            .map_err(|_| Error::Unavailable)?,
        created_at: row
            .try_get("", "created_at")
            .map_err(|_| Error::Unavailable)?,
        live_tokens: u32::try_from(live).map_err(|_| Error::Unavailable)?,
        credential_pair: row
            .try_get("", "credential_pair")
            .map_err(|_| Error::Unavailable)?,
    })
}

impl AccountStore {
    /// Does a device's session have an administrator role to unlock? For a
    /// spectator read, never ask a player at their own table. A missing game
    /// answers as any other table would. This grants no access.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn admin_prompt(
        &self,
        session: Session<'_>,
        watching: Option<[u8; 16]>,
    ) -> Result<bool, Error> {
        if watching.is_some() && !self.ranked_players_shown {
            return Ok(false);
        }
        self.db.query_one_raw(statement(
            "SELECT 1 FROM central_identity.sessions s
             JOIN central_identity.account_roles r ON r.account_id = s.account_id AND r.role = 'admin'
             WHERE s.digest = $1 AND s.kind = $2 AND s.expires_at > pg_catalog.clock_timestamp()
             AND ($3::uuid IS NULL OR NOT EXISTS (
                 SELECT 1 FROM central_identity.ranked_matches m
                 WHERE m.id = $3 AND s.account_id IN (m.account_a, m.account_b)))",
            vec![session.digest().to_vec().into(), session.kind().into(), watching.map(uuid).into()],
        )).await.map(|row| row.is_some()).map_err(|_| Error::Unavailable)
    }

    /// The administrator behind the game client's session `client`, with whether its
    /// password sign-in is less than 30 minutes old.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn client_administrator(&self, client: &Token) -> Result<([u8; 16], bool), Error> {
        let (account, fresh) = Self::administrator(&self.db, AdminSession::Client(client)).await?;
        Ok((*account.as_bytes(), fresh))
    }

    /// The administrator behind a live session, with whether its password
    /// sign-in is less than 30 minutes old.
    pub(super) async fn administrator(
        db: &impl ConnectionTrait,
        session: impl Into<AdminSession<'_>>,
    ) -> Result<(Uuid, bool), Error> {
        let session = Session::from(session.into());
        let row = db
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id, {} AS fresh
                     FROM central_identity.accounts a JOIN central_identity.sessions s
                     ON s.account_id = a.id AND s.credential_revision = a.credential_revision
                     WHERE {}",
                    fresh(30),
                    admin_session()
                ),
                vec![session.digest().to_vec().into(), session.kind().into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        Ok((
            row.try_get("", "id").map_err(|_| Error::Unavailable)?,
            row.try_get("", "fresh").map_err(|_| Error::Unavailable)?,
        ))
    }

    /// A page of accounts for the administrator behind `session`, newest
    /// first: all, those whose username or display name contains the text,
    /// or the one with the tag.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage
    /// failure.
    pub async fn admin_accounts(
        &self,
        session: impl Into<AdminSession<'_>>,
        query: Option<&AccountQuery>,
        before: Option<[u8; 16]>,
    ) -> Result<(Vec<AdminAccount>, bool), Error> {
        let (text, name, tag) = match query {
            None => (None, None, None),
            Some(AccountQuery::Text(text)) => (Some(text.clone()), None, None),
            Some(AccountQuery::Name(name)) => (None, Some(name.clone()), None),
            Some(AccountQuery::Tag(tag)) => (
                None,
                None,
                Some(i32::try_from(*tag).map_err(|_| Error::Rejected)?),
            ),
        };
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {ACCOUNT_COLUMNS} FROM central_identity.accounts a
                     WHERE ($1::text IS NULL OR strpos(a.username_key, $1) > 0
                         OR strpos(lower(a.display_name), $1) > 0)
                     AND ($2::integer IS NULL OR a.tag = $2)
                     AND ($3::uuid IS NULL OR a.id < $3)
                     AND ($5::text IS NULL OR strpos(lower(a.display_name), $5) > 0)
                     ORDER BY a.id DESC LIMIT $4"
                ),
                vec![
                    text.into(),
                    tag.into(),
                    before.map(Uuid::from_bytes).into(),
                    limit(PAGE + 1),
                    name.into(),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let page = page(&rows, account)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(page)
    }

    /// One account for the administrator behind `session`: its row, whether
    /// it has a recovery wrapper, the gateways it owns and its latest audit
    /// events.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session or for an
    /// unknown account; storage failure.
    pub async fn admin_account(
        &self,
        session: impl Into<AdminSession<'_>>,
        target: [u8; 16],
    ) -> Result<(AdminAccount, bool, Vec<OwnedGateway>, Vec<AuditEvent>), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let target = Uuid::from_bytes(target);
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT {ACCOUNT_COLUMNS}, a.recovery_wrapped_master IS NOT NULL AS recovery
                     FROM central_identity.accounts a WHERE a.id = $1"
                ),
                vec![target.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let recovery: bool = row
            .try_get("", "recovery")
            .map_err(|_| Error::Unavailable)?;
        let gateways = tx
            .query_all_raw(statement(
                "SELECT g.id, g.origin, EXISTS (SELECT 1 FROM central_identity.gateway_approvals p
                     WHERE p.gateway_id = g.id) AS approved
                 FROM central_identity.gateways g WHERE g.owner_id = $1 AND g.deleted_at IS NULL ORDER BY g.id DESC LIMIT $2",
                vec![target.into(), limit(ACCOUNT_LIST)],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(owned_gateway)
            .collect::<Result<Vec<_>, Error>>()?;
        let audit = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {EVENT_COLUMNS} FROM central_identity.audit_events e
                     WHERE e.account_id = $1 ORDER BY e.id DESC LIMIT $2"
                ),
                vec![target.into(), limit(ACCOUNT_LIST)],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(event)
            .collect::<Result<Vec<_>, Error>>()?;
        let account = account(&row)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok((account, recovery, gateways, audit))
    }

    /// A page of audit events for the administrator behind `session`, newest
    /// first, of one account or all.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage
    /// failure.
    pub async fn admin_audit(
        &self,
        session: impl Into<AdminSession<'_>>,
        target: Option<[u8; 16]>,
        before: Option<[u8; 16]>,
    ) -> Result<AuditPage, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        // The record names ids; the same statement reads what those accounts
        // and gateways are called today, so names and events agree.
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {EVENT_COLUMNS},
                         actor.id IS NOT NULL AS actor_known, actor.display_name AS actor_name, actor.tag AS actor_tag,
                         subject.id IS NOT NULL AS subject_known, subject.display_name AS subject_name, subject.tag AS subject_tag,
                         gw.name AS gateway_name, gw.origin AS gateway_origin,
                         token.id AS token_id, token.name AS token_name
                     FROM central_identity.audit_events e
                     LEFT JOIN central_identity.accounts actor ON actor.id = e.actor_account
                     LEFT JOIN central_identity.accounts subject ON subject.id = e.account_id
                     LEFT JOIN central_identity.gateways gw ON gw.id = e.gateway_id
                     LEFT JOIN central_identity.report_tokens token ON token.id = e.report_token_id
                     WHERE ($1::uuid IS NULL OR e.account_id = $1) AND ($2::uuid IS NULL OR e.id < $2)
                     ORDER BY e.id DESC LIMIT $3"
                ),
                vec![
                    target.map(Uuid::from_bytes).into(),
                    before.map(Uuid::from_bytes).into(),
                    limit(PAGE + 1),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let (events, more) = page(&rows, event)?;
        let mut accounts = BTreeMap::new();
        let mut gateways = BTreeMap::new();
        let mut report_tokens = Vec::new();
        for (row, event) in rows.iter().zip(&events) {
            if let Some(token) = optional_id(row, "token_id")? {
                report_tokens.push(TokenEvent {
                    event: event.id,
                    token: NamedToken {
                        id: token,
                        name: row
                            .try_get("", "token_name")
                            .map_err(|_| Error::Unavailable)?,
                    },
                });
            }
            for (id, prefix) in [(event.actor, "actor"), (event.account, "subject")] {
                let Some(id) = id else { continue };
                let known: bool = row
                    .try_get("", &format!("{prefix}_known"))
                    .map_err(|_| Error::Unavailable)?;
                if known && !accounts.contains_key(&id) {
                    let name: Option<String> = row
                        .try_get("", &format!("{prefix}_name"))
                        .map_err(|_| Error::Unavailable)?;
                    let tag: Option<i32> = row
                        .try_get("", &format!("{prefix}_tag"))
                        .map_err(|_| Error::Unavailable)?;
                    let tag = tag
                        .map(|t| u32::try_from(t).map_err(|_| Error::Unavailable))
                        .transpose()?;
                    accounts.insert(
                        id,
                        NamedAccount {
                            id,
                            display_name: name,
                            tag,
                        },
                    );
                }
            }
            if let Some(id) = event.gateway {
                let name: Option<String> = row
                    .try_get("", "gateway_name")
                    .map_err(|_| Error::Unavailable)?;
                let origin: Option<String> = row
                    .try_get("", "gateway_origin")
                    .map_err(|_| Error::Unavailable)?;
                if let (Some(name), Some(origin)) = (name, origin) {
                    gateways
                        .entry(id)
                        .or_insert(NamedGateway { id, name, origin });
                }
            }
        }
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(AuditPage {
            events,
            more,
            accounts: accounts.into_values().collect(),
            gateways: gateways.into_values().collect(),
            report_tokens,
        })
    }

    /// A transaction for a change by the administrator behind `browser`,
    /// and who that is. Anyone else is refused before the transaction is
    /// begun or a lock taken, on the pool alone: asked for inside the
    /// transaction, that check needed a second connection while the first
    /// was held, and as many changes at once as the pool has connections,
    /// from any signed-in account, kept every one of them waiting for the
    /// pool's whole patience and the store with them. Then every
    /// administrator's account row is locked, in one order so two changes
    /// cannot deadlock (the role rows themselves need an UPDATE grant to
    /// lock), and the role and a password sign-in less than 30 minutes old
    /// are checked again in a fresh snapshot, so a removal that committed
    /// meanwhile is seen. Nothing but the transaction itself asks the pool
    /// for a connection from here to its end.
    pub(super) async fn acting_administrator(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
    ) -> Result<(sea_orm::DatabaseTransaction, Uuid), Error> {
        self.acting_administrator_fresh(browser, true).await
    }

    /// [`Self::acting_administrator`], where `fresh` says whether the change
    /// needs the recent password; stopping an AI does not
    /// (`AdminRequest::fresh`).
    pub(super) async fn acting_administrator_fresh(
        &self,
        session: impl Into<AdminSession<'_>>,
        needs_fresh: bool,
    ) -> Result<(sea_orm::DatabaseTransaction, Uuid), Error> {
        let needs = if needs_fresh {
            SignIn::Young
        } else {
            SignIn::Any
        };
        self.acting_administrator_for(session, needs).await
    }

    /// [`Self::acting_administrator`], for a change that needs the sign-in `needs`
    /// ([`Change::sign_in`]).
    pub(super) async fn acting_administrator_for(
        &self,
        session: impl Into<AdminSession<'_>>,
        needs: SignIn,
    ) -> Result<(sea_orm::DatabaseTransaction, Uuid), Error> {
        let session = session.into();
        Self::administrator(&self.db, session).await?;
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        tx.query_all_raw(statement(
            "SELECT a.id FROM central_identity.accounts a JOIN central_identity.account_roles r
             ON r.account_id = a.id WHERE r.role = 'admin' ORDER BY a.id FOR UPDATE OF a",
            vec![],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        if let SignIn::YoungAgainstAdministrator(target) = needs {
            // Whoever makes it an administrator meanwhile waits for this row.
            hold(&tx, uuid(target)).await?;
        }
        let (actor, fresh) = Self::administrator(&tx, session).await?;
        if !fresh && needs_young(&tx, actor, needs).await? {
            return Err(Error::Rejected);
        }
        Ok((tx, actor))
    }

    /// Whether the administrator behind the game client's session `client` may make a
    /// change that needs this sign-in, or has to give the password again first.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn client_signed_in(&self, client: &Token, needs: SignIn) -> Result<bool, Error> {
        let (actor, fresh) = Self::administrator(&self.db, AdminSession::Client(client)).await?;
        Ok(fresh || !needs_young(&self.db, actor, needs).await?)
    }

    /// A page of registered gateways for the administrator behind
    /// `session`, newest first, all or those in `filter`'s state.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage
    /// failure.
    pub async fn admin_gateways(
        &self,
        session: impl Into<AdminSession<'_>>,
        filter: Option<GatewayState>,
        before: Option<[u8; 16]>,
    ) -> Result<(Vec<AdminGateway>, bool), Error> {
        let filter = filter.map(|state| match state {
            GatewayState::Pending => "pending",
            GatewayState::Approved => "approved",
            GatewayState::Disabled => "disabled",
        });
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let rows = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {GATEWAY_COLUMNS},
                         (SELECT count(*) FROM central_identity.gateway_tokens t
                          WHERE t.gateway_id = g.id AND {LIVE_TOKEN})::bigint AS live_tokens
                     FROM {GATEWAY_FROM}
                     WHERE g.deleted_at IS NULL AND ($1::text IS NULL OR {STATE} = $1) AND ($2::uuid IS NULL OR g.id < $2)
                     ORDER BY g.id DESC LIMIT $3"
                ),
                vec![
                    filter.into(),
                    before.map(Uuid::from_bytes).into(),
                    limit(PAGE + 1),
                ],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let page = page(&rows, admin_gateway)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(page)
    }

    /// One gateway for the administrator behind `browser`, with its latest
    /// tokens.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live browser session or for an
    /// unknown gateway; storage failure.
    pub async fn admin_gateway(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        gateway: [u8; 16],
    ) -> Result<(AdminGateway, Vec<TokenInfo>), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, browser).await?;
        let gateway = Uuid::from_bytes(gateway);
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT {GATEWAY_COLUMNS},
                         (SELECT count(*) FROM central_identity.gateway_tokens t
                          WHERE t.gateway_id = g.id AND {LIVE_TOKEN})::bigint AS live_tokens
                     FROM {GATEWAY_FROM} WHERE g.id = $1 AND g.deleted_at IS NULL"
                ),
                vec![gateway.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let tokens = tx
            .query_all_raw(statement(
                &format!(
                    "SELECT {TOKEN_COLUMNS} FROM central_identity.gateway_tokens t
                     WHERE t.gateway_id = $1 ORDER BY t.id DESC LIMIT $2"
                ),
                vec![gateway.into(), limit(ACCOUNT_LIST)],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(token_info)
            .collect::<Result<Vec<_>, Error>>()?;
        let gateway = admin_gateway(&row)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok((gateway, tokens))
    }

    /// Approve or enable `gateway` (`enabled`), or disable it, for the
    /// administrator behind `session`, whose password sign-in must be less
    /// than 30 minutes old. Disabling ends every session at that gateway, each
    /// revoked; its credentials and tokens stop authenticating with the approval. The same state again
    /// changes nothing; a change writes its audit event in the same
    /// transaction.
    ///
    /// # Errors
    /// `Rejected` without a fresh administrator's session or for an
    /// unknown gateway; storage failure.
    pub async fn set_gateway_approval(
        &self,
        session: impl Into<AdminSession<'_>>,
        gateway: [u8; 16],
        enabled: bool,
    ) -> Result<(), Error> {
        let (tx, actor) = self.acting_administrator_fresh(session, true).await?;
        let gateway = Uuid::from_bytes(gateway);
        tx.query_one_raw(statement(
            "SELECT id FROM central_identity.gateways WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            vec![gateway.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
        let changed = tx
            .query_one_raw(statement(
                "INSERT INTO central_identity.gateway_approvals (gateway_id, enabled) VALUES ($1, $2)
                 ON CONFLICT (gateway_id) DO UPDATE SET enabled = EXCLUDED.enabled
                 WHERE central_identity.gateway_approvals.enabled IS DISTINCT FROM EXCLUDED.enabled
                 RETURNING gateway_id",
                vec![gateway.into(), enabled.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .is_some();
        if changed {
            if !enabled {
                tx.execute_raw(statement(
                    "DELETE FROM central_identity.gateway_sids i USING central_identity.gateways g
                     WHERE g.id = $1 AND i.stream = g.origin",
                    vec![gateway.into()],
                ))
                .await
                .map_err(|_| Error::Unavailable)?;
            }
            let action = if enabled {
                Action::GatewayApproved
            } else {
                Action::GatewayDisabled
            };
            audit_gateway(&tx, actor, action, gateway).await?;
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// Grant or revoke ranked hosting for an approved gateway. Changes and
    /// their audit events commit together. Retries have no side effects.
    ///
    /// # Errors
    /// `Rejected` for an unknown gateway or without a fresh administrator's
    /// session, `Conflict` when a grant requires directory approval.
    pub async fn set_ranked_verification(
        &self,
        session: impl Into<AdminSession<'_>>,
        gateway: [u8; 16],
        verified: bool,
    ) -> Result<(), Error> {
        let (tx, actor) = self.acting_administrator_fresh(session, true).await?;
        let gateway = Uuid::from_bytes(gateway);
        tx.query_one_raw(statement(
            "SELECT id FROM central_identity.gateways WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
            vec![gateway.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
        let row = tx
            .query_one_raw(statement(
                "SELECT enabled, ranked_verified FROM central_identity.gateway_approvals
             WHERE gateway_id = $1 FOR UPDATE",
                vec![gateway.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let (enabled, was_verified) = match row {
            Some(row) => (
                row.try_get::<bool>("", "enabled")
                    .map_err(|_| Error::Unavailable)?,
                row.try_get::<bool>("", "ranked_verified")
                    .map_err(|_| Error::Unavailable)?,
            ),
            None => (false, false),
        };
        if verified && !enabled {
            return Err(Error::Conflict);
        }
        if was_verified != verified {
            tx.execute_raw(statement(
                "UPDATE central_identity.gateway_approvals SET ranked_verified = $2 WHERE gateway_id = $1",
                vec![gateway.into(), verified.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
            let action = if verified {
                Action::RankedVerified
            } else {
                Action::RankedRevoked
            };
            audit_gateway(&tx, actor, action, gateway).await?;
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// How many ranked matches run on each of `gateways`, and how many of them no second
    /// host could take over, for an administrator. A host that is away has five minutes to
    /// come back to a match, so it still counts for that long.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn admin_ranked_load(
        &self,
        session: AdminSession<'_>,
        gateways: &[[u8; 16]],
    ) -> Result<BTreeMap<[u8; 16], (u32, u32)>, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let ids: Vec<Uuid> = gateways.iter().copied().map(Uuid::from_bytes).collect();
        let rows = tx
            .query_all_raw(statement(
                "SELECT m.host_id, count(*)::bigint AS matches,
                     (count(*) FILTER (WHERE NOT EXISTS (
                         SELECT 1 FROM central_identity.ranked_replicas r
                         WHERE r.match_id = m.id AND r.standby_id IS NOT NULL)))::bigint AS alone
                 FROM central_identity.ranked_matches m
                 WHERE m.host_id = ANY($1) AND m.state IN ('reserved', 'playing')
                   AND m.lease_until > pg_catalog.clock_timestamp() - interval '5 minutes'
                 GROUP BY m.host_id",
                vec![ids.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        rows.iter()
            .map(|row| {
                let count = |name| {
                    let count: i64 = row.try_get("", name).map_err(|_| Error::Unavailable)?;
                    u32::try_from(count).map_err(|_| Error::Unavailable)
                };
                Ok((id(row, "host_id")?, (count("matches")?, count("alone")?)))
            })
            .collect()
    }

    /// End every session of `account`: the client's with its tokens at gateways, the
    /// website's, and those at gateways that a browser plays at, and remove the devices
    /// that sign in with a key of their own. Its password stays, and is what it needs next.
    ///
    /// # Errors
    /// `Rejected` without an administrator, for another administrator's account without a
    /// password sign-in less than 30 minutes old, and for an account that cannot sign in;
    /// storage failure.
    pub async fn sign_out_everywhere(
        &self,
        session: AdminSession<'_>,
        account: [u8; 16],
    ) -> Result<(), Error> {
        let account = Uuid::from_bytes(account);
        let change = Change::SignOut {
            account: *account.as_bytes(),
        };
        let (tx, actor) = self
            .acting_administrator_for(session, change.sign_in())
            .await?;
        // A sign-in waits for this row, so none is made beside what ends here.
        tx.query_one_raw(statement(
            "SELECT id FROM central_identity.accounts
             WHERE id = $1 AND credential IS NOT NULL FOR NO KEY UPDATE",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?;
        let plays = super::web_play::end_all(&tx, account).await?;
        let sessions = tx
            .execute_raw(statement(
                "DELETE FROM central_identity.sessions WHERE account_id = $1",
                vec![account.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .rows_affected();
        let codes = super::page::forget_codes(&tx, account).await?;
        let devices = super::devices::forget(&tx, account).await?;
        if plays + sessions + codes + devices > 0 {
            audit(&tx, Some(actor), Action::SignedOut, account).await?;
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// Revoke the gateway token `token` for the administrator behind
    /// `browser`, whose password sign-in must be less than 30 minutes old.
    /// One revoked already changes nothing.
    ///
    /// # Errors
    /// `Rejected` without a fresh administrator's browser session or for an
    /// unknown token; storage failure.
    pub async fn admin_revoke_gateway_token(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        token: [u8; 16],
    ) -> Result<(), Error> {
        let (tx, actor) = self.acting_administrator(browser).await?;
        let token = Uuid::from_bytes(token);
        let row = tx
            .query_one_raw(statement(
                "SELECT gateway_id, revoked_at IS NULL AS live FROM central_identity.gateway_tokens
                 WHERE id = $1",
                vec![token.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?;
        let gateway: Uuid = row
            .try_get("", "gateway_id")
            .map_err(|_| Error::Unavailable)?;
        if row
            .try_get::<bool>("", "live")
            .map_err(|_| Error::Unavailable)?
        {
            tx.execute_raw(statement(
                "UPDATE central_identity.gateway_tokens SET revoked_at = pg_catalog.clock_timestamp()
                 WHERE id = $1 AND revoked_at IS NULL",
                vec![token.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
            audit_gateway(&tx, actor, Action::GatewayTokenRevoked, gateway).await?;
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// Whether registration is open, and when an administrator last
    /// changed it (Unix seconds), for the administrator behind `browser`.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live browser session; storage
    /// failure.
    pub async fn admin_registration(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
    ) -> Result<(bool, Option<i64>), Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, browser).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT open, floor(extract(epoch FROM changed_at))::bigint AS changed_at
                 FROM central_identity.registration",
                vec![],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok((
            row.try_get("", "open").map_err(|_| Error::Unavailable)?,
            row.try_get("", "changed_at")
                .map_err(|_| Error::Unavailable)?,
        ))
    }

    /// Close registration, or open it again, for the administrator behind
    /// `browser`, whose password sign-in must be less than 30 minutes old.
    /// The same state again changes nothing; a change writes its audit
    /// event in the same transaction, and a registration in flight finishes
    /// before it (`register` reads the row for share).
    ///
    /// # Errors
    /// `Rejected` without a fresh administrator's browser session; storage
    /// failure.
    pub async fn set_registration(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        open: bool,
    ) -> Result<(), Error> {
        let (tx, actor) = self.acting_administrator(browser).await?;
        let before: bool = tx
            .query_one_raw(statement(
                "SELECT open FROM central_identity.registration FOR UPDATE",
                vec![],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Unavailable)?
            .try_get("", "open")
            .map_err(|_| Error::Unavailable)?;
        if before == open {
            return tx.commit().await.map_err(|_| Error::Unavailable);
        }
        tx.execute_raw(statement(
            "UPDATE central_identity.registration
             SET open = $1, changed_at = pg_catalog.clock_timestamp(), changed_by = $2",
            vec![open.into(), actor.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        let action = if open {
            Action::RegistrationOpened
        } else {
            Action::RegistrationClosed
        };
        tx.execute_raw(statement(
            "INSERT INTO central_identity.audit_events (actor_kind, actor_account, action)
             VALUES ('admin', $1, $2)",
            vec![actor.into(), action.as_str().into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)
    }

    /// Give the enrolled account `target` the tag `tag`, for the
    /// administrator behind `browser`, whose password sign-in must be less
    /// than 30 minutes old. Tags stay unique, so the handle `Name#tag` does.
    /// The same tag again changes nothing; a change writes its audit event,
    /// with the old and the new tag, in the same transaction.
    ///
    /// # Errors
    /// `Rejected` without a fresh administrator's browser session, for a tag
    /// out of range and for an unknown or unenrolled account; `Conflict` for a
    /// tag another account holds or an account already enrolled in Central chat;
    /// storage failure. Existing chat identities keep their signed public tag.
    pub async fn set_tag(&self, browser: &Token, target: [u8; 16], tag: u32) -> Result<(), Error> {
        self.set_tag_concerning(browser, target, tag)
            .await
            .map(drop)
    }

    /// Like [`Self::set_tag`], also returning the pending contacts and group
    /// peers whose view needs refreshing beyond the live friends list.
    ///
    /// # Errors
    /// As [`Self::set_tag`]. No notification precedes the commit.
    pub async fn set_tag_concerning(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        target: [u8; 16],
        tag: u32,
    ) -> Result<Concerns, Error> {
        if !valid_tag(tag) {
            return Err(Error::Rejected);
        }
        let tag = i32::try_from(tag).map_err(|_| Error::Rejected)?;
        let (tx, actor) = self.acting_administrator(browser).await?;
        let target = Uuid::from_bytes(target);
        let before: Option<i32> = tx
            .query_one_raw(statement(
                "SELECT tag FROM central_identity.accounts WHERE id = $1 AND credential IS NOT NULL
                 FOR UPDATE",
                vec![target.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Rejected)?
            .try_get("", "tag")
            .map_err(|_| Error::Unavailable)?;
        if before == Some(tag) {
            tx.commit().await.map_err(|_| Error::Unavailable)?;
            return Ok(Concerns::default());
        }
        let taken = tx
            .query_one_raw(statement(
                "SELECT 1 AS taken FROM central_identity.accounts WHERE tag = $1",
                vec![tag.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .is_some();
        if taken {
            return Err(Error::Conflict);
        }
        // Device statements, peer trust and signed conversation headers bind this
        // public tag. Reassigning it after chat enrollment would strand history
        // and make old signatures appear to name another account.
        if tx
            .query_one_raw(statement(
                "SELECT 1 FROM central_identity.chat_devices WHERE account_id = $1 LIMIT 1",
                vec![target.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .is_some()
        {
            return Err(Error::Conflict);
        }
        // A tag taken by a concurrent change is the unique index's to refuse.
        tx.execute_raw(statement(
            "UPDATE central_identity.accounts SET tag = $2 WHERE id = $1",
            vec![target.into(), tag.into()],
        ))
        .await
        .map_err(|_| Error::Conflict)?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.audit_events (actor_kind, actor_account, action, account_id, detail)
             VALUES ('admin', $1, $2, $3, pg_catalog.jsonb_build_object('from', $4::integer, 'to', $5::integer))",
            vec![
                actor.into(),
                Action::TagChanged.as_str().into(),
                target.into(),
                before.into(),
                tag.into(),
            ],
        ))
        .await
        .map_err(|_| Error::Unavailable)?;
        // A pending request is addressed by tag on both sides, but neither
        // party is yet in the other's presence list. As in groups::snapshot,
        // an invitee can see only their inviter. These are bounded by the
        // account's request and membership limits.
        let rows = tx
            .query_all_raw(statement(
                "SELECT CASE WHEN low = $1 THEN high ELSE low END AS peer
                 FROM central_identity.social_contacts
                 WHERE NOT accepted AND (low = $1 OR high = $1)
                 UNION
                 SELECT peer.account_id FROM central_identity.chat_members mine
                 JOIN central_identity.chat_members peer ON peer.group_id = mine.group_id
                 WHERE mine.account_id = $1 AND peer.account_id <> $1
                 AND (peer.accepted OR peer.inviter = $1)",
                vec![target.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?;
        let peers = rows
            .iter()
            .map(|row| row.try_get::<Uuid>("", "peer"))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(Concerns::social_of(peers))
    }

    /// Grant or remove the administrator role of `target` for the
    /// administrator behind `browser`, whose password sign-in must be less
    /// than 30 minutes old. Every administrator's account row is locked
    /// first, and the acting role checked after the lock, so two
    /// administrators removing each other at once leave one. Nobody removes their own role,
    /// which keeps the last administrator; only an enrolled account is
    /// appointed. A removal waits for what the account's report tokens are
    /// changing, and nothing of theirs is stored after it. The sessions that
    /// administered the official gateway are revoked there with it. The same state
    /// again changes nothing; a change writes its audit event in the same
    /// transaction.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live browser session, for a
    /// sign-in 30 minutes old or older, for one's own role, and for an
    /// unknown or unenrolled account to appoint; storage failure.
    pub async fn set_admin(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        target: [u8; 16],
        admin: bool,
    ) -> Result<(), Error> {
        let (tx, actor) = self.acting_administrator(browser).await?;
        let target = Uuid::from_bytes(target);
        if !admin && actor == target {
            return Err(Error::Rejected);
        }
        let changed = if admin {
            tx.execute_raw(statement(
                "INSERT INTO central_identity.account_roles (account_id, role, granted_by)
                 SELECT id, 'admin', $2 FROM central_identity.accounts
                 WHERE id = $1 AND credential IS NOT NULL
                 -- an AI's password never opens the administration
                 AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players p WHERE p.account_id = $1)
                 ON CONFLICT (account_id, role) DO NOTHING",
                vec![target.into(), actor.into()],
            ))
            .await
            .map_err(|_| Error::Unavailable)?
            .rows_affected()
                == 1
        } else {
            hold(&tx, target).await?;
            super::report_tokens::hold_back(&tx, target).await?;
            let ended = tx
                .execute_raw(statement(
                    "DELETE FROM central_identity.account_roles WHERE account_id = $1 AND role = 'admin'",
                    vec![target.into()],
                ))
                .await
                .map_err(|_| Error::Unavailable)?
                .rows_affected()
                == 1;
            // And the official gateway hears of it at once.
            super::streams::administrator_sids_end(&tx, target).await?;
            ended
        };
        if changed {
            let action = if admin {
                Action::AdminGranted
            } else {
                Action::AdminRemoved
            };
            audit(&tx, Some(actor), action, target).await?;
        } else if admin {
            // Already an administrator, or no enrolled account to appoint.
            let held = tx
                .query_one_raw(statement(
                    "SELECT 1 AS held FROM central_identity.account_roles WHERE account_id = $1 AND role = 'admin'",
                    vec![target.into()],
                ))
                .await
                .map_err(|_| Error::Unavailable)?
                .is_some();
            if !held {
                return Err(Error::Rejected);
            }
        }
        tx.commit().await.map_err(|_| Error::Unavailable)
    }
}

/// Appoint the enrolled account `name` as an administrator, under the
/// operator's (migrator's) login: the first administrator, and the way back
/// in when none can sign in. Appointing again changes nothing; an
/// appointment writes an audit event with the operator as its actor.
///
/// # Errors
/// `Rejected` for a malformed name or no enrolled account of that name;
/// storage failure.
pub async fn appoint_admin(db: &DatabaseConnection, name: &str) -> Result<Appointed, Error> {
    let name = username(name)?;
    let tx = db.begin().await.map_err(|_| Error::Unavailable)?;
    let account: Uuid = tx
        .query_one_raw(statement(
            &format!(
                "SELECT id FROM central_identity.accounts WHERE username_key = $1 AND credential IS NOT NULL
                 -- an AI never opens the administration
                 AND {} FOR UPDATE",
                super::ai::NO_AI
            ),
            vec![name.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Rejected)?
        .try_get("", "id")
        .map_err(|_| Error::Unavailable)?;
    let inserted = tx
        .execute_raw(statement(
            "INSERT INTO central_identity.account_roles (account_id, role) VALUES ($1, 'admin')
             ON CONFLICT (account_id, role) DO NOTHING",
            vec![account.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected()
        == 1;
    if inserted {
        audit(&tx, None, Action::AdminGranted, account).await?;
    }
    tx.commit().await.map_err(|_| Error::Unavailable)?;
    Ok(if inserted {
        Appointed::Appointed
    } else {
        Appointed::Already
    })
}

/// What the operator's [`sweep`] deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swept {
    /// Audit events older than [`AUDIT_YEARS`].
    pub events: u64,
    /// Reset codes past their expiry, whose digests no longer work.
    pub codes: u64,
    /// Pairings past their five minutes, with what the client and the page
    /// left in them.
    pub pairings: u64,
    /// Reports the retention says are over (`docs/operations/reports.md`), their
    /// history kept.
    pub reports: u64,
    /// E-mail addresses that waited for a code past its end
    /// (`docs/accounts/email.md`).
    pub addresses: u64,
    /// Picture reports decided more than a year ago
    /// (`docs/accounts/profile-pictures.md`).
    pub picture_reports: u64,
    /// Donations older than [`super::DONATION_DAYS`], what was given once
    /// and what went back first added to their platform's sums
    /// (`docs/operations.md` §"Donations").
    pub donations: u64,
    /// Closed ranked queue tickets older than [`super::CLOSED_TICKET_HOURS`]
    /// (`docs/gateways/ranked.md` §"Publication and storage").
    pub tickets: u64,
    /// Activity counts older than [`super::ACTIVITY_MONTHS`] months
    /// (`docs/administration.md` §"Statistics (18 December 2026)"), after
    /// today's were written.
    pub activity: u64,
    /// Country counts of months before the last
    /// [`central_api::admin::countries::MONTHS`] (`docs/administration.md`
    /// §"Countries (18 December 2026)").
    pub countries: u64,
    /// Play sessions that ended (`docs/accounts/pairing.md` §"Signing in at a
    /// gateway from the browser"), and with them the codes past their end.
    pub plays: u64,
    /// Sessions of Baylee's own page that ran out (`docs/accounts/page-sign-in.md`), and
    /// with them its codes and tickets past their end.
    pub pages: u64,
    /// Devices that sign in no more (`docs/accounts/device-sign-in.md`): unused for 90
    /// days, or older than their account's password.
    pub devices: u64,
}

/// Delete audit events older than [`AUDIT_YEARS`], the digests of expired
/// reset codes, expired pairings, the reports whose retention is over,
/// the e-mail addresses whose code is over and the closed ranked queue
/// tickets older than [`super::CLOSED_TICKET_HOURS`], and fold the donations older
/// than [`super::DONATION_DAYS`] into their sums, delete the activity counts older
/// than [`super::ACTIVITY_MONTHS`] months and the country counts of months
/// before the last 25, and clear who set an AI player up longer ago than
/// the audit's years, under the operator's (migrator's) login, as the
/// privacy notice allows; all or none. It counts nothing new: that is
/// [`sweep_with`]'s, and only where the operator turned it on.
///
/// # Errors
/// Storage failure.
pub async fn sweep(db: &DatabaseConnection) -> Result<Swept, Error> {
    sweep_with(db, Counting::default()).await
}

/// What the sweep counts besides deleting, each off unless the operator
/// turns it on (`docs/operations.md` §"Administration"): none of it before
/// the privacy notice names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counting {
    /// Today's activity counts and this week's retention for the
    /// administration's statistics (migration 000069).
    pub activity: bool,
}

/// [`sweep`], and what `counting` turns on.
///
/// # Errors
/// Storage failure.
pub async fn sweep_with(db: &DatabaseConnection, counting: Counting) -> Result<Swept, Error> {
    let tx = db.begin().await.map_err(|_| Error::Unavailable)?;
    let events = tx
        .execute_raw(statement(
            "DELETE FROM central_identity.audit_events
             WHERE at < pg_catalog.clock_timestamp() - pg_catalog.make_interval(years => $1)",
            vec![AUDIT_YEARS.into()],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected();
    let codes = tx
        .execute_raw(statement(
            "UPDATE central_identity.accounts SET reset_digest = NULL, reset_expires = NULL
             WHERE reset_expires <= pg_catalog.clock_timestamp()",
            vec![],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected();
    let pairings = tx
        .execute_raw(statement(
            "DELETE FROM central_identity.pairings WHERE expires_at <= pg_catalog.clock_timestamp()",
            vec![],
        ))
        .await
        .map_err(|_| Error::Unavailable)?
        .rows_affected();
    tx.execute_unprepared(
        "DELETE FROM central_identity.mcp_account_grants WHERE expires_at <= statement_timestamp()",
    )
    .await
    .map_err(|_| Error::Unavailable)?;
    super::ranked::replication::sweep(&tx).await?;
    super::advent::table::sweep(&tx).await?;
    super::ai::setup::sweep(&tx, AUDIT_YEARS).await?;
    let reports = super::reports::sweep(&tx).await?;
    // After the codes: what a confirmed address keeps of a mailed code is
    // tidied against the codes that are left.
    let addresses = super::email::sweep(&tx).await?;
    let picture_reports = super::pictures::sweep(&tx).await?;
    let donations = super::donations::sweep(&tx).await?;
    let tickets = super::ranked::sweep_tickets(&tx).await?;
    super::bars::sweep(&tx).await?;
    let activity = super::stats::sweep(&tx, counting.activity).await?;
    tx.execute_raw(statement(
        "DELETE FROM central_identity.account_days
         WHERE day < (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date - 399",
        vec![],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    for sql in [
        "DELETE FROM central_identity.heartbeat_history WHERE seen_at < CURRENT_TIMESTAMP - interval '24 hours'",
        "DELETE FROM central_identity.suspensions WHERE until_day <= (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date",
        "DELETE FROM central_identity.announcements WHERE ends_at <= CURRENT_TIMESTAMP",
    ] {
        tx.execute_raw(statement(sql, vec![]))
            .await
            .map_err(|_| Error::Unavailable)?;
    }
    let countries = super::countries::sweep(&tx).await?;
    // These three last: they hold the gateways' revocation streams until the commit.
    let pages = super::page::sweep(&tx).await?;
    let plays = super::web_play::sweep(&tx).await?;
    let devices = super::devices::sweep(&tx).await?;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.sweep_status(completed_at) VALUES(clock_timestamp())
          ON CONFLICT(singleton) DO UPDATE SET completed_at=EXCLUDED.completed_at",
        vec![],
    ))
    .await
    .map_err(|_| Error::Unavailable)?;
    tx.commit().await.map_err(|_| Error::Unavailable)?;
    Ok(Swept {
        events,
        codes,
        pairings,
        reports,
        addresses,
        picture_reports,
        donations,
        tickets,
        activity,
        countries,
        plays,
        pages,
        devices,
    })
}
