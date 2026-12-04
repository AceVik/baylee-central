//! Migration 000059's assistant settings, with 000060's local servers and
//! 000063's wider limits: an administrator reads the defaults and saves
//! with a fresh sign-in; a kept key never follows the base URL to another
//! host (or port), nor is a seal stored for a host it was not made for; the
//! key is optional; the top of every range is saved and one past it is
//! refused by the table; nobody else reads or writes; and the audit names
//! the host and the key's fate, never the key, the model or the path.
use super::admin::{age, browser};
use super::{AccountStore, Error, Identity, ServerKeys, Token, enroll};
use central_api::assistant::settings::{
    ApiKind, MAX_DAILY_ALL, MAX_DAILY_PER_ACCOUNT, MAX_RUNNING, MAX_TIER_SECS, MAX_TOKENS, Settings,
};
use central_postgres::{
    appoint_admin,
    assistant::{KeyWrite, StoredAssistant},
};
use sea_orm::{ConnectionTrait, DatabaseConnection};

const MODEL: &str = "assistant-fixture-model";
const PATH: &str = "fixture-path";

fn uuid(identity: Identity) -> String {
    sea_orm::prelude::Uuid::from_bytes(identity.account).to_string()
}

/// A seal as the identity service makes it, for the store's purposes: the
/// store neither opens nor reads it, only keeps it with its host.
fn seal(byte: u8) -> Vec<u8> {
    vec![byte; 80]
}

fn on_deepseek() -> Settings {
    Settings {
        enabled: true,
        model: MODEL.into(),
        base_url: format!("https://api.deepseek.com/{PATH}"),
        ..Settings::default()
    }
}

fn set(byte: u8, host: &str) -> KeyWrite {
    KeyWrite::Set {
        sealed: seal(byte),
        host: host.into(),
    }
}

async fn text(db: &DatabaseConnection, sql: &str) -> Vec<String> {
    db.query_all_raw(sea_orm::Statement::from_string(
        sea_orm::DbBackend::Postgres,
        sql.to_owned(),
    ))
    .await
    .unwrap()
    .iter()
    .map(|row| row.try_get::<String>("", "value").unwrap())
    .collect()
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let admin = enroll(
        store,
        keys,
        "assistant-fixture-admin",
        "assistant-fixture-admin",
    )
    .await;
    let other = enroll(
        store,
        keys,
        "assistant-fixture-other",
        "assistant-fixture-other",
    )
    .await;
    let stranger = browser(store, other).await;
    guarded(operator).await;
    // Nobody but an administrator reads or writes.
    assert_eq!(
        store.admin_assistant_settings(&stranger).await.err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store
            .set_assistant_settings(&stranger, &Settings::default(), KeyWrite::Remove)
            .await
            .err(),
        Some(Error::Rejected)
    );
    appoint_admin(operator, "assistant-fixture-admin")
        .await
        .unwrap();
    let cookie = browser(store, admin).await;

    // The defaults: off, no key, never saved; the service reads the same.
    let first = store.admin_assistant_settings(&cookie).await.unwrap();
    assert_eq!(first.settings, Settings::default());
    assert!(first.key.is_none());
    assert!(first.changed_at.is_none());
    let service = store.assistant_settings().await.unwrap();
    assert_eq!(service.settings, first.settings);
    assert_eq!(service.revision, first.revision);
    let mut revision = first.revision;

    refused_before_writing(store, &cookie, revision).await;

    // Switched on with a key sealed for the base URL's host.
    revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(&cookie, &on_deepseek(), set(0x5a, "api.deepseek.com"))
            .await,
        Ok(revision)
    );
    let saved = store.admin_assistant_settings(&cookie).await.unwrap();
    assert_eq!(saved.settings, on_deepseek());
    assert_eq!(saved.revision, revision);
    assert!(saved.changed_at.is_some());
    let key = saved.key.expect("a key is stored");
    assert_eq!(key.sealed, seal(0x5a));
    assert_eq!(key.host, "api.deepseek.com");

    // Kept while the host stays: the same seal, set when it was set.
    let mut cheaper = on_deepseek();
    cheaper.tiers[2].offered = false;
    cheaper.daily_all = 500;
    revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(&cookie, &cheaper, KeyWrite::Keep)
            .await,
        Ok(revision)
    );
    let kept = store.admin_assistant_settings(&cookie).await.unwrap();
    assert_eq!(kept.settings, cheaper);
    let kept_key = kept.key.expect("still a key");
    assert_eq!(kept_key.sealed, seal(0x5a));
    assert_eq!(kept_key.set_at, key.set_at);

    widest(store, &cookie, cheaper, &mut revision).await;
    moving_host(store, &cookie, &mut revision).await;
    stale(store, operator, admin, &cookie, revision).await;
    audited(operator, admin, revision - first.revision).await;

    // Clean up: this suite shares the instance. The row goes back to its
    // defaults, its revision stays raised, as a deploy would leave it.
    let fresh = browser(store, admin).await;
    store
        .set_assistant_settings(&fresh, &Settings::default(), KeyWrite::Remove)
        .await
        .unwrap();
    let last = store.assistant_settings().await.unwrap();
    assert_eq!(last.settings, Settings::default());
    assert!(last.key.is_none());
    operator
        .execute_unprepared(
            "DELETE FROM central_identity.accounts WHERE username_key LIKE 'assistant-fixture-%'",
        )
        .await
        .unwrap();
}

