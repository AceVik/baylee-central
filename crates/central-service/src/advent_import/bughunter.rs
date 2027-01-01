//! Privileged provisioning for the manually reviewed 2026 cohort. Account
//! totals enter only through stdin. The optional artwork pack contains no
//! account data. Check mode and write mode run the same validation.
use super::{Art, Connection, Image, Kind, MAX_ART_BYTES, connect, inspect, paths, read, verified};
use crate::{ai_players::uuid_bytes, production::MAX_SETTINGS};
use central_api::Deployment;
use central_postgres::advent_import::bughunter::{MAX_TOTALS, Totals, Variants, publish_variants};
use serde::{
    Deserialize, Deserializer,
    de::{Error as _, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};
use std::{
    fmt,
    io::Read,
    marker::PhantomData,
    path::{Path, PathBuf},
    process::ExitCode,
};

mod movie;
#[cfg(test)]
mod tests;

const MAX_BATCH: u64 = 12 * 1024 * 1024;
const REFUSED: &str =
    "Bughunter 2026 refused. Check the operator input, assets, worker and staging role.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Operator {
    database: Connection,
    /// Whose database this is; absent means live.
    #[serde(default = "Deployment::unsaid", deserialize_with = "Deployment::said")]
    deployment: Deployment,
    pack_root: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    year: u16,
    #[serde(deserialize_with = "totals")]
    totals: Vec<Totals>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Account {
    account_id: String,
    count: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    #[serde(deserialize_with = "object")]
    sleeve: Image,
    #[serde(deserialize_with = "object")]
    playmat: Image,
}

// Derived Deserialize also accepts positional arrays for structs. Require
// named fields, including each account, to avoid ambiguous operator input.
fn object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;

        fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("a JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(Object(PhantomData))
}

impl Account {
    fn checked(&self) -> Result<Totals, ()> {
        if self.count == 0
            || self.account_id.len() != 36
            || self.account_id.bytes().any(|b| b.is_ascii_uppercase())
        {
            return Err(());
        }
        let account_id = uuid_bytes(&self.account_id)?;
        if account_id[6] >> 4 != 7 || account_id[8] >> 6 != 2 {
            return Err(());
        }
        Ok(Totals {
            account_id,
            count: self.count,
        })
    }
}

fn totals<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Totals>, D::Error> {
    #[derive(Deserialize)]
    struct Row(#[serde(deserialize_with = "object")] Account);

    struct Rows;
    impl<'de> Visitor<'de> for Rows {
        type Value = Vec<Totals>;

        fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("a list of reviewed totals")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(Row(row)) = seq.next_element()? {
                if rows.len() == MAX_TOTALS {
                    return Err(A::Error::custom(REFUSED));
                }
                rows.push(row.checked().map_err(|()| A::Error::custom(REFUSED))?);
            }
            rows.sort_unstable_by_key(|row| row.account_id);
            if rows
                .windows(2)
                .any(|pair| pair[0].account_id == pair[1].account_id)
            {
                return Err(A::Error::custom(REFUSED));
            }
            Ok(rows)
        }
    }
    deserializer.deserialize_seq(Rows)
}

fn documents(mut input: impl Read) -> Result<(Operator, Vec<Totals>), ()> {
    let operator: Operator = object(&mut serde_json::Deserializer::from_reader(
        input.by_ref().take(MAX_SETTINGS as u64),
    ))
    .map_err(|_| ())?;
    let mut limited = input.take(MAX_BATCH + 1);
    let mut reader = serde_json::Deserializer::from_reader(&mut limited);
    let batch: Batch = object(&mut reader).map_err(|_| ())?;
    reader.end().map_err(|_| ())?;
    if limited.limit() == 0
        || batch.year != 2026
        || (batch.totals.is_empty() && operator.pack_root.is_none())
    {
        return Err(());
    }
    Ok((operator, batch.totals))
}

fn art(root: &Path, worker: &Path, image: Image, kind: Kind) -> Result<Variants, ()> {
    let bytes = verified(root, &image.path, &image.sha256, MAX_ART_BYTES as usize)?;
    let artwork = movie::split(&bytes).ok_or(())?;
    let dimensions = inspect(worker, &artwork.still)?;
    let (expected, tier) = match kind {
        Kind::Sleeve => ([750, 1050], "special"),
        Kind::Playmat => ([1800, 720], "finale"),
    };
    if dimensions != expected || !artwork.valid(dimensions) {
        return Err(());
    }
    let (bytes, hevc) = artwork.carriers().ok_or(())?;
    let avif = Art {
        mat_framing: image.mat_framing,
        kind: Some(kind),
        tier: tier.into(),
        title: image.title,
        dimensions,
        bytes,
    };
    Ok(Variants { avif, hevc })
}

fn catalog(pack_root: &Path) -> Result<(Variants, Variants), ()> {
    let (root, worker) = paths(pack_root)?;
    let bytes = read(&root, Path::new("catalog.json"), 64 * 1024)?;
    let mut reader = serde_json::Deserializer::from_slice(&bytes);
    let pack: Catalog = object(&mut reader).map_err(|_| ())?;
    reader.end().map_err(|_| ())?;
    Ok((
        art(&root, &worker, pack.sleeve, Kind::Sleeve)?,
        art(&root, &worker, pack.playmat, Kind::Playmat)?,
    ))
}

async fn provision(apply: bool) -> Result<(usize, u64, bool), ()> {
    let (operator, rows) = documents(std::io::stdin().lock())?;
    let artwork = operator.pack_root.as_deref().map(catalog).transpose()?;
    let db = connect((operator.database, operator.deployment)).await?;
    let outcome = publish_variants(&db, &rows, artwork, apply).await;
    db.close().await.map_err(|_| ())?;
    Ok((
        rows.len(),
        outcome.map_err(|_| ())?,
        operator.pack_root.is_some(),
    ))
}

pub(crate) async fn run(apply: bool) -> ExitCode {
    let Ok((checked, fresh, art)) = provision(apply).await else {
        eprintln!("{REFUSED}");
        return ExitCode::FAILURE;
    };
    let action = if apply { "added" } else { "would add" };
    let assets = if art { 2 } else { 0 };
    eprintln!(
        "Bughunter 2026: {checked} accounts and {assets} assets verified, {action} {fresh} accounts."
    );
    ExitCode::SUCCESS
}
