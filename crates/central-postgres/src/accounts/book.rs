//! A cover belongs to one account. Only the owner sees the local id or
//! ranked version. The public projection joins on all three parts of the key.
use super::{
    AccountStore, Error, Session, profiles, proof::PLAY_END, ranked::boards, sessions::PLAYS,
    statement, tokens, uuid,
};
use central_api::{
    book::{
        Cover, DeckCover, DeckCovers, GatewayPlayer, PlayerDecks, PlayerSeasons, PublishedCover,
        valid_accounts, valid_covers,
    },
    profile,
    ranked::Id,
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

fn unavailable(_: impl Sized) -> Error {
    Error::Unavailable
}

fn column<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, Error> {
    row.try_get("", name).map_err(unavailable)
}

impl AccountStore {
    /// Public covers at the same instant as the profile check.
    ///
    /// # Errors
    /// As for [`Self::public_profile`].
    pub async fn player_decks(&self, handle: &str) -> Result<PlayerDecks, Error> {
        let tx = self.snapshot().await?;
        let (account, display_name, tag) = profiles::shown_account(&tx, handle).await?;
        let covers = published(&tx, account).await?;
        tx.commit().await.map_err(unavailable)?;
        let player = PlayerDecks {
            display_name,
            tag,
            covers,
        };
        player
            .valid_for(handle)
            .then_some(player)
            .ok_or(Error::Unavailable)
    }

    /// The newest seasons in which this player has a rating with play.
    ///
    /// # Errors
    /// As for [`Self::public_profile`].
    pub async fn player_seasons(&self, handle: &str) -> Result<PlayerSeasons, Error> {
        let tx = self.snapshot().await?;
        let (account, display_name, tag) = profiles::shown_account(&tx, handle).await?;
        let covers = published(&tx, account).await?;
        let seasons = boards::played_seasons(&tx, account, covers).await?;
        tx.commit().await.map_err(unavailable)?;
        let player = PlayerSeasons {
            display_name,
            tag,
            seasons,
        };
        player
            .valid_for(handle)
            .then_some(player)
            .ok_or(Error::Unavailable)
    }

    /// The session owner's download and editing copy.
    ///
    /// # Errors
    /// Refuses a missing or expired session and storage failure.
    pub async fn own_deck_covers(&self, session: Session<'_>) -> Result<DeckCovers, Error> {
        let tx = self.snapshot().await?;
        let (account, _) = tokens::owner(&tx, session, false).await?;
        let revision = revision(&tx, account).await?;
        let rows = tx.query_all_raw(statement(&format!(
            "SELECT {FIELDS},c.local_id::text AS local_id,encode(c.version,'hex') AS fingerprint
             FROM central_identity.deck_covers c WHERE c.account_id=$1 ORDER BY c.position LIMIT 100"
        ), vec![account.into()])).await.map_err(unavailable)?;
        let covers = rows
            .iter()
            .map(|row| {
                Ok(DeckCover {
                    id: column(row, "local_id")?,
                    fingerprint: column(row, "fingerprint")?,
                    cover: cover(row)?,
                })
            })
            .collect::<Result<_, Error>>()?;
        tx.commit().await.map_err(unavailable)?;
        let list = DeckCovers { revision, covers };
        list.valid().then_some(list).ok_or(Error::Unavailable)
    }

    /// Replace the session owner's covers under the profile switch's lock.
    ///
    /// # Errors
    /// Rejects invalid covers, private profiles, AI sessions and expired
    /// sessions. A stale revision conflicts. A failed write rolls back.
    pub async fn put_deck_covers(
        &self,
        session: Session<'_>,
        expected: u64,
        covers: &[DeckCover],
    ) -> Result<u64, Error> {
        if !valid_covers(covers) || i64::try_from(expected).is_err() {
            return Err(Error::Rejected);
        }
        let body = String::from_utf8(central_api::encode(&covers)?).map_err(unavailable)?;
        let tx = self.db.begin().await.map_err(unavailable)?;
        let (account, _) = tokens::owner(&tx, session, true).await?;
        let row = tx
            .query_one_raw(statement(
                "SELECT (clock_timestamp() AT TIME ZONE 'UTC')::date - DATE '1970-01-01' AS today
             FROM central_identity.accounts a WHERE a.id=$1 AND a.public_profile
             AND NOT EXISTS (SELECT FROM central_identity.ai_players p WHERE p.account_id=a.id)",
                vec![account.into()],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        let today = u32::try_from(column::<i32>(&row, "today")?).map_err(unavailable)?;
        if covers
            .iter()
            .any(|entry| entry.cover.last_played.is_some_and(|day| day > today))
        {
            return Err(Error::Rejected);
        }
        if revision(&tx, account).await? != expected {
            return Err(Error::Conflict);
        }
        let row = tx.query_one_raw(statement(
            "INSERT INTO central_identity.deck_cover_lists AS l(account_id,revision) VALUES ($1,1)
             ON CONFLICT(account_id) DO UPDATE SET revision=l.revision+1 RETURNING revision",
            vec![account.into()]
        )).await.map_err(unavailable)?.ok_or(Error::Unavailable)?;
        let new = u64::try_from(column::<i64>(&row, "revision")?).map_err(unavailable)?;
        tx.execute_raw(statement(
            "DELETE FROM central_identity.deck_covers WHERE account_id=$1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
        tx.execute_raw(statement(
            "INSERT INTO central_identity.deck_covers
             (account_id,position,local_id,version,name,format,colours,commander,partner,printing,last_played)
             SELECT $1,n,(e->>'id')::uuid,decode(e->>'fingerprint','hex'),c->>'name',c->>'format',
                 (c->>'colours')::smallint,(c->'commanders'->>0)::uuid,(c->'commanders'->>1)::uuid,
                 (c->>'printing')::uuid,(c->>'last_played')::integer
             FROM jsonb_array_elements($2::text::jsonb) WITH ORDINALITY AS items(e,n)
             CROSS JOIN LATERAL (SELECT e->'cover' AS c) fields",
            vec![account.into(),body.into()]
        )).await.map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(new)
    }
}

async fn revision(tx: &DatabaseTransaction, account: Uuid) -> Result<u64, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT revision FROM central_identity.deck_cover_lists WHERE account_id=$1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
    row.map_or(Ok(0), |row| {
        u64::try_from(column::<i64>(&row, "revision")?).map_err(unavailable)
    })
}

const FIELDS: &str =
    "c.name,c.format,c.colours,c.commander::text,c.partner::text,c.printing::text,c.last_played";

fn cover(row: &QueryResult) -> Result<Cover, Error> {
    Ok(Cover {
        name: column(row, "name")?,
        format: column::<String>(row, "format")?
            .parse()
            .map_err(unavailable)?,
        colours: u8::try_from(column::<i16>(row, "colours")?).map_err(unavailable)?,
        commanders: [
            column::<Option<String>>(row, "commander")?,
            column(row, "partner")?,
        ]
        .into_iter()
        .flatten()
        .collect(),
        printing: column(row, "printing")?,
        last_played: column::<Option<i32>>(row, "last_played")?
            .map(u32::try_from)
            .transpose()
            .map_err(unavailable)?,
    })
}

async fn published(tx: &DatabaseTransaction, account: Uuid) -> Result<Vec<PublishedCover>, Error> {
    let rows = tx
        .query_all_raw(statement(
            &format!(
                "SELECT {FIELDS},v.public_id FROM central_identity.deck_covers c
         LEFT JOIN central_identity.ranked_deck_versions v USING(account_id,format,version)
         WHERE c.account_id=$1 ORDER BY c.position LIMIT 100"
            ),
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
    rows.iter()
        .map(|r| {
            Ok(PublishedCover {
                deck: column::<Option<Vec<u8>>>(r, "public_id")?
                    .map(TryInto::try_into)
                    .transpose()
                    .map_err(unavailable)?,
                cover: cover(r)?,
            })
        })
        .collect()
}

impl AccountStore {
    /// Public names among the asking gateway's own admissions and games.
    /// Both the gateway and its streams come from the verified credential.
    /// The official bridge can admit at configured origins before listing.
    /// Play sessions and finished games always require an actual gateway ID.
    ///
    /// # Errors
    /// Refuses malformed sets and storage failures.
    pub async fn gateway_players(
        &self,
        gateway: Option<Id>,
        origins: &[String],
        accounts: &[Id],
    ) -> Result<Vec<GatewayPlayer>, Error> {
        if !valid_accounts(accounts) {
            return Err(Error::Rejected);
        }
        let ids: Vec<_> = accounts.iter().copied().map(uuid).collect();
        let public = profiles::PUBLIC;
        let rows = self.db.query_all_raw(statement(&format!(
            "SELECT a.id,a.display_name,a.tag FROM unnest($1::uuid[]) WITH ORDINALITY asked(id,n)
             JOIN central_identity.accounts a ON a.id=asked.id
             LEFT JOIN central_identity.gateways g ON
               (CASE WHEN $2::uuid IS NULL THEN g.official ELSE NOT g.official AND g.id=$2 END)
               AND g.origin=ANY($3)
             WHERE ($2::uuid IS NULL OR g.id IS NOT NULL) AND g.deleted_at IS NULL
             AND {public} AND a.display_name IS NOT NULL AND a.tag IS NOT NULL
             AND NOT EXISTS (SELECT FROM central_identity.gateway_approvals b WHERE b.gateway_id=g.id AND NOT b.enabled)
             AND (EXISTS (SELECT FROM central_identity.sessions s
                      JOIN central_identity.gateway_sids k ON k.session_digest=s.digest
                      WHERE s.account_id=a.id AND s.credential_revision=a.credential_revision AND {PLAYS}
                        AND k.stream=ANY($3) AND ($2::uuid IS NULL OR k.stream=g.origin) AND k.purpose='admit'
                        AND s.expires_at>clock_timestamp() AND {PLAY_END}>clock_timestamp())
               OR EXISTS (SELECT FROM central_identity.play_sessions p
                      WHERE p.account_id=a.id AND p.gateway_id=g.id AND p.credential_revision=a.credential_revision
                        AND p.expires_at>clock_timestamp())
               OR EXISTS (SELECT FROM central_identity.ranked_matches m WHERE m.host_id=g.id
                      AND (m.account_a=a.id OR m.account_b=a.id) AND m.state='finished'))
             ORDER BY asked.n LIMIT 8"
        ),vec![ids.into(),gateway.map(uuid).into(),origins.to_vec().into()])).await.map_err(unavailable)?;
        rows.iter()
            .map(|r| {
                let (Some(name), Some(tag)) = profiles::columns(r)? else {
                    return Err(Error::Unavailable);
                };
                Ok(GatewayPlayer {
                    account: column::<Uuid>(r, "id")?.into_bytes(),
                    handle: profile::handle(&name, tag),
                })
            })
            .collect()
    }
}
