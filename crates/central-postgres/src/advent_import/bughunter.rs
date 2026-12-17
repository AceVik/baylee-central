//! Operator-only, atomic provisioning of reviewed 2026 Bughunter totals
//! and the two independent private collection slots.
use super::{
    Art, ConnectionTrait, DatabaseConnection, DatabaseTransaction, Kind, Source, StoreError,
    TransactionTrait, Uuid, sql, store_art,
};
use std::collections::BTreeSet;

/// Upper bound for a single transaction's reviewed accounts.
pub const MAX_TOTALS: usize = 100_000;

/// A final total, never an increment. No identifying debug representation.
pub struct Totals {
    /// Immutable Central `UUIDv7` of the enrolled, human account.
    pub account_id: [u8; 16],
    /// Confirmed unique 2026 submissions.
    pub count: u32,
}

/// One verified cosmetic with separate WebP representations for the same slot.
pub struct Variants {
    /// Poster and AVIF animation. This is the default asset for every client.
    pub avif: Art,
    /// Optional poster and HEVC animation. Contains no AVIF payload.
    pub hevc: Option<Vec<u8>>,
}

impl From<Art> for Variants {
    fn from(avif: Art) -> Self {
        Self { avif, hevc: None }
    }
}

async fn check_role(tx: &DatabaseTransaction) -> Result<(), StoreError> {
    tx.query_one_raw(sql(
        "SELECT 1 FROM pg_catalog.pg_roles r WHERE r.rolname=current_user AND NOT
         (r.rolsuper OR r.rolcreaterole OR r.rolcreatedb OR r.rolreplication OR r.rolbypassrls)
         AND pg_has_role(current_user,'central_bughunter_importer','USAGE')
         AND NOT has_schema_privilege(current_user,'central_identity','CREATE')
         AND has_function_privilege('central_identity.stage_bughunter_legacy(uuid,bigint)','EXECUTE')
         AND NOT has_function_privilege('central_identity.stage_bughunter_legacy(uuid,bigint)','EXECUTE WITH GRANT OPTION')
         AND NOT has_column_privilege(current_user,'central_identity.advent_art','content','SELECT')
         AND NOT has_column_privilege(current_user,'central_identity.advent_art','hevc_content','SELECT')
         AND has_column_privilege(current_user,'central_identity.advent_art','hevc_content','INSERT')
         AND has_column_privilege(current_user,'central_identity.advent_art','hevc_digest','INSERT')
         AND has_column_privilege(current_user,'central_identity.advent_art','hevc_size','INSERT')
         AND has_column_privilege(current_user,'central_identity.advent_art','hevc_digest','SELECT')
         AND has_column_privilege(current_user,'central_identity.advent_art','hevc_size','SELECT')
         AND NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace
             WHERE n.nspname='central_identity' AND c.relkind IN ('r','p','v','m') AND (
               has_table_privilege(current_user,c.oid,'DELETE,TRUNCATE,TRIGGER,MAINTAIN')
               OR has_any_column_privilege(current_user,c.oid,'UPDATE,REFERENCES,INSERT WITH GRANT OPTION,SELECT WITH GRANT OPTION')
               OR (c.relname NOT IN ('advent_art','playmat_framing','bughunter_catalog')
                 AND has_any_column_privilege(current_user,c.oid,'SELECT,INSERT'))))",
        vec![],
    ))
    .await
    .map_err(|_| StoreError::UnsafeRole)?
    .ok_or(StoreError::UnsafeRole)?;
    Ok(())
}

async fn pair(
    tx: &DatabaseTransaction,
    sleeve: Variants,
    playmat: Variants,
) -> Result<(), StoreError> {
    if sleeve.avif.kind != Some(Kind::Sleeve)
        || sleeve.avif.dimensions != [750, 1050]
        || sleeve.avif.tier != "special"
        || playmat.avif.kind != Some(Kind::Playmat)
        || playmat.avif.dimensions != [1800, 720]
        || playmat.avif.tier != "finale"
    {
        return Err(StoreError::InvalidConfig);
    }
    for (kind, art) in [(Kind::Sleeve, sleeve), (Kind::Playmat, playmat)] {
        let id = store_art(tx, art.avif, Source::BugHunter(art.hevc)).await?;
        let keys = vec![kind.as_str().into(), id.into()];
        tx.execute_raw(sql(
            "INSERT INTO central_identity.bughunter_catalog(kind,art_id)
             VALUES($1,$2) ON CONFLICT DO NOTHING",
            keys.clone(),
        ))
        .await
        .map_err(|_| StoreError::Unavailable)?;
        tx.query_one_raw(sql(
            "SELECT 1 FROM central_identity.bughunter_catalog WHERE kind=$1 AND art_id=$2",
            keys,
        ))
        .await
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::InvalidConfig)?;
    }
    Ok(())
}

