//! The assistant's settings row (`docs/website/assistant-settings.md` §8, migration 000059):
//! read by an administrator and by the service, written by an
//! administrator with a fresh sign-in, audited. The provider's key arrives
//! here sealed for one host (central-crypto's `sealed`, done by the
//! identity service); this store never sees it in the clear and refuses a
//! save that would let a kept key follow the base URL to another host.
use super::{AccountStore, Action, Error, statement};
use central_api::assistant::settings::{ApiKind, Effort, Settings, TierSettings};
use sea_orm::{ConnectionTrait, QueryResult, TransactionTrait};
use std::fmt::Write as _;

/// The row as the store holds it.
pub struct StoredAssistant {
    /// The settings.
    pub settings: Settings,
    /// The key's seal and the host it is bound to, if a key is set.
    pub key: Option<SealedKey>,
    /// Raised by every save.
    pub revision: i64,
    /// When an administrator last saved, in Unix seconds.
    pub changed_at: Option<i64>,
}

/// A sealed key and what it is bound to.
pub struct SealedKey {
    /// The seal.
    pub sealed: Vec<u8>,
    /// The host it was entered for, which is the seal's associated data.
    pub host: String,
    /// When it was set, in Unix seconds.
    pub set_at: i64,
}

/// What a save does with the key.
pub enum KeyWrite {
    /// Keep the key, which must be bound to the new base URL's host.
    Keep,
    /// Store this seal, made for `host`, which must be the new base URL's.
    Set {
        /// The seal.
        sealed: Vec<u8>,
        /// The host it was sealed for.
        host: String,
    },
    /// Remove the key.
    Remove,
}

impl KeyWrite {
    const fn fate(&self) -> &'static str {
        match self {
            Self::Keep => "kept",
            Self::Set { .. } => "set",
            Self::Remove => "removed",
        }
    }
}

fn unavailable<E>(_: E) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

const SELECT: &str = "SELECT *, floor(extract(epoch FROM changed_at))::bigint AS changed,
     floor(extract(epoch FROM key_set_at))::bigint AS key_set
     FROM central_identity.assistant_settings";

fn tier(row: &QueryResult, name: &str) -> Result<TierSettings, Error> {
    let effort = get::<Option<String>>(row, &format!("{name}_effort"))?
        .map(|word| Effort::from_word(&word).ok_or(Error::Unavailable))
        .transpose()?;
    Ok(TierSettings {
        offered: get(row, &format!("{name}_offered"))?,
        effort,
        max_tokens: u32::try_from(get::<i32>(row, &format!("{name}_tokens"))?)
            .map_err(unavailable)?,
        within_secs: u16::try_from(get::<i16>(row, &format!("{name}_secs"))?)
            .map_err(unavailable)?,
    })
}

fn stored(row: &QueryResult) -> Result<StoredAssistant, Error> {
    let settings = Settings {
        enabled: get(row, "enabled")?,
        api: ApiKind::from_word(&get::<String>(row, "api")?).ok_or(Error::Unavailable)?,
        base_url: get(row, "base_url")?,
        model: get(row, "model")?,
        provider: get(row, "provider")?,
        tiers: [tier(row, "low")?, tier(row, "medium")?, tier(row, "high")?],
        daily_per_account: u16::try_from(get::<i16>(row, "daily_per_account")?)
            .map_err(unavailable)?,
        running: u8::try_from(get::<i16>(row, "running")?).map_err(unavailable)?,
        daily_all: u32::try_from(get::<i32>(row, "daily_all")?).map_err(unavailable)?,
    };
    let key = match (
        get::<Option<Vec<u8>>>(row, "key_sealed")?,
        get::<Option<String>>(row, "key_host")?,
        get::<Option<i64>>(row, "key_set")?,
    ) {
        (Some(sealed), Some(host), Some(set_at)) => Some(SealedKey {
            sealed,
            host,
            set_at,
        }),
        (None, None, None) => None,
        _ => return Err(Error::Unavailable),
    };
    Ok(StoredAssistant {
        settings,
        key,
        revision: get(row, "revision")?,
        changed_at: get(row, "changed")?,
    })
}

