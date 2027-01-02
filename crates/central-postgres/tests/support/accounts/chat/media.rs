//! Two distinct accounts compete for the last bytes through the runtime role.
use super::{AccountStore, Error, Token};
use central_api::{
    admin::AdminAnswer,
    chat_media::{Answer, Evidence, Kind, Limits, MAX_SHOWN, MIN_FILE, Request, Upload},
};
use central_postgres::media::{PublishError, Space};
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DbBackend, Statement, TransactionTrait, prelude::Uuid,
};

fn space(free: u64) -> Space {
    Space {
        free,
        stored: 0,
        published: 0,
    }
}

pub(super) async fn for_group(store: &AccountStore, token: &Token) -> ([u8; 16], Token) {
    let secret = Token::generate().unwrap();
    let file = Upload {
        kind: Kind::Picture,
        bytes: MIN_FILE,
        access: secret.digest(),
        sha256: [1; 32],
    };
    let id = store
        .media_reserve(token, &file, Limits::default(), space(u64::MAX))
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
        bytes: MIN_FILE,
        access: secret.digest(),
        sha256: [1; 32],
    };
    let limits = Limits {
        store_bytes: u64::from(MIN_FILE),
        account_bytes: u64::from(MIN_FILE),
        floor_bytes: 10,
        ..Limits::default()
    };
    admission(store, db, a, &file).await;
    let floor = limits.floor_bytes + u64::from(MIN_FILE);
    let (stored, sample) = store.media_space().await.unwrap();
    let take = |who, free| {
        store.media_reserve(
            who,
            &file,
            limits,
            Space {
                free,
                stored,
                published: sample,
            },
        )
    };
    assert_eq!(take(c, floor).await, Err(Error::Rejected));
    assert_eq!(take(web, floor).await, Err(Error::Rejected));
    assert_eq!(take(a, floor - 1).await, Err(Error::Busy));
    let (left, right) = tokio::join!(take(a, u64::MAX), take(b, u64::MAX));
    let ((Ok(held), Err(Error::Busy)) | (Err(Error::Busy), Ok(held))) = (left, right) else {
        panic!("only one reservation fits");
    };
    store.media_sweep(None).await.unwrap();
    assert_eq!(store.media_kept(vec![held]).await.unwrap(), vec![held]);
    assert_eq!(take(a, u64::MAX).await, Err(Error::Busy));
    store.media_cancel(held).await.unwrap();
    let id = take(a, floor).await.unwrap();
    assert_eq!(id[6] >> 4, 7);
    assert_eq!(
        store.media_publish(b, id, &file, 1).await.err(),
        Some(PublishError::Refused(Error::Rejected))
    );
    let stored = store.media_publish(a, id, &file, 1).await.unwrap();
    assert_eq!(stored.id, id);
    assert_eq!(store.media_space().await.unwrap().0, u64::from(MIN_FILE));
    assert_eq!(take(b, u64::MAX).await, Err(Error::Busy));
    assert!(
        matches!(store.media_list(a,None,limits,space(u64::MAX)).await.unwrap(),Answer::List{files,more:false,room:0} if files.len()==1 && files[0].bytes==MIN_FILE)
    );
    assert!(
        matches!(store.media_list(b,None,limits,space(u64::MAX)).await.unwrap(),Answer::List{files,..} if files.is_empty())
    );
    assert_eq!(store.media_delete(b, id).await, Err(Error::Rejected));
    assert_eq!(store.media_download(b, id, &secret).await, Ok(MIN_FILE));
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
    assert_eq!(take(a, u64::MAX).await, Err(Error::Busy));
    store.media_unlinked(vec![id]).await.unwrap();
    assert_eq!(store.media_space().await.unwrap().0, 0);
    assert_eq!(take(a, floor).await, Err(Error::Busy));
    let id = take(a, u64::MAX).await.unwrap();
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
            .media_totals(web.into(), limits, space(u64::MAX))
            .await
            .unwrap()
            .files,
        0
    );
    report_limits(store, db, a, b, seq).await;
}

