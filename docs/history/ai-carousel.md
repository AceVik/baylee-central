# AI players · matchmaking review

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## The carousel (27 November 2026)

Built on branch `claude/ai-players-carousel`, as §7 says:

- **`central-api`**: `ai::Request::Carousel { format }`, answered with
  `ai::Response::Seated { assignment }` or `Unseated { reason }`, where
  `Unseated` is `off`, `offer`, `tomorrow` or `later`. All of them keep
  `deny_unknown_fields`. `ranked::Response::omit_ai` passes the runner's
  answers whole, as before: only a runner asks for them, and a runner speaks
  protocol 3. The comment there says so now.
- **`central-postgres`**: `ranked/carousel.rs`, the request, and
  `ranked/carousel/reason.rs`, the decision as a pure function of what was
  counted. Fill-in's match writing is shared (`fill_in::write`, `coin`,
  `Arranged`). `routing::room_single` reads a host's room without a lock.
  `Work` and the carousel's seat build the assignment with one function.
- **`central-identity`**: the gate allows the request to a runner session,
  and it needs Central's terms, as an offer does.
- **`central-client`**: `Session::ai_carousel(transport, format)`, which
  answers the seat or the reason. `ai_responds` takes a seat only for this
  account, in the format asked for and against an AI, and any reason.
- No migration and no new grant. The runtime's grants of migration 000053
  cover every statement: `ai_matches` `INSERT`, and the row locks under the
  column `UPDATE` grants fill-in already relies on.

**Design notes** (the first pass):

- The answer says when asking again can help, and no more. A waiting person
  is one cause of `later` and never a reason of its own, so a runner token
  in the wrong hands is never told that people search; a seat shows only
  that nobody waited at that moment. That is the rule `ai_fill_in_at` keeps
  between people.
- People first means any person's waiting ticket in the format and the open
  season, whatever it accepts and of either kind. No ticket is locked: a
  person who joins a moment later is paired by the queue as before.
- The partner is chosen by `fill_in::policy::order`, with the asking AI in
  the person's place: its queue Elo, and the two AIs' meetings in six hours,
  so one pair does not meet every time while another is near. A language
  model may be a partner. On a near tie the free kinds come first, as in
  fill-in.
- `global_seats` must have room for two seats. The match takes a single host
  that offers a compatibility digest, as fill-in does for the live client's
  searches, and it gets no replica.
- `daily_games` counts every row of `ai_matches`, so a model's carousel games
  count without a rule of their own.
- Calibration: no switch keeps fill-in off on its own (§7). The pass added no
  migration; the smallest change is in §7.

**Implementation checks** (the second pass):

- Locks, in the order §7 gives. While it holds the settings, the carousel
  waits for no row another request holds, except to share the offers, which
  only a session's end changes.
