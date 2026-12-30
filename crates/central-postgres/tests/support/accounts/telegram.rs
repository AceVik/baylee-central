//! One isolated bot, only synthetic accounts. Move PostgreSQL's clock for
//! particular rows, never sleep to test a lease or expiry.
use super::{
    AccountStore, DatabaseConnection, Error, ServerKeys, Token,
    admin::browser,
    admin_stats::{number, sql, uuid},
    enroll,
};
use central_api::{OFFICIAL_ORIGIN, admin::telegram::Settings};
use central_postgres::{appoint_admin, telegram::Outcome};

async fn issue(store: &AccountStore, cookie: &Token, channel: bool) -> Token {
    let state = store
        .telegram_settings(
            cookie,
            Settings::Issue {
                channel,
                german: true,
            },
        )
        .await
        .unwrap()
        .unwrap();
    let (code, kind) = state.issued.unwrap();
    assert_eq!(kind, channel);
    Token::from_hex(&code).unwrap()
}

async fn linking(store: &AccountStore, db: &DatabaseConnection, cookie: &Token) {
    let old = issue(store, cookie, false).await;
    assert!(!store.telegram_link(-23, &old).await.unwrap());
    assert!(
        !store
            .telegram_link(23, &Token::generate().unwrap())
            .await
            .unwrap()
    );
    sql(
        db,
        "UPDATE central_identity.telegram_codes SET expires=clock_timestamp()",
        vec![],
    )
    .await;
    assert!(!store.telegram_link(23, &old).await.unwrap());
    let code = issue(store, cookie, false).await;
    let (a, b) = tokio::join!(
        store.telegram_link(23, &code),
        store.telegram_link(23, &code)
    );
    assert_ne!(a.unwrap(), b.unwrap());
    assert!(!store.telegram_link(24, &code).await.unwrap());
    let state = store
        .telegram_settings(cookie, Settings::Read)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.targets[0].switches, 511);
    assert!(state.issued.is_none());
    let channel = issue(store, cookie, true).await;
    assert!(store.telegram_candidate(&channel).await.unwrap());
    assert!(store.telegram_link(-42, &channel).await.unwrap());
    let state = store
        .telegram_settings(cookie, Settings::Read)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.targets[0].switches, 3);
    assert_eq!(state.targets[1].switches, 508);
}

async fn ready(db: &DatabaseConnection) {
    sql(
        db,
        "UPDATE central_identity.telegram_targets SET next_send='-infinity'",
        vec![],
    )
    .await;
    sql(
        db,
        "UPDATE central_identity.telegram_jobs SET due='-infinity' WHERE due<>'infinity'",
        vec![],
    )
    .await;
}

