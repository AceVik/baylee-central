//! Synthetic storage fixtures. The isolated codec validates real artwork.
use super::{A, Fixture, Player, Q, api, material};
use api::collection::{Item, Source};
use central_postgres::{
    StoreError,
    advent_import::{
        Art,
        bughunter::{Totals, publish},
    },
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, prelude::Uuid};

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
        "SELECT account_id FROM central_identity.bughunter_legacy",
        "DELETE FROM central_identity.bughunter_catalog WHERE false",
        "UPDATE central_identity.bughunter_legacy SET submissions=1 WHERE false",
    ] {
        assert!(db.execute_unprepared(query).await.is_err());
    }
    let catalog = "SELECT count(*) AS value FROM central_identity.bughunter_catalog";
    assert_eq!(publish(&db, &totals, Some(pair()), false).await, Ok(2));
    assert_eq!(crate::scalar(f.db, catalog).await, 0);
    let (first, retry) = tokio::join!(
        publish(&db, &totals, Some(pair()), true),
        publish(&db, &totals, Some(pair()), true)
    );
    assert_eq!(first.unwrap() + retry.unwrap(), 2);
    assert_eq!(crate::scalar(f.db, catalog).await, 2);
    assert_eq!(publish(&db, &[], Some(pair()), true).await, Ok(0));
    let mut changed = pair();
    changed.1.mat_framing = None;
    assert_eq!(
        publish(&db, &[], Some(changed), true).await,
        Err(StoreError::InvalidConfig)
    );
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
    let get = Q::Asset {
        scope: api::AssetScope::Owned {
            item: mat_id.into_bytes(),
        },
        offset: 0,
        cached: None,
    };
    assert_eq!(credit(f, &f.alice).await, None);
    assert_eq!(rewards(f, &f.alice).await, Vec::<Item>::new());
    assert!(f.call(&f.alice, get.clone()).await.is_err());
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
    assert!(f.call(&f.alice, get.clone()).await.is_ok());
    assert!(f.call(&f.bob, get).await.is_err());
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
    late(f, &db).await;
    (sleeve, mat)
}
