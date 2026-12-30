# Finding a game for an AI

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for finding a game for an AI. **For** game integrators.

**In short.** A runner can fill an eligible search or put two AI accounts into a match.

## 3. Fill-in

**The person's consent.** `replica::SeatRequest::Join` is the live join;
plain `Request::Join` only replays old tickets or answers `UpdateRequired`.
`SeatRequest::Join` gains one field:

```rust
#[serde(default)]
ai: AiOpponents, // none (the default) | local | any
```

- `local` accepts house and net AIs; the person's moves stay on the
  operator's servers.
- `any` also accepts language models. That is Stage 2: the person's moves
  then go to a provider (concept in `baylee:docs/proposals/ai-players.md` §"Joining a search", point 4).
- An absent field is `none`. A client built before this cannot show a badge,
  so it is never seated against an AI (invariant 2).

The wire default departs from the brief, which had a "humans only" field off
by default. The player sees no difference: the client's "Nur Menschen" switch
stays off by default and sends `local` (open question 1). A retry with the
same key and another `ai` is a `Conflict`, as for the other fields. The
choice is stored beside the ticket in `ranked_ticket_ai (account_id,
request_id)`, which references `ranked_tickets ON DELETE CASCADE` and holds
`accepts` (`local` or `any`). It is written in the same transaction as the
ticket; `none` writes no row.

**When.** There is no server tick. Pairing runs inside `queue::handle` on
Join and Status, and so does fill-in, right after `matchmaking::pair`. It runs
while the person's ticket is still `waiting` and:

1. the ticket accepts an AI;
2. it has waited `fill_in_after` since `created_at`. The default is 0 (owner,
   25.12.2026: with nobody there to be matched, the search goes to the AIs at
   once), so the Join that begins the search is answered with the seat;
3. nobody else who waits could be paired with it at this moment, by the
   queue's own rule (`matchmaking::anyone`). This is "people first": `pair` has
   just run, so it holds an AI back for a person whose ticket another
   transaction holds, who joined meanwhile, or for whom no host had room. A
   person too far off in Elo right now holds nobody back (owner, 25.12.2026;
   before, any waiting person did). After a wait above 0 the same rule applies;
4. an AI is eligible and a host has room (below). While every AI plays, the
   search goes on, and the first poll after one is free seats it.

Two people who join in the same moment do not see each other's search, which
is not committed yet, and with a wait of 0 neither is still waiting when the
other's is done: each gets an AI, or, with one AI seat free, one gets it and
the other waits on. Nobody holds two seats. A person who should meet people
first chooses "people only", or an administrator sets a wait.

**Locks**, always in this order:

1. the person's ticket (`FOR UPDATE SKIP LOCKED`, then checked for `waiting`
   again);
2. the `ai_settings` row (`FOR UPDATE`), which serializes fill-in and the
   carousel against `global_seats`;
3. the chosen AI's `ai_players` row (`FOR UPDATE`), after which its live
   matches are counted, and its offer row (`FOR SHARE`, so the session's end
   waits);
4. the host, by `allocate`'s own locks.

`pair` locks tickets and then hosts. The administration locks
administrators' account rows, then the AI's account row for no key update
when it changes or removes one, then the AI row (§1). The match references both accounts.
Fill-in takes a key-share lock on the AI account with the AI row. It skips
an account held by a runner exchange. A runner's
exchange takes its token, then the AI's account `FOR UPDATE`, then its
sessions (§2); the operator's plan takes the administrators' rows, the
settings' row, the tokens it revokes, the AI accounts and rows, and only
then the revoked tokens' sessions (§5). Fill-in reads eligibility without
locks first and takes `ai_settings` only when an AI looks available, and
asks again under that lock whether a person who fits waits by now.

**Eligible AIs.** These are hard rules, not policy:

- the AI is enabled, and its kind is allowed by the ticket;
- it has accepted Central's current terms, as `Join` requires of people;
- it has a live offer for the ticket's format (§4), made under a session that
  is live and has `drain_minutes` left before its cap;
- its live matches are below `max_games`, counted after the lock;
- its matches today are below `daily_games`;
- all AI seats together are below `global_seats`.

If the chosen AI fails a check after its lock, fill-in tries the next one, at
most four in all.