async fn admission(store: &AccountStore, db: &DatabaseConnection, a: &Token, file: &Upload) {
    let limits = Limits {
        hourly: 1,
        ..Limits::default()
    };
    let take = || store.media_reserve(a, file, limits, space(u64::MAX));
    let tx = db.begin().await.unwrap();
    tx.execute_unprepared("SELECT pg_advisory_xact_lock(1862384219,93)")
        .await
        .unwrap();
    let answer = tokio::time::timeout(std::time::Duration::from_secs(1), take()).await;
    tx.rollback().await.unwrap();
    assert_eq!(answer.unwrap(), Err(Error::Busy));
    // The refusal spent the sole start. The next hour has room again.
    assert_eq!(take().await, Err(Error::Busy));
    db.execute_unprepared("UPDATE central_identity.media_starts SET started=now()-interval '61 minutes' WHERE NOT active").await.unwrap();
    let (one, two) = tokio::join!(take(), take());
    let ((Ok(held), Err(Error::Busy)) | (Err(Error::Busy), Ok(held))) = (one, two) else {
        panic!("one start per account");
    };
    store.media_cancel(held).await.unwrap();
    assert_eq!(take().await, Err(Error::Busy));
    let tx = db.begin().await.unwrap();
    tx.execute_unprepared("SELECT id FROM central_identity.accounts FOR UPDATE")
        .await
        .unwrap();
    let result = tokio::time::timeout(std::time::Duration::from_secs(1), async {
        for bytes in [MIN_FILE - 1, limits.voice_bytes + 1] {
            let invalid = Upload { bytes, ..*file };
            assert_eq!(
                store
                    .media_reserve(a, &invalid, limits, space(u64::MAX))
                    .await,
                Err(Error::Rejected)
            );
        }
        assert_eq!(
            store
                .media_list(a, None, limits, space(u64::MAX))
                .await
                .err(),
            Some(Error::Busy)
        );
    })
    .await;
    tx.rollback().await.unwrap();
    result.unwrap();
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
            .media_list(token, None, Limits::default(), space(u64::MAX))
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
    let result = store.media_report(b, report(seq)).await.unwrap();
    assert_eq!(
        store.media_report(b, report(seq)).await.err(),
        Some(Error::Rejected)
    );
    let Answer::Reported { report } = result else {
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
    assert!(store.media_evidence(b, report).await.is_err());
    assert_eq!(opened(db, report).await, 0);
    assert_eq!(
        store.media_evidence(web, report).await.unwrap().1,
        vec![1, 2, 3]
    );
    assert_eq!(opened(db, report).await, 1);
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.reports WHERE id=$1",
        [Uuid::from_bytes(report).into()],
    ))
    .await
    .unwrap();
    assert!(store.media_evidence(web, report).await.is_err());
}

async fn opened(db: &DatabaseConnection, report: [u8; 16]) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "SELECT count(*) AS n FROM central_identity.report_audit
         WHERE report_id=$1 AND action='report.media_opened' AND actor IS NOT NULL AND detail=''",
        [Uuid::from_bytes(report).into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "n")
    .unwrap()
}

