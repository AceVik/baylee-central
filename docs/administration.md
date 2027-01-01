# Central administration

[Documentation](README.md) › Administration

**What this is.** Permissions, account actions, audit records and service
figures. **For** administrators and reviewers.

**In short.** Central checks the administrator role and the session’s
password proof. Some changes need a recent proof. Start at the website’s
[administration pages](decisions/website-moderation.md) or see the
[game client](#from-the-game-client-25-december-2026). Review changes with
the [three-pass method](assurance/README.md).

## Rules

- **One request, on the browser listener only.** `Request::Admin { request:
  AdminRequest }` answers `Response::Admin { answer: AdminAnswer }` for a
  read and `Done` for a change. It needs a browser session (the
  `__Host-central` cookie) whose account holds the administrator role, and
  Central's terms accepted. The native listener refuses it before anything
  else (`browser_only`); a native bearer is no browser session in the store
  either. The game client has a separate request of
  its own on the native listener ([below](#from-the-game-client-25-december-2026)).
- **The role is checked where it acts.** Each read checks the
  administrator in its own transaction; a change locks the administrators'
  account rows first and checks the acting role after the lock, in a fresh
  statement. A removed administrator's next request fails.
- **A change holds one connection, and a stranger's none for long**
  (11.11.2026). A change asks who is acting before it opens its
  transaction, on a connection it gives back at once: a session that is no
  administrator's is refused there and never holds a transaction. Only
  then does it open the transaction, lock, and ask again after the lock
  (that second reading is the one that decides, and it reads on the
  transaction's own connection). Before, the first reading was asked of
  the pool while the transaction already held a connection; as many
  changes at once as the pool has connections (four) waited for each
  other until the pool's three seconds ran out, and every other request
  of the store with them ([security
  assurance](assurance/README.md), the section of that day).
- **Password proof.** A device login alone grants no administrator access.
  [Some changes](#what-asks-for-the-password-again) require proof within
  30 minutes. The website uses `AccountSummary` to decide when to ask
  for a new sign-in. Central checks the proof again in the store.
- **The audit records ids, never words.** An event holds the actor (an
  administrator's account id, or the operator), the action from a closed
  list in `central-postgres` (`Action`: `account.admin_granted`,
  `account.admin_removed`, `account.reset_issued`, `account.tag_changed`,
  `account.erased` (the operator's, [account
  deletion](accounts/account-deletion.md#the-operators-erasure)),
  `gateway.approved`, `gateway.disabled`, `gateway.token_revoked`,
  `gateway.ranked_verified`, `gateway.ranked_revoked`,
  `account.signed_out`, `account.ranked_barred`, `account.ranked_bar_lifted`,
  `report_token.created`, `report_token.revoked`, and for AI players
  ([AI players](play/ai-players.md)) `ai.created`, `ai.removed`, `ai.enabled`,
  `ai.disabled`, `ai.changed`, `ai.settings_changed`,
  `ai.runner_token_created`, `ai.runner_token_revoked`, and for the
  assistant ([below](#the-assistant-2-december-2026))
  `assistant.settings_changed`, and `gateway.order_signed`) and the
  ids it touched. No name, reason, note or key; a tag change keeps the two
  tags, which are numbers; the assistant's change keeps its numbers,
  switches, kind of API, the base URL's host and what became of the key; a
  signed order keeps its word, what the gateway calls the thing it is about and the
  value. Reads are not audited. Each change writes its
  event in the same transaction. Reading a page of it joins today's names
  (31.10.2026): the answer names each account and gateway the page's events
  touch, as it is called now, beside the events; nothing about a name is
  stored with them, so a renamed account shows its new name.
- **Whoever is deleted leaves the audit** (29.12.2026). With a person's account its
  id goes from every event that was about them, and with a tag change the two
  tags, by which others knew them. The event itself, its time and who acted stay. A
  trigger on `accounts` does it (`leave_audit`, migration 000085), whichever way the
  account goes, and runs as the schema's owner, so the runtime still holds no right to
  change an event. An act on an account holds its row before it writes, so none
  is written behind a deletion. Two ids stay: an administrator's in
  what they did, until the event is three years old, also when they delete their account
  later; and an AI player's, which is no person.
- **An order Central signs has its line** (29.12.2026). When an administrator orders
  something at the official gateway ([the orders](gateways/gateway-registry.md#the-orders)),
  the transaction that grants the token writes `gateway.order_signed`: who, which
  gateway, which order and which value. It says that Central signed, not that the
  gateway did it; that is in the gateway's audit. Three things are left out. An order
  that changes nothing (`look_for_update`) has no line. Nor has one for a
  registered gateway: there its owner and whoever they list administer, and this is the record
  of what Central's administrators do. And the account an order is about (`ban`,
  `lift_ban`, `remove`) is not in the line, because that id is the gateway's own: Central
  could not tell whose it is and take it out when they are deleted. At most 30 orders
  a minute are signed for one administrator there; the gateway takes fewer.
- **The runtime decides, and cannot rewrite the record** (decision 4). It
  holds `SELECT, INSERT, DELETE` on `account_roles` and `SELECT, INSERT` on
  `audit_events`, and its startup check refuses any wider or narrower grant
  on either. Deleting events after three years is the operator's sweep. Where
  an AI player's setup names the administrator who changed it, that id goes
  with the account and in the same sweep ([AI players](play/ai-setup.md) §11).

## Roles

An administrator appoints and removes administrators (`SetAdmin { account,
admin }`). Nobody removes their own role, so the last administrator stays;
only an enrolled account is appointed (a pending or unknown one is
`Rejected`), and never an AI player's ([AI players](play/ai-players.md)
§1). The same state again is `Done` and writes nothing. Two administrators
removing each other at once leave one: both lock the
administrators' account rows in id order, the second sees after the lock
that it no longer holds the role, and is refused.

**Administrators administer the official gateway** (owner, 22.12.2026). It is
in no list `SetGatewayAdmins` writes, so `GatewayToken { purpose: admin }` for
one of its origins is given to the holders of this role, from a native session
whose password was proven within twelve hours, as every gateway token. What the
token opens there is the gateway's to say (Baylee's `baylee:docs/protocol.md`
§"Administration from the client"). The role reaches no registered gateway:
those keep the list their owner wrote. Removing the role deletes the account's
`admin` sids of the official gateway in the same transaction, which revokes
them there; the account's sessions are locked first, as issuing a token locks
its own, so a token being made meanwhile is ended too. An `admin` token for any
gateway is refused with `Conflict` while its account plays a ranked match: the
host sees a ranked player under a name made for the match and could not tell
that the administrator who asks to follow or end it is one of the two players.
What they administered before ends with the reservation: every `admin` `sid` of
the people in a match, at every gateway, is deleted in the transaction that
makes the match, and revoked there. Once the match is over they ask for a token
again, which makes a new `sid`.

**One token, one act, one game** (23.12.2026). To follow a running game unseen
or to end it, an administrator of any gateway, registered or official, gets a
token for that act on that game (`GatewayActToken`,
[gateway registry](gateways/gateway-registry.md#session-tokens)). The right is
asked for at each act, in the transaction that grants it. Nobody gets one for a
game of a ranked match they are a player of, in any state of the match, nor for
any game while theirs has no id yet; for another ranked match of that gateway
the token names Central's match. The website has no such request. What the
gateway must check before it acts is in the
[gateway registry](gateways/gateway-registry.md#session-tokens).
Since 25.12.2026 an order that is not about following or ending a game (a ban,
a card block, an announcement, a line to a table, taking somebody out of a
waiting one) has a token of its own on the same terms (`GatewayOrderToken`).
Since 29.12.2026 the list also has a gateway's maintenance, its limits and
switches, its updates, restarts and backups ([the
orders](gateways/gateway-registry.md#the-orders)); which of them need a
password sign-in less than 30 minutes old is
[below](#what-asks-for-the-password-again).

**The first administrator** is appointed by the operator:
`central-service --appoint-admin-stdin` with `{"database": {…the migrator
login…}, "username": "…"}` on standard input ([operations](operations.md)
§"Administration"). It appoints that enrolled account, writes an audit event
with the operator as its actor, and says so on standard error; again, it
changes nothing. It is also the way back in when no administrator can sign
in. The owner's account is the first once it has moved to Central; the
username arrives at run time, so the repository names nobody.

A second change, `ResetLogin { account }`, makes a reset code
([account reset](accounts/account-reset.md), M1 step 2b), audited as
`account.reset_issued`. It is `Rejected` for an AI player, which has no
password and is never given one ([AI players](play/ai-players.md) §2).
The account's confirmed address, if it has one, is told afterwards that
a code exists, not the code and not who made it
([e-mail](accounts/email.md#notices-that-the-login-changed)).

## Reads

- `Accounts { query, before }` → `Accounts { accounts, more }`: newest first,
  50 a page, `before` the last id of the page before. The query
  (`AccountQuery::parse`) is `#` with one to eight hex digits (a tag), or 1
  to 64 bytes of printable ASCII, trimmed and compared without case against
  the username and the display name as a plain substring (`strpos`, never a
  pattern). None lists all. Each row: id, username, display name, tag,
  source, state (`pending`, `enrolled`, `restored`), created, last sign-in,
  administrator, and an outstanding reset code's expiry (since step 2b).
- `Account { account }` → `Account { account, recovery, gateways, audit }`:
  the row, whether a recovery wrapper exists, the gateways it owns (id,
  origin, approved; at most 20) and its latest 20 audit events. An unknown
  id is `Rejected`.
- `Audit { account, before }` → `Audit { events, more, accounts, gateways }`:
  newest first, 50 a page, of one account or all, with the accounts (id,
  display name, tag) and gateways (id, name, origin) its events name that
  still exist, each once, read in the same statement.
- With [private chat files](operations.md#private-chat-files) enabled, the
  service overview and the native `AdminClient` read `ChatMedia {}` give
  live file and byte counts, room in bytes and 30 UTC days of uploads
  and refusals by kind. The native read uses
  `{"operation":"admin_client","request":{"ask":"chat_media"}}`.
  Only the service document sets the limits.
  The website's [report desk](operations/reports.md#private-chat-reports)
  can open an offered copy on request and withdraw a reported file
  after a recent administrator sign-in. Neither view names the owner.
- `Overview` → `Overview { overview }` (31.10.2026): counts for the
  administration's first view, in one statement: enrolled accounts, those
  created in the last seven days, those moved from the official gateway,
  administrators, registered gateways awaiting approval, approved and
  disabled (the official gateway not among them), those heard from in the
  last 90 seconds, and live gateway tokens. No row leaves; one pass over each
  table. The first view asks its other reads (the open reports, the AI
  players, the legacy store, the assistant) after this one and one after
  another, never at once: Central answers an address four requests at a
  time and refuses a fifth as busy (`IN_FLIGHT`, central-http's
  `browser.rs`), which a page that asked six at once ran into
  (4 December 2026). Each of its figures stands from the start and says
  that it is read, or that Central gave nothing.

The queries name their columns and never read a credential, a wrapper or a
document; the answer types have no field that could carry one.

*Accepted limit:* a read checks the role at its start, at `READ COMMITTED`,
so a removal that commits while a read runs lets that one read finish; the
removed administrator's next request is refused. Changes check after their
lock and are not affected.

## Account details

The [About you](accounts/about-you.md) section appears only while the
[service switch](operations.md#about-you) is on. The administrator role
is checked inside each read. A missing value means unknown.

| Read | Scope |
| --- | --- |
| `About` | One account. Registration and password countries, languages, methods, client report, referral, campaign, answers and active dates. Only this administrator view receives the birth date or own words. |
| `People` | Up to 50 accounts. Search, registration country, any reported language, source, registration method, active in the preceding 1–400 UTC days including today, never returned, administrator and ranked restriction. Order by newest, oldest, display name or latest sign-in. |
| `Registrations` | Enrolled accounts observed at registration within the chosen period. Counts by registration country, page language, source, campaign, referring host, reported system and current age band. At most 256 groups per breakdown. |

Never returned means the only observed day was the registration day, before
today and still in the 400-day window. The browser builds the CSV from
successive pages of the current filter. Neither birth dates nor own words
are present in those pages. Rows can move between requests as accounts change.

Weeks start on Monday in UTC. Return counts use activity exactly 1, 7 and
30 days after registration. Recent weeks can still gain returns. The other
counts show registrations, an observed sign-in, a known ranked game in play
or finished at a gateway, and five distinct active days including registration.
Unobserved games do not count. Age bands are 13–17, 18–24, 25–34, 35–44,
45–54 and 55+. Every group below five has its number withheld, including
an empty group. The monthly [country counts](#countries-18-december-2026)
remain a separate measure.

## Gateways, tokens and tags (30.10.2026)

The design's step 7 for gateways, and the owner's request of 30.10.2026 that
administrators edit tags. Every change below needs the recent password and
writes its audit event in its transaction; reads do not.

- `Gateways { state, before }` → `Gateways { gateways, more }`: newest first,
  50 a page, all or those `pending`, `approved` or `disabled`. Each row: id,
  origin, metadata, official, the owner's id, display name and tag, state,
  ranked hosting verification, online, last heartbeat, created, live tokens, and whether it still has a
  `RegisterGateway` credential pair. `Gateway { gateway }` adds its latest 20
  tokens (name, scopes, times; never a token or digest).
- `SetGatewayApproval { gateway, enabled }`: approve or enable again
  (`gateway.approved`), or disable (`gateway.disabled`). Approval puts the
  gateway in the public directory; its tokens sign players in without it
  (owner, 30.10.2026; [gateway registry](gateways/gateway-registry.md)
  §"Gateway tokens"). It stays a person's decision after checking outside
  Central who runs the origin; the page says so in its dialog. Disabling hides
  the gateway from the directory at once, stops its credentials and tokens (the
  joins that authenticate them), and ends its sessions, each revoked. The
  official gateway's row can be disabled too, which hides it; its bridge is no
  approval's to stop. The same state again writes nothing.
- `SetRankedVerification { gateway, verified }` grants or withdraws ranked
  hosting authority. On the Gateways page, select **Approved**, check the
  operator and origin, then use **Authorize ranked hosting**. A verified host
  may report match outcomes to Central. The official gateway needs the same
  explicit grant. Both operations require a fresh browser administrator and
  record the actor and gateway in `gateway.ranked_verified` or
  `gateway.ranked_revoked`. Retrying the current state writes nothing.
  Withdrawing authority or disabling the gateway invalidates its outstanding
  assignments. Re-enabling ordinary directory approval leaves verification off.
- `RevokeGatewayToken { token }` (`gateway.token_revoked`, with the gateway's
  id): the token stops at once. Revoked already is `Done`.
- `SetTag { account, tag }` (`account.tag_changed`): an enrolled account,
  an AI player's too, gets another tag, 1 to `MAX_TAG`. Tags stay unique
  (the column's unique index; a taken tag is `Conflict`), so `Name#tag` does. The event's
  `detail` holds `{"from": old, "to": new}`, numbers only. Gateways take the
  new tag into their projection at the account's next sign-in there
  (Baylee's `take_profile`). The operation returns `Conflict` if the account
  has registered a Central chat device, including in an earlier vault epoch.
  Device signatures, trust records and conversation IDs bind that tag. Setting
  the same tag is always idempotent for an authorized administrator.
  Before chat enrollment, changing a tag preserves pending requests and
  friendships by account ID. Connected friends, pending contacts and group
  peers who can see that tag receive a refresh. Older gateway whisper threads
  remain addressed to the previous tag pair.

  Use the administration interface for a tag change. Direct database writes
  bypass the signed-device guard, audit and session notifications. A client
  holding the former tag can still read its account's contacts. For a first
  device registration, refresh the profile by signing out and in so the client
  signs the current tag locally. Never request private keys, edit a device
  signature or delete a device as a repair. Deletion cascades to ciphertext
  and delivery records.

The runtime has `INSERT` and `UPDATE (enabled, ranked_verified)` on `gateway_approvals`
(never `DELETE`) and `SELECT, INSERT, UPDATE (revoked_at, last_used_at)` on
`gateway_tokens`; the startup check names updatable columns as a list now and
refuses any other column.

## Reports (31.10.2026)

An administrator triages bug and crash reports with `Admin` requests on the
browser listener ([reports](operations/reports.md) §"Triage"): `Reports`,
`ReportFacets`, `Report`, `ReportNeighbours`, `CrashGroups`, `ReportStats`,
`ReportAdmins` and `ReportViews` read; `SetReport`, `ReportsBulk`,
`TrashReport`, `RestoreReport`, `PurgeReport`, `AddReportNote`,
`RemoveReportNote`, `SaveReportView`, `DeleteReportView` and
`SetReportsSeen` change. Triage is the administrators' daily work: it
writes the report's own history (`report_audit`: who, what, the change in
short, never the report's words), not `audit_events`, and asks for no fresh
password; a purge, which cannot be undone, does (`AdminRequest::fresh`).
An assignee is an administrator's account.

## Report tokens (25.11.2026)

An administrator makes and revokes the credentials of the report API
([reports](operations/report-tokens.md) §"Report tokens") on
`/{lang}/account/admin/feedback-tokens`. `ReportTokens` lists them (the live
ones, and those revoked or expired in the last 30 days; at most 128): name,
rights, who made it and when, its end, its last use to the minute, who
revoked it, and whether it is paused because its maker is no administrator
any more. `CreateReportToken { name, scopes, days }` and
`RevokeReportToken { token }` are changes: each needs the recent password
and writes its audit event (`report_token.created`,
`report_token.revoked`) in its transaction. The event holds the token's id
in `audit_events.report_token_id` and no word of it; a page of the audit
names the tokens its events touched, as it names accounts and gateways.

At most 32 tokens are live and 32 are made in a day (`Busy`). The token is
in the answer to its creation and nowhere else, and the page shows it once;
Central keeps its SHA-256 digest. No answer of `ReportTokens` has a field
that could carry either.

**Removing an administrator stops every token they made**, at once and
without a revocation: the query that authenticates a token asks for its
maker's role. The removal waits for what one of them is changing at that
moment, and nothing of theirs is stored after it. Their tokens show as
paused, and work again if they are appointed again; revoke them where that
must not be.

The runtime has `SELECT`, `INSERT` of a token's own columns and
`UPDATE (revoked_at, revoked_by, last_used_at)` on `report_tokens`; it can
change no token's rights, name or end, and deletes none. The startup check
refuses any other privilege.

## Schema: migration `m20261028_000012_administration`

`account_roles (account_id → accounts ON DELETE CASCADE, role CHECK IN
('admin'), granted_at, granted_by)`, primary key `(account_id, role)`;
`audit_events (id uuidv7, at, actor_kind CHECK IN ('admin', 'operator'),
actor_account, action CHECK ~ '^[a-z_]{1,32}\.[a-z_]{1,32}$', account_id,
gateway_id, beta_key_id, report_id, detail jsonb ≤ 1024 bytes)`, with
`actor_account` present exactly for an administrator, no foreign keys (an
event outlives what it names), indexed by account and by time;
`accounts.last_sign_in_at`, set at every password sign-in of either kind
(and by a password change, and by a [device's own key](accounts/device-sign-in.md)), never by
renewal. Only the time, no address.
`detail`, `beta_key_id` and `report_id` are for the design's later steps;
nothing writes them yet. The previous binary, which the installer
restarts when a new one fails, runs unchanged over it.

## The sweep

`central-service --sweep-stdin` with the migration document deletes audit
events older than three years, as the privacy notice allows, (since
step 2b) the digests of expired reset codes and (since the pairing) expired
pairings, (since migration 000072) the play sessions at gateways that ran
out, and (since 000076) clears who changed an AI player's decks, prompt or
rating more than three years ago, (since 000085) what kept an account [out of
ranked matches](#kept-out-of-ranked-matches) and is over, in one transaction, and prints the counts
on standard error. A daily systemd timer runs it ([operations](operations.md)
§"Administration"). The runtime cannot.

## Before it goes live

- The privacy notice's new version (roles, the last sign-in time, the audit
  of administrators' actions and its three years): a draft is for the
  owner's approval; `legal/` is unchanged.
- The owner's account moved to Central and appointed; the sweep's timer
  installed.

## Registration's switch (11 November 2026)

`AdminRequest::Registration` reads whether registration is open and when an
administrator last changed it; `AdminRequest::SetRegistration { open }`
closes it during an attack or opens it again, a change that needs a password
sign-in under 30 minutes old and writes `registration.closed` or
`registration.opened` (no account, no gateway). The website shows it to
administrators on the account overview. The closed beta's keys, which this
section's earlier plans listed, are gone ([registration
abuse](accounts/registration-abuse.md)); `audit_events.beta_key_id` keeps
the ids older events name.

## From the game client (25 December 2026)

The native listener accepts `Request::AdminClient { request: Ask }` from a
game session with accepted terms, a password proof and the administrator role.
The client and the website have separate closed request lists. The store
takes an `AdminSession`, checks its kind and reads the role in the statement
or transaction that acts. A device sign-in needs a password proof first.
The client reads the named fields it understands in `Response::AdminClient`.
An unknown question or a missing role returns `Rejected`. Keep the session.

| Area | Ask | Answer |
| --- | --- | --- |
| Accounts | `overview`, `accounts`, `account`, `legacy_accounts` | Totals, name or tag search, owned gateways, ranked restrictions and transfer progress |
| Access | `account_access`, `picture`, `audit`, `account_games` | Sign-in name, role, reset expiry, recovery state, suspension, devices, session times by kind, terms, picture and its cases, audit and ranked history |
| [About you](accounts/about-you.md) | `about`, `people`, `registrations` | Individual details, filtered accounts and grouped figures when enabled. Only the individual view has the birth date and own words |
| Service | `registration`, `announcements`, `service` | Registration switch, announcement schedule, version, uptime, database and table sizes, pool, push connections, sweep, known backup time, service settings, mail and assistant counts and recent events |
| Play | `games`, `seated`, `seasons` | Results, [seats](#who-sits-in-a-ranked-game) and [calendar](#the-seasons-and-the-tasks) |
| Totals | `statistics`, `countries`, `ladder`, `ai_results`, `challenges`, `chat_health`, `chat_media` | [Statistics](#statistics-18-december-2026), [countries](#countries-18-december-2026), ratings, participation, queues, results and chat counts |
| Gateways | `gateways`, `gateway`, `heartbeats` | Approval, verification, live load, token metadata and the last 24 hours of samples with versions. Page backwards by microsecond |
| AI | `ai_players`, `ai_settings`, `ai`, `ai_drafts`, `ai_runner_tokens` | Players, runner state, setup, drafts, token names, scope and times |
| Assistant and Telegram | `assistant_settings`, `telegram` | Assistant configuration, whether a key is set, usage and the administrator’s own Telegram settings |
| Reports | `reports`, `report`, `report_list`, `report_details`, `attachment` | Summaries, filtered pages, details and files including pictures in bounded chunks |
| Report tools | `report_facets`, `report_neighbours`, `crash_groups`, `report_stats`, `report_admins`, `report_views`, `report_tokens` | Counts, navigation, grouping, assignments, saved views and credential metadata |

Reports have no account foreign key. Use the report filters and the sender
reference already in a report. Do not infer the sender from their name.
Treat notices, reasons, free text, filenames and attachments as untrusted.
Display text literally and never execute attachments.

Service counters for mail and assistant use start with the process. Mail
records UTC day, kind and outcome only. The bounded event list holds fixed
diagnostic categories. Configuration shows only explicitly allowed values.
Other configured values read `set`. An unknown backup time stays empty.

**The sums** (26 December 2026, `central_api::admin::sums`) are of the last 7, 30,
90 or 365 UTC days, today among them, beside those of as many days before, so that
each can show its change; any other number is refused. `statistics` answers no days
before, so it takes 14, 60 and 180 as well, which a client splits in two. They name no account but an AI player's. They and
`statistics` read the most of all questions, and the store has four connections
for everybody: so there are 24 of them in all, they are counted one at a time, whoever asks (a question that
waits longer than 20 seconds is answered `Busy`), each statement for five seconds
at most, and an answer is given again for a minute, for more than 31 days ten
minutes (`central-identity`, `admin_sums.rs`). The role is read for a kept answer
too. Most are
counted from what play leaves behind; two things nothing else keeps are kept
for them since migration 000082. A person's wait is kept with the match it ended in
(`ranked_waits`; older matches have none), so a search that found nobody is in
none of them. `chat_days` holds
for each day how many messages were taken and how many refused, by the error the
sender was told. It is written about once a minute from counts in memory, of
which a restart loses the latest; nothing about a message, its sender or its
reader is in it, and a message a gateway carried itself is not counted. An AI
player's league is no promotion or demotion, nor is the first league after the
placement games.

Expensive native reads, including registration statistics, report searches,
service measurements and heartbeat history, also take a counted turn.

**A change takes two requests.** `permit` names it whole and is answered with
32 random bytes, kept by their digest in memory for 30 seconds. `carry` brings
them and the same change; they are taken whatever comes of it, belong to the
session that asked, and are good for that change and once. A session is given
20 in a minute, and 256 wait at once. The role is read when the permit is
asked for and again by the change.

Every administrator read, permit and change needs a password proven in this session.
The [changes below](#what-asks-for-the-password-again) need it within 30 minutes.
On `prove_again` nothing was done. The [client](accounts/device-sign-in.md) can
prove the password, replace its bearer and ask again.

Use `Session::administer_with_reply` for operations that return data. Display a
new code or token only from the successful carry reply. Never log the JSON,
retry a carry after losing the reply or put its contents into the audit.
The store records the action or report history in the same transaction.

### What an administrator orders (29 December 2026)

| Area | Change | Effect |
| --- | --- | --- |
| Accounts | `set_admin`, `reset_login`, `set_tag`, `rename`, `picture` | Role, one reset code, tag, display name, decision on an exact picture digest or lifting a block |
| Access | `sign_out`, `suspend`, `reinstate`, `erase` | End sessions, keep out until the start of a UTC day or indefinitely, lift the suspension or erase after typing the exact sign-in name |
| Ranked | `bar_ranked`, `lift_ranked_bar`, `begin_season`, `end_season`, `withdraw_task` | Ranked eligibility, current season and published Daily or Weekly task |
| Service | `set_registration`, `announce`, `recall` | Registration and dated notices with languages and importance. All clients can ask `Announcements` for notices in force |
| Gateways | `set_gateway_approval`, `set_ranked_verification`, `stop_ranked_hosting`, `revoke_gateway_token` | Approval, ranked hosting and token revocation |
| AI | `create_ai_player`, `set_ai_player`, `remove_ai_player`, `ai`, `set_ai_enabled`, `set_ai_settings`, `stop_all_ai`, `set_ai_daily_games` | Players, setup, availability and limits |
| Settings | `set_assistant_settings`, `telegram` | Assistant settings and key, personal Telegram controls |
| Reports | `set_report_status`, `set_report`, `reports_bulk`, `trash_report`, `restore_report`, `purge_report` | Triage and retention |
| Work on reports | `add_report_note`, `remove_report_note`, `save_report_view`, `delete_report_view`, `set_reports_seen` | Notes, saved views and seen state |
| Credentials | `create_report_token`, `revoke_report_token`, `create_ai_runner_token`, `revoke_ai_runner_token` | Issue once or revoke by id |

Suspension ends sessions, play and page codes and removes sign-in devices.
The report tokens an administrator made rest while they are suspended.
Only a correct password reveals the reason. A sign-in checks the suspension
again while holding the account row. An administrator cannot suspend or erase
their own account. Erasure uses the account deletion transaction and removes
the matching legacy record for an enrolled account.

### What asks for the password again

| Decision | Password proof less than 30 minutes old |
| --- | --- |
| `Change::sign_in` | All changes above except stopping AI play, revoking a runner token, routine report work and the two conditional actions below. Purge, including bulk purge, and issuing or revoking report tokens always need it |
| `sign_out`, `bar_ranked` | When acting on another administrator. The store checks the role again after locking the account |
| [Gateway orders](gateways/gateway-registry.md#the-orders) | `GatewayOrder::fresh` decides for the precise order. Ending games in maintenance, changing sign-in mode, deleting a player and stopping a game require it |

### Kept out of ranked matches

An administrator can keep a person's account out of ranked matches for 1 to 366
days, with a reason of one line and up to 200 characters (`ranked_bars`, migration
000085; `central-postgres`, `accounts/bars.rs`). Another bar takes the place of the
one that stands.

- **It keeps out of new matches.** A waiting search ends with it, and a new one is
  refused. A match that is reserved or being played goes on and counts: its
  opponent has done nothing. Setting it locks the account's row, which a search
  shares while it joins, so nobody who is kept out is left searching.
- **The player reads why.** `ranked::Request::Barred` answers them, and nobody else,
  since when, until when and the reason; the client asks when a search was refused.
  The bar is in their [account download](gateways/ranked.md#own-data-in-the-account-download).
  The reason is therefore written for the player.
- **Kept until** its time is up (the operator's daily sweep deletes it) or it is
  lifted, or the account is deleted. The audit keeps that it was set and lifted,
  with ids, and neither the days nor the reason.
- An AI player is not kept out: it is switched off.
- It is Central's word on Central's ladder. Who may play at a gateway is the
  gateway's own list of bans.

### The seasons and the tasks

`seasons` answers with a `Calendar` (`central_api::admin::calendar`): the ladder's
latest twelve seasons with their begin, their end, how many accounts played and how
many matches have a result; the Daily and Weekly tasks and the Tower's weeks from 14
days back to 35 days ahead, each published, withdrawn or prepared; and for how many
days without a gap there is a Daily and a Weekly. It names no task and nothing of
what one is about, because whoever administers also plays. The client can begin or end a season at the current time and
withdraw a published Daily or Weekly by id. The official gateway publishes
tasks. A season cannot overlap another one.

### Who sits in a ranked game

A gateway knows a pseudonym for each player of a ranked game and no name, so
its own pages can show none. An administrator of Central who reads such a page
in the game client asks Central for the names of the games on it:
`Ask::Seated { games }`, 1 to 50 of the ids the hosts gave them
(`ranked_matches.game_id`), answered with `Seated { games }`, the latest
first. A game Central does not know, or one that is reserved or void, is
answered with nothing or with what is left of it: neither is an error.

A game (`admin::games::SeatedGame`) carries its id at its host, its match's
id, its format and its two players in their seats' order. A player carries the
account's id, its display name and tag as they are today, an AI player's badge,
and its rating in the format with its rank as the game began: the latest
standing while the game runs, what its receipt says afterwards. While the game
runs a player also carries its deck's title and the deck's own rating. That is
what the two players see of each other at the table
([ranked replication](gateways/ranked-replication-assurance.md)); the deck's
cards are read for its version, as they are for the players, and never
answered. No administrator of a registered gateway may ask: that a host learns
no name is the promise made to its players, and it stands.

An administrator who follows such a game in the client also sees it dressed as
its players do: the sleeve and the playmat each of them presented for the match
(`advent::Request::TableLooks`, and the pictures by `AssetScope::Equipped`,
[Advent](play/advent.md)), for as long as the match is played.

**Off until the operator says so** (`admin_ranked_players`,
[operations](operations.md#the-players-of-a-ranked-game-in-the-administration)).
Until then an administrator is answered `{ "games": [], "switched_off": true }`,
which the page repeats, and sees no look of a match that is not their own. Where
it is on, the looks are bound to the session rule of every question here
(`ADMIN_SESSION`: live, the client's, the role read in the same statement).

The reads are not audited, like every other read of games.

## AI players (26 November 2026)

An administrator creates every AI player on the website ([AI
players](play/ai-players.md) §1, `docs/play/ai-matches.md` §5):
`CreateAiPlayer { settings, tag }` makes a new account with no password,
named as an AI may be (any display name that is not reserved; the `KI-`
prefix is no longer required, 4 December 2026), a fair profile and the
caps, switched off, and answers `AiPlayerCreated { account, tag }`; a taken
tag is `Conflict`. `SetAiPlayer` changes its label, caps and display name,
never its kind or profile (`Conflict`). `RemoveAiPlayer` removes one that
has never been seated and holds no ticket that is not closed; after its
first match it is `Conflict`, and the AI is switched off instead
(`SetAiEnabled`). All three need the recent password and write
`ai.created`, `ai.changed` or `ai.removed` with ids and numbers only. No
request makes a person's account an AI. `SetAdmin` and `ResetLogin` refuse
an AI player; `SetTag` serves one.

How an AI plays is the family `AdminRequest::Ai` (`central_api::admin::ai`,
22 December 2026; [AI players](play/ai-setup.md) §11, §12): its decks, a rating
set by hand, the prompt for a language model and what such a model may change
in its decks. Every change needs the recent password and writes
`ai.rating_set`, `ai.deck_added`, `ai.deck_changed`, `ai.deck_removed`,
`ai.prompt_changed` or `ai.deck_rules_changed`, with ids and numbers only. The
assistant can draft such changes (`AdminRequest::AiDrafts`,
[the assistant](website/assistant.md#drafts-for-ai-players)); it makes
none.

**The pages** are `/{lang}/account/admin/ai` and, for one AI,
`/{lang}/account/admin/ai/<id>` (`islands/admin/ai/`, 27 November and 22
December 2026). The list shows each AI player at a glance: its badge, whether it
is on and, where it plays nothing, why; its Elo and rank in each format, its
games today and its decks. Its own page switches it on or off and removes it (a
`Conflict` says that it has played and is switched off instead), names its mind
and why that stays, with "Copy as new AI" beside it, and changes its ratings,
its decks, for a language model the prompt and the rules, and its label, caps
and name. The list's page also holds the assistant's card, the form
for a new one (its kind is chosen from a list that shows each kind's mark,
the tag is drawn when left empty, a language model needs a daily cap), the settings for every AI with
`Stop every AI`, and the runner tokens: listed with the AI players they
play and their maker (the operator where none), made from a name, 1 to 16
AI players and their days (90 offered), shown once as the report tokens'
page shows one, and revoked. Every form is checked by Central's own rules
before it is sent. Switching off, stopping every AI and revoking a runner
token ask for no password; everything else asks once where the sign-in is
older than 30 minutes. `AdminAccount` carries no badge, so the accounts'
list, an account's page and the reset code's search read `AiPlayers` once
and mark every AI account in them; an AI's page offers neither the role nor
a reset code. The audit names every `ai.*` action in words.

**Without the website.** The live operator signs in to the website as no
administrator, and no operator account is appointed one for this.
`central-service --ai-players-stdin` does what the page does, under the
migrator login from standard input: it creates and changes AI players,
switches them, sets the settings for every AI, revokes runner tokens and
makes one for a runner machine, or lists them, in one transaction through
the same code, its audit events naming the operator as their actor
([operations](operations.md) §"AI players"). The page shows such a token's
maker as the operator.

## The assistant (2 December 2026)

The assistant's provider and limits are one row an administrator edits
([the assistant](website/assistant-settings.md) §8, migration 000059).
`AssistantSettings` reads it: the settings, when they were last saved, and
of the key only the host it is bound to, when it was set and whether it
opens on this server. `SetAssistantSettings { settings, key }` saves them
with the recent password; `key` keeps the stored key, sets a new one, which
Central seals for the base URL's host before it is stored, or removes it.
A kept key never follows a changed address to another host and switching
on needs one tier offered (`Rejected` otherwise, and nothing is written);
the key is optional (owner, 4.12.2026), so on without one, or with it
removed, asks the server without a key. Each save
writes `assistant.settings_changed`; no answer and no event carries the
key.

**The page** is `/{lang}/account/admin/assistant`
(`islands/admin/assistant/`), after the AI players in the menu. It shows
whether the assistant is on and since when it was saved; the kind of API
(DeepSeek, Gemini, OpenAI, Anthropic, OpenAI-compatible), which fills in its own
address and name and never what was typed; the base URL, the model and the
name players see; the key, write-only, in a field no password manager
fills, with its host and time or the word that the stored one does not open
here, and a box to remove it; each tier's switch, effort, token cap and
time; and the budgets. The form is checked by Central's own rules before
anything is sent and puts the keyboard in the field that stops it. Every
save asks for the password once more where the sign-in is older than 30
minutes. The key's field is emptied when a save is done and when the page
is put away. There is no operator's mode for it; the operator's one step,
switching off without the website, is in [operations](operations.md#the-assistant).

## Ranked games (18 December 2026)

The owner's decision of 18 December 2026: administrators see the ranked
history from Central's own record, and nothing is collected for it. Two
reads, on the browser listener only, the role checked in each read's
transaction like every other read; neither is audited (the owner: no read
audit).

- `AccountGames { account, before }` → `Games { games, next }`: one
  account's finished games, from either seat, newest first, 50 a page.
  `next` is where the next page starts, sent back as its `before` (the last
  game's id), and none at the end. An unknown account has none.
- `Games { filter, before }` → `Games { games, next }`: every finished game
  begun in a period, newest first, at most 50 a page. The filter
  (`admin::games::GameFilter`) holds an optional format, who sat at the
  table (`everyone`, `people`, `mixed` for a person and an AI, `ai` for the
  carousel's two AIs) and the period, `from` and `until` in Unix seconds:
  `from` is in, `until` is out, the span is at most 366 days and lies between
  1970 and the end of 9999. Central answers `Rejected` for any other period,
  in the identity service and again in the store.

The period goes by when a match was made, the time its UUIDv7 id carries
(`ranked_matches.id`), not by when it ended: a match is made when the table
is reserved, a few minutes at most before its play begins. So the period is
a range of the primary key, and one request reads at most 10,000 matches of
it below its cursor, newest first (`games::SCAN`), and keeps the newest 50
the filter finds among them. When it finds fewer, the page is short (or
empty) and its `next` is the lowest id it read (the 10,000th below the
cursor, found from the key alone), so the next request goes on below; only
a page that reached the period's start has no next. No request holds a
connection of the store for long, however large the period. Measured on
PostgreSQL 18 with 300,000 finished matches, two thirds between two AI
players: a filter that matched none of them took 330 ms in one statement
before this bound and 10 to 15 ms a request with it; the unfiltered list
2 ms. Pages follow the id alone (keyset): a game that ends
while an administrator pages appears where its id sorts, and no other game
is repeated or skipped. The website asks for the pages one after
another, never at once.

A game (`admin::games::AdminGame`) carries its id, format, the time its
result arrived, about how long it took (from the reservation to the result,
so the wait for both players to sit down counts), the hosting gateway's
origin, how a match with an AI was made (`fill_in` or `carousel`, from
`ai_matches`), and its two players in their seats' order. A player carries
its account id (for its page here), its display name and tag as they are
today, an AI player's badge (kind and public label), its result from the
match's outcome and its Elo change from its receipt. Nothing else: the
statements never read a commitment, a deck, a start fingerprint, a game id,
a receipt's ranks or deck result, a replica, a command, a login name, an
address, an AI's profile or anything of a session, and the answer types have
no field that could carry one. Reserved, playing and void matches are never
listed.

A deleted account's matches go with it: both seats' foreign keys cascade,
and the receipts with the match. So the other player's list no longer shows
them, while its ratings, which counted them, stay. The list is Central's
record as it stands, not a complete history of what an account played.
Casual games never reach Central; the gateway's own administration shows
them.

**No migration.** The runtime already reads every table involved
(`ranked_matches`, `ranked_receipts`, `ai_players`, `ai_matches`,
`accounts`); `ops/grants.sql` and the startup check are unchanged. The
existing indexes carry both reads. Measured on PostgreSQL 18 (the pinned
image) with 300,000 finished matches, two thirds of them between two AI
players: an AI's first page, its page 150,000 matches deep, and a page of a
person with 100 games each took about a millisecond (`EXPLAIN ANALYZE`).
The planner reads an account in many games by the primary key backwards and
one in few by its seat's index (`ranked_matches_account_a` and `_b`), then
sorts the few. Two partial indexes on `(account_a, id)` and `(account_b, id)`
where the match is finished were tried and gave the same times, so they were
left out.

**The pages** (`islands/admin/games.rs`). `/{lang}/account/admin/games`, under
"People" in the menu after the accounts, opens on the last 30 days, every
format and everyone. The filter has a format, who sat at the table, and the
first and last day (UTC days, both included, at most 366); a period Central
would refuse is said beside the fields and never sent. Below the filter, the
games: when each ended (in the browser's time zone), the format, both seats
with the player's handle linked to their page here or an AI player's badge,
how it ended for each and their Elo change, about how long it took, the
host's origin and how it was made (the queue, an AI's fill-in or the
carousel). One account's page has the same list for that account alone,
read once the account is (and not again when a change reads the account
afresh): its opponent, its result and Elo change. Both say that casual games
never reach Central and that the gateway's own administration shows them.
The page asks for a page of games, waits for it, and asks for the next only
then: one request at a time, never several at once. Where Central answers
a short page (its 10,000 matches read held few that the filter keeps), the
page goes on by itself, at most ten requests in a row, until it holds 50
games or the period's start; then "Show more" goes on below, the keyboard at
the first new game. Ten short pages that found nothing say so and offer to
search further. A read that fails keeps what was shown and is tried again
from where it stopped; a role that is gone is said as such.

**The privacy notice** of 2026-12-18 (approved by the owner on 18.12.2026)
says that administrators read the ranked history (its § 6).

## Statistics (18 December 2026)

The owner's decision of 18 December 2026: a statistics page from the data
Central keeps already, with no new personal data. One read, on the browser
listener only, the role checked in its transaction, not audited:
`Statistics { days }` → `Statistics { statistics }` for the last `days` UTC
days, today among them, 1 to 366 (`Rejected` otherwise, in the identity
service and again in the store). Every figure is a count, the parts of a
share, or a time in seconds; the answer (`admin::stats::Statistics`) has no
field that could name an account, and its only words are hosts' origins and
formats.

- **Accounts now:** people's enrolled accounts, and AI players.
- **New accounts:** people's accounts made on each day of the period (the
  page adds them up by week).
- **Ranked matches** on each day and format of the period, by the day they
  were made (their id's time, as the list of games counts its period):
  finished, void, and of the finished those an AI filled in and those of
  the carousel. The page derives the void share and the AI share.
- **People against AI:** how the period's finished fill-in games ended for
  the person, from the person's receipt.
- **Leagues:** the running season's players by format and league, people
  and AI players apart, a player still in the ten placement games of a
  format as unranked, as the ladder shows them; none between seasons.
- **Hosts:** the 20 origins with the most finished games in the period.
- **Durations:** per format, the median and the 90th percentile of the
  period's finished games, from the reservation to the result.
- **Activity:** the sweep's counts (below) for each day of the period: the
  people who signed in, with the password or a device's own key, in the 24 hours
  and in the 7 days before that day's sweep.
- **Retention:** for each of the last 12 weeks' new accounts (by the week
  they were made, Monday to Sunday, UTC), how many signed in
  in each week since, and how many such accounts are left today.

**The activity counts** (migration `m20261218_000069_admin_activity`).
**Off until the operator turns them on** (the sweep run as
`--sweep-and-count-stdin` instead of `--sweep-stdin`), which happens only
once the privacy notice names them; until then the sweep writes no count and still deletes old
ones, and the page says the activity is not counted yet. Central keeps only
an account's last sign-in (`accounts.last_sign_in_at`, which
renewal never moves; a sign-in with a device's own key counts like one with the password), so it cannot say
afterwards how many signed in on a day long past. The operator's daily sweep
therefore writes counts into two tables of their own: `activity_days` (the
day of the sweep; the people who signed in in the 24 hours and the
7 days before it) and `activity_weeks` (for each week accounts were made in
the last 26, the people among them whose last sign-in falls in the sweep's
week so far). A week's count only grows: a last sign-in only moves on, and
the sweep keeps the larger of the old and the new count, so the week's last
sweep has the people who signed in during that week up to it. Counts only:
no account, id or name, AI players never counted. The sweep deletes counts
older than 25 months. The runtime reads both tables and writes neither
(`ops/grants.sql`, checked at startup); the history begins with the first
sweep after the deploy.

**Bounded work.** The ranked figures read the period's matches by a range
of the primary key; the accounts and the activity tables are small.

**The page** (`islands/admin/stats.rs`). `/{lang}/account/admin/stats`, in the
administration's first group beside the overview, reads the last 30 days
first and offers 7, 30, 90 and 365; one request at a time, read again on
request. It shows five figures (accounts, new accounts, ranked games with
the void and AI shares, people against AI, the latest activity counts),
then tables: by format (finished, void share, AI fill-in, carousel, AI
share, median and 90th percentile in minutes), by week (Monday, UTC; new
accounts, games, shares, the mean daily and the last weekly activity
count), the season's leagues, the hosts with their share, and the
retention grid (each of the last 12 weeks' accounts, how many signed in in
week 0 to 11 after, with the share; weeks to come empty). Nothing on it
links or names an account. The browser suite (`admin-stats.spec.ts`)
checks the figures and tables against a stand-in's answer, the periods,
the empty states, a failed read and a lost role, German words and number
forms, and axe in both colour schemes and at 320 px.

Under the island the server renders the client's downloads (owner,
18.12.2026): the download page's two tables (`download::download_tables`),
per system and architecture for the newest release and all of them, and
every release in a row with its sums, open here. The counts are not
Central's: `central-web-server` reads them with GitHub's release list
(`docs/website/website-design.md`, the download page), so they show
whatever the period, and an installed client's updates count too
(downloads, not people). The card is `.admin-only`: like the rubrics, it
shows to an administrator alone (`html[data-admin]`); the figures are
public anyway.

**The privacy notice** of 2026-12-18 (approved by the owner on 18.12.2026)
says what these counts are and how long they stay (its § 3, § 7).

## Countries (18 December 2026)

The owner's decision of 18 December 2026: monthly counts of registrations
and password sign-ins by country, aggregates only, with no link to any
account. One read on the browser listener, the role checked in its
transaction, not audited: `Countries` → `Countries { counts }`, the last 25
months (the running one among them), newest first, each count a month's,
a country's (ISO 3166-1 alpha-2, `ZZ` for unknown) and an event's
(`registration`, `sign_in`). **A count of one to four is answered as `null`,
never as its number** (`admin::countries::Tally`, which refuses to carry a
number below five), and the page shows it as "< 5". No count is kept by the
day.

**Where the country comes from.** Central's listener (`central-http`) looks
the address a request came from up in DB-IP's "IP to Country Lite" table
(CC BY 4.0), which the operator downloads each month and names in the
service document ([operations](operations.md#countries)); the table is
read once at the start into two sorted lists of ranges (IPv4, IPv6) and
looked up by binary search, in safe Rust and with no new dependency. It
does so only for a registration (`Register`, the website's) and a password
sign-in (`LoginFinish`, on either listener), and hands the account service
the country's two letters alone (`Seen::country`); an IPv6 address is looked
up by its /64, as the listener counts it. The address never reaches the
account service or the database for this, and nothing logs it.

**Off until the operator turns it on.** The service document's `countries`
path is the switch, and it is absent by default: without it nothing is
looked up and nothing is counted, not even `ZZ`. The operator sets it only
once the privacy notice that names the counts (2026-12-18, approved by the
owner on 18.12.2026) is deployed. With the path set, a
file that cannot be read counts every address as `ZZ`, and the service
starts all the same.

**Counting.** After a registration or a sign-in succeeded, the account
service adds one to the month's count of that country and event
(`country_counts`, migration 000070) outside the request's own transaction;
a count that cannot be written is lost and refuses nothing. A wrong password
never reaches the finish. The runtime may add rows and raise a count and
nothing else (`INSERT (month, country, event, count)`, `UPDATE (count)`);
the operator's daily sweep deletes the months before the last 25.


**The page.** The statistics page (`islands/admin/stats.rs`) reads the
counts after its statistics, one request after the other, and again on
refresh; a change of period does not ask for them again. It shows one
month at a time, the newest first, each country with its registrations
and sign-ins, the most sign-ins first; a count below five reads "< 5", a
country without a count for an event 0, and `ZZ` "Unknown (ZZ)". Under
the table stands DB-IP's attribution, "IP Geolocation by DB-IP", linked to
<https://db-ip.com>. The browser suite (`admin-stats.spec.ts`) checks the
rows, their order, "< 5", the month's choice, the attribution, the order
of the reads and a failed read of the counts beside standing statistics.


**The privacy notice** of 2026-12-18 (approved by the owner on 18.12.2026)
says that the country of an address is looked up for these counts and kept
only as a count (its § 3, § 7).

## Personal Telegram settings

The [optional Telegram panel](operations/telegram.md) is on the
administrator overview. An administrator can read only their own
settings through the website. Changes require password proof less than
30 minutes old. The audit records
`telegram.changed`, `telegram.linked` and `telegram.removed`. No destination
or credential goes into the audit.
