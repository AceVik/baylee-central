//! Synthetic storage fixtures. The isolated codec validates real artwork.
use super::{A, Fixture, Player, Q, api, material};
use api::collection::{Item, Source};
use central_postgres::{
    StoreError,
    advent_import::{
        Art,
        bughunter::{Totals, Variants, publish, publish_variants},
    },
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, prelude::Uuid};
use sha2::{Digest as _, Sha256};

fn pair() -> (Art, Art) {
    let image = |kind, tier: &str, dimensions, day| Art {
        kind: Some(kind),
        tier: tier.into(),
        dimensions,
        title: api::Text {
            de: "Test".into(),
            en: "Fixture".into(),
        },
        mat_framing: (kind == api::Kind::Playmat).then(|| material::mat_framing(day)),
        bytes: material::bytes(day),
    };
    (
        image(api::Kind::Sleeve, "special", [750, 1050], 91),
        image(api::Kind::Playmat, "finale", [1800, 720], 92),
    )
}

// One full alternate page and a short tail. The default mat fits on one page.
fn hevc() -> Vec<u8> {
    let mut bytes = vec![0x93; usize::try_from(api::PAGE_BYTES).unwrap()];
    bytes.extend([0x94; 7]);
    bytes
}

fn variants() -> (Variants, Variants) {
    let (sleeve, avif) = pair();
    (
        sleeve.into(),
        Variants {
            avif,
            hevc: Some(hevc()),
        },
    )
}

fn total(player: &Player, count: u32) -> Totals {
    Totals {
        account_id: player.identity.account,
        count,
    }
}

async fn statement(f: &Fixture<'_>, player: &Player, query: &str) {
    f.db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        query,
        [player.account.into()],
    ))
    .await
    .unwrap();
}

async fn rewards(f: &Fixture<'_>, player: &Player) -> Vec<Item> {
    let A::Collection { items, next: None } =
        f.call(player, Q::Collection { after: None }).await.unwrap()
    else {
        panic!("one small synthetic page")
    };
    items
        .into_iter()
        .filter(|item| item.source == Source::Unknown)
        .collect()
}

async fn credit(f: &Fixture<'_>, player: &Player) -> Option<i64> {
    f.db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT confirmed FROM central_identity.bughunter_totals WHERE account_id=$1",
        [player.account.into()],
    ))
    .await
    .unwrap()
    .map(|r| r.try_get_by_index(0).unwrap())
}

async fn provision(f: &Fixture<'_>) -> DatabaseConnection {
    f.db.execute_unprepared(include_str!(
        "../../../../../../ops/bughunter-importer-grants.sql"
    ))
    .await
    .unwrap();
    let db = central_postgres::connect_dev(crate::config(
        "central_bughunter_importer",
        "CENTRAL_TEST_BUGHUNTER_IMPORT_PASSWORD",
    ))
    .await
    .unwrap();
    let totals = [total(&f.alice, 10), total(&f.bob, 1)];
    assert_eq!(
        publish(f.db, &totals, None, true).await,
        Err(StoreError::UnsafeRole)
    );
    for query in [
        "SELECT id FROM central_identity.accounts",
        "SELECT content FROM central_identity.advent_art",
        "SELECT hevc_content FROM central_identity.advent_art",
        "UPDATE central_identity.advent_art SET hevc_digest=NULL WHERE false",
        "SELECT account_id FROM central_identity.bughunter_legacy",
        "DELETE FROM central_identity.bughunter_catalog WHERE false",
        "UPDATE central_identity.bughunter_legacy SET submissions=1 WHERE false",
    ] {
        assert!(db.execute_unprepared(query).await.is_err());
    }
    f.db.execute_unprepared(
        "GRANT SELECT (hevc_content) ON central_identity.advent_art TO central_bughunter_importer",
    )
    .await
    .unwrap();
    let overprivileged = publish_variants(&db, &totals, Some(variants()), false).await;
    f.db.execute_unprepared(
        "REVOKE SELECT (hevc_content) ON central_identity.advent_art FROM central_bughunter_importer",
    ).await.unwrap();
    assert_eq!(overprivileged, Err(StoreError::UnsafeRole));
    let catalog = "SELECT count(*) AS value FROM central_identity.bughunter_catalog";
    assert_eq!(publish(&db, &totals, Some(pair()), false).await, Ok(2));
    assert_eq!(
        publish_variants(&db, &totals, Some(variants()), false).await,
        Ok(2)
    );
    assert_eq!(crate::scalar(f.db, catalog).await, 0);
    let (first, retry) = tokio::join!(
        publish_variants(&db, &totals, Some(variants()), true),
        publish_variants(&db, &totals, Some(variants()), true)
    );
    assert_eq!(first.unwrap() + retry.unwrap(), 2);
    assert_eq!(crate::scalar(f.db, catalog).await, 2);
    replays(&db).await;
    for invalid in [
        [total(&f.observer, 9), total(&f.alice, 11)],
        [total(&f.observer, 9), total(&f.observer, 9)],
        [total(&f.observer, 9), total(&f.alice, 0)],
    ] {
        assert_eq!(
            publish(&db, &invalid, None, true).await,
            Err(StoreError::InvalidConfig)
        );
    }
    db
}

