//! Explicit versioned migrations. Never run automatically from the HTTP service.
//! The caller supplies a dedicated DDL connection, with trusted TLS outside fixtures.
//!
//! Each migration is one SQL file, applied in the order of [`MIGRATIONS`] and
//! recorded in `public.seaql_migrations` under its name. Until 18.11.2026 the
//! `sea-orm-migration` crate ran them; this runner replaced it (it brought
//! `chrono` and every default feature of `SeaORM` into the service) and keeps its
//! history table as that crate created it, so a database it migrated is migrated
//! on by this one without a change. No destructive operation exists: there is no
//! `down`, `fresh` or `reset`, and the list is append-only.
//!
//! ```compile_fail
//! use central_migration::Migrator;
//! ```
#![forbid(unsafe_code)]

use central_api::Deployment;
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbBackend, DbErr, Statement,
    TransactionTrait,
};

/// One migration: its name in the history, which is also its file's, and its SQL.
struct Migration {
    name: &'static str,
    sql: &'static str,
}

/// Declares the ordered, append-only list from the files' names alone, so that a
/// name and its SQL cannot drift apart.
macro_rules! migrations {
    ($($name:literal),+ $(,)?) => {
        [$(Migration { name: $name, sql: include_str!(concat!($name, ".sql")) }),+]
    };
}

/// Every migration, in the order they are applied. Append only: a database records
/// the names it ran, and one it ran is never run again or removed.
const MIGRATIONS: [Migration; 91] = migrations![
    "m20261019_000001_pending_accounts",
    "m20261019_000002_native_accounts",
    "m20261019_000003_ticket_purpose",
    "m20261019_000004_gateway_registry",
    "m20261019_000005_private_objects",
    "m20261020_000006_terms",
    "m20261021_000007_registration",
    "m20261022_000008_session_renewal",
    "m20261022_000009_official_gateway",
    "m20261022_000010_legacy_recovery",
    "m20261023_000011_profiles",
    "m20261028_000012_administration",
    "m20261028_000013_reset",
    "m20261030_000014_gateway_tokens",
    "m20261030_000015_legacy_store",
    "m20261030_000016_pairing",
    "m20261031_000018_reports",
    "m20261102_000019_social",
    "m20261102_000020_chat",
    "m20261102_000021_groups",
    "m20261102_000022_notifications",
    "m20261111_000023_open_registration",
    "m20261111_000024_session_tokens",
    "m20261111_000025_gateway_activity",
    "m20261112_000026_email",
    "m20261112_000027_pictures",
    "m20261113_000028_challenges",
    "m20261113_000029_tower",
    "m20261114_000030_tower_access",
    "m20261115_000031_tower_awards",
    "m20261118_000032_donations",
    "m20261119_000033_presence",
    "m20261122_000034_ranked_hosts",
    "m20261122_000035_ranked_queue",
    "m20261122_000036_ranked_scores",
    "m20261122_000037_ranked_boards",
    "m20261122_000038_ranked_token_scope",
    "m20261122_000039_legacy_deck_transfers",
    "m20261122_000040_ranked_seat_purpose",
    "m20261123_000041_ranked_replication",
    "m20261123_000042_ranked_clocks",
    "m20261123_000043_advent_entitlements",
    "m20261123_000044_advent_casual_looks",
    "m20261123_000045_advent_casual_recovery",
    "m20261123_000046_playmat_framing",
    "m20261123_000047_ranked_cosmetics",
    "m20261123_000048_web_ux_sessions_profile_public",
    "m20261124_000049_group_profiles_and_admins",
    "m20261124_000050_card_catalog",
    "m20261124_000051_friend_invites",
    "m20261125_000052_report_tokens",
    "m20261126_000053_ai_players",
    "m20261126_000054_ai_runner_tokens",
    "m20261127_000055_ai_operator_fill_in",
    "m20261128_000056_ranked_season_finish_awards",
    "m20261128_000057_ai_global_seats",
    "m20261129_000058_ai_searches",
    "m20261202_000059_assistant_settings",
    "m20261204_000060_assistant_local_servers",
    "m20261204_000062_assistant_anthropic",
    "m20261204_000063_assistant_wider_limits",
    "m20261207_000064_mcp_account_grants",
    "m20261207_000065_mcp_code_redemption",
    "m20261217_000066_bughunter_receipts",
    "m20261217_000067_bughunter_legacy",
    "m20261217_000068_cosmetic_variants",
    "m20261218_000069_admin_activity",
    "m20261218_000070_country_counts",
    "m20261219_000071_ranked_table_titles",
    "m20261219_000072_web_play",
    "m20261220_000073_personal_cosmetics",
    "m20261221_000074_deck_placement",
    "m20261222_000075_deck_deduction",
    "m20261222_000076_ai_setup",
    "m20261222_000077_ai_rating_by_hand",
    "m20261223_000079_deck_lines",
    "m20261223_000080_league_ai",
    "m20261225_000081_fill_in_at_once",
    "m20261226_000082_administration_sums",
    "m20261228_000083_ranked_pause",
    "m20261229_000084_page_sign_in",
    "m20261229_000085_ranked_bars",
    "m20261229_000086_ranked_alone",
    "m20261230_000087_device_sign_in",
    "m20261230_000088_telegram",
    "m20261230_000089_deck_covers",
    "m20270101_000090_deployment",
    "m20270101_000091_about_you",
    "m20270101_000092_client_administration",
    "m20270101_000093_chat_media",
    "m20270101_000094_media_limits",
];