async fn delivery(store: &AccountStore, db: &DatabaseConnection) {
    // A newer version is told once. The same one, a way back and forth again
    // or the website's older fallback copy are none.
    for version in ["v2", "v2", "v1", "v2"] {
        store.telegram_start(Some(1), version).await.unwrap();
    }
    for tag in ["v1", "v2", "v0.9", "v1", "v2"] {
        store.telegram_client_release(tag).await.unwrap();
    }
    let first = store.claim_telegram().await.unwrap().unwrap();
    assert_eq!(first.chat, -42);
    assert_eq!(first.text.lines().count(), 2);
    assert!(first.text.contains("Central") && first.text.contains("Client"));
    assert!(store.telegram_current(&first).await.unwrap());
    assert!(store.claim_telegram().await.unwrap().is_none());
    // Simulate process death before acknowledgement.
    ready(db).await;
    let retry = store.claim_telegram().await.unwrap().unwrap();
    store.finish_telegram(&first, Outcome::Sent).await.unwrap();
    assert!(store.telegram_current(&retry).await.unwrap());
    store
        .finish_telegram(&retry, Outcome::Retry(Some(33)))
        .await
        .unwrap();
    ready(db).await;
    assert!(store.claim_telegram().await.unwrap().is_none());
    sql(
        db,
        "UPDATE central_identity.telegram_state SET pause_until='-infinity'",
        vec![],
    )
    .await;
    let final_try = store.claim_telegram().await.unwrap().unwrap();
    store
        .finish_telegram(&final_try, Outcome::Sent)
        .await
        .unwrap();
    ready(db).await;
    assert!(store.claim_telegram().await.unwrap().is_none());
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let owner = enroll(store, keys, "tg-admin", "tg-admin").await;
    appoint_admin(db, "tg-admin").await.unwrap();
    let cookie = browser(store, owner).await;
    assert!(
        store
            .telegram_settings(&cookie, Settings::Read)
            .await
            .unwrap()
            .is_none()
    );
    store.telegram_start(Some(1), "v1").await.unwrap();
    store.telegram_username("central_test_bot").await.unwrap();
    linking(store, db, &cookie).await;
    delivery(store, db).await;
    let other = super::profiles::registration(store, keys, "tg-peer", Some("SyntheticPeer")).await;
    let stranger = browser(store, other).await;
    assert!(matches!(
        store.telegram_settings(&stranger, Settings::Read).await,
        Err(Error::Rejected)
    ));
    let batch = store.claim_telegram().await.unwrap().unwrap();
    assert_eq!(batch.text, "Neue Registrierung");
    store
        .finish_telegram(&batch, Outcome::Blocked)
        .await
        .unwrap();
    let state = store
        .telegram_settings(&cookie, Settings::Read)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].switches, 511);
    first_play(store, db, keys, other).await;
    store
        .telegram_settings(
            &cookie,
            Settings::Save {
                channel: false,
                german: false,
                switches: 2,
            },
        )
        .await
        .unwrap();
    sql(db,"INSERT INTO central_identity.social_contacts(low,high,requested_by) VALUES(least($1::uuid,$2::uuid),greatest($1,$2),$2)",vec![uuid(owner.account).into(),uuid(other.account).into()]).await;
    let batch = store.claim_telegram().await.unwrap().unwrap();
    assert!(batch.text.starts_with("Contact request from "));
    asked_again(store, db, batch, [owner.account, other.account]).await;
    let batch = store.claim_telegram().await.unwrap().unwrap();
    store
        .telegram_settings(&cookie, Settings::Unlink { channel: false })
        .await
        .unwrap();
    assert!(!store.telegram_current(&batch).await.unwrap());
    let pending = issue(store, &cookie, true).await;
    sql(
        db,
        "DELETE FROM central_identity.account_roles WHERE account_id=$1",
        vec![uuid(owner.account).into()],
    )
    .await;
    assert!(!store.telegram_candidate(&pending).await.unwrap());
    assert_eq!(
        number(
            db,
            "SELECT count(*) AS n FROM central_identity.telegram_jobs",
            vec![]
        )
        .await,
        0
    );
    store.telegram_start(None, "v2").await.unwrap();
}

/// Taking a request back and asking again tells nothing new for a day.
async fn asked_again(
    store: &AccountStore,
    db: &DatabaseConnection,
    batch: central_postgres::telegram::Batch,
    [owner, other]: [[u8; 16]; 2],
) {
    let request = || async {
        store.telegram_sweep().await.unwrap();
        sql(
            db,
            "DELETE FROM central_identity.social_contacts WHERE requested_by=$1",
            vec![uuid(other).into()],
        )
        .await;
        sql(db,"INSERT INTO central_identity.social_contacts(low,high,requested_by) VALUES(least($1::uuid,$2::uuid),greatest($1,$2),$2)",vec![uuid(owner).into(),uuid(other).into()]).await;
        ready(db).await;
    };
    request().await;
    store.finish_telegram(&batch, Outcome::Sent).await.unwrap();
    request().await;
    assert!(store.claim_telegram().await.unwrap().is_none());
    sql(
        db,
        "UPDATE central_identity.telegram_jobs SET created=created-interval '1 day'",
        vec![],
    )
    .await;
    request().await;
}

