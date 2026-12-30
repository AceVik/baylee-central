//! Own-account Telegram settings. Only digests go to the store.
use super::{
    AccountStore, Action, ConnectionTrait, Error, Token, TransactionTrait, Uuid, admin,
    social::unavailable, statement,
};
use central_api::admin::telegram::{Settings, State, Target};
use sea_orm::DatabaseTransaction;
mod queue;
pub use queue::{Batch, Outcome};

impl AccountStore {
    /// Set the configured bot before accepting requests. Changing or removing
    /// it ends all previous grants. Restarting the same bot preserves them.
    /// # Errors
    /// Database failure.
    pub async fn telegram_start(&self, bot: Option<i64>, version: &str) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let changed=tx.execute_raw(statement("UPDATE central_identity.telegram_state SET bot=$1, username=NULL,
            central_version=NULL,client_version=NULL,pause_until='-infinity' WHERE bot IS DISTINCT FROM $1",vec![bot.into()])).await.map_err(unavailable)?;
        if changed.rows_affected() != 0 {
            for table in ["telegram_targets", "telegram_codes"] {
                tx.execute_raw(statement(
                    &format!("DELETE FROM central_identity.{table}"),
                    vec![],
                ))
                .await
                .map_err(unavailable)?;
            }
        }
        if bot.is_some() {
            release(&tx, version, false).await?;
        }
        tx.commit().await.map_err(unavailable)
    }

    /// Save only a verified bot username, never a credential.
    /// # Errors
    /// Database failure or invalid name.
    pub async fn telegram_username(&self, name: &str) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "UPDATE central_identity.telegram_state SET username=$1 WHERE bot IS NOT NULL",
                vec![name.into()],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    /// Remember the client tag that the website actually offers.
    /// # Errors
    /// Database failure.
    pub async fn telegram_client_release(&self, version: &str) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        release(&tx, version, true).await?;
        tx.commit().await.map_err(unavailable)
    }

    /// Read or change only this browser administrator's own settings.
    /// # Errors
    /// Rejects stale sign-ins for changes, other sessions and invalid choices.
    pub async fn telegram_settings(
        &self,
        cookie: &Token,
        settings: Settings,
    ) -> Result<Option<State>, Error> {
        let reading = matches!(settings, Settings::Read);
        let (tx, actor) = if reading {
            let tx = self.db.begin().await.map_err(unavailable)?;
            let (actor, _) = Self::administrator(&tx, cookie).await?;
            (tx, actor)
        } else {
            self.acting_administrator(cookie).await?
        };
        let Some(row)=tx.query_one_raw(statement("SELECT username FROM central_identity.telegram_state WHERE bot IS NOT NULL AND username IS NOT NULL",vec![])).await.map_err(unavailable)? else {
            return if reading {Ok(None)} else {Err(Error::Rejected)};
        };
        let bot = row.try_get("", "username").map_err(unavailable)?;
        let mut issued = None;
        match settings {
            Settings::Read => (),
            Settings::Issue { channel, german } => {
                clear_code(&tx, actor, channel).await?;
                let code = Token::generate()?;
                tx.execute_raw(statement("INSERT INTO central_identity.telegram_codes(account_id,channel,german,digest) VALUES($1,$2,$3,$4)",
                    vec![actor.into(),channel.into(),german.into(),code.digest().to_vec().into()])).await.map_err(unavailable)?;
                issued = Some((code.hex().to_string(), channel));
            }
            Settings::Unlink { channel } => {
                clear_code(&tx, actor, channel).await?;
                tx.execute_raw(statement("DELETE FROM central_identity.telegram_targets WHERE account_id=$1 AND channel=$2",vec![actor.into(),channel.into()])).await.map_err(unavailable)?;
            }
            Settings::Save {
                channel,
                switches,
                german,
            } => {
                if !(0..=511).contains(&switches) {
                    return Err(Error::Rejected);
                }
                let changed=tx.execute_raw(statement("UPDATE central_identity.telegram_targets SET german=$3,switches=$4 WHERE account_id=$1 AND channel=$2",
                    vec![actor.into(),channel.into(),german.into(),switches.into()])).await.map_err(unavailable)?;
                if changed.rows_affected() != 1 {
                    return Err(Error::Rejected);
                }
            }
        }
        if !reading {
            prune(&tx, actor).await?;
            admin::audit(&tx, Some(actor), Action::TelegramChanged, actor).await?;
        }
        let targets=tx.query_all_raw(statement("SELECT channel,chat,german,mask,switches IS NULL AS automatic FROM central_identity.telegram_enabled WHERE account_id=$1 ORDER BY channel",vec![actor.into()]))
            .await.map_err(unavailable)?.iter().map(|r| Ok(Target{
                channel:r.try_get("","channel").map_err(unavailable)?,
                chat:r.try_get::<i64>("","chat").map_err(unavailable)?.to_string(),
                switches:r.try_get("","mask").map_err(unavailable)?,
                automatic:r.try_get("","automatic").map_err(unavailable)?,
                german:r.try_get("","german").map_err(unavailable)?,
            })).collect::<Result<_,Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Some(State {
            bot,
            targets,
            issued,
        }))
    }

    /// Ignore an unknown channel code before making any membership request.
    /// # Errors
    /// Database failure.
    pub async fn telegram_candidate(&self, code: &Token) -> Result<bool, Error> {
        Ok(self.db.query_one_raw(statement("SELECT 1 FROM central_identity.telegram_codes WHERE digest=$1 AND channel AND expires>clock_timestamp()",vec![code.digest().to_vec().into()])).await.map_err(unavailable)?.is_some())
    }

    /// Redeem a private start or a checked channel post, once, in the slot
    /// chosen by the administrator. Never move an existing destination.
    /// # Errors
    /// Database failure.
    pub async fn telegram_link(&self, chat: i64, code: &Token) -> Result<bool, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let digest = code.digest().to_vec();
        let Some(row)=tx.query_one_raw(statement("SELECT a.id FROM central_identity.accounts a JOIN central_identity.telegram_codes c ON c.account_id=a.id
            WHERE c.digest=$1 AND c.channel=$2 AND c.expires>clock_timestamp() FOR UPDATE OF a",
            vec![digest.clone().into(),(chat<0).into()])).await.map_err(unavailable)? else {return Ok(false)};
        let actor: Uuid = row.try_get("", "id").map_err(unavailable)?;
        let row=tx.query_one_raw(statement("WITH used AS (DELETE FROM central_identity.telegram_codes WHERE digest=$1 AND account_id=$2 AND expires>clock_timestamp() RETURNING account_id,channel,german)
            INSERT INTO central_identity.telegram_targets(account_id,channel,german,chat)
            SELECT account_id,channel,german,$3 FROM used ON CONFLICT DO NOTHING RETURNING id",
            vec![digest.into(),actor.into(),chat.into()])).await.map_err(unavailable)?;
        if row.is_none() {
            return Ok(false);
        }
        prune(&tx, actor).await?;
        admin::audit(&tx, Some(actor), Action::TelegramLinked, actor).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(true)
    }

    /// A block or removal received by long poll.
    /// # Errors
    /// Database failure.
    pub async fn telegram_blocked(&self, chat: i64) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        remove(&tx, chat, None).await?;
        tx.commit().await.map_err(unavailable)
    }
}

