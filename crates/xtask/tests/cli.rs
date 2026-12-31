//! The command line takes exactly the tasks and flags the scripts had.
#![forbid(unsafe_code)]

use xtask::cli::{PostgresScope, Task, USAGE, parse};

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn advent_fixture_is_an_explicit_development_scope() {
    assert_eq!(
        parse(&args("postgres --advent-only")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::Advent,
        })
    );
    assert!(parse(&args("postgres --advent-only --store-only")).is_err());
}

#[test]
fn prebuilt_fixtures_run_the_complete_suite_only() {
    assert_eq!(
        parse(&args("postgres --prebuilt")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::Prebuilt,
        })
    );
    assert_eq!(
        parse(&args("deploy-test --prebuilt")),
        Ok(Task::DeployPrebuilt)
    );
    for command in [
        "deploy-test --odd",
        "deploy-test --prebuilt broken",
        "postgres --prebuilt --store-only",
    ] {
        assert!(parse(&args(command)).is_err());
    }
}

#[test]
fn every_task_and_flag_parses() {
    assert_eq!(parse(&args("gate")), Ok(Task::Gate { client: false }));
    assert_eq!(
        parse(&args("gate --client")),
        Ok(Task::Gate { client: true })
    );
    assert_eq!(parse(&args("crypto-scope")), Ok(Task::CryptoScope));
    assert_eq!(parse(&args("chrono-scope")), Ok(Task::ChronoScope));
    assert_eq!(
        parse(&args("policy")),
        Ok(Task::Policy {
            compiler_probe: false
        })
    );
    assert_eq!(
        parse(&args("policy --compiler-probe")),
        Ok(Task::Policy {
            compiler_probe: true
        })
    );
    assert_eq!(
        parse(&args("postgres --exercise-failure")),
        Ok(Task::Postgres {
            exercise_failure: true,
            scope: PostgresScope::All,
        })
    );
    assert_eq!(
        parse(&args("postgres --tower-only")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::Tower,
        })
    );
    assert_eq!(
        parse(&args("postgres --web-play-only")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::WebPlay,
        })
    );
    assert_eq!(
        parse(&args("postgres --store-only")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::Store,
        })
    );
    assert_eq!(
        parse(&args("postgres --tower-access-only")),
        Ok(Task::Postgres {
            exercise_failure: false,
            scope: PostgresScope::TowerAccess,
        })
    );
    assert_eq!(
        parse(&args("smoke")),
        Ok(Task::Smoke {
            exercise_failure: false
        })
    );
    assert_eq!(
        parse(&args("docs check --kind link")),
        Ok(Task::Docs {
            args: args("check --kind link")
        })
    );
    assert_eq!(parse(&args("secrets")), Ok(Task::Secrets));
    assert_eq!(parse(&args("wasm")), Ok(Task::Wasm { check: false }));
    assert_eq!(parse(&args("wasm --check")), Ok(Task::Wasm { check: true }));
    assert_eq!(parse(&args("dev-site")), Ok(Task::DevSite));
}

#[test]
fn anything_else_is_the_usage() {
    for line in [
        "",
        "deploy",
        "gate --compiler-probe",
        "gate --client --client",
        "gate --clients",
        "crypto-scope --skip",
        "chrono-scope --skip",
        "policy --exercise-failure",
        "smoke --exercise-failure extra",
        "wasm --exercise-failure",
        "wasm --check --check",
    ] {
        assert_eq!(
            parse(&args(line)).map_err(|f| f.message().to_owned()),
            Err(USAGE.to_owned()),
            "{line}"
        );
    }
}
