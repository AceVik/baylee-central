//! Optional account details. Only a registration supplies first-page data.
//! Session kind and account always come from the listener and the live session.
use super::{AccountStore, AdminSession, Error, Session, SessionOf, proof::fresh, statement, uuid};
use central_api::{
    about::{Age, Answers, ClientInfo, Details, Visit, campaign, host, language},
    admin::countries::Country,
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

mod people;

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn get<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

const TODAY: &str = "(CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date";

pub(super) async fn registration(
    tx: &DatabaseTransaction,
    id: Uuid,
    visit: Visit,
    country: Option<Country>,
    browser: Option<String>,
) -> Result<(), Error> {
    let a = visit.answers;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.account_about (account_id,registered_by,country,
         page_language,browser_language,referring_host,campaign,source,words,birth)
         VALUES ($1,'website',$2,$3,$4,$5,$6,$7,$8,$9::text::date)",
        vec![
            id.into(),
            country.map(String::from).into(),
            visit
                .page_language
                .filter(|s| {
                    matches!(
                        s.as_str(),
                        "en" | "de"
                            | "es"
                            | "fr"
                            | "it"
                            | "pt-br"
                            | "ru"
                            | "ja"
                            | "ko"
                            | "zh-hans"
                            | "zh-hant"
                    )
                })
                .into(),
            browser.filter(|s| language(s)).into(),
            visit.referring_host.filter(|s| host(s)).into(),
            visit.campaign.filter(|s| campaign(s)).into(),
            a.source.into(),
            a.words.into(),
            a.birth.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    active(tx, id).await
}

async fn active(tx: &DatabaseTransaction, id: Uuid) -> Result<(), Error> {
    tx.execute_raw(statement(
        &format!(
            "INSERT INTO central_identity.account_days VALUES ($1,{TODAY}) ON CONFLICT DO NOTHING"
        ),
        vec![id.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

impl AccountStore {
    /// Apply the service document's switch to this store.
    #[must_use]
    pub const fn with_about_you(mut self, on: bool) -> Self {
        self.about_you = on;
        self
    }

    /// Whether account details are collected.
    #[must_use]
    pub const fn offers_about(&self) -> bool {
        self.about_you
    }

    fn enabled(&self) -> Result<(), Error> {
        self.about_you.then_some(()).ok_or(Error::Rejected)
    }

    /// Check voluntary answers against the database's UTC day.
    /// # Errors
    /// Disabled or storage unavailable.
    pub async fn check_answers(&self, a: &mut Answers) -> Result<Age, Error> {
        self.enabled()?;
        let today = if a.birth.is_some() {
            let row = self
                .db
                .query_one_raw(statement(
                    &format!("SELECT to_char({TODAY},'YYYY-MM-DD') AS today"),
                    vec![],
                ))
                .await
                .map_err(unavailable)?
                .ok_or(Error::Unavailable)?;
            get::<String>(&row, "today")?
        } else {
            String::new()
        };
        Ok(a.check(&today))
    }

    pub(super) async fn signed_in(
        &self,
        tx: &DatabaseTransaction,
        id: Uuid,
        kind: SessionOf,
        password: Option<Country>,
    ) -> Result<(), Error> {
        if !self.about_you {
            return Ok(());
        }
        let surface = match kind {
            SessionOf::Browser => "website",
            SessionOf::Native => "client",
            SessionOf::Page => "play",
        };
        tx.execute_raw(statement(
            "INSERT INTO central_identity.account_about AS p
             (account_id,signed_in_by,last_country,first_sign_in) VALUES ($1,$2,$3,CURRENT_TIMESTAMP)
             ON CONFLICT (account_id) DO UPDATE SET signed_in_by=$2,
             last_country=CASE WHEN $4 THEN $3 ELSE p.last_country END,
             first_sign_in=COALESCE(p.first_sign_in,EXCLUDED.first_sign_in)",
            vec![id.into(),surface.into(),password.map(String::from).into(),password.is_some().into()],
        )).await.map_err(unavailable)?;
        active(tx, id).await
    }

    /// Record activity once per UTC day for a live player session.
    /// # Errors
    /// Storage unavailable. No row for an unknown session.
    pub async fn active_day(&self, session: Session<'_>) -> Result<(), Error> {
        self.enabled()?;
        self.db
            .execute_raw(statement(
                &format!(
                    "INSERT INTO central_identity.account_days
             SELECT a.id,{TODAY} FROM central_identity.accounts a JOIN central_identity.sessions s
             ON s.account_id=a.id AND s.credential_revision=a.credential_revision
             WHERE s.digest=$1 AND s.kind=$2 AND s.expires_at>pg_catalog.clock_timestamp()
             AND a.credential IS NOT NULL AND NOT EXISTS
             (SELECT 1 FROM central_identity.ai_players ai WHERE ai.account_id=a.id)
             ON CONFLICT DO NOTHING"
                ),
                vec![session.digest().to_vec().into(), session.kind().into()],
            ))
            .await
            .map_err(unavailable)?;
        Ok(())
    }

    async fn owner(
        &self,
        tx: &DatabaseTransaction,
        session: Session<'_>,
        download: bool,
    ) -> Result<Uuid, Error> {
        self.enabled()?;
        if session.of() == SessionOf::Page {
            return Err(Error::Rejected);
        }
        let condition = if download { fresh(30) } else { "TRUE".into() };
        let row = tx
            .query_one_raw(statement(
                &format!(
                    "SELECT a.id FROM central_identity.accounts a JOIN central_identity.sessions s
             ON a.id=s.account_id AND s.credential_revision=a.credential_revision
             WHERE s.digest=$1 AND s.kind=$2 AND a.credential IS NOT NULL
             AND s.expires_at>pg_catalog.clock_timestamp() AND {condition}
             AND NOT EXISTS (SELECT 1 FROM central_identity.ai_players ai WHERE ai.account_id=a.id)
             FOR SHARE OF a,s"
                ),
                vec![session.digest().to_vec().into(), session.kind().into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        get(&row, "id")
    }

    /// Read the session's own answers.
    /// # Errors
    /// Disabled, wrong session or storage failure.
    pub async fn answers(&self, session: Session<'_>) -> Result<Answers, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let id = self.owner(&tx, session, false).await?;
        let row=tx.query_one_raw(statement(
            "SELECT source,words,to_char(birth,'YYYY-MM-DD') AS birth FROM central_identity.account_about WHERE account_id=$1",
            vec![id.into()])).await.map_err(unavailable)?;
        let answers = row.as_ref().map(answers).transpose()?.unwrap_or_default();
        tx.commit().await.map_err(unavailable)?;
        Ok(answers)
    }

    /// Replace the session's own answers together, clearing omitted fields.
    /// # Errors
    /// Disabled, wrong session or storage failure.
    pub async fn save_answers(&self, session: Session<'_>, mut a: Answers) -> Result<Age, Error> {
        let checked = self.check_answers(&mut a).await?;
        let tx = self.db.begin().await.map_err(unavailable)?;
        let id = self.owner(&tx, session, false).await?;
        if checked != Age::Valid {
            return Ok(checked);
        }
        tx.execute_raw(statement(
            "INSERT INTO central_identity.account_about (account_id,source,words,birth)
             VALUES ($1,$2,$3,$4::text::date) ON CONFLICT (account_id)
             DO UPDATE SET source=$2,words=$3,birth=EXCLUDED.birth",
            vec![id.into(), a.source.into(), a.words.into(), a.birth.into()],
        ))
        .await
        .map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Age::Valid)
    }

    /// Accept only an installed client's bounded report.
    /// # Errors
    /// Disabled, invalid report, wrong session or storage failure.
    pub async fn client_info(&self, session: Session<'_>, client: ClientInfo) -> Result<(), Error> {
        if session.of() != SessionOf::Native || !client.valid() {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        let id = self.owner(&tx, session, false).await?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.account_about (account_id,client_language,system,machine,version)
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (account_id)
             DO UPDATE SET client_language=$2,system=$3,machine=$4,version=$5",
            vec![id.into(),client.language.into(),client.system.into(),client.machine.into(),client.version.into()])).await.map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)
    }

    /// Extra dataset under the same proof rule as the account export.
    /// # Errors
    /// Disabled, wrong or stale session, storage failure.
    pub async fn download_about(&self, session: Session<'_>) -> Result<Details, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let id = self.owner(&tx, session, true).await?;
        let data = details(&tx, id).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(data)
    }

    /// One account's panel.
    /// # Errors
    /// Disabled, wrong role, unknown account or storage failure.
    pub async fn admin_about(
        &self,
        by: impl Into<AdminSession<'_>>,
        target: [u8; 16],
    ) -> Result<Details, Error> {
        self.enabled()?;
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, by).await?;
        let data = details(&tx, uuid(target)).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(data)
    }
}

fn answers(row: &QueryResult) -> Result<Answers, Error> {
    Ok(Answers {
        source: get(row, "source")?,
        words: get(row, "words")?,
        birth: get(row, "birth")?,
    })
}

async fn details(tx: &DatabaseTransaction, id: Uuid) -> Result<Details, Error> {
    let row=tx.query_one_raw(statement(&format!(
        "SELECT p.country,p.last_country,p.registered_by,p.page_language,p.browser_language,
         p.referring_host,p.campaign,p.source,p.words,to_char(p.birth,'YYYY-MM-DD') AS birth,p.signed_in_by,
         floor(extract(epoch FROM p.first_sign_in))::bigint AS first_sign_in,
         p.client_language,p.system,p.machine,p.version,
         ARRAY(SELECT to_char(d.day,'YYYY-MM-DD') FROM central_identity.account_days d
               WHERE d.account_id=a.id AND d.day BETWEEN {TODAY}-399 AND {TODAY} ORDER BY d.day) AS days
         FROM central_identity.accounts a LEFT JOIN central_identity.account_about p ON p.account_id=a.id
         WHERE a.id=$1"),vec![id.into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
    let client = match get::<Option<String>>(&row, "client_language")? {
        Some(language) => Some(ClientInfo {
            language,
            system: get(&row, "system")?,
            machine: get(&row, "machine")?,
            version: get(&row, "version")?,
        }),
        None => None,
    };
    Ok(Details {
        visit: Visit {
            page_language: get(&row, "page_language")?,
            referring_host: get(&row, "referring_host")?,
            campaign: get(&row, "campaign")?,
            answers: answers(&row)?,
        },
        registered_by: get(&row, "registered_by")?,
        country: get(&row, "country")?,
        browser_language: get(&row, "browser_language")?,
        last_country: get(&row, "last_country")?,
        signed_in_by: get(&row, "signed_in_by")?,
        first_sign_in: get(&row, "first_sign_in")?,
        client,
        days: get(&row, "days")?,
    })
}
