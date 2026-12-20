//! Personal stills have no campaign and cannot be worn by another account.
use super::{A, ConnectionTrait, DbBackend, Fixture, Gateway, Q, Statement, Uuid, api, ranked};

pub(super) async fn run(f: &Fixture<'_>, home: &Gateway) {
    for kind in ["sleeve", "playmat"] {
        let bytes = kind.as_bytes().to_vec();
        f.db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.advent_art
             (source,personal_owner,granted_at,kind,title_de,title_en,mime,size,width,height,digest,content)
             VALUES ('personal',$1,now(),$2,'Treppe','Stairs','image/webp',octet_length($3::bytea),40,50,sha256($3),$3)",
            [f.alice.account.into(),kind.into(),bytes.into()],
        )).await.unwrap();
    }
    let A::Collection { items, next: None } = f
        .call(&f.alice, Q::Collection { after: None })
        .await
        .unwrap()
    else {
        panic!("collection")
    };
    let get = |kind| {
        items
            .iter()
            .find(|i| i.kind == kind && i.title.en == "Stairs")
            .unwrap()
    };
    let sleeve = get(api::Kind::Sleeve);
    let mat = get(api::Kind::Playmat);
    let A::Collection {
        items: other,
        next: None,
    } = f.call(&f.bob, Q::Collection { after: None }).await.unwrap()
    else {
        panic!("collection")
    };
    for item in [sleeve, mat] {
        assert!(!other.iter().any(|i| i.id == item.id));
        assert_eq!(item.source, api::collection::Source::Personal);
        let scope = api::AssetScope::Owned { item: item.id };
        assert!(
            f.call(
                &f.bob,
                Q::Asset {
                    scope,
                    offset: 0,
                    cached: Some(item.asset.digest)
                }
            )
            .await
            .is_err()
        );
        assert!(f.db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "INSERT INTO central_identity.cosmetic_equip_rights(account_id,art_id) VALUES($1,$2)",
            [f.bob.account.into(),Uuid::from_bytes(item.id).into()],
        )).await.is_err());
    }
    ranked(f, home, sleeve, mat).await;
}
