//! Whose a database is: written once when it is made, compared by everybody who opens it
//! (`docs/operations.md` §"Running staging").
use super::{config, scalar};
use central_api::Deployment::{self, Live, Staging};
use central_postgres::{
    AccountStore, PendingAccountStore, StoreError, belongs_to, connect_dev, connect_server,
};
use sea_orm::{ConnectionTrait, DatabaseConnection};

const MIGRATOR: &str = "CENTRAL_TEST_MIGRATOR_PASSWORD";
const RUNTIME: &str = "CENTRAL_TEST_RUNTIME_PASSWORD";

async fn recorded(operator: &DatabaseConnection, name: &str) {
    let query = format!(
        "SELECT count(*)::bigint AS value FROM central_identity.deployment WHERE name='{name}'"
    );
    assert_eq!(scalar(operator, &query).await, 1, "{name}");
}

async fn applied(operator: &DatabaseConnection) -> i64 {
    scalar(
        operator,
        "SELECT count(*)::bigint AS value FROM public.seaql_migrations",
    )
    .await
}

/// A login's own connection, which each comparison uses up.
async fn asks(user: &str, password: &str, deployment: Deployment) -> Option<StoreError> {
    let db = connect_dev(config(user, password)).await.unwrap();
    match belongs_to(db, deployment).await {
        Ok(db) => {
            db.close().await.unwrap();
            None
        }
        Err(error) => Some(error),
    }
}

/// On the empty database: staging's document makes staging's, and live's then neither
/// migrates it nor opens it. Everything is taken away again at the end.
pub(crate) async fn fresh(operator: &DatabaseConnection) {
    central_migration::apply_for(operator, Staging)
        .await
        .unwrap();
    recorded(operator, "staging").await;
    let all = applied(operator).await;

    assert!(central_migration::apply(operator).await.is_err());
    assert!(
        central_migration::apply_for(operator, Live).await.is_err(),
        "live's document does not migrate staging's database"
    );
    central_migration::apply_for(operator, Staging)
        .await
        .unwrap();
    assert_eq!(applied(operator).await, all);
    recorded(operator, "staging").await;

    // A login that does not reach the schema learns nothing, and that is no "live".
    assert_eq!(
        asks("central_runtime", RUNTIME, Live).await,
        Some(StoreError::Unavailable)
    );
    operator
        .execute_unprepared(include_str!("../../../../ops/grants.sql"))
        .await
        .unwrap();
    let store = AccountStore::connect_dev_for(config("central_runtime", RUNTIME), Staging).await;
    let store = store.unwrap();
    assert_eq!(store.deployment(), Staging);
    store.close().await.unwrap();
    every_login(operator, Staging, Live).await;
    runtime_cannot_write(operator).await;
    operator
        .execute_unprepared(
            "DROP SCHEMA central_legacy CASCADE;
             DROP SCHEMA central_identity CASCADE;
             DROP TABLE public.seaql_migrations",
        )
        .await
        .unwrap();
}

/// The runtime, and the owner as the operator's modes use it, by loopback and by TLS.
async fn every_login(operator: &DatabaseConnection, own: Deployment, other: Deployment) {
    for (user, password) in [("central_runtime", RUNTIME), ("central_migrator", MIGRATOR)] {
        assert_eq!(asks(user, password, own).await, None, "{user}");
        assert_eq!(
            asks(user, password, other).await,
            Some(StoreError::WrongDeployment),
            "{user}"
        );
    }
    let login = || config("central_runtime", RUNTIME);
    let store = PendingAccountStore::connect_dev_for(login(), own).await;
    store.unwrap().close().await.unwrap();
    assert!(matches!(
        PendingAccountStore::connect_dev_for(login(), other).await,
        Err(StoreError::WrongDeployment)
    ));
    let server = || super::tls::server("central_migrator", MIGRATOR, super::tls::CA);
    let db = connect_server(server(), own).await.unwrap();
    db.close().await.unwrap();
    assert!(matches!(
        connect_server(server(), other).await,
        Err(StoreError::WrongDeployment)
    ));
    unreadable(operator, own).await;
}

