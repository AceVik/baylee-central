# Operations and development

[Documentation](../README.md)

**What this is.** Where to start a local run, verify a change or operate the service. **For** developers and operators.

**In short.** Use isolated data for development. Follow the runbook for administration, provisioning and release.

[Operator runbook](../operations.md) · [Administration](../administration.md) · [Documentation check](../docs-check.md)

## Work locally

- [Running Central locally](dev-mode.md) — The development command binds to loopback. Account tests use an isolated database and the usual authorization checks.
- [Development tasks](xtask.md) — Run `cargo xtask docs check` for links and `cargo xtask gate` for the workspace. The database and smoke tests are separate commands.
- [Working on the database](database-development.md) — Use the restricted role for service calls and apply versioned migrations separately.

## Store data and build a release

- [PostgreSQL and identifiers](postgresql.md) — Central uses PostgreSQL 18 or newer. The database creates UUIDv7 identifiers. A separate secret authorizes a request.
- [The migration runner and schema changes](migrations.md) — The runner applies named SQL files in order. Each change includes the access its caller needs.
- [Building and trying a release](release.md) — Use a measured profile to build the package and try the installer on a throwaway server.

## Handle reports and notices

- [Telegram for administrators](telegram.md) — Configure a bot, choose events, check who receives them and withdraw consent.

- [Filing and reviewing reports](reports.md) — The service takes reports and their attachments separately and limits who can read each part.
- [Access to the report API](report-tokens.md) — An administrator gives a tool only the report operations it needs.
