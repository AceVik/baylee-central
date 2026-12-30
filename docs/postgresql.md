# PostgreSQL and identifier policy

Owner decision, 2026-10-19: PostgreSQL **18 or newer** is the transactional
database. PostgreSQL 18 is the minimum compatibility target; later stable major
versions require the same migration and integration suite before support is
claimed. Pin the deployment to a reviewed minor release and container digest,
with regular security updates. No SQLite substitution in integration tests.

Migration 30 adds scoped identity tokens for the separate Tower service, with
two database-constrained slots per native session and deletion cascading from
that session. It adds no gameplay tables. See [Tower access](tower-access.md)
for expiry, grants, refresh serialization and focused integration evidence.

Migration 31 adds only the separate Tower accomplishment issuer registry,
immutable receipts, per-run receipt head and permanent cosmetic totals. Runtime
cannot provision/re-enable an issuer or change its credential; the exact grants
in `ops/grants.sql` are checked at startup. New Central IDs use DEFAULT UUIDv7
and RETURNING; remote run/event UUIDs are explicit external references. Apply
forward through the existing operator migration command, then apply the updated
grants before starting the new service. There is no destructive down migration;
failed migrations roll back and recovery after committed data requires a forward
fix or a reviewed backup restore. See [the Tower boundary](tower-echoes.md).

