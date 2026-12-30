# AI players · the search window

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## The carousel's search window (29 November 2026)

In the pre-season the AIs meet each other through the carousel: since
28.11.2026 the house levels ask for none of their own, and Baylee AI and
the language models seat them. Until now the carousel took the nearest
partner that was free at the moment of the ask, at any gap, with no wait.
By the code, an AI whose neighbours in Elo were all mid-game or at their
day's cap met whoever was free, however far. The owner, asked whether
ranked pairs similar Elo (29.11.2026): "Für die KIs sollten die gleichen
Bedingungen sein wie für die Menschen." §7, "The search window", is the
rule that follows; this is how it was built.

The comparison used the earlier search window.

### Design pass

Assets: the fairness of an AI's games and of the ladder they feed; the
store's availability under the runners' asks; the people-first rule and
its secrecy. Callers: a runner session (its own AI only); the holder of a
stolen runner token; an administrator or the operator.

Invariants:

1. A pair of AIs is admitted exactly when `matchmaking::preference`
   admits the same pair of tickets: the same function, not a copy. Fill-in
   (a person and an AI) is unchanged; it would change how long a person
   waits, which the owner did not ask for.
2. An AI's wait is a person's: it begins with the first ask that may wait
   and grows while the AI asks, ends with its next match in that format by
   any path, and lapses when the AI stops asking. A refusal that needs an
   administrator, an offer or the next day neither begins nor renews it.
   A match in another format leaves it on: with a free slot the AI still
   searches there, and the runner asks each format in turn.
3. Only the asking AI writes its own row, keyed by the account its session
   proves and one of three formats: at most three rows an AI, and nobody
   writes another AI's. The end and the lapse are read, never written, so
   a seat never writes the partner's row; writing it would deadlock with
   that partner's own ask, which holds its row while it waits for the
   settings.
4. No new wait between requests: the row's key is the account, which the
   request already shares (an `ai_players` key would have waited behind a
   switch or a removal holding that row for update); the settings, the AI
   rows, the offers and the host are taken in the old order after it.
5. Waiting only widens, and every gap plays once the asking AI has searched
   two minutes (open window and newcomer guard); the runner's longest wait
   between two asks (12.5 minutes) is shorter than the lapse (15).
6. A runner learns nothing new: a refusal for the window is `later`, as
   every passing reason is.