async fn read(db: &impl ConnectionTrait, lock: bool) -> Result<StoredAssistant, Error> {
    let sql = if lock {
        format!("{SELECT} FOR UPDATE")
    } else {
        SELECT.to_owned()
    };
    let row = db
        .query_one_raw(statement(&sql, vec![]))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    stored(&row)
}

/// The audit's detail: the numbers, the switches, the kind, the base URL's
/// host and what became of the key. Never the key, the path, the model or
/// the display name. Each string in it has a closed shape (the kind's and
/// the effort's words, and a host of `a-z 0-9 . - : [ ]` with its port that
/// `base_url_host` checked), so none needs escaping.
fn detail(settings: &Settings, host: &str, key: &KeyWrite) -> String {
    let mut text = format!(
        "{{\"enabled\":{},\"api\":\"{}\",\"host\":\"{host}\",\"key\":\"{}\",\"tiers\":[",
        settings.enabled,
        settings.api.word(),
        key.fate()
    );
    for (at, tier) in settings.tiers.iter().enumerate() {
        let effort = tier
            .effort
            .map_or_else(|| "null".to_owned(), |e| format!("\"{}\"", e.word()));
        let _ = write!(
            text,
            "{}{{\"offered\":{},\"effort\":{effort},\"max_tokens\":{},\"within_secs\":{}}}",
            if at == 0 { "" } else { "," },
            tier.offered,
            tier.max_tokens,
            tier.within_secs
        );
    }
    let _ = write!(
        text,
        "],\"daily_per_account\":{},\"running\":{},\"daily_all\":{}}}",
        settings.daily_per_account, settings.running, settings.daily_all
    );
    text
}

