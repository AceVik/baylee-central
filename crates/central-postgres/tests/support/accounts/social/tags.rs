//! A pending contact survives a tag change before chat enrollment. A
//! concurrent acceptance addressed to an obsolete tag does not go through.
use super::super::{Identity, chat, config, revocation_race::wait_for_runtime_lock};
use super::{
    AccountStore, Action, ConnectionTrait, DatabaseConnection, Error, Relation, Session, Token,
    change, list,
};
use central_api::chat::{ChatRequest, ChatResponse};
use central_crypto::chat::DeviceSecrets;
use sea_orm::TransactionTrait;
use std::collections::BTreeSet;

const INITIAL: u32 = 2_147_483_601;
const CHANGED: u32 = 2_147_483_604;

pub(super) async fn pending(
    store: &AccountStore,
    operator: &DatabaseConnection,
    [a, b, c]: [Identity; 3],
    [alice, bob]: [&Token; 2],
) {
    operator
        .execute_unprepared(
            "INSERT INTO central_identity.account_roles (account_id, role)
             SELECT id, 'admin' FROM central_identity.accounts WHERE legacy_id = 'social-c'",
        )
        .await
        .unwrap();
    let browser = Token::generate().unwrap();
    store
        .issue_session(
            &store.credential(c).await.unwrap().unwrap(),
            Session::Browser(&browser),
        )
        .await
        .unwrap();
    let changed = store
        .set_tag_concerning(&browser, a.account, CHANGED)
        .await
        .unwrap();
    assert_eq!(changed.social, BTreeSet::from([b.account]));
    assert_eq!(changed.pair, None);
    assert!(changed.chat.is_empty());
    assert_eq!(
        store
            .set_tag_concerning(&browser, a.account, CHANGED)
            .await
            .unwrap(),
        central_postgres::Concerns::default()
    );
    store.logout(Session::Browser(&browser)).await.unwrap();
    operator
        .execute_unprepared(
            "DELETE FROM central_identity.account_roles
             WHERE account_id = (SELECT id FROM central_identity.accounts WHERE legacy_id = 'social-c')",
        )
        .await
        .unwrap();
    // A client still holding the earlier profile cannot attest that tag.
    // Its unexpired session still reads pending contacts without a device.
    let device = DeviceSecrets::from_bytes(&[139; 96]);
    let register = |tag| ChatRequest::Register {
        device: chat::registration(&device, tag),
    };
    assert!(matches!(
        chat::call(store, alice, register(INITIAL)).await,
        Err(Error::Rejected)
    ));
    let incoming = list(store, bob).await;
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].person.tag, CHANGED);
    assert_eq!(incoming[0].relation, Relation::Incoming);
    assert_eq!(list(store, alice).await[0].relation, Relation::Outgoing);
    assert_eq!(
        change(store, bob, INITIAL, Action::Accept).await,
        Err(Error::Rejected)
    );
    raced_acceptance(store, operator, bob).await;
    let incoming = list(store, bob).await;
    assert_eq!(incoming[0].person.tag, INITIAL);
    assert_eq!(incoming[0].relation, Relation::Incoming);
    assert!(matches!(
        chat::call(store, alice, register(CHANGED)).await,
        Err(Error::Rejected)
    ));
    assert!(matches!(
        chat::call(store, alice, register(INITIAL)).await,
        Ok(ChatResponse::Registered { id }) if id == device.device_id()
    ));
}

async fn raced_acceptance(store: &AccountStore, operator: &DatabaseConnection, bob: &Token) {
    let observer =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    let held = operator.begin().await.unwrap();
    // The old tag still resolves until the held transaction commits.
    held.execute_unprepared(
        "UPDATE central_identity.accounts SET tag = 2147483601 WHERE legacy_id = 'social-a'",
    )
    .await
    .unwrap();
    let (result, ()) = tokio::join!(change(store, bob, CHANGED, Action::Accept), async {
        wait_for_runtime_lock(&observer, "ORDER BY id FOR UPDATE").await;
        held.commit().await.unwrap();
    });
    observer.close().await.unwrap();
    assert_eq!(result, Err(Error::Rejected));
}
