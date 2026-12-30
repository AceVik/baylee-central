# AI players · accounts and sign-in

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Where the concept and the code disagree

- The concept's names ("Haus-KI · Expert", "Claude Haiku · Hoch") fail
  `valid_display_name`, which allows 3 to 16 ASCII letters, digits, `_` and
  `-`. They become labels (§6).
- The concept gives an AI account several games at once. The code allows one
  native session per account, and a new sign-in revokes its gateway `sid`s.
  It allows one ranked `sid` per session, in `held_sid` and in two unique
  indexes of `gateway_sids`, and one ticket, and some queries assume a single
  assigned ticket. Hence §4's offers, its three changes and §2's rolling
  runner sessions.
- The concept says the 60 s match the queue's own schedule. That holds for a
  quiet queue only: a busy queue opens fully at 120 s, and newcomer
  protection holds back a newcomer more than 350 points away for 10 s. The
  people-first condition of §3 makes "a person who arrives during the
  countdown takes precedence" hold either way (since 25.12.2026 for a person
  the queue could pair at that moment).
- The concept calibrates "before Season 1 opens". A season has been open
  since migration 000035, and no tool manages seasons (open question 5).
- An additive reply field is not backward compatible here, because the
  ranked wire types have `deny_unknown_fields` (§6).