/// The top of every range migration 000063 widened is saved and read back
/// as it was said, the key kept.
async fn widest(store: &AccountStore, cookie: &Token, mut settings: Settings, revision: &mut i64) {
    for tier in &mut settings.tiers {
        tier.max_tokens = MAX_TOKENS;
        tier.within_secs = MAX_TIER_SECS;
    }
    settings.daily_per_account = MAX_DAILY_PER_ACCOUNT;
    settings.running = MAX_RUNNING;
    settings.daily_all = MAX_DAILY_ALL;
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &settings, KeyWrite::Keep)
            .await,
        Ok(*revision)
    );
    let wide = store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(wide.settings, settings);
    assert!(wide.key.is_some());
}

/// The runtime role neither adds, removes nor empties the row, and the row
/// itself holds no key without its host and time, and is never on without
/// a key: what the store checks, the table checks again.
async fn guarded(operator: &DatabaseConnection) {
    assert_eq!(
        crate::scalar(
            operator,
            "SELECT (pg_catalog.has_table_privilege('central_runtime', 'central_identity.assistant_settings', 'INSERT')
                  OR pg_catalog.has_table_privilege('central_runtime', 'central_identity.assistant_settings', 'DELETE')
                  OR pg_catalog.has_table_privilege('central_runtime', 'central_identity.assistant_settings', 'TRUNCATE')
                  OR pg_catalog.has_column_privilege('central_runtime', 'central_identity.assistant_settings', 'singleton', 'UPDATE')
                  OR pg_catalog.has_table_privilege('public', 'central_identity.assistant_settings', 'SELECT'))::int::bigint AS value",
        )
        .await,
        0
    );
    for (statement, constraint) in [
        (
            "UPDATE central_identity.assistant_settings
             SET enabled = true, low_offered = false, medium_offered = false,
                 high_offered = false",
            "assistant_on_needs_tier",
        ),
        (
            "UPDATE central_identity.assistant_settings
             SET key_sealed = pg_catalog.decode(repeat('00', 80), 'hex')",
            "assistant_key_whole",
        ),
        (
            "UPDATE central_identity.assistant_settings SET key_host = 'api.deepseek.com'",
            "assistant_key_whole",
        ),
        (
            "UPDATE central_identity.assistant_settings SET base_url = 'ftp://api.deepseek.com/v1'",
            "assistant_settings_base_url_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET api = 'claude'",
            "assistant_settings_api_check",
        ),
        (
            "INSERT INTO central_identity.assistant_settings (singleton) VALUES (false)",
            "assistant_settings_singleton_check",
        ),
        // One past the top of each range migration 000063 widened.
        (
            "UPDATE central_identity.assistant_settings SET low_tokens = 131073",
            "assistant_settings_low_tokens_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET medium_tokens = 131073",
            "assistant_settings_medium_tokens_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET high_tokens = 131073",
            "assistant_settings_high_tokens_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET low_secs = 1025",
            "assistant_settings_low_secs_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET medium_secs = 1025",
            "assistant_settings_medium_secs_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET high_secs = 1025",
            "assistant_settings_high_secs_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET daily_per_account = 16385",
            "assistant_settings_daily_per_account_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET running = 129",
            "assistant_settings_running_check",
        ),
        (
            "UPDATE central_identity.assistant_settings SET daily_all = 1048577",
            "assistant_settings_daily_all_check",
        ),
    ] {
        // Fixed synthetic statements, never user input.
        let refused = operator
            .execute_unprepared(statement)
            .await
            .expect_err(statement)
            .to_string();
        assert!(refused.contains(constraint), "{statement}: {refused}");
    }
}