async fn prune(tx: &DatabaseTransaction, actor: Uuid) -> Result<(), Error> {
    tx.execute_raw(statement("DELETE FROM central_identity.telegram_jobs j USING central_identity.telegram_enabled t WHERE j.target=t.id AND t.account_id=$1 AND t.mask & j.event=0",vec![actor.into()])).await.map_err(unavailable)?;
    Ok(())
}

async fn remove(tx: &DatabaseTransaction, chat: i64, id: Option<Uuid>) -> Result<(), Error> {
    if let Some(row)=tx.query_one_raw(statement("DELETE FROM central_identity.telegram_targets WHERE chat=$1 AND ($2::uuid IS NULL OR id=$2) RETURNING account_id",vec![chat.into(),id.into()])).await.map_err(unavailable)? {
        let actor:Uuid=row.try_get("","account_id").map_err(unavailable)?;
        admin::audit(tx,None,Action::TelegramRemoved,actor).await?;
    }
    Ok(())
}

async fn clear_code(tx: &DatabaseTransaction, actor: Uuid, channel: bool) -> Result<(), Error> {
    tx.execute_raw(statement(
        "DELETE FROM central_identity.telegram_codes WHERE account_id=$1 AND channel=$2",
        vec![actor.into(), channel.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

async fn release(tx: &DatabaseTransaction, version: &str, client: bool) -> Result<(), Error> {
    let (column, event) = if client {
        ("client_version", 64)
    } else {
        ("central_version", 16)
    };
    tx.execute_raw(statement(&format!("WITH changed AS (
        UPDATE central_identity.telegram_state SET {column}=$1 WHERE bot IS NOT NULL AND {column} IS DISTINCT FROM $1
        RETURNING old.{column} AS previous)
        INSERT INTO central_identity.telegram_jobs(target,event,version)
        SELECT id,$2,$1 FROM central_identity.telegram_enabled,changed WHERE previous IS NOT NULL AND mask & $2 <> 0"),
        vec![version.into(),event.into()])).await.map_err(unavailable)?;
    Ok(())
}

/// Called only from the admission transaction after resolving a human seat.
/// Report admission serializes filings. A closed window is immutable even
/// when delivery of its notice has to wait.
pub(super) async fn report(
    tx: &DatabaseTransaction,
    intake: &central_api::reports::ReportIntake,
) -> Result<(), Error> {
    let signature = intake.signature();
    let event = if signature.is_some() { 8 } else { 4 };
    tx.execute_raw(statement("WITH grouped AS (
        UPDATE central_identity.telegram_jobs SET amount=amount+1
        WHERE event=8 AND signature=$1 AND created>statement_timestamp()-interval '1 hour' AND lease IS NULL
        RETURNING target)
        INSERT INTO central_identity.telegram_jobs(target,event,label,version,signature,due)
        SELECT t.id,$2,$3,left($4,128),$1,statement_timestamp()+CASE WHEN $2=8 THEN interval '1 hour' ELSE interval '0' END
        FROM central_identity.telegram_enabled t WHERE t.mask & $2<>0 AND NOT EXISTS (SELECT FROM grouped WHERE target=t.id)",
        vec![signature.into(),event.into(),intake.kind.as_str().into(),intake.build.as_ref().map(|b|b.version.clone()).into()])).await.map_err(unavailable)?;
    Ok(())
}
