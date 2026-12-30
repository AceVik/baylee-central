# AI players · concurrent seats

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## More AI seats at once (28 November 2026)

The owner wants the AI players to play far more ranked games at once, so
that they use up an API credit within days (decided for the owner,
28.11.2026). `global_seats` was capped at 16, and §4 said why: the runner's
relay sockets all come from one address, a home line it shares with the
owner, and counted against that address's 32 sockets and 60 dials a
minute. Thirty-two AI seats would have starved every person on it.

### Design pass

Assets: a person's relay sockets and push socket on an address a runner
shares; the listener's relay slots and its file descriptors; the hosts'
capacity; the runner's games. Callers: anyone on the internet, before and
after a ticket; a person; a runner session; the holder of a stolen runner
token.

Invariants:

1. Whatever is counted before a socket proves what it is stays as it is,
   for everyone: the address's dial, the address's socket place, the
   listener's place, a relay slot. An unauthenticated client gains nothing.
2. A socket proves it is a runner's only by the first frame's ticket, and
   the fact behind it is Central's: when Central issues the ticket for a
   session, it asks the store whether that session was minted by a live
   AI runner token, and for which AI account, and keeps the answer with
   the ticket in memory. The client sends nothing that says it.
3. Once proven, a runner's socket leaves its address: its socket place and
   its dial are given back to the address, also when the runner's own
   budget then refuses it. A person on that address keeps every socket and
   dial a runner's proven sockets would have taken.
4. The runners' own budget is hard: one AI account holds at most
   `MAX_GAMES` (16) relay sockets and dials 32 a minute (two whole
   redials), all runners together at most `MAX_GLOBAL_SEATS` (32) relay
   sockets, half of the listener's 64 relay slots. The other half stays
   with people.
5. One relay per AI seat: a newer proven socket of the same AI account,
   match and seat takes the older one's place in the budget, and the older
   one closes, as the host's own newer socket for a chair replaces the
   older (Baylee's `seat_socket.rs`). So a runner whose line changed its
   address while every old relay hangs half-open (a header waits up to 600
   seconds) is not refused until they die; sockets stay at most one per
   live AI seat.
6. The relay slots and the listener's sockets are not raised: the file
   descriptors give no room (below).

*The adversarial pass below changed invariant 3 (a dial is given back only
when the runners pay for it) and the order (the session is checked before
the budget).*

Where it is counted. `ws.rs`'s `Seat` holds the socket's place; after the
ticket (`ranked_socket.rs`, straight after `relay.take`, before the session
is checked or the host is dialled) a grant that names an AI account calls
`Seat::runner`, which gives the address back its dial (in the window that
charged it) and its place, charges the account's dials, and enters the
seat in the runners' table under the listener's lock, or refuses and the
socket closes. Dropping the `Seat` gives back whatever it holds. Every
other socket keeps the budget it was admitted under.

Where the fact comes from. `Relay::forward`'s socket branch asks
`IdentityService::relay_runner`, one statement (`AccountStore::relay_runner`):
a live native session with a `runner_token` whose token is neither revoked
nor expired, of an enrolled account that is an AI player. Anything else,
a person's session among it, is no runner's, and keeps the address's
budget. It costs one indexed read per relay ticket, once a match and a
reconnect, for people too.

Weighed and set aside: a field on `SeatResponse::RelayRoute` (a wire type
the game repository pins, with `deny_unknown_fields`); the signed bearer's
claims (the same for a runner as for a person, §2); an allowlist of the
runner's address (none, §2); raising the per-address limits (they protect
every shared address from anyone).

Residuals named before the code:

- Until its ticket is read (at most two times `AUTH_TIME`, three seconds,
  in practice one round trip), a runner's socket counts against its
  address as anyone's does. A runner that dials all its seats at once can
  fill its address's 32 places for that moment; a person's new dial then is
  refused once and retried. The runner should dial a few at a time (the
  game repository's runner).
- The relay's 64 upstream calls at once (`Relay::requests`) are shared:
  a runner's calls are a handful a match and end within 8 seconds; the
  host they go to is the one people's calls go to, so a share of them
  would not keep people's calls fast when it is slow.

### Capacity, from what is written down

netcup's and the hosts' live numbers were not read (no login to the
servers); what follows is arithmetic over the numbers given.

- **Central's relay.** 64 relay slots, 32 for runners. The file
  descriptors (1,024, systemd's default; the unit sets no `LimitNOFILE`):
  the native listener holds at most 512 sockets (push and relay together)
  and one more descriptor for each of the 64 relays' host connections, the
  browser listener 512 push sockets of its own (`run_browser` makes a set of
  its own), each listener 128 connections, the database pools four each.
  At the worst that is 512 + 64 + 512 + 256 + the pools, past 1,024 before
  this change: the slots stay 64, the runners' share adds no descriptor,
  and the unit should set `LimitNOFILE=4096` ([operations](../operations.md)
  §"Supervision"). Each relay's session and route are checked every three
  seconds: at most 64 relays are about 21 route transactions a second
  against a pool of four, as before; the runners' share changes who holds
  them, not how many.
  The people's half holds the people facing AIs too: each filled-in AI
  seat brings a person's relay. Up to 16 filled-in seats leave the people
  16 relays for each other, as before; at 32, none. Seats above 16 belong
  in the carousel, which takes no person's relay.
- **The firewall** (`ops/central-limits.nft`, whether it is loaded on the
  server was not read) counts the runner's connections to Caddy as any
  address's: 512 held and 300 new a minute after a burst of 300. Its 32
  relays and a whole redial of them fit. Its requests (`Work` every two
  seconds an AI account, offers, relay calls) fit only over kept
  connections: the runner's transport (Baylee's `baylee-account`
  `CentralHttp`) holds a `ureq` agent, whose pool keeps them; how many it
  opens a minute was not measured.- **netcup** (12 cores, 32 GB, one engine process per game). At 32 AI
  seats at most 32 matches hold an AI (every one filled in) and 16 when
  each is between two AIs. A harness probe measured big AI games at about
  6 MB each; real games are heavier, so take ten times that: 32 × 60 MB ≈
  1.9 GB, a sixteenth of the memory. The moves are decided on the laptop, the
  engine only applies them. The host's own advertised capacity (at most 64
  a host) and `host_reserve` bound its matches whatever `global_seats` says.
- **The laptop** (16 threads, 27 GB, about 21 GB available). The Baylee AI
  runner takes about 3.4 GB idle and 1.2 GB a game, counted a seat:
  (21 − 3.4) / 1.2 ≈ 14.7, so at most 14 house-AI seats, 12 with 3 GB to
  spare (3.4 + 12 × 1.2 = 17.8 GB). Language-model CLIs are light (not
  measured here).

**The maximum is 32** (`MAX_GLOBAL_SEATS`): Central's own bound, the
runners' half of the relay slots, and well inside netcup's memory as
written down. **The default stays 8**, the column's and the row every
install has (3.4 + 8 × 1.2 = 13 GB on the laptop, whatever the mix). Any mix of
kinds is safe up to 12. Above 12, only with the house AIs' `max_games`
summed to 12 or less and the rest language models. The migration changes no
row: `global_seats` rises only when an administrator or the operator's plan
sets it.

`carousel_games` (matches between two AIs at once) was capped at 8, which
is 16 seats: with fill-in rare, the carousel is what spends the credit,
so 32 seats would have changed nothing. It may reach 16
(`MAX_CAROUSEL_GAMES`, half of `MAX_GLOBAL_SEATS`), so the carousel alone
can fill every AI seat. `carousel_daily` (10,000 a day) is far above 16
matches at once of a quarter hour each (1,536 a day).

**Migration 000057**, `m20261128_000057_ai_global_seats`, widens the two
CHECKs of `ai_settings` (`global_seats` 0 to 32, `carousel_games` 0 to 16)
and nothing else; no grant changes. The previous binary reads the wider
values, but its relay counts a runner's sockets against the address and its
website refuses to save them: before a fallback to it, set `global_seats` to
16 or less and `carousel_games` to 8 or less ([operations](../operations.md)
§"AI players").

### Implementation pass

Built on branch `claude/ai-seats`:

- **`central-api`**: `ranked::ai::MAX_GLOBAL_SEATS` (32) and
  `MAX_CAROUSEL_GAMES` (16), which `AiSettings::valid` takes.
- **Migration 000057** (§9): the two CHECKs, nothing else.
- **`central-postgres`**: `AccountStore::relay_runner`, one statement (a
  live native session of the presented digest, its credential revision the
  account's, joined to `ai_players` and to a runner token neither revoked
  nor expired); the operator command's faults take the API's bounds
  (`settings.global_seats 33: 0 to 32`).
- **`central-identity`**: `IdentityService::relay_runner`, the store's word.
- **`central-http`**: `Grant.runner`, set in `Relay::forward`'s socket
  branch and kept in the vault with the grant; the client holds only the
  random handle. `ranked_socket.rs`: after `relay.take` and a first check
  of the session, `budget` calls `Seat::runner` for a runner's grant, and
  the relay's work runs beside `Replaced::wait`, so a replaced relay ends.
  `ws/runners.rs`: the runners' table, keyed by (AI account, match, seat),
  each entry with the serial of the socket that holds it and the switch
  (`oneshot`) that closes it once a newer one takes its place; a dropped
  `Seat` frees its entry only while its serial holds it. The runners'
  dials (`Book<[u8; 16]>` an account, `Book<()>` for all), and
  `Book::refund`, which gives back one unit only into the window that
  charged it. `Book` takes its key as a type parameter, an address by
  default. `RELAY_SLOTS` stays 64, with `2 × RUNNER_RELAYS ≤ RELAY_SLOTS`
  checked at compile time.