pub(super) async fn enable(store: &AccountStore, db: &DatabaseConnection, account: [u8; 16]) {
    store.telegram_start(Some(1), "v1").await.unwrap();
    sql(
        db,
        "INSERT INTO central_identity.account_roles(account_id,role) VALUES($1,'admin')",
        vec![uuid(account).into()],
    )
    .await;
    sql(db,"INSERT INTO central_identity.telegram_targets(account_id,channel,chat,german) VALUES($1,false,42,false)",vec![uuid(account).into()]).await;
}

pub(super) async fn disable(store: &AccountStore, db: &DatabaseConnection, account: [u8; 16]) {
    sql(
        db,
        "DELETE FROM central_identity.account_roles WHERE account_id=$1",
        vec![uuid(account).into()],
    )
    .await;
    store.telegram_start(None, "v1").await.unwrap();
}

pub(super) async fn chat_due(store: &AccountStore, db: &DatabaseConnection) {
    assert!(store.claim_telegram().await.unwrap().is_none());
    assert_eq!(
        number(
            db,
            "SELECT count(*) AS n FROM central_identity.telegram_jobs
        WHERE event=1 AND due-created BETWEEN interval '119 seconds' AND interval '121 seconds'",
            vec![]
        )
        .await,
        1
    );
    ready(db).await;
    let batch = store.claim_telegram().await.unwrap().unwrap();
    assert!(batch.text.starts_with("Message from "));
    assert!(!batch.text.contains("private test message"));
    store.finish_telegram(&batch, Outcome::Sent).await.unwrap();
    ready(db).await;
    assert!(store.claim_telegram().await.unwrap().is_none());
}

pub(super) async fn fetched(db: &DatabaseConnection) {
    assert_eq!(
        number(
            db,
            "SELECT count(*) AS n FROM central_identity.telegram_jobs WHERE event=1",
            vec![]
        )
        .await,
        0
    );
}

async fn played(store: &AccountStore, keys: &ServerKeys, other: super::Identity, marker: u8) {
    use central_api::wire::GatewayPurpose::Admit;
    let session = super::login(store, keys, other).await;
    store.confirm_restore(&session, 1).await.unwrap();
    store
        .gateway_grant(&session, &[OFFICIAL_ORIGIN], false, Admit, [marker; 16])
        .await
        .unwrap();
    store
        .logout(central_postgres::Session::Native(&session))
        .await
        .unwrap();
}

async fn first_play(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    other: super::Identity,
) {
    sql(
        db,
        "INSERT INTO central_identity.gateways(official,origin,name,version,website)
        VALUES(true,$1,'Synthetic gateway','1',$1)",
        vec![OFFICIAL_ORIGIN.into()],
    )
    .await;
    // Whoever was here before the bot is no new player.
    sql(
        db,
        "UPDATE central_identity.telegram_state SET since=clock_timestamp()",
        vec![],
    )
    .await;
    played(store, keys, other, 90).await;
    assert!(store.claim_telegram().await.unwrap().is_none());
    sql(
        db,
        "UPDATE central_identity.telegram_state SET since='-infinity'",
        vec![],
    )
    .await;
    for marker in [91, 92] {
        played(store, keys, other, marker).await;
    }
    // Two gateways on two versions, and one that went back.
    for version in ["1", "2", "1", "2"] {
        sql(db,"UPDATE central_identity.gateways SET version=$1,last_seen=clock_timestamp() WHERE official",vec![version.into()]).await;
        store.telegram_gateway_release().await.unwrap();
    }
    ready(db).await;
    let batch = store.claim_telegram().await.unwrap().unwrap();
    assert_eq!(batch.text.lines().count(), 2);
    assert!(batch.text.contains("Synthetic gateway"));
    assert!(batch.text.contains("Gateway 2"));
    store.finish_telegram(&batch, Outcome::Sent).await.unwrap();
    ready(db).await;
    sql(
        db,
        "DELETE FROM central_identity.gateways WHERE official AND name='Synthetic gateway'",
        vec![],
    )
    .await;
}