- The relay's 64 slots and per-address limits bound how many AI seats run at
  once, which the concept's carousel and several-games plans must fit. Since
  28.11.2026 a runner's proven relays count in a budget of their own, half
  the slots, and no longer against its address (the record "More AI seats
  at once").
- The concept has admins switch an AI off at once. Switching off works at
  once for new matches. Ending an AI's running matches needs its sessions to
  end, which revoking the runner token does (§5).

## Implementation pass, 26 November 2026 (in progress)

Built on branch `claude/ai-players`, Stage 1 without the runner token:

- **Migration 000053** and its exact grants (`ops/grants.sql`, the startup
  check). The previous binary runs over the migrated schema: its own store
  suite, at the commit with the migration and the grants alone (the store and
  its startup check as before): see "Evidence" below.
- **`central-api`**: `AiOpponents` on `SeatRequest::Join`, `BoardPlayers` on
  `Request::Board`, `ranked::ai` (`AiBadge`, `AiKind`, `Offer`, the runner's
  `Request` and `Response`), the badge fields of §6, the administration's
  AI requests, and `PROTOCOL_VERSION` 3 with `PROTOCOL_VERSIONS` 2 and 3.
  `wire::Response::omit_ai` names every answer, so a new one does not
  compile until it is decided; a test decodes every changed reply, sent down
  the protocol 2 path, with frozen copies of protocol 2's types.
- **`central-http`**: serves 2 and 3, and leaves out what 3 added for a
  caller of 2.
- **`central-postgres`**: fill-in after `pair` with the policy as one pure
  function (`ranked/fill_in/policy.rs`); offers and `Work`; the AI branches
  of `assigned_match` and `held_sid` with `gateway_sids.ai_seat`;
  `max_games`, `global_seats` and `host_reserve` counted after their locks;
  the switch, the settings and their audit; the badges on boards, profiles,
  participants, assignments and receipts; the board filter; the refusals of
  an AI's Join, browser sign-in, lobby admission and administrator role.
- **`central-client`**: `Session::ai` for the runner, and Join's `ai`.

Not yet built at that step: the creation path for AI accounts (meanwhile
an administrator flagged an enrolled account that had never played; the
owner's decision removed that path), the refusals of social requests,
deletion, Tower, address, password, reset and recovery for AI accounts, the
website's administration page and badges, and the operator docs. The runner
token is the next section; the creation path and the refusals are the one
after it.

**Evidence (26.11.2026).** CI run 45866255892, on the tip before the
rebase onto `main` (`691b168e`; `85c8fc7c` after it), passed `postgres`
(the whole store suite with the AI path, on Linux), `lint`, `test`, `wasm`,
`build-release`, `verify`, `dependencies`, `secrets` and `web`; `site` was
still running when the next push cancelled it. On the owner's Mac the store
suite passed every existing check and the AI path once its deadline was
raised locally (the five minutes there include the build); other runs there
stopped at timing-sensitive checks under a shared CPU (a clock read 179 s
for 180 s), not at anything of this change. The previous binary over the
migrated schema: at the commit with the migration and the grants alone
(`11d20bc7` after the rebase), its startup check accepted the schema and its
store suite ran green up to that same clock check. That run used the
migration before `fair` was removed; the full green runs owed came later
(below, "The previous binary, proven").

**The previous binary, proven (27.11.2026).** `main`'s code with this
branch's migration crate, `ops/grants.sql` and the migration test's history
harness (the counts and the undoing of the new migrations before the
runner's history test; no store code and no other test changed): its whole
store suite green over 000053 and 000054, at `f1a19319`, on the owner's
Mac (263 s); and over 000053, 000054 and 000055, at `8d6ac023`, on the build PC
(100 s, in a build directory of its own: a shared one let one tree's
artifacts stand for the other's, which a later run showed and which this
run excludes). Its startup check names none of the new tables, so the new tables
and columns, the partial indexes and the new grants leave it running.

### The runner token (26 November 2026)

Built as §2 says, with one change to step 1 (below):

- **Migration 000054** (`m20261126_000054_ai_runner_tokens`): the tables
  and columns of §9, and their exact grants in `ops/grants.sql` and the
  startup check. Committed alone first (`0591f665`), with the store and its
  startup check as before, so that the previous binary's suite runs over the
  new schema: see "Evidence" below.
- **`central-api`**: `ai_runner` (`TOKEN_PREFIX` `bat_`, `token_text`,
  `parse_token_text`, the bounds, `validate_new`, `AiRunnerTokenInfo` with
  `AiRunnerAccount`), `wire::Request::AiRunnerSession { token, account }`
  and `wire::Response::AiRunnerSession { token, identity, expires_at }`,
  which `omit_ai` passes unchanged, and `AdminRequest::AiRunnerTokens`,
  `CreateAiRunnerToken { name, accounts, days }` (a change with a fresh
  sign-in) and `RevokeAiRunnerToken { token }` (a change without one),
  answered with `AdminAnswer::AiRunnerTokens { tokens }` and
  `AiRunnerTokenCreated { id, token, expires_at }`, the third answer that
  carries a secret.
- **`central-postgres`**: `accounts/ai_runner.rs`, the exchange in one
  transaction in §2's order, the list, the making (every account an AI
  player, kept by `FOR KEY SHARE` until the listing is written; the live and
  daily caps under the administrators' locks) and the revocation (the update
  first, then the token's sessions in a statement of their own, so that it
  sees the session of an exchange it waited for). The audit's
  `ai.runner_token_created` and `ai.runner_token_revoked` hold the actor and
  `ai_runner_token_id` and nothing else.
- **`central-identity`**: the exchange on the native listener only, refused
  with a bearer of either kind; each AI account's 12 exchanges an hour, read
  before the store and spent after a success; the sessions an exchange or a
  revocation ends are told to the push sockets. Every list of requests names
  the exchange, as one without a session, like `LoginStart`.
- **`central-http`**: 60 exchanges an hour from an address, and after 30
  refused ones in an hour the store is not asked again from it, counted as
  refused report tokens are.
- **`central-client`**: `ai_runner_session(transport, &token, account)`,
  which sends the exchange without a bearer, ends at once a session answered
  for another account, and answers a `Session` with no master key
  (`Session::is_runner`); every operation that needs the key, or a restore,
  refuses before it sends anything. `central_client::ai_runner` re-exports
  the text form and `MAX_SESSIONS`.

**The change: `FOR NO KEY UPDATE`, not `FOR SHARE`.** Step 5 updates the
token's row. Two exchanges of one token that each held a share would wait
for each other there, and PostgreSQL would end one as a deadlock. The row is
taken for update in step 1 instead: a revocation still waits for the
exchange, and exchanges of one token run one after the other. §2 says so
now; the store suite runs two exchanges of one token at once.

**Tests.** Unit tests: the text form (round trip, a paste's whitespace,
another prefix, case, length or character refused, and no gateway's or
report token's text read as one), a new token's bounds, the listing's
shape, the admin and wire shapes, the store's choice of the sessions an
exchange ends, the account's hourly budget, the address budgets, the
client's checks of the answer and the refusals of a session without a
master key, the migration's content. The store suite
(`tests/support/accounts/ranked/ai_runner.rs`): an exchange mints a native
session that renews, reads its status and runs `Work`; an unlisted AI, a
person, an unknown account, an unknown token and an expired one are all the
same `Rejected` and mint nothing; two exchanges at once both mint; the fifth
live session ends the oldest and an expired one goes first, never more than
four; two runner sessions of one AI are seated by fill-in in two matches and
each holds its match's ranked sid at once; a revocation needs no fresh
sign-in, ends all four sessions with their sids (each revoked at its host),
and the token mints nothing after; making one needs a fresh sign-in; a
person's second native sign-in still replaces the first; the runtime's
grants on the three tables. The SDK suite
(`central-client/tests/support/ai_runner.rs`) runs the same through both
listeners: the website makes and revokes, the exchange is refused with
either kind of bearer and on the website's listener, and the thirteenth
exchange in an hour is `Busy`. Until the creation path lands, the AI
accounts in both are made by one helper each (`ai_account`), which the
next step rewrites.

**Evidence (26.11.2026),** on the owner's Mac under a load average of 40 to
75 from other sessions. After the rebase onto `main`: `cargo clippy
--all-targets --all-features -D warnings` over `central-api`, `-client`,
`-identity`, `-http`, `-postgres`, `-migration` and `-web`, and the tests
of the first six: `central-api` 199, `central-client` 26 and 5,
`central-http` 173 and 7, `central-identity` 159, `central-migration` 7,
`central-postgres` 46, all green. The store suite
(`cargo xtask postgres --store-only`) at `7c11f3ab` (`aec7810d` after the
rebase onto `main`): green in 829 s, with the suite's five-minute deadline
raised locally and not committed; one run before it stopped at a connection
timeout ahead of every account test. The previous binary over the migrated
schema, at `dcc1a658` (`0591f665` after the rebase; the migration and the
grants alone): its startup check accepted the schema, and its store
suite ran green through the sessions, ranked (with the AI path), advent,
gateway, one-session, objects, terms, registration, password,
administration, reset, deletion, pairing and report checks before it
stopped at a statement timeout in the chat suite; a second run stopped at
the clock check that read 179 s for 180 s under the same load. Neither is
in code this pass touched. The SDK suite compiles; it runs in CI.

### The creation path and the refusals (26 November 2026)

Built after the owner's decision that AI accounts have no password:

- **Creation, change, removal** (`central-postgres`
  `accounts/ai/lifecycle.rs`, dispatched in `central-identity` `admin.rs`):
  `CreateAiPlayer` as §1 says, the sealed credential among it; `SetAiPlayer`
  changes the label, the caps and the name; `RemoveAiPlayer` before the
  first match, through `deletion::remove`, its sessions' digests told to
  the push sockets. The interim path that flagged an existing enrolled
  account, and `ai.flagged` and `ai.cleared` with it, are gone; the audit
  writes `ai.created` and `ai.removed`. Both change and removal lock the
  AI's account row for no key update before its row, the order an offer
  takes, so a fill-in that holds the AI's row writes its match and commits
  first.
- **`restored`.** Set at creation. Three places that serve the runner
  require it: the ranked `actor` (offers, work, seats), ranked admission
  (`issuing_session`) and fill-in's offer check. An AI's runner never
  restores a vault, so without it nothing of §3 and §4 would run.
- **The store's refusals:** `discover` and `credential` answer an AI as an
  unknown name (`NO_AI`), `issue_session` refuses one of either kind,
  `RESETTABLE` excludes one (an administrator's code, a mailed code and the
  use of a code), `OBJECT_ACCESS` excludes one, and the operator's
  appointment refuses one.
- **The gate** (`central-identity` `ai_gate.rs`, §2): `ForAi::of` decides
  every request; `require_terms` takes whether the request is refused for
  an AI and reads it in `session_gate`'s one statement; `refuse_ai` asks on
  its own for the refused requests that read no terms, on the native
  listener; the push socket's dial and a picture's admission refuse an AI
  in the same statement as the terms.
- **`Work`** locks nothing; `Offer` alone takes the AI's row. `Work` lists
  every live match up to `MAX_GAMES` (16), and `central-client` checks that
  bound instead of `max_games`.

**What people pay.** Nothing where the terms are read. On the native
listener a person pays one indexed statement more for each refused request
that reads no terms and is not served elsewhere: `ReadDocument`,
`ConfirmRestore`, `KeyCheckStatus`, `SetKeyCheck`, `AccountExport`,
`DeleteAccountStart` and `DeleteAccountFinish`, `ChangePasswordFinish`,
`Email` (status, withdrawal, removal), `Presence`, `OwnAwards`, `OwnGames`, `TowerProgress`,
`TowerAwardExport`, the task reads, and the ranked `Cancel`,
`PreviewDeck` and `Export`. The library's operations and the presence
report cost nothing.

**Tests.** Unit tests: the gate's table (every operation decided: a
service's credential acts on no session, what needs the terms or the
cookie acts on one, the website's own operations are never the runner's,
the runner's list outside ranked play, each refused family named; the
ranked, seat and AI requests in `surface_tests.rs`), the sealed credential
(no OPAQUE record parses it, the column holds it), the random parts (the
login name a valid one, wrappers and the document with their version
byte), and the client's `Work` bound (16 matches pass under `max_games`
1, 17 do not). The store suite (`tests/support/accounts/ranked/ai.rs`):
creation refuses the unfair profile, a reserved name and a malformed one
(until 04.12.2026 also a name without the `KI-` prefix), a tag out of range
and a taken one, and writes the row as §1
says; a change keeps kind and profile and refuses a person; a removal
before the first match ends the AI's runner session with its offer and
audits it, and is refused after the first match and with a stale sign-in;
the name, credential, sessions of both kinds, an administrator's code, a
mailed code to an address the operator planted and a code the operator
planted all refuse the AI; `SetAdmin` and the appointment refuse it,
`SetTag` serves it; it keeps no library; `session_gate` says it is an AI
and the runner accepts Central's terms with its session; `Work` lists
both live matches after `max_games` is lowered to 1; and a removal and a
fill-in for one AI, in four rounds (removal first, fill-in first, twice
at once): the first two take each way, and the two at once end in one of
them without a deadlock. The SDK suite (`central-client/tests/support/
ai_runner.rs`), over the real listeners with a runner session: the
address is refused before and after the terms, a reset by mail to a
planted address mails nothing and makes no code, `ResetLogin` is refused
while the same desk's fresh change is served, a planted code starts no
reset, the AI's login name discovers as an unknown one; `Offer` waits for
the terms, the runner accepts them and offers; twelve requests a
person's session is served (key check, presence and its choice, the
export, the address, Tower progress, tasks, contacts, the document, the
library, the ranked export) are refused to the runner; nine more that
would change its account are refused, three of them (a password change,
the deletion, a person's `Join`) at more than one place; the push socket's dial is 401; the
session's own, the terms' and the ranked requests are served, and its
logout ends it.

**Evidence (27.11.2026),** on the owner's Mac under the load of other
sessions: `cargo test` of `central-api` (199), `central-client` (27 and
5), `central-identity` (161) and `central-postgres` (48), green;
`cargo clippy --all-targets -D warnings` over the same four crates and
`cargo fmt --check`, clean. `cargo xtask postgres` at `62bcff05`, with the
committed deadline: green, the SDK suite in 150 s, the store suite in 99 s,
the Tower access and Tower awards suites in 2 s each. Before it, with the
deadline raised locally and not committed: a first SDK run stopped at the
person's control for contacts (a moved account has no tag, which the test
now gives it), and three store runs stopped at the test's own mistakes (a
fixture person without a tag, an integer vector bound as bytes). The
store suite does not drive an AI seat's play through `dispatch`: its seat
requests are allowed by the table, which a unit test holds, and served by
the store suite's `admitting` through the store.
