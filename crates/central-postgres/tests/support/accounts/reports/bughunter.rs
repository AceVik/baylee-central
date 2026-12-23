//! Real report intake and profile reads through the restricted runtime.
//! Only the isolated fixture operator can set the DB's filing clock.
use super::super::profiles::{browser, registration};
use super::{
    AccountStore, DatabaseConnection, Error, ReportIntake, ReportKind, ServerKeys, Session, Token,
    Uuid, count, gzip, intake, login, sql,
};
use central_api::{
    OFFICIAL_ORIGIN, profile::handle, reports::BugHunterAttribution, social::SocialBadgeKind,
    wire::GatewayPurpose::Admit,
};
use central_postgres::Filer;

fn bug(sid: [u8; 16], key: u8) -> ReportIntake {
    let mut report = intake(ReportKind::Bug, "Synthetic bug", &gzip(1, 10), None);
    report.bughunter = Some(BugHunterAttribution {
        sid,
        request_id: [key; 16],
    });
    report
}

async fn total(store: &AccountStore, cookie: &Token) -> Option<u32> {
    let badges = store.own_badges(cookie).await.unwrap();
    badges
        .social_badges
        .iter()
        .find(|b| b.kind == SocialBadgeKind::BugHunter)
        .map(|b| b.count)
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    registered: &Filer,
) {
    let owner = registration(store, keys, "hunter-fixture", Some("HunterTest")).await;
    let native = login(store, keys, owner).await;
    store.confirm_restore(&native, 1).await.unwrap();
    let cookie = browser(store, owner).await;
    let sid = store
        .gateway_grant(&native, &[OFFICIAL_ORIGIN], false, Admit, [201; 16])
        .await
        .unwrap()
        .sid;
    let bridge = store.official_filer().await.unwrap();
    let early = bug(sid, 1);
    check_attribution(store, &native, registered, &bridge, &early).await;

    sql(
        db,
        "ALTER TABLE central_identity.reports ALTER COLUMN created_at
        SET DEFAULT TIMESTAMPTZ '2026-12-31 22:59:59.999999+00'",
        vec![],
    )
    .await;
    let previous = store.file_report(&bridge, &early).await.unwrap();
    sql(
        db,
        "ALTER TABLE central_identity.reports ALTER COLUMN created_at
        SET DEFAULT TIMESTAMPTZ '2026-12-31 23:00:00+00'",
        vec![],
    )
    .await;
    assert_eq!(store.file_report(&bridge, &early).await, Ok(previous));
    let anonymous = intake(ReportKind::Bug, "No attribution", &gzip(1, 10), None);
    store.file_report(&bridge, &anonymous).await.unwrap();
    assert_eq!(total(store, &cookie).await, None);

    let first = bug(sid, 2);
    let (a, b) = tokio::join!(
        store.file_report(&bridge, &first),
        store.file_report(&bridge, &first)
    );
    let id = a.unwrap();
    assert_eq!(b, Ok(id));
    assert_eq!(total(store, &cookie).await, Some(1));
    same_key_other_owner(store, db, keys, &bridge, id).await;
    // The report may disappear. Redelivery after a purge still earns no second badge.
    sql(
        db,
        "DELETE FROM central_identity.reports WHERE id=$1",
        vec![Uuid::from_bytes(id).into()],
    )
    .await;
    store.file_report(&bridge, &first).await.unwrap();
    assert_eq!(total(store, &cookie).await, Some(1));
    store.file_report(&bridge, &bug(sid, 3)).await.unwrap();
    assert_eq!(total(store, &cookie).await, Some(2));
    check_profile(store, &cookie).await;
    reject_ai(store, db, &bridge, owner.account, sid).await;
    sql(
        db,
        "ALTER TABLE central_identity.reports ALTER COLUMN created_at
        SET DEFAULT pg_catalog.clock_timestamp()",
        vec![],
    )
    .await;
    store.logout(Session::Native(&native)).await.unwrap();
    assert_eq!(
        store.file_report(&bridge, &bug(sid, 4)).await,
        Err(Error::Rejected)
    );
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![Uuid::from_bytes(owner.account).into()],
    )
    .await;
    assert_eq!(
        count(
            db,
            "SELECT count(*) AS n FROM central_identity.bughunter_receipts
        WHERE account_id=$1",
            vec![Uuid::from_bytes(owner.account).into()]
        )
        .await,
        0
    );
}

async fn check_attribution(
    store: &AccountStore,
    native: &Token,
    registered: &Filer,
    bridge: &Filer,
    early: &ReportIntake,
) {
    let other = store
        .gateway_grant(native, &["https://other.invalid"], false, Admit, [202; 16])
        .await
        .unwrap()
        .sid;
    assert_eq!(
        store.file_report(registered, early).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        store.file_report(bridge, &bug(other, 1)).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        store.file_report(bridge, &bug([203; 16], 1)).await,
        Err(Error::Rejected)
    );
}

async fn same_key_other_owner(
    store: &AccountStore,
    db: &DatabaseConnection,
    keys: &ServerKeys,
    bridge: &Filer,
    original: [u8; 16],
) {
    let owner = registration(store, keys, "hunter-other", Some("HunterOther")).await;
    let native = login(store, keys, owner).await;
    store.confirm_restore(&native, 1).await.unwrap();
    let sid = store
        .gateway_grant(&native, &[OFFICIAL_ORIGIN], false, Admit, [204; 16])
        .await
        .unwrap()
        .sid;
    let other = store.file_report(bridge, &bug(sid, 2)).await.unwrap();
    assert_ne!(other, original);
    assert_eq!(total(store, &browser(store, owner).await).await, Some(1));
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![Uuid::from_bytes(owner.account).into()],
    )
    .await;
}

async fn check_profile(store: &AccountStore, cookie: &Token) {
    let tag = store
        .account_summary(Session::Browser(cookie))
        .await
        .unwrap()
        .tag
        .unwrap();
    let name = handle("HunterTest", tag);
    let profile = store.public_profile(&name).await.unwrap();
    assert!(
        profile
            .badges
            .social_badges
            .contains(&SocialBadgeKind::BugHunter.progress(2))
    );
    assert_eq!(
        store
            .recruiter_badge(Session::Browser(cookie))
            .await
            .unwrap()
            .kind,
        SocialBadgeKind::Recruiter
    );
    let mut details = store.profile_details(cookie).await.unwrap();
    details.public_profile = false;
    store.set_profile_details(cookie, &details).await.unwrap();
    assert_eq!(store.public_profile(&name).await, Err(Error::Rejected));
    assert_eq!(total(store, cookie).await, Some(2));
}

async fn reject_ai(
    store: &AccountStore,
    db: &DatabaseConnection,
    bridge: &Filer,
    account: [u8; 16],
    sid: [u8; 16],
) {
    let account = Uuid::from_bytes(account);
    sql(
        db,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label,daily_games)
        VALUES ($1,'model','model:synthetic','Synthetic',1)",
        vec![account.into()],
    )
    .await;
    assert_eq!(
        store.file_report(bridge, &bug(sid, 4)).await,
        Err(Error::Rejected)
    );
    sql(
        db,
        "DELETE FROM central_identity.ai_players WHERE account_id=$1",
        vec![account.into()],
    )
    .await;
}