/// The migration that makes the table of the deployment's one row, which the
/// runner then fills.
const DEPLOYMENT: &str = "m20270101_000090_deployment";

/// The migrations after which the release before cannot run any more, whatever
/// is given back to it: one that drops or rewrites what it still reads. The
/// installer goes back to that release when a new one does not start
/// (`docs/operations.md` §"Updates from signed packages"), and the release
/// pipeline tries it on a migrated database. Name a migration here when that
/// trial cannot see the harm, for example rows only an old release would
/// misread. A package with a new one of these says "no way back".
const ONE_WAY: [&str; 0] = [];

/// Pre-existing tables whose number of rows a migration deliberately
/// changes. Only entries for migrations applied in this run count.
#[must_use]
pub fn row_changes() -> std::collections::BTreeMap<&'static str, Vec<&'static str>> {
    std::collections::BTreeMap::from([
        (
            "m20261019_000005_private_objects",
            vec!["central_identity.sessions"],
        ),
        (
            "m20261111_000023_open_registration",
            vec!["central_identity.beta_keys"],
        ),
        (
            "m20261111_000024_session_tokens",
            vec![
                "central_identity.gateway_leases",
                "central_identity.gateway_tickets",
                "central_identity.sessions",
            ],
        ),
    ])
}

/// The name of every migration, in the order they are applied.
pub fn names() -> impl Iterator<Item = &'static str> {
    MIGRATIONS.iter().map(|migration| migration.name)
}

/// The names of those that leave the release before no way to run.
pub fn one_way() -> impl Iterator<Item = &'static str> {
    ONE_WAY.into_iter()
}

/// The history table exactly as `sea-orm-migration` 2.0.4 created it
/// (`Schema::create_table_from_entity` of its `seaql_migrations` entity, read
/// 18.11.2026), qualified with the trusted schema.
const HISTORY: &str = "CREATE TABLE IF NOT EXISTS public.\"seaql_migrations\" ( \"version\" varchar NOT NULL PRIMARY KEY, \"applied_at\" bigint NOT NULL )";

/// Generic operator-facing error; database values and credentials are not exposed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MigrationError;
impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("database migration rejected")
    }
}
impl std::error::Error for MigrationError {}

/// The migrations still to run, given the names a database recorded in their
/// order: those after the recorded ones. `None` when the record is not exactly the
/// list's beginning (a name this build does not know, one missing before another,
/// or another order), which no run of this list can leave.
fn pending<'a>(recorded: &[String], migrations: &'a [Migration]) -> Option<&'a [Migration]> {
    if recorded.len() > migrations.len()
        || recorded
            .iter()
            .zip(migrations)
            .any(|(name, migration)| name != migration.name)
    {
        return None;
    }
    Some(&migrations[recorded.len()..])
}

