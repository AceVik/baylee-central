//! Both live registration and a read-only preview value a new list here.
use super::super::super::placement;
use super::super::{api, boards, published, rules};
use super::{Career, DatabaseTransaction, Error, Pool, basics, get, statement, unavailable};
use sea_orm::{ConnectionTrait, QueryResult, prelude::Uuid};

pub(super) async fn known(
    db: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    pool: &Pool,
) -> Result<Option<QueryResult>, Error> {
    db.query_one_raw(statement(
        // A version's own row holds the rating; its latest season the record.
        "SELECT d.*,COALESCE(u.games,0) AS uncounted,v.elo AS current_elo,COALESCE(o.owed,0) AS owed,
             CASE WHEN l.start IS NOT NULL THEN l.head END AS head,l.start,COALESCE(h.lost,0) AS lost
         FROM central_identity.ranked_deck_ratings d
         JOIN central_identity.ranked_deck_versions v USING (account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_uncounted u USING (season_id,account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_deductions o USING (account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_lines l USING (account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_lines h ON (h.account_id,h.format,h.version)=(l.account_id,l.format,l.head)
         WHERE d.account_id=$1 AND d.format=$2 AND d.version=$3
         ORDER BY d.last_at DESC,d.season_id DESC LIMIT 1",
        vec![account.into(), format.into(), pool.version.clone().into()],
    ))
    .await
    .map_err(unavailable)
}

/// A version's key in the store.
pub(super) type Version = [u8; 32];

/// Every version the account has played in this format, compared with `pool`.
///
/// Live settlement freezes the previous season before registration. A preview
/// passes that season as `pending_cut` and sees the identical references even
/// before the owner's first game of the new season, without updating any
/// stored version.
pub(super) async fn relatives(
    db: &DatabaseTransaction,
    account: Uuid,
    format: &str,
    pool: &Pool,
    pending_cut: Option<Uuid>,
) -> Result<Vec<rules::Relative<Version>>, Error> {
    let progress = placement::progress("d");
    db.query_all_raw(statement(
        &format!("SELECT v.version,v.placement_root,v.elo,COALESCE(o.owed,0) AS owed,CASE WHEN cut.version IS NULL THEN v.anchor ELSE v.elo END AS anchor,
             record.progress,record.played,overlap.shared,
             GREATEST($4::integer,v.copies-basic.copies) AS copies,
             COALESCE(l.head,v.version) AS head,COALESCE(h.lost,0) AS lost,GREATEST(0,COALESCE(l.start-v.elo,0)) AS behind
         FROM central_identity.ranked_deck_versions v
         LEFT JOIN central_identity.ranked_deck_deductions o USING (account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_lines l USING (account_id,format,version)
         LEFT JOIN central_identity.ranked_deck_lines h ON (h.account_id,h.format,h.version)=(l.account_id,l.format,l.head)
         LEFT JOIN central_identity.ranked_deck_ratings cut ON cut.season_id=$5 AND cut.season_games>=40
             AND (cut.account_id,cut.format,cut.version)=(v.account_id,v.format,v.version)
         CROSS JOIN LATERAL (
             SELECT COALESCE(SUM(LEAST(e.value::integer,
                 COALESCE((v.cards->>e.key)::integer,0))),0)::integer AS shared
             FROM jsonb_each_text($3::jsonb) e) overlap
         CROSS JOIN LATERAL (
             SELECT COALESCE(SUM((v.cards->>b)::integer),0)::integer AS copies
             FROM pg_catalog.string_to_table($6::text,',') b) basic
         CROSS JOIN LATERAL (
             SELECT COALESCE(MAX(LEAST(10,{progress})),0)::integer AS progress,
                 COALESCE((EXTRACT(EPOCH FROM MAX(d.last_at))*1000000)::bigint,0) AS played
             FROM central_identity.ranked_deck_ratings d
             WHERE (d.account_id,d.format,d.version)=(v.account_id,v.format,v.version)) record
         WHERE v.account_id=$1 AND v.format=$2"),
        vec![
            account.into(),
            format.into(),
            pool.compared.as_str().into(),
            pool.compared_copies.into(),
            pending_cut.into(),
            basics::keys().join(",").into(),
        ],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(relative)
    .collect()
}

fn relative(row: &QueryResult) -> Result<rules::Relative<Version>, Error> {
    let version = |bytes: Vec<u8>| Version::try_from(bytes).map_err(|_| Error::Unavailable);
    Ok(rules::Relative {
        id: version(get(row, "version")?)?,
        root: get::<Option<Vec<u8>>>(row, "placement_root")?
            .map(version)
            .transpose()?,
        deck: rules::Deck {
            elo: get(row, "elo")?,
            owed: get(row, "owed")?,
            progress: get(row, "progress")?,
        },
        anchor: get(row, "anchor")?,
        played: get(row, "played")?,
        shared: get(row, "shared")?,
        copies: get(row, "copies")?,
        line: rules::Line {
            head: version(get(row, "head")?)?,
            lost: get(row, "lost")?,
            behind: get(row, "behind")?,
        },
    })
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
        let elo = get(&row, "current_elo")?;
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
    let entry = rules::enter(
        &relatives(
            db,
            account,
            format.as_str(),
            &pool,
            last.filter(|id| *id != season),
        )
        .await?,
    );
    let elo = entry.deck.elo;
    let career = Career {
        credit: i16::try_from(entry.deck.progress).map_err(unavailable)?,
        ..Career::fresh(now)
    };
    let (source, edit_loss, changed, compared) =
        entry
            .edit
            .map_or((api::PreviewSource::New, 0, 0, pool.copies), |edit| {
                (
                    api::PreviewSource::Inherited,
                    edit.loss,
                    edit.changed,
                    edit.copies,
                )
            });
    Ok(api::DeckPreview {
        format,
        source,
        elo,
        edit_loss,
        rank: published(&career, elo, now, None)?,
        placement_games: u8::try_from(entry.deck.progress).map_err(unavailable)?,
        changed_copies: u16::try_from(changed).map_err(unavailable)?,
        compared_copies: u16::try_from(compared).map_err(unavailable)?,
    })
}
