//! Two distinct accounts compete for the last bytes through the runtime role.
use super::{AccountStore, Error, Token};
use central_api::{
    admin::AdminAnswer,
    chat_media::{Answer, Evidence, Kind, Limits, Request, Upload},
};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement, prelude::Uuid};

pub(super) async fn for_group(store: &AccountStore, token: &Token) -> ([u8; 16], Token) {
    let secret = Token::generate().unwrap();
    let file = Upload {
        kind: Kind::Picture,
        bytes: 1,
        access: secret.digest(),
        sha256: [1; 32],
    };
    let id = store
        .media_reserve(
            token,
            &file,
            Limits::default(),
            std::future::ready(Ok(u64::MAX)),
        )
        .await
        .unwrap();
    store.media_publish(token, id, &file, 30).await.unwrap();
    (id, secret)
}

pub(super) async fn run(
    store: &AccountStore,
    db: &DatabaseConnection,
    [a, b, c, web]: [&Token; 4],
    seq: u64,
) {
    let secret = Token::generate().unwrap();
    let file = Upload {
        kind: Kind::Voice,
        bytes: 8,
        access: secret.digest(),
        sha256: [1; 32],
    };
    let limits = Limits {
        store_bytes: 8,
        account_bytes: 8,
        floor_bytes: 10,
        ..Limits::default()
    };
    let take = |who, free| store.media_reserve(who, &file, limits, std::future::ready(Ok(free)));
    assert_eq!(take(c, 18).await, Err(Error::Rejected));
    assert_eq!(take(web, 18).await, Err(Error::Rejected));
    assert_eq!(take(a, 17).await, Err(Error::Busy));
    let (left, right) = tokio::join!(take(a, 100), take(b, 100));
    let ((Ok(held), Err(Error::Busy)) | (Err(Error::Busy), Ok(held))) = (left, right) else {
        panic!("only one reservation fits");
    };
    store.media_sweep(None).await.unwrap();
    assert_eq!(store.media_kept(vec![held]).await.unwrap(), vec![held]);
    assert_eq!(take(a, 100).await, Err(Error::Busy));
    store.media_cancel(held).await.unwrap();
    let id = take(a, 18).await.unwrap();
    assert_eq!(id[6] >> 4, 7);
    assert_eq!(
        store.media_publish(b, id, &file, 1).await.err(),
        Some(Error::Rejected)
    );
    let stored = store.media_publish(a, id, &file, 1).await.unwrap();
    assert_eq!(stored.id, id);
    assert_eq!(take(b, 100).await, Err(Error::Busy));
    assert!(
        matches!(store.media_list(a,None,limits,100).await.unwrap(),Answer::List{files,more:false,room:0} if files.len()==1 && files[0].bytes==8)
    );
    assert!(
        matches!(store.media_list(b,None,limits,100).await.unwrap(),Answer::List{files,..} if files.is_empty())
    );
    assert_eq!(store.media_delete(b, id).await, Err(Error::Rejected));
    assert_eq!(store.media_download(b, id, &secret).await, Ok(8));
    let wrong = Token::generate().unwrap();
    for (who, key, which) in [
        (b, &wrong, id),
        (b, &secret, [0; 16]),
        (c, &secret, id),
        (web, &secret, id),
    ] {
        assert_eq!(
            store.media_download(who, which, key).await,
            Err(Error::Rejected)
        );
    }
    suspended(store, db, b, id, &secret).await;
    report_copy(store, db, [a, b, c, web], seq, id, &secret).await;
    // Keep counting withdrawn bytes until the disk worker acknowledges removal.
    assert_eq!(take(a, 100).await, Err(Error::Busy));
    store.media_unlinked(vec![id]).await.unwrap();
    let id = take(a, 18).await.unwrap();
    store.media_publish(a, id, &file, 1).await.unwrap();
    db.execute_raw(Statement::from_sql_and_values(DbBackend::Postgres,
        "UPDATE central_identity.chat_media SET created_at=now()-interval '2 days',expires=now() WHERE id=$1",
        [Uuid::from_bytes(id).into()])).await.unwrap();
    assert_eq!(
        store.media_download(b, id, &secret).await,
        Err(Error::Rejected)
    );
    assert!(!store.media_sweep(None).await.unwrap().contains(&id));
    let jobs = store.media_missing(Vec::new()).await.unwrap();
    assert!(jobs.contains(&id));
    store.media_unlinked(jobs).await.unwrap();
    assert_eq!(
        store
            .media_totals(web.into(), limits, 100)
            .await
            .unwrap()
            .files,
        0
    );
}

async fn suspended(
    store: &AccountStore,
    db: &DatabaseConnection,
    token: &Token,
    id: [u8; 16],
    secret: &Token,
) {
    let command = |sql: &str| {
        Statement::from_sql_and_values(DbBackend::Postgres, sql, [token.digest().to_vec().into()])
    };
    db.execute_raw(command(
        "INSERT INTO central_identity.suspensions(account_id,reason)
       SELECT account_id,'Test' FROM central_identity.sessions WHERE digest=$1",
    ))
    .await
    .unwrap();
    assert_eq!(
        store.media_download(token, id, secret).await,
        Err(Error::Rejected)
    );
    assert!(matches!(
        store
            .media_list(token, None, Limits::default(), u64::MAX)
            .await,
        Err(Error::Rejected)
    ));
    db.execute_raw(command(
        "DELETE FROM central_identity.suspensions WHERE account_id IN
       (SELECT account_id FROM central_identity.sessions WHERE digest=$1)",
    ))
    .await
    .unwrap();
}

async fn report_copy(
    store: &AccountStore,
    db: &DatabaseConnection,
    [a, b, c, web]: [&Token; 4],
    seq: u64,
    id: [u8; 16],
    secret: &Token,
) {
    let report = |seq| Request::Report {
        seq,
        id,
        secret: Token::from_secret_bytes(secret.to_secret_bytes()),
        note: "Please review".into(),
        evidence: Some(Evidence {
            bytes: 3,
            sha256: [5; 32],
        }),
    };
    assert_eq!(
        store.media_report(c, report(seq)).await.err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store.media_report(b, report(0)).await.err(),
        Some(Error::Rejected)
    );
    let Answer::Reported { report } = store.media_report(b, report(seq)).await.unwrap() else {
        panic!()
    };
    assert!(store.media_expected(a, report, 3).await.is_err());
    assert!(store.media_expected(b, report, 4).await.is_err());
    assert_eq!(
        store.media_expected(b, report, 3).await.unwrap().0,
        Kind::Voice
    );
    assert!(store.media_evidence(web, report).await.is_err());
    store.media_attach(b, report, vec![1, 2, 3]).await.unwrap();
    assert!(store.media_attach(b, report, vec![4, 5, 6]).await.is_err());
    assert!(matches!(
        store.media_review(web, report).await,
        Ok(AdminAnswer::MediaReport {
            live: true,
            evidence: Some(Kind::Voice)
        })
    ));
    assert!(store.media_withdraw(b, report).await.is_err());
    assert_eq!(store.media_withdraw(web, report).await.unwrap(), id);
    assert_eq!(
        store.media_download(b, id, secret).await,
        Err(Error::Rejected)
    );
    assert_eq!(
        store.media_evidence(web, report).await.unwrap().1,
        vec![1, 2, 3]
    );
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.reports WHERE id=$1",
        [Uuid::from_bytes(report).into()],
    ))
    .await
    .unwrap();
    assert!(store.media_evidence(web, report).await.is_err());
}
