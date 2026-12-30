# Threat model and review questions

[Documentation](../README.md) › [Security](README.md)

**What this is.** A checklist of trust boundaries and tests. **For** reviewers of a change to Central.

**In short.** For each operation identify the trusted caller, what the service checks and how a test can show that a wrong request fails.

## What to protect

Treat account identifiers, contact links, private objects, sign-in proofs,
keys, play records, audit events and signed packages as separate assets.
Consider an unauthenticated caller, a signed-in caller acting on another
account, a gateway outside its assignment and a client sending malformed data.
Review operator, storage and dependency trust separately.

## Accounts, reports and tokens

**Access to another account’s objects**

Check ownership on every metadata read and object operation.

*Check.* Negative tests across accounts, devices and gateways

**Forged or replayed [Bughunter submissions](../operations/reports.md#signed-in-bug-submissions)**

Only the official bridge can attest a gateway bug. Central resolves the live human session and applies its own time and account-scoped deduplication in the filing transaction. The bridge remains trusted for the underlying submission.

*Check.* HTTP tests for credential confusion and caller-supplied identity or time, database tests for session scope, cut-off, retries and account deletion

**Forged [2026 Bughunter credit](../play/bughunter.md#reviewed-2026-baseline-and-collection) or premature rewards**

An isolated offline operator is trusted to confirm totals. A fixed-path routine admits eligible accounts once. The database supplies release time and enforces the threshold on the 2026 baseline alone.

*Check.* Restricted-role imports, conflicting and concurrent replays, premature reads, direct equipment inserts and late migrations

**Credential replay/downgrade**

Bind the proof to the protocol transcript and migration state. Consume each challenge once.

*Check.* RFC vectors and adversarial replay/destination tests

**Report token theft or misuse**

The [report token](../operations/report-tokens.md) starts with `brt_`.
Central shows it once and stores its digest. It works only on report routes.
The service checks the requested rights, expiry, revocation and the
issuer’s role. A write checks them again in its transaction and records
the token’s action.

*Check.* Every set of rights against every act; revocation between the credential and the storing, and while a change runs; the end of the maker's role while a change runs; a caller who hangs up while the store works; confusion with sessions, cookies and gateways; a body never read for a bad credential

**Token theft/confusion**

Check the fixed Ed25519 header, token kind, issuer, audience and time
bounds. A gateway pass names one gateway. An administrator’s action needs
its own short-lived, single-use token for the exact game and action.
See the [token glossary](../glossary.md#three-signed-token-kinds).

*Check.* Every refusal by its exact reason; a gateway token at Central and at another gateway; a session's token as an act and an act's as a session; a copied capability; a changed token; a token whose session ended

**Hostile gateway**

Central assigns a separate random session identifier for each gateway
and purpose. The gateway checks admission and enforces revocation at its
own tables. Revocations identify sessions without giving a reason.

*Check.* `sid` separation, revocations read per stream under the gateway's own credential

**Missed revocation**

A transaction that ends a session assigns the next sequence number.
Gateways catch up by heartbeat and fetch. Central keeps two hours of
events. A gateway that cannot catch up ends the sessions it holds.

*Check.* Rollback leaves no hole; concurrent ends; sweep keeps a prefix; a page that aged out

**Admin escalation**

Keep the owner and heartbeat credentials separate. The website checks
the administrator role at the point of use and requires a recent password
proof for changes. A change and its audit entry commit together.
See [administration](../administration.md).

*Check.* Compromised heartbeat cannot mutate admins; refused stale, self and last-administrator changes; concurrent removals leave one

**[Administrators](../administration.md#roles) acting on games they play in**

Central checks for a player’s seat in the same transaction that grants
an action. A player cannot administer their own match. Reserving a match
ends the player’s gateway administrator sessions. A role removal locks the
sessions before changing the role. The gateway checks the token against
the session, action, game and match and accepts it only once.
See [gateway passes](../gateways/gateway-registry.md#session-tokens).

*Check.* On PostgreSQL: both seats, each state of a match and a lease that ran out, a host that changes, a standby, an origin registered anew; somebody without the right, the right taken away, a session that ended; a grant beside a removal and beside a reservation, each in both orders, and a sign-in beside each. Over the native listener: the claims, and the token offered as a session

**[Administration from the game client](../administration.md#from-the-game-client-25-december-2026)**

The native interface accepts a closed list of operations and reply fields.
Each change needs a one-use permit bound to the session and action, valid
for 30 seconds. A gateway order also needs a signed token naming the
order and its object. `Admin` belongs to the website and `AdminClient` to
the native interface.

*Check.* Unit: every website-only word unknown to the request, permits against another change, another session, a second use and time, bounds. Over the real listeners: a person refused every question, the website's cookie refused here, no forbidden field and no sign-in name in any answer, a stale password, a permit from before the role was taken; the order token's claims, malformed ones in both directions, and offered as a session

## Ranked matches and public statistics

**[Continuing a Ranked match with one host](../gateways/ranked.md#when-one-host-stays-away)**

Central alone decides who leads and who may certify by itself, under the match's lock and by its own record of pulses and votes. Only a host whose registered owner is neither player may, after both players approved it, two hosts agreed on the opening, and it voted for the last agreed position in the present generation; Central's own gateway has no owner and is neutral. An input that is not certified after 45 seconds stops the match, and the third stop that is one host's alone ends its part in it. A returning host decides nothing before an equal vote; a different one, also from before the loss, is a dispute and ends unrated, unless one of the two is Central's own gateway and the other a player's own: that one is out, on record with the host it contradicted, and the match goes on with Central's. New matches prefer Central's own gateway, then hosts that belong to neither player. No return moves the end of the pause. The host running alone is trusted with that stretch of play.

*Check.* The store suite against PostgreSQL under the runtime role, one test for each row of the [table of cases](../gateways/ranked-replication-assurance.md#who-is-missing-and-what-happens), and concurrent transactions in both orders

**A person's finished ranked matches at the official gateway ([ranked](../gateways/ranked.md#own-finished-matches-in-the-gateways-replay-list), 24.12.2026): a host that asks about somebody who is not there, or about matches it did not run**

The question names a session, not an account, and Central looks it up itself; only the official gateway is answered; the statement names the host's own finished matches and a closed list of columns (game, own seat, the opponent's public name, tag and kind of AI); read-only, paged, and at most a quarter of the gateway's data requests

*Check.* Against the real roles: both players, a third account, a registered host, an administrator's, a browser's, an unknown and an ended session, running and void matches, another host's match, paging; the budget beside a running match's requests

**[Access to Ranked history](../administration.md#ranked-games-18-december-2026)**

Two reads on the browser listener only, the role checked in their transaction like every read; finished matches only; the answer types and the statements name a closed list of columns (players by display name, tag and an AI's public badge; format, times, origin, result, Elo change, how an AI match was made) and nothing of decks, commitments, fingerprints, replicas, commands, login names, addresses, keys, seat tokens or an AI's profile; one request reads at most 10,000 matches, so it holds one of the store's four connections for milliseconds. The role grants access to the match history.

*Check.* On PostgreSQL, distinctive commitments, fingerprints, host ids, ranks, deck results, playing decks and an AI profile absent from every answer, any key naming them absent, reserved, playing and void matches never listed, a person's session and a stranger's token refused, malformed periods refused, pages at 50, 51 and 101, the scan bound with 10,000 matches, a deleted player's matches gone; over the real listeners both reads refused natively and to a person

**The administration's statistics ([administration](../administration.md#statistics-18-december-2026), 18.12.2026)**

One read on the browser listener, the role checked in its transaction; counts, shares' parts and seconds only, no field for an account; at most 366 days, read by a range of the matches' primary key. The activity counts (migration 000069) hold no account and are written by the operator's sweep alone; the runtime reads them, and its startup check refuses a right to write them. Treat the counts as administrative data.

*Check.* On PostgreSQL, the runtime's writes refused and a wider grant refused at startup; malformed periods and non-administrators refused; the sweep's counts by sign-in time, AI players never counted, a week's count never shrinking, deletion after 25 months; every figure by what the suite added; no account's id or name in the answer

**A deck's title and record at a ranked table ([ranked](../gateways/ranked.md#a-deck-at-the-table), 19.12.2026): a title read by somebody outside the match, or early enough to leave an unwelcome opponent for nothing; a text that breaks a screen, a log or a query; a record a client or a gateway made up; a title kept although the privacy notice says none is**

Off until the operator switches it on; off, the request is refused like an unknown operation before anything looks at it, and the title goes nowhere. On, the session fixes the chair, a title is written once, under the match's lock, only while the match is live, and deleted by the update that ends it; the opponent's title and both records are shown only once the game has started. A title is 1 to 128 bytes on one line without control characters or direction marks, bound as a parameter, never logged, and in no page, export, board or message to a host. The record is the settled rating of the pool the assigned host registered, never a value from a request. Deck titles are supplied by players.

*Check.* With the switch off over the real listener, an answer equal to an unknown operation's, and a search of every table for the title; on, the same request over the same database. On PostgreSQL, strangers, hosts, a second title, both seats before and after the start, a title racing the match's end, every way a match ends, a better deck of the same player that the host did not register, the runtime refused every change, and the previous release's role check over the new schema

**Country counts ([administration](../administration.md#countries-18-december-2026), 18.12.2026): a person's whereabouts from an address**

The listener looks up a registration's and a password sign-in's address in DB-IP's table and passes two letters alone; nothing stores or logs the address for it; counts by month, country and event only, no account, a count below five never answered as its number; the runtime can add and raise counts and nothing else; months before the last 25 swept. Off by default: without the operator's table setting nothing is looked up or counted; a table that cannot be read leaves every address `ZZ` and stops nothing. A country total below five is shown as `< 5`.

*Check.* Unit tests of the table (families, gaps, order, refusals by line); on PostgreSQL the runtime's forbidden writes, the grant check, concurrent counts, the "< 5" answer, the 25 months and the sweep; over the real listeners the native and browser sign-ins and a registration counted by country, a wrong password counting nothing, the read refused natively and to a person

## Keys, recovery and account data

**Kept browser chat identity**

The chat identity sealed in IndexedDB under a non-extractable AES-256-GCM key, bound by AAD to account, epoch and tag, written only by the chat's Worker, one record per browser, forgotten on sign-out, at the session's end (also detected at the next page start), on Central's refusal and with another account's chat ([chat](../accounts/central-chat.md)); script in the origin or the profile's owner can take it while it exists

*Check.* Owner, foreign epoch/tag, altered ciphertext/IV and non-exportable key tests; e2e: kept after sign-in, opened after a reload without a password, empty after sign-out

**Vault substitution/rollback**

The client checks the authenticated account, epoch, object identity and revision before accepting an encrypted object.

*Check.* Swapped objects/accounts, stale revisions, fresh-device tests

**Password reset takeover**

An authorized reset replaces the password. Keeping old data requires the master key. See [reset choices](../accounts/account-reset.md#what-a-reset-changes).

*Check.* Email/session possession cannot decrypt or pair devices

**A reset code or a password change on the website**

The pages (12.11.2026; [account reset](../accounts/account-reset.md) §"The website's page", [native login](../accounts/native-login.md) §"Password change") add no request and no crypto: `central-web-crypto` wraps `central-client`'s steps. A reset needs an administrator's one-use code of 160 bits; the passwords, the recovery code and a new vault's code stay in the page's Worker and in the form's fields, which carry no name, and nothing is sent before the islands run; a new vault is asked for only after its warning is confirmed; a recovery code that opens nothing stops before the finish, so the reset code is not spent; an unknown name and a wrong, expired or used code read alike. A change proves the current password twice inside one Worker (the sign-in, then the change's own proof) and wraps the same master key. The password and reset code are entered on the trusted account page.

*Check.* Unit tests of the forms' decisions (the mutants tried are listed in [security assurance](../assurance/README.md), 12.11.2026); `crates/central-web/browser/e2e-site` with a stand-in Central (nothing before the confirmation, refusals alike, no finish after a wrong recovery code, lost and refused finishes of a reset, fields without a name, a submit without script sends nothing); `crates/central-web/browser/e2e-real` against a real Central (both ways, a used code, the old and the new recovery code, the sessions ended, the same master key after a kept reset and after a change, another after a new vault)

**An administrator makes a reset code on the website**

The page (12.11.2026; [account reset](../accounts/account-reset.md) §"The administration's page") adds no request: Central decides who reads and who makes a code, and the page shows the tool only to a session with the role. Nothing that acts is sent before the account is opened, the warning confirmed and the password proven again in a Worker; the session must still be the account the page was opened as. The code is held by the step that shows it, wiped when that step is left or the page put away, and goes into no address, storage, log or field. The administrator sees the code once and must pass it on privately.

*Check.* Unit tests of the page's decisions; `crates/central-web/browser/e2e-site/admin.spec.ts` with a stand-in that refuses as Central's store does (no tool and no request without the role, nothing sent before the password, the order of the requests, the code in no request, address or storage and gone after its step, every refusal and lost answer); `crates/central-web/browser/e2e-real/site-reset.spec.ts` makes its codes on the page

**An account's e-mail address: a stolen session, a stranger's mailbox, a guessed confirmation code**

Optional, and it decrypts nothing and signs in to nothing ([e-mail](../accounts/email.md), 12.11.2026). An address is named only by a session whose password sign-in is under 5 minutes old (the website proves the password once more right before), and becomes the account's only with a code mailed to it: 40 bits, 15 minutes, given up at the fifth wrong code, its digest bound to the account, at most 5 mails an hour and 10 a day for one account. Addresses are not unique and no answer says whether one is in use. The address that is replaced or removed is told, and since 12.11.2026 the confirmed address is told that a reset was finished, that the password was changed or that an administrator made a reset code: read in the change's own transaction under the account's row lock, queued only once the change is committed, tried once off the request, never a reason for the request to fail or wait; no notice carries a code or names the account. Central hands mail to a mailer on loopback only (a resolver that answers one address, no proxy, no redirect) with a token from the private configuration; a mail holds no text a person typed except, in a reset mail, the sign-in name, escaped; no image but the logo the mailer attaches where the operator turned it on (`cid:baylee-logo`), no script, nothing loaded from elsewhere; a code in a link only in the fragment of a code mail's button to the configured site (`#code=`, never in a path or a query, in no other link), which the page takes once, removes from the address bar at once and never sends by itself; no log line and no Debug output holds an address, a name or a code. The account holder must control the confirmed mailbox.

*Check.* Store tests on real PostgreSQL (who may name an address, a stale sign-in, wrong codes and the fifth, a code past its end, another account's code, two accounts with one address, replaced and removed, deleted with the account, the runtime's grants, an administrator's code with the confirmed address read in its transaction and without one); the service on real PostgreSQL with a mailer of the test's own (mail first, a mail not taken leaves nothing, the sixth mail of the hour not handed over, no mailer, naming needs the terms and reading or removing does not, each listener's own session; the three notices of a changed login over both listeners and directly, each to the confirmed address in its language and handed over only by the worker, none for a refused change, an address that only waits or a Central without a mailer, a notice the mailer did not take leaving the reset done); unit tests of the counts with a clock of their own and of the hand-over with a mailer of the test's own (counted whatever the mailer says, no place free, a mailer that cannot send, a bounded queue of notices, a change's notice queued only after the store committed it and never for a refusal, without a mailer or without an address, the mailer never asked on the request, a notice that waits not queued twice); the mailer's client against a stand-in on an ephemeral loopback port (one request as the mailer asks for it, the configured address and no other, no redirect followed, a bounded answer, a silent mailer, the outcomes); rendering tests (no image but the logo when it is on, no script, links to the site only, a code only in the fragment of its button's link, hostile names and sites escaped, every language); browser tests of both pages that take a code from the fragment (filled in, gone from the address bar and the history's entry, nothing sent before the person sends the form, a wrong kind or a malformed code ignored, a signed-out page or one without a waiting address dropping it); redaction tests for `Mail`, `Token`, `Client`, `Email`, `Told`, `MailedReset` and `Delivery`. Not tested: a real mailer and real delivery; that a proxy named in the environment is ignored

**A reset code by mail: probing for names and addresses, filling a mailbox, taking a login through a mailbox**

`ResetMail` is answered `Done` for every name once it is queued: 5 an hour for one client address on each listener; Central mails 30 codes an hour for all accounts together, counted when a code is made, so requests for names that get no mail spend none of it. Its handler reads nothing of any account and awaits nothing, so neither the answer nor the time of the request depends on the name. The code is made afterwards by one worker, through the statement that makes an administrator's code and with its refusals (no administrator's account, no pending account, no unfinished move), only for a confirmed address, valid 1 hour, never over an administrator's code that lasts, once in 10 minutes and 3 times in 24 hours for one account (kept in the database), taken back when the mailer does not take the mail, ended when the address is replaced or removed. It is redeemed as an administrator's code is, and restores the login only ([account reset](../accounts/account-reset.md)). A new mailed code replaces the previous mailed code. The mailbox is part of the reset path.

*Check.* Real PostgreSQL: one answer, byte for byte, for a name that is nobody's, an account whose address only waits, an administrator's and an ordinary account, on both listeners and with a cookie, and one mail afterwards, to the ordinary account; no code within 10 minutes, 3 in 24 hours, a mailed request that leaves an administrator's code as it is, a mailed code redeemed once like an administrator's, a code taken back when its mail was not taken, a code ended with its address; requests for names without a mail spend none of the hour's 30 mails (unit test); through the real listeners five an hour for one address on each and another address served. Unit tests of the hour's count and the queue's bound; the worker with a queue of the test's own (everything queued is worked on, a stop finishes the piece in hand). Not measured: the request's time on a deployed host

**Account deletion by a session thief**

A fresh OPAQUE proof of the password inside the deletion, bound to its session and listener, charged to the login budget; administrators and open moves refused, rechecked under the account's lock ([account deletion](../accounts/account-deletion.md)); a taken-over service can delete accounts

*Check.* Stolen-session, crossed, replaced and lost-answer tests; an appointment racing the deletion; no row naming the account left

**Export over-disclosure**

The session's own account only, a sign-in under 30 minutes, no credential, wrapper, digest or ciphertext, bounded lists

*Check.* Stale, other-kind and foreign-session tests; field-by-field comparison

**Data loss in migration**

Durable state machine, preserved sources, restore proof

*Check.* Failure injection at every transition

## Public requests and resources

**Password attempts and access to a known account**

The service counts sign-in starts and credits a successful proof. Limits
apply by account, by address and to an account at one address. Check the
[sign-in rules](../accounts/sign-in-limits.md#guessing-a-password-online)
for the lifetime of a remembered address and the treatment of an unknown account.

*Check.* Unit tests with a clock of their own for every count and bound (one address at many accounts, many addresses at one account, /64s of one /48, made-up ids, full tables, refunds, refusals that spend nothing, an own place's end, another password forgetting the old one's places); the address the listeners count by, forged hops included; real HTTP and PostgreSQL: seven guesses then `Busy` from every other address and natively, the holder served at home meanwhile, eleven right sign-ins in a row, a made-up id answered like an account's and counted, and on the account listener with a proxy's hop the holder's address served while a guesser's is refused, 30 discoveries a minute and then `Busy` for that address alone, a forged earlier hop included

**Legacy password guessing and verifier theft**

Central's one password path, until the store's deadline ([native login](../accounts/native-login.md#legacy-login)): its own schema and role, the runtime role closed out and both checked at startup; Argon2id under the gateway's fixed parameters only, wiped work memory, constant-time comparison; one answer and the same work for every refusal before the proof; 30 sign-ins a minute in all and five per name, ten failures lock an account for an hour; rows deleted at the close and after the deadline.

*Check.* Wrong password, budget, lockout, replayed ticket, closed move, Central-only name and bridge-refusal tests over real HTTP; role-privilege tests both ways; the gateway's own hash reproduced

**Registration abuse and name probing**

Central issues a memory-bound [registration challenge](../accounts/registration-abuse.md).
The browser solves it in a worker. Central checks the proof before testing
the name. See [registration with an invite](../accounts/browser.md#registration-requests)
for the second route to an enrollment ticket.

*Check.* Over the real listener and PostgreSQL: a proof used twice, raced (one account of three), solved for less than asked, made up; refusals that tell nothing of the name; no account without a spent proof on either listener; the price by look, by an address's haste and by its block; the newer challenge request weighed and both budgeted alike; the older request and an older solution lead to no account. The pinned vector natively, through the Worker's function and in Chromium with the committed module. Unit: once/too soon/expired, the difficulty stored with the nonce, the rise to six and its fall, the ceiling for every combination, lifetimes, the table at the shared budget's full rate, the header facts and user-agent markers, wire shapes, a busy service keeps the challenge, the test knob only lowers; closed registration with and without a valid invite; switch only for a fresh administrator, audited

**Resource exhaustion**

Bound the size, time and concurrency of work at the layer that owns it.

- The [listener](../operations.md#the-account-listeners-connections) counts
  connections and reserves capacity for complete, small bodies.
- The [session checks](../accounts/sign-in-limits.md#a-bearer-nobody-issued)
  separate signature verification from request limits. The store decides
  whether the session still authorizes the operation.
- [Reports](../operations/reports.md#what-the-reports-may-take) have storage
  and upload limits. [Chat](../accounts/central-chat.md#full-inboxes-and-one-senders-share)
  limits deliveries per device and sender.
- A transaction uses its own database connection for all of its statements.

*Check.* Try a withheld body and an oversized request. Cancel each operation
and check that the next one gets its place. Exercise concurrent role changes,
valid and unknown sessions, two reports competing for the last space and
a group message with one full device.

**SSRF through registry**

The revocation sender uses a registered origin, a restricted path and
verified HTTPS. `central-outbound` checks and connects to the same address.
It uses a bounded queue and timeouts, disables redirects and proxies, and
reads the status. The official gateway can use a configured local address
with the same hostname and certificate check.

*Check.* Private, mapped and link-local spellings; a name with one private answer; hostile paths; a pin opening no other name; redirects not followed; no development sender

**A gateway lying about its activity**

The four counts of a pulse are the gateway's own claim, and Central cannot check them ([gateway registry](../gateways/gateway-registry.md#activity-and-the-public-figures)). Each is bounded (100 000, in the wire check, the store and a CHECK), so a claim cannot show an absurd number, and the players in a game are never more than the players connected (the same three places), so a claim cannot contradict itself; they are published only for a gateway an administrator approved and has not disabled, beside that gateway's id, and for 90 seconds after its report; disabling hides them at once. The pulse needs the heartbeat's credential (never a page's cookie, a session, the redemption credential or an `sso`-only token) and is the heartbeat's one statement, so it changes nothing a heartbeat could not and no other gateway's row. The website presents activity as the gateway’s own figures.

*Check.* Over-bound, wrong-credential and rate-limited pulses in the store and over HTTP; more players in a game than connected on the wire, in the store, over HTTP and written to the table past the store; a pulse of the three counts from before the fourth refused by the decoder and over HTTP; pending, disabled and other-row pulses in the store; no pulse on the browser listener; the old heartbeat and directory shapes refusing an activity

**What the public figures give away**

`PublicFigures` is public by design and holds counts only: the number of enrolled accounts and, per reporting gateway, four numbers. No name, origin, address or per-player datum is stored for it or returned, nothing is logged, and one row per gateway is overwritten (no history at Central). The account count is exact and counted at most once a minute, so anyone can watch Central grow, and can see that some registration finished within a given minute, which says nothing about whose (whether a given name exists is `Discover`'s answer already). A reporting gateway's operator publishes how busy the gateway is, minute by minute, to anyone who records it; on a gateway with one or two players that is close to saying when those people are connected and, with the players in a game counted apart, when they play. Reporting is therefore off unless the operator turns it on, and a plain heartbeat withdraws the counts. Requests spend the directory's budgets on both listeners, and the count is one cached number, so asking often costs one page of the gateway table and never a scan of the accounts

*Check.* Field-by-field shapes of the answers; the count against the table with unfinished and deleted accounts; budgets shared with the directory on both listeners

**A forged or replayed donation ([operations](../operations.md#donations))**

Ko-fi's webhook (`POST /v1/kofi`) is the one route that takes a platform's word for a payment. Its token is compared in constant time, as a SHA-256 digest, before any other field is read; every refusal is one plain `400`; the body is at most 16 KiB and never logged; one address has 30 deliveries a minute, spent before the token is read; a transaction is stored once by a digest of its id, so a replay changes nothing. Amounts are decimal text of one rule, bounded per payment (100 000 € after conversion) and in every sum. Whoever holds the token can still make the figures show money that was not given, up to those bounds: the token is a secret like the mailer's and lives only in the service's configuration

*Check.* Wrong, missing and guessed tokens, a flood, replays, malformed and oversized bodies and hostile amounts against the real listener (`crates/central-client/tests/support/donations.rs`)

**What a player's awards tell others ([awards](../accounts/browser.md#awards), 24.12.2026)**

`PlayerAwards` answers for exactly the accounts and callers `PublicProfile` answers, by the same statement, in the same per-address budget and with the same refusal for a private, an unknown and a malformed handle. New in it is one number, the complete Advent years; an unfinished calendar, its doors and any time stay the player's. `OwnAwards` takes the account from the session alone. Neither stores anything about the player

*Check.* A private profile, a deleted account and a made-up name refused alike over the native listener; the cookie's and the client's own answer; an unfinished year reading as none; a reader of 0.5.0 decoding every older answer unchanged

**What a player's ranked games tell others ([the list](../accounts/browser.md#ranked-games-of-a-player), 24.12.2026)**

`PlayerGames` answers for exactly the accounts `PlayerAwards` answers, by the same condition, budget and refusal, and never without a bound of 25 games. It is about two people, so the second one's own switch decides whether they are named, read anew for each page and applied inside the query; the wire has no field for a time, a match, an account, a gateway, a deck or a replay, and the cursor holds a day and a count. `OwnGames` takes the account from the session alone. The public list includes the day of play and follows each opponent’s profile setting.

*Check.* A private profile, a deleted account, a made-up name and a malformed one refused alike; an opponent named, then hidden, then named again as they turn their switch; an opponent without a name; the own list; a block without effect; every field of the answer searched for what it must not say; pages without a gap or a repetition, also within one day; a cursor from another player's list; impossible cursors

**What the donation figures give away**

`PublicFunding` holds totals only: each platform's month and supporters, and the sum of what was given once since a fixed day. No row, id or time of a donation is returned, and nothing that names a giver is ever parsed into anything, stored or logged (`central-funding`). A sum that changes when one donation came alone shows its amount, within the minute the site reads it

*Check.* The wire's closed shape; the route tests' check that no part of a delivery appears in the answer

## Presence, AI players and the assistant

**The push socket tells one account what another did, or shows who is online to whom it should not ([push socket](../website/push-socket.md))**

Nothing is broadcast: news names accounts, from the rows the change locked in its own transaction (a delivery its takers, a contact change the side whose view changed (and only a friendship that began or ended reads anyone's friends, in a task the request does not wait for, so neither the answer's time nor a caller that goes away tells or touches anything of the other side), a group change who sees it in the group snapshot, a session's end that session or its account), and only those accounts' sockets are woken, so an unrelated socket cannot even see a frame's timing; a blocker and a full inbox take no delivery and are told nothing. Presence is the tags of accepted friends with a socket, never a request or a blocked account, in memory only; each account's friends are read again when a contact of its changes, a newer reading always wins, and a failed one closes its sockets rather than keep showing an ended friendship. Bounded: 512 sockets, 32 an address, 4 an account, 60 dials a minute an address and 12 a session, control frames of 131 bytes from the client, one statement a minute for every session; `revoked` only on the store's word that the session ended. Choosing `offline` hides presence from friends.

*Check.* Unit: the registry's addressing, merging and presence with several sockets, readings that race, limits; the frames' refusals and a frame cut in half by news; idle, write and lifetime ends. Real TCP and PostgreSQL: every refusal, an account's fifth socket, an address's 61st dial, one account's news unheard by another from either listener, presence as friends connect and disconnect, `revoked` after a sign-out, a replacing sign-in, the website's end of the client's session, a new password and an expiry found by the check; the store's `Concerns` for every social operation

**A friend learns more of an account's status than it chose to show, or the status is used to track it ([push socket](../website/push-socket.md#status))**

Only the choice (`online`, `afk`, `offline`) is stored, with the account; what the client says it is doing is three fixed values (playing, at a table, idle), and beside them only the table its player shares (the next row), kept in memory while the account holds a socket and heard only from a session that holds one, every report answered alike whether kept or not. An account that chose `offline` is never in a friend's frame: its sockets' opening and closing, a second device, its reports and its idling tell nobody anything, and friends are told only when how it is shown changes; a choice holds its account's turn from before its write until the registry took it, in a task a dropped request does not cut short, and a dial admits in the same turn, reading the choice again if one settled meanwhile, its reading replacing a standing entry's: so the registry takes an account's choices in the store's order and a socket is never admitted under an older choice than the store's; `offline` is taken before its write, so a socket admitted earlier never says `ready` under the older choice meanwhile, and a failed write leaves it hidden; a write has five seconds, and a choice counts as settled however its step ends. A report lives on the sockets of the session that sent it and goes with them. Budgets are spent before the work: a choice's before the terms are read, a report's before its sockets are looked up. Bounded: 10 choices (a statement each) and 30 reports a minute a session, tables of 4,096 sessions; a socket says presence at most once a second, the latest. Friends can see a shared status change as the player enters or leaves a table.

*Check.* Unit: the letters and the reader's fallback, offline never shown (from a fresh registry with the stored choice, on a second device, while it reports or idles), away and activity, a report without a socket, the budgets, the last report winning, the gap between frames; a choice whose request went away is still taken, two choices at once end where the store does, a dial waits for a choice under way and admits with what the store holds, a fresh reading replaces a standing entry's older choice, a failed `offline` is taken, one account's turn never waits for another's and a reading counts nothing, a device's report goes with it, a report is charged before anything is looked at, a frame said takes one held back with it; `offline` taken before its write, a write without an answer letting the turn go, a step that panics still counted, two dials around a choice and a failed second reading; the released client's frozen export types decode the export. Real TCP and PostgreSQL: offline chosen before connecting, two devices and a report unseen by a friend, a report from a session without a socket, each change of choice and activity as the friend sees it and as the account's own sockets do; the stored choice on PostgreSQL 18

**A shared table ([push socket](../website/push-socket.md#tables)) leaks to whom it should not, carries something a friend's client would act on or draw wrongly, forges or overflows a frame, or costs a report it should not**

The client names a table only while its player shares it and it has no password; Central keeps it only with an activity and within its bounds (an `https` origin in its canonical spelling or a numeric-loopback `http` one with its port, at most 200 bytes; a game id of 1 to 40 bytes of `A-Z a-z 0-9 - _`; a name of at most 64 characters, each a `shown_char` (no control, separator or direction character, nor the invisible ones it names); 2 to 8 seats, no more taken than there are), checked after the report's budget is spent, on the session's sockets in memory and gone with them; anything else is dropped and the report heard, and one that does not decode reads as none rather than refusing the report. It reaches exactly the friends the account's letter reaches: nothing while it chose `offline`, nothing to a stranger, a pending request, across a block or to its own sockets, and a change of it is news only to them. Each friend's table is a frame of its own, serialized (a name with quotes cannot close the string or add an event), at most 796 bytes (a const assertion), said with the presence at most once a second, before the presence frame and in one write with one write's time (≤ 300 table frames, about 240 KB at the very most); so no frame is longer than the client reads, however many friends sit at tables. Compatible both ways: `ready` announces tables, so a client sends one to no Central that would refuse the whole report for it (`Request` is `deny_unknown_fields`), and a client before tables passes over `tables` and `table` frames. The table is a client report. Friends see its name, seats and gateway while sharing is on.

*Check.* Unit: the bounds and their every edge (origins of every wrong kind, ids outside the alphabet, names with controls, separators, direction and invisible characters, seats and taken), the lenient reader (`null`, wrong types, a seat count past a byte, a deep value, a later field), a report without a table byte for byte as before, a frozen copy of the previous `ReportPresence` refusing a table and reading a report without one, the frame read back with a name of quotes and backslashes, the longest frame within its bound; the registry: a table reaching shown friends and each change of it, the same table again no news, a table out of bounds or without an activity dropped and not kept, nothing while `offline` and the table back when shown, a block taking it from one friend and not another, its own sockets never told, the table gone with the device; the socket: the table before the presence, a change of it alone, the gap, a clearing frame, a socket opening with every friend's table. Real TCP and PostgreSQL: a friend hears the table and each change, an out-of-bounds table dropped with the activity heard, nothing while `offline` and the table back after it, a stranger and the account's own socket hearing nothing, a block clearing it and nothing after

**AI players ([AI players](../play/ai-players.md)): a person posing as an AI or an AI as a person, an AI seated against a person who refused one or whose client cannot label it, farming or exhausting the AIs, a stolen AI runner token, an operator's plan applied in part, a runner's relays starving the people on its address or the relay slots**

An AI account is created as one by an administrator or the operator alone, has no password and never becomes a person's, and a person's never becomes an AI; it stays one after its first match, the badge comes from it, never from a request, and people cannot choose an AI's name prefix; an AI is no one in social requests; a runner session may make the runner's requests alone (a default-deny table); the operator's plan is one transaction; an absent consent on Join means no AI; AI seats are never tickets, so people's queue rules stay; per-AI and global bounds, host reserve; a runner token of its own kind (`bat_`), stored as a digest, shown once, listing at most 16 AI accounts, at most 366 days, revocable at once with every session it minted in the same transaction, one refusal for every cause, budgets by address and by account, at most four sessions an account, no master key in a runner session (§2, §8 there); a runner's relays count against its address only until their ticket, which Central issued after asking the store whether the session is a runner's, and then in the runners' own budget: 16 an AI account, 32 together (half of the 64 relay slots), 32 proven dials a minute an account and 64 together, paid by the runners before the address gets its dial back, one a seat, checked after the session; `global_seats` at most 32

*Check.* The adversarial checks of [AI players](../play/ai-players.md) §8 and its record's adversarial passes (the whole pull request; "More AI seats at once"), run with the implementation

**The setup of AI players ([AI players](../play/ai-setup.md) §11, §12, 22.12.2026): whose rating is set by hand and what follows from it; when an AI's deck is chosen; what a prompt may say; what a runner's session reads and changes; how much a model changes in its decks; what a runner and a model may write to an administrator and the assistant**

Changes on the website alone, by an administrator with a fresh sign-in, audited with ids and numbers and never the prompt; a rating between 500 and 2,239, only of an account in `ai_players` (a foreign key holds it as well) that is off and in no match, written without a badge; the deck drawn by Central before the pairing, kept when the offer is renewed; decks offered only after the runner's check, and the game host checks again; a prompt only for language models and only to that AI's own runner session, placed after the seat's rules; a model's change off by default, counted by the day under the AI's lock, each a version that can be taken back; the runner's reasons from a closed list or one bounded line, shown as text. A runner token reaches the AIs it names and no other, and revoking it ends that at once

*Check.* The store suite's AI part and the adversarial pass in [AI players](../play/ai-setup.md) §12; the way from the website to the runner over the real listeners

**The AIs of the upper leagues and the faults AI players notice ([AI players](../play/ai-setup.md) §13, §14, 23.12.2026): a rating set by hand that moves people's; an AI in the way of people on the boards; what a model or a runner writes to an administrator; a report that names a person; an account name a model chose; a provider's key or address**

Places, models, ways and limits are changed on the website alone, by an administrator with a fresh sign-in, audited by ids and numbers. A league AI is found within 350 Elo, twice by one person in six hours, by no AI; its first 30 games, and those of a model or an effort that is new, move a person and their deck by at most ten points; it stands on no board of people and holds no numbered place. A fault is accepted only from the runner session of an AI that has a seat in that match, at most 25 a match and 50 a day, each field bounded, out of closed lists where it can be; Central takes the opponent's names out, and the page shows it as text. A name is a proposal under the rules for names until an administrator takes one. Central has no field for a key, a sign-in or a provider's address: the address is the runner's own. A runner's word on how a way stands is a closed list, shown and never acted on

*Check.* The store suite's league part (`central-postgres/tests/support/accounts/ranked/ai_league.rs`); the wire's bounds in `central-api`; the website's specs

**The assistant's drafts for AI players ([the assistant](../website/assistant.md#drafts-for-ai-players), 22.12.2026): a deck's name, a refusal's reason or a prompt that gives the model orders; a change nobody meant; another administrator's answer read; people's data at the provider**

An administrator's request on the website's listener alone, the role read again at every step; the lists inside the fence, with numbers for ids and no person, match or key; the answer one closed object of at most six drafts out of a closed list, refused whole at the first entry that names what is not there or leaves a bound; nothing is changed until the administrator confirms a draft, which then takes the form's own way with its proof, checks and audit; a job belongs to its account and its kind. The administrator reviews a draft before applying it.

*Check.* The desk's unit tests (hostile reason, foreign job, the other kind's poll) and the real-HTTP suite (without the role refused, nothing changed after a finished job)

**The assistant's settings ([the assistant](../website/assistant-settings.md) §8): the provider's key read from the database, a backup or an answer, or sent to another host; players' text redirected by a changed address; a change nobody can trace**

One row, changed by an administrator with a fresh sign-in alone and audited with the kind, the host and the key's fate; the key write-only, sealed under a key derived from the OPAQUE setup and bound to the host it was entered for, so a kept key never follows a changed address and a moved seal does not open; no answer, event or log carries it; addresses held here to `https://` and a DNS name or, for a model server on this host or a network it reaches privately, `http://` and a loopback, private or VPN address, and to `central-outbound` at the call (public addresses for the first, only those local ones for the second, never link-local); the key bound to the host with its port, and optional (4.12.2026): without one no `Authorization` (nor, to Anthropic's Messages API, `x-api-key`) is sent, and a stored one that does not open offers nothing. A dump alone does not hold the key; the backup set, root on the host and the running process do

*Check.* The store's and the real-HTTP suites (every refusal writes nothing; the database and every answer without the key; a moved seal and another installation's read as unreadable) and the browser specs; the asks and the model's answers are the next row's

**The assistant's asks and the model's answers ([the assistant](../website/assistant-settings.md) §2, §3, §5): a player's words steering the model into another answer, a link or an instruction; an answer that fills the client with what the player did not ask for; one account or everyone spending the provider's balance; a dead provider holding players; the words in a log**

No tools and one call per job; the words and the client's lists inside fences of a fresh 128-bit token; the answer read as one closed object, a filter held to the client's own keys, a table to the lists the client sent, notes and names without links, and the client checks it again and shows it before anything is kept; one running job per account, daily counts per account and in all, the calls out bounded, a minute without offer after the provider refuses or is down; a job's log line carries no text

*Check.* The desk's unit tests (the fence, the strict reading, every budget, the rest, the log line) and the real-HTTP suite with the development model; fetched pages come with pass 4

**A waiting room's changes ([the assistant](../website/assistant.md#changes-in-a-waiting-room), 23.12.2026): a player whose name gives orders; names of people at the table at the provider; a start, a new host, an emptied chair or a removed player nobody asked for; a model's text coming back through an earlier proposal**

The room in numbers, a name only where it is a piece of the host's own words and checked to be; the answer a closed list of at most 24 steps, whose only text is a name from the words and names shaped as cards are called, bounded together, and refused whole at an entry that is not right; no person's deck in a step for AIs, and their chair only where the same answer sends them away; a removal only of a person the host's own words send away by name or seat number, read with every name blanked, and in doubt none; a start only out of a plain request for one; an earlier proposal as its closed steps, checked again; the client works out and shows every change, sends only what the host accepts through the host's own controls, and the game host judges it. The host chooses whether to accept a proposal.

*Check.* The API's bound tests (hostile names, every step's bounds, words for a start and for a removal in every language), the desk's (the fence, an obeying model) and the real-HTTP suite with the development model

**Game-log explanations and report reviews ([the assistant](../website/assistant.md) §"Game explanations and voluntary report reviews", §"Structured log explanations"): a hostile event line, phase or draft steering the model; a forged, foreign or mismatched card reference; a mark or link outside the excerpt; a model granting itself a picture of a Universes Beyond printing; an expansion that never ends; hidden information or names in the excerpt**

No tools, no report or game action, the answer inert text; every line, the question and the catalog's own words inside one fresh fence; each reference resolved against the operator's Scryfall snapshot by Oracle id, printing id and finish together, or the whole ask declined before it is charged; answer links only tuples of the ask, marks only inclusive ranges inside its lines, `more_turns` at most to nine turns in all and every larger window a fresh, charged ask; the picture allowlist written by Central alone (triangle stamp, Universes Beyond set or promo type withheld) and a model's own refused; the client checks every answer again. Central cannot authenticate an excerpt: keeping hidden cards, chat and names out of it is the client's duty

*Check.* The API's bound tests (hostile references, ranges, expansions, wire budgets), the desk's (fence, charge only after the catalog, forged art refused, no text in the log line), the loader's (finish, mismatched ids, duplicate prints, faces, all three restricted indicators) and the real-HTTP PostgreSQL suite with the development model

**Help with a zone's cards ([the assistant](../website/assistant.md#help-with-a-zones-cards), 29.12.2026): a card's text or a player's words that give the model orders; a card the player may not choose recommended as one they may; advice where another person plays; hidden cards, names or chat at the provider; a list of cards that costs more than a request should**

Closed types with no field for a name, a chat, a log, a library's order or another hand, and no place for a board in an ask to explain; every entry named by some field, found in the operator's catalogue by Oracle id, printing id and finish before the ask is counted, and at most 128 KiB for the model; the words and every rules text, Central's own copies too, inside one fresh fence; the answer at most three marks and four lines of inert text, a mark only on an offered row that may be chosen or on a card asked about, refused whole at the first thing out of bounds, by Central and by the client with the same code; a mark chooses nothing. The game host decides which actions are legal.

*Check.* The API's bound tests (both edges of every bound, smuggled fields, rows and cards that may not be marked), the desk's (the fence, a hostile card text, an obeying model, a missing card uncharged, an unreadable, a cancelled and a late job, the log line) and the real-HTTP suite with the development model

## Files and browser sessions

**Upload parser compromise**

Isolated bounded validation, no arbitrary execution

*Check.* Fuzzers, decompression bombs, invalid replay versions

**A profile picture's file attacks a decoder or the encoder ([profile pictures](../accounts/profile-pictures.md))**

Every decoder runs in a fresh worker process per upload, sandboxed by its systemd unit (no network, no secret, no file but a private 64 MiB `/tmp`, nothing executable but the worker, ffmpeg and the libraries, no shared IPC, 512 MiB, 32 tasks, 20 s; it ends itself at 19 s); the service links no codec and checks every answer as an attacker's; our own header readers and bounds run before any decoder; ffmpeg, a large C program, runs only inside that unit, from an absolute path, without shell or environment, and sees only raw frames the worker made, never the uploaded file; its failure keeps the still. An SVG's internal subset and entities are refused before any parser; a conversion slot is taken only once the body arrived and held until the worker ended (review of 12.11.2026). The service takes from the worker only one AV1 item (and its alpha), 256 × 256, `nclx` colour, no metadata items, and AV1 headers of at most 256 px. The worker and its process limits form the isolation boundary.

*Check.* Hostile files per format and input path, a mutation fuzzer per decoder entry point, stand-in encoders for every failure, the real libaom for durations and colour (and SVT-AV1, the fallback where libaom is missing, for opaque animations), the worker's crash, hang and abort, and the answer checks bit by bit; ffmpeg inside the production sandbox is the operator's check after deploy

**The profile pictures on the public leaderboards ([ranked play](../gateways/ranked.md#pictures-on-the-boards), 24.12.2026): a public question used to learn who exists, who switched their profile off or who has a picture; to find somebody; to put a load on the store**

The question takes the random account IDs a board's rows already publish, never a name or a tag, and answers only what the same player's public profile shows. Everybody else is absent alike, without a word why. It names no session and changes nothing. At most a page of 40 at a time, by an index, one question for a page, in the address's public budget. The page asks for the IDs of the rows it shows and sends nothing about its reader: the own row is marked from the browser's own note

*Check.* The store's answers for a public profile with a still and a moving picture, a profile switched off, no picture, an account never enrolled, one without a standing and an unknown ID; the bound; the page's one question, its accounts and its silence on the deck ladder in a browser

**The account page and pictures in the game client ([web accounts](../accounts/browser.md#from-the-game-client), 22.12.2026): which of the website's changes a client's session may ask for, and what is decided before a picture's bytes are read**

The requests are named one by one and the rest stay the website's: no password, recovery code, address, download, deletion, gateway or token. `PUT /v1/picture` is decided by its headers and its bearer (no page's origin, one type, its length, the session's budgets, no AI player, terms, block) before the body is read, then takes one of the address's four places and 20 seconds, and goes to the same worker as the website's. The person sees each of these changes on the website and takes it back there; a name is given once, as on the website

*Check.* The native listener's tests over HTTP (each refusal by its status), the store's per kind of session, the closed table of what a client may ask

**Website compromise**

CSP/CSRF/output encoding, isolated credentials

*Check.* XSS/CSRF/session fixation and origin tests

**A browser's sign-in at a gateway ([web accounts](../accounts/pairing.md#signing-in-at-a-gateway-from-the-browser), 19.12.2026): a page that sends people to a false gateway, a stolen or replayed code, a gateway acting on another's sessions, a person signed in at an attacker's account or led on by the page, one account or one gateway holding up everybody's sign-in**

Off until the operator turns it on. Only gateways an administrator approved are targets, and every other origin is refused with one answer. The password is asked for on `baylee.app` alone. The way back is the registry's origin with a fixed path, checked again in the page; nothing of a request is an address or is shown. A code is 32 random bytes kept as a digest, good for 60 seconds, deleted by the first redeem that names it whatever it finds, and bound to the gateway whose credential presents it and to the page's verifier, compared in constant time; the state in the tab that began it keeps a foreign code from signing a person in elsewhere. A play session gives its gateway the token it would get for the desktop client and no bearer at Central; renewing and ending need that gateway's own credential. Only such a credential draws on the budgets of these requests; a player's own capability sent bare is refused before anything is counted, each address has a share, and the official gateway a budget no other reaches. A new password, a deletion, a disabled gateway and the website's sign-out, by either cookie, end it through the revocation stream. The page cannot be framed, takes the request out of the address before anything else runs, and ignores presses for its first 600 ms. The person approves access for one chosen gateway.

*Check.* Concurrent redeems over PostgreSQL; every wrong gateway, verifier, time and reuse spends the code; the same bytes for every refused origin and for a Central without the feature; a player's credential and another gateway's on each request; four sessions of one account asking as fast as one address can while the official gateway goes on; password change, reset, deletion, disabling and sign-out read back from the gateway's revocations; the previous release's role check over the migrated schema; the page's framing headers, fragment, keyboard, screen reader, phone and early presses in a browser

**Signing in Baylee's own page ([the page's sign-in](../accounts/page-sign-in.md), 29.12.2026): a link that leads to a false page or signs a person in to somebody else's account; a request that is not the page's; a stolen, replayed or guessed code or ticket; a stolen website cookie used to approve; Central itself reading the master key; a copied page bearer; the page used for administration or to take the account over; code that runs in the page**

One origin, compiled into the service, which no request and no link can name; the website shows and goes to that origin alone. A request counts only if the browser came straight from that origin (`document.referrer`) and the fragment is the one whose digest stands in the query; one that comes by a move within the page or over another is refused, the right one included. So the answer in the address is made for the page's own key and verifier and is of no use to its reader. The password is typed on the website every time. A code is 32 random bytes kept as a digest, lasts 60 seconds, is spent by the first redeem that names it, and is bound to origin, page key, challenge, account, epoch and website session. The approval carries a proof only the master key's holder can make. The seal needs a secret Central never sees. The page compares the state with its own, so another's code does not sign it in, and spends such a code at once. What the page keeps over a reload holds the master key only under two halves, the browser's and a random one that Central keeps in the session's row, sealed, and gives to the live page session alone: after a sign-out, the account page's button, the session's time, a password change, a reset or the deletion, what is left in the profile opens nothing. The website signs itself out with the approval, or when nothing comes of it, if the consent page signed it in. The bearer works only at the page's listener, which takes the exact `Origin`, reads no cookie (a request with one is refused, a socket's are dropped) and a closed list of operations without administration, password, email, export or deletion; the other listeners refuse the kind, and the store refuses it again. Tickets are single-use, 30 seconds, for one socket. 30 minutes idle, 12 hours in all; ended from the account page, by a password change, a reset and the deletion. **Accepted by the owner:** a script running in that origin, and whoever controls the static files of `play.baylee.app`, can get the master key of whoever plays there; the content policy does not bound that. The browser profile is part of this trust boundary.

*Check.* Every refusal over real listeners and PostgreSQL (`central-client/tests/support/page/`, `central-postgres/tests/support/accounts/page.rs`): a second redeem, an expired code, another origin's, another account's, another verifier, a wrong proof, a request somebody else began and a person approved, revocation from the account page, each kind's bearer at each listener, tickets for the wrong socket. The half gone, and the put-away session refused, after each of those ends (`what_ends_a_page_session`, `a_new_password_a_reset_and_a_deletion_end_it`, `what_ran_out_is_deleted`; over the listeners `ends`, `ends_with_the_password_and_the_account`); nothing kept opens without it (`central-client/src/page/tests.rs`). In the browser (`e2e-site/authorize-page.spec.ts`): the fragment, the shown origin, a false `return_to`, the secret in no request; a request typed, linked from elsewhere, without a referrer, exchanged in the open page, exchanged before the first script, or sent over another; the website's session after an answer, a failure and a refusal

**The website's count of page views**

Off unless a deployment names a file (`views`); then the website's server keeps one number for all pages and all visitors and the day it began, nothing about a request (no address, cookie, identifier or page), in the one file it may write, replaced whole by a rename and refused at start if it is not this server's own. The number is a claim about requests, not people: whoever sends requests that look like a browser's navigation raises it, up to the rate the server answers at, and it stops at its type's end instead of wrapping. It reaches the pages once a minute, so no visitor sees their own visit move it and a page's entity tag does not change per request. The file's directory must be the service's own: a directory others can write lets them point the file elsewhere ([operations](../operations.md))

*Check.* `views.rs` unit tests (what counts, malformed and oversized files, the write), `pages.rs` (a visit counts once and never changes its own answer; a bad file stops the start; the privacy notice names the count only where it is kept)

## Other services and distribution

**Training re-identification**

Data minimization, separated metadata, risk assessment

*Check.* Stream/public replay linkage attempts and log review

**Expedition progress forgery, parallel openings or repeated rewards**

[Tower](../play/tower.md): only the official bridge publishes/claims/results; all 35 immutable nodes must be staged before activation; account locking and request keys serialize starts and choices; the existing claimed game binds a result; distinct season/floor rewards are transactional; hidden nodes cannot be started through calendar endpoints

*Check.* Targeted PostgreSQL tests of draft invisibility, foreign accounts, competing choices, duplicate delivery, consent, withdrawal and deletion; real executor/transport validation remains required before release

**Forged or replayed v2 Tower accomplishments**

[Tower echoes](../play/tower-echoes.md): separate operator-provisioned issuer, live revocation and configured origin; runtime cannot grant issuer authority; native-only ingestion, strict immutable facts, exact receipts and ordered run heads; account deletion and projection updates serialize; permanent reads/export use only the owner's live session

*Check.* PostgreSQL rollback/concurrency/deletion/migration tests and native/browser HTTP scope tests; SDK rejects substituted acknowledgments; one-million-duel intake cap, 128-row exports. A compromised approved issuer can still invent valid facts: Central authenticates provenance, not game replay

**Poisoning/model cheating**

Provenance, quarantine, engine validation, visibility masks

*Check.* Forged transitions and hidden-information leakage tests

**Supply-chain compromise**

Pinned dependencies and actions, SBOM, review; CI builds each release from its tag and signs the package, and the server compiles nothing. The server checks the signature against a key only its operator changes before it reads the manifest, and every file against the manifest ([operations](../operations.md#updates-from-signed-packages)). The key is in an environment only a release tag enters, after the owner's approval, and its job compiles nothing: the signer comes from a job of its own and is held to the hash that job named, it signs only the manifest of the tag and commit it is told, and no build of a tag restores a cache. An older release is refused, whoever signed it. The runtime's grants are applied as the migrator, never as a superuser. This process trusts the build environment and the approval of the release.

*Check.* The installer on a throwaway server: no signature, a stranger's, a changed manifest, a changed payload, an older release, another machine's (`cargo xtask deploy-test`); the package's own tests for paths, sizes, trailing data and a second gzip member. Open: reproducible builds, provenance

**The installer runs as root without a person**

It takes orders from root's files alone and refuses them when somebody else may write them; its unit may write only Central's and the website's folders. It starts nothing of a package before the signature and all hashes are checked; the new service is asked and migrates as Central's user. It waits for ranked matches, a gateway deploy and a backup, dumps before it changes anything, and goes back or stands still and says so. It reaches PostgreSQL through Docker, which is root on this machine

*Check.* The same scenes: a release that does not take the configuration, does not migrate or does not start, with and without a way back; a folder that is not root's; a run that is killed

**Insider/backups compromise**

Least privilege, key separation, encrypted backups

*Check.* Restore drills, access audit and key rotation drill

### Personal cosmetics

Only a trusted offline operator may insert the owner and grant time of a
personal image. Runtime and campaign roles cannot assign a gift. A composite
foreign key binds a personal equipment right to the image and its owner.
An opponent may see the equipped art within the usual live table scope.
Knowing its digest or a prior table ID conveys no inventory access.