- Bounds: at most 64 candidates (fill-in's query), four tries, and a fixed
  number of statements for each. A runner that asks in a loop takes the
  settings only while a partner and a host's room exist. Once the caps are
  full, it is refused without a lock.
- The answer names the AI's own seat and the opponent's public badge. No
  secret, token or person's data is read into it or logged.
- No `unsafe`. Every crate keeps `forbid(unsafe_code)`.

**Adversarial checks** (the third pass):

- The store suite (`tests/support/accounts/ranked/carousel.rs`, four AIs:
  three house levels and a model capped at one game a day). Each refusal is
  followed by the same request with its one cause gone. The carousel is off
  as installed. A person's session is refused. An AI without an offer is
  told to offer first, and one offer alone finds nobody. A person's waiting
  ticket, even one that refused AIs, stops it. Then the two offers make one
  match with both seats AIs, `arranged = 'carousel'`, `ai_seats = 3`, the
  offers' decks, no replica and no ticket, and the partner's `Work` lists
  it. Each of these refuses: `carousel_games` reached; `global_seats` with
  one seat left (`later`) and with one seat in all (`off`); a host at its
  reserve; the asking AI's and a partner's `max_games`; a partner whose
  account row another transaction holds for update; the model's
  `daily_games`, which its carousel game fills; partners switched off with
  their offers standing; the asking AI switched off; `carousel_daily`. Two
  AIs that ask for each other at once for the last slot (the carousel's
  last live match, then each one's last game) make exactly one match in
  each of four rounds, and neither request fails. Five carousel matches
  between the same two AIs, from level ratings and played through the
  host's grants, claims, start and finish, gain 12, 12, 6, 6 and 3 points:
  the same as five matches between two people, so the third and fourth
  meeting count half and the fifth a quarter. The administration takes the
  calibration's settings and refuses `carousel_games` 9 and `carousel_daily`
  10,001.
- The SDK suite (`central-client/tests/support/ai_runner.rs`), over the real
  listeners: the carousel waits for the terms as an offer does, and after
  them answers `off` as installed.
- Fault injection, each on the build PC and undone after the run. Ignoring the
  waiting person: the suite stops where a match was made while she waited.
  No count after the locks: the race makes two matches for the last slot.
  The account keys left out of the row lock: the request for the held
  partner waits for the lock until it fails with `Unavailable`.
- Found and fixed in this pass: the carousel and a runner's exchange could
  deadlock. The exchange holds the AI's account row for update and may end
  its oldest session, whose offer the carousel holds for share. The match's
  foreign key then waits for the exchange, and the exchange for the match.
  The carousel now shares both account keys in its row lock and skips an
  account an exchange holds.

**Evidence (27.11.2026),** on the build PC (Linux, 24 cores): `cargo test` of
`central-api` (200), `central-client` (28 and 5), `central-identity` (161)
and `central-postgres` (54), green; `cargo clippy --all-targets -D warnings`
over the same four crates and `cargo fmt --all --check`, clean;
`cargo check --all-targets` of `central-http` and `central-web`, clean.
`cargo xtask postgres --store-only`: green in 114 s with the carousel's
suite. `cargo xtask postgres`: green, the SDK suite in 161 s, the store
suite in 112 s, the Tower access and Tower awards suites in 2 s each. The
three injections above, applied one after the other, each made the store
suite fail as described; the full run above came after the last was undone,
with all three gone. A check of the whole workspace
stopped at the picture codec's build script, which needs `nasm` and finds
none there, so `central-service` and the web server, which link it, were
not compiled; neither names the runner's requests or answers.

## The website, the operator's command, fill-in's switch and the runner's results (27 November 2026)

- **The website** (`central-web`): the AI label (a mark by kind and the
  badge's text, the kind in words for screen readers) beside every AI
  account's name the site shows: the public player page, a chat mention's
  preview, the administration's account list and account page (no role or
  reset code is offered for an AI), the reset-code search and the audit's
  tables, which name the eight `ai.*` actions. The administration's page
  `/account/admin/ai` lists the AI players and creates, changes, switches
  and removes them, holds the settings for every AI with "stop every AI",
  and makes, shows once and revokes runner tokens. The site renders no
  ranked board, so the board filter has nowhere to go there yet; a client's
  board takes it (§6). The chat's people search finds no AI at all (below).
- **The operator's command** (§5, [operations](../operations.md) §"AI
  players"): `central-service --ai-players-stdin`, `ai/operator.rs` in the
  store. The administration's change functions were split so that both
  paths take one: `lifecycle.rs` `create` and `change`, `ai.rs` `switch` and
  `write_settings`, `ai_runner.rs` `make`, `revoke` and `listed`; each
  audit writer takes an actor that may be none, the operator. A plan's
  locks follow the administration's and fill-in's order: the
  administrators' rows, the settings' row, the revoked tokens and their
  sessions, the AI accounts and rows, the new token.
- **Migration 000055** (§9): a token without a maker, and fill-in's switch.
  000053 and 000054 are not edited, since test stacks ran them.
- **`Work`'s results** (§4): `finished`, the last day's receipts of the
  account, at most 32, newest first.

Design pass for these, in short. Assets: the AI accounts' integrity, the
runner token's secret, the settings, the people's queue. Callers: the
operator, holding the migrator login; an administrator at the same time; a
runner. Invariants: the operator's command can do nothing the page cannot,
through the same code, with the same checks and audit; a plan is whole or
nothing; the token's text appears once, on standard output, after the
commit, and nowhere else; anything that could name two things is refused;
no edited migration.

Implementation pass. The plan's own bounds are checked before the
database is asked (`checked`: settings, distinct tags and names, the token's
name, lifetime and list, a secret exactly with a token). A player is named
by its display name and tag together: neither taken creates it, both on one
AI of the same mind reports or changes it, and a tag a person or another AI
holds, the name under another tag, or another kind or profile refuses the
plan. A token's accounts are named by display name and each must name one
AI; a live token of the same name refuses it, so rotating revokes the old
one in the same plan. The command reads its input as `--appoint-admin-stdin`
does (the login in the JSON, never an argument; unknown fields refused),
answers one refusal line that echoes nothing, writes what it did to
standard error and the token's text alone to standard output. A listing
goes alone and prints no digest or text.

Adversarial checks, as run. The store suite (`ai_operator.rs`): one plan
creates a switched-on AI with no password, writes calibration's settings
and a working token whose maker is none, and audits each change with the
operator as the actor; the same plan again reports it, a new label changes
it; six ambiguous or wrong plans (the tag under another name, the name
under another tag, a person's tag, another mind, a token for a name no AI
holds, a second live token of one name) and an unknown revocation are
refused whole, and the new player each also asked for is not there
afterwards; an operator's revocation ends the token's session in its
transaction, and the listing shows the token as the operator's and revoked.
Unit tests: the plan's bounds (ten wrong plans), settings left out stay,
the input's shapes (a listing alone, unknown fields refused, the id's
forms). The CLI suite: the mode is listed, refuses an extra argument
without echoing it, and refuses empty and wrong input with its one line and
no secret. The carousel suite: after five carousel matches each runner's
`Work` lists the five with their results and the same deltas as the
receipts. Fill-in's switch reads again under the settings' lock.

**Evidence (27.11.2026),** on the build PC (Ubuntu, x86-64), never this Mac:
`cargo test` of `central-api` (200), `central-client` (28 and 5),
`central-identity` (161), `central-web` (172), `central-migration` (8),
`central-postgres` (lib 56), `central-service` (lib 51, CLI 8);
`cargo clippy --all-targets -D warnings` over those crates and `cargo fmt
--check`, clean; `cargo xtask postgres --store-only`, green.

## The adversarial pass over the whole pull request (27 November 2026)

A second agent reviewed the branch against `main` read-only, given the code
and the design but not the implementer's conclusions, attacking each area as
an internet caller, a person, the holder of a stolen or revoked runner token,
a runner session, a host and an administrator overstepping. Nothing high.
What it found, and what changed:

- **Medium: people could find, contact, block and invite an AI.** The social
  lookups (`by_tag`, which groups and contacts take, and the search) read
  enrolled accounts, which an AI is by design, and their replies carry no
  badge. Now an AI answers there as an unknown tag (`NO_AI`), so no contact,
  block or group row ever names one; the store suite shows a person finding a
  person by tag and finding no AI by tag or search, and a contact request or
  block of an AI refused.
- **Low: `ai_players` kept its `DELETE` grant** from the interim path; no
  statement deletes from it (an account's removal cascades as the table's
  owner). Revoked (`ops/grants.sql`, the startup check), so a runtime bug
  cannot turn a played AI back into an account that a reset code could give
  a password.
- **Low: fill-in did not ask "people first" again under its lock.** A person
  who joined while a fill-in waited for the settings' row could watch an AI
  take the lonely ticket. It asks again after the lock now, as the carousel
  does.
- **Low: the exchange's hourly budget was check-then-act.** Exchanges sent at
  once all passed it. An exchange now counts from before the store is asked
  until it ends (a guard, also when the caller hangs up), and spends the hour
  only when it minted a session; a unit test fills the hour with twelve at
  once.
- **Low: an expired token's sessions renewed for up to 12 hours.** A session
  is now minted and renewed never past its token's expiry, and an expired or
  revoked token's sessions renew no more (§2).
- **Low: the operator's plan locked in the exchange's reverse order.** It
  holds the tokens to revoke before any AI account now and ends their
  sessions after the accounts.
- **Low: people could choose `KI_` and `AI_` names.** The prefix check reads
  `_` as `-`, as the reserved names do.
- **Low: an older binary serves runner sessions as ordinary ones.** The
  operations runbook says to end them before running one by hand.
- **Low: fill-in could deadlock with an exchange** (the offer held, then the
  match's foreign key waiting for the account the exchange holds). Fill-in
  shares the AI account's key with `SKIP LOCKED` under its row lock, as the
  carousel does.
- **Nit:** a connection that failed to close after the operator's commit
  made the command say nothing changed; it says what was applied now.

What it found sound, and checked: the exchange's lookup, constant-time
compare and single refusal, its races with revocation and removal, the cap
of four across tokens; the gate's exhaustive table and that every refused
request reaches a check before any early return; that no AI can hold a
browser session or a password by any path; consent, caps and switches read
after their locks; protocol 2's omissions; the operator command's secrets and
atomicity; the website's escaping and that the token is shown once; the
migrations' partial indexes and CHECKs.

This review and the passes above are the implementing agents' engineering
passes, not an independent audit; the owner's release gates still apply.

**Evidence after the fixes (27.11.2026),** on the build PC at the tree of
`832fe749`: `cargo xtask postgres` green (the SDK suite 162 s, the store
suite 97 s, both Tower suites 2 s), `cargo test` of `central-api` (201),
`central-identity` (161) and `central-service` (51 and the CLI's 8), clippy
`-D warnings` over `central-api`, `central-postgres`, `central-identity`
and `central-service`, `cargo fmt --check`. The website's browser specs
(CI's `site`) had failed at `eb6504e6` on two things of this branch: the
German navigation's list lacked the AI page, and the reset page's stand-in
Central refused the AI read; both are in `832fe749`.

After the review's second reading (27.11.2026): a fill-in also seats no AI
whose offer's session would end, by its token's expiry, within
`drain_minutes`, as it already did for the session's 12 hours; the store
suite mints a session under a token with ten minutes left (it gets ten, and
a renewal stays within them), renews none and mints none once the token has
passed, and the social check's control asks a person for contact. On the build PC
at that tree, in a fresh build directory: `cargo xtask postgres` green (SDK
155 s, store 110 s, Tower 2 s each).

**The operator command's faults (27.11.2026),** after the dress rehearsal on
the laptop, where a display name of 17 characters refused a plan with no more
than "rejected". The command now says every fault of a plan at once, each in
its place (`players[3].display_name "KI-DeepSeek-Flash": 17 characters, at
most 16`), before the database is asked, by the same rules the
administration takes (`operator/faults.rs` `plan_faults`, a unit test holding
it to `AiPlayerSettings::valid`, `AiSettings::valid` and `validate_new`);
what only the database shows (a tag a person holds, a name under another
tag, another mind, an unknown token account or id, a live token's name)
names its place too (`PlanFault`). A login that is no login is said so and
never quoted: the input is read a second time with the login read past
unseen. The network-facing requests keep their one `Rejected`. Evidence on
the build PC: `central-postgres` (lib 58), `central-service` (51, the CLI's 9: a
new test sends six faulty plans, a bad login and an empty input, and finds
every fault once, the refusal last and no canary of the login), clippy and
fmt clean, the store suite green (95 s; each refusal of the operator's
suite names its place).