async fn report_limits(
    store: &AccountStore,
    db: &DatabaseConnection,
    a: &Token,
    b: &Token,
    seq: u64,
) {
    let (id, secret) = for_group(store, a).await;
    let report = || Request::Report {
        seq,
        id,
        secret: Token::from_secret_bytes(secret.to_secret_bytes()),
        note: "Review".into(),
        evidence: None,
    };
    let command = |sql: &str| {
        Statement::from_sql_and_values(DbBackend::Postgres, sql, [b.digest().to_vec().into()])
    };
    // One filing remains in the hour from the copy test.
    db.execute_raw(command(
        "INSERT INTO central_identity.media_report_starts(account,started)
        SELECT account_id,statement_timestamp()-n*interval '1 minute'
        FROM central_identity.sessions CROSS JOIN generate_series(1,4) n WHERE digest=$1",
    ))
    .await
    .unwrap();
    assert_eq!(
        store.media_report(b, report()).await.err(),
        Some(Error::Busy)
    );
    db.execute_raw(command(
        "UPDATE central_identity.media_report_starts SET started=started-interval '2 hours'
        WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)",
    ))
    .await
    .unwrap();
    db.execute_raw(command(
        "INSERT INTO central_identity.media_report_starts(account,started)
        SELECT account_id,statement_timestamp()-interval '4 hours'-n*interval '1 minute'
        FROM central_identity.sessions CROSS JOIN generate_series(1,15) n WHERE digest=$1",
    ))
    .await
    .unwrap();
    assert_eq!(
        store.media_report(b, report()).await.err(),
        Some(Error::Busy)
    );
    db.execute_raw(command(
        "UPDATE central_identity.media_report_starts SET started=started-interval '1 day'
        WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)",
    ))
    .await
    .unwrap();
    store.media_sweep(None).await.unwrap();
    let adjust = |amount: i64| {
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE central_identity.media_report_days SET bytes=$2
         WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)",
            [b.digest().to_vec().into(), amount.into()],
        )
    };
    // Whole steps of 1 MiB: the sum is no copy's size.
    let last = 255_i64 << 20;
    db.execute_raw(adjust(last + 1)).await.unwrap();
    assert_eq!(
        store.media_report(b, report()).await.err(),
        Some(Error::Busy)
    );
    db.execute_raw(adjust(last)).await.unwrap();
    let (left, right) = tokio::join!(
        store.media_report(b, report()),
        store.media_report(b, report())
    );
    let ((Ok(answer), Err(Error::Busy)) | (Err(Error::Busy), Ok(answer))) = (left, right) else {
        panic!("only one filing fits");
    };
    let sum = db
        .query_one_raw(command(
            "SELECT bytes FROM central_identity.media_report_days
        WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)
          AND day=(statement_timestamp() AT TIME ZONE 'UTC')::date",
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sum.try_get::<i64>("", "bytes").unwrap(), 256 << 20);
    let Answer::Reported { report } = answer else {
        panic!()
    };
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.reports WHERE id=$1",
        [Uuid::from_bytes(report).into()],
    ))
    .await
    .unwrap();
    store.media_delete(a, id).await.unwrap();
    store.media_unlinked(vec![id]).await.unwrap();
    db.execute_raw(command(
        "DELETE FROM central_identity.media_report_days
        WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)",
    ))
    .await
    .unwrap();
    report_picture(store, db, [a, b], seq).await;
}

/// A picture is reserved as large as Central may keep it, however small the
/// copy is that comes, and is kept no larger.
async fn report_picture(
    store: &AccountStore,
    db: &DatabaseConnection,
    [a, b]: [&Token; 2],
    seq: u64,
) {
    let (id, secret) = for_group(store, a).await;
    let request = Request::Report {
        seq,
        id,
        secret,
        note: "Review".into(),
        evidence: Some(Evidence {
            bytes: 1_000,
            sha256: [5; 32],
        }),
    };
    let Answer::Reported { report } = store.media_report(b, request).await.unwrap() else {
        panic!()
    };
    let spent = db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT bytes FROM central_identity.media_report_days
        WHERE account=(SELECT account_id FROM central_identity.sessions WHERE digest=$1)
          AND day=(statement_timestamp() AT TIME ZONE 'UTC')::date",
            [b.digest().to_vec().into()],
        ))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(spent.try_get::<i64>("", "bytes").unwrap(), 3 << 20);
    let most = MAX_SHOWN as usize;
    assert!(
        store
            .media_attach(b, report, vec![7; most + 1])
            .await
            .is_err()
    );
    store.media_attach(b, report, vec![7; most]).await.unwrap();
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        "DELETE FROM central_identity.reports WHERE id=$1",
        [Uuid::from_bytes(report).into()],
    ))
    .await
    .unwrap();
    store.media_delete(a, id).await.unwrap();
    store.media_unlinked(vec![id]).await.unwrap();
}
