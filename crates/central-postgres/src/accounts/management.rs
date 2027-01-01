//! Additional native administration. Identifiers, messages and secrets never enter errors.
use super::{
    AccountStore, Action, AdminSession, Credential, Error, admin, deletion, statement, uuid,
};
use central_api::admin::client::{
    Acceptance, Access, Beat, Change, Device, Login, Notice, Status, Suspension,
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}
fn get<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

async fn restriction(
    db: &impl ConnectionTrait,
    account: Uuid,
    revision: Option<i64>,
) -> Result<Option<Suspension>, Error> {
    db.query_one_raw(statement(
        "SELECT h.reason,to_char(h.until_day,'YYYY-MM-DD') AS until_day
         FROM central_identity.suspensions h JOIN central_identity.accounts a ON a.id=h.account_id
         WHERE a.id=$1 AND ($2::bigint IS NULL OR a.credential_revision=$2)
         AND (h.until_day IS NULL OR h.until_day>(CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date)",
        vec![account.into(), revision.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|r| {
        Ok(Suspension {
            reason: get(&r, "reason")?,
            until: get(&r, "until_day")?,
        })
    })
    .transpose()
}

async fn devices(tx: &DatabaseTransaction, id: Uuid, chat: bool) -> Result<Vec<Device>, Error> {
    let sql = if chat {
        "SELECT id,label,NULL::text AS platform,extract(epoch FROM created_at)::bigint AS made,NULL::bigint AS used
         FROM central_identity.chat_devices WHERE account_id=$1 ORDER BY id"
    } else {
        "SELECT id,NULL::text AS label,platform,extract(epoch FROM created_at)::bigint AS made,extract(epoch FROM last_used_at)::bigint AS used
         FROM central_identity.sign_in_devices WHERE account_id=$1 ORDER BY id"
    };
    tx.query_all_raw(statement(sql, vec![id.into()]))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|r| {
            Ok(Device {
                id: get::<Uuid>(r, "id")?.into_bytes(),
                label: get(r, "label")?,
                platform: get(r, "platform")?,
                created_at: get(r, "made")?,
                last_used_at: get(r, "used")?,
            })
        })
        .collect()
}

impl AccountStore {
    /// Called only following a successful password proof.
    /// # Errors
    /// Storage unavailable.
    pub async fn suspension(&self, credential: &Credential) -> Result<Option<Suspension>, Error> {
        restriction(
            &self.db,
            uuid(credential.identity.account),
            Some(credential.revision),
        )
        .await
    }

    /// Check again while holding the account lock for session issuance.
    pub(super) async fn admits(tx: &DatabaseTransaction, id: Uuid) -> Result<(), Error> {
        if restriction(tx, id, None).await?.is_some() {
            return Err(Error::Rejected);
        }
        Ok(())
    }

    /// Account access metadata. No key material or session identifiers.
    /// # Errors
    /// Missing role, account or storage.
    pub async fn access(&self, by: AdminSession<'_>, account: [u8; 16]) -> Result<Access, Error> {
        let id = uuid(account);
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        let r = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT {}, a.recovery_wrapped_master IS NOT NULL AS recovery
         FROM central_identity.accounts a WHERE a.id=$1",
                    admin::ACCOUNT_COLUMNS
                ),
                vec![id.into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let a = admin::account(&r)?;
        let sessions = tx
            .query_all_raw(statement(
                "SELECT kind, extract(epoch FROM created_at)::bigint AS made,
                    extract(epoch FROM expires_at)::bigint AS expires,
                    extract(epoch FROM proven_at)::bigint AS proven
               FROM central_identity.sessions WHERE account_id=$1
             UNION ALL
             SELECT 'play', extract(epoch FROM created_at)::bigint,
                    extract(epoch FROM expires_at)::bigint,
                    extract(epoch FROM proven_at)::bigint
               FROM central_identity.play_sessions WHERE account_id=$1
             ORDER BY kind, made LIMIT 500",
                vec![id.into()],
            ))
            .await
            .map_err(unavailable)?
            .iter()
            .map(|r| {
                Ok(Login {
                    kind: get(r, "kind")?,
                    created_at: get(r, "made")?,
                    expires_at: get(r, "expires")?,
                    proven_at: get(r, "proven")?,
                })
            })
            .collect::<Result<_, Error>>()?;
        let terms=tx.query_all_raw(statement("SELECT subject,version,extract(epoch FROM accepted_at)::bigint AS at
             FROM central_identity.terms_acceptances WHERE account_id=$1 ORDER BY accepted_at DESC,subject,version LIMIT 500",vec![id.into()])).await.map_err(unavailable)?
             .iter().map(|r|Ok(Acceptance{subject:get(r,"subject")?,version:get(r,"version")?,accepted_at:get(r,"at")?})).collect::<Result<_,Error>>()?;
        let access = Access {
            username: a.username,
            admin: a.admin,
            reset_until: a.reset_until,
            recovery: get(&r, "recovery")?,
            devices: devices(&tx, id, false).await?,
            sessions,
            chat_devices: devices(&tx, id, true).await?,
            terms,
            suspension: restriction(&tx, id, None).await?,
        };
        tx.commit().await.map_err(unavailable)?;
        Ok(access)
    }

    /// One day of heartbeat samples in pages of 500.
    /// # Errors
    /// Missing role or storage.
    pub async fn heartbeats(
        &self,
        by: AdminSession<'_>,
        gateway: [u8; 16],
        before: Option<i64>,
    ) -> Result<(Vec<Beat>, bool), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        let rows=tx.query_all_raw(statement(
            "SELECT (extract(epoch FROM seen_at)*1000000)::bigint AS at,version,players,games
             FROM central_identity.heartbeat_history WHERE gateway_id=$1 AND seen_at>=CURRENT_TIMESTAMP-interval '24 hours'
             AND ($2::bigint IS NULL OR (extract(epoch FROM seen_at)*1000000)::bigint<$2) ORDER BY seen_at DESC LIMIT 501",
             vec![uuid(gateway).into(),before.into()])).await.map_err(unavailable)?;
        let beats = rows
            .iter()
            .take(500)
            .map(|r| {
                Ok(Beat {
                    at: get(r, "at")?,
                    version: get(r, "version")?,
                    players: get(r, "players")?,
                    games: get(r, "games")?,
                })
            })
            .collect::<Result<_, Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        Ok((beats, rows.len() > 500))
    }

    /// Only administrators see future announcements.
    /// # Errors
    /// Missing role for the schedule, or storage unavailable.
    pub async fn announcements(&self, by: Option<AdminSession<'_>>) -> Result<Vec<Notice>, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        if let Some(admin) = by {
            Self::administrator(&tx, admin).await?;
        }
        let items=tx.query_all_raw(statement(
            "SELECT id,extract(epoch FROM begins_at)::bigint AS begins,extract(epoch FROM ends_at)::bigint AS ends,languages,important,body
             FROM central_identity.announcements WHERE ends_at>CURRENT_TIMESTAMP AND ($1 OR begins_at<=CURRENT_TIMESTAMP)
             ORDER BY important DESC,begins_at DESC,id LIMIT 100",vec![by.is_some().into()])).await.map_err(unavailable)?
             .iter().map(|r|Ok(Notice{id:get::<Uuid>(r,"id")?.into_bytes(),begins_at:get(r,"begins")?,ends_at:get(r,"ends")?,languages:get(r,"languages")?,important:get(r,"important")?,text:get(r,"body")?})).collect::<Result<_,Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        Ok(items)
    }

    /// Service measurements drawn from managed schemas only.
    /// # Errors
    /// Missing role or storage.
    pub async fn service_status(&self, by: AdminSession<'_>) -> Result<Status, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT pg_catalog.pg_database_size(current_database()) AS bytes,
                (SELECT extract(epoch FROM completed_at)::bigint FROM central_identity.sweep_status) AS swept",
                vec![],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        let largest = tx
            .query_all_raw(statement(
                "SELECT c.relname::text AS name,pg_catalog.pg_total_relation_size(c.oid) AS bytes
            FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace
            WHERE n.nspname='central_identity' AND c.relkind='r' ORDER BY bytes DESC,name LIMIT 10",
                vec![],
            ))
            .await
            .map_err(unavailable)?
            .iter()
            .map(|r| Ok((get(r, "name")?, get(r, "bytes")?)))
            .collect::<Result<_, Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        let pool = self.db.get_postgres_connection_pool();
        Ok(Status {
            last_sweep: get(&row, "swept")?,
            database_bytes: get(&row, "bytes")?,
            largest,
            pool_size: pool.size(),
            pool_idle: pool.num_idle(),
            ..Status::default()
        })
    }

    /// A change to a player. Only the exact sign-in name confirms erasure.
    /// # Errors
    /// Missing role or fresh proof, invalid state, self-target, AI or storage failure.
    pub async fn moderate(&self, by: AdminSession<'_>, change: &Change) -> Result<(), Error> {
        if !change.valid() {
            return Err(Error::Rejected);
        }
        let target = match change {
            Change::Suspend { account, .. }
            | Change::Reinstate { account }
            | Change::Rename { account, .. }
            | Change::Erase { account, .. } => uuid(*account),
            _ => return Err(Error::Rejected),
        };
        let (tx, actor) = self.acting_administrator_for(by, change.sign_in()).await?;
        if actor == target {
            return Err(Error::Rejected);
        }
        let row=tx.query_one_raw(statement(
            "SELECT username_key FROM central_identity.accounts a WHERE a.id=$1 AND a.credential IS NOT NULL
             AND NOT EXISTS(SELECT 1 FROM central_identity.ai_players p WHERE p.account_id=a.id) FOR UPDATE OF a",
             vec![target.into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
        let action = match change {
            Change::Rename { name, .. } => {
                tx.execute_raw(statement("UPDATE central_identity.accounts SET display_name=$2,display_name_at=clock_timestamp() WHERE id=$1",vec![target.into(),name.clone().into()])).await.map_err(|_|Error::Conflict)?;
                Action::Renamed
            }
            Change::Erase { confirmation, .. } => {
                if get::<String>(&row, "username_key")? != *confirmation {
                    return Err(Error::Rejected);
                }
                deletion::remove(&tx, target).await?;
                Action::AccountErased
            }
            Change::Suspend { until, reason, .. } => {
                tx.execute_raw(statement(
                    "DELETE FROM central_identity.suspensions WHERE account_id=$1",
                    vec![target.into()],
                ))
                .await
                .map_err(unavailable)?;
                tx.query_one_raw(statement(
                    "INSERT INTO central_identity.suspensions(account_id,reason,until_day)
                     SELECT $1,$2,$3::text::date WHERE $3::text IS NULL OR $3::text::date>(CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date RETURNING account_id",
                    vec![target.into(),reason.clone().into(),until.clone().into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
                super::report_tokens::hold_back(&tx, target).await?;
                super::web_play::end_all(&tx, target).await?;
                super::page::forget_codes(&tx, target).await?;
                super::devices::forget(&tx, target).await?;
                tx.execute_raw(statement(
                    "DELETE FROM central_identity.sessions WHERE account_id=$1",
                    vec![target.into()],
                ))
                .await
                .map_err(unavailable)?;
                Action::Suspended
            }
            Change::Reinstate { .. } => {
                tx.query_one_raw(statement("DELETE FROM central_identity.suspensions WHERE account_id=$1 RETURNING account_id",vec![target.into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
                Action::Reinstated
            }
            _ => return Err(Error::Rejected),
        };
        admin::audit(&tx, Some(actor), action, target).await?;
        tx.commit().await.map_err(unavailable)
    }

    /// Publish or withdraw a notice, change the season or withdraw a task.
    /// # Errors
    /// Missing role or proof, invalid transition or storage failure.
    pub async fn publish_change(
        &self,
        by: AdminSession<'_>,
        change: &Change,
    ) -> Result<Option<[u8; 16]>, Error> {
        if !change.valid() {
            return Err(Error::Rejected);
        }
        let (tx, actor) = self.acting_administrator_for(by, change.sign_in()).await?;
        let (action,query,made)=match change{
            Change::Announce{begins_at,ends_at,languages,important,text}=>(Action::Announced,statement(
                "INSERT INTO central_identity.announcements(begins_at,ends_at,languages,important,body)
                 SELECT to_timestamp($1::bigint),to_timestamp($2::bigint),$3,$4,$5 WHERE to_timestamp($2::bigint)>CURRENT_TIMESTAMP
                 AND (SELECT count(*) FROM central_identity.announcements WHERE ends_at>CURRENT_TIMESTAMP)<100 RETURNING id",
                 vec![(*begins_at).into(),(*ends_at).into(),languages.clone().into(),(*important).into(),text.clone().into()]),true),
            Change::Recall{announcement}=>(Action::Recalled,statement("DELETE FROM central_identity.announcements WHERE id=$1 RETURNING id",vec![uuid(*announcement).into()]),false),
            Change::BeginSeason{name}=>(Action::SeasonStarted,statement("SELECT id FROM central_identity.change_season($1,NULL,$2) AS id",vec![actor.into(),name.clone().into()]),true),
            Change::EndSeason{season}=>(Action::SeasonEnded,statement("SELECT id FROM central_identity.change_season($1,$2,NULL) AS id",vec![actor.into(),uuid(*season).into()]),false),
            Change::WithdrawTask{task}=>(Action::TaskWithdrawn,statement("UPDATE central_identity.challenges SET withdrawn=true WHERE id=$1 AND scope=0 AND NOT withdrawn RETURNING id",vec![uuid(*task).into()]),false),
            _=>return Err(Error::Rejected)
        };
        let row = tx
            .query_one_raw(query)
            .await
            .map_err(|_| Error::Conflict)?
            .ok_or(Error::Rejected)?;
        let id = get::<Uuid>(&row, "id")?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.audit_events(actor_kind,actor_account,action,detail)
            VALUES('admin',$1,$2,jsonb_build_object('id',$3::uuid))",
            vec![actor.into(), action.as_str().into(), id.into()],
        ))
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(made.then_some(id.into_bytes()))
    }
}
