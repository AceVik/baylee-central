# AI players · design review

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## 8. Threats

| Threat | Control | Check for the adversarial pass |
| --- | --- | --- |
| A person makes their account look like an AI | Only an administrator creates an AI, always as a new account with no password (browser listener, recent password, audited); no path makes a person's account one. The badge comes from `ai_players` and never from a request. People cannot choose the prefixes `KI-` and `AI-`, which an AI may carry. | Every `Ai` request with a person's session is `Rejected`. A name change to either prefix is refused. No reply carries a badge for a person's account. |
| A stolen AI runner token: a person plays people as "the AI" | The token's account list, its lifetime, digest-only storage, an administrator's revocation that ends its sessions at once, the runner's alert, the audit; a runner session makes its runner's requests alone, so no address, reset, recovery or password outlives the revocation (§2) | A revoked token mints nothing and its sessions are gone in the same transaction. A token never mints a session for an account it does not list. A fifth session ends the oldest. Password, reset and recovery flows refuse an AI account. |
| An AI passes as a person | An AI stays after its first match. `kind` and `profile` have no `UPDATE` grant. No own profile change, deletion, administrator role, social request or lobby admission. | Removal after a match is refused. `SetAdmin` on an AI account is refused. An AI account's Join, contact request, whisper and `admit` grant are refused. |
| A ticket that refused AIs meets an AI | AI accounts cannot Join. Fill-in reads the ticket's choice. The carousel pairs AIs only. As a second guard, `matchmaking::candidate` excludes AI accounts. | Every path is tried with a `none` ticket and an eligible AI: no match. An absent field decodes as `none`. |
| An old client gets an AI without a badge | An absent `ai` is `none`, so a protocol `2` ticket never meets one. Protocol `2` replies carry no new field; on its ladder an AI stands by its name alone, which says that it is one only where the administrator kept the prefix (§6, accepted by the owner on 04.12.2026). | A protocol `2` Join waits past 60 s and gets no AI. A protocol `2` board decodes with the old types. |
| Farming a fixed-strength AI | The repeat cost in the choice, the repeat damping (half, then a quarter), the AI's rating falling as it loses, one ticket and 24 joins an hour, a fixed profile, the switch. Since 25.12.2026 a person's loss costs less ([Ranked](../gateways/ranked.md#what-a-loss-costs-a-person)); who really wins half their games against AIs 200 or more below still falls. Since 27.12.2026 a person's win counts at least one point, a repeated one too, and a row of wins a little more ([Ranked](../gateways/ranked.md#what-a-win-counts-for-a-person)) | Policy tests: a person who keeps meeting one AI is offered another when one is near. Settlement tests for repeat damping with an AI seat. |
| Exhausting the AIs | One ticket per person, 24 joins an hour, `max_games`, `global_seats`, a cancel before the claim freeing the slot, the carousel yielding to people, registration's own limits | Parallel fill-ins race for the last slot and exactly one wins. `max_games` holds under concurrency. |
| Exhausting hosts or relays with AI matches, or starving people on the runner's address | `host_reserve`; `global_seats` at most 32; a runner's proven relays leave its address for the runners' own budget (16 an AI account, 32 together, half of the 64 relay slots, 32 dials a minute an account and 64 together, one a seat), decided by Central's ticket alone (record "More AI seats at once") | Fill-in is refused when a host would fall below its reserve. A match between two AIs counts two seats. A person on the runner's address keeps every socket and dial; a socket that proves no runner's gains nothing; the ceilings hold and a closed relay gives back what it held. |
| A dead runner leaves a person stranded | Offers live 45 s. A match the AI never claims becomes void after the 2-minute lease, as today. | Offer expiry. The void and the person's next search. |
| The switch races a fill-in | The switch locks the AI row, and fill-in counts after the same lock. | Interleaved switch and fill-in: no match after the switch commits. |
| Whether an account is an AI, or a person's preference, leaks | Public: kind and label. The administration only: profile, caps, who created it. A person's preference lives only in `ranked_ticket_ai`, in no reply but their own, in no host's work and no public view. `ai_fill_in_at` ignores other people's tickets. | Replies to the opponent, host work and public reads hold no preference. The host's assignment is unchanged; it may ask which seats are AIs (`HostRequest::AiSeats`, public through the badge), which its clock needs (2026-12-02). |
| A fence names another match | The AI branch of `assigned_match` requires the account to sit in the match. `owned` and `RelayRoute` check it as today. | A foreign match's fence is refused. |
| An AI in a protected (replicated) match | Fill-in and the carousel never create `ranked_replicas`. The replicated rules are unchanged. | AI matches are never protected. |
| A rating given to a friend, or a person's set by hand | Only an administrator with a recent password, audited with both numbers; only an AI that is off and in no match; `ai_rating_changes` refers to `ai_players`; never Master or above; no badge or cosmetic (§12) | `SetRating` for a person is `Rejected` and writes nothing, and so does a row written by hand in SQL. It is `Conflict` while the AI is on or its match can settle. |
| A runner, or who looks through it, chooses the deck after seeing the opponent | Central draws, when the offer is made and in the transaction that used it; a renewal keeps the drawn deck; only versions that passed the check are taken (§11) | Thirty renewals keep one deck. Each of 48 matches has the deck that stood before it. A commitment nobody checked is `Conflict`. |
| A prompt or a deck makes the model cheat, or its reason or a card name speaks to a reader | The prompt is an administrator's, added after the seat's rules and replacing none; the model still sees only its own view and the host still judges every action. Names, reasons and problems are bounded single lines, shown as text and given to the assistant as data | A house AI's runner is told no prompt even if a row exists. A reason with a link is refused. |
| One AI's runner reads or changes another's decks | Every statement names the session's own account | A foreign runner's `Deck`, `Recall`, `Checked` and `ChangeDeck` find nothing. |

**Trust in the host.** This design assumed that one operator ran both the
host and the AI. A player choosing such a match trusts that operator with
both roles.

**What is kept.** A person's choice per search is stored with the ticket
(`ranked_ticket_ai`) and goes with it by cascade. AI accounts, their
offers and `ai_matches` go with the account or the match. The audit keeps ids
only. The [published notices](../../legal/README.md) describe the processing terms.

## 9. Migrations, grants, API and the game repository

**The migration**, `m2026MMDD_000053_ai_players` (the next free number when it
is written), creates `ai_players`, `ai_settings` (with its one row),
`ai_offers`, `ranked_ticket_ai` and `ai_matches`. Of the existing tables it
changes only `gateway_sids`: the `ai_seat` column with its default and the
unique indexes of §4. It changes no grant of an existing table. The runtime's
`INSERT` on `gateway_sids` covers the whole table, and the new column gets no
`UPDATE`. The previous binary's startup check names the tables it knows and
their exact grants, and as far as that check shows, it passes over new
tables. So the installer's fallback to that binary should need no rollback
of grants, which after migration 000014 it did ([operations](../operations.md)).
The implementation pass runs the previous binary over the migrated schema to
prove it. The migration is forward-only. Like every migration it is tested for a fresh install, an upgrade from
000052, a failing DDL and privileges
([database development](../operations/database-development.md)).

**The runner token's migration**, `m20261126_000054_ai_runner_tokens` (§2),
creates three tables:

- `ai_runner_tokens`: `id` (UUIDv7), `name` (1 to 64 bytes), `digest` (32
  bytes, unique), `created_by` (an account id without a reference),
  `created_at`, `expires_at` (at most 366 days after it), `revoked_at`,
  `revoked_by` and `last_used_at`;
- `ai_runner_accounts (token_id, account_id)`: a token's fixed list, gone
  with the token or with the account's `ai_players` row;
- `ai_runner_signins`: one row per exchange (token, account, time), indexed
  by token and time for the pruning and by account and time for reading.

Of the existing tables it changes two. `sessions` gains `runner_token`, with
a foreign key `(runner_token, account_id)` into `ai_runner_accounts`
(`ON DELETE CASCADE`), a CHECK that only a native session has one, and an
index; `sessions_one_per_account` (`UNIQUE (account_id, kind)` since
migration 000007) becomes partial, `WHERE runner_token IS NULL`.
`audit_events` gains `ai_runner_token_id`. No grant of an existing table
changes: `sessions` and `audit_events` have table-wide grants, which cover a
new column. The previous binary writes sessions without the column, so they
fall under the old rule, and its startup check passes over the new tables.

**Migration 000055**, `m20261127_000055_ai_operator_fill_in`, comes after 000053
and 000054 ran on test stacks, so neither is edited: it lets a runner token
have no maker (`created_by` drops `NOT NULL`: the operator's) and adds
`ai_settings.fill_in boolean NOT NULL DEFAULT true`. The runtime gains
`UPDATE (fill_in)`. A binary of this branch from before it checks the
settings' grants exactly, so it runs over 000055 only before the new grant
is applied; the previous `main` binary names none of these tables.

**Migration 000057**, `m20261128_000057_ai_global_seats` (28.11.2026, the
record "More AI seats at once"), widens two CHECKs of `ai_settings`, under
the names 000053 gave them: `global_seats` 0 to 32 and `carousel_games` 0 to
16. No row, grant or table changes; the settings keep what was set, so the
deploy's own fallback to the previous binary is safe as long as nobody has
raised them, and they are raised only once the deploy stands. The previous
binary reads the wider values (its read checks no bound; only a change is
checked, and stopping every AI still passes), but counts a runner's relays
against its address and its website refuses to save them: before a fallback
to it, the settings go back to `global_seats` 16 and `carousel_games` 8 or
less.

**Migration 000081**, `m20261225_000081_fill_in_at_once` (25.12.2026, §3), lets
`fill_in_after` be 0, makes that the default and moves a row at the old
default to it. No grant or table changes. The previous binary seats an AI at
once over it too, but refuses to write settings that hold 0
([PostgreSQL](../operations/migrations.md#an-ai-at-once-migration-000081)).

**The runtime's grants**, exact, in `ops/grants.sql` and the startup check
(`accounts/grants.rs`):

| Table | Grant |
| --- | --- |
| `ai_players` | `SELECT, INSERT, DELETE`; `UPDATE (label, enabled, max_games, daily_games, changed_at, changed_by)`. `kind`, `profile`, `set_at` and `set_by` are never updated. |
| `ai_settings` | `SELECT`; `UPDATE` of every column except the key, `fill_in` (000055) among them |
| `ai_offers` | `SELECT, INSERT, DELETE`; `UPDATE (session_digest, commitment, renewed_at, expires_at)` |
| `ranked_ticket_ai` | `SELECT, INSERT` |
| `ai_matches`, `ai_match_houses` (000080) | `SELECT, INSERT` |
| `ai_searches` (000058) | `SELECT, INSERT`; `UPDATE (since, asked_at)`. No search is deleted but with its account. |

**The search window's migration**, `m20261129_000058_ai_searches` (§7, "The
search window"), creates `ai_searches (account_id, format, since,
asked_at)`, one row per AI and format, keyed by the account with cascade,
and two indexes on `ranked_matches` by seat, format and creation time. It
changes no existing row, column or grant.
| `ai_runner_tokens` | `SELECT`; `INSERT (name, digest, created_by, created_at, expires_at)`; `UPDATE (revoked_at, revoked_by, last_used_at)`. No token is deleted. |
| `ai_runner_accounts` | `SELECT, INSERT` |
| `ai_runner_signins` | `SELECT, INSERT, DELETE` |
| `ai_setups` (000076) | `SELECT, INSERT`; `UPDATE (revision, cards_per_day, colours, card_sets, forbidden, read_revision, read_at, problem, problem_at)`; nothing reads `cards_per_day` since 000080 |
| `ai_exchange_rules` (000080) | `SELECT, INSERT, DELETE`; `UPDATE (after_loss, after_drop)` |
| `ai_names` (000080) | `SELECT, INSERT`; `UPDATE (wanted, ideas)` |
| `ai_deck_reserves` (000080) | `SELECT, INSERT`; `UPDATE (cards)` |
| `ai_decks` (000076) | `SELECT, INSERT`; `UPDATE (name, version, in_draw, removed_at)`. A removed deck stays. |
| `ai_deck_versions` (000076) | `SELECT, INSERT`; `UPDATE (checked_at, commitment, earlier, problems)`: the cards never change. |
| `ai_guidance` (000076), `ai_rating_changes` (000077) | `SELECT, INSERT` |
| `ai_offer_decks`, `ai_minds` (000076) | `SELECT, INSERT, DELETE` |
| `ai_templates` (000076) | `SELECT, INSERT, DELETE`; `UPDATE (name, cards, seen_at)` |

**The setup's migrations** (§11, §12) only add tables, so the previous binary
starts over them and plays on: `m20261222_000076_ai_setup` creates
`ai_setups`, `ai_decks`, `ai_deck_versions`, `ai_guidance`, `ai_offer_decks`,
`ai_minds` and `ai_templates`, and `m20261222_000077_ai_rating_by_hand` creates
`ai_rating_changes` and writes the trigger `ranked_player_earned` anew with a
condition; its function stays. Under the previous binary an offer keeps the
deck that was drawn last, since that binary draws none.

**Central's crates:**

- `central-api`:
  - `AiOpponents` on `SeatRequest::Join`;
  - `ranked::Request::Ai` with `Offer`, `Work` and `Carousel`, and
    `MAX_GAMES` (16), the bound of `max_games` and of `Work`'s list, and
    `MAX_GLOBAL_SEATS` (32) and `MAX_CAROUSEL_GAMES` (16), the bounds of
    `global_seats` and `carousel_games` (000057);
  - `AiBadge` and `AiKind` and the fields of §6;
  - the `AdminRequest`s of §5 and their answers, `CreateAiPlayer`,
    `SetAiPlayer` and `RemoveAiPlayer` among them;
  - `PROTOCOL_VERSION` `3`;
  - `ai_runner`: the token's text form (`bat_`), its bounds
    (`MAX_SESSIONS` 4, `MAX_ACCOUNTS` 16, `LIVE_TOKENS` 32, `TOKENS_PER_DAY`
    32, `LISTED_TOKENS` 64, `EXCHANGES_PER_HOUR` 12), `validate_new` and
    `AiRunnerTokenInfo`;
  - `wire::Request::AiRunnerSession` and `wire::Response::AiRunnerSession`;
  - `AdminRequest::AiRunnerTokens`, `CreateAiRunnerToken` and
    `RevokeAiRunnerToken`, answered with `AdminAnswer::AiRunnerTokens` and
    `AiRunnerTokenCreated`.
- `central-postgres`:
  - `queue.rs`: the fill-in call and the refusal of an AI's Join;
  - `matchmaking.rs`: AI accounts left out of `candidate`, a second
    guard;
  - `ranked/fill_in/`: the eligibility query and `policy.rs`;
  - `ranked/ai.rs`: the runner's requests;
  - `streams.rs`: the `assigned_match` and `held_sid` branches of §4;
  - `admin.rs`: the requests and the `Action`s;
  - `ai/lifecycle.rs`: an AI account's creation (the sealed credential),
    its change and its removal;
  - `terms.rs`: `session_gate`, the terms and whether the account is an AI
    in one statement;
  - `boards/standings.rs`, `boards.rs`, `profiles.rs` and `participants.rs`:
    the badge;
  - the store's refusals of §2: `discover`, `credential`, `issue_session`,
    `RESETTABLE` (every reset), `OBJECT_ACCESS`, `appoint_admin`;
  - `ai_runner.rs`: the exchange, and the administration's list, making and
    revocation of runner tokens, and `relay_runner`, whose relay a
    socket ticket is (000057's record);
  - `grants.rs`.
- `central-identity`: the exchange's dispatch (native listener, no bearer),
  each AI account's 12 exchanges an hour, the administration's AI and
  runner token requests (a removal's sessions told to their push sockets),
  and `ai_gate.rs`: what a runner session may do (§2), applied in
  `dispatch`, `require_terms`, the push socket's dial and a picture's
  admission.
- `central-http`: protocol `2` and `3`, the version passed to the reads,
  the exchange's address budgets (60 an hour, and no store asked after 30
  refusals in an hour), and the runners' relay budget (`ws/runners.rs`,
  000057's record).
- `central-client`: the runner's calls, Join's `ai`, and
  `ai_runner_session`, which answers a `Session` without a master key;
  `Work`'s answer is checked against `MAX_GAMES`.
- `central-web`: the administration's AI page, and the badge on the player
  page and the boards.
- Docs: `ranked.md`, `administration.md`, `operations.md` (the credential
  runner tokens, seasons), the draft of the privacy notice, and the
  threat model.

**The game repository** pins `central-api` and `central-client` by git
revision. It changes in step:

- The pin bump comes as a step of its own and brings the new
  `PROTOCOL_VERSION`. Struct literals of the changed types need the new
  fields.
- Client:
  - Join's `ai`: `local`, or `none` when "Nur Menschen" is on;
  - the countdown from `ai_fill_in_at`;
  - badges from `opponent_ai`, `Participants.ai`, `Row.ai` and
    `Profile.ai`.
- Seat agent: the ranked runner. It exchanges its runner token for a
  session per AI account, renews it and rolls over to a new one before the
  cap. It offers decks and polls `Work`. For
  each match it accepts the host's terms, approves the host and opens the
  ranked socket. It reconnects after a restart.
- The gateway and the engine server change nothing in Stage 1. An AI seat is
  an ordinary ranked seat.
- Order:
  1. Central: the migration, the grants, and a binary that accepts `2` and
     `3`.
  2. The pin bump and a client release.
  3. An administrator creates, names and enables the AI account on the
     website and makes a runner token for the runner's machine.
  4. The runner starts.

## 10. Open questions for the owner

1. **The wire default.** An absent `ai` on Join means "no AI", so an old
   client never meets an AI it cannot label, against the brief's "humans
   only, default off". The client's switch keeps its default. *Recommended:*
   as designed.
2. **The fill-in choice** (still open in the concept). *Recommended:* the
   proposal of §3: queue distance plus 140 per recent meeting, free kinds
   first within 100, a model only while its daily cap has room. It is one
   function and can be swapped.
3. **AI display names.** *Recommended:* the prefix `KI-` for every AI's name,
   with `KI-` and `AI-` reserved from people. The concept's names become
   labels. *Changed by the owner, 04.12.2026:* the prefix is no longer
   required; the badge marks an AI, and the prefixes stay reserved (§6).
4. **How the runner signs in.** *Decided by the owner, 26.11.2026:* AI
   runner tokens per machine, no passwords, no address allowlist (§2).
5. **Calibration and seasons.** A season has been open since migration
   000035, and no tool ends one or opens another. *Recommended:* calibrate in
   the current test season with fill-in off. Then an operator command
   (reviewed, Stage 2) ends it and opens Season 1. The AIs' ratings carry
   over as everyone's do.
6. **A recent password to switch an AI off.** Every administration change
   needs one today. *Recommended:* exempt switching off (one AI, or
   `global_seats = 0`). It only reduces exposure and is still audited.
   Switching on, creating and every other change keep the rule.
7. **Starting numbers.** *Recommended* until the speed check and load
   measurements exist: `max_games` 4 for house levels, `global_seats` 8,
   `host_reserve` 2, `drain_minutes` 120, `fill_in_after` 60 (*changed by the
   owner, 25.12.2026:* 0, §3).
8. **Retiring protocol `2`.** *Recommended:* one client release after the
   badges ship. Until 04.12.2026 AI names carried the prefix for it; since
   then a new AI's name need not (§6).
