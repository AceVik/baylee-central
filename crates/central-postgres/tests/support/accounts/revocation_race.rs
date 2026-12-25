use super::{AccountStore, DatabaseConnection, ServerKeys, Token, config, enroll, login};
use central_api::{Error, gateway::GatewayMetadata};
use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait, prelude::Uuid};
use std::time::Duration;

fn metadata(origin: &str) -> GatewayMetadata {
    GatewayMetadata {
        name: "Revocation fixture".into(),
        version: "1.0".into(),
        website: format!("{origin}/"),
    }
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    // A separate runtime observer may see its own role's query text without
    // granting pg_read_all_stats or weakening the actual application role.
    let observer =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    let identity = enroll(store, keys, "revocation-race", "revocation-race").await;
    let initial = login(store, keys, identity).await;
    store.confirm_restore(&initial, 1).await.unwrap();
    let gateway = store
        .register_gateway(
            &initial,
            "https://race-owned.invalid",
            &metadata("https://race-owned.invalid"),
            &Token::generate().unwrap(),
            &Token::generate().unwrap(),
            false,
        )
        .await
        .unwrap();
    let credential = store.credential(identity).await.unwrap().unwrap();
    for action in 0..4 {
        let session = Token::generate().unwrap();
        store.issue_session(&credential, &session).await.unwrap();
        let tx = operator.begin().await.unwrap();
        tx.query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT id FROM central_identity.accounts WHERE id=$1 FOR UPDATE",
            vec![Uuid::from_bytes(identity.account).into()],
        ))
        .await
        .unwrap()
        .unwrap();
        let waiting_store = store.clone();
        let waiter =
            tokio::spawn(async move { mutation(&waiting_store, &session, gateway, action).await });
        wait_for_account_lock(&observer).await;
        tx.execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM central_identity.sessions WHERE account_id=$1",
            vec![Uuid::from_bytes(identity.account).into()],
        ))
        .await
        .unwrap();
        tx.commit().await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_secs(5), waiter)
                .await
                .unwrap()
                .unwrap()
                .is_err(),
            "revoked action {action}"
        );
    }
    let row = operator.query_one_raw(Statement::from_string(DbBackend::Postgres,
        "SELECT document_revision FROM central_identity.accounts WHERE legacy_id='revocation-race'"
    )).await.unwrap().unwrap();
    assert_eq!(row.try_get::<i64>("", "document_revision").unwrap(), 1);
    let row = operator.query_one_raw(Statement::from_string(DbBackend::Postgres,
        "SELECT count(*)::bigint AS count,max(admin_revision) AS revision FROM central_identity.gateways
         WHERE origin IN ('https://race-owned.invalid','https://race-forbidden.invalid')"
    )).await.unwrap().unwrap();
    assert_eq!(row.try_get::<i64>("", "count").unwrap(), 1);
    assert_eq!(row.try_get::<i64>("", "revision").unwrap(), 1);
    observer.close().await.unwrap();
}

async fn mutation(
    store: &AccountStore,
    session: &Token,
    gateway: [u8; 16],
    action: u8,
) -> Result<(), Error> {
    match action {
        0 => store.write_document(session, 1, &[1; 41]).await,
        1 => store.confirm_restore(session, 1).await,
        2 => store
            .register_gateway(
                session,
                "https://race-forbidden.invalid",
                &metadata("https://race-forbidden.invalid"),
                &Token::generate().unwrap(),
                &Token::generate().unwrap(),
                false,
            )
            .await
            .map(|_| ()),
        _ => store
            .set_gateway_admins(session, gateway, 1, &[])
            .await
            .map(|_| ()),
    }
}

pub(super) async fn wait_for_account_lock(operator: &DatabaseConnection) {
    wait_for_runtime_lock(
        operator,
        "SELECT a.id FROM central_identity.accounts a JOIN central_identity.sessions s",
    )
    .await;
}

pub(super) async fn wait_for_runtime_lock(operator: &DatabaseConnection, marker: &str) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let row = operator.query_one_raw(Statement::from_sql_and_values(DbBackend::Postgres,
                "SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity WHERE datname=current_database()
                 AND usename='central_runtime' AND wait_event_type='Lock'
                 AND strpos(query, $1) > 0) AS waiting",
                vec![marker.into()],
            )).await.unwrap().unwrap();
            if row.try_get::<bool>("", "waiting").unwrap() { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("runtime mutation must actually block on the held account lock");
}

async fn number(db: &impl ConnectionTrait, sql: &str, values: Vec<sea_orm::Value>) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        values,
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "n")
    .unwrap()
}

/// A backend that waits for a lock `backend` holds, once there is one.
pub(super) async fn waits_for(operator: &DatabaseConnection, backend: i64) -> i64 {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let waiting = number(
                operator,
                "SELECT COALESCE(min(pid), 0)::bigint AS n FROM pg_catalog.pg_stat_activity
                 WHERE $1 = ANY(pg_catalog.pg_blocking_pids(pid))",
                vec![i32::try_from(backend).unwrap().into()],
            )
            .await;
            if waiting != 0 {
                return waiting;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the one waits for the other")
}

/// Two transactions of the store in a certain order. `first` runs until it needs the
/// stream of `origin`, which is held here, with the locks it took before that. Then
/// `second` starts, and must come to wait for `first`. Both go on together from there.
pub(super) async fn one_behind_the_other<A, B>(
    operator: &DatabaseConnection,
    origin: &str,
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> (A, B) {
    let holder = operator.begin().await.unwrap();
    holder
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT 1 FROM central_identity.gateway_streams WHERE origin = $1 FOR UPDATE",
            [origin.into()],
        ))
        .await
        .unwrap()
        .expect("the gateway has a stream");
    let held = number(
        &holder,
        "SELECT pg_catalog.pg_backend_pid()::bigint AS n",
        vec![],
    )
    .await;
    let ahead = waits_for(operator, held);
    let (go, ready) = tokio::sync::oneshot::channel();
    let (first, second, ()) = tokio::join!(
        first,
        async {
            ready.await.unwrap();
            second.await
        },
        async {
            let ahead = ahead.await;
            go.send(()).unwrap();
            waits_for(operator, ahead).await;
            holder.rollback().await.unwrap();
        }
    );
    (first, second)
}