fn statement(sql: &str, values: Vec<sea_orm::Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

/// Whose a database is, as it stands before anything is applied: a new one (no
/// migration recorded) becomes `wanted`'s, one from before the record is live's,
/// and every later one says so itself.
async fn belongs_to(
    transaction: &DatabaseTransaction,
    recorded: &[String],
    wanted: Deployment,
) -> Result<Deployment, DbErr> {
    if recorded.is_empty() {
        return Ok(wanted);
    }
    if !recorded.iter().any(|name| name == DEPLOYMENT) {
        return Ok(Deployment::Live);
    }
    transaction
        .query_one_raw(statement(
            "SELECT name FROM central_identity.deployment",
            vec![],
        ))
        .await?
        .map(|row| row.try_get::<String>("", "name"))
        .transpose()?
        .and_then(|name| Deployment::named(&name))
        .ok_or_else(|| DbErr::Custom("no deployment recorded".into()))
}

/// Inside the outer transaction, after the gate: the history installed if it is
/// not there yet, read, checked, the deployment compared, and every pending
/// migration run and recorded.
async fn run(transaction: &DatabaseTransaction, wanted: Deployment) -> Result<(), DbErr> {
    transaction.execute_unprepared(HISTORY).await?;
    let recorded: Vec<String> = transaction
        .query_all_raw(statement(
            "SELECT \"version\" FROM public.\"seaql_migrations\" ORDER BY \"version\" ASC",
            vec![],
        ))
        .await?
        .iter()
        .map(|row| row.try_get::<String>("", "version"))
        .collect::<Result<_, _>>()?;
    let pending = pending(&recorded, &MIGRATIONS)
        .ok_or_else(|| DbErr::Custom("unknown migration history".into()))?;
    if belongs_to(transaction, &recorded, wanted).await? != wanted {
        return Err(DbErr::Custom("another deployment's database".into()));
    }
    for migration in pending {
        transaction.execute_unprepared(migration.sql).await?;
        if migration.name == DEPLOYMENT {
            transaction
                .execute_raw(statement(
                    "INSERT INTO central_identity.deployment (name) VALUES ($1)",
                    vec![wanted.name().into()],
                ))
                .await?;
        }
        transaction
            .execute_raw(statement(
                "INSERT INTO public.\"seaql_migrations\" (\"version\", \"applied_at\")
                 VALUES ($1, floor(extract(epoch FROM pg_catalog.clock_timestamp()))::bigint)",
                vec![migration.name.into()],
            ))
            .await?;
    }
    Ok(())
}

/// Apply all pending migrations atomically under a transaction-scoped advisory lock.
/// PostgreSQL 18+ is required. A failed attempt rolls back DDL and migration history.
/// Destructive down/fresh/reset operations do not exist.
/// History lives in the trusted `public` schema, independently of caller settings.
/// A missing or inaccessible `public` schema is rejected instead of selecting TEMP.
///
/// # Errors
///
/// Rejects unsupported backends/versions, concurrent migration, an unknown history,
/// failed DDL or commit, and staging's database.
pub async fn apply(db: &DatabaseConnection) -> Result<(), MigrationError> {
    apply_for(db, Deployment::unsaid()).await
}

/// [`apply`] for the deployment the operator's document names. A new database
/// records it once; any other is compared first, and one that is the other
/// deployment's is left as it is.
///
/// # Errors
/// As [`apply`], and a database of the other deployment.
pub async fn apply_for(
    db: &DatabaseConnection,
    deployment: Deployment,
) -> Result<(), MigrationError> {
    if db.get_database_backend() != DbBackend::Postgres {
        return Err(MigrationError);
    }
    let transaction = db.begin().await.map_err(|_| MigrationError)?;
    let result = async {
        transaction
            .execute_unprepared(
                // Explicit pg_temp placement prevents its implicit precedence;
                // leaving pg_catalog implicit keeps system functions first.
                "SET LOCAL search_path = public, pg_temp;
             SET LOCAL statement_timeout = '30s';
             SET LOCAL lock_timeout = '3s';
             SET LOCAL idle_in_transaction_session_timeout = '15s';",
            )
            .await?;
        let row = transaction
            .query_one_raw(Statement::from_string(
                DbBackend::Postgres,
                "SELECT pg_catalog.current_setting('server_version_num')::integer >= 180000
             AND (pg_catalog.current_schema() IS NOT DISTINCT FROM 'public')
             AND pg_catalog.pg_try_advisory_xact_lock(1862384219, 1) AS allowed",
            ))
            .await?
            .ok_or_else(|| DbErr::Custom("gate".into()))?;
        if !row.try_get::<bool>("", "allowed")? {
            return Err(DbErr::Custom("gate".into()));
        }
        run(&transaction, deployment).await
    }
    .await;
    if result.is_err() {
        let _ = transaction.rollback().await;
        return Err(MigrationError);
    }
    transaction.commit().await.map_err(|_| MigrationError)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_list_is_ordered_unique_and_shaped() {
        assert_eq!(MIGRATIONS.len(), 91);
        for pair in MIGRATIONS.windows(2) {
            // the history is read in this order, so the list must be in it too
            assert!(pair[0].name < pair[1].name, "{}", pair[1].name);
        }
        for migration in &MIGRATIONS {
            let bytes = migration.name.as_bytes();
            assert!(
                bytes.len() > 18
                    && bytes[0] == b'm'
                    && bytes[1..9].iter().all(u8::is_ascii_digit)
                    && bytes[9] == b'_'
                    && bytes[10..16].iter().all(u8::is_ascii_digit)
                    && bytes[16] == b'_',
                "{}",
                migration.name
            );
            assert!(!migration.sql.trim().is_empty(), "{}", migration.name);
        }
    }

    /// The runner fills the table of exactly this migration, and the table takes
    /// every deployment's name and no other.
    #[test]
    fn the_deployment_s_table_takes_every_deployment_s_name() {
        let migration = MIGRATIONS
            .iter()
            .find(|migration| migration.name == DEPLOYMENT)
            .expect("the migration is in the list");
        let names = Deployment::ALL.map(|deployment| format!("'{}'", deployment.name()));
        let check = format!("CHECK (name IN ({}))", names.join(", "));
        assert!(migration.sql.contains(&check), "{check}");
        // Every login that reaches the schema compares, each with rights of its own.
        assert!(
            migration
                .sql
                .contains("EXECUTE ON FUNCTION central_identity.which_deployment() TO PUBLIC;")
        );
    }

    #[test]
    fn what_has_no_way_back_is_a_migration() {
        assert_eq!(names().count(), MIGRATIONS.len());
        for name in one_way() {
            assert!(names().any(|known| known == name), "{name}");
        }
    }

    #[test]
    fn the_history_is_the_one_sea_orm_migration_created() {
        // As `sea-orm-migration` 2.0.4 wrote it (unqualified; this runner names
        // the trusted schema).
        let captured = "CREATE TABLE IF NOT EXISTS \"seaql_migrations\" ( \"version\" varchar NOT NULL PRIMARY KEY, \"applied_at\" bigint NOT NULL )";
        assert_eq!(HISTORY.replace("public.", ""), captured);
    }

    #[test]
    fn only_the_list_s_beginning_is_a_history() {
        let all: Vec<&str> = MIGRATIONS.iter().map(|m| m.name).collect();
        assert_eq!(
            pending(&[], &MIGRATIONS).map(<[_]>::len),
            Some(MIGRATIONS.len())
        );
        assert_eq!(
            pending(&recorded(&all[..31]), &MIGRATIONS).map(|rest| rest[0].name),
            Some("m20261119_000033_presence")
        );
        assert_eq!(
            pending(&recorded(&all), &MIGRATIONS).map(<[_]>::len),
            Some(0)
        );
        // a name this build does not know, after all or among them
        let mut longer = recorded(&all);
        longer.push("unexpected_future_version".into());
        assert!(pending(&longer, &MIGRATIONS).is_none());
        let mut foreign = recorded(&all[..3]);
        foreign[1] = "m20261019_000002_something_else".into();
        assert!(pending(&foreign, &MIGRATIONS).is_none());
        // a gap: a later one recorded without an earlier
        let gap = recorded(&[all[0], all[2]]);
        assert!(pending(&gap, &MIGRATIONS).is_none());
    }

    #[test]
    fn friend_invites_migration_enforces_hashing_uuidv7_and_revokes_public() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261124_000051_friend_invites")
            .expect("friend invites migration is present");
        assert!(
            m.sql
                .contains("CREATE TABLE central_identity.friend_invites")
        );
        assert!(m.sql.contains("pg_catalog.uuidv7()"));
        assert!(m.sql.contains("pg_catalog.uuid_extract_version(id) = 7"));
        assert!(m.sql.contains("code_hash"));
        assert!(m.sql.contains("redeemed_by <> inviter_id"));
        assert!(
            m.sql
                .contains("REVOKE ALL ON TABLE central_identity.friend_invites FROM PUBLIC")
        );
    }
    /// A report token is stored by its digest alone, its rights' needs are
    /// the table's, and what it files or writes says so.
    #[test]
    fn report_tokens_migration_keeps_digests_and_marks_what_a_token_did() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261125_000052_report_tokens")
            .expect("report tokens migration is present");
        for said in [
            "CREATE TABLE central_identity.report_tokens",
            "digest bytea NOT NULL UNIQUE CHECK (octet_length(digest) = 32)",
            "(read OR NOT triage) AND (triage OR NOT purge)",
            "expires_at <= created_at + interval '366 days'",
            "REVOKE ALL ON central_identity.report_tokens FROM PUBLIC",
            "ADD COLUMN filed_by text NOT NULL DEFAULT 'gateway'",
            "record_origin IS DISTINCT FROM 'gateway'",
            "ADD COLUMN report_token_id uuid",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
    }

    /// AI players live in tables of their own; of the existing tables only
    /// `gateway_sids` changes, and only for rows marked as an AI seat.
    #[test]
    fn ai_players_migration_keeps_people_s_sid_rules() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261126_000053_ai_players")
            .expect("AI players migration is present");
        for said in [
            "CREATE TABLE central_identity.ai_players",
            "CONSTRAINT ai_model_capped CHECK (kind <> 'model' OR daily_games IS NOT NULL)",
            "CONSTRAINT ai_fair_only CHECK (profile <> 'house:seer')",
            "max_games smallint NOT NULL DEFAULT 1 CHECK (max_games BETWEEN 1 AND 16)",
            "global_seats smallint NOT NULL DEFAULT 8 CHECK (global_seats BETWEEN 0 AND 16)",
            "INSERT INTO central_identity.ai_settings (singleton) VALUES (true)",
            "REFERENCES central_identity.sessions(digest) ON DELETE CASCADE",
            "REFERENCES central_identity.ranked_tickets(account_id, request_id) ON DELETE CASCADE",
            "ADD COLUMN ai_seat boolean NOT NULL DEFAULT false",
            "CHECK (NOT ai_seat OR purpose = 'ranked')",
            "WHERE purpose = 'ranked' AND NOT ai_seat",
            "(session_digest, ranked_match)\n    WHERE ai_seat",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        for table in [
            "ai_players",
            "ai_settings",
            "ai_offers",
            "ranked_ticket_ai",
            "ai_matches",
        ] {
            let revoke = format!("REVOKE ALL ON central_identity.{table} FROM PUBLIC");
            assert!(m.sql.contains(&revoke), "{table}");
        }
        // No existing table gains or loses a grant here.
        assert!(!m.sql.contains("GRANT"));
    }

    /// A runner token is stored by its digest alone; a session it minted
    /// names it and goes with it; a person's sessions, and every row a binary
    /// from before writes, keep the one-session rule.
    #[test]
    fn ai_runner_tokens_migration_keeps_people_s_one_session_rule() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261126_000054_ai_runner_tokens")
            .expect("runner tokens migration is present");
        for said in [
            "CREATE TABLE central_identity.ai_runner_tokens",
            "pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7",
            "digest bytea NOT NULL UNIQUE CHECK (octet_length(digest) = 32)",
            "name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 64)",
            "expires_at <= created_at + interval '366 days'",
            "(revoked_by IS NULL OR revoked_at IS NOT NULL)",
            "REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE",
            "PRIMARY KEY (token_id, account_id)",
            "ADD COLUMN runner_token uuid",
            "CHECK (runner_token IS NULL OR kind = 'native')",
            "FOREIGN KEY (runner_token, account_id)\n        REFERENCES central_identity.ai_runner_accounts(token_id, account_id) ON DELETE CASCADE",
            "DROP INDEX central_identity.sessions_one_per_account",
            "sessions(account_id, kind)\n    WHERE runner_token IS NULL",
            "ADD COLUMN ai_runner_token_id uuid",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        for table in [
            "ai_runner_tokens",
            "ai_runner_accounts",
            "ai_runner_signins",
        ] {
            let revoke = format!("REVOKE ALL ON central_identity.{table} FROM PUBLIC");
            assert!(m.sql.contains(&revoke), "{table}");
        }
        // No existing table gains or loses a grant here: sessions and the
        // audit have table-wide grants that cover a new column.
        assert!(!m.sql.contains("GRANT"));
    }

    /// The titles at a ranked table are a table of their own: the service
    /// before them refuses to start beside a right it does not know on a
    /// column of `ranked_matches`, and the installer's way back starts
    /// exactly that service (`docs/operations/postgresql.md`). The match's end clears
    /// them whoever makes it, so also with that service's rights alone.
    #[test]
    fn ranked_titles_migration_leaves_the_earlier_service_its_tables() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261219_000071_ranked_table_titles")
            .expect("ranked titles migration is present");
        for said in [
            "CREATE TABLE central_identity.ranked_table_titles",
            "REFERENCES central_identity.ranked_matches(id) ON DELETE CASCADE",
            "BETWEEN 1 AND 128",
            "REVOKE ALL ON central_identity.ranked_table_titles FROM PUBLIC",
            "SECURITY DEFINER SET search_path = pg_catalog",
            "REVOKE ALL ON FUNCTION central_identity.retire_ranked_titles() FROM PUBLIC",
            "AFTER UPDATE OF state ON central_identity.ranked_matches",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        for never in ["ALTER TABLE", "GRANT", "DROP"] {
            assert!(!m.sql.contains(never), "{never}");
        }
    }

    /// After 000053 and 000054 ran on test stacks, what the operator's command
    /// and calibration need comes as a migration of its own: an operator's
    /// token without a maker, and fill-in's switch, on by default.
    #[test]
    fn ai_operator_migration_only_relaxes_the_maker_and_adds_the_switch() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261127_000055_ai_operator_fill_in")
            .expect("AI operator migration is present");
        for said in [
            "ALTER TABLE central_identity.ai_runner_tokens ALTER COLUMN created_by DROP NOT NULL",
            "ALTER TABLE central_identity.ai_settings ADD COLUMN fill_in boolean NOT NULL DEFAULT true",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        // The column's grant is ops/grants.sql's, as every grant is.
        assert!(!m.sql.contains("GRANT"));
        assert!(!m.sql.contains("DROP TABLE"));
    }

    /// A season may close without finish awards (the pre-season before
    /// Season 0): one column, on unless an operator sets it off, and
    /// nothing else.
    #[test]
    fn season_finish_awards_migration_only_adds_the_switch() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261128_000056_ranked_season_finish_awards")
            .expect("season finish awards migration is present");
        assert!(m.sql.contains(
            "ALTER TABLE central_identity.ranked_seasons\n    ADD COLUMN finish_awards boolean NOT NULL DEFAULT true"
        ));
        assert!(!m.sql.contains("GRANT"));
        assert!(!m.sql.contains("DROP"));
        assert!(!m.sql.contains("UPDATE"));
    }

    /// More AI seats at once: the two CHECKs of the settings are widened, to
    /// 32 seats and 16 matches between two AIs, under the names 000053 gave
    /// them, and nothing else changes: no row, no grant, no table.
    #[test]
    fn ai_global_seats_migration_only_widens_the_two_checks() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261128_000057_ai_global_seats")
            .expect("AI seats migration is present");
        for said in [
            "DROP CONSTRAINT ai_settings_global_seats_check",
            "ADD CONSTRAINT ai_settings_global_seats_check CHECK (global_seats BETWEEN 0 AND 32)",
            "DROP CONSTRAINT ai_settings_carousel_games_check",
            "ADD CONSTRAINT ai_settings_carousel_games_check CHECK (carousel_games BETWEEN 0 AND 16)",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 1, "one statement");
        assert!(statements.starts_with("ALTER TABLE central_identity.ai_settings"));
        for absent in [
            "GRANT",
            "UPDATE",
            "INSERT",
            "DELETE",
            "DROP TABLE",
            "DEFAULT",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// An AI at once: the wait may be 0, a new row starts with it, a row at the
    /// old default follows, and no table or grant changes.
    #[test]
    fn fill_in_at_once_migration_widens_one_check_and_moves_the_old_default() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261225_000081_fill_in_at_once")
            .expect("fill-in migration is present");
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        for said in [
            "DROP CONSTRAINT ai_settings_fill_in_after_check",
            "ADD CONSTRAINT ai_settings_fill_in_after_check CHECK (fill_in_after BETWEEN 0 AND 600)",
            "ALTER COLUMN fill_in_after SET DEFAULT 0",
            "SET fill_in_after = 0 WHERE fill_in_after = 60;",
        ] {
            assert!(statements.contains(said), "{said}");
        }
        assert_eq!(statements.matches(';').count(), 2, "two statements");
        for absent in ["GRANT", "INSERT", "DELETE", "DROP TABLE", "COLUMN fill_in "] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// The administration's sums: two tables of their own that name nobody and
    /// are closed to PUBLIC. No table, row or right that was there changes.
    #[test]
    fn administration_sums_migration_only_adds_what_nothing_else_keeps() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261226_000082_administration_sums")
            .expect("the sums' migration is present");
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        for said in [
            "CREATE TABLE central_identity.ranked_waits",
            "waited_a integer CHECK (waited_a >= 0)",
            "waited_b integer CHECK (waited_b >= 0)",
            "REVOKE ALL ON central_identity.ranked_waits FROM PUBLIC;",
            "CREATE TABLE central_identity.chat_days",
            "REVOKE ALL ON central_identity.chat_days FROM PUBLIC;",
        ] {
            assert!(statements.contains(said), "{said}");
        }
        assert_eq!(statements.matches(';').count(), 4, "two tables, closed");
        for absent in ["ALTER", "UPDATE", "INSERT", "DROP", "GRANT", "account"] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// The page's sign-in: three tables of its own, closed to PUBLIC, one column
    /// that only its kind of session may fill, and two checks and a function
    /// widened by that kind. No older right changes, and what the older kinds of
    /// session were held to stays word for word.
    #[test]
    fn page_sign_in_migration_adds_a_kind_and_keeps_the_others_bounds() {
        let sql = |name: &str| {
            let m = MIGRATIONS
                .iter()
                .find(|m| m.name == name)
                .expect("the migration is present");
            m.sql
                .lines()
                .filter(|line| !line.trim_start().starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let page = sql("m20261229_000084_page_sign_in");
        for said in [
            "CHECK (kind IN ('native', 'browser', 'page'))",
            "absolute_expires_at <= proven_at + interval '24 hours'",
            "ADD COLUMN page_half bytea CHECK (octet_length(page_half) = 73)",
            "CHECK ((kind = 'page') = (page_half IS NOT NULL))",
            "CREATE TABLE central_identity.page_codes",
            "CHECK (session_digest IS NOT NULL OR sealed IS NOT NULL)",
            "expires_at <= created_at + interval '60 seconds'",
            "CREATE TABLE central_identity.socket_tickets",
            "expires_at <= created_at + interval '30 seconds'",
            "CREATE TABLE central_identity.ranked_page_tickets",
            "REVOKE ALL ON central_identity.page_codes, central_identity.socket_tickets,
    central_identity.ranked_page_tickets FROM PUBLIC;",
        ] {
            assert!(page.contains(said), "{said}");
        }
        assert_eq!(page.matches("CREATE TABLE").count(), 3);
        assert_eq!(page.matches("ADD COLUMN").count(), 1);
        for absent in ["GRANT", "DELETE FROM", "UPDATE central"] {
            assert!(!page.contains(absent), "{absent}");
        }
        // The native and browser arms of the lifetime check are migration 000048's.
        let arms = |text: &str| {
            let from = text.find("(kind = 'native'").expect("the native arm");
            let to = text[from..]
                .find("         )))")
                .expect("the browser arm's end");
            text[from..from + to].to_owned()
        };
        let before = MIGRATIONS
            .iter()
            .find(|m| m.name.contains("_000048_"))
            .expect("migration 000048")
            .name;
        assert_eq!(arms(&page), arms(&sql(before)));
        // The credited function differs by the kinds alone.
        let body = |text: &str| {
            let from = text
                .find("FUNCTION central_identity.record_bughunter(p_report")
                .expect("the function");
            let to = text[from..].find("$$;").expect("its end");
            text[from..from + to].to_owned()
        };
        assert_eq!(
            body(&page).replace("s.kind IN ('native','page')", "s.kind='native'"),
            body(&sql("m20261217_000066_bughunter_receipts"))
        );
    }

    /// Signing in with a device's key: one table of its own, closed to PUBLIC, one
    /// column that names a session's device, and the check that such a session
    /// proves no password. No older right changes, and what every session without a
    /// device was held to stays word for word.
    #[test]
    fn device_sign_in_migration_adds_a_session_that_proves_nothing() {
        let sql = |name: &str| {
            let m = MIGRATIONS
                .iter()
                .find(|m| m.name == name)
                .expect("the migration is present");
            m.sql
                .lines()
                .filter(|line| !line.trim_start().starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let device = sql("m20261230_000087_device_sign_in");
        for said in [
            "CREATE TABLE central_identity.sign_in_devices",
            "REVOKE ALL ON central_identity.sign_in_devices FROM PUBLIC;",
            "FOREIGN KEY (account_id, device)
    REFERENCES central_identity.sign_in_devices(account_id, id) ON DELETE CASCADE",
            "proven_at IS NOT DISTINCT FROM timestamptz '1970-01-01 00:00:00+00'",
            "kind = 'native' AND runner_token IS NULL",
            "REVOKE ALL ON FUNCTION central_identity.end_account_devices() FROM PUBLIC;",
            "AFTER UPDATE OF credential, credential_revision, vault_epoch ON central_identity.accounts",
        ] {
            assert!(device.contains(said), "{said}");
        }
        assert_eq!(device.matches("CREATE TABLE").count(), 1);
        assert_eq!(device.matches("ADD COLUMN").count(), 1);
        for absent in ["GRANT", "UPDATE central", "DROP TABLE", "DROP COLUMN"] {
            assert!(!device.contains(absent), "{absent}");
        }
        let lifetime = |text: &str| {
            let from = text
                .find("ADD CONSTRAINT session_lifetime")
                .expect("the check");
            let to = text[from..].find(");\n").expect("its end");
            text[from..from + to].to_owned()
        };
        assert_eq!(
            lifetime(&device).replace(
                "CASE WHEN device IS NULL THEN COALESCE(proven_at, created_at)
                                ELSE created_at END",
                "COALESCE(proven_at, created_at)"
            ),
            lifetime(&sql("m20261229_000084_page_sign_in"))
        );
    }

    /// The carousel's search window: one table of the AIs' own searches,
    /// gone with the AI, closed to PUBLIC, and two indexes that tell whether a
    /// match was made for an account since a moment. No existing row, column
    /// or grant changes.
    #[test]
    fn ai_searches_migration_only_adds_the_table_and_its_indexes() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261129_000058_ai_searches")
            .expect("AI searches migration is present");
        assert_eq!(m.name, "m20261129_000058_ai_searches");
        for said in [
            "CREATE TABLE central_identity.ai_searches",
            "REFERENCES central_identity.accounts(id) ON DELETE CASCADE",
            "PRIMARY KEY (account_id, format)",
            "CHECK (since <= asked_at)",
            "REVOKE ALL ON central_identity.ai_searches FROM PUBLIC",
            "ON central_identity.ranked_matches(account_a, format, created_at)",
            "ON central_identity.ranked_matches(account_b, format, created_at)",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 5, "five statements");
        for absent in [
            "GRANT",
            "UPDATE ",
            "INSERT ",
            "DELETE FROM",
            "DROP",
            "ALTER",
            "DEFAULT",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// The AI players' setup and ratings by hand: tables of their own, closed to
    /// PUBLIC and gone with the AI, so the previous binary starts over them. Of
    /// what stood before, only the badge trigger is written anew, over the same
    /// function.
    #[test]
    fn ai_setup_migrations_only_add_tables_and_guard_the_badges() {
        let sql = |name: &str| {
            MIGRATIONS
                .iter()
                .find(|m| m.name == name)
                .expect("AI setup migration is present")
                .sql
                .lines()
                .filter(|line| !line.trim_start().starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let setup = sql("m20261222_000076_ai_setup");
        for table in [
            "ai_setups",
            "ai_decks",
            "ai_deck_versions",
            "ai_guidance",
            "ai_offer_decks",
            "ai_minds",
            "ai_templates",
        ] {
            assert!(
                setup.contains(&format!("CREATE TABLE central_identity.{table} (")),
                "{table}"
            );
            assert!(
                setup.contains(&format!(
                    "REVOKE ALL ON central_identity.{table} FROM PUBLIC"
                )),
                "{table}"
            );
        }
        for absent in ["ALTER", "DROP", "GRANT", "INSERT ", "TRIGGER"] {
            assert!(!setup.contains(absent), "{absent}");
        }
        let rating = sql("m20261222_000077_ai_rating_by_hand");
        for said in [
            "account_id uuid NOT NULL REFERENCES central_identity.ai_players(account_id) ON DELETE CASCADE",
            "CHECK (after_elo BETWEEN 500 AND 2239)",
            "REVOKE ALL ON central_identity.ai_rating_changes FROM PUBLIC",
            "WHEN (pg_catalog.current_setting('central.rating_by_hand', true) IS DISTINCT FROM 'on')",
            "EXECUTE FUNCTION central_identity.ranked_earned_badge('player')",
        ] {
            assert!(rating.contains(said), "{said}");
        }
        for absent in [
            "ALTER",
            "GRANT",
            "FUNCTION central_identity.ranked_earned_badge()",
        ] {
            assert!(!rating.contains(absent), "{absent}");
        }
        assert_eq!(rating.matches("DROP").count(), 1, "the trigger alone");
    }

    /// The assistant's settings: one row, off, closed to PUBLIC, the key only
    /// ever sealed and whole (its seal, host and time together), and no switch
    /// on without a key and an offered tier. No existing table changes.
    #[test]
    fn assistant_settings_migration_only_adds_its_row() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261202_000059_assistant_settings")
            .expect("assistant settings migration is present");
        for said in [
            "CREATE TABLE central_identity.assistant_settings",
            "singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton)",
            "enabled boolean NOT NULL DEFAULT false",
            "key_sealed bytea CHECK (octet_length(key_sealed) BETWEEN 61 AND 296)",
            "CONSTRAINT assistant_key_whole",
            "CONSTRAINT assistant_on_needs_key CHECK (NOT enabled OR key_sealed IS NOT NULL)",
            "CONSTRAINT assistant_on_needs_tier",
            "INSERT INTO central_identity.assistant_settings (singleton) VALUES (true)",
            "REVOKE ALL ON central_identity.assistant_settings FROM PUBLIC",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 3, "three statements");
        for absent in [
            "GRANT",
            "UPDATE ",
            "DELETE FROM",
            "DROP",
            "ALTER",
            "key text",
            "api_key",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// Local model servers for the assistant: the base URL's CHECK takes
    /// `http://` beside `https://` at the same lengths, the key is no longer
    /// needed to switch on, and nothing else changes.
    #[test]
    fn assistant_local_servers_migration_only_widens_two_rules() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261204_000060_assistant_local_servers")
            .expect("local servers migration is present");
        for said in [
            "DROP CONSTRAINT assistant_settings_base_url_check,",
            "ADD CONSTRAINT assistant_settings_base_url_check CHECK (",
            "(base_url LIKE 'https://%' OR base_url LIKE 'http://%')",
            "AND char_length(base_url) BETWEEN 12 AND 200),",
            "DROP CONSTRAINT assistant_on_needs_key;",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 1, "one statement");
        assert!(statements.starts_with("ALTER TABLE central_identity.assistant_settings"));
        assert_eq!(statements.matches("DROP").count(), 2, "two dropped CHECKs");
        // A key is still only ever whole, and a tier still needed.
        for kept in ["assistant_key_whole", "assistant_on_needs_tier"] {
            assert!(!statements.contains(kept), "{kept}");
        }
        for absent in [
            "GRANT",
            "UPDATE",
            "INSERT",
            "DELETE",
            "DROP TABLE",
            "DROP COLUMN",
            "DEFAULT",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// Anthropic for the assistant: the `api` column's CHECK takes one kind
    /// more, keeps the four it held, and nothing else changes.
    #[test]
    fn assistant_anthropic_migration_only_adds_a_kind() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261204_000062_assistant_anthropic")
            .expect("anthropic migration is present");
        for said in [
            "DROP CONSTRAINT assistant_settings_api_check,",
            "ADD CONSTRAINT assistant_settings_api_check",
            "CHECK (api IN ('deep_seek', 'gemini', 'open_ai', 'anthropic', 'compatible'));",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 1, "one statement");
        assert!(statements.starts_with("ALTER TABLE central_identity.assistant_settings"));
        assert_eq!(statements.matches("DROP").count(), 1, "one CHECK replaced");
        for absent in [
            "GRANT",
            "UPDATE",
            "INSERT",
            "DELETE",
            "DROP TABLE",
            "DROP COLUMN",
            "DEFAULT",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// Wider limits for the assistant: the nine CHECKs of its numbers are
    /// replaced under the names 000059 gave them, each as wide as the
    /// service's own range, in one statement that changes no row, column,
    /// default or grant.
    #[test]
    fn assistant_wider_limits_migration_only_widens_the_nine_checks() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261204_000063_assistant_wider_limits")
            .expect("assistant limits migration is present");
        assert_eq!(m.name, "m20261204_000063_assistant_wider_limits");
        let created = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261202_000059_assistant_settings")
            .expect("assistant settings migration is present");
        for (column, range) in [
            ("low_tokens", "256 AND 131072"),
            ("low_secs", "5 AND 1024"),
            ("medium_tokens", "256 AND 131072"),
            ("medium_secs", "5 AND 1024"),
            ("high_tokens", "256 AND 131072"),
            ("high_secs", "5 AND 1024"),
            ("daily_per_account", "0 AND 16384"),
            ("running", "1 AND 128"),
            ("daily_all", "0 AND 1048576"),
        ] {
            let name = format!("assistant_settings_{column}_check");
            let drop = format!("DROP CONSTRAINT {name},");
            let add = format!("ADD CONSTRAINT {name} CHECK ({column} BETWEEN {range})");
            assert!(m.sql.contains(&drop), "{drop}");
            assert!(m.sql.contains(&add), "{add}");
            // the column's CHECK was unnamed where it was created, so
            // PostgreSQL named it `<table>_<column>_check`
            let unnamed = format!("{column} ");
            assert!(
                created
                    .sql
                    .lines()
                    .any(|line| line.trim_start().starts_with(&unnamed)
                        && line.contains(&format!("CHECK ({column} BETWEEN"))),
                "{column}"
            );
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<String>();
        assert_eq!(statements.matches(';').count(), 1, "one statement");
        assert!(statements.starts_with("ALTER TABLE central_identity.assistant_settings"));
        assert_eq!(statements.matches("DROP CONSTRAINT").count(), 9);
        assert_eq!(statements.matches("ADD CONSTRAINT").count(), 9);
        for absent in [
            "GRANT",
            "UPDATE",
            "INSERT",
            "DELETE",
            "DROP TABLE",
            "DROP COLUMN",
            "DEFAULT",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }

    /// A browser's sign-in at a gateway: two tables of its own and the triggers
    /// that end what stands in them. No existing table, column or right
    /// changes, and every trigger function runs as its owner with a fixed
    /// search path, so the previous release starts over it and ends play
    /// sessions too, without a right on tables it does not know.
    #[test]
    fn web_play_migration_adds_only_its_tables_and_triggers() {
        let m = MIGRATIONS
            .iter()
            .find(|m| m.name == "m20261219_000072_web_play")
            .expect("web play migration is present");
        for said in [
            "CREATE TABLE central_identity.play_codes",
            "CREATE TABLE central_identity.play_sessions",
            "digest bytea PRIMARY KEY CHECK (octet_length(digest) = 32)",
            "interval '60 seconds'",
            "interval '12 hours'",
            "UNIQUE (account_id, gateway_id)",
            "AFTER DELETE ON central_identity.play_sessions\n    FOR EACH ROW EXECUTE FUNCTION central_identity.revoke_sid()",
            "AFTER UPDATE OF credential, credential_revision ON central_identity.accounts",
            "BEFORE DELETE ON central_identity.accounts",
            "AFTER UPDATE OF enabled ON central_identity.gateway_approvals",
            "REVOKE ALL ON central_identity.play_codes, central_identity.play_sessions FROM PUBLIC",
            "REVOKE ALL ON FUNCTION central_identity.end_account_play() FROM PUBLIC",
            "REVOKE ALL ON FUNCTION central_identity.end_gateway_play() FROM PUBLIC",
        ] {
            assert!(m.sql.contains(said), "{said}");
        }
        let statements = m
            .sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(statements.matches("CREATE FUNCTION").count(), 2);
        assert_eq!(
            statements
                .matches("LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog")
                .count(),
            2,
            "both run as their owner, under a fixed search path"
        );
        assert_eq!(statements.matches("CREATE TRIGGER").count(), 4);
        for absent in [
            "GRANT",
            "ALTER",
            "DROP",
            "INSERT",
            "UPDATE central",
            "verifier",
        ] {
            assert!(!statements.contains(absent), "{absent}");
        }
    }
}