impl AccountStore {
    /// The row, for the administrator behind `browser`.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live browser session; storage
    /// failure.
    pub async fn admin_assistant_settings(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
    ) -> Result<StoredAssistant, Error> {
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, browser).await?;
        let data = read(&tx, false).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(data)
    }

    /// The account of the administrator `browser` signs in: whose requests
    /// of the day an ask for drafts is counted with, and whose jobs it may
    /// read (`docs/website/assistant.md` §"Drafts for AI players").
    ///
    /// # Errors
    /// `Rejected` without an administrator; storage failure.
    pub async fn administrator_account(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
    ) -> Result<[u8; 16], Error> {
        let (account, _) = Self::administrator(&self.db, browser).await?;
        Ok(account.into_bytes())
    }

    /// The row, for the service that offers the assistant.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn assistant_settings(&self) -> Result<StoredAssistant, Error> {
        read(&self.db, false).await
    }

    /// Save the settings and do `key` with the key, for the administrator
    /// behind `browser` with a fresh sign-in; audited. Answers the new
    /// revision.
    ///
    /// # Errors
    /// `Rejected` without a fresh administrator's session, for settings out
    /// of range, for a kept key whose host is not the new base URL's and for
    /// a seal made for another host; storage failure. The key is optional
    /// (owner, 4.12.2026): on without one asks the server without a key.
    pub async fn set_assistant_settings(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        settings: &Settings,
        key: KeyWrite,
    ) -> Result<i64, Error> {
        settings.check().map_err(|_| Error::Rejected)?;
        let host = settings.host().ok_or(Error::Rejected)?.to_owned();
        let (tx, actor) = self.acting_administrator_fresh(browser, true).await?;
        let current = read(&tx, true).await?;
        let (sealed, key_host, set_now) = match &key {
            KeyWrite::Keep => match current.key {
                Some(kept) if kept.host == host => (Some(kept.sealed), Some(kept.host), false),
                Some(_) => return Err(Error::Rejected),
                None => (None, None, false),
            },
            KeyWrite::Set {
                sealed,
                host: sealed_for,
            } if *sealed_for == host => (Some(sealed.clone()), Some(host.clone()), true),
            KeyWrite::Set { .. } => return Err(Error::Rejected),
            KeyWrite::Remove => (None, None, false),
        };
        let tier_value = |tier: &TierSettings| -> Result<[sea_orm::Value; 4], Error> {
            Ok([
                tier.offered.into(),
                tier.effort.map(|e| e.word().to_owned()).into(),
                i32::try_from(tier.max_tokens)
                    .map_err(|_| Error::Rejected)?
                    .into(),
                i16::try_from(tier.within_secs)
                    .map_err(|_| Error::Rejected)?
                    .into(),
            ])
        };
        let mut values = vec![
            settings.enabled.into(),
            settings.api.word().into(),
            settings.base_url.clone().into(),
            settings.model.clone().into(),
            settings.provider.clone().into(),
        ];
        for tier in &settings.tiers {
            values.extend(tier_value(tier)?);
        }
        values.extend([
            i16::try_from(settings.daily_per_account)
                .map_err(|_| Error::Rejected)?
                .into(),
            i16::from(settings.running).into(),
            i32::try_from(settings.daily_all)
                .map_err(|_| Error::Rejected)?
                .into(),
            sealed.into(),
            key_host.into(),
            set_now.into(),
            actor.into(),
        ]);
        let row = tx
            .query_one_raw(statement(
                "UPDATE central_identity.assistant_settings SET
                   enabled = $1, api = $2, base_url = $3, model = $4, provider = $5,
                   low_offered = $6, low_effort = $7, low_tokens = $8, low_secs = $9,
                   medium_offered = $10, medium_effort = $11, medium_tokens = $12, medium_secs = $13,
                   high_offered = $14, high_effort = $15, high_tokens = $16, high_secs = $17,
                   daily_per_account = $18, running = $19, daily_all = $20,
                   key_sealed = $21, key_host = $22,
                   key_set_at = CASE WHEN $21::bytea IS NULL THEN NULL
                                     WHEN $23 THEN pg_catalog.clock_timestamp()
                                     ELSE key_set_at END,
                   revision = revision + 1,
                   changed_at = pg_catalog.clock_timestamp(), changed_by = $24
                 RETURNING revision",
                values,
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        let revision: i64 = get(&row, "revision")?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.audit_events (actor_kind, actor_account, action, detail)
             VALUES ('admin', $1, $2, $3::jsonb)",
            vec![
                actor.into(),
                Action::AssistantSettingsChanged.as_str().into(),
                detail(settings, &host, &key).into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_audit_names_the_host_and_the_key_s_fate_and_nothing_secret() {
        let mut settings = Settings {
            model: "secret-model-name".into(),
            provider: "Hidden Name".into(),
            base_url: "https://api.deepseek.com/v1/private-path".into(),
            ..Settings::default()
        };
        settings.tiers[0].effort = None;
        let key = KeyWrite::Set {
            sealed: vec![0x5a; 64],
            host: "api.deepseek.com".into(),
        };
        let text = detail(&settings, "api.deepseek.com", &key);
        assert_eq!(
            text,
            "{\"enabled\":false,\"api\":\"deep_seek\",\"host\":\"api.deepseek.com\",\"key\":\"set\",\
             \"tiers\":[{\"offered\":true,\"effort\":null,\"max_tokens\":2048,\"within_secs\":20},\
             {\"offered\":true,\"effort\":\"medium\",\"max_tokens\":4096,\"within_secs\":45},\
             {\"offered\":true,\"effort\":\"high\",\"max_tokens\":8192,\"within_secs\":90}],\
             \"daily_per_account\":30,\"running\":8,\"daily_all\":2000}"
        );
        for absent in ["secret-model-name", "Hidden Name", "private-path", "ZZZZ"] {
            assert!(!text.contains(absent), "{absent}");
        }
        assert!(text.len() <= 1024);
        assert!(detail(&settings, "h.example", &KeyWrite::Keep).contains("\"key\":\"kept\""));
        assert!(detail(&settings, "h.example", &KeyWrite::Remove).contains("\"key\":\"removed\""));
    }
}