/// A table without its row, or one a login may not ask about, is an answer for nobody: not
/// even for live, whose databases from before have no table at all.
async fn unreadable(operator: &DatabaseConnection, own: Deployment) {
    let run = async |sql: &str| {
        operator.execute_unprepared(sql).await.unwrap();
    };
    run("REVOKE EXECUTE ON FUNCTION central_identity.which_deployment() FROM PUBLIC").await;
    for deployment in Deployment::ALL {
        assert_eq!(
            asks("central_runtime", RUNTIME, deployment).await,
            Some(StoreError::Unavailable)
        );
    }
    run(
        "GRANT EXECUTE ON FUNCTION central_identity.which_deployment() TO PUBLIC;
         DELETE FROM central_identity.deployment",
    )
    .await;
    for deployment in Deployment::ALL {
        assert_eq!(
            asks("central_runtime", RUNTIME, deployment).await,
            Some(StoreError::Unavailable)
        );
        assert!(
            central_migration::apply_for(operator, deployment)
                .await
                .is_err()
        );
    }
    run(&format!(
        "INSERT INTO central_identity.deployment (name) VALUES ('{}')",
        own.name()
    ))
    .await;
    for wrong in [
        "INSERT INTO central_identity.deployment (name) VALUES ('live')",
        "INSERT INTO central_identity.deployment (singleton, name) VALUES (false, 'live')",
        "UPDATE central_identity.deployment SET name='beta'",
    ] {
        assert!(operator.execute_unprepared(wrong).await.is_err(), "{wrong}");
    }
}

async fn runtime_cannot_write(operator: &DatabaseConnection) {
    let runtime = connect_dev(config("central_runtime", RUNTIME))
        .await
        .unwrap();
    for sql in [
        "UPDATE central_identity.deployment SET name='live'",
        "DELETE FROM central_identity.deployment",
        "DROP TABLE central_identity.deployment",
        "SELECT name FROM central_identity.deployment",
    ] {
        assert!(runtime.execute_unprepared(sql).await.is_err(), "{sql}");
    }
    runtime.close().await.unwrap();
    recorded(operator, "staging").await;
}

/// A database from before there were two deployments is live's: staging's document is
/// refused before one statement of the new migration runs, live's writes the row.
pub(crate) async fn from_before(operator: &DatabaseConnection) {
    operator
        .execute_unprepared(
            "DROP FUNCTION central_identity.which_deployment();
             DROP TABLE central_identity.deployment;
             DROP TABLE central_identity.media_reported, central_identity.media_report_days,
                 central_identity.media_report_starts, central_identity.media_space,
                 central_identity.media_desk, central_identity.media_reports, central_identity.media_days,
                 central_identity.media_starts, central_identity.chat_media, central_identity.media_unlink;
             DROP FUNCTION central_identity.queue_media_unlink();
             DROP FUNCTION central_identity.count_media();
             DROP TRIGGER gateway_history ON central_identity.gateways;
             DROP FUNCTION central_identity.remember_beat();
             DROP FUNCTION central_identity.change_season(uuid,uuid,text);
             DROP TRIGGER erase_enrolled_legacy ON central_identity.accounts;
             DROP FUNCTION central_identity.erase_enrolled_legacy();
             DROP TABLE central_identity.suspensions, central_identity.announcements, central_identity.heartbeat_history, central_identity.sweep_status;
             DROP TABLE central_identity.account_about, central_identity.account_days;
             DELETE FROM public.seaql_migrations WHERE version >= 'm20270101_000090_deployment'",
        )
        .await
        .unwrap();
    let before = applied(operator).await;
    // Before its migration it says nothing and is live's for every login.
    assert_eq!(
        asks("central_migrator", MIGRATOR, Staging).await,
        Some(StoreError::WrongDeployment)
    );
    assert_eq!(asks("central_migrator", MIGRATOR, Live).await, None);
    assert!(
        central_migration::apply_for(operator, Staging)
            .await
            .is_err()
    );
    assert_eq!(applied(operator).await, before);
    central_migration::apply(operator).await.unwrap();
    assert_eq!(applied(operator).await, before + 5);
    recorded(operator, "live").await;
    central_migration::apply_for(operator, Live).await.unwrap();
    assert!(
        central_migration::apply_for(operator, Staging)
            .await
            .is_err()
    );
}

/// The whole store, whose grants are the installer's, on live's database.
pub(crate) async fn store() {
    let login = || config("central_runtime", RUNTIME);
    let live = AccountStore::connect_dev(login()).await.unwrap();
    assert_eq!(live.deployment(), Live);
    live.close().await.unwrap();
    assert_eq!(
        AccountStore::connect_dev_for(login(), Staging).await.err(),
        Some(central_api::Error::Conflict)
    );
}

/// One of the narrow importers, each with its own rights and no more.
pub(crate) async fn importer(user: &str, password: &str) {
    assert_eq!(asks(user, password, Live).await, None, "{user}");
    assert_eq!(
        asks(user, password, Staging).await,
        Some(StoreError::WrongDeployment),
        "{user}"
    );
}