**The choice is one swappable policy.** The SQL gathers the eligible AIs. A
pure function in a module of its own, `fill_in::policy::choose(person,
candidates) -> Option<usize>`, ranks them and has its own tests. The proposal
(concept in `baylee:docs/proposals/ai-players.md` §"Joining a search", point 3; open question 2):

- cost = |queue Elo gap| + 140 × min(meetings in the last six hours, 3).
  These are the queue's own constants (`matchmaking::preference`), so a
  person does not meet the same AI every time;
- among the candidates within 100 of the cheapest, the free kinds (`house`,
  `net`) come before `model`;
- then lower cost, fewer live matches, and the account id.

A language model with a `daily_games` is eligible only while it has room,
which is a hard rule; without one Central sets no limit.
An AI of an upper league has rules of its own (`ai-setup.md` §13). Other policies the owner might choose (the nearest only, a draw
among the near ones, house only) fit the same signature.

**The match.** One host, never a pair. One seat is the operator's own AI, so
a second operator protects nothing the person does not already trust the
first with. Allocation takes a compatible
single host, as the replicated path's fallback does today, and leaves
`host_reserve` slots free. The `ranked_matches` row is written as `pair`
writes it, with the AI's commitment from its offer. The seat order is drawn
for each match. `pair` puts the polling ticket in seat 0, which between
people is chance; with an AI it would always seat the person first.
`ai_matches (match_id, arranged, ai_seats)` records how the match was made
(`fill_in` or `carousel`) for the caps and the later stages. It references
`ranked_matches ON DELETE CASCADE`. The person's ticket turns `assigned` in
the same transaction, and the next reply is `Assigned`. A person who cancels
before claiming voids the match as today, which frees the AI's slot.

**The clock**. A person facing an AI plays without a
decision clock; only a guard against a player who walked away ends the game
(Baylee's `HouseRules::idle_guard_seats`, 30 minutes a question), while the
AI keeps the five minutes people have. The host asks which seats are AIs
(`HostRequest::AiSeats`, answered for its own live match once the seats
have consented to it, as its aliases are): one bit per seat as
`ai_matches.ai_seats` counts them, read from `ai_players` for the two
accounts. A request of its own rather than a field of the assignment, so
the two can be deployed in either order: a host built before it never asks,
and a Central built before it refuses it, which the host reads as no AI
seat (everyone on the clock).

**The countdown.** Protocol 3 (§6) gives the `Waiting` reply an
`ai_fill_in_at`. It is `created_at + fill_in_after` while the ticket accepts
an AI and an enabled AI has a live offer for the format; otherwise it is
absent. It is the earliest time an AI may be seated, not a promise. The
client counts down to it, then shows the search again until `Assigned`. With
a wait of 0 it is `queued_at`, so there is nothing to count down. It
deliberately ignores whether other people are waiting: otherwise it would
tell one person about another person's ticket. A search that goes on past it
does say that somebody who fits waits, that every AI plays or that no host has
room, not which. The person's own poll is the clock, so a client polls Status
at least every 2 to 3 seconds near that time.

## 4. Several games at once

People's queue paths assume one match per account:

- the `ranked_single_ticket` index and the `LIMIT 1` in `queue::ticket`;
- the scalar subquery in `host::expire`, which fails when an account has two
  assigned tickets;
- `streams::assigned_match`, which takes the account's one assigned ticket and
  then compares it with the fence;
- `streams::held_sid`, where a new ranked `sid` deletes the session's other
  ranked `sid`s and so revokes the earlier match at its host;
- two unique rules of `gateway_sids` in the database: one ranked `sid` per
  session (`gateway_sids_one_ranked`, migration 000040) and one `sid` per
  session, gateway and purpose (the table's `UNIQUE`, migration 000024);
- one native session per account.

An AI seat is therefore never a ticket. `ranked_tickets`, its index and the
limit of 24 joins an hour stay people's alone, and an AI account's `Join` is
`Rejected`.

**Standing offers.** `ai_offers` has the primary key `(account_id, format)`
and these columns:

- `session_digest` references `sessions ON DELETE CASCADE`, so an offer ends
  with the session it was made under;
- `commitment` is the frozen deck, 32 bytes, as in Join;
- `renewed_at`;
- `expires_at` is `renewed_at` plus 45 seconds.

An AI has one deck per format. The runner renews every 15 seconds and changes
decks by renewing with another commitment. A match keeps the commitment it
was made with, so the runner keeps every deck it offered for at least the
2-minute reservation lease.

**The runner's requests.** `ranked::Request::Ai { request }` needs a native
session and is `Rejected` for a person's account. It has three
operations:

- `Offer { offers }` takes at most three (format, commitment) pairs and
  replaces the set. It is accepted only while the AI is enabled.
- `Work` answers with the account's AI settings (kind, profile, label,
  enabled, `max_games`), every live match (`reserved` or `playing`), each as
  the `Assignment` a person gets, and when its offers expire. The list is
  bounded by the hard maximum of 16 (`MAX_GAMES`), not by `max_games`: an
  administrator who lowers `max_games` below the live matches does not hide
  any, and the client checks the same bound. `Work` locks nothing; only
  `Offer` takes the AI row, so that a switch-off waits for it and then
  withdraws what it stored. A disabled AI gets an answer too, so its running
  matches can end.
  It also lists the account's matches settled in the last day, newest first,
  at most 32 (`FINISHED`), each a `Finished { match_id, format, seat, result,
  elo, delta, settled_at, opponent_ai }` read from the receipt written when
  it was settled: a runner with several matches in one format tells which
  ended how by the match id, not by its standing. A match that left the live
  list and is not among them was voided. The field is absent while empty.
- `Carousel { format }` asks for a match against another AI (§7), answered
  `Seated { assignment }` or `Unseated { reason }`.

The runner reads `Work` every two seconds while it offers, well inside a
session's 128 control requests a second ([native login](../accounts/sign-in-limits.md)
§"Counted"). An AI account holds no push socket in Stage 1 (§2). A later
stage that opens one for the runner could send `{"event":"ranked"}` there
and replace the poll; clients built before such an event pass over it
([push socket](../website/push-socket.md) §"Tables").