async fn stage(tx: &DatabaseTransaction, batch: &[Totals]) -> Result<u64, StoreError> {
    let (accounts, counts): (Vec<_>, Vec<_>) = batch
        .iter()
        .map(|t| (Uuid::from_bytes(t.account_id), i64::from(t.count)))
        .unzip();
    let row = tx
        .query_one_raw(sql(
            "WITH outcomes AS MATERIALIZED (
                SELECT central_identity.stage_bughunter_legacy(account_id,total) AS added
                FROM unnest($1::uuid[],$2::bigint[]) AS input(account_id,total)
             ) SELECT count(*) FILTER (WHERE added IS NULL) AS invalid,
                      count(*) FILTER (WHERE added) AS inserted FROM outcomes",
            vec![accounts.into(), counts.into()],
        ))
        .await
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::Unavailable)?;
    let count = |column| {
        row.try_get::<i64>("", column)
            .map_err(|_| StoreError::Unavailable)
    };
    if count("invalid")? != 0 {
        return Err(StoreError::InvalidConfig);
    }
    u64::try_from(count("inserted")?).map_err(|_| StoreError::Unavailable)
}

/// Verify or commit reviewed totals and/or a complete (sleeve, playmat) pair.
/// Returns the number of new baselines. A check runs the same transaction
/// and rolls it back. Existing rows and images must match exactly.
///
/// # Errors
/// Rejects unrelated roles, ineligible accounts, duplicates, conflicting
/// publications, malformed input or database failure.
pub async fn publish(
    db: &DatabaseConnection,
    totals: &[Totals],
    artwork: Option<(Art, Art)>,
    apply: bool,
) -> Result<u64, StoreError> {
    let artwork = artwork.map(|(sleeve, playmat)| (sleeve.into(), playmat.into()));
    publish_variants(db, totals, artwork, apply).await
}

/// Verify or commit reviewed totals and a complete optional pair of cosmetics.
/// Each alternate is immutable, including its presence or absence. Checks roll
/// back the entire batch. The return value counts newly staged baselines.
///
/// # Errors
/// Rejects unrelated roles, ineligible accounts, duplicates, conflicting
/// publications, malformed input or database failure.
pub async fn publish_variants(
    db: &DatabaseConnection,
    totals: &[Totals],
    artwork: Option<(Variants, Variants)>,
    apply: bool,
) -> Result<u64, StoreError> {
    let mut seen = BTreeSet::new();
    if (totals.is_empty() && artwork.is_none())
        || totals.len() > MAX_TOTALS
        || totals.iter().any(|t| {
            t.count == 0
                || Uuid::from_bytes(t.account_id).get_version_num() != 7
                || t.account_id[8] >> 6 != 2
                || !seen.insert(t.account_id)
        })
    {
        return Err(StoreError::InvalidConfig);
    }
    let tx = db.begin().await.map_err(|_| StoreError::Unavailable)?;
    check_role(&tx).await?;
    // Same lock as Advent and Ranked, including digest or framing conflicts.
    tx.query_one_raw(sql(
        "SELECT pg_advisory_xact_lock(1650553465, 1633973861)",
        vec![],
    ))
    .await
    .map_err(|_| StoreError::Unavailable)?;
    if let Some((sleeve, playmat)) = artwork {
        pair(&tx, sleeve, playmat).await?;
    }
    let mut added = 0;
    for batch in totals.chunks(1024) {
        added += stage(&tx, batch).await?;
    }
    if apply {
        tx.commit().await
    } else {
        tx.rollback().await
    }
    .map_err(|_| StoreError::Unavailable)?;
    Ok(added)
}
