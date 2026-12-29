//! Authorized, bounded immutable ranges. No URL, filesystem path, MIME type
//! or owner identity in a request can select content.
use super::{
    DatabaseTransaction, Error, QueryResult, Uuid, api, col, inventory, looks, statement,
    unavailable, uuid,
};
use sea_orm::ConnectionTrait;

pub(super) fn meta(row: &QueryResult) -> Result<api::AssetMeta, Error> {
    let mime = match col::<String>(row, "mime")?.as_str() {
        "image/webp" => api::Mime::Webp,
        _ => return Err(Error::Unavailable),
    };
    let tier = match col::<String>(row, "tier")?.as_str() {
        "standard" => api::Finish::Standard,
        "special" => api::Finish::Special,
        "finale" => api::Finish::Finale,
        _ => return Err(Error::Unavailable),
    };
    let m = api::AssetMeta {
        mat_framing: col::<Option<String>>(row, "mat_framing")?
            .as_deref()
            .map(|json| central_api::decode(json.as_bytes()))
            .transpose()
            .map_err(unavailable)?,
        digest: col::<Vec<u8>>(row, "digest")?
            .try_into()
            .map_err(unavailable)?,
        size: u32::try_from(col::<i32>(row, "size")?).map_err(unavailable)?,
        mime,
        tier,
        width: u16::try_from(col::<i32>(row, "width")?).map_err(unavailable)?,
        height: u16::try_from(col::<i32>(row, "height")?).map_err(unavailable)?,
    };
    m.validate().map_err(unavailable)?;
    Ok(m)
}
pub(super) async fn metadata(db: &DatabaseTransaction, id: Uuid) -> Result<api::AssetMeta, Error> {
    Ok(variants(db, id).await?.0)
}

async fn variants(
    db: &DatabaseTransaction,
    id: Uuid,
) -> Result<(api::AssetMeta, Option<api::AssetMeta>), Error> {
    let row=db.query_one_raw(statement("SELECT a.digest,a.size,a.mime,a.width,a.height,a.tier,
            a.hevc_digest,a.hevc_size,f.framing::text AS mat_framing
        FROM central_identity.advent_art a LEFT JOIN central_identity.playmat_framing f ON f.art_id=a.id WHERE a.id=$1",vec![id.into()]))
        .await.map_err(unavailable)?.ok_or(Error::Rejected)?;
    let asset = meta(&row)?;
    let alternate = match (
        col::<Option<Vec<u8>>>(&row, "hevc_digest")?,
        col::<Option<i32>>(&row, "hevc_size")?,
    ) {
        (None, None) => None,
        (Some(digest), Some(size)) => {
            let hevc = api::AssetMeta {
                digest: digest.try_into().map_err(unavailable)?,
                size: u32::try_from(size).map_err(unavailable)?,
                ..asset
            };
            if hevc.digest == asset.digest {
                return Err(Error::Unavailable);
            }
            hevc.validate().map_err(unavailable)?;
            Some(hevc)
        }
        _ => return Err(Error::Unavailable),
    };
    Ok((asset, alternate))
}

pub(super) enum Read {
    Variants,
    Page {
        offset: u32,
        cached: Option<api::Digest>,
        digest: Option<api::Digest>,
    },
}

// Only called with the item resolved by the current account scope or confirmed
// table grant. The digest selects a representation within that item, never an id.
pub(super) async fn read(
    db: &DatabaseTransaction,
    id: Uuid,
    request: Read,
) -> Result<api::Response, Error> {
    let (asset, hevc) = variants(db, id).await?;
    let Read::Page {
        offset,
        cached,
        digest,
    } = request
    else {
        return Ok(api::Response::Variants { asset, hevc });
    };
    if !offset.is_multiple_of(api::PAGE_BYTES)
        || (offset != 0 && cached.is_some())
        || digest.zip(cached).is_some_and(|(key, hit)| key != hit)
    {
        return Err(Error::Rejected);
    }
    let (asset, query) = match digest {
        Some(key) if key != asset.digest => (
            hevc.filter(|variant| variant.digest == key)
                .ok_or(Error::Rejected)?,
            "SELECT substring(hevc_content FROM $2 FOR $3) AS bytes FROM central_identity.advent_art WHERE id=$1 AND hevc_digest=$4",
        ),
        _ => (
            asset,
            "SELECT substring(content FROM $2 FOR $3) AS bytes FROM central_identity.advent_art WHERE id=$1 AND digest=$4",
        ),
    };
    if offset >= asset.size {
        return Err(Error::Rejected);
    }
    if cached == Some(asset.digest) {
        return Ok(api::Response::Cached { asset });
    }
    let len = api::PAGE_BYTES.min(asset.size - offset);
    let row = db
        .query_one_raw(statement(
            query,
            vec![
                id.into(),
                i32::try_from(offset + 1).map_err(unavailable)?.into(),
                i32::try_from(len).map_err(unavailable)?.into(),
                asset.digest.to_vec().into(),
            ],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    let bytes: Vec<u8> = col(&row, "bytes")?;
    if bytes.len() != usize::try_from(len).map_err(unavailable)? {
        return Err(Error::Unavailable);
    }
    Ok(api::Response::Asset {
        page: api::AssetPage {
            asset,
            offset,
            bytes,
        },
    })
}
pub(super) async fn get(
    db: &DatabaseTransaction,
    who: looks::Viewer<'_>,
    scope: api::AssetScope,
    request: Read,
) -> Result<api::Response, Error> {
    let id = match scope {
        api::AssetScope::Calendar { year } => {
            let r=db.query_one_raw(statement("SELECT hero_id FROM central_identity.advent_campaigns
                WHERE year=$1 AND statement_timestamp()>=starts_at AND statement_timestamp()<closes_at",
                vec![i16::try_from(year).map_err(|_|Error::Rejected)?.into()])).await.map_err(unavailable)?.ok_or(Error::Rejected)?;
            col(&r, "hero_id")?
        }
        api::AssetScope::Owned { item } => {
            let id = uuid(item);
            inventory::owned(db, who.account, id).await?;
            id
        }
        api::AssetScope::Equipped {
            match_id,
            seat,
            kind,
        } => looks::item(db, who, uuid(match_id), seat, kind).await?,
    };
    read(db, id, request).await
}
