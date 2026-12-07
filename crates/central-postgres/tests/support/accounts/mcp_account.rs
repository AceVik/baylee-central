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
    let issued = replay_controls(store, &owner, &pending, &code, &access, digest).await;
    let live = &issued;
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

async fn replay_controls(
    store: &AccountStore,
    owner: &Token,
    pending: &Token,
    code: &Token,
    access: &Token,
    digest: [u8; 32],
) -> Token {
    let grants = store.mcp_grants();
    let second_access = token();
    let (a, b) = tokio::join!(
        grants.exchange(REG, code, digest, access),
        grants.exchange(REG, code, digest, &second_access)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    // The second valid redemption denies the replay and retires the first grant.
    for retired in [access, &second_access] {
        assert_eq!(grants.read(REG, retired).await.err(), Some(Error::Rejected));
    }
    let fresh_code = token();
    let live = token();
    grants
        .begin(REG, owner, pending, digest, None)
        .await
        .unwrap();
    grants
        .decide(REG, owner, pending, Some(&fresh_code))
        .await
        .unwrap();
    grants
        .exchange(REG, &fresh_code, digest, &live)
        .await
        .unwrap();
    for (registration, attempted_code, attempted_proof) in [
        (REG, code, digest),
        (REG, &fresh_code, [84; 32]),
        (
            Registration {
                client_id: "other",
                ..REG
            },
            &fresh_code,
            digest,
        ),
    ] {
        assert_eq!(
            grants
                .exchange(registration, attempted_code, attempted_proof, access)
                .await,
            Err(Error::Rejected)
        );
        assert!(grants.read(REG, &live).await.is_ok());
    }
    live
}