- **`central-web`**: the form's ranges (from named constants a test holds to
  the API's) and its hints in all eleven languages.

Locks: the address's dials, the runners' dials and the listener's sockets
are each taken alone, never one inside another, and poisoning is read
through; `Seat::drop` takes the listener's alone. Whatever way a relay's
task ends (its frames, its session, a stop, its twelve hours, a newer relay
of its seat), its `Seat` drops and gives back what it holds. Nothing new is
logged.

### The adversarial pass (28 November 2026)

A second agent reviewed the branch against `main` read-only, given the code
and the design and not the implementer's conclusions, attacking it as an
internet caller, a person on the runner's address, a runner session and the
holder of a stolen runner token. Nothing high. What it found, and what
changed:

- **Low (near medium): a refused proven dial was paid by nobody.** The
  address got its dial back before the account was charged, and a refused
  charge spends nothing. A runner session past its dials, sending each
  ticket late, could keep 32 sockets before their tickets on its address
  (beside 32 relays: every relay slot), bounded only by the firewall's new
  connections. Now the runners pay first (32 a minute an AI account, and
  64 a minute all runners together, two whole redials of their relays,
  about one address's 60); only then does the address get its dial back,
  so each dial is paid once. A unit test holds the address's dial spent
  past the account's and past all runners' dials.
- **Low: a ticket of an ended session replaced its seat's live relay.** The
  budget came before the first check of the session. The session is now
  checked first: a ticket up to 15 seconds old of a session that ended
  since takes no budget and closes no relay. A relay whose host dial then
  fails has still closed its older one, which the runner replaces at its
  next dial as the host would.
- **Low (capacity): "the other half stays with people" counts the runners'
  relays only.** With fill-in on, every filled-in AI seat brings a person's
  relay, so at 32 filled-in seats the people's half is all people facing
  AIs, and a match between two people finds no relay slot (before: at most
  16 and 16). Not changed in code: fill-in seats an AI only for a person
  who searched alone, and the carousel, which spends the credit, takes no
  person's slot. Named in the capacity notes and the operations runbook:
  above 16 seats, spend them in the carousel, or count people's matches
  in. A cap of 16 filled-in seats in the store would keep the old envelope;
  it is left for a later change with a test that seats seventeen.
- **Nit: an unanswered runner read failed a person's ticket.** It is now
  read as no runner's, the stricter budget.
- **Nit: a dial's time was read before its book's lock,** so a dial that
  lost the race for a new window lost its refund, and a window evicted and
  made again could take one. The time is read under the lock.
- **Tests:** the store suite now ages a runner's token (revoked, expired)
  and a session (expired) while the session row stays, and each is no
  runner's relay; the website's bounds are named constants a test holds to
  the API's. `Relay::forward`'s reading and `serve`'s wiring are not covered
  by a test of their own: they need a host to issue socket tickets, which
  no suite here runs (the step after the ticket, `budget`, is tested with
  Central's grants).
- **Docs:** the record of this pass, here.

What it found sound: no client input reaches `Grant.runner`, and a person's
grant never touches the runners' table; the locks are never nested and read
through poisoning; a seat is freed only by the serial that holds it; a
socket proves once; one with no known address enters the budget and gets
nothing back; replacement never crosses an account or a seat; the store's
statement; the ceilings under replacement and refusal; the listener's total
and the relay slots unchanged; the constraint names and the store suite's
writes on both sides of each bound; the bounds alike in the API, the
operator's faults, the website, its eleven languages and the migration.

**Evidence (28.11.2026),** on the build PC (Ubuntu, x86-64), never this Mac, at
the tree of `46f54e88` (the fixes of the adversarial pass, `47038c59` after
the rebase onto `main`'s `8a1c02b8`, which changed no Rust code; what
followed changed docs alone): `cargo test` of `central-api` (202), `central-http`
(182 and the transport suite's 7), `central-identity` (161),
`central-migration` (10), `central-postgres` (lib 58), `central-service`
(51, the CLI's 9) and `central-web` (182 and 7); `cargo clippy
--all-targets -D warnings` over those seven crates and `cargo fmt --all
--check`, clean; `cargo xtask postgres` green (the SDK suite 149 s, the
store suite 106 s, both Tower suites 2 s). At the tree before the fixes
(`46c2a634`, `ffbf30c1` after the rebase) the same suites were green as well (SDK 160 s, store 97 s).

These runs were engineering checks. Release still requires independent review.