/// Each refusal before anything is written: settings out of range, plain
/// HTTP to a public name, a seal for another host, no tier offered. The row
/// stays as it was.
async fn refused_before_writing(store: &AccountStore, cookie: &Token, revision: i64) {
    let out_of_range = Settings {
        running: 0,
        ..Settings::default()
    };
    let plain_http = Settings {
        base_url: "http://api.deepseek.com/v1".into(),
        ..Settings::default()
    };
    let mut no_tier = on_deepseek();
    for tier in &mut no_tier.tiers {
        tier.offered = false;
    }
    for (settings, key) in [
        (out_of_range, KeyWrite::Keep),
        (plain_http, KeyWrite::Keep),
        (on_deepseek(), set(0x5a, "api.openai.com")),
        (no_tier, set(0x5a, "api.deepseek.com")),
    ] {
        assert_eq!(
            store
                .set_assistant_settings(cookie, &settings, key)
                .await
                .err(),
            Some(Error::Rejected)
        );
    }
    let still = store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(still.revision, revision);
    assert_eq!(still.settings, Settings::default());
    assert!(still.key.is_none());
}

/// A kept key does not follow the base URL to another host, while on or
/// off; a key for the new host goes in its place; a local server binds its
/// key to its port; and a key may be removed, or never set, while on.
async fn moving_host(store: &AccountStore, cookie: &Token, revision: &mut i64) {
    let openai = |enabled| Settings {
        enabled,
        api: ApiKind::OpenAi,
        base_url: "https://api.openai.com/v1".into(),
        provider: "OpenAI".into(),
        model: MODEL.into(),
        ..Settings::default()
    };
    for enabled in [true, false] {
        assert_eq!(
            store
                .set_assistant_settings(cookie, &openai(enabled), KeyWrite::Keep)
                .await
                .err(),
            Some(Error::Rejected)
        );
    }
    assert_eq!(
        store
            .admin_assistant_settings(cookie)
            .await
            .unwrap()
            .revision,
        *revision
    );
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &openai(true), set(0x6b, "api.openai.com"))
            .await,
        Ok(*revision)
    );
    let moved = store.admin_assistant_settings(cookie).await.unwrap();
    let key = moved.key.expect("the new host's key");
    assert_eq!(
        (key.sealed, key.host.as_str()),
        (seal(0x6b), "api.openai.com")
    );
    // A model server on Central's own machine: plain HTTP with a port, its
    // key bound to the host and the port, so another port keeps no key.
    let local = |port: u16| Settings {
        enabled: true,
        api: ApiKind::Compatible,
        base_url: format!("http://127.0.0.1:{port}/v1"),
        provider: "LM Studio".into(),
        model: MODEL.into(),
        ..Settings::default()
    };
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &local(1234), set(0x7c, "127.0.0.1:1234"))
            .await,
        Ok(*revision)
    );
    let held = store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(held.settings, local(1234));
    let key = held.key.expect("the local server's key");
    assert_eq!(
        (key.sealed, key.host.as_str()),
        (seal(0x7c), "127.0.0.1:1234")
    );
    assert_eq!(
        store
            .set_assistant_settings(cookie, &local(1235), KeyWrite::Keep)
            .await
            .err(),
        Some(Error::Rejected)
    );
    // Removed while on: the key is optional, so the server is asked without
    // one; then a host without a key is free to change.
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &openai(true), KeyWrite::Remove)
            .await,
        Ok(*revision)
    );
    let keyless = store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(keyless.settings, openai(true));
    assert!(keyless.key.is_none());
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &local(1235), KeyWrite::Keep)
            .await,
        Ok(*revision)
    );
    anthropic(store, cookie, revision).await;
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &Settings::default(), KeyWrite::Keep)
            .await,
        Ok(*revision)
    );
    let StoredAssistant { settings, key, .. } =
        store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(settings, Settings::default());
    assert!(key.is_none());
}

