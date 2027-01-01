//! Runtime permissions, refusal paths and account isolation.
use super::{AccountStore, DatabaseConnection, Error, ServerKeys, Token, admin, profiles};
use central_api::about::{Age, Answers, ClientInfo, Filter, Visit};
use central_postgres::{Session, appoint_admin};
use sea_orm::ConnectionTrait;

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let old = profiles::registration(store, keys, "about-admin", None).await;
    appoint_admin(operator, "about-admin").await.unwrap();
    let cookie = admin::browser(store, old).await;
    assert!(matches!(
        store.answers(Session::Browser(&cookie)).await,
        Err(Error::Rejected)
    ));
    let enabled = store.clone().with_about_you(true);
    let unknown = enabled.admin_about(&cookie, old.account).await.unwrap();
    assert!(unknown.registered_by.is_none() && unknown.days.is_empty());
    let refused = Visit {
        answers: Answers {
            birth: Some("2099-01-01".into()),
            ..Answers::default()
        },
        ..Visit::default()
    };
    assert!(matches!(
        enabled
            .register_visit(
                "about-user",
                None,
                &Token::generate().unwrap(),
                None,
                Some((refused, None, None))
            )
            .await,
        Err(Error::Rejected)
    ));
    let who = profiles::registration(&enabled, keys, "about-user", None).await;
    let token = admin::browser(&enabled, who).await;
    let session = Session::Browser(&token);
    isolation(&enabled, &token, &cookie, who).await;
    let client = ClientInfo {
        language: "de".into(),
        system: "linux".into(),
        machine: "desktop".into(),
        version: "1.2.3".into(),
    };
    assert_eq!(
        enabled.client_info(session, client.clone()).await,
        Err(Error::Rejected)
    );
    let native = Token::generate().unwrap();
    let credential = enabled.credential(who).await.unwrap().unwrap();
    let country = central_api::admin::countries::Country::from_code(*b"XA");
    enabled
        .password_session(&credential, Session::Native(&native), None, None, country)
        .await
        .unwrap();
    enabled
        .client_info(Session::Native(&native), client)
        .await
        .unwrap();
    enabled.active_day(session).await.unwrap();
    let panel = enabled.admin_about(&cookie, who.account).await.unwrap();
    assert_eq!(panel.visit.answers.words.as_deref(), Some("<a>"));
    assert_eq!(panel.last_country.as_deref(), Some("XA"));
    assert_eq!(panel.signed_in_by.as_deref(), Some("client"));
    assert_eq!(panel.days.len(), 1);
    let filter = Filter {
        language: Some("de".into()),
        source: Some("friend".into()),
        active: Some(1),
        ..Filter::default()
    };
    let (rows, more) = enabled.people(&cookie, &filter).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!more);
    assert_eq!(rows[0].account.id, who.account);
    let groups = enabled.registrations(&cookie, 30).await.unwrap();
    assert!(groups.iter().any(|g| g.dimension == "source"
        && g.value.as_deref() == Some("friend")
        && g.count.shown().is_none()));
    assert_eq!(
        enabled.save_answers(session, Answers::default()).await,
        Ok(Age::Valid)
    );
    assert!(enabled.answers(session).await.unwrap().words.is_none());
    cohort(&enabled, operator, keys, &cookie).await;
    management(&enabled, operator, keys, &cookie).await;
    admin::age(operator, who, 31).await;
    assert!(enabled.download_about(session).await.is_err());
    operator.execute_unprepared("DELETE FROM central_identity.accounts WHERE username_key IN ('about-user','about-admin')").await.unwrap();
    assert!(enabled.admin_about(&cookie, who.account).await.is_err());
}

async fn isolation(
    enabled: &AccountStore,
    token: &Token,
    cookie: &Token,
    who: central_api::wire::Identity,
) {
    let session = Session::Browser(token);
    let stranger = Token::generate().unwrap();
    for bad in [&stranger, token] {
        assert!(matches!(
            enabled.admin_about(bad, who.account).await,
            Err(Error::Rejected)
        ));
        assert!(matches!(
            enabled.people(bad, &Filter::default()).await,
            Err(Error::Rejected)
        ));
        assert!(matches!(
            enabled.registrations(bad, 30).await,
            Err(Error::Rejected)
        ));
    }
    assert!(enabled.answers(Session::Native(token)).await.is_err());
    assert!(
        enabled
            .save_answers(Session::Browser(&stranger), Answers::default())
            .await
            .is_err()
    );
    let mut a = Answers {
        source: Some("friend".into()),
        words: Some("  <a>  ".into()),
        birth: Some("2000-02-29".into()),
    };
    assert_eq!(
        enabled.save_answers(session, a.clone()).await,
        Ok(Age::Valid)
    );
    a.birth = Some("2020-03-01".into());
    assert_eq!(
        enabled.save_answers(session, a.clone()).await,
        Ok(Age::TooYoung)
    );
    a.words = Some("bad\nline".into());
    assert_eq!(enabled.save_answers(session, a).await, Ok(Age::Invalid));
    assert_eq!(
        enabled.answers(session).await.unwrap().birth.as_deref(),
        Some("2000-02-29")
    );
    assert!(
        enabled
            .answers(Session::Browser(cookie))
            .await
            .unwrap()
            .source
            .is_none()
    );
    // The own download has everything that is kept, the date too.
    let own = enabled.download_about(session).await.unwrap();
    assert_eq!(own.visit.answers.birth.as_deref(), Some("2000-02-29"));
    assert_eq!(own.visit.answers.words.as_deref(), Some("<a>"));
    assert_eq!(own.days.len(), 1);
}