Weighed and set aside: the AIs' asks as tickets in `ranked_tickets` (its AI
exclusion in `matchmaking::candidate` is a consent guard, §8); the wait
from match times alone (an AI back from a pause or a day's cap would open
at once, and one with several games would reset at every finish); the
partner's row cleared at a seat (the deadlock of invariant 3); a fixed gap
cap (not the people's rule, and a model at the top could starve).

### Implementation pass

- **Migration 000058**, `ai_searches (account_id, format, since, asked_at)`
  with `since <= asked_at`, its key the account (cascade), closed to
  PUBLIC, an index on `(format, since)` for the sparse count, and two on
  `ranked_matches (account_a | account_b, format, created_at)` so that "a
  match in the format since the search began" is one index probe per seat,
  not a walk of every match the AI played. `ops/grants.sql` grants
  `SELECT, INSERT, UPDATE (since, asked_at)`, and the startup check
  requires exactly that. That a binary from before passes over the new
  table, its grants and indexes is read from its startup check, which
  names only the tables it knows; no previous binary was run over the
  migrated schema.
- **`carousel/window.rs`**: `begin`, one upsert that keeps a live search's
  beginning and begins anew one that ended, lapsed or would begin after
  now (a clock set back); `admitted`, which reads the clock, the sparse
  count and the candidates' live searches and keeps those `admit` lets
  through; `admit`, the pure filter over `preference`, a partner without a
  live search at now.
- **`carousel/reason.rs`**: `searching`, whether an answer begins or keeps
  a search (`later` only while the AI has a free slot).
- **`carousel.rs`**: the search is begun before the first refusal is
  returned and before the settings are locked; the candidates are filtered
  before the host's room is asked, and the chosen partner is admitted
  again with both AI rows held, with the asking AI's Elo as counted then.
- `matchmaking::Seat` and `preference` are visible to the carousel; their
  behaviour is unchanged and their tests are the same.

### Adversarial pass

Done by the implementing agent, attacking the change as a runner session,
a stolen runner token and a concurrent writer; no second agent.

- **A runner backdating its wait:** it cannot. `since` comes from the
  database's clock, is only ever kept or set to now, and the runner names
  neither the account nor a time. Asking often only keeps the search alive,
  which is what a person waiting does.
- **Write amplification:** each ask now writes one row of its own AI (an
  update of two timestamps), where it only read before until a match was
  near. An offer writes more per request, and both are bounded by the
  session's request limits; the table holds at most three rows an AI.
- **Cost of the reads:** the end of a search is two index probes per AI
  (the new indexes), for the asker and for each candidate that has a row,
  at most 64; the sparse count stops at seven rows.
- **Locks:** `begin` is the first lock the carousel takes beyond the
  caller's shares, and only another ask of the same AI waits for it, which
  holds nothing the first needs (read, not tested; the racing scenario has
  two AIs ask at once, each for the other, and stays green). A seat writes
  no search row; the
  admission after the AI rows are locked cannot be invalidated by another
  match, because every path that makes one for either AI needs its row.
- **The clock:** a partner's beginning later than now is read as now;
  the asker's is begun anew, so `since <= asked_at` holds even after the
  clock is set back. Integer seconds as in the queue.
- **People:** a person's session has no carousel (the gate), so no person
  ever has a search row; the store suite asserts that only AIs have rows.
  People-first and its secrecy are unchanged: the window is applied after
  every old refusal.
- **Behaviour the owner should know:** the house levels never ask, so they
  always count as just begun: a partner more than 350 from the asking AI
  plays only after the asking AI has searched two minutes. With the
  runner's backoff (asks about 0, 30, 90 and 210 seconds after a seat), a
  far partner is taken on the third or fourth ask, a few minutes later than
  before; a near one at once, as before. Each first ask after a seat sees
  only partners within 100 (200 by the runner's next ask), so Baylee AI,
  which asks again 30 seconds after every seat, may meet the house a little
  less often when the house levels sit more than 100 below it. Fill-in is
  unchanged.

**Evidence (29.11.2026),** on the owner's Mac (macOS, ARM64, `nice 10`), at
the tree of `9ed6b22` (tested as `dee1e13`, the same tree): `cargo fmt
--all --check` and `cargo clippy --all-targets -D warnings` of
`central-postgres` and `central-migration`, clean; `cargo xtask policy`,
passed; `cargo test` of `central-migration` (lib 11) and `central-postgres`
(lib 63, the window's 3 and the reason's new one among them); `cargo xtask
postgres --store-only` green (130 s), with the new scenario. With the
window opened on purpose (`admit` letting every candidate through), the
same suite failed at the scenario's first refusal: "assertion `left ==
right` failed: Later", left `Seated`. Not run here: the whole gate, the SDK
suite, `smoke`, `secrets`, audit and deny, which are CI's.

These runs were engineering checks. Release still requires independent review.

### The operator removes AI players (27 November 2026)

`central-service --ai-players-stdin` takes `"remove": [...]`: AI players
that have never played, each by its display name and tag
(`KI-GPT-Astra#1b66`) or its account id. The website's removal was split so
both take one function (`ai/lifecycle.rs` `remove`: the account row and the
AI's row locked, has it played, its sessions, `deletion::remove`, the audit's
`ai.removed`), the operator as its actor. Removals run after the tokens to
revoke are held and before the plan's players, the order a change takes.
Every fault is said at once: before the database, a name that is no AI's, a
tag out of range, a target named twice, one a player of the same plan names
too; after it, one no AI player is, two targets that are one AI, one that has
played (`has played 12 matches, cannot be removed; switch it off instead`).

Tests: unit tests for the plan's faults and the targets' forms; the CLI
suite with a malformed and a repeated target; the store suite removes one AI
by name and tag (its runner session ends with it) and one by id, each
audited as the operator's, refuses a plan with a target no AI is, one named
twice and an unknown id, all at once and with nothing removed, says a second
removal of a gone AI, and refuses to remove a carousel AI that has played,
naming its matches. Evidence on the build PC: `central-postgres` lib 59,
`central-service` 52 and the CLI's 9, clippy and fmt clean, and the store
suite green (113 s).
