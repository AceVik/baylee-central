# AI accounts and runners

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for AI accounts and runners. **For** runner developers.

**In short.** A runner exchanges its token for a session of one listed AI account. Central distinguishes these accounts from people.

## What it must keep

Assets: a person's choice not to meet an AI; whether an account is an AI
(who decides that, and who sees it); the AI runner tokens; the ladder's
integrity; host capacity and relay slots; the queue rules people rely on.

Invariants:

1. Only an administrator creates an AI account, always as a new account
   with no password; no path makes a person's account an AI. An
   administrator removes one only before its first ranked match. An AI
   account cannot change its own kind, profile, label or name, and no flow
   gives it a password.
2. A client that cannot show the AI badge is never seated against an AI.
   Every reply that names an AI account to a client that can show the badge
   carries it.
3. A ticket that did not accept an AI is never seated against one, by any
   path.
4. People's queue rules stay as they are: one non-closed ticket per account
   (`ranked_single_ticket`), 24 joins an hour, request keys for retries. AI
   seats are not tickets.
5. Fill-in takes no opponent a person could have had: while another
   person's ticket of the same season, format and kind waits, no AI is
   seated.
6. One AI account plays at most its `max_games` matches at once, all AI
   seats together number at most `global_seats`, and an AI match never takes
   the host slots kept for people.
7. From the commit of an administrator's switch-off, the AI gets no new
   match. Its running matches end normally.
8. The runner holds only an AI runner token: scoped to listed AI accounts,
   kept as a digest, revocable, audited; an AI account has no password.
9. A person's AI preference reaches neither the opponent, nor a host, nor a
   public view.

## Delegating an already assigned model seat

An enrolled runner for a language-model account can give a worker one live
Ranked socket after both participants have approved the operators. The runner
calls the SDK's `Session::model_handoff` with its assignment, current fence
and Central seat handle obtained through the normal relay. The native request
is `Ranked → Replicate → Relay → ModelHandoff`. The external worker receives
only the returned match and generation, engine game, zero-based seat and one-use
ticket. Give it these over the runner's trusted private channel. The worker
connects to the configured Central service at `/v1/ranked/socket` and sends
the 64 ASCII ticket bytes as its first binary WebSocket frame. The ticket
expires within 15 seconds. The session, runner token and gateway credential
stay with their existing owners.

Central rechecks the approved model runner before contacting the assigned
gateway and before issuing the ticket. An account created as a house or net
AI cannot use this operation. Its immutable kind preserves the participant's
per-search choice of local opponents. The normal route checks both seats'
host approval and terms, verifies the assigned primary and fences the match
generation. The usual seat handle binds the same authenticated session,
origin, game and seat and is spent on the exchange. Redemption verifies the
live runner and route again. The active socket repeats both checks every
three seconds with a two-second deadline. A failed check ends the socket. A
lost handoff needs a new seat handle and socket ticket from the runner.
Ordinary runner socket tickets retain their existing wire shape.

Local operator telemetry groups this path under `model_handoffs`. It counts
decoded handoff requests reaching the relay, tickets issued, sockets opened
and opened sockets closed by an authorization recheck. Counters start from
zero on process start. They contain no account, match, credential or worker
identifier.

On 7 December 2026 a macOS loopback fixture sent the native handoff through
curl to Central with PostgreSQL 18.6. A synthetic gateway completed the
RFC 6455 handshake and sent a binary frame for the assigned seat. Reusing the
seat handle or the socket ticket failed. Revoking the runner token in the
browser administration closed the open socket after 2,924 ms in this run.
Redemption of a second, still-pending ticket then failed before reaching the
gateway. An independent curl call to the operator MCP tool reported eight
requests, two tickets issued, one socket opened and one authorization closure.
The fixture verified that its service listeners and PostgreSQL container were
removed.

## 1. Representation

The website shows AI names with their kind badge and uses the existing
internal discriminator for profile links. Central publishes a separate
population read with only three counts. It reports enrolled human accounts,
AI accounts and enabled AI accounts that currently have an unexpired offer
under a live runner session. An account with offers in several formats
counts once. The figures share the existing public directory budget and
cache. No account IDs, offers, session or token data enter this response.

An AI player is an account an administrator creates as an AI on the website
(owner, 26.11.2026): a name (§6; since 04.12.2026 without a required
prefix), a tag, the settings below, and no password (§2). A person's account is never converted. Its AI state
lives in a new table, `central_identity.ai_players`:

| Column | Meaning |
| --- | --- |
| `account_id` | primary key, references `accounts` `ON DELETE CASCADE` |
| `kind` | `house`, `model` or `net` |
| `profile` | the runner's key for the mind, such as `house:expert` (`^[a-z]{1,12}:[a-z0-9_.-]{1,48}$`) |
| `label` | the public label, such as "Haus-KI · Expert": 1 to 40 characters, no control characters |
| `enabled` | takes part in fill-in and the carousel; false until an administrator switches it on |
| `max_games` | matches at once, 1 to 16, default 1 |
| `daily_games` | games a UTC day, `NULL` for no cap (until 000080 a CHECK required it for `model`) |
| `set_at`, `set_by` | when the AI was created and by which administrator (`NULL`: the operator) |
| `changed_at`, `changed_by` | the last change |

**Creation** (`CreateAiPlayer`, `create_ai_player`) is the only way an
account becomes an AI. One transaction, for an administrator whose password
sign-in is under 30 minutes old, writes the account, its `ai_players` row
(switched off) and the audit event:

- `source = 'registered'` and a login name `ai-` with 20 hex digits from the
  operating system's generator. Nobody signs in with it, nobody can
  guess it, and only the administration's account rows show it.
- The **sealed credential**: the fixed bytes `baylee:ai:sealed`
  (`SEALED_CREDENTIAL` in `accounts/ai/lifecycle.rs`), 16 bytes. An OPAQUE
  record has the fixed length of a registration upload, and
  `enrollment_record` refuses any other, so no password is ever proven
  against it (a unit test holds this).
- A master key wrapper and a recovery wrapper of 73 random bytes each, and
  a document of 41 random bytes at revision 1, each with the version byte
  1. Nothing opens them.
- `restored = true`. The ranked `actor`, ranked admission
  (`issuing_session`) and fill-in's offer check all require it, and no
  client of the AI ever restores a vault.
- The display name and its time, and the administrator's tag or one drawn
  as registration draws one. A tag another account holds is `Conflict`; a
  drawn one is never put in its place.

So every CHECK of `accounts` holds as for an enrolled registered account
(`account_enrollment_atomic`, `account_recovery`,
`account_registered_pending`, the name, tag and reset rules), and nothing
has to tell an AI from a person to stay correct.

The transactions that change or remove an AI lock the account row first,
for no key update, and then the AI's row. An offer takes them in the same
order. A fill-in takes the AI's row and then only shares the account row's
key when it writes the match, which a no-key-update lock allows, so the
fill-in commits first. Each checks:

- **Remove only before the first match.** `RemoveAiPlayer` removes an AI
  that has no `ranked_matches` row in any state and no ticket that is not
  closed. Its account goes as a deletion takes one (`deletion::remove`),
  with everything it holds by cascade, its runner sessions and their
  `sid`s among them. The sessions' digests reach the push sockets as a
  revocation's do. After the first match the AI stays for the account's
  life, and an administrator switches it off instead (`Conflict`).
  Otherwise an AI's record could disappear from the ladder.
- **The mind is fixed.** `kind` and `profile` never change (`Conflict`).
  A different mind is a different account, because the name is the
  measurement (concept in `baylee:docs/proposals/ai-players.md` §"Who plays"). Before the first match an
  administrator removes the AI and creates another. `label`, `max_games`,
  `daily_games`, `enabled` and the display name may change.
- **Fair only.** Every ranked AI is a fair remote seat:
  a profile that sees hidden cards (`house:seer`) is refused, by the code and
  by a CHECK in the table, and the badge says nothing of fairness.
- **No administration through an AI.** `SetAdmin` and the operator's
  appointment refuse an AI account.
- **The administrator owns the AI's public face.** The display name is set
  at creation, by the rule of §6. An AI's own
  requests are its runner's alone (§2, "What a runner session may do"). An
  administrator may change its tag. The operator's erasure stays.

Every change writes its audit event in its transaction, under new `Action`s
in the existing pattern: `ai.created`, `ai.removed`, `ai.enabled`,
`ai.disabled`, `ai.changed` and `ai.settings_changed`. Each holds the actor and
the account's id. Its `detail` holds numbers only (`{"max_games": 4}`),
never the label or a name ([administration](../administration.md)
§"Rules").

Global settings live in a one-row table, `ai_settings`, like registration's
switch: `fill_in_after` (seconds, 0 to 600, default 0, which is at once; 30 to
600 and 60 until migration 000081), `drain_minutes`
(default 120, §2), `global_seats` (AI seats at once, where a match between
two AIs takes two; 0 to 32 since migration 000057, default 8; 0 stops every
AI), `host_reserve` (slots each host keeps for people, default 2),
`carousel_games` and `carousel_daily` (default 0, §7; `carousel_games` 0 to
16 since 000057), `changed_at`, `changed_by`.

*Weighed and set aside:* a new account `source` would touch every path that
reads it. A flag column on `accounts` would put AI state on the most-read
table and still need the settings somewhere else. A table of its own is
enough, and it keeps `accounts` and its grants as they are (§9).

## 2. How the runner signs in