async fn cohort(
    store: &AccountStore,
    operator: &DatabaseConnection,
    keys: &ServerKeys,
    cookie: &Token,
) {
    for number in 1..=5 {
        let name = format!("about-cohort-{number}");
        let who = profiles::registration(store, keys, &name, None).await;
        let token = admin::browser(store, who).await;
        let answers = Answers {
            source: Some("event".to_owned()),
            ..Answers::default()
        };
        assert_eq!(
            store.save_answers(Session::Browser(&token), answers).await,
            Ok(Age::Valid)
        );
        if number >= 4 {
            let groups = store.registrations(cookie, 30).await.unwrap();
            let event = groups
                .iter()
                .find(|g| g.dimension == "source" && g.value.as_deref() == Some("event"))
                .unwrap();
            assert_eq!(event.count.shown(), (number == 5).then_some(5));
        }
    }
    operator
        .execute_unprepared(
            "INSERT INTO central_identity.account_days
         SELECT id,(CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date - n
         FROM central_identity.accounts CROSS JOIN generate_series(399,400) n
         WHERE username_key='about-cohort-1'",
        )
        .await
        .unwrap();
    central_postgres::sweep(operator).await.unwrap();
    let remaining = operator
        .execute_unprepared(
            "DELETE FROM central_identity.account_days d USING central_identity.accounts a
         WHERE a.id=d.account_id AND a.username_key='about-cohort-1'",
        )
        .await
        .unwrap();
    assert_eq!(remaining.rows_affected(), 2);
    operator
        .execute_unprepared(
            "DELETE FROM central_identity.accounts WHERE username_key LIKE 'about-cohort-%'",
        )
        .await
        .unwrap();
}

async fn management(
    store: &AccountStore,
    operator: &DatabaseConnection,
    keys: &ServerKeys,
    cookie: &Token,
) {
    use central_api::admin::client::Change;
    use central_postgres::AdminSession;
    let who = profiles::registration(store, keys, "moderated-test", None).await;
    let account = who.account;
    let plain = admin::browser(store, who).await;
    let acting = AdminSession::Website(cookie);
    let credential = store.credential(who).await.unwrap().unwrap();
    let access = store.access(acting, account).await.unwrap();
    assert_eq!(access.username, "moderated-test");
    assert!(!access.admin && !access.sessions.is_empty());
    assert!(store.service_status(acting).await.unwrap().database_bytes > 0);
    let erase = Change::Erase {
        account,
        confirmation: "moderated-test".into(),
    };
    let suspend = Change::Suspend {
        account,
        reason: "Test notice".into(),
        until: None,
    };
    let rename = Change::Rename {
        account,
        name: "Other_Player".into(),
    };
    let lift = Change::Reinstate { account };
    let stranger = Token::generate().unwrap();
    for caller in [&plain, &stranger] {
        let by = AdminSession::Website(caller);
        assert!(store.access(by, account).await.is_err());
        assert!(store.service_status(by).await.is_err());
        for change in [&erase, &rename, &suspend, &lift] {
            assert_eq!(store.moderate(by, change).await, Err(Error::Rejected));
        }
    }
    assert_eq!(
        store
            .moderate(
                acting,
                &Change::Erase {
                    account,
                    confirmation: "another".into()
                }
            )
            .await,
        Err(Error::Rejected)
    );
    store.moderate(acting, &rename).await.unwrap();
    store.moderate(acting, &suspend).await.unwrap();
    assert!(
        store
            .access(acting, account)
            .await
            .unwrap()
            .sessions
            .is_empty()
    );
    assert!(store.suspension(&credential).await.unwrap().is_some());
    assert!(
        store
            .issue_native_session(&credential, &stranger, None)
            .await
            .is_err()
    );
    store.moderate(acting, &lift).await.unwrap();
    assert!(store.suspension(&credential).await.unwrap().is_none());
    suspended_administrator(store, acting, operator, who).await;
    store.moderate(acting, &erase).await.unwrap();
    assert!(store.access(acting, account).await.is_err());
    publications(store, acting, operator).await;
}

/// What a suspended administrator made acts for nobody, and again once they are back.
async fn suspended_administrator(
    store: &AccountStore,
    acting: central_postgres::AdminSession<'_>,
    operator: &DatabaseConnection,
    who: central_api::wire::Identity,
) {
    use central_api::admin::client::Change;
    use central_api::report_tokens::{ReportScope, ReportScopes};
    use central_postgres::AdminSession;
    let account = who.account;
    appoint_admin(operator, "moderated-test").await.unwrap();
    let cookie = admin::browser(store, who).await;
    let token = Token::generate().unwrap();
    store
        .create_report_token(&cookie, "Theirs", ReportScopes::ONLY_READ, 1, &token)
        .await
        .unwrap();
    assert!(store.report_token(&token, ReportScope::Read).await.is_ok());
    // Nobody suspends themselves, so an administrator who can sign in is always left.
    let myself = Change::Suspend {
        account,
        reason: "Test notice".into(),
        until: None,
    };
    assert_eq!(
        store
            .moderate(AdminSession::Website(&cookie), &myself)
            .await,
        Err(Error::Rejected)
    );
    store.moderate(acting, &myself).await.unwrap();
    assert_eq!(
        store.report_token(&token, ReportScope::Read).await.err(),
        Some(Error::Rejected)
    );
    assert!(
        store
            .service_status(AdminSession::Website(&cookie))
            .await
            .is_err()
    );
    let lift = Change::Reinstate { account };
    store.moderate(acting, &lift).await.unwrap();
    assert!(store.report_token(&token, ReportScope::Read).await.is_ok());
    // The tests of the report tokens begin with none.
    let gone = operator
        .execute_unprepared("DELETE FROM central_identity.report_tokens WHERE name='Theirs'")
        .await
        .unwrap();
    assert_eq!(gone.rows_affected(), 1);
}

async fn publications(
    store: &AccountStore,
    acting: central_postgres::AdminSession<'_>,
    operator: &DatabaseConnection,
) {
    use central_api::admin::client::Change;
    let announcement = Change::Announce {
        begins_at: 1,
        ends_at: 2_000_000_000,
        languages: vec!["de".into()],
        important: true,
        text: "Example".into(),
    };
    let id = store
        .publish_change(acting, &announcement)
        .await
        .unwrap()
        .unwrap();
    assert!(
        store
            .announcements(None)
            .await
            .unwrap()
            .iter()
            .any(|a| a.id == id)
    );
    store
        .publish_change(acting, &Change::Recall { announcement: id })
        .await
        .unwrap();
    assert!(
        !store
            .announcements(None)
            .await
            .unwrap()
            .iter()
            .any(|a| a.id == id)
    );
    seasons_and_tasks(store, acting, operator).await;
    let events=operator.query_all_raw(sea_orm::Statement::from_string(sea_orm::DbBackend::Postgres,
        "SELECT action FROM central_identity.audit_events WHERE actor_account=(SELECT id FROM central_identity.accounts WHERE username_key='about-admin')")).await.unwrap();
    for action in [
        "account.renamed",
        "account.suspended",
        "account.reinstated",
        "account.erased",
        "service.announced",
        "service.recalled",
        "ranked.season_started",
        "ranked.season_ended",
        "challenge.withdrawn",
    ] {
        assert!(
            events
                .iter()
                .any(|r| r.try_get::<String>("", "action").unwrap() == action),
            "{action}"
        );
    }
}

async fn seasons_and_tasks(
    store: &AccountStore,
    acting: central_postgres::AdminSession<'_>,
    operator: &DatabaseConnection,
) {
    use central_api::admin::client::Change;
    use sea_orm::{DbBackend, Statement, prelude::Uuid};
    let calendar = store.admin_calendar(acting).await.unwrap();
    let season = calendar
        .ladder
        .iter()
        .find(|row| row.ends_at.is_none())
        .unwrap()
        .id;
    let start = Change::BeginSeason {
        name: "Test season".into(),
    };
    assert!(store.publish_change(acting, &start).await.is_err());
    store
        .publish_change(acting, &Change::EndSeason { season })
        .await
        .unwrap();
    let next = store.publish_change(acting, &start).await.unwrap().unwrap();
    assert_ne!(next, season);
    let now = operator
        .query_one_raw(Statement::from_string(
            DbBackend::Postgres,
            "SELECT extract(epoch FROM CURRENT_TIMESTAMP)::bigint AS now",
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get::<i64>("", "now")
        .unwrap();
    let task = super::challenges::for_withdrawal(store, now).await;
    let withdraw = Change::WithdrawTask { task };
    store.publish_change(acting, &withdraw).await.unwrap();
    assert!(store.publish_change(acting, &withdraw).await.is_err());
    operator
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM central_identity.challenges WHERE id=$1 AND withdrawn",
            [Uuid::from_bytes(task).into()],
        ))
        .await
        .unwrap();
}
