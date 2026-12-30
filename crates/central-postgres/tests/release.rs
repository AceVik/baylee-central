//! Run from the previous release's sources after the candidate has migrated
//! the players' database. Never apply this build's migrations or reset it.
#![forbid(unsafe_code)]

use central_postgres::{AccountStore, DevConfig, LegacyStore, PendingAccountStore};

fn login(user: &str, variable: &str) -> DevConfig {
    assert_eq!(std::env::var("CENTRAL_TEST_FIXTURE").unwrap(), "release-v1");
    DevConfig::new(
        std::env::var("CENTRAL_TEST_PORT").unwrap().parse().unwrap(),
        user,
        std::env::var(variable).unwrap(),
        "central_native_test",
    )
    .unwrap()
}

fn runtime() -> DevConfig {
    login("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD")
}

#[tokio::test]
#[ignore = "the migrated database of cargo xtask package"]
async fn reserve_with_the_old_store() {
    let store = PendingAccountStore::connect_dev(runtime()).await.unwrap();
    let pending = store.reserve().await.unwrap();
    assert!(pending.expires_at() > 0);
    store.close().await.unwrap();
}

#[tokio::test]
#[ignore = "the migrated database of cargo xtask package"]
async fn read_registration_with_the_old_store() {
    let store = AccountStore::connect_dev(runtime()).await.unwrap();
    store.registration_open().await.unwrap();
    store.close().await.unwrap();
}

#[tokio::test]
#[ignore = "the migrated database of cargo xtask package"]
async fn check_the_legacy_boundary_with_the_old_store() {
    let store = LegacyStore::connect_dev(login("central_legacy", "CENTRAL_TEST_LEGACY_PASSWORD"))
        .await
        .unwrap();
    assert!(store.candidate("trial-absent").await.unwrap().is_none());
    store.close().await.unwrap();
}
