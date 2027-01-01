use super::config;
use central_api::{
    Endpoint, Error, Token,
    wire::{GatewayPurpose::Admit, Identity, MigrationState},
};
use central_crypto::{
    Context,
    opaque::{Enrollment, Login, server::ServerKeys},
    vault::{MasterKey, ObjectContext, WrappedMasterKey},
};
use central_postgres::{AccountStore, Credential};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use std::pin::Pin;

mod about;
mod admin;
mod admin_countries;
mod admin_games;
mod admin_orders;
mod admin_stats;
mod admin_sums;
mod advent;
mod assistant;
mod challenges;
mod chat;
mod deletion;
mod devices;
mod donations;
mod email;
mod erasure;
mod gateways;
mod kinds;
mod legacy_store;
mod live;
mod mcp_account;
mod migration;
mod notifications;
mod objects;
mod page;
mod pairing;
mod password;
mod pictures;
mod profiles;
mod races;
mod ranked;
mod recovery;
mod register;
mod registration;
mod renewal;
mod reports;
mod reset;
mod revocation_race;
mod single_session;
mod social;
mod telegram;
mod terms;
mod tower_awards;
mod web_play;

/// Makes one part of the suite on the heap. Unoptimised, a caller keeps room in
/// its own frame for every future it awaits, and the whole suite is one future
/// on a test thread of two megabytes. Here only a pointer is left to it.
fn apart<F: Future<Output = ()>>(part: impl FnOnce() -> F) -> Pin<Box<F>> {
    Box::pin(part())
}

fn context(identity: Identity) -> Context {
    Context::new(
        Endpoint::development("http://127.0.0.1:28780")
            .unwrap()
            .issuer(),
        identity.account,
        identity.epoch,
    )
    .unwrap()
}

/// The runtime role's grants as the installer applies them.
const GRANTS: &str = include_str!("../../../../ops/grants.sql");

/// Applies the grants as the installer does: as the login that owns the
/// tables, which is no superuser, and from a file without a backslash (`psql`
/// takes one for a command of its own, and the installer refuses such a file).
async fn grant(operator: &DatabaseConnection) {
    assert!(!GRANTS.contains('\\'), "ops/grants.sql is SQL only");
    let login = operator
        .query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT rolsuper FROM pg_catalog.pg_roles WHERE rolname = current_user",
        ))
        .await
        .unwrap()
        .unwrap();
    assert!(!login.try_get::<bool>("", "rolsuper").unwrap());
    operator.execute_unprepared(GRANTS).await.unwrap();
}

/// The installer starts the previous release again when the new one does
/// not come up, over the migrations and the grants already applied. Its
/// startup check must therefore pass on both; with one right more on a table
/// it knows it does not, so the check would notice.
async fn previous_release_starts(operator: &DatabaseConnection) {
    let runtime =
        central_postgres::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    let accepted = async || {
        runtime
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                include_str!("previous_release_grants.sql"),
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get::<bool>("", "allowed")
            .unwrap()
    };
    assert!(accepted().await, "the previous release would not start");
    let column = "(season_id) ON central_identity.ranked_matches";
    operator
        .execute_unprepared(&format!("GRANT UPDATE {column} TO central_runtime"))
        .await
        .unwrap();
    let wider = accepted().await;
    operator
        .execute_unprepared(&format!("REVOKE UPDATE {column} FROM central_runtime"))
        .await
        .unwrap();
    assert!(!wider);
    runtime.close().await.unwrap();
}