async fn replays(db: &DatabaseConnection) {
    assert_eq!(
        publish_variants(db, &[], Some(variants()), true).await,
        Ok(0)
    );
    // The old entry point cannot silently remove a published alternate.
    assert_eq!(
        publish(db, &[], Some(pair()), true).await,
        Err(StoreError::InvalidConfig)
    );
    let mut framing = variants();
    framing.1.avif.mat_framing = None;
    let mut added = variants();
    added.0.hevc = Some(material::bytes(93));
    let mut replaced = variants();
    replaced.1.hevc.as_mut().unwrap()[0] ^= 1;
    let mut empty = variants();
    empty.1.hevc = Some(Vec::new());
    let mut same = variants();
    same.1.hevc = Some(same.1.avif.bytes.clone());
    for changed in [framing, added, replaced, empty, same] {
        assert_eq!(
            publish_variants(db, &[], Some(changed), true).await,
            Err(StoreError::InvalidConfig)
        );
    }
}

async fn late(f: &Fixture<'_>, db: &DatabaseConnection) {
    let row = [total(&f.observer, 9)];
    statement(
        f,
        &f.observer,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label,daily_games)
         VALUES($1,'model','model:synthetic','Synthetic',1)",
    )
    .await;
    assert_eq!(
        publish(db, &row, None, true).await,
        Err(StoreError::InvalidConfig)
    );
    statement(
        f,
        &f.observer,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
    )
    .await;
    statement(
        f,
        &f.observer,
        "UPDATE central_identity.accounts SET legacy_closed=false WHERE id=$1",
    )
    .await;
    assert_eq!(
        publish(db, &row, None, true).await,
        Err(StoreError::InvalidConfig)
    );
    statement(
        f,
        &f.observer,
        "UPDATE central_identity.accounts SET legacy_closed=true WHERE id=$1",
    )
    .await;
    assert_eq!(publish(db, &row, None, true).await, Ok(1));
    assert_eq!(publish(db, &row, None, true).await, Ok(0));
    statement(f, &f.observer,
        "UPDATE central_identity.bughunter_legacy SET available_at=statement_timestamp() WHERE account_id=$1").await;
    statement(f, &f.observer,
        "INSERT INTO central_identity.bughunter_receipts(account_id,receipt) VALUES($1,sha256('fixture'::bytea))").await;
    // A later submission advances the badge, never the closed campaign.
    assert_eq!(credit(f, &f.observer).await, Some(10));
    assert_eq!(rewards(f, &f.observer).await.len(), 1);
}

fn selected(
    scope: api::AssetScope,
    digest: api::Digest,
    offset: u32,
    cached: Option<api::Digest>,
) -> Q {
    Q::AssetVariant {
        scope,
        digest,
        offset,
        cached,
    }
}

async fn hidden(f: &Fixture<'_>, player: &Player, item: api::Id) {
    let scope = api::AssetScope::Owned { item };
    let digest = Sha256::digest(hevc()).into();
    for query in [
        Q::Asset {
            scope,
            offset: 0,
            cached: None,
        },
        Q::Variants { scope },
        selected(scope, digest, 0, None),
        selected(scope, digest, 0, Some(digest)),
        selected(scope, digest, api::PAGE_BYTES, None),
    ] {
        assert!(matches!(
            f.call(player, query).await,
            Err(central_api::Error::Rejected)
        ));
    }
}