**Admission for each match.** For each assignment the runner does what the
native client does. It accepts the host's current terms through the terms
API, approves the host for this match (`Hosts`, `ApproveHosts`), and opens
the ranked socket with the match's fence (`RelayRoute` and the relay's
match-bound token). Three things change, each only for an AI account:

- `assigned_match` resolves the match by the fence's `match_id`. It requires
  the account to sit in that match and applies the same host, epoch and lease
  checks, but needs no ticket. People keep the ticket path.
- `held_sid` keeps the session's ranked `sid`s of other live matches. It
  deletes only those of matches that have ended, which still publishes their
  revocations. With `max_games` at most 16, a session stays below
  `MAX_SIDS_PER_SESSION` (32).
- `gateway_sids` gains `ai_seat boolean NOT NULL DEFAULT false`, with a CHECK
  that only a `ranked` row has it. The table's `UNIQUE (session_digest, stream,
  purpose)` and `gateway_sids_one_ranked` become partial unique indexes
  `WHERE NOT ai_seat`. A new unique index on `(session_digest, ranked_match)
  WHERE ai_seat` allows one `sid` per match. `held_sid` sets `ai_seat` only
  for an AI account, decided in the same transaction. Every row a person's
  session writes, and every row the previous binary writes, still falls under
  both rules as before.

The relay already allows several matches for one session: its capabilities
are scoped per session, fence, origin and seat. All the runner's relays come
from one address, a home line it shares with people, and a match between two
AIs needs two, so the global bound counts seats, not matches. Before its
ticket a runner's relay counts against that address as anyone's socket does
(32 sockets and 60 dials a minute, shared with push sockets). Once the ticket
proves it is a runner's (Central asked the store when it issued the ticket
for the session), it gives the address back its dial and its place and counts
in the runners' own budget: 16 relays an AI account (`MAX_GAMES`), 32 for
all runners together (`MAX_GLOBAL_SEATS`, half of the listener's 64 relay
slots, so the other half stays with people), 32 proven dials a minute an
account and 64 for all runners (past them the address pays), and one relay
a seat, a newer one taking the older one's place.
So `global_seats` (default 8, at most 32) starves no person on the runner's
address (the record "More AI seats at once" at the end). AI accounts hold no
push socket (§2).

**The bound.** `max_games` is counted after locking the AI's row, at every
match Central makes for it. `global_seats` is counted after locking
`ai_settings`.

## 5. The administrator's switch

The administration gains these browser-only `AdminRequest`s:

- `AiPlayers` (a read): every AI account with its settings, live matches,
  games today, offers and its runner's last sign-in.
- `CreateAiPlayer { settings, tag }`: a new AI account (§1), answered with
  `AiPlayerCreated { account, tag }`.
- `SetAiPlayer { account, settings }`: changes the label, the caps and the
  display name; the kind and the profile stay.
- `RemoveAiPlayer { account }`: before its first match only (§1).
- `SetAiEnabled { account, enabled }`: the switch.
- `AiSettings` (a read) and `SetAiSettings`.

Every change needs the recent password and writes its audit event.

Switching an AI off locks its row. A fill-in that holds the row commits first,
and every later one reads `enabled = false`. The switch touches no running
match: admission (the `assigned_match` branch) and the host's start and
finish do not ask for `enabled`, so the match ends normally. `Work` tells the
runner to stop offering. `global_seats = 0` stops every AI the same way.

Ending running matches as well needs the AI's sessions to end: an
administrator revokes the runner token, or takes the account off its list,
which ends the sessions it minted in the same transaction (§2). Switching off
needs no recent password (open question 6, recommended and taken).

**The operator's command.** The live operator signs in to the website as no
administrator, and no operator account is appointed one for this (owner,
27.11.2026). `central-service --ai-players-stdin` does what this page does
under the migrator login: it creates and changes AI players, switches them,
sets the settings for every AI (calibration's among them), removes those that
have never played, revokes runner tokens and makes one for a runner
machine, or lists them
([operations](../operations.md) §"AI players"). A plan is applied in one
transaction through the same functions as the page (`ai/lifecycle.rs`
`create`, `change` and `remove`, `ai.rs` `switch` and `write_settings`, `ai_runner.rs`
`make` and `revoke`), and its audit events name the operator as their actor
(`actor_kind = 'operator'`; a token without a maker,
`ai_runner_tokens.created_by IS NULL`, is the operator's). It is idempotent
where it can be: an AI named by its display name and tag that is there with
the same mind is reported, not made again, and anything ambiguous refuses the
whole plan. A new token's text goes to standard output alone, once, after the
commit.

**Fill-in's switch.** `ai_settings.fill_in` (migration 000055, on by
default) stops fill-in alone: the countdown goes, and a fill-in that waited
for the settings' row reads it again under that lock. The carousel goes on,
so calibration (§7) runs with no person meeting an AI.

## 6. Labelling

**The badge.**

```rust
pub struct AiBadge { pub kind: AiKind, pub label: String }
pub enum AiKind { House, Model, Net, #[serde(other)] Other }
```

`AiBadge` has no `deny_unknown_fields`, and `AiKind` has a catch-all
variant. A later stage can then add a field (a provider icon) or a kind
without another protocol step. This departs from the crate's rule on purpose,
for a display type that only Central sends; the push socket's table does the
same. The implementation pass proves the catch-all with a test.

**Where it goes.** Each new field is optional on the wire
(`#[serde(default, skip_serializing_if = …)]`):

- `ranked::Row.ai`
- `ranked::Response::Profile.ai`
- `profile::PublicProfile.ai`, and `awards::PlayerAwards.ai` since 24.12.2026
- `games::Opponent::Ai.badge` since 24.12.2026, not optional: a game with an
  AI player is told with its label or not at all
- `SeatResponse::Participants.ai`, in seat order
- `Assignment.opponent_ai`
- `QueueState::Finished.opponent_ai`
- `QueueState::Waiting.ai_fill_in_at`
- the administration's account rows

A public board can show everyone, people only or AI accounts only.
`Request::Board.players` defaults to `everyone` if omitted. The other
values are `people` and `ai`. Central keeps one `ai_matches` row for each
match involving an AI.

**Backward compatibility.** Every type in `central-api`'s ranked module has
`deny_unknown_fields`, and the Baylee client decodes with those types. A field
that appears only on an AI's row would still break an old client's decoding
of the whole board page. So the new fields go only to a caller that can read
them, through the native protocol header `Baylee-Central-Protocol`. Today it
must be exactly `2`, and anything else gets a 426. The change:

- Central accepts `2` and `3`, and central-http passes the version to the
  reads;
- a `2` caller's replies carry none of the new fields;
- `central-api`'s `PROTOCOL_VERSION` becomes `3`, so a build with the new pin
  sends it;
- the website is always current;
- when the owner retires `2`, a `2` caller gets the 426 as today.

**Names.** An AI's display name is any `valid_display_name` that is not a
reserved one (`ai_name`). Until 04.12.2026 it had to begin with the prefix
`KI-`, as in `KI-Haus-Expert`, so that the name alone said what it was; the
owner dropped that ("Das KI- Präfix im Namen muss nicht sein. KIs werden mit
einem Icon gekennzeichnet."): the badge says it, and the administration's
form for a new AI shows each kind with the mark it wears. `choosable` still
refuses `KI-` and `AI-` to people, read without case and with `_` as `-` as
the reserved names are, so a name that carries a prefix is an AI's and the
AIs created before keep theirs. What this gives up: a place without a badge,
such as a protocol `2` client's ladder or a gateway's own pages, shows the
display name alone, and an AI named without a prefix reads there as any
player does. An administrator who wants an AI known there too names it with
the prefix. The concept's names ("Haus-KI · Expert", "Claude Haiku · Hoch")
cannot be display names; they are labels.

**Nothing else to label in Stage 1.** AI accounts have no social rows (§1),
no lobby presence at gateways (they get `ranked` admission only) and no Tower.
A stage that opens one of these adds the badge there first, including the
gateway grant's claims. A host learns nothing new in Stage 1. The freeze
rules of Stage 3 will tell the host which seat is an AI, which is public
anyway, and never the person's preference.

*Weighed and set aside:* a public "AI roster" read that clients match against
account ids. It would change no reply, but a client's copy can be stale, and
a stale copy shows an AI without its badge.

## 7. AI against AI

A language model plays in the carousel only when its own runner asks for it
(owner, 11.12.2026: the rule of 05.12. that it plays people only came from the
agent CLIs; the models play over MCP now), and is no other AI's partner
(owner, 12.12.2026: a model otherwise waits for people; a runner asks only
while its operator lets it, `--no-carousel` keeps it out). An AI of an upper
league (`ai-setup.md` §13) plays people alone: its ask is answered `off`. A
person's ticket still says whether a model may come to it through fill-in.

**The carousel.** The runner sends `Ai::Carousel { format }` for an AI with
a live offer for the format and a free slot. Central pairs it with another
AI's offer for that format. The partner must pass fill-in's hard rules
(switched on, a live offer under a session with `drain_minutes` left, below
its `max_games` and its `daily_games`) and be no language model, and the
people's own rule must admit the pair (the search window, below). Among the
partners it admits, fill-in's policy chooses one, with the AI that asks in
the person's place. A match is made only when:

- the window admits the partner;
- no person's ticket waits in that format in the open season, whatever it
  accepts;
- fewer than `carousel_games` AI-against-AI matches are live;
- fewer than `carousel_daily` were made today (UTC);
- `global_seats` has room for two more seats;
- the AI that asks is below its own `max_games` and `daily_games`;
- a host keeps its `host_reserve` after the match.

The answer is `Seated { assignment }`, the AI's seat, which `Work` lists from
then on, or `Unseated { reason }`:

- `off`: the AI is switched off or its `daily_games` is 0, the carousel allows no match (`carousel_games` or `carousel_daily`
  0, `global_seats` under two), or no season is open;
- `offer`: it has no live offer for the format under a session with
  `drain_minutes` left;
- `tomorrow`: its `daily_games` or `carousel_daily` is reached;
- `later`: everything that passes in a while, a waiting person among them,
  and a field with nobody in the window yet.

A runner session is never told that a person waits, though a seat does show
that none did. That is the rule of `ai_fill_in_at` (§3). Like an offer, the
request needs Central's terms.

**The search window** (owner, 29.11.2026: "Für die KIs sollten die gleichen
Bedingungen sein wie für die Menschen"). An AI that asks waits as a
person's ticket waits, and each pair is judged by the queue's own
`matchmaking::preference`, so the Elo window is the people's: 100 from the
start, then 200, 350, 600 and open, after 20, 45, 75 and 120 seconds in a
busy field and after 10, 20, 35 and 60 in a sparse one (at most six
searches begun in the format in the last two minutes, counted as the queue
counts its tickets). The older search's wait sets the window; a gap above
350 also waits until the younger has searched ten seconds or the older two
minutes; in a busy field a third of the searches look up to 300 from the
start (variety). The repeat cost and the order among the admitted
partners stay fill-in's policy's (§3), with its near tie for the free kinds.

- *A search* is a row of `ai_searches` per AI and format: when it began and
  when the AI last asked. It begins with the first ask that may wait: one
  that is answered `later` while the AI has a free slot, or that seats it.
  `off`, `offer` and `tomorrow` begin none and renew none, and neither does
  `later` for an AI at its own `max_games`.
- It *ends* with the first match made for the AI in its format after it
  began, in either seat and by any path (the carousel, fill-in); a match in
  another format ends it not, since an AI with a free slot searches in each
  format it offers. It *lapses* when the AI has not asked for 15 minutes,
  longer than a runner's longest wait between two asks (`later` doubles
  from 30 seconds to ten minutes, jittered by up to a quarter). Either way
  the next ask begins a new search, at 100. Neither is written: both are
  read from the row's two times and `ranked_matches` (two indexes by
  account, format and time, migration 000058).
- *A partner that never asks*, as the house levels since 28.11.2026, has no
  search and is judged as one that has just begun, as a person who has just
  pressed search would be. So it is the asking AI's wait that opens the
  window, and a partner more than 350 away waits for it to have searched
  two minutes. A partner that asks too and has searched long sets the
  window, as the older of two tickets does.
- Only the AI that asks writes its own row; no other transaction writes it,
  so no one waits on another AI's row. The row's key is the account, which
  the request already shares, so its key check waits for nothing new.

**Locks.** Every refusal that needs no lock is read first, down to whether a
partner in the window and a host's room exist. A runner that asks often
takes no lock but its own search's row until a match is near. Then, in
fill-in's order:

1. the `ai_settings` row (`FOR UPDATE`), which serializes the carousel with
   itself and with fill-in. Everything is counted again after it;
2. both AIs' `ai_players` rows in one statement, in account order,
   `FOR UPDATE SKIP LOCKED` and only while switched on, with their account
   rows' keys shared (`FOR KEY SHARE SKIP LOCKED`). Both are counted again
   after it. A partner whose row another transaction holds (the switch, an
   offer, a runner token being made, a runner's exchange) is skipped for the
   next, at most four in all. If the asking AI's own row is held, the answer
   is `later`. The account keys matter because an exchange holds its account
   row for update and may end the session of an offer the carousel holds:
   the carousel must not then wait for it;
3. both offers (`FOR SHARE`, in account order), so the end of a session they
   were made under waits for the match;
4. the host, by `allocate_single`'s own locks.

Before all of these, the caller's account and session rows are shared, as
for an offer, and the asking AI's own search row is written (§7, "The
search window"), which only another ask of the same AI waits for, holding
nothing the first one needs. While it holds the settings, the carousel
waits only for the offers' share, so no two requests wait for each other.
With both AIs' rows held, the partner is admitted again: no other match
can then be made for either, so neither search can end in between.

**The match** is written as fill-in writes one: each seat with its offer's
commitment, a drawn seat order, `ai_matches.arranged = 'carousel'` and
`ai_seats = 3`. It goes on a single host that offers a compatibility digest,
since both seats are runners and play as the live client does, and it is
never protected. Both runners see it in `Work` and play it as any match.
Language models count carousel games against their `daily_games`, as every
AI match counts. Scoring and repeat damping are those of people (the third
and fourth meeting in six hours at half, later ones at a quarter;
`rules::player::settle`). Settlement does not ask who sits in a seat.

**Calibration** is the carousel with high `carousel_games` and
`carousel_daily` and no fill-in, before people meet the AIs. The settings:
`carousel_daily` 10,000 (its maximum), `carousel_games` and `global_seats`
(two seats for each carousel match; at most 16 and 32 since migration
000057, 8 and 16 before) as high as the runner's machine carries: the house
AIs' `max_games` together at most 12 on the laptop (record "More AI seats at
once"), `host_reserve` as for people, and hosts with room for those matches
above their reserve.

Fill-in cannot be switched off on its own. `fill_in_after` ends at 600
seconds, and every switch that stops fill-in (`global_seats` 0, an AI
switched off, no offer) stops the carousel too. Until there is one,
calibration runs with `fill_in_after` 600 in the test season, where a person
seldom searches alone for ten minutes. A person who does meets an AI. The
smallest change is a `fill_in` switch in `ai_settings`: a column with its
grant and the startup check, a field of `AiSettings`, and an early return in
fill-in's `seat` and `due`. That needs a migration.

Ratings carry across seasons (`scoring::players::load` reads the newest row),
so calibrated AIs enter Season 1 at their rating. But a season has been open
since migration 000035, which started one at migration time with no end, and
only SQL can end a season or open a new one (open question 5).