pub(crate) async fn advent_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    advent::run(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

/// The AI players alone, over the deployed grants.
pub(crate) async fn ai_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    ranked::ai_players(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

/// Replicated ranked matches alone, over the deployed grants.
pub(crate) async fn replicated_matches(operator: &DatabaseConnection) {
    replicas_only(operator, ranked::replicas::Part::TwoHosts).await;
}

/// Those that go on with one of their two hosts.
pub(crate) async fn one_host_left(operator: &DatabaseConnection) {
    replicas_only(operator, ranked::replicas::Part::OneHostLeft).await;
}

async fn replicas_only(operator: &DatabaseConnection, part: ranked::replicas::Part) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    ranked::replicated(&store, operator, &ServerKeys::generate(), part).await;
    store.close().await.unwrap();
}

/// What an administrator reads and orders alone, over the deployed grants.
pub(crate) async fn administration_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    administration(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

/// The browser's sign-in at a gateway alone, over the deployed grants.
pub(crate) async fn web_play_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    web_play::run(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

/// The two ways to play in a browser, at a gateway and in Baylee's own page, and the
/// sign-in with a device's own key.
async fn browsers(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    apart(|| web_play::run(store, operator, keys)).await;
    apart(|| page::run(store, operator, keys)).await;
    apart(|| devices::run(store, operator, keys)).await;
}

/// Signing in with a device's own key alone, over the deployed grants.
pub(crate) async fn devices_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    devices::run(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

/// Signing in from Baylee's own page alone, over the deployed grants.
pub(crate) async fn page_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    page::run(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

pub(crate) async fn tower_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    let keys = ServerKeys::generate();
    challenges::tower_only(&store, operator, &keys).await;
    store.close().await.unwrap();
}

pub(crate) async fn awards_only(operator: &DatabaseConnection) {
    grant(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    tower_awards::run(&store, operator, &ServerKeys::generate()).await;
    store.close().await.unwrap();
}

async fn administration(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    admin::run(store, operator, keys).await;
    admin_games::run(store, operator, keys).await;
    admin_orders::run(store, operator, keys).await;
    admin_stats::run(store, operator, keys).await;
    admin_countries::run(store, operator, keys).await;
    about::run(store, operator, keys).await;
    telegram::run(store, operator, keys).await;
}

pub(crate) async fn run(operator: &DatabaseConnection) {
    // Default grants are insufficient. Grant only the runtime CRUD operations.
    assert!(
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .is_err()
    );
    // The deployed grants, exactly: the store's startup check must accept them.
    grant(operator).await;
    previous_release_starts(operator).await;
    let store =
        AccountStore::connect_dev(config("central_runtime", "CENTRAL_TEST_RUNTIME_PASSWORD"))
            .await
            .unwrap();
    assert!(
        AccountStore::connect_dev(config("central_migrator", "CENTRAL_TEST_MIGRATOR_PASSWORD"))
            .await
            .is_err()
    );
    let generated = ServerKeys::generate();
    let persisted = generated.to_secret_bytes();
    assert_eq!(persisted.len(), 129);
    let keys = ServerKeys::from_secret_bytes(&persisted).unwrap();
    for length in [0, 1, 128, 130] {
        assert!(ServerKeys::from_secret_bytes(&vec![1; length]).is_err());
    }
    let first = enroll(&store, &keys, "synthetic-a", "alice").await;
    let second = enroll(&store, &keys, "synthetic-b", "bob").await;
    let alice = login(&store, &keys, first).await;
    let bob = login(&store, &keys, second).await;
    assert!(
        store
            .reserve_legacy(
                "synthetic-a",
                "alice",
                None,
                None,
                &Token::generate().unwrap()
            )
            .await
            .is_err()
    );
    assert!(
        store
            .reserve_legacy(
                "synthetic-c",
                "alice",
                None,
                None,
                &Token::generate().unwrap()
            )
            .await
            .is_err()
    );
    assert_eq!(
        store.discover("ALICE").await.unwrap().unwrap().account,
        first.account
    );
    assert!(store.discover("nobody").await.unwrap().is_none());
    apart(|| mcp_account::run(&store, operator, first, second, &alice)).await;
    sessions(&store, &alice, &bob).await;
    expiry_and_revision(&store, operator, &keys, first).await;
    apart(|| ranked::run(&store, operator, &keys)).await;
    apart(|| advent::run(&store, operator, &keys)).await;
    apart(|| gateways::run(&store, operator, &keys)).await;
    apart(|| single_session::run(&store, &keys)).await;
    apart(|| revocation_race::run(&store, operator, &keys)).await;
    apart(|| objects::run(&store, operator, &keys)).await;
    apart(|| migration::run(&store, operator, &keys)).await;
    apart(|| terms::run(&store, operator, &keys)).await;
    apart(|| kinds::run(&store, operator, &keys)).await;
    apart(|| registration::run(&store, operator, &keys)).await;
    apart(|| register::run(&store, operator, &keys)).await;
    apart(|| renewal::run(&store, operator, &keys)).await;
    apart(|| recovery::run(&store, operator, &keys)).await;
    apart(|| profiles::run(&store, operator, &keys)).await;
    apart(|| password::run(&store, operator, &keys)).await;
    apart(|| assistant::run(&store, operator, &keys)).await;
    apart(|| administration(&store, operator, &keys)).await;
    apart(|| reset::run(&store, operator, &keys)).await;
    apart(|| deletion::run(&store, operator, &keys)).await;
    apart(|| erasure::run(&store, operator, &keys)).await;
    apart(|| pairing::run(&store, operator, &keys)).await;
    apart(|| browsers(&store, operator, &keys)).await;
    apart(|| reports::run(&store, operator, &keys)).await;
    apart(|| chat::run(&store, operator, &keys)).await;
    apart(|| social::run(&store, operator, &keys)).await;
    apart(|| live::run(&store, operator, &keys)).await;
    apart(|| notifications::run(&store, operator, &keys)).await;
    apart(|| email::run(&store, operator, &keys)).await;
    apart(|| pictures::run(&store, operator, &keys)).await;
    apart(|| challenges::run(&store, operator, &keys)).await;
    apart(|| tower_awards::run(&store, operator, &keys)).await;
    apart(|| races::run(&store, operator, &keys)).await;
    apart(|| donations::run(&store, operator)).await;
    // Last: its sweep deletes every unenrolled legacy reservation.
    apart(|| legacy_store::run(&store, operator, &keys)).await;
    // After all: it moves every gateway's revocation stream.
    apart(|| erasure::step(&store, operator, &keys)).await;
    store.close().await.unwrap();
}

async fn enroll(store: &AccountStore, keys: &ServerKeys, legacy: &str, name: &str) -> Identity {
    let stale = Token::generate().unwrap();
    let identity = store
        .reserve_legacy(legacy, name, None, None, &stale)
        .await
        .unwrap();
    let ticket = Token::generate().unwrap();
    assert_eq!(
        store
            .reserve_legacy(legacy, name, None, None, &ticket)
            .await
            .unwrap()
            .account,
        identity.account
    );
    assert!(store.enrollment(&stale).await.is_err());
    let context = context(identity);
    let (enrollment, request) =
        Enrollment::start("synthetic strong password".into(), context).unwrap();
    let response = keys.enrollment_response(context, &request).unwrap();
    let enrolled = enrollment.finish(&response).unwrap();
    let master = MasterKey::generate().unwrap();
    let wrapped = enrolled.wrapping_key.wrap(&master).unwrap();
    let object = ObjectContext::new(context, identity.account, 1).unwrap();
    let document = master.seal_object(object, name.as_bytes()).unwrap();
    assert!(
        store
            .enroll(&ticket, &enrolled.upload, &[1; 72], &document, None)
            .await
            .is_err()
    );
    assert_eq!(
        store
            .enroll(
                &ticket,
                &enrolled.upload,
                wrapped.as_bytes(),
                &document,
                Some(wrapped.as_bytes())
            )
            .await,
        Err(Error::Rejected),
        "a legacy account takes no recovery wrapper, refused before the schema's rule"
    );
    assert!(
        store.credential(identity).await.unwrap().is_none(),
        "a failed enrollment creates no partial credential"
    );
    store
        .enroll(
            &ticket,
            &enrolled.upload,
            wrapped.as_bytes(),
            &document,
            None,
        )
        .await
        .unwrap();
    assert!(
        store
            .enroll(
                &ticket,
                &enrolled.upload,
                wrapped.as_bytes(),
                &document,
                None
            )
            .await
            .is_err()
    );
    assert!(store.enrollment(&ticket).await.is_err());
    assert!(store.legacy_status(legacy).await.unwrap().1 == MigrationState::Enrolled);
    identity
}

async fn login(store: &AccountStore, keys: &ServerKeys, identity: Identity) -> Token {
    let credential = store.credential(identity).await.unwrap().unwrap();
    let record = ServerKeys::enrollment_record(&credential.record).unwrap();
    let (login, request) =
        Login::start("synthetic strong password".into(), context(identity)).unwrap();
    let (attempt, response) = keys
        .start_login(context(identity), Some(&record), &request)
        .unwrap();
    let result = login.finish(&response).unwrap();
    attempt.finish(&result.finalization).unwrap();
    let token = Token::generate().unwrap();
    let wrapped = store
        .issue_session(&credential, &token)
        .await
        .unwrap()
        .wrapped_master;
    let master = result
        .wrapping_key
        .unwrap(&WrappedMasterKey::from_bytes(&wrapped).unwrap())
        .unwrap();
    let (revision, document) = store.document(&token).await.unwrap();
    master
        .open_object(
            ObjectContext::new(context(identity), identity.account, revision).unwrap(),
            &document,
        )
        .unwrap();
    token
}

async fn sessions(store: &AccountStore, alice: &Token, bob: &Token) {
    assert!(store.document(&Token::generate().unwrap()).await.is_err());
    let (_, original) = store.document(alice).await.unwrap();
    let (_, bob_original) = store.document(bob).await.unwrap();
    assert_ne!(original, bob_original);
    // No token before the restore is confirmed.
    assert!(
        store
            .gateway_grant(alice, &["synthetic-gateway"], false, Admit, [1; 16])
            .await
            .is_err()
    );
    assert!(store.confirm_restore(alice, 2).await.is_err());
    store.confirm_restore(alice, 1).await.unwrap();
    assert!(store.legacy_status("synthetic-a").await.unwrap().1 == MigrationState::Restored);
    // Restored, but the move is still open: no admission at the official gateway.
    assert!(
        store
            .gateway_grant(alice, &["synthetic-gateway"], false, Admit, [1; 16])
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(
        store.write_document(alice, 1, &original),
        store.write_document(alice, 1, &original)
    );
    assert!(matches!(
        (a, b),
        (Ok(()), Err(Error::Conflict)) | (Err(Error::Conflict), Ok(()))
    ));
    assert_eq!(store.document(alice).await.unwrap().0, 2);
    assert_eq!(store.document(bob).await.unwrap(), (1, bob_original));
    store.logout(alice).await.unwrap();
    assert!(store.document(alice).await.is_err());
    store.logout(alice).await.unwrap();
}

async fn expiry_and_revision(
    store: &AccountStore,
    operator: &DatabaseConnection,
    keys: &ServerKeys,
    first: Identity,
) {
    let credential = store.credential(first).await.unwrap().unwrap();
    let stale = Credential {
        revision: credential.revision - 1,
        ..credential
    };
    assert!(
        store
            .issue_session(&stale, &Token::generate().unwrap())
            .await
            .is_err()
    );
    let token = Token::generate().unwrap();
    store
        .reserve_legacy("expired", "expired", None, None, &token)
        .await
        .unwrap();
    operator.execute_unprepared("UPDATE central_identity.accounts SET enrollment_expires = clock_timestamp() - interval '1 second' WHERE legacy_id = 'expired'").await.unwrap();
    assert!(store.enrollment(&token).await.is_err());
    // Current ciphertext has deliberately stale AEAD metadata after the CAS race fixture.
    // A real client must refuse this, rather than silently create a new account document.
    let record = ServerKeys::enrollment_record(&stale.record).unwrap();
    let (wrong, request) =
        Login::start("incorrect synthetic password".into(), context(first)).unwrap();
    let (_, response) = keys
        .start_login(context(first), Some(&record), &request)
        .unwrap();
    assert!(wrong.finish(&response).is_err());
}