/// Anthropic's Messages API is a kind the row holds and reads back.
async fn anthropic(store: &AccountStore, cookie: &Token, revision: &mut i64) {
    let anthropic = Settings {
        enabled: true,
        api: ApiKind::Anthropic,
        base_url: "https://api.anthropic.com/v1".into(),
        provider: "Anthropic".into(),
        model: MODEL.into(),
        ..Settings::default()
    };
    *revision += 1;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &anthropic, KeyWrite::Keep)
            .await,
        Ok(*revision)
    );
    let held = store.admin_assistant_settings(cookie).await.unwrap();
    assert_eq!(held.settings, anthropic);
}

/// A sign-in older than half an hour reads but does not save.
async fn stale(
    store: &AccountStore,
    operator: &DatabaseConnection,
    admin: Identity,
    cookie: &Token,
    revision: i64,
) {
    age(operator, admin, 40).await;
    assert_eq!(
        store
            .set_assistant_settings(cookie, &Settings::default(), KeyWrite::Keep)
            .await
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store
            .admin_assistant_settings(cookie)
            .await
            .unwrap()
            .revision,
        revision
    );
}

/// One audit row per save, by the administrator: the key's fate and the
/// host in order, and nowhere the seal, the model or the path.
async fn audited(operator: &DatabaseConnection, admin: Identity, saves: i64) {
    let filter = format!(
        "FROM central_identity.audit_events WHERE action = 'assistant.settings_changed'
         AND actor_kind = 'admin' AND actor_account = '{}'",
        uuid(admin)
    );
    let fates = text(
        operator,
        &format!(
            "SELECT (detail->>'key') || '@' || (detail->>'host') AS value {filter} ORDER BY id"
        ),
    )
    .await;
    assert_eq!(
        fates,
        [
            "set@api.deepseek.com",
            "kept@api.deepseek.com",
            // the widest ranges, saved by `widest`
            "kept@api.deepseek.com",
            "set@api.openai.com",
            "set@127.0.0.1:1234",
            "removed@api.openai.com",
            "kept@127.0.0.1:1235",
            "kept@api.anthropic.com",
            "kept@api.deepseek.com",
        ]
    );
    assert_eq!(i64::try_from(fates.len()).unwrap(), saves);
    let details = text(operator, &format!("SELECT detail::text AS value {filter}")).await;
    for detail in details {
        for absent in [MODEL, PATH, "5a5a5a", "6b6b6b"] {
            assert!(!detail.contains(absent), "{absent} in {detail}");
        }
    }
}