Migration 000064 adds three private MCP grant slots per browser session.
Session replacement and deletion cascade, and an ordinary cookie refresh updates
the session reference. The runtime can select, insert, update and delete in the
dedicated table. The retention sweep removes expired grants. See [private
account access](mcp.md#private-account-access).

Migration 000074 records a placement credit (0 through 10) per ranked deck
rating and an optional placement root within the same account and format.
Existing versions retain their counters and start as independent roots.
The badge trigger observes credit only on the deck track. No new grants
are needed. Apply forward before switching services and keep backup and
migration receipts. Old services cannot interpret newly credited rows.

Migration 000075 adds `ranked_deck_deductions`, the edit deduction a deck
version still owes (without a row it owes nothing, as every existing version
does). It is a table and not a column of `ranked_deck_versions`, because
the service before it refuses to start with a right it does not know on a
table it does; so the way back stays open. Apply the grants again before
starting the service.
It also creates `ranked_deck_lifts`, what each deck was before the one-time
[deck lift](operations.md#the-deck-lift). Only the migrator login writes it;
the service reads it for the owner's export. It is deleted with the account.

Migration 000079 adds `ranked_deck_lines`: which deck a list is a variant
of, and what a deck's variants have lost
([ranked play](ranked.md#what-variants-lose)). It also adds
`ranked_deck_uncounted`, the games that counted nothing for a deck, which the
badge trigger now leaves out of its placement. Existing versions get no row
and nothing about them changes. Apply the grants again before starting the
service. The service before it settles without the tables, before the grants and
after them. Nothing is settled between this migration and the start of its
service, and after a rollback the [deck lift](operations.md#the-deck-lift) is
not run. Both tables are deleted with the account.

## IDs and client-side encryption

Use native `uuid` columns with `DEFAULT pg_catalog.uuidv7()` and primary/unique
constraints. Fetch the allocated ID with `INSERT ... RETURNING id`; avoid an
extra select, timestamps used as uniqueness substitutes, UUIDv4 defaults and
application-side generation for normal central writes.

PostgreSQL 18 provides UUIDv7 generation without an extension. A version check
at migration/startup must reject PostgreSQL < 18. Validate stored central IDs
with `CHECK (pg_catalog.uuid_extract_version(id) IS NOT DISTINCT FROM 7)`.
A UUID is public metadata, reveals approximate creation time and is neither an
authorization check, an unpredictable token, nor a global event-order guarantee.
Source: https://www.postgresql.org/docs/18/functions-uuid.html

New-account enrollment first allocates an immutable pending account ID in
PostgreSQL, under a bounded single-use registration authorization. The client
uses this ID and its trusted deployment identity in the OPAQUE/vault context.
Only successful enrollment atomically activates that reserved account and stores
its credential and encrypted master-key wrapper. No active account or session
is created merely by reserving a UUID. Pending records expire; rate limits and
quotas prevent unbounded reservations. Never reassign an expired identity.

Local/offline objects may need a client-generated UUIDv7 before any network
access (e.g. an encrypted offline deck). This is an explicit exception, validated
as UUIDv7 on import, collision-checked and bound to the authenticated owner.
Never silently remap an ID already included in authenticated encryption:
reject a conflict, or have the client decrypt/re-encrypt under a new context.
IDs from outside systems stay in separate legacy/external reference fields.

Unknown-account login must not return a fresh random fake account ID on every
attempt while real IDs remain stable: that would defeat enumeration defenses.
The account-discovery/fake-record design needs a separate adversarial test before
login endpoints are exposed. ID allocation does not resolve this protocol gate.

## Transaction and privilege requirements

- The legacy store (schema `central_legacy`, [native login](native-login.md#legacy-login))
  has its own login role, the only one that reads it; the runtime role has
  nothing in it, and the legacy role nothing outside it, both checked at
  startup.
- The runtime role is not a database owner, superuser, migration role or
  BYPASSRLS role. Separate credentials and explicit schema grants for identity,
  personal metadata, directory, intake and migrations; revoke public creation.
- All dynamic values use bound parameters. Object names come from fixed code.
  Do not allow callers to supply schema/search_path/SQL fragments.
- Remote connections require verified TLS and hostname validation. No opportunistic
  plaintext fallback. Loopback-only throwaway fixtures may use an explicit dev
  transport exception with synthetic data.
- A password change commits the new OPAQUE record, the wrapper for the same
  master key, credential revision and revocation state in one transaction.
  Compare-and-swap detects stale writes; bounded retries handle serialization
  conflicts, with an idempotency record for unknown commit outcomes.
- Reset without a usable recovery method preserves the old encrypted vault.
  A new vault requires an explicit client choice and a distinct epoch.
- Explicit foreign keys, ownership constraints and transaction locks protect
  cross-account isolation and last-owner invariants; authorization also occurs
  in the service. Any RLS policy is defense in depth and must be tested under the
  real restricted role, including pool reuse.
- Bound pool size, statement/lock/idle-transaction timeouts, connection lifetime,
  result sizes and pagination. Cancellation must release/rollback the connection
  before reuse. Never log SQL bind values, credentials or private records.
- Migrations use a separate operator command and lock. Application startup never
  silently migrates production. Restore/backup procedures must preserve encrypted
  wrappers, OPAQUE server-key version references and schema compatibility.
  Database backups alone must not contain vault plaintext or client keys.

## Integration gate

SeaORM 2.0.4 is selected; sea-orm-migration 2.0.4 ran the migrations until
18.11.2026 ([below](#the-migration-runner-18112026)). Versioned migrations live
in a separate crate; no entity schema-sync or automatic destructive schema reset
runs in the service. Pending migrations fail readiness; an explicit operator
command applies them under a migration lock and separate DDL credentials.
Every migration needs forward/rollback policy, failure-atomicity and upgrade tests.

The owner accepted the reviewed PostgreSQL/TLS dependency graph after its
inventory and checks. The local adapter, the verified-TLS deployed connector and
versioned migration are implemented (deployed transport: [operations](operations.md));
see database-development.md for executed checks and remaining production gates. Keep the adapter in its own library;
shared policy, crypto and client APIs must not depend on database implementation.

Use disposable PostgreSQL 18+ fixtures with exact owned-container cleanup.
Test database-generated v7 IDs, concurrent uniqueness, rejecting v4/null-version
IDs and unsupported database versions, enrollment rollback, atomic credential
change, idempotent retry, foreign-owner access, role restrictions and cancelled
transactions. Run native clients on Linux, Windows and macOS; Linux-hosted
PostgreSQL in CI may serve that cross-platform adapter suite.

## Challenge identifiers (migration 000028)

Daily/Weekly tasks and attempts have database-generated UUIDv7 primary keys.
Two external references are explicit exceptions: `request_id` is the native or
browser client's UUIDv7 idempotency key, unique per authenticated account;
`game_id` is the official game host's UUIDv7, unique across claimed attempts.
Neither grants access. The first is bound to the session account and cannot
change its challenge; the second is supplied only by the official bridge and
must match every reported result. Repeated claims retain the original game ID.
All three account-owned challenge tables cascade on account deletion. Publications
are immutable: runtime may insert and read, or update `withdrawn` only.
See [challenges](challenges.md) for scoring and transaction boundaries.

## Account chat identifiers

The social tables added by migrations 000019–000021 use account UUID foreign
keys, never public tags as authorization. Chat devices, messages, deliveries,
groups and member records have database UUIDv7 primary keys. A message's separate
`correlation` UUIDv7 is generated by its offline-capable sender before sealing and
is bound by the signed header, checked on ingestion and unique per sender. This is
the explicit offline-client exception above, not a replacement for INSERT RETURNING.
The delivery `seq` identity column is a JavaScript-safe ordering cursor. Recipient
account locks cover allocation through commit; no cross-recipient ordering or
unguessability is claimed. See central-chat.md for migrations and exact grants.

## Gateway activity (migration 000025)

`m20261111_000025_gateway_activity` adds five nullable columns to
`central_identity.gateways`: `activity_players`, `activity_playing`,
`activity_tables` and `activity_games` (`integer`) and `activity_at`
(`timestamptz`), for what a gateway reports with `GatewayPulse`
([gateway registry](gateway-registry.md#activity-and-the-public-figures)).
Three CHECKs hold the shape: all five are set or all five are NULL
(`gateway_activity_whole`), each count is between 0 and 100 000
(`gateway_activity_bounds`, the wire's `GatewayActivity::MOST`), and the
players in a game are at most the players connected
(`gateway_activity_playing`: `activity_playing <= activity_players`). Existing
rows keep every column and start with no activity.

`activity_playing` and its CHECKs were written into this migration on the day
it was made (11.11.2026), not added by a later one: 000025 had run on
throwaway databases only. A database that ran its first form has the
migration recorded and lacks the column, and the service's heartbeat and its
read of the figures fail on it; such a database is made anew, not repaired.

- **Grants.** None are added. The runtime's table-level `UPDATE` on `gateways`
  covers the new columns, and the startup check's list is unchanged.
- **Writes.** Only the heartbeat's own `UPDATE` touches them, in the statement
  that sets `last_seen` under the five-second condition: a pulse sets the
  four counts and the time, a plain heartbeat sets all five to NULL. No
  other statement of the service writes them.
- **Reads.** `PublicFigures` reads one page of at most 100 rows by primary
  key, joined to enabled approvals, with `last_seen` and `activity_at` inside
  90 seconds. There is deliberately no index on the new columns: every pulse
  writes `activity_at`, and an index over it would take the in-place (HOT)
  update from each of them. The read walks the table as the directory's
  does; rows that are pending or silent are passed over, so a table with
  very many of them makes both reads slower in the same way (an account
  registers at most eight gateways).
- **The account count.** `count(*)` over `accounts` with `credential IS NOT
  NULL` is one scan of that table. The service runs it once in 60 seconds
  and keeps the number in memory: when the minute is over, the one request
  that notices counts and the others answer the earlier number meanwhile.
  Only before a service's first count has returned does every request
  count, bounded by the public budget. No table or column holds the number.
- **Earlier binaries.** The previous release's heartbeat names none of the new
  columns and runs unchanged over the migrated table (its statement is in the
  upgrade fixture). It leaves a stored activity as it is, which matters only
  if the two releases beat for one gateway in turn; the 90 seconds bound it.
- **Number.** 000024 was left free: the session-token line of work had its
  own migration with the number 000023 beside this line's
  `open_registration`. When the two were combined (13.11.2026) it took
  000024, before this one; neither line's 000023 had been deployed. The
  order that counts is the list in `central-migration/src/lib.rs`; this
  migration depends only on the `gateways` table of 000004 and 000009.

## Report levels, a bearer's owner and an inbox's room (12.11.2026)

Three reads were added and no migration: each reads tables the runtime role
read before, so `ops/grants.sql` and the startup check are unchanged. The
number 000027, kept for this work at first, was not needed here; the profile
pictures took it ([below](#profile-pictures-migration-000027)).

- **Report levels** ([reports](reports.md#what-the-reports-may-take-12112026)).
  `file_report` weighs before it inserts. In its transaction it first takes
  `pg_try_advisory_xact_lock(1862384219, 2)`: the migrations' first key with
  a second key of its own (theirs is 1), so the two never meet. It does not
  wait: if another filing holds the lock, the answer is `Busy`, and the
  lock ends with the transaction. Then one aggregate sums what the gateway
  holds and what all hold: for each row of `reports`, 65,536 bytes and the
  size it announced for each part that is stored or still awaited
  (`report_parts`, grouped by report). No index serves it and no counter
  is kept: it reads every report row there is, so its cost grows with the
  reports kept (up to three years of them). The parts' bytes are not read.
  A counter kept by triggers would need a migration and was not built.
  `ops/report-levels.sql` is the same sum for an operator, by gateway.
- **A bearer's owner** ([native login](native-login.md#a-bearer-nobody-issued)).
  `bearer_owner` is one statement of three lookups by a unique digest each
  (`gateways.credential_digest`, `gateways.heartbeat_digest`,
  `gateway_tokens.digest`), asked when an answer first vouches for a
  bearer. It answers nothing for a session and for the official gateway.
- **An inbox's room** ([chat](central-chat.md#full-inboxes-and-one-senders-share-12112026)).
  A send counts, for each recipient device, its deliveries and how many of
  them are the sender's: `chat_deliveries` by `(device, message_id)`,
  joined to `chat_messages`, of which one sender has at most 5,000
  (`(sender, correlation)`). Before, it counted the deliveries only. The
  count still reads every delivery of every recipient device, 5,000 each
  at the most. The plan was not looked at under load.


## Profile pictures (migration 000027)

[Profile pictures](profile-pictures.md) add four tables to
`central_identity`, each hanging on the account's row and gone with it;
the previous binary names none of them, so it runs unchanged over the
migration. (The report-levels work kept 000027 at first and needed no
migration; this work takes it, after 000026.)
- **`pictures`**: one row per account: a 16-byte random `key`, unique and
  new at every upload; the still's `avif` (32 B to 160 KiB) and `png`
  (67 B to 320 KiB); an optional `sequence` (32 B to 512 KiB) for a picture
  that moves; `sha256`, the digest of the PNG master followed by the
  sequence, computed by the service; `side` (256); `set_at`. The three
  files are stored out of line (`STORAGE EXTERNAL`).
- **`picture_reports`**: `uuidv7()` ids, the reported digest, the reporter
  (set to NULL when that account is deleted), a reason from the closed
  list, an optional note of at most 1,000 characters, the state and its
  decision; one open report per reporter and picture.
- **`picture_notices`**: the last removal's reason and note, and a block
  until a time or until lifted.
- **`picture_budgets`**: the hour's and the day's upload counts.

The runtime may `SELECT`, `INSERT` and `DELETE` pictures and update only
`key`, `avif`, `png`, `sequence`, `sha256`, `side` and `set_at` (never the
account); it files and decides reports by column but never deletes one;
the operator's sweep deletes decided reports a year after their decision
(`ops/grants.sql`, checked at startup). The upgrade fixture runs 000027
over 000026 with its bounds, the sequence's among them, and the cascade.

## An account's e-mail address (migration 000026)

`m20261112_000026_email` adds two tables in `central_identity`, for an
account's optional address ([e-mail](email.md)). Nothing else in the schema
knows an address. Both tables have the account's id as primary key and
`REFERENCES accounts(id) ON DELETE CASCADE`, so an account has at most one
row in each and both go with it. The `accounts` table is not changed.

`account_emails` holds the address an account confirmed:

- `address` (`text`): 5 to 254 bytes of printable ASCII around one `@`.
  The CHECK is looser than the wire's rule (`central_api::email::address`),
  which the service applies before a row is written; it keeps out what is
  no address at all. There is **no unique constraint**: two accounts may
  hold the same address.
- `lang` (`text`): the language tag the confirming code was asked in, which
  a later notice to the address is written in.
- `confirmed_at` (`timestamptz`), from `clock_timestamp()`.
- `reset_digest` (`bytea`, 32 bytes or NULL): the digest of the reset code
  Central last mailed for the account.
- `reset_mailed` (`timestamptz[]`, at most 3): when it mailed the last
  ones.

`account_email_pending` holds an address that waits for its code: `address`
and `lang` as above, `code_digest` (`bytea`, 32 bytes;
`MailCode::digest`, SHA-256 over a label, the account's id and the code),
`expires_at`, and `tries` (`smallint`, 0 to 4): the fifth wrong code deletes
the row. An index on `expires_at` serves the sweep. No code is stored, only
digests.

- **Whose reset code.** The reset code stays where migration 000013 put
  it, in `accounts.reset_digest` and `reset_expires`, and the statements
  that use, clear and sweep it are unchanged. A code on the account's row
  was mailed exactly when `account_emails.reset_digest` holds the same
  digest. Every other code is an administrator's. The statement that makes
  a mailed code requires that the account's row holds no code, an expired
  one or a mailed one; so it never replaces an administrator's code that
  lasts. An administrator's new code replaces the digest on the account's
  row and not the one beside the address, and is an administrator's by the
  same rule.
- **How often.** The same statement requires that no time in
  `reset_mailed` is younger than 10 minutes and fewer than 3 are younger
  than 24 hours. A code that is made appends the time and drops those older
  than 24 hours. The times are kept when the mail was not taken, and when
  the address is replaced; they end with a removed address.
- **Locks.** Every write of an account's address, and the making of a
  mailed code, first locks the account's row (`FOR UPDATE`). A mailed code
  also locks the administrators' rows as `set_admin` does, so no account
  becomes an administrator while a code is made for it.
- **Time.** Expiry is compared with `clock_timestamp()` in the statement
  that reads the row. A row past its end counts as absent everywhere.
- **Confirming** is one transaction: the waiting row is deleted, the
  address row written, a mailed reset code that went to the old address
  cleared from both rows. A wrong code's count is committed, not rolled
  back with the refusal.
- **Grants.** `SELECT, INSERT, UPDATE, DELETE` on both tables for the
  runtime role (`ops/grants.sql`). The startup check's list has 37 entries
  with them.
- **The sweep** (`--sweep-stdin`, the migrator login) deletes waiting rows
  past their end, clears a `reset_digest` whose code is no longer on the
  account's row, and drops times older than 24 hours.
- **Earlier binaries.** The previous release names neither table. Its
  reset statements run unchanged over the migrated schema (they are in the
  upgrade fixture): it makes, redeems and sweeps an administrator's code,
  and it would replace a mailed code like any other, since it does not
  know one. Its account deletion removes both rows by the cascade.
- **No way back.** The migration has no `down`, as its siblings have none.

## Donations (migration 000032)

What a donation leaves behind ([operations](operations.md#donations)):
`central_identity.donations` holds GitHub Sponsors' one-time sponsorships and
refunds and Ko-fi's payments, each with a server-generated UUIDv7, its
platform and kind, the amount in hundredths of its currency, the currency,
the euro value at the rate held when it came (NULL without one), Central's
time of arrival and a 32-byte SHA-256 digest of the platform's transaction
id. Nothing names the giver.

- **Once per transaction.** `UNIQUE (platform, reference)`; the service
  inserts with `ON CONFLICT DO NOTHING`, so concurrent deliveries of one
  payment leave one row and the later ones are answered as the first.
- **Checks in the table, not only in the service.** Platform and kind are
  closed lists; a regular payment is Ko-fi's and a refund GitHub's; an
  amount is 1 to 99 999 999 999 hundredths; a currency is three capital
  letters (`COLLATE "C"`); a euro value is at most 10 000 000 cents; the
  digest is 32 bytes; the id is a v7 UUID.
- **Grants.** The runtime has `SELECT, INSERT` and `UPDATE (euro_cents)` on
  `donations` and `SELECT` on `donation_sums` and `donation_count`; the
  startup check (`grants.rs`, now 61 tables) refuses a role with more or
  less. Its one update converts a row that came without a rate, guarded by
  `euro_cents IS NULL`, the currency and seven days.
- **Retention.** 40 days, then the operator's sweep, in its one
  transaction, adds what was given once and what went back to
  `donation_sums` and deletes the rows (a data-modifying CTE: the rows
  deleted are the rows added). A row older than 40 days cannot come back:
  GitHub's activities are read again for 30 days only, and Ko-fi delivers a
  payment when it is made.
- **Reads.** The public figures read two sums once a minute (Ko-fi's
  payments in the last 31 days by `received_at`, which is indexed, and what
  was given once over the rows and the sums), never per request.
- **The day the count began** is the one row of `donation_count`, written
  by the migration in UTC; the runtime cannot change it.

## A status choice (migration 000033)

How an account chose to be shown to its friends ([push socket](push-socket.md#status)):
`central_identity.accounts.presence`, `text NOT NULL DEFAULT 'online'` with
`CHECK (presence IN ('online', 'afk', 'offline'))`.

- **Only the choice.** Whether an account is online, since when, and what
  its client says it is doing stay in the service's memory while a push
  socket stands; no column, table or log holds them.
- **Read and written.** A session's status (and so every dial) reads it;
  `SetPresence` writes it with one `UPDATE … RETURNING` that names the account
  through its standing session. The runtime's existing `UPDATE` on `accounts`
  covers it; the grants check is unchanged. `Request::Presence` reads it
  with the session's status. The account's export does not carry it
  (`docs/account-deletion.md`: released clients decode the export strictly);
  the website's download adds it.
- **Additive.** A default and no rewrite of the table's rows (PostgreSQL 11
  and later store a constant default in the catalogue), so the previous
  binary, which never names the column, starts and serves on the migrated
  schema; the installer's way back starts it without migrating. Its own
  migration run, though, refuses a history that names 000033 (the runner
  accepts only its list's beginning).
- **The way back, entirely,** by hand with the previous binary in place, both
  statements together (the migration names them; the store test's replay runs
  them and migrates again):
  `ALTER TABLE central_identity.accounts DROP COLUMN presence;` and
  `DELETE FROM public.seaql_migrations WHERE version = 'm20261119_000033_presence';`.
  The column dropped alone leaves a history the new binary trusts, and it
  would not add the column again. Production runs the migration only through
  its own gate.

## The migration runner, 18.11.2026

`sea-orm-migration` 2.0.4 depends on SeaORM with all its default features,
which brought `chrono` (RUSTSEC-2026-0543, unmaintained), `rust_decimal`,
`bigdecimal`, `borsh`, `ouroboros` and others into the service, and no
newer release existed. `central-migration` now runs the migrations itself
on plain SeaORM:

- **The list.** `MIGRATIONS` in `crates/central-migration/src/lib.rs`, one
  SQL file each, named as before (`m20261019_000003_ticket_purpose`, whose
  SQL was inline, has a file of the same statements now). The order is the
  names' order, which the history is read in; a test holds both.
- **The history.** `public.seaql_migrations`, created if absent with the
  DDL `sea-orm-migration` 2.0.4 used (`version varchar NOT NULL PRIMARY
  KEY, applied_at bigint NOT NULL`, read from it on 18.11.2026), always
  qualified with `public`. A database it migrated carries on without a
  change: its 31 names are the list's beginning.
- **Stricter than before.** The recorded names must be exactly the list's
  beginning; SeaORM accepted any subset. An unknown name, a gap or another
  order refuses the whole run before any DDL.
- **Unchanged.** One outer transaction, the advisory lock, the
  transaction-local `search_path = public, pg_temp`, the timeouts, the
  PostgreSQL 18 gate and the refusal of a missing or inaccessible `public`.
  `applied_at` is the server's clock in Unix seconds (SeaORM took the
  client's).

With SeaORM's `with-time` in place of `with-chrono` (two timestamps in
`central-postgres`), no crate of the workspace builds `chrono`. It stays in
`Cargo.lock` only because SeaORM names `sea-orm-arrow` as an optional
dependency, which no build here turns on.

## The assistant's settings (migration 000059)

One row, `central_identity.assistant_settings`, that an administrator edits
on the website ([the assistant](assistant.md) §8): on or off, the kind of
API, the base URL, the model, the name players see, each tier's switch,
effort, token cap and time, the budgets, and the provider's key sealed
([the crypto protocol](crypto-protocol.md#sealed-settings)) with the host it
is bound to and when it was set.

- **One row.** `singleton boolean PRIMARY KEY CHECK (singleton)`, inserted
  by the migration, off. Every range of §8 is a `CHECK` again; a key is only
  whole (seal, host and time are all set or all null), its seal 61 to 296
  bytes; the row is never on without a key, nor on with no tier offered.
- **Written** by `set_assistant_settings` in one transaction: the acting
  administrator's fresh sign-in, the row `FOR UPDATE`, one `UPDATE …
  RETURNING revision` that raises `revision` and sets `changed_at` with
  `clock_timestamp()`, and the audit event. The key's time moves only when a
  new seal is stored. Reads take the row as it is.
- **Grants.** `SELECT` and `UPDATE` on every column but `singleton` for the
  runtime role (`ops/grants.sql`); no `INSERT`, `DELETE` or `TRUNCATE`.
  PUBLIC holds nothing. The startup check's list holds it.
- **Earlier binaries** do not name the table and start on the migrated
  schema; the installer's way back starts one without migrating. Its own
  migration run refuses a history that names 000059.
- **The way back, entirely,** by hand with the previous binary in place,
  both statements together (the store test's replay runs the first and
  migrates again): `DROP TABLE central_identity.assistant_settings;` and
  `DELETE FROM public.seaql_migrations WHERE version = 'm20261202_000059_assistant_settings';`.
  The stored key goes with the table; the provider keeps it until it is
  revoked there.

## Local model servers for the assistant (migration 000060)

`m20261204_000060_assistant_local_servers` (owner, 4.12.2026; [the
assistant](assistant.md) §8, "Local model servers" and "The key is
optional") changes two CHECKs of `central_identity.assistant_settings` in one
`ALTER TABLE`: `assistant_settings_base_url_check` is dropped and added again
so that `base_url` may begin with `http://` as well as `https://`, at the same
12 to 200 characters; and `assistant_on_needs_key` is dropped, so the row may
be on without a key. A key is still only ever whole
(`assistant_key_whole`), and on still needs a tier
(`assistant_on_needs_tier`). No row, column, default or grant changes, so the
saved settings and the sealed key stay. The service holds the URL's whole
shape (`http://` only to a loopback, private or VPN address) and where it
resolves; the CHECK, as before, only its scheme.

- **Earlier binaries** start on the migrated schema. One that finds a local
  URL, or no key, in the row offers nothing until an `https://` provider with
  a key is saved. Its own migration run refuses a history that names 000060.
- **The way back, entirely,** with the previous binary in place and the row's
  base URL `https://` again, with a key or off: `ALTER TABLE
  central_identity.assistant_settings DROP CONSTRAINT
  assistant_settings_base_url_check, ADD CONSTRAINT
  assistant_settings_base_url_check CHECK (base_url LIKE 'https://%' AND
  char_length(base_url) BETWEEN 12 AND 200), ADD CONSTRAINT
  assistant_on_needs_key CHECK (NOT enabled OR key_sealed IS NOT NULL);` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261204_000060_assistant_local_servers';`.

## Anthropic for the assistant (migration 000062)

`m20261204_000062_assistant_anthropic` (owner, 4.12.2026; [the
assistant](assistant.md) §2, §8) replaces one CHECK of
`central_identity.assistant_settings` in one `ALTER TABLE`:
`assistant_settings_api_check` is dropped and added again so that `api` may
be `anthropic` beside `deep_seek`, `gemini`, `open_ai` and `compatible`. No
row, column, default or grant changes, so the saved settings and the sealed
key stay.

- **Earlier binaries** start on the migrated schema while the row holds
  another kind. One that finds `anthropic` in the row cannot read it: the
  assistant offers nothing and the page cannot load the settings until the
  kind is set back. Its own migration run refuses a history that names
  000062.
- **The way back, entirely,** with the previous binary in place:
  `UPDATE central_identity.assistant_settings SET api = 'compatible',
  enabled = false WHERE api = 'anthropic';`, `ALTER TABLE
  central_identity.assistant_settings DROP CONSTRAINT
  assistant_settings_api_check, ADD CONSTRAINT assistant_settings_api_check
  CHECK (api IN ('deep_seek', 'gemini', 'open_ai', 'compatible'));` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261204_000062_assistant_anthropic';`.

## Wider limits for the assistant (migration 000063)

`m20261204_000063_assistant_wider_limits` (owner, 4.12.2026; [the
assistant](assistant.md) §5) widens the range CHECKs of
`central_identity.assistant_settings`, and nothing else: a tier's tokens
256 to 131,072 (were 32,768) and seconds 5 to 1,024 (were 120), an
account's requests a UTC day 0 to 16,384 (were 500), the running requests
1 to 128 (were 32) and everyone's requests a UTC day 0 to 1,048,576 (were
100,000). One `ALTER TABLE` drops the nine CHECKs and adds them again under
their names; no row, column, type, default or grant changes (`smallint`
and `integer` hold every new top), so the saved settings and the sealed
key stay.

- **Earlier binaries** start on the migrated schema and read a row within
  the old ranges as before. One that finds a number above its own range
  takes the row for no configuration it offers (its `Settings::check`
  refuses it) until the number is lowered; its own migration run refuses a
  history that names 000063.
- **The way back, entirely,** with the previous binary in place and every
  number within the old ranges again: the same `ALTER TABLE` with the old
  tops (`BETWEEN 256 AND 32768` for the three `*_tokens`, `BETWEEN 5 AND
  120` for the three `*_secs`, `BETWEEN 0 AND 500` for
  `daily_per_account`, `BETWEEN 1 AND 32` for `running`, `BETWEEN 0 AND
  100000` for `daily_all`), which fails while a row holds a wider number,
  and `DELETE FROM public.seaql_migrations WHERE version =
  'm20261204_000063_assistant_wider_limits';`.

## The administration's activity counts (migration 000069)

`m20261218_000069_admin_activity` (owner, 18.12.2026; [administration](administration.md#statistics-18-december-2026))
adds two tables of counts that the operator's daily sweep writes:
`activity_days (day date PRIMARY KEY, daily, weekly)`, with `weekly >=
daily >= 0`, and `activity_weeks (cohort, week, accounts)`, both Mondays,
`week >= cohort`, primary key `(cohort, week)`. No account, id or name. No
existing table, row, column or grant changes. The runtime gets `SELECT` on
both and nothing else (`ops/grants.sql`); its startup check refuses any
other right on them.

- **Earlier binaries** run unchanged over the migrated schema (they never
  name the tables); their own migration run refuses a history that names
  000069. The earlier binary's sweep leaves the tables alone.
- **The way back, entirely,** with the previous binary in place:
  `DROP TABLE central_identity.activity_weeks, central_identity.activity_days;`
  and `DELETE FROM public.seaql_migrations WHERE version =
  'm20261218_000069_admin_activity';`.

## The country counts (migration 000070)

`m20261218_000070_country_counts` (owner, 18.12.2026; [administration](administration.md#countries-18-december-2026))
adds `country_counts (month, country, event, count)`: the month's first
day, two capital letters (`ZZ` unknown), `registration` or `sign_in`, and a
count of at least one, the first three its primary key. No address, no
account. The runtime holds `SELECT`, `INSERT` of the four columns and
`UPDATE (count)`: it adds a month's row and raises its count, and changes
or deletes nothing else (`ops/grants.sql`, checked at startup). The
operator's sweep deletes the months before the last 25.

- **Earlier binaries** never name the table and run unchanged over it.
- **The way back, entirely,** with the previous binary in place:
  `DROP TABLE central_identity.country_counts;` and `DELETE FROM
  public.seaql_migrations WHERE version = 'm20261218_000070_country_counts';`.

## Titles at a ranked table (migration 000071)

`m20261219_000071_ranked_table_titles` adds `ranked_table_titles (match_id,
seat, title)`: what a seat of a live match calls its deck for the opponent
([ranked](ranked.md#a-deck-at-the-table)). `seat` is 0 or 1 and with the match
the primary key; a title has 1 to 128 bytes, no control character and no
leading or trailing space (the service also refuses invisible direction
marks). The rows go with their match and so with either account. The trigger
`retire_ranked_titles` on `ranked_matches` deletes them in the update that
leaves `reserved` and `playing`. It runs with its owner's rights, so a service
that holds none on the table clears them too. While the operator's switch is
off the table stays empty ([operations](operations.md#ranked-deck-titles-and-records)).

The runtime holds `SELECT` and `INSERT` and nothing else (`ops/grants.sql`,
checked at startup): it cannot change a title or remove one. No existing
table, row, column or grant changes. The migration takes a brief lock on
`ranked_matches` for the foreign key and the trigger and reads none of its
rows.

- **Earlier binaries** never name the table and run unchanged over it, with
  the old grants or the new ones; their own migration run refuses a history
  that names 000071.
- **The way back, entirely,** with the previous binary in place:
  `DROP TRIGGER retire_ranked_titles ON central_identity.ranked_matches;`,
  `DROP FUNCTION central_identity.retire_ranked_titles();`,
  `DROP TABLE central_identity.ranked_table_titles;` and `DELETE FROM
  public.seaql_migrations WHERE version =
  'm20261219_000071_ranked_table_titles';`.

### The previous release's role check

A failed start makes the installer put the previous binary back, over the
migrations and grants the new one brought. That binary checks at its start
that the runtime role holds exactly the rights it knows on the tables it knows
(`REQUIRED_GRANTS`). A new table passes it by; one new column grant on an
existing table stops it, and Central stays down. The store suite therefore
runs the check of the release in production, frozen word for word in
`crates/central-postgres/tests/support/previous_release_grants.sql`, over this
tree's migrations and grants. After a release, replace the file with that
release's check and name its commit there. A migration that cannot keep it
passing needs a way back of its own in [operations](operations.md).

## A browser's sign-in at a gateway (migration 000072)

`m20261219_000072_web_play` ([web accounts](web-accounts.md#signing-in-at-a-gateway-from-the-browser))
adds two tables and the triggers that empty them:

- `play_codes`: the digest of a code, the account and website session that approved
  it, the gateway and origin it is for, the page's challenge and the password proof.
  60 seconds at most, by a check; the rows go with the website session.
- `play_sessions`: a `sid` at one gateway, unique for an account and gateway, with the
  website session it was started from (`ON DELETE SET NULL`; a sign-out ends it by a
  statement first), its 30 minutes and, by a check, at most 12 hours from the password
  proof. `id` is what the account page names; the `sid` is shown to nobody but the
  gateway.
- `play_session_revoked` numbers every deleted row in the gateway's revocation stream,
  with the function of migration 000024. `account_credential_ends_play`,
  `account_deletion_ends_play` and `disabled_gateway_ends_play` delete an account's or a
  gateway's rows. They run as their owner and lock in the one order every path takes:
  the account, its sessions, the streams by origin, then the rows.

The runtime holds `SELECT`, `INSERT` and `DELETE` on both and `UPDATE (expires_at,
website_session)` on `play_sessions` (`ops/grants.sql`, checked at startup). No
existing table, column or right changes.

- **On live data:** two empty tables and triggers; nothing is rewritten. Adding the
  triggers takes a short exclusive lock on `accounts` and `gateway_approvals`, under
  the migration runner's lock timeout.
- **Earlier binaries** start and serve over it: they never name the tables, hold no
  right on them, and the triggers still end play sessions when such a binary changes a
  password, deletes an account or disables a gateway. They refuse every renewal, so a
  browser's game ends within ten minutes ([operations](operations.md#the-browsers-sign-in-at-a-gateway)).
  Their own migration run refuses a history that names 000072.
- **The way back, entirely,** with the previous binary in place: `DROP TRIGGER
  account_credential_ends_play ON central_identity.accounts; DROP TRIGGER
  account_deletion_ends_play ON central_identity.accounts; DROP TRIGGER
  disabled_gateway_ends_play ON central_identity.gateway_approvals; DROP TABLE
  central_identity.play_codes, central_identity.play_sessions; DROP FUNCTION
  central_identity.end_account_play(); DROP FUNCTION
  central_identity.end_gateway_play();` and `DELETE FROM public.seaql_migrations
  WHERE version = 'm20261219_000072_web_play';`. Every browser's game ends with it, as
  above.
- **A backup** must leave both tables' rows out, as it leaves out `sessions`: they
  point at website sessions, which no backup holds
  ([operations](operations.md#the-browsers-sign-in-at-a-gateway)).

## An AI at once (migration 000081)

`m20261225_000081_fill_in_at_once` (owner, 25.12.2026;
[AI players](ai-players.md#3-fill-in)) changes one column of the one-row table
`ai_settings`: `fill_in_after`, the seconds a search waits before an AI may fill
it, may be 0 (0 to 600, before 30 to 600), and 0 is its default. A row that
still holds the old default 60 becomes 0; any other wait stays. No table or
right changes.

- **On live data:** one short exclusive lock on `ai_settings`, under the
  migration runner's lock timeout. A search that is filled at that moment is
  finished first.
- **Earlier binaries** start over it (their role check is unchanged), read 0
  and seat an AI at once. They refuse to write settings that hold it, and that
  includes "Stop every AI" and a plan of the operator that leaves the wait out.
  After a fallback to one, save a wait of 30 seconds or more first, on the page
  or in the operator's plan; then every setting works as before. Switching
  a single AI off needs no such step.
- **The way back, entirely,** with the previous binary in place: `UPDATE
  central_identity.ai_settings SET fill_in_after = 60 WHERE fill_in_after < 30;`,
  `ALTER TABLE central_identity.ai_settings DROP CONSTRAINT
  ai_settings_fill_in_after_check, ADD CONSTRAINT ai_settings_fill_in_after_check
  CHECK (fill_in_after BETWEEN 30 AND 600), ALTER COLUMN fill_in_after SET DEFAULT
  60;` and `DELETE FROM public.seaql_migrations WHERE version =
  'm20261225_000081_fill_in_at_once';`.

## The administration's sums (migration 000082)

`m20261226_000082_administration_sums` (owner, 26.12.2026;
[administration](administration.md#from-the-game-client-25-december-2026)) adds
two tables with what those sums cannot find again later. `ranked_waits (match_id,
waited_a, waited_b)` is how many seconds each person's search had waited when the
match was made, null for an AI player. It is written with the match, never changed
and deleted with it; a match from before has no row. `chat_days (day, answer,
messages)` counts a day's chat messages by what the sender was answered, `sent` or
an error's word: no account and nothing of a message. The runtime holds `SELECT`
and `INSERT` on both and `UPDATE (messages)` on the second (`ops/grants.sql`,
checked at startup). No table, row or right that was there changes: the waits are
no columns of `ranked_matches`, because the right to write them would stop [the
previous release](#the-previous-releases-role-check).

- **On live data:** a brief lock on `ranked_matches` for the foreign key.
- **Earlier binaries** never name the tables and run unchanged over them, with the
  old grants or the new ones; the matches they make have no wait.
- **The way back, entirely,** with the previous binary in place:
  `DROP TABLE central_identity.ranked_waits, central_identity.chat_days;` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261226_000082_administration_sums';`.

## The pause while an update waits (migration 000083)

`m20261228_000083_ranked_pause` ([ranked play](ranked.md#while-an-update-waits),
[operations](operations.md#updates-from-signed-packages)) adds
`ranked_pause (one, paused_until)`, one row or none: until then no ranked match is
made. The installer writes it under the migration login; the runtime holds `SELECT`
(`ops/grants.sql`, checked at startup). It is read where a host is chosen for a new
match, and again once that host is locked. The installer takes `ranked_hosts` in
`EXCLUSIVE` mode for its write, which waits for every match being made, so the
number of matches it reads afterwards is final.

- **On live data:** no lock on a table that was there.
- **Earlier binaries** never name the table and run unchanged over it, with the old
  grants or the new ones; they make matches while it stands.
- **The way back, entirely,** with the previous binary in place:
  `DROP TABLE central_identity.ranked_pause;` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261228_000083_ranked_pause';`.

## Baylee's own page (migration 000084)

`m20261229_000084_page_sign_in` ([the page's sign-in](page-sign-in.md)) adds a kind of
session, one column and three tables:

- `sessions.kind` may be `page`. Such a row has no refresh token, always the time of the
  password proof, and an end no renewal moves, at most 24 hours after it by a check; the
  service's own limits are shorter (`central_api::page`). The checks for the other two
  kinds are the same as before.
- `sessions.page_half`: Central's half of what the page keeps in the browser
  ([the page's sign-in](page-sign-in.md#what-the-browser-keeps)), 73 bytes sealed under
  the service's own secret and bound to the session's digest. A page session has one and
  no other session does, by a check. It goes with the row.
- `page_codes`: the digest of a code, the account and website session that approved it,
  the page's origin, public key and challenge, the seal once approved, and the password
  proof. 60 seconds at most, by a check. The rows go with the website session, but for
  one whose approval ended that session itself: it stands without one, approved, and goes
  with the account.
- `socket_tickets`: the digest of a ticket, the page session it goes with, which socket
  it opens and at which origin. 30 seconds at most, by a check.
- `ranked_page_tickets`: which tickets in the ranked queue the page holds. No row means
  the installed client's, as every ticket was before.

`record_bughunter` counts a page session like an installed client's; its owner and rights
stay. The runtime holds `SELECT`, `INSERT` and `DELETE` on the three tables and
`UPDATE (sealed, session_digest)` on `page_codes` (`ops/grants.sql`, checked at startup).
No right on an older table changes. The daily sweep (`--sweep-stdin`) deletes the
page sessions, codes and tickets that ran out.

- **On live data:** three empty tables and an empty column. The checks of `sessions` are
  replaced and one is added, which reads that table under a short exclusive lock, under
  the migration runner's lock timeout.
- **Earlier binaries** start and serve over it, but do not know the kind: an account with
  a page session gets an error where its sessions are listed. Delete the page sessions
  before going back ([operations](operations.md#baylees-own-page)). Their own migration
  run refuses a history that names 000084.
- **A backup** must leave the rows of the three tables out, as it leaves out `sessions`.

## Accounts kept out of ranked matches (migration 000085)

`m20261229_000085_ranked_bars`
([administration](administration.md#kept-out-of-ranked-matches)) adds
`ranked_bars (account_id, set_at, until, reason)`, at most one row for an account,
which goes with the account. The runtime holds `SELECT`, `INSERT`, `DELETE` and
`UPDATE` of all but the account (`ops/grants.sql`, checked at startup). A search
reads it by its key, as it joins.

It also adds the trigger `leave_audit` on `accounts` and its function: a person's
deletion takes their id out of the audit's events about them
([administration](administration.md#rules)). The function runs as its owner under a
fixed search path and nobody else may call it; the runtime gets no right on `audit_events`
beyond the `SELECT` and `INSERT` it has. One statement does the same once for accounts that
were deleted before: it reaches only events whose account no longer exists, and no `ai.*`
event.

- **On live data:** creating it takes `SHARE ROW EXCLUSIVE` on `accounts` for its
  foreign key, for as long as the migration's transaction lasts: sign-ins that write
  wait for that moment, readers do not. The ids it takes out of the audit do not
  come back.
- **Earlier binaries** never name the table and run unchanged over it; they let an
  account search that is kept out, and their operator's erasure still writes the
  account's id into its own `account.erased`.
- **The way back, entirely,** with the previous binary in place:
  `DROP TRIGGER leave_audit ON central_identity.accounts;`,
  `DROP FUNCTION central_identity.leave_audit();`,
  `DROP TABLE central_identity.ranked_bars;` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261229_000085_ranked_bars';`.

## A match on one host (migration 000086)

`m20261229_000086_ranked_alone` ([ranked play](ranked.md#when-one-host-stays-away))
adds `ranked_alone (match_id, id, generation, host_id, from_position, until_position,
began_at)`: one row for each stretch in which one host certified a replicated match
by itself. At most one row of a match has no `until_position`; while its generation
is the match's own, it is that host's right to do so. The row goes with the match.
The runtime holds `SELECT`, `INSERT (match_id, generation, host_id, from_position)`
and `UPDATE (until_position)` (`ops/grants.sql`, checked at startup): it can neither
rename a stretch nor delete one.

It also adds `ranked_stops (match_id, id, host_id, generation, position, shared,
cause, against_id, stopped_at)`, one row for each time a match that was being played
had to stop for a host ([ranked play](ranked.md#a-host-that-keeps-the-match-waiting)),
or went on without one that [disagreed](ranked.md#when-the-two-hosts-disagree). The
runtime holds `SELECT`, and `INSERT` on all columns but `id` and `stopped_at`. The
rows go with the match. And `ranked_witnesses` gets `voted_at`, filled by the
database.

- **On live data:** a brief lock on `ranked_matches` for the foreign keys and on
  `ranked_witnesses` for the column. Its default is one value for the rows that are
  there, so the table is not rewritten.
- **Earlier binaries** never name the tables or the column and run unchanged over
  them, with the old grants or the new ones. One that is put back while a match is
  on one host asks for two again: the match pauses, and ends unrated after five
  minutes unless a second host is there. No result is lost that had settled.
- **The way back, entirely,** with the previous binary in place:
  `DROP TABLE central_identity.ranked_alone, central_identity.ranked_stops;`,
  `ALTER TABLE central_identity.ranked_witnesses DROP COLUMN voted_at;` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261229_000086_ranked_alone';`. The record of the stretches and of the stops goes with it.

## Devices that sign in with a key of their own (migration 000087)

`m20261230_000087_device_sign_in` ([the contract](device-sign-in.md)) adds one table and one
column:

- `sign_in_devices`: the account, the credential revision and the epoch the device was added
  at, its public key, Central's sealed half (73 bytes), the label, the platform, when it was
  added and when it last signed in. An account has a public key once. The rows go with the
  account.
- `sessions.device`: the device that made the session, of the same account by its foreign key,
  or none. The session goes with the device.
- `session_device_unproven`: a session with a device is of the kind `native`, no AI runner's,
  and its `proven_at` is the first second of 1970. A statement that asks for a recent password
  then finds none, whichever way it asks.
- `session_lifetime` counts such a session's twelve hours from its creation. For every other
  session it says what it said before.
- The trigger `account_credential_ends_sign_in_devices` removes an account's devices when its
  credential, its credential revision or its epoch changes, in the order every statement
  takes its locks: the account, its sessions, the devices.

The runtime holds `SELECT`, `INSERT` and `DELETE` on the table and `UPDATE (last_used_at)`
(`ops/grants.sql`, checked at startup). No right on an older table changes. The daily sweep
(`--sweep-stdin`) deletes the devices that sign in no more, unused for 90 days or older than
the account's password.

- **On live data:** an empty table and an empty column. The check of `sessions` is replaced and
  one is added, which reads that table under a short exclusive lock, under the migration
  runner's lock timeout.
- **Earlier binaries** start and serve over it, with the old grants or the new ones. A device's
  session is to them one whose password is old: they refuse what asks for it, and their
  renewal of it fails, so it ends within its thirty minutes. Their password changes and resets
  remove devices, since the trigger is the database's. Their own migration run refuses a history that names 000087.
- **A backup** must leave the table's rows out, as it leaves out `sessions`: a restore would
  bring back a device that was removed since
  ([operations](operations.md#a-devices-key)).
- **The way back, entirely,** with the previous binary in place:
  `DROP TRIGGER account_credential_ends_sign_in_devices ON central_identity.accounts;`,
  `DROP FUNCTION central_identity.end_account_devices();`,
  `DELETE FROM central_identity.sessions WHERE device IS NOT NULL;`,
  `ALTER TABLE central_identity.sessions DROP COLUMN device CASCADE;`,
  `DROP TABLE central_identity.sign_in_devices;` and
  `DELETE FROM public.seaql_migrations WHERE version =
  'm20261230_000087_device_sign_in';`. Dropping the column drops
  `session_lifetime` with it: make it again as 000084 has it.

Migration 000088 adds the [Telegram](telegram.md) state, codes, targets,
first-play markers and outbox. The runtime cannot write the first-play
ledger. Fixed-search-path triggers record enrollment, requests and browser
and native play. Reapply the grants before startup. The release before runs
on this schema, with a configuration that names no bot. It does not depend on
migration 000087 nor that one on it, but a database takes them in the order of
their names: a release with 000088 alone must not reach a database before
000087 is in the list.
