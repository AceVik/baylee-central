# The migration runner and schema changes

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** A reference for the migration runner and schema changes. **For** operators and developers.

**In short.** The runner applies named SQL files in order. Each change includes the access its caller needs.

## The migration runner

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
on the website ([the assistant](../website/assistant-settings.md) §8): on or off, the kind of
API, the base URL, the model, the name players see, each tier's switch,
effort, token cap and time, the budgets, and the provider's key sealed
([the crypto protocol](../security/crypto-protocol.md#sealed-settings)) with the host it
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
assistant](../website/assistant-settings.md) §8, "Local model servers" and "The key is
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
assistant](../website/assistant-settings.md) §2, §8) replaces one CHECK of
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
assistant](../website/assistant-settings.md) §5) widens the range CHECKs of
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

`m20261218_000069_admin_activity` (owner, 18.12.2026; [administration](../administration.md#statistics-18-december-2026))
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

`m20261218_000070_country_counts` (owner, 18.12.2026; [administration](../administration.md#countries-18-december-2026))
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
([ranked](../gateways/ranked.md#a-deck-at-the-table)). `seat` is 0 or 1 and with the match
the primary key; a title has 1 to 128 bytes, no control character and no
leading or trailing space (the service also refuses invisible direction
marks). The rows go with their match and so with either account. The trigger
`retire_ranked_titles` on `ranked_matches` deletes them in the update that
leaves `reserved` and `playing`. It runs with its owner's rights, so a service
that holds none on the table clears them too. While the operator's switch is
off the table stays empty ([operations](../operations.md#ranked-deck-titles-and-records)).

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
passing needs a way back of its own in [operations](../operations.md).

## A browser's sign-in at a gateway (migration 000072)

`m20261219_000072_web_play` ([web accounts](../accounts/pairing.md#signing-in-at-a-gateway-from-the-browser))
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
  browser's game ends within ten minutes ([operations](../operations.md#the-browsers-sign-in-at-a-gateway)).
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
  ([operations](../operations.md#the-browsers-sign-in-at-a-gateway)).

## An AI at once (migration 000081)

`m20261225_000081_fill_in_at_once` (owner, 25.12.2026;
[AI players](../play/ai-matches.md#3-fill-in)) changes one column of the one-row table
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
[administration](../administration.md#from-the-game-client-25-december-2026)) adds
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

`m20261228_000083_ranked_pause` ([ranked play](../gateways/ranked.md#while-an-update-waits),
[operations](../operations.md#updates-from-signed-packages)) adds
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

`m20261229_000084_page_sign_in` ([the page's sign-in](../accounts/page-sign-in.md)) adds a kind of
session, one column and three tables:

- `sessions.kind` may be `page`. Such a row has no refresh token, always the time of the
  password proof, and an end no renewal moves, at most 24 hours after it by a check; the
  service's own limits are shorter (`central_api::page`). The checks for the other two
  kinds are the same as before.
- `sessions.page_half`: Central's half of what the page keeps in the browser
  ([the page's sign-in](../accounts/page-sign-in.md#what-the-browser-keeps)), 73 bytes sealed under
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
  before going back ([operations](../operations.md#baylees-own-page)). Their own migration
  run refuses a history that names 000084.
- **A backup** must leave the rows of the three tables out, as it leaves out `sessions`.

## Accounts kept out of ranked matches (migration 000085)

`m20261229_000085_ranked_bars`
([administration](../administration.md#kept-out-of-ranked-matches)) adds
`ranked_bars (account_id, set_at, until, reason)`, at most one row for an account,
which goes with the account. The runtime holds `SELECT`, `INSERT`, `DELETE` and
`UPDATE` of all but the account (`ops/grants.sql`, checked at startup). A search
reads it by its key, as it joins.

It also adds the trigger `leave_audit` on `accounts` and its function: a person's
deletion takes their id out of the audit's events about them
([administration](../administration.md#rules)). The function runs as its owner under a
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

`m20261229_000086_ranked_alone` ([ranked play](../gateways/ranked.md#when-one-host-stays-away))
adds `ranked_alone (match_id, id, generation, host_id, from_position, until_position,
began_at)`: one row for each stretch in which one host certified a replicated match
by itself. At most one row of a match has no `until_position`; while its generation
is the match's own, it is that host's right to do so. The row goes with the match.
The runtime holds `SELECT`, `INSERT (match_id, generation, host_id, from_position)`
and `UPDATE (until_position)` (`ops/grants.sql`, checked at startup): it can neither
rename a stretch nor delete one.

It also adds `ranked_stops (match_id, id, host_id, generation, position, shared,
cause, against_id, stopped_at)`, one row for each time a match that was being played
had to stop for a host ([ranked play](../gateways/ranked.md#a-host-that-keeps-the-match-waiting)),
or went on without one that [disagreed](../gateways/ranked.md#when-the-two-hosts-disagree). The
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

## Device sign-in (migration 000087)

[`m20261230_000087_device_sign_in`](../../crates/central-migration/src/m20261230_000087_device_sign_in.sql)
creates `sign_in_devices`. It stores the [device record](../accounts/device-sign-in.md#what-central-keeps)
including the 73-byte sealed half. A public key is unique per account.
Deleting an account removes its devices.

- The nullable `sessions.device` references the device and account
  together. Deleting the device ends its session.
- `session_device_unproven` requires a native session without a runner
  token and with `proven_at` fixed at the Unix epoch. `session_lifetime`
  counts its twelve hours from creation. Other sessions keep their limits.
- `account_credential_ends_sign_in_devices` removes devices when the
  credential is cleared or the credential revision or vault epoch changes.
  The lock order is account, sessions, gateway streams by origin, then
  devices. The sweep removes invalid devices and those unused for 90 days.
- Reapply [the grants](../../ops/grants.sql). The runtime can select,
  insert and delete rows and update only `last_used_at`. Startup verifies
  those rights. Rights on existing tables stay the same.

**Upgrade.** The new table starts empty. Existing sessions have no device.
Validating the two checks scans sessions under an exclusive lock subject
to the runner’s lock timeout. Exclude device rows from backups. See
[restore and service rollback](../operations.md#a-devices-key). The previous
service can run with either set of grants. Its migrator refuses the newer
history. The database trigger still covers its password changes and resets.

**Full schema rollback.** Reverse later migrations first. With the earlier
binary in place and writers stopped, run these steps in one transaction.

1. Drop the trigger with `DROP TRIGGER account_credential_ends_sign_in_devices ON central_identity.accounts;`
   and its function with `DROP FUNCTION central_identity.end_account_devices();`.
2. End device sessions with `DELETE FROM central_identity.sessions WHERE device IS NOT NULL;`.
3. Run `ALTER TABLE central_identity.sessions DROP COLUMN device CASCADE;`
   and `DROP TABLE central_identity.sign_in_devices;`. Dropping the column
   also drops the lifetime check.
4. Restore the complete `ADD CONSTRAINT session_lifetime` statement from
   [migration 000084](../../crates/central-migration/src/m20261229_000084_page_sign_in.sql).
5. Remove the history entry with `DELETE FROM public.seaql_migrations WHERE version = 'm20261230_000087_device_sign_in';`.

## Administrator notices (migration 000088)

[Telegram](telegram.md) adds bot state, codes, destinations, first-play
markers and a delivery queue. Fixed-search-path triggers record enrollment,
contact requests and browser and native play. The runtime cannot write
the first-play ledger. Reapply the grants before starting the service.
The previous service can use this schema with the bot configuration
omitted. The two migrations are independent in SQL. The runner requires
a continuous history, so always include 000087 before 000088.

## Deck covers (migration 000089)

Two empty tables and a withdrawal trigger on the account. The local
deck ID is unique within the account. Any format key may have a cover
and commanders. Only ranked formats may carry a version. The version
can be absent or shared by several covers. Apply
`ops/grants.sql` as the migrator. The runtime reads and inserts both
tables, updates only the list revision and deletes only covers. The
trigger runs as its owner with a fixed search path so the previous
service can still turn a profile off. Check the
[profile rules](../accounts/browser.md#seasons-and-deck-covers) and
the privacy notice before enabling publication in a release.

An older binary can run over the new schema. Removing it destroys
published lists and their revisions. If this is required, stop writers,
back up first and run as migrator in one transaction.

```sql
BEGIN;
DROP TRIGGER hide_profile_covers ON central_identity.accounts;
DROP FUNCTION central_identity.withdraw_deck_covers();
DROP TABLE central_identity.deck_covers, central_identity.deck_cover_lists;
DELETE FROM public.seaql_migrations WHERE version='m20261230_000089_deck_covers';
COMMIT;
```

## Whose a database is (migration 000090)

One table with one row, `central_identity.deployment`: `live` or `staging`
([running staging](../operations.md#running-staging)). The runner writes the
row in the transaction that creates the table. A database with no migration yet
takes what the migration document says; one that has any is live's, since there
was no other before. The same transaction compares first: a document of the
other deployment changes nothing and fails.

Every login that reaches the schema may ask with
`central_identity.which_deployment()` (`EXECUTE` to `PUBLIC`), because the
service and each narrow importer compare before they begin. It is a function
because an importer refuses a login that may read any table besides its own, and
those of earlier releases would refuse this one. Only the owner reads and writes
the table. Nothing in `ops/` changes and no grant has to be applied again. The legacy login does not reach the schema and
compares nothing; the service opens the accounts of the same database first. A
missing table is live's, as the state before this migration. An answer that
cannot be had, or a table without its row, stops the program.

An older binary runs over the new schema and does not look at the table. To remove
it, run as migrator in one transaction. Only live can do without it: a staging
database without the table counts as live's.

```sql
BEGIN;
DROP FUNCTION central_identity.which_deployment();
DROP TABLE central_identity.deployment;
DELETE FROM public.seaql_migrations WHERE version='m20270101_000090_deployment';
COMMIT;
```

## Optional account details (migration 000091)

`m20270101_000091_about_you` creates `central_identity.account_about` and
`central_identity.account_days`, both empty. The account foreign keys cascade.
Apply the runtime grants from `ops/grants.sql` before restarting. No data
is copied from profiles. Keep [the switch](../operations.md#about-you) off
until the notice is published. An earlier binary can leave both tables in
place. To reverse an unused migration, drop the two empty tables and remove
only that migration’s row from `public.seaql_migrations` in one transaction.

## Native administration (migration 000092)

`m20270101_000092_client_administration` adds suspensions, announcements,
heartbeat samples and the time of the last completed sweep. An update of a
gateway’s last contact writes the sample in the same transaction. The
deletion trigger removes a legacy record only when both the enrolled
account’s legacy id and its sign-in name match. The runtime cannot call
either trigger function directly.

The service may execute `change_season(uuid,uuid,text)`. It checks the
administrator role and can open a season at the present time or close a
running season. The exclusion constraint still prevents overlaps.
Direct season access stays read-only. The functions set a fixed search
path, qualify the tables and grant no execution to the public.

Apply the grants from `ops/grants.sql` before restarting. Keep the migration
on a binary rollback. Earlier binaries cannot enforce account suspensions.
Quiesce sign-ins before rollback and keep them closed if any suspension is
in force until the service enforcing it is running again.

## Private chat files (migration 000093)

`m20270101_000093_chat_media` creates the file, admission, aggregate,
unlink and report tables and a single source for the report budget.
Apply `ops/grants.sql` before restarting. The runtime can read the
source, publish and delete files, and acknowledge unlink work. Only the
deletion trigger queues that work. It uses a fixed search path and has
no public execution grant. Account deletion cascades to files and starts.
Report deletion cascades to evidence. Keep the migration on rollback
and follow [the shutdown procedure](../operations.md#private-chat-files)
before retiring the service that reconciles the directory.

## Private chat limits (migration 000094)

`m20270101_000094_media_limits` initializes the stored byte total from
published files and queued removals. Triggers maintain it and the
cumulative count of new publications. The runtime has read access to
the totals. Apply `ops/grants.sql` for the separate filing counters
and the insert-only duplicate check. These tables contain no report IDs.
Keep them on rollback and leave the feature off during a version change.
