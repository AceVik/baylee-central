//! Database-level owner, registration and concurrent withdrawal checks.
use super::{AccountStore, Error, Identity, Token};
use central_postgres::{Session, mcp_oauth::Registration};
use sea_orm::{ConnectionTrait, DatabaseConnection};
const REG: Registration<'static> = Registration {
    resource: "https://central.invalid/mcp/account",
    client_id: "desktop",
    redirect_uri: "http://127.0.0.1:58422/cb",
};
fn token() -> Token {
    Token::generate().unwrap()
}
async fn cookie(store: &AccountStore, id: Identity) -> Token {
    let t = token();
    store
        .issue_session(
            &store.credential(id).await.unwrap().unwrap(),
            Session::Browser(&t),
        )
        .await
        .unwrap();
    t
}
pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    first: Identity,
    second: Identity,
    native: &Token,
) {
    let owner = cookie(store, first).await;
    let other = cookie(store, second).await;
    let grants = store.mcp_grants();
    let pending = token();
    let code = token();
    let access = token();
    let digest = [83; 32];
    assert_eq!(
        grants.begin(REG, native, &pending, digest, None).await,
        Err(Error::Rejected)
    );
    grants
        .begin(REG, &owner, &pending, digest, Some("user-state"))
        .await
        .unwrap();
    assert_eq!(
        grants.decide(REG, &other, &pending, Some(&code)).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        grants
            .decide(REG, &owner, &pending, Some(&code))
            .await
            .unwrap()
            .as_deref(),
        Some("user-state")
    );
    for elsewhere in [
        Registration {
            resource: "https://else.invalid/mcp/account",
            ..REG
        },
        Registration {
            client_id: "other",
            ..REG
        },
        Registration {
            redirect_uri: "http://127.0.0.1:58422/different",
            ..REG
        },
    ] {
        assert_eq!(
            grants.exchange(elsewhere, &code, digest, &access).await,
            Err(Error::Rejected)
        );
    }
    let second_access = token();
    let (a, b) = tokio::join!(
        grants.exchange(REG, &code, digest, &access),
        grants.exchange(REG, &code, digest, &second_access)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let live = if a.is_ok() { &access } else { &second_access };
    grants.withdraw(REG, &other).await.unwrap();
    assert!(grants.read(REG, live).await.is_ok());
    assert_eq!(
        grants
            .read(
                Registration {
                    client_id: "other",
                    ..REG
                },
                live
            )
            .await
            .err(),
        Some(Error::Rejected)
    );
    // A changed credential revision rejects a previously valid grant even
    // while the parent session row is still physically present.
    db.execute_unprepared("UPDATE central_identity.accounts SET credential_revision=credential_revision+1 WHERE username_key='alice'").await.unwrap();
    assert_eq!(grants.read(REG, live).await.err(), Some(Error::Rejected));
    db.execute_unprepared("UPDATE central_identity.accounts SET credential_revision=credential_revision-1 WHERE username_key='alice'").await.unwrap();
    for _ in 0..4 {
        grants
            .begin(REG, &owner, &pending, digest, None)
            .await
            .unwrap();
        grants
            .decide(REG, &owner, &pending, Some(&code))
            .await
            .unwrap();
        let (_, removed) = tokio::join!(
            grants.exchange(REG, &code, digest, &access),
            grants.withdraw(REG, &owner)
        );
        removed.unwrap();
        assert_eq!(grants.read(REG, &access).await.err(), Some(Error::Rejected));
        assert_eq!(
            grants.exchange(REG, &code, digest, &access).await,
            Err(Error::Rejected)
        );
    }
    store.logout(Session::Browser(&owner)).await.unwrap();
    store.logout(Session::Browser(&other)).await.unwrap();
}