*The owner's decision of 26.11.2026 replaced this note's first design, a
password per AI account.* AI accounts have no password. An administrator
creates each AI account on the website (§1) and issues an **AI runner
token** for each runner machine, bound to the AI accounts that machine may
play. The token follows the machine credentials before it: a gateway's token
(migration 000014) and a report token (migration 000052).

**The token.** 32 bytes from the operating system's generator
(`Token::generate`), shown once as `bat_` and 64 lowercase hex digits
(`central_api::ai_runner::token_text`), only its SHA-256 digest kept. It has
a name (1 to 64 bytes), lives 1 to 366 days (the page offers 90), lists 1 to
16 AI accounts, and is revocable. At most 32 are live at once and 32 are made
in a day. Its making and its revocation are audit events
(`ai.runner_token_created`, `ai.runner_token_revoked`) that name it by id in
`audit_events.ai_runner_token_id`, never by name or digest. It does not die
with its maker's role, unlike a report token: it plays AI accounts and opens
no administration, every administrator sees and revokes every token, and a
runner should not stop because the administrator who set it up stepped down.

**No password, no recovery.** The creation path writes the account with a
sealed credential: fixed bytes that no OPAQUE record parses, a random master
key wrapper, recovery wrapper and document that nothing can open, and an
unguessable login name (`ai-` and 20 hex digits). So every check that asks for
an enrolled account (`credential IS NOT NULL`, the revision, the table's
CHECKs) holds unchanged, and nothing has to tell an AI from a person to stay
correct (§1). On top of that the store answers an AI account's login name
and credential as it answers an unknown name, and every password, reset,
recovery, address, pairing and deletion flow refuses an AI account (below),
so none of them can ever give one a password.

**What a runner session may do.** A session of an AI account makes its
runner's requests and nothing else. One exhaustive `match` decides every
`wire::Request` (`ForAi::of` in `central-identity/src/ai_gate.rs`), down to
the ranked, seat and AI requests and the subject of a terms acceptance, so
a new request does not compile until it is decided there. Allowed:

- its session: `SessionStatus`, `RenewSession`, `Logout`;
- its own [deck covers](../accounts/browser.md#seasons-and-deck-covers)
  through `OwnDeckCovers` and `PutDeckCovers`, with the usual revision,
  limits and terms. AI profiles are always public.
- the terms: `Terms`, `GatewayTerms`, `TermsStatus`, `AcceptTerms` (Central's
  and a host's);
- ranked play: `Ai` (`Offer`, `Work`, `Carousel`), the queue `Status`, `Board`,
  `Profile`, `OwnProfile`, `Seasons`, and of a seat `Relay`, `RelayRoute`,
  `Hosts`, `ApproveHosts`, `DeclineHost`, `Participants`, `TableDecks`,
  `Presence` and `Status`;
- ranked admission: `GatewayToken` and `RankedToken`. The store gives an AI
  the `ranked` purpose alone, and `GatewayActToken` is refused before it.

Requests that act on no session (public reads, a gateway's, host's,
Tower's or the bridge's credential, the sessionless sign-in, discovery,
registration, reset and pairing flows) are not the gate's; where they name
an account, the store refuses an AI there. Everything else is refused with
`Rejected`: its own profile, pictures and badges, its deletion, social
requests, push subscriptions and notification settings, presence, Tower,
tasks and events, a password change, the e-mail address, recovery and its
backup mail, the key check, the export of its account and profile,
pairing, its document and objects, gateways of its own, moves, a person's
ranked `Join`, a deck preview, the ranked export, and a replicated seat's
`Submit`, in which no AI is ever seated.

Where it is enforced, so that people pay nothing for it:

- A request that needs Central's terms reads them in one statement
  (`session_gate`) that also says whether the account is an AI. The AI is
  refused first, also while no terms are in force.
- A refused request that reads no terms asks in a statement of its own
  before anything is done for it, on the native listener. The browser
  listener needs none: no AI account holds a browser session. The store
  issues none for one (`issue_session` refuses any AI), a browser sign-in
  finds no credential, a refresh only rotates a browser session that
  exists, and a pairing begins with one.
- The library and a presence report are refused where they are served, as
  people make them often. The statement that finds an object's owner
  (`OBJECT_ACCESS`) refuses an AI. A report is kept only for a push socket,
  and an AI's session opens none: the dial asks in the same statement.
- The store refuses an AI in the sessionless flows: `discover` and
  `credential` answer as for an unknown name, so a sign-in looks like one
  on a name that does not exist. Every reset code, an administrator's
  (`ResetLogin`), a mailed one and its use with or without the recovery
  code, is made and used only for a `RESETTABLE` account, which excludes an
  AI. `issue_session` refuses an AI, `SetAdmin` and the operator's
  appointment refuse one, and `SetTag` is allowed.

**The terms.** A created AI has accepted nothing. Its runner accepts
Central's terms itself with its session (`TermsStatus`, then `AcceptTerms`)
before it offers: `Offer` needs them, as `Join` does for people, and
fill-in seats an AI only through a live offer, so an AI that has not
accepted the terms in force is never seated. It accepts a host's terms for
each match the same way, as §4 says.

**The exchange.** On the native listener, without an `Authorization`
header, the runner sends `wire::Request::AiRunnerSession { token, account }`
and gets `wire::Response::AiRunnerSession { token, identity, expires_at }`:
an ordinary native session and the same signed bearer an OPAQUE sign-in
yields, so admission, the seat claim and the relay need no change. In one
transaction, in this order:

1. the token row by digest, live (not revoked, not expired) and listing
   `account`, `FOR NO KEY UPDATE`; the fetched digest is compared with the
   presented one in constant time as well. A revocation waits for the
   exchange and then ends its session too; an exchange that waited for a
   revocation finds no row. Not `FOR SHARE`: step 5 updates the same row, and
   two exchanges of one token that each held a share would wait for each
   other there. So exchanges of one token run one after the other;
2. the account row `FOR UPDATE`, which must be enrolled and an AI player.
   `enabled` is not asked: a switched-off AI still rolls over to end its
   running matches (§5);
3. the account's runner sessions: expired ones are deleted, and while four
   live ones remain the oldest is deleted;
4. the new session, `kind = 'native'`, `runner_token` set, 30 minutes;
5. the token's `last_used_at`, the account's `last_sign_in_at` (the page's
   "last runner sign-in") and a row in `ai_runner_signins` (token, account,
   time), the exchange's audit, kept 90 days and pruned by the exchange.

Every refusal is the same `Rejected`: unknown, revoked or expired token, an
account it does not list, an account that is no AI any more. The sessions
ended in step 3, and those a revocation ends, are handed to the push sockets
as ended, as a sign-out's are. Budgets: 60 exchanges an hour from one address,
and after 30 refused ones in an hour the store is not asked again from it;
12 successful exchanges an hour for one account, so a thief cannot churn the
runner's sessions faster than that. An exchange counts against that hour
from before the store is asked until it ends, so exchanges sent at once
cannot pass it together, and one the store refuses spends nothing.

**Never past the token.** A runner session is minted and renewed never past
its token's expiry, and an expired or revoked token's sessions renew no more:
a session minted just before the token ends dies with it.

**Up to four sessions.** An AI account may hold up to four minted native
sessions at once (`central_api::ai_runner::MAX_SESSIONS`); a fifth exchange
ends the oldest. The table's one-native-session rule
(`sessions_one_per_account`) becomes a partial index over the sessions no
token minted, so every person's session and every row the previous binary
writes keep it. Each runner session lives 30 minutes, is renewed, and ends at
most 12 hours after its exchange. The runner rolls over: new offers go under
a newer session while older ones finish their matches. No drain rule is
needed, and no new sign-in ends a running match. Fill-in still seats an AI
only through an offer whose session has `drain_minutes` left before its cap.

**Revocation** ends every session the token minted, in the same transaction;
each `sid` is revoked by the trigger, so the hosts drop those seats. It needs
no fresh password, like switching an AI off: it only takes exposure away, and
it is audited. A token's list is fixed when it is made; to change it, an
administrator makes a new token and revokes the old one. Removing an AI
account ends its sessions by cascade.

**Transport.** The runner reaches Central's public native endpoint over
TLS from any machine. There is no address allowlist and no file of
passwords; the runner keeps its token in a root-only credential of its unit
and its sessions in memory. In `central-client` it calls
`ai_runner_session(transport, &token, account)`, which answers a `Session`
without a master key: the operations that need one (the document, objects,
chat keys, the vault key, a password change, pairing) refuse.

**What a thief gains.** With a token, a thief gets runner sessions for the
accounts the token lists until an administrator revokes it. A person could
then play people as "the AI", which is the worst case; it is bounded by the
token's accounts and ends at once on revocation. The thief cannot reach an
account the token does not list, a website session, the administration, a
person's account, or a password, address or recovery code for the AI
account. *Recommended:* one token per machine, 90 days of life, and a runner
that alerts when its token is refused.

## Related pages

- [Finding a game for an AI](ai-matches.md)
- [AI players · design review](../history/ai-design.md)
- [Setting up an AI player](ai-setup.md)
- [AI players · settings review](../history/ai-settings.md)
- [AI players · accounts and sign-in](../history/ai-runner.md)
- [AI players · matchmaking review](../history/ai-carousel.md)
- [AI players · concurrent seats](../history/ai-seats.md)
- [AI players · the search window](../history/ai-search.md)
