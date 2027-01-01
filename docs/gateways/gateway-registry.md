# Linking a gateway to Central

[Documentation](../README.md) › [Gateways and Ranked](README.md)

**What this is.** How to register a gateway, identify it to Central and verify player passes. **For** gateway operators and developers.

**In short.** Listing a gateway, signing players in and hosting Ranked each need their own authority.

The native API separates four authorities: a central account session, a gateway's
SSO credential, its heartbeat credential, and the official migration bridge credential.
Credentials are independent random capabilities; PostgreSQL stores only their SHA-256
digests. A session's bearer is a signed token ([below](#session-tokens)). A gateway never
receives a user's central bearer or OPAQUE password material.

## Registration and operator approval

`RegisterGateway { origin, metadata }` requires a restored central account
session. The response contains a PostgreSQL-generated UUIDv7, a redemption
`credential`, and a separate `heartbeat` token. Store both tokens privately.
Registration reserves the origin but does **not** authorize SSO or publish the
gateway. Each owner can reserve at most eight origins. The official gateway's
origins (the bridge's: `OFFICIAL_ORIGIN` and its aliases on live, and
[staging](../operations.md#running-staging)'s, `central_api::is_reserved_origin`)
are never registered, in either deployment: `RegisterGateway` for one answers
`Conflict`, since a registered credential for that audience could read the
official gateway's revocations. So does every other name of the deployment that
this Central is not. Before the first approval,
the same authenticated owner may repeat registration to recover a lost response;
this rotates both pending credentials. An approved or disabled origin cannot be
rotated this way, nor can another account claim an existing origin.

Live origins must be canonical HTTPS origins without credentials, path, query or
fragment. Isolated development instead accepts explicit numeric loopback HTTP
origins with a nonzero port. Metadata has bounded name/version fields and a
canonical website URL on the same origin. Metadata is untrusted display text:
render it as text, never HTML. Software versions are self-reported.

A person must independently verify control of the claimed origin and the
gateway operator's identity before approving it. Since 30.10.2026 Central's
administrators approve, disable and enable gateways on the website
([administration](../administration.md) §"Gateways, tokens and tags
(30.10.2026)"), which writes the `gateway_approvals` row through the runtime
with the grants that decision needs; the operator's SQL below stays the
fallback. It is a deliberate administrative action, not an automatic network
probe. Coordinate the approval transaction by locking the relevant `gateways`
row `FOR UPDATE`, verifying the current ownership record, and inserting approval
before commit. Disabling approval immediately hides the entry, rejects
credential authentication and new admission, and ends the gateway's sessions.
Registration does not trigger a network probe. After approval Central may
[push revocations](#revocations) to that origin. The [Ranked relay](ranked.md)
opens its own connection to the host chosen to lead the match.

Ranked hosting requires a separate administrator decision for each approved
origin, including the official gateway. Registration, token creation, and a
successful heartbeat leave ranked verification off. The approval row carries a
generation number. Changing its ranked verification advances that generation,
and disabling the gateway withdraws verification in the same transaction.
Central binds the generation to each assignment so re-verifying a host cannot
revive an earlier assignment. See [administration](../administration.md#gateways-tokens-and-tags-30102026).

The runtime may use these registry privileges without grant options:

```sql
GRANT SELECT, INSERT, UPDATE ON central_identity.gateways TO central_runtime;
GRANT SELECT, INSERT (gateway_id, enabled), UPDATE (enabled, ranked_verified) ON central_identity.gateway_approvals TO central_runtime;
GRANT SELECT, INSERT, UPDATE (revoked_at, last_used_at) ON central_identity.gateway_tokens TO central_runtime;
GRANT SELECT, INSERT, DELETE ON central_identity.gateway_admins TO central_runtime;
GRANT SELECT, INSERT, UPDATE ON central_identity.gateway_streams TO central_runtime;
GRANT SELECT, INSERT, DELETE ON central_identity.gateway_sids,
    central_identity.gateway_revocations TO central_runtime;
```

Existing native account and session permissions remain necessary. The runtime
also requires the [private object and archive grants](../accounts/private-objects.md).
The reusable SDK exposes `gateway_directory`, `public_figures`,
`gateway_pulse`, `Session::register_gateway` and
`Session::set_gateway_admins`. Both changes require a password proof in
this session, of any age. `try_register_gateway` and `try_set_gateway_admins`
return `None` when Central asks the client to [prove the password](../accounts/device-sign-in.md#what-still-asks-for-the-password).
The SDK validates returned IDs and public metadata.
The runtime
must not own these objects or inherit operator privileges. Startup rejects any
privilege on the approval table beyond `SELECT`, `INSERT (gateway_id, enabled)`
and `UPDATE (enabled, ranked_verified)`
(no `DELETE`, no other column, no grant option), including inherited effective
privileges. Credential-pair rotation and revocation stay an administrative DB
operation; gateway tokens are revoked on the website.
See the [runbook](../operations.md) for the account service and
[development mode](../operations/dev-mode.md) for an isolated test.

## Gateway tokens

*30.10.2026, migration 000014.* A token is the credential a self-hosted
gateway pastes into its admin console (Baylee `baylee:docs/central-login.md`
§"Linking a gateway with a token"); the owner's request on the website, in the
owner's words: tokens to host one's own gateway, with which it connects to
Central for its players' sign-ins and its entry in the gateway list.

- **Registration on the website.** `Owner { AddGateway { origin, name } }`
  (browser listener only, the cookie's session, Central's terms accepted)
  reserves the origin for the account, as `RegisterGateway` does, but without
  a credential pair: the row authenticates by tokens alone. An origin
  registered already is a `Conflict` (no rotation as with
  `RegisterGateway`); the official gateway's origins are refused; eight per
  account, shared with `RegisterGateway`; the account's move must be
  finished. Its tokens sign players in at once; the row waits for an
  administrator's approval for the directory only.
- **A token** is a [`Token`](../../crates/central-api/src/token.rs): 32 random
  bytes; Central stores its SHA-256 digest in `gateway_tokens` and shows the
  token once, in the answer to `Owner { CreateToken }`, whose text form is
  `bgt_` and 64 lowercase hex digits (`central_api::owner::token_text`; the
  gateway reads it back with `parse_token_text`). It has
  - a **name**, the owner's label (1 to 64 bytes, no control characters and
    none of the invisible characters that change how text reads, such as a
    direction override; `central_api::gateway::shown_char`, the rule of a
    gateway's own name as well);
  - **scopes**: `sso` (read its revocations, name its invalidate path, publish its
    terms), `listing` (its directory heartbeat and activity), and `ranked`
    (host ranked matches and report their results while the gateway has an
    administrator's current verification). Choose at least one. Migration
    000038 leaves `ranked` off for every existing token; the owner explicitly
    enables it on a newly issued token.
  - an **expiry**, 1 to 366 days (the table's CHECK holds both ends);
  - a **revocation**, by its owner or an administrator, at once.
- **Minting** needs a password sign-in less than 30 minutes old, as an
  administrator's change does: a stolen cookie mints nothing after that.
  A gateway holds at most eight live tokens, and is given at most 32 a day.
- **Ranked authentication.** The configured official bridge and a registered
  gateway's full redemption credential may identify their host for ranked
  play. A named gateway token needs the `ranked` scope. A directory heartbeat
  credential or an ordinary SSO-only token cannot report a result. In all
  cases Central requires the same current administrative verification and
  assignment generation.
- **Authentication.** `authenticate_gateway` (every SSO request) accepts the
  credential pair's redemption credential or a live token with `sso`;
  `gateway_heartbeat` the heartbeat credential or a live token with
  `listing`. **Approval is the directory's, not admission's** (owner,
  30.10.2026): a token authenticates while its gateway is pending or
  approved, since it names an owner who answers for the gateway and can be
  revoked at once; a credential pair, which its owner cannot revoke, still
  needs the approval. A disabled gateway's token authenticates nothing, and
  a revoked or expired one fails at once: the check is in the
  authenticating query, not a cache. A token for a player follows the same rule
  (not disabled). Revoking one gateway token ends no player's session; disabling
  the gateway does.
- **Status.** `GatewayStatus`, under a live token whatever the approval,
  answers the gateway's id, origin, metadata and state, and the token's
  scopes and expiry, so a console can say "waits for approval" before it is
  listed. It is refused on the browser listener.
- **Last use.** A heartbeat and a status check mark the token used, at most once a
  minute.
- **Owner's view.** `Owner { Gateways }` lists the account's gateways with
  their state, liveness and tokens (live ones, and those revoked or expired
  in the last 30 days), never a token or digest.

## Discovery, heartbeats and administrators

`GatewayDirectory { after }` is public and returns up to 100 approved gateways (a
pending one beats, so its owner sees it seen, but is not listed) in
UUID order. Pass the last returned UUID as `after` for the next page. Each entry
contains origin, public metadata and `online`. Online means Central accepted a
heartbeat within 90 seconds; it is not an independent availability guarantee.
It is served on the native route and on the website's browser listener; it
uses no session and has a per-address budget of 60 a minute on both
([web accounts](../accounts/web-accounts.md); on the native route since 11.11.2026);
`baylee.app/gateways` reads it on the browser listener.
`GatewayHeartbeat { metadata }` requires only the heartbeat token, is limited to
one update per five seconds, and cannot alter owner, origin, administrator list,
approval, or SSO credentials. `GatewayPulse` is the same heartbeat with the
gateway's counts, and `PublicFigures` reads them
([below](#activity-and-the-public-figures)).

**The official gateway** is the bridge's, and the directory lists it
like any other approved gateway (the website marks it and shows it first). Its
row (migration 000009) has `official = true`, no owner and no credential: a
CHECK pairs `official` with a NULL `owner_id`, `credential_digest` and
`heartbeat_digest`, and a partial unique index allows one such row. No
registered credential therefore authenticates it, and the bridge stays the only
authority for its origin. The operator lists and approves it under the migrator
login ([operations](../operations.md#the-official-gateway)); the runtime role could
insert such a row but, as for every gateway, not approve it.
`GatewayHeartbeat { metadata }` with the bridge credential updates that row and
no other, under the same five-second limit, after `metadata.validate` against
one of the bridge's origins. The row is the official gateway only while its
origin is one of the bridge's: `OFFICIAL_ORIGIN` or an alias on live, staging's
compiled one there (the store refuses any other, the other deployment's too), the configured development gateway and its
`gateway_aliases` in a development one. Without a listed, approved and enabled
row the bridge's heartbeat is `Rejected`; a disabled row is hidden like any
other.

**Its old address** (30.10.2026). The official gateway moved from
`https://baylee.acevik.de` (`LEGACY_ORIGIN`, which migrated account documents
keep naming) to `https://gateway.baylee.app` (`OFFICIAL_ORIGIN`). The old address
is a compiled alias (`OFFICIAL_ALIASES`): `GatewayToken` for any official origin is the
official gateway's, with the origin the client asked for as its `aud`, and revocations
have one stream under the canonical origin; `GatewayTerms` for an alias answers the
canonical origin's publication, and an acceptance sent for an alias is kept under the
canonical one, while one kept under the alias before the move still counts. Dropping the
alias is a release.

`SetGatewayAdmins { gateway, expected_revision, accounts }` requires the owner's
central session and replaces at most 32 explicit administrator UUIDs with a
revision compare-and-swap (initial revision 1). All listed accounts must be
enrolled. Registration starts with an empty list. Ownership permits changing this
list but grants no implicit backend access: the owner must also be explicitly
listed and loses backend access upon removal. Heartbeats never carry administrator
claims, and neither does a pulse. A token for the `admin` purpose needs current membership,
and a removed member's `admin` `sid` is revoked in the same transaction, while their `admit`
`sid` stays.

`GatewayAdministrator { account }` (26 December 2026) asks, under the gateway's SSO
credential or a token with `sso`, whether that account is on the gateway's list or owns
the gateway; the bridge asks it of Central's administrators. A gateway keeps no list of
its own and lets no administrator ban another (owner), so it asks before a ban. It
learns of no other gateway, and refuses the ban when Central does not answer.

## Activity and the public figures

*11.11.2026, migration 000025.* The owner's decision: the website shows how
many players, tables and games there are, and those numbers come from where
they arise, "the gateways tell Central, Central tells the website". Two
operations were added for it. Nothing that existed changed: the heartbeat,
the directory and a listing are byte for byte what they were, and take no new
field (`central-api`'s wire tests hold their exact JSON).

**What a gateway may report.** `GatewayPulse { metadata, activity }` is a
heartbeat that also carries
`GatewayActivity { players, playing, tables, games }`: people connected, of
those the people seated in a running game, tables open to join, games
running. Each is a count from 0 to 100 000 (`GatewayActivity::MOST`), and
`playing` is never more than `players`. On the wire an activity is exactly
`{"players":12,"playing":8,"tables":3,"games":4}`, all four required.
Nothing else: no name, no account, no address, no list. It goes through the
heartbeat's own code path with the activity added, so everything said of
`GatewayHeartbeat` above holds for it:
the heartbeat credential or a live token with `listing` (never the redemption
credential or an `sso`-only token), the bridge credential for the official
gateway's row and no other, metadata on the gateway's origin, one beat per
five seconds (`Busy`, and the counts stay as they were), the same budgets,
the native route only, and the heartbeat's answer, which names the gateway's last
revocation ([below](#revocations)). A count above the bound,
or more `playing` than `players`, is `Rejected` before anything is read or
written, so not even the token is marked used.

`playing` is the fourth count, added on 11.11.2026 at the owner's wish for
"players in game" beside "players online" on the website, before the pulse
was merged or released anywhere. So there is no way from the three counts to
the four: an activity without `playing` is not an activity, and a pulse that
carries one is refused whole, as any malformed request is. No gateway sent
pulses then.

**Reporting is the operator's choice.** A gateway that never sends a pulse has
no activity, and one that sends a plain `GatewayHeartbeat` afterwards has none
again: that heartbeat clears the stored counts in the same statement that
records it. Reporting therefore ends at once when an operator switches it off
(or after 90 seconds if the gateway stops altogether), and nothing has to be
revoked or deleted by hand.

**What Central keeps.** The four counts and the time of the report, in five
nullable columns of the gateway's own row (`activity_players`,
`activity_playing`, `activity_tables`, `activity_games`, `activity_at`), all
set or all NULL, each count within the bound and `activity_playing` at most
`activity_players` (three CHECKs). One row per gateway is overwritten by each
pulse: there is no history, no series and no per-player record, and Central
logs none of it.

**What is published.** `PublicFigures { after }` needs no credential and
answers `PublicFigures { accounts, gateways }`:

`PublicPopulation {}` is the companion public request on the same budget.
It answers `PublicPopulation { population: { human_accounts, ai_accounts,
ai_online } }`. It uses the same minute-long cache as the legacy account
total in `PublicFigures`. `ai_online` counts enabled AIs online, each once:
with at least one unexpired ranked offer under a live native session and an
unrevoked runner token (looking for a match), or seated in a live ranked
match, reserved or playing with its lease standing. An AI at its `max_games`
withdraws its offers and plays on, so its matches count it (04.12.2026; the
strip named 10 AIs online while 17 played or looked). The website shows the
AI accounts with the accounts and the AIs online with the people online.

- `accounts` is the number of accounts that can sign in: rows with a stored
  credential, which is the administration overview's "enrolled". A
  registration or move that was started and not finished is not counted, an
  account of the legacy store that has not moved to Central is not counted
  either (it has no credential at Central yet), and a deleted account's
  row is gone. Central counts once and keeps the number
  for 60 seconds, however many ask, so the figure can be up to a minute old
  (two after a count that failed) and is the same on every page. It is the
  exact number, not a rounded one.
- `gateways` is at most 100 `GatewayFigures { id, activity }` in ascending ID
  order, with `after` as the exclusive cursor, as in the directory. A gateway
  is in it only if it is approved and enabled, was seen within 90 seconds (the
  directory's `online`) and reported its activity within those 90 seconds. A
  pending gateway's pulse is accepted, as its heartbeat is, and shown nowhere
  until an administrator approves it; a disabled gateway is hidden at once and
  its pulse refused. A gateway the directory lists and the figures do not is
  one that does not report, which is different from one that reports zeros.

The ids join the figures to the directory's entries; the figures carry no
origin or name of their own. `PublicFigures` is served wherever the directory
is, on the native route and on the browser listener, without a session (a
cookie sent along is not looked at), and spends the directory's budgets: the
unauthenticated budget of 32 a second for everyone together (since
12.11.2026 with 8 a second kept beside it for an address that asked
little, [native login](../accounts/sign-in-limits.md#guessing-a-password-online)), and
on both listeners the same 60 a minute per address that `GatewayDirectory`
spends, one budget for both ([web accounts](../accounts/web-accounts.md)).

**They are claims.** Central cannot see a gateway's tables. It bounds each
count, refuses more players in a game than connected (the one thing the
counts say about each other) and says whose they are; a gateway that lies can
show any number up to the bound beside its own name, with any share of its
players in a game, and an administrator who notices disables it. The
website shows the counts as the gateway's own, and any total it adds up is a
sum of claims ([threat model](../security/threat-model.md)).

**SDK.** `central_client::gateway_pulse` and `central_client::public_figures`
check what they send and what they read (the bound, no more `playing` than
`players`, well-formed ascending ids, at most 100); `gateway_pulse` returns the
last revocation number the heartbeat's answer names. A Central built before
000025 does not know either operation and answers an unknown operation as it
answers a wrong credential,
`Rejected` (HTTP 401): a gateway that is refused a pulse sends its plain
heartbeat instead, and if that is accepted it keeps to plain heartbeats and
tries the pulse again later.

## Session tokens

*6.11.2026, migration 000024.* A gateway checks a player by itself, locally and without
the network; Central's sign-outs still reach it at once. This replaces tickets and leases.
The wire contract with Baylee is the section below and `central_crypto::jwt`, which both
sides use, so that neither writes a second verifier.

**Three tokens.** All are compact JWS, Ed25519 only.

| Token | `typ` | Audience | Lives |
| --- | --- | --- | --- |
| Central token | `baylee-central+jwt` | Central alone | to the session's 12-hour cap; its row says whether it is live |
| Gateway token | `baylee-gateway+jwt` | exactly one gateway | an hour, never past that cap |
| Revocation message | `baylee-revocation+jwt` | exactly one gateway | a minute |

**The format.** A header is compared with the exact bytes `central_crypto::jwt` writes,
`{"alg":"EdDSA","typ":"<kind>","kid":"<id>"}`, so nothing in a token selects an algorithm or
a key, and an extra header field is a refusal by construction. The key comes from the
verifier's own key set, by `kid`, which is the key's RFC 7638 thumbprint. `iss`, `aud`, `exp`
and `nbf` are required and always checked against what the verifier is configured with, with
30 seconds of tolerance. `aud` is one string. Unknown and duplicate claims are refused, and
each kind has a longest size (2 KiB, and 16 KiB for a message) and a longest `exp - iat`.
Signatures verify with `verify_strict`.

**The Central token** never leaves the path between the client and Central. Its `sid` is the
session's random capability, of which Central keeps only a digest, so that the signing key
alone forges no session. That capability opens nothing bare either:
`central_identity::credential_operation` names, for every operation, whether it is a
gateway's or a client's, so a bare credential opens no client operation and a signed session
no gateway operation. Renewal changes nothing in the token. A website's session stays its
`__Host-central` cookie, which only Central ever reads.

**A gateway token.** `GatewayToken { gateway, purpose }`, under the session, answers
`GatewayToken { token, expires_at }`. It is refused for Central's terms not accepted, an
unfinished move, a disabled or unknown gateway, an `admin` purpose without current
membership, and with `Conflict` for an `admin` purpose while the account plays a ranked match
(so is a token for one act, below). The reservation of that match ends every `admin` `sid` its
people have, at every gateway.
The official gateway is administered by Central's administrators
([administration](../administration.md#roles)), and admits a moved account once its move is closed. `purpose` is `admit`, `admin`, or the game-scoped `ranked`. Other claims: `sub`, `sid`, `jti`,
`iat`, `nbf`, `exp`, and, while there is one, `name` and `tag` (a gateway learns the names of
the people who sign in there, nobody else's), `legacy_id` (the official gateway, closed moves
only) and `terms` (the newest of this gateway's terms the account accepted, which the gateway
compares with its own). Central's own terms are a condition of issue, so no claim says them.
Asking again refreshes: `exp` moves, `name`, `tag` and `terms` are read again, `sid` stays.

**A token for one act.** An administrator follows a running game unseen or ends it with a
token made for that act on that game: `GatewayActToken { gateway, act, game }`, under the
session, with `act` `close` or `watch` and `game` the game's UUIDv7 at that gateway. The
answer is `GatewayToken { token, expires_at }`. Everything an `admin` token asks for is
asked for again, in the same transaction, and the session must have an `admin` `sid` at that
gateway already: the token names that `sid`, by which the gateway knows whose session it is,
and Central makes none for it. So a revocation of the session is one of its acts too, and an
act brings no session back. The claims are `purpose` `admin_act` and `act`
(`{ "act": …, "game": [16 bytes] }`), each only with the other, beside `sub`, `sid`, `jti`,
`iat`, `nbf` and `exp`, 60 seconds after `iat` at most and never past the session's cap; a
verifier refuses a longer one, and allows its 30 seconds of leeway on this `exp` as on every
other. No name, tag, old id or terms are in it. A gateway from before this purpose refuses the
token.

The verifier says what a token says. The rest is the gateway's, and a gateway that takes acts
must:

- take each `jti` once, with `ReplayCache` or its like, and refuse it the second time;
- take the token only over the live session whose `sid` it names, which an `admin` token opened
  there;
- match the purpose by name, `admin_act` where an act is taken and `admit`, `admin` or
  `ranked_seat` where a session is opened or renewed, so that neither ever stands for the other;
- compare `act` and `game` with what is asked for, and refuse an act on a ranked game of its own
  unless `ranked_match` names that game's match.

**A token for one order** (25.12.2026). Everything an administrator orders at a gateway that
is not one of those two acts has a token of its own: `GatewayOrderToken { gateway, order }`,
with `order` one word of the [closed list below](#the-orders). It is asked for, granted and
lives as a token for one act, from the same `admin` `sid`. The claims are `purpose`
`admin_order` and `order` (`{ "order": …, … }`), each only with the other and never beside
`act`. The ids are the gateway's own and Central knows none of them but a game's: an order
about a game is refused to a player of that ranked match, and names the match, as an act does;
an order about anything else names none. The text in `tell_player` and `plan_maintenance` is part of the signed
order. Compare it exactly and display it as plain text. Central leaves text
and account identifiers out of the audit detail. A gateway that takes orders does all four
of the above, comparing `order` whole; one from before them refuses the purpose. The two are
apart so that a gateway that takes acts reads every token as it did.

`ranked_match` in it is Central's match when the game is a ranked match's, in whatever state,
and absent otherwise. A player of that match is refused with `Conflict`, in every state and
whatever its lease, and for every game while theirs has no id yet. For a ranked match whose
host is another gateway everybody is refused with `Conflict`: a mirrored match belongs to the
gateway that leads it, its standby is told nothing about it until it leads, and a gateway
registered anew at an old origin did not run that origin's matches.

**`sid`.** Sixteen random bytes per session, gateway and purpose, in
`central_identity.gateway_sids`, at most 32 per session (`Busy`; a refresh is no new one). Two
gateways cannot tell they saw the same session. `exp` is capped by the 12-hour cap rather than
the session's 30-minute expiry, which would make every token half an hour: a session the client
stops renewing leaves its token valid until `exp`, an hour at most, and it cannot be refreshed.

A ranked seat carries its Central match ID in the signed grant. Renewals of that match at
the assigned host keep its SID. The next ranked assignment issues a fresh SID and revokes
the previous ranked SID, including when both games use the same host. A lobby or admin
session keeps its own SID.

**A browser's play session** (migration 000072, [web accounts](../accounts/pairing.md#signing-in-at-a-gateway-from-the-browser))
gives its gateway the same token, `purpose` `admit`, from a `sid` of its own in
`play_sessions`: under no session of Central's, at most one for an account and gateway,
renewed and ended by that gateway's credential, and revoked through the same stream. Its
12 hours count from the password sign-in on the website.

**Keys.** `GET /.well-known/jwks.json` is public: RFC 8037 OKP keys, at most eight and 16 KiB,
`application/jwk-set+json`, `Cache-Control: public, max-age=300`, 256 reads a second in all,
then `429`. A gateway refreshes every five minutes and on an unknown `kid`, at most once a
minute, only from its configured Central URL over verified TLS, and keeps what it holds when a
read fails. Rotation is an operator's ([operations](../operations.md#rotating-the-signing-key)).

#### The orders

A closed list (`central_api::gateway_order`), each word with everything it is about
(29.12.2026: those from `begin_maintenance` on).

| `order` | names | needs a young sign-in |
| --- | --- | --- |
| `ban`, `lift_ban` | `account` | |
| `block_card`, `lift_block` | `card` (its index), `block` | |
| `announce`, `end_announcement` | nothing, `announcement` | |
| `say`, `remove` | `game`; `game` and `account` | |
| `begin_maintenance` | `starts_in` (minutes, a day at most), `minutes` (1 to 240), `end_games` | where it ends games |
| `end_maintenance` | nothing | |
| `set_limit` | `limit`, and the number `to` | yes |
| `set_threshold` | `threshold`, and the number `to` | |
| `set_switch` | `switch`, and the state `to` | yes |
| `raise_log` | `part`, `minutes` (1 to 60) | |
| `upkeep` | `task` | |
| `set_profile` | `host`, `profile`, `enabled` | |
| `look_for_update` | nothing | |
| `install_update`, `agree_to_update`, `hold_update`, `go_back` | `version` | yes |
| `restart_part` | `part` | yes |
| `start_backup` | nothing | yes |
| `sign_out_player` | `account` | |
| `tell_player` | `account`, `text` | |
| `plan_maintenance` | `begins_at`, `minutes`, `ends_games`, `text` | where it ends games |
| `drop_plan` | `plan` | |
| `set_sign_in` | `mode` of `guests`, `central` or `mixed` | yes |
| `delete_player` | `account` | yes |
| `stop_game` | `game` | yes |

**A name** (a limit, a switch and its state, a threshold, a part, a task, a host, a profile, a
version) is 1 to 64 of `A-Z a-z 0-9 . - _` and begins with a letter or a digit
(`OrderName`). The names are the gateway's own, as its ids are: Central signs which one was
asked for and does not know which there are. The gateway knows them as a closed list of its
own, compares them and runs none of them. A number and a state are in the token, so one for
40 tables sets no other number. A new word waits for a release of Central; a new limit,
switch, part or task does not.

**A young sign-in** is a password sign-in less than 30 minutes old, as for the changes at
Central ([administration](../administration.md#what-asks-for-the-password-again)). It is
read in the transaction that grants the token, after the right. An order that needs one and
has none is answered `ProveAgain {}`, and nothing is signed. A Central from before an order
answers `Rejected`.

**The line at Central.** An order for the official gateway is written to Central's audit in the
transaction that grants its token ([administration](../administration.md#rules)), so
none is signed without its line. One for a registered gateway is not: its own audit has it.

## Public names for a recording

The recording questions share one budget with [live Ranked visits](ranked.md#friends-at-a-ranked-duel)
on the native listener, at most a quarter of the credential's data requests.

| Question | Authority | Answer |
| --- | --- | --- |
| [`RankedHost → Played { proof, before }`](ranked.md#own-finished-matches-in-the-gateways-replay-list) | Verified official gateway with a presented home session | That player's own finished games here |
| [`RankedHost → PublicPlayed { handle, before }`](ranked.md#finished-matches-for-a-public-profile) | Verified official gateway with a canonical public handle | Its finished games for that public profile, the player's results and the opponent's public handle if available |
| `GatewayPlayers { accounts }` | Official bridge or registered gateway with SSO authority | Public handles of eligible accounts at one table |

`GatewayPlayers { accounts }` on the native listener takes the official
bridge credential or the registered host’s SSO credential. The scope and
streams come from that credential. A heartbeat or listing credential
does not suffice.
Send one table’s one to eight distinct account UUIDs. The answer
`GatewayPlayers { players }` lists only `{ account, handle }` pairs from
that set, in request order. Each must have a public profile and either
a live admission there (including browser play) or a finished Ranked
match led by that gateway ID. The bridge can attest a live admission on its configured
origins even before listing. A registered origin used again inherits
no matches. Central has no durable register of ordinary open games.

Call `central_client::gateway_players` for each viewing. Use a generic
seat label for every omission, refusal, older Central or failed read.
The gateway decides recording eligibility and supplies only the public
view. It must restrict this use to finished Ranked and open games recorded
since its cutoff, excluding private tables and games closed for a report.
A handle confers no right to fetch a recording.

## Revocations

Every end of a `sid` is a revocation, whichever statement ended it: the trigger on
`gateway_sids`, and the same one on `play_sessions`, numbers it, in the same transaction, in `gateway_revocations`. So sign-out, a
replacing sign-in, a password change, a reset, a deleted account, a removed administrator and a
disabled gateway all reach the gateway, and no path can forget. "One active session per
account" is the second of those: the replacing sign-in deletes the old session, and the gateway
that held it hears.

**The numbers** are per gateway, under its canonical origin, from 1, without holes: `last_seq`
moves in the transaction that ends the session and rolls back with it. A session's streams are
locked in one order before any is touched, so two ending sessions cannot deadlock. Central keeps
each number for two hours, by age alone, which is longer than any token lives, so a gateway
reading from 0 after a start finds every revocation still in force. The sweep removes a prefix of
each stream, so a clock step cannot leave a hole. Growth is bounded by the sign-in budget.

**The message** names only `sid`s that gateway was given, never a token and never why: `iss`,
`aud` (the canonical origin), `jti`, `iat`, `nbf`, `exp`, `from`, `seq` and `sids` (1 to 256, one
for each number from `from` to `seq`). It is signed afresh for each send, so a retry has a new
`jti` and the same numbers. A gateway applies its `sids` whatever the numbers, since a revocation
can only end sessions, takes each `jti` once (`central_crypto::jwt::ReplayCache`), and moves its
applied number only when `from <= applied + 1`.

**Catch-up** is what makes a revocation certain, and also what serves a gateway Central cannot
reach. `GatewayHeartbeat`, and a `GatewayPulse` likewise, answers
`GatewayHeartbeat { last_revocation }`.
`GatewayRevocations { after }`, under the SSO credential or the bridge, answers `{ token, last,
floor }`: one fresh message for the next numbers, or none; the last number; the lowest held, or
`last + 1`. The stream is the credential's, never the request's. With `after + 1 < floor` a
gateway may have missed something it cannot learn, and ends every Central session it holds.
After a restore of an older backup the operator moves every stream far past its last number and
drops what is held (`--after-restore-stdin`, [operations](../operations.md#after-a-restore)), so
that every gateway that had read a number is in that case, whether it was behind the backup's
numbers or ahead of them.

**The push** is what makes a revocation prompt. `RegisterInvalidate { path }`, under the SSO
credential or the bridge, is sent when a gateway links and at a sign-in until it has been
answered. It names a **path, never a URL** (`central_api::gateway::valid_invalidate_path`, held by
the table as well): at most 128 bytes of `A-Za-z0-9/_-`, so nothing in it can climb out of the
path or be decoded into something else. Scheme, host and port come only from the approved origin.
Only an approved, enabled gateway with a path is called; a pending gateway catches up. Central
sends `POST {origin}{path}`, the compact token as the body, `Content-Type: application/jwt`. `204`
is taken, `429` and `5xx` are retried, and anything else is refused and not asked again.

**The call** is `central-outbound`'s, Central's one way out to another host, shared with Web Push:
HTTPS only, no proxy, no redirect, two seconds to connect and five in all, and only the status of
the answer is read. A name resolves once, and what it resolved to is what is dialled, so it cannot
answer differently the second time; one private, loopback, link-local, multicast, reserved or
documentation address among its answers refuses the whole name, however the address is spelled.
A development service runs no sender. (The mailer is on Central's own host, reached by
`central-mail`'s loopback-only client; [mail](../operations.md#mail).)

**One exception.** The official gateway runs on Central's machine, where its public name may not
lead back to it. `official_address` in the service's configuration names one loopback or private
address for that one compiled host, and nothing else: the URL, the name sent in TLS and the
certificate check stay what they were, so it is the same verified HTTPS to another address. Any
other name reaches no private address, with the setting or without it. A public, link-local or
multicast address is refused, and a value that cannot be read stops the service.

**The queue** is the log and one cursor per gateway, so it holds no more than the log. A claim
counts an attempt and sets the next, one second doubling to sixteen; a sender that dies mid-call
loses nothing. After five attempts, or a refusal, the numbers are left to catch-up and the gateway
rests a minute, so one that never answers costs a few calls a minute however many sessions end.
Four senders run at once, so one that hangs for its whole limit holds up one of them.

## A client too old

Each request to `/v1/native` and `/v1/reports*` names its protocol in `Baylee-Central-Protocol`.
`central_api::PROTOCOL_VERSIONS` accepts `2` and `3`. Protocol 2 replies omit the AI
fields added in 3. A missing or unsupported header gives `426 Upgrade Required` with
the body `{"refusal":{"code":"update_required"}}`, before the request is decoded and before its
credential, its budget or the database: an old client hears it at its first request, not as a
failure to decode the answer to a sign-in. It names no version, because Central does not know
client releases. `central_api::Error::UpdateRequired` is that answer in the SDK. The key set and
the browser listener need no header. The client's updater goes to GitHub Releases and needs no
sign-in, so Central is not on its path.

## One session per account

Exactly **one** central session of each kind is active per account, even on the same device. An
AI account is the exception: it signs in only by its runner's token, holds no browser session, and
holds up to four native runner sessions, the oldest ending when a fifth is minted ([AI
players](../play/ai-players.md) §2). For a person, a
successfully verified new login atomically deletes the earlier session before inserting the new one
under an account row lock, which revokes its `sid`s. Concurrent successful logins leave the last
committed session active. Incorrect password proofs or stale credential revisions do not revoke the
current session. A native session lasts 30 minutes from each renewal, at most 12 hours from the password proof.
The [website cookies](../accounts/browser.md#session-cookies) and [game page](../accounts/page-sign-in.md) have their own lifetimes. Explicit logout revokes in the same way. Account ciphertext and device
metadata are not deleted by login replacement or logout.

## Verification

`central-crypto` tests every refusal of the format, each by its exact reason: wrong `aud` and
`iss`, expired and not yet valid at the edge of the tolerance, every other algorithm, a header
with anything more, an unknown `kid`, a key named by another `kid`, a changed payload or
signature, one kind read as another, unknown and duplicate claims, a replayed message, and the
RFC 8037 vectors. `central-outbound` tests the address rules, a name with one private answer,
and that a pin opens no other name. `central-api` unit tests cover canonical origin and metadata
restrictions and the invalidate path. The owned PostgreSQL fixture of `cargo xtask postgres` exercises pending
registration, credential separation, approval privilege rejection, directory
and heartbeat behavior, the official row (one at most, without owner or
credentials; the bridge's heartbeat moves it alone; no registered credential
reaches it; listed when approved, hidden when disabled; the upgrade over registered
gateways), owner isolation, administrator CAS and revocation, absence of foreign legacy IDs,
central single-session replacement including concurrent logins, `sid`s (stable, separate,
bounded), the numbering (every end of a session, no hole after a rollback, no deadlock between
two ending sessions, the sweep's prefix), the push queue (only approved gateways with a path,
bounded attempts, a sender dying mid-call, a page that aged out) and migration 000024 over live
rows. Over real HTTP it exercises the old client's refusal, a gateway token offered at Central
and at another gateway, a capability copied out of a token, a changed token, a token whose session
ended, each bearer on the other's side, a token for one act (its claims, its asker, a player of
the match, and that it is no session), catch-up and a push. No production accounts or credentials
are used. CI must also validate the shared Rust implementation
on Windows, Linux and macOS before release.

## Terms of use

A gateway publishes its terms with `PublishGatewayTerms` under its SSO credential (the bridge
for the official origin), and reads a player's acceptance from the token's `terms`. Published
versions are immutable. See [terms](../accounts/terms.md).
