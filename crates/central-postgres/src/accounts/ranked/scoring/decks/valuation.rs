//! Both live registration and a read-only preview value a new list here.
use super::super::{api, boards, published, rules};
use super::{Career, DatabaseTransaction, Error, Pool, get, statement, unavailable};
use sea_orm::{ConnectionTrait, QueryResult, prelude::Uuid};

pub(super) struct Quote {
    pub(super) elo: i32,
    pub(super) credit: i16,
    pub(super) root: Option<Vec<u8>>,
    loss: i32,
    changed: u16,
    size: u16,
}

pub(super) async fn known(
    db: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    pool: &Pool,
) -> Result<Option<QueryResult>, Error> {
    db.query_one_raw(statement(
        "SELECT * FROM central_identity.ranked_deck_ratings WHERE account_id=$1 AND format=$2 AND version=$3
         ORDER BY last_at DESC,season_id DESC LIMIT 1",vec![account.into(),format.into(),pool.version.clone().into()],
    )).await.map_err(unavailable)
}

pub(super) async fn inherit(
    db: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    pool: &Pool,
    pending_cut: Option<Uuid>,
) -> Result<Option<Quote>, Error> {
    // Live settlement freezes the previous season before registration. A preview
    // sees the identical new reference set even before the owner's first game
    // of the new season, without promoting or updating any stored version.
    // Elo can only come from an established reference. For placement, a
    // rebuild outside every reference can start a separate family. A small
    // edit contributes progress, but never moves that family's origin.
    let row=db.query_one_raw(statement(
        "WITH cut AS MATERIALIZED (
         SELECT d.version,d.elo FROM central_identity.ranked_deck_ratings d
         WHERE d.season_id=$5 AND d.account_id=$1 AND d.format=$2 AND d.season_games>=40
         ), refs AS (
         SELECT v.cards,v.copies,v.version,LEAST(v.elo,v.anchor) AS base FROM central_identity.ranked_deck_versions v
         WHERE v.account_id=$1 AND v.format=$2 AND v.anchor IS NOT NULL AND NOT EXISTS
             (SELECT 1 FROM cut WHERE cut.version=v.version)
         UNION ALL SELECT v.cards,v.copies,v.version,LEAST(v.elo,cut.elo) FROM cut
         JOIN central_identity.ranked_deck_versions v ON v.account_id=$1 AND v.format=$2 AND v.version=cut.version
         ), candidates AS MATERIALIZED (
            SELECT v.version,v.base, GREATEST(v.copies,$4::integer) AS size, overlap.shared
            FROM (
                SELECT * FROM refs
                UNION ALL
                SELECT p.cards,p.copies,p.version,NULL::integer FROM central_identity.ranked_deck_versions p
                WHERE p.account_id=$1 AND p.format=$2 AND p.anchor IS NULL AND p.placement_root IS NULL
                    AND NOT EXISTS (SELECT 1 FROM cut WHERE cut.version=p.version)
            ) v CROSS JOIN LATERAL (
                SELECT COALESCE(SUM(LEAST(e.value::integer,
                    COALESCE((v.cards->>e.key)::integer,0))),0)::integer AS shared
                FROM jsonb_each_text($3::jsonb) e
            ) overlap
         ), price AS (
            SELECT * FROM candidates WHERE base IS NOT NULL
            ORDER BY shared::numeric/size DESC,base,version LIMIT 1
         ), family AS (
            SELECT version FROM candidates WHERE shared*4 >= size
            ORDER BY (base IS NULL),shared::numeric/size DESC,base,version LIMIT 1
         )
         SELECT price.base,price.size,price.shared,family.version AS root,
             (SELECT COALESCE(MAX(LEAST(10,LEAST(d.games,10)+d.placement_credit)),0)::smallint
              FROM central_identity.ranked_deck_versions v
              JOIN central_identity.ranked_deck_ratings d USING (account_id,format,version)
              WHERE v.account_id=$1 AND v.format=$2 AND
                  (v.version=family.version OR v.placement_root=family.version)) AS credit
         FROM price LEFT JOIN family ON true",
        vec![account.into(),format.into(),pool.counts.as_str().into(),pool.copies.into(),pending_cut.into()],
    )).await.map_err(unavailable)?;
    row.map(|row| {
        let size = u16::try_from(get::<i32>(&row, "size")?).map_err(unavailable)?;
        let shared = u16::try_from(get::<i32>(&row, "shared")?).map_err(unavailable)?;
        let changed = size.checked_sub(shared).ok_or(Error::Unavailable)?;
        let base: i32 = get(&row, "base")?;
        let elo = rules::deck_start(base, f64::from(changed) / f64::from(size));
        Ok(Quote {
            elo,
            credit: get(&row, "credit")?,
            root: get(&row, "root")?,
            loss: base - elo,
            changed,
            size,
        })
    })
    .transpose()
}

pub(in super::super::super) async fn preview(
    db: &DatabaseTransaction,
    account: Uuid,
    format: api::Format,
    entries: &[api::PoolEntry],
) -> Result<api::DeckPreview, Error> {
    let pool = Pool::from_entries(entries)?;
    let scope=db.query_one_raw(statement(
        "SELECT s.id,transaction_timestamp() AS now,
         (SELECT r.season_id FROM central_identity.ranked_ratings r WHERE r.account_id=$1 AND r.format=$2
          ORDER BY r.last_at DESC,r.season_id DESC LIMIT 1) AS last_season
         FROM central_identity.ranked_seasons s WHERE s.starts_at<=transaction_timestamp() AND
         (s.ends_at IS NULL OR s.ends_at>transaction_timestamp())",
        vec![account.into(),format.as_str().into()],
    )).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
    let season: Uuid = get(&scope, "id")?;
    let now = get(&scope, "now")?;
    let copies = u16::try_from(pool.copies).map_err(unavailable)?;
    if let Some(row) = known(db, account, format.as_str(), &pool).await? {
        let career = Career::deck(&row)?;
        let elo = get(&row, "elo")?;
        let place =
            boards::deck_champion_place(db, season, format.as_str(), account, &pool.version)
                .await?;
        return Ok(api::DeckPreview {
            format,
            source: api::PreviewSource::Recorded,
            elo,
            edit_loss: 0,
            rank: published(&career, elo, now, place)?,
            placement_games: u8::try_from(career.progress().min(10)).map_err(unavailable)?,
            changed_copies: 0,
            compared_copies: copies,
        });
    }
    let last: Option<Uuid> = get(&scope, "last_season")?;
    let quote = inherit(
        db,
        account,
        format.as_str(),
        &pool,
        last.filter(|id| *id != season),
    )
    .await?;
    let credit = quote.as_ref().map_or(0, |q| q.credit);
    let career = Career {
        credit,
        ..Career::fresh(now)
    };
    let (source, elo, edit_loss, changed_copies, compared_copies) =
        quote.map_or((api::PreviewSource::New, 1500, 0, 0, copies), |q| {
            (
                api::PreviewSource::Inherited,
                q.elo,
                q.loss,
                q.changed,
                q.size,
            )
        });
    Ok(api::DeckPreview {
        format,
        source,
        elo,
        edit_loss,
        rank: published(&career, elo, now, None)?,
        placement_games: u8::try_from(credit).map_err(unavailable)?,
        changed_copies,
        compared_copies,
    })
}