async fn delivery(f: &Fixture<'_>, sleeve: &Item, mat: &Item) {
    let scope = api::AssetScope::Owned { item: mat.id };
    let regular = api::AssetScope::Owned { item: sleeve.id };
    let A::Variants {
        asset,
        hevc: Some(alternate),
    } = f.call(&f.alice, Q::Variants { scope }).await.unwrap()
    else {
        panic!("one alternate for the playmat")
    };
    assert_eq!(asset, mat.asset);
    asset.verify(&material::bytes(92)).unwrap();
    alternate.verify(&hevc()).unwrap();
    assert_eq!(
        alternate,
        api::AssetMeta {
            digest: alternate.digest,
            size: alternate.size,
            ..asset
        }
    );
    assert!(matches!(
        f.call(&f.bob, Q::Variants { scope: regular }).await.unwrap(),
        A::Variants { asset, hevc: None } if asset == sleeve.asset
    ));
    // Both the legacy route and an explicit default request return exactly AV1.
    for query in [
        Q::Asset {
            scope,
            offset: 0,
            cached: None,
        },
        selected(scope, asset.digest, 0, None),
    ] {
        let A::Asset { page } = f.call(&f.alice, query).await.unwrap() else {
            panic!("default representation")
        };
        assert_eq!(page.asset, asset);
        assert_eq!(page.offset, 0);
        assert_eq!(page.bytes, material::bytes(92));
    }
    for expected in [asset, alternate] {
        let query = selected(scope, expected.digest, 0, Some(expected.digest));
        assert!(matches!(
            f.call(&f.alice, query).await.unwrap(),
            A::Cached { asset } if asset == expected
        ));
    }
    let digest = alternate.digest;
    let mut bytes = Vec::new();
    for offset in [0, api::PAGE_BYTES] {
        let query = selected(scope, digest, offset, None);
        let A::Asset { page } = f.call(&f.alice, query).await.unwrap() else {
            panic!("alternate representation")
        };
        assert_eq!(page.asset, alternate);
        assert_eq!(page.offset, offset);
        assert_eq!(bytes.len(), usize::try_from(offset).unwrap());
        bytes.extend(page.bytes);
    }
    alternate.verify(&bytes).unwrap();
    assert!(bytes == hevc());
    // Even an owner of both items cannot use another slot's digest. Cache
    // probes and range checks must apply to the requested file only.
    for query in [
        selected(scope, [0; 32], 0, None),
        selected(scope, sleeve.asset.digest, 0, None),
        selected(regular, digest, 0, Some(digest)),
        selected(scope, digest, 0, Some(asset.digest)),
        selected(scope, asset.digest, api::PAGE_BYTES, None),
        selected(scope, digest, 1, None),
        selected(scope, digest, api::PAGE_BYTES, Some(digest)),
        selected(scope, digest, 2 * api::PAGE_BYTES, None),
    ] {
        assert!(matches!(
            f.call(&f.alice, query).await,
            Err(central_api::Error::Rejected)
        ));
    }
}

pub(super) async fn run(f: &Fixture<'_>) -> (Item, Item) {
    let db = provision(f).await;
    assert_eq!(
        crate::scalar(
            f.db,
            "SELECT count(*) AS value FROM central_identity.bughunter_legacy
         WHERE available_at < TIMESTAMPTZ '2026-12-31 23:00:00+00'"
        )
        .await,
        0
    );
    // Only the isolated fixture owner can move availability across the server clock.
    f.db.execute_unprepared("UPDATE central_identity.bughunter_legacy SET available_at='infinity'")
        .await
        .unwrap();
    let mat_id: Uuid =
        f.db.query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT art_id FROM central_identity.bughunter_catalog WHERE kind='playmat'",
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get_by_index(0)
        .unwrap();
    assert_eq!(credit(f, &f.alice).await, None);
    assert_eq!(rewards(f, &f.alice).await, Vec::<Item>::new());
    hidden(f, &f.alice, mat_id.into_bytes()).await;
    let forge = |player: &Player| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.cosmetic_equip_rights(account_id,art_id,bughunter_id)
         VALUES($1,$2,$2)",
            [player.account.into(), mat_id.into()],
        )
    };
    assert!(f.db.execute_raw(forge(&f.alice)).await.is_err());
    f.db.execute_unprepared(
        "UPDATE central_identity.bughunter_legacy SET available_at=statement_timestamp()",
    )
    .await
    .unwrap();
    assert_eq!(credit(f, &f.alice).await, Some(10));
    assert_eq!(credit(f, &f.bob).await, Some(1));
    assert_eq!(credit(f, &f.observer).await, None);
    assert!(f.db.execute_raw(forge(&f.bob)).await.is_err());
    hidden(f, &f.bob, mat_id.into_bytes()).await;
    let all = rewards(f, &f.alice).await;
    assert_eq!(all.len(), 2);
    assert_eq!(all, rewards(f, &f.alice).await);
    let sleeve = all
        .iter()
        .find(|i| i.kind == api::Kind::Sleeve)
        .unwrap()
        .clone();
    let mat = all
        .into_iter()
        .find(|i| i.id == mat_id.into_bytes())
        .unwrap();
    assert_eq!(rewards(f, &f.bob).await, vec![sleeve.clone()]);
    delivery(f, &sleeve, &mat).await;
    late(f, &db).await;
    (sleeve, mat)
}
