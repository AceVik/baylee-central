# Deployed operation

[Documentation](README.md) › [Operations and development](operations/README.md)

**What this is.** The runbook for Central and the website. **For** operators.

**In short.** Follow the [signed update procedure](#updates-from-signed-packages).
Review each optional service before enabling it.

Optional public MCP reads, browser-approved account reads and local operator telemetry are configured through the service's stdin document. See [Central MCP](website/mcp.md).

The offline campaign operator procedure is in [private Advent provisioning](play/advent-provisioning.md).
For reviewed 2026 Bughunter totals and their private catalog, follow the
[Bughunter provisioning procedure](play/bughunter-provisioning.md).

This runbook covers the deployed launcher and its database connector. It is an
operator procedure, not a release approval: the gates in
[the implementation plan](history/implementation-plan.md) still apply. Registration, sign-in, a password
change and a reset with an administrator's code on `baylee.app` are served by
the browser listener ([below](#the-browser-listener)) once it is configured.
An account's e-mail address and a reset code by mail need the `mail` block
([below](#mail)). Configure [browser sign-in at a gateway](#the-browsers-sign-in-at-a-gateway)
separately. See also [session renewal](#sessions).

The optional `tower_origin` setting enables identity access to the separate
Baylee Tower authority. It accepts a distinct canonical HTTPS origin and is
disabled when absent. [Tower access](play/tower-access.md) describes migration
30, runtime grants and the online introspection contract; it enables no game
hosting or Tower economy inside Central.

## Deck placement after edits

Apply migration 000074 with its matching service under the [signed update procedure](#updates-from-signed-packages).
Back up before applying it, stop the old writer and apply the normal
grants. There is no global rerank. Confirm an existing list resumes its
record, then preview edits at and beyond 75% on a dedicated test account.
Verify a credited version shows its own wins, losses and draws. Legacy
table readers keep titles but may lack that version's standing until its
tenth result. After credited settlements use a forward fix or reviewed
restore. An older binary would lose track of inherited progress.

## The setup of AI players

Migrations 000076 and 000077, the grants and their service bring the setup of
AI players ([AI players](play/ai-setup.md) §11, §12). They change no row: an AI
without a deck here plays its runner's files, and a runner from before keeps
working. The runners follow once Baylee's pin names this revision. After a
rollback of the service, the tables stay unused and every AI plays its runner's
files again.

Migration 000080 brings the AIs of the upper leagues and the faults AIs report
(§13, §14). Apply the grants with it. The binary before it starts over both, so
the way back stays open: league AIs and what they did stay unused, and a model
exchanges cards by the number a day it had before. Switch the league AIs off
before going back, since that binary knows neither their limits nor their
substitutes. Runners built between 000076 and 000080 do not read the new setup:
update them with the service. Older ones, which ask for no setup, play on.

## The deck lift

Migration 000075 and its service bring the deck rule of 22.12.2026
([ranked play](gateways/ranked.md#what-a-deck-counts-and-where-it-starts)). It
applies from the first match that settles under the new service. Apply the
migration, then the grants (the runtime writes one more table and reads
another), then switch the service. The service before it still starts on the new
schema and grants, so the way back stays open. It settles by the earlier rule
and leaves the deductions that decks still owe as they stand. Between migration
000079 and the start of the new service no match is settled (the installer stops
the old one first), and after a rollback the lift below is not run: it replays
every match since that migration by the new rule.

The decks that began at 150 are lifted afterwards, by hand and once
([what it
does](gateways/ranked.md#the-lift-of-the-decks-that-began-at-150)):

1. Back up. Run `central-service --lift-decks-stdin` with the migration
   document. Without more it is a dry run. It prints, by format: how many decks
   change, the median and the largest change, the decks by league before and
   after, where the season's first twenty stand afterwards, and every changed
   deck that ends above 2,000 Elo. It prints no name and no ID, and the same
   data always gives the same report. It writes nothing and holds nothing up.
   Decks with games that no receipt ties to them have a line of their own; each
   such game counts as lost.
2. Show the owner that report. Only after a yes run it again with
   `"apply": true` in the document. Settlements wait for the few seconds it
   takes; one that waits longer than five fails and the host sends it again.
   If it says that it failed, start a dry run: the answer to the commit may be
   all that was lost. "An earlier run lifted" means that it was written.
3. `"undo": true` takes it back, again as a dry run without `"apply": true`.
   Every deck keeps what it won or lost since. Lifted decks that a new list was
   built from since stay lifted; the report counts them. So decide soon.

## Signed game media

Central serves private sleeves and playmats only to authorized clients.
Keep artwork and operator packs out of both repositories and public hosting.
After the first client release with the media verification key, compatible
changes need only a signed catalog update and private provisioning.

1. Review the final files offline. Hash each complete WebP independently,
   including its poster and any embedded animation. For a dual-codec
   [operator pack](play/bughunter-provisioning.md#private-catalog), hash the
   two reconstructed files separately. The combined pack digest cannot
   authorize either download. Never approve a digest solely because Central
   reports it.
2. Follow `baylee:docs/dev/media.md` in the current Baylee client checkout
   ([initial runbook](https://github.com/AceVik/baylee/blob/60f0c0d3f4b9978c7c7b3bbf2945f15e985c90f6/docs/dev/media.md)).
   Add only the reviewed file digests to `media/approved.sha256`, increase
   `media/revision` and verify the published signed catalog. The media signing
   key stays outside Central.
3. Use the [Advent and Ranked](play/advent-provisioning.md) or
   [Bughunter](play/bughunter-provisioning.md) procedure. Stop on any digest
   mismatch. Confirm access with an entitled client and denial without rights.

## Assistant card catalog

Set `CENTRAL_ASSISTANT_CARDS_PATH` to an absolute path to the same trusted
Scryfall all-cards JSONL snapshot used with `--cards-ingest-stdin`. The
file may be gzipped with a .gz extension. Provide one full object per line,
including English records and Oracle text. Mount it read-only and outside
web or user-writable directories. Install a verified replacement atomically
and restart Central when updating the catalog. No database changes are needed.

At startup a background reader builds the local lookup without network
access. Look for `assistant card catalog ready` before testing the task.
While absent, still loading or invalid the offer omits structured log
explanations and help with a zone's cards. Existing assistant tasks still
work. A printing that is newer than the snapshot is refused by both, uncharged:
replace the file after a set comes out. Duplicate printing IDs,
invalid JSON, an empty English index, a record at or above 1 MiB or over
two million supported printings invalidate the snapshot. Only the operator
selects this file. Remove the setting and restart to disable these tasks.

## Launcher modes

`central-service` takes exactly one mode argument and no other argument. Every
secret arrives as one bounded JSON document on standard input (at most 128 KiB),
never in argv or the environment. Unknown fields fail closed. Anything else
than one known mode prints the usage and ends with status 2, which no mode
ends with (since 26.11.2026; status 1 before). `--modes` prints the modes
this build knows as one JSON line, `{"modes": ["--dev", …]}`, reads nothing
and connects to nothing, so that a tool can ask before it relies on one; a
build older than it ends `--modes` with its usage and status 1.

- `--accounts-stdin` serves the native account protocol. The endpoint is
  `https://central.baylee.app`, and the official gateway is the compiled
  `OFFICIAL_ORIGIN` with its compiled aliases (`central_api::OFFICIAL_ALIASES`,
  its old address, which is also the legacy migration's); no address is
  configurable. Only `"deployment": "staging"` takes staging's compiled names for
  all of them ([running staging](#running-staging)).
  Input:
  `listen`, `database`, `opaque_setup`, `bridge`, `token_keys`
  ([below](#rotating-the-signing-key)), and optionally `browser: {"listen": …}` for the
  browser listener (absent means off), `legacy: {"database": …}`, the legacy store's own
  login (absent means no legacy sign-in; [the legacy store](#the-legacy-store)),
  `official_address` ([the official gateway](#the-official-gateway)'s address on this machine),
  `mail: {"endpoint": …, "site": …, "token": …}`, the mailer on this host
  (absent means Central sends no mail; [mail](#mail)), `pictures: {"socket": …}`, the
  picture worker's socket (absent means uploads answer `Unavailable` and stored pictures
  are still served; [profile pictures](#profile-pictures)), and
  `funding: {"liberapay": …, "github": {"token": …}, "kofi": {"token": …, "record": …}}`,
  the donation platforms (absent means Liberapay's public figures and nothing else;
  [donations](#donations)), and `call_relay: {"listen": …, "public": …}`, the relay for
  calls that find no direct way (absent means off; [the call relay](#the-call-relay)).
- `--check-accounts-stdin` reads a service document as `--accounts-stdin` would, connects to
  nothing and exits, so that a build can be asked whether it would start; a `mail` block or a
  picture socket the service would refuse is refused here too. The installer asks it before
  it stops anything.
- `--check-database` takes just `database` and `legacy`, each a database login
  in the same form as `database` below, and `deployment`. It opens the pending, account and legacy
  stores, checks their privileges, reads registration and checks a legacy lookup.
  It starts no listeners or jobs and emits no rows. The HTTP liveness route has
  no database query.
- `--migrate-stdin` applies pending migrations once under the migration login
  and exits. Input: `database`, and on [staging](#running-staging) `deployment`. The
  service never migrates by itself.
- `--migrations` prints the migrations this build knows, and those without a way back, as one
  JSON line, `{"migrations": […], "one_way": […], "row_changes": {…}}`. It reads nothing and connects to nothing; the
  package's manifest is made from it.
- `--after-restore-stdin` and `--erase-accounts-stdin`, under the migration
  login, are the operator's two steps after a restore of an older backup
  ([below](#after-a-restore)).
- `--legacy-import-stdin` and `--legacy-deadline-stdin` import the official
  gateway's legacy accounts once and set the legacy store's deadline, under the
  migration login ([the legacy store](#the-legacy-store)).
- `--import-reports-stdin` copies the feedback service's open reports once,
  under the migration login ([reports](#the-one-time-copy-of-the-feedback-services-reports)).
- `--generate-secrets` writes a fresh `{"opaque_setup": [...], "bridge": [...], "token_keys": {...}, "push": {"vapid_key": [...]}}`
  document to standard output and refuses when standard output is a terminal.
- `--generate-token-key` writes one new signing key, `{"seed": [...], "public": [...]}`, for a
  [rotation](#rotating-the-signing-key), and refuses a terminal the same way.
- `--dev` and `--dev-accounts-stdin` are the local development modes described
  in [dev mode](operations/dev-mode.md) and [native
  login](accounts/native-login.md).

`listen` is a numeric loopback socket address. The listener speaks plain HTTP
on loopback only; a TLS reverse proxy terminates `https://central.baylee.app`
and must pass the original `Host` header unchanged (Caddy's `reverse_proxy`
does). Every other Host, an `Origin` or Fetch-Metadata header is refused.
Forwarded headers confer no identity and no credential; the proxy's
`X-Forwarded-For` hop shares out the places of late and large bodies
([below](#the-account-listeners-connections)) and, since 11.11.2026, is the
address the sign-in's guesses and the address budgets are counted by
([below](#sign-in-guesses-and-address-budgets)). `/health/live` answers;
`/health/ready` deliberately answers 503, so no proxy or supervisor health
check may use it. SIGTERM or Ctrl-C closes the listener, drains briefly and
closes the pool.

### The account listener's connections

The deployed account listener takes 128 connections at once (the policy's
most; a development listener 32), one request each: its headers within three
seconds, the request with its body within five (a report part's upload
within 60).

A body of at most 64 KiB that is there a quarter of a second after its
headers needs nothing more; a client sends its body with its headers, so
this is every sign-in and almost every other request. A body that is not
there by then, or a larger one (up to the 1 MiB of an encrypted object, or
one without a length), needs a place:

- four places per client address, IPv6 by its /64;
- a quarter of the listener's connections for all addresses together (32 of
  128);
- past either, 429 with the route's fixed text at once, which a client reads
  as `Busy`, before another byte is waited for.

A late body gives its place back when it has arrived, a large one when its
request ends. So bodies that are announced and withheld hold at most 32
connections, four an address, each for the request's five seconds at most,
and 96 connections stay with requests whose small body is there; no more
bodies of up to 1 MiB are in memory at once than before (32).

The address is the last `X-Forwarded-For` hop, which Caddy sets to the client
it saw (its default; without `trusted_proxies` it ignores a client's own),
and it counts only when the connection comes from loopback; a request
without a well-formed one counts by its peer. Only these places and the
budgets of the next section follow from it. Two things follow for the proxy:

- If the proxy does not send the header, every client counts as `127.0.0.1`
  and all of them share four places: small requests go on, but large writes
  and late bodies meet 429 early. A CDN in front of Caddy has the same
  effect: the last hop is then the CDN's address, not the client's.
- Every local and end-to-end run arrives as `127.0.0.1` and shares its four
  places for late and large bodies.

What this does not bound: eight addresses that withhold four bodies each
hold all 32 places, and until one comes back the late and large bodies of
everyone else are refused (429), while every request whose small body is
there is still served. A flood of whole requests is a matter of rate, which
the proxy or the network must limit; the firewall's limits
([below](#connection-limits-in-front-of-the-proxy)) bound the connections
one address opens and holds, not the requests it sends over one. Caddy can keep withheld bodies away
from Central altogether (from its documentation, not tried here): with
`request_buffers` it reads a body up to that size before the upstream sees
the request. Caddy then holds such a connection itself, under its own
limits (`timeouts`), which were not reviewed here.

```caddyfile
central.baylee.app {
	# The account listener. Caddy sets X-Forwarded-For to the client it saw;
	# no trusted_proxies here, so a client's own value is ignored.
	reverse_proxy 127.0.0.1:28790
	# Optional, from Caddy's documentation and not tried here: read a body of
	# up to the wire's 1032 KiB before Central sees the request (a report
	# part's longer upload is passed on after that much of it). The line
	# above then becomes:
	#   reverse_proxy 127.0.0.1:28790 {
	#   	request_buffers 1032KiB
	#   }
}
```

### Ranked game relay

The account listener serves `GET /v1/ranked/socket` over HTTP/1.1 Upgrade. The
site-wide Caddy rule above covers it. With a route allowlist, add this exact
path to the account listener's WebSocket rules. Preserve Host and Upgrade,
disable access and body logging, and allow long-lived bidirectional streams.
The native client sends its single-use relay credential in the first masked
binary frame. Admission shares the push listener's per-address socket and dial
limits. At most 64 game relays can run at once. Each uses one additional
outbound file descriptor compared with a push socket. A relay whose credential
Central issued for an AI runner's session (it asks the store as it issues one)
leaves those per-address limits once the credential is read and its session
still stands: its address gets back the dial and the place, and the relay
counts in the runners' own budget instead: 16 an AI account, 32 for all
runners together (half of the 64, so the other half stays with people), 32
such dials a minute an AI account and 64 for all runners (past them the
address pays the dial), and one relay a seat, a newer one closing the older
([AI players](history/ai-seats.md), "More AI seats at once (28
November 2026)"). Until its credential is read, a runner's relay counts
against its address like anyone's: a runner that dials all its seats at once
can fill its address's 32 places for that moment.

Central creates a fresh connection to the currently authorized game host.
Production requires public DNS answers, a trusted TLS certificate for the
registered gateway name, and an HTTP/1.1 WebSocket endpoint. Every resolved
address must be public. Central connects to the addresses it checked and
verifies the registered hostname during TLS. Only explicitly selected numeric
loopback development origins can use plaintext. The upstream handshake sends
the game identifier, a gateway-issued single-use ticket, and game protocol
version 70. Exclude this route's query string and request credentials from
gateway and proxy logs. The gateway receives Central's network address.

Central checks the grant before connecting, after the host accepts, and every
three seconds thereafter. A failed or timed-out check closes both streams.
After reassignment or disconnect the native client requests a fresh ticket.
Allow 64 KiB per client message and 16 MiB per gateway projection, including
fragmented messages. The relay closes a connection after twelve hours.

### The push socket

`GET /v1/ws` on the account listener is a WebSocket for signed-in Baylee
clients ([push socket](website/push-socket.md)). Caddy's `reverse_proxy`
passes a WebSocket upgrade on as it is, with no directive of its own; that
the deployed Caddy does so for this route has not been tried here, and is
the operator's check after the first deploy that serves it (a signed-in
client shows its friends online, or `curl` against the public name with
the handshake's headers and a bearer is answered `101`). Nothing about it
is logged.

- **File descriptors.** Each socket is a connection of its own besides the
  listener's 128, up to 512 at once, and a game relay holds one more, to its
  host (64 at most). The unit sets no `LimitNOFILE`, so the service has
  systemd's 1,024. One listener's sockets, both listeners' connections and the
  database's fit below that, but the browser listener has 512 sockets of its
  own: both full, with the relays and the connections, are past 1,024 (512 +
  64 + 512 + 256 and the pools). At the limit an `accept` that fails stops the
  listener, so the unit should set `LimitNOFILE=4096`
  ([below](#supervision)); a change that raises the sockets' or the relays'
  limits needs it raised with them.
- **The firewall** (`ops/central-limits.nft`, next section) counts a
  socket's connection to Caddy among the 512 an address holds.
- **Its sessions** are checked once a minute in one statement for all
  sockets; one that cannot be checked twice in a row closes them all, and
  their clients poll and dial again. A stop closes every socket (1001), waits
  three seconds, then ends the rest.

### The call relay

Two clients whose networks do not let them reach each other pass their call
through Central ([the relay](accounts/calls.md#the-relay)). It is off until
the service document has this block. Before that, check that the published
privacy notice says that a call may pass through the server, sealed, with the
addresses of both sides in memory for its length.

```json
{
  "call_relay": {
    "listen": ["203.0.113.7:3478", "[2001:db8::7]:3478"]
  }
}
```

- `listen`: one to four UDP addresses. Name the machine's own addresses, one
  for each IP version, and not `0.0.0.0` or `[::]`: a machine with several
  addresses could otherwise answer from another one than was asked, and the
  client's router would drop it. Any port from 1024 up needs no right; 3478 is
  the usual one for calls, which many networks let through.
- `public`: the same as clients reach them, for a machine behind an address
  translation, for example `"listen": ["10.0.0.5:3478"], "public":
  ["203.0.113.7:3478"]`. Without it clients are told `listen`.

`--check-accounts-stdin` refuses a block the service would refuse. An address
that is not there when Central starts (an IPv6 address often comes late) does
not stop it: Central says so once, tries again every ten seconds, and the
WebSocket serves until then.

**The unit** needs no change: `RestrictAddressFamilies` has both families, and
the ports are unprivileged. The two addresses take two file descriptors and two
threads, and a WebSocket is one of the listener's 512 sockets.

**The firewall** must let the UDP port in, for both IP versions, for example

```sh
sudo ufw allow 3478/udp
```

`ops/central-limits.nft` does not count it. Connection tracking is not needed
for it: what the relay does not know costs one look into a small table.

**The proxy.** The site-wide Caddy rule covers the WebSocket,
`GET /v1/call/relay` over HTTP/1.1 Upgrade. With a route allowlist, add this
exact path to the account listener's WebSocket rules. Keep access logs off.

**The system's buffers.** A large picture arrives faster than one thread
passes it on. Linux keeps about 200 KiB of it unless told otherwise, and
drops the rest. Central asks for 4 MiB for each address and gets what the
system allows:

```sh
printf 'net.core.rmem_max = 4194304\nnet.core.wmem_max = 4194304\n' \
  | sudo tee /etc/sysctl.d/60-baylee-central-call-relay.conf
sudo sysctl --system
```

Set it before Central starts. `ss -uamn 'sport = :3478'` shows what each
socket has (`rb`) and how many datagrams were dropped there (`d`).

**The line.** 50 calls at the limit are 600 Mbit/s in and 600 out. To allow
fewer, change `ROOMS` or `RATE` in `crates/central-identity/src/calls/relay.rs`.

**Check** from outside after the restart: two clients that are told to use the
relay alone hear each other. Nothing is logged of a call, so the counters of
the interface are all there is to see on the machine.

### Connection limits in front of the proxy

`ops/central-limits.nft` is an nftables file for the host Caddy runs on. It
bounds, for each source address (an IPv4 address or an IPv6 /64, what Central
counts as one place), the connections to the proxy's ports (TCP 80 and 443,
UDP 443 for HTTP/3):

| Limit | Number | Past it |
|---|---|---|
| New connections | 300 a minute, after a burst of 300 | the connection's first packet is dropped |
| Connections held at once | 512 | the same |

The reasons for the numbers are in the file's head. It is not loaded by
anything in this repository: loading it is the operator's step, once, and
again after a change to the file.

**What it does not do.** It counts connections, not requests. A client that
keeps one connection and sends its requests over it (keep-alive, HTTP/2,
HTTP/3) is not slowed by it. So it does not keep four addresses from spending
the 32 requests a second that all clients without a session share
([below](#sign-in-guesses-and-address-budgets)), and it does not keep eight
addresses from holding the listener's 32 places for late and large bodies
(above): each of those needs one connection. It ends what nothing bounded
before: one address opening connections to the proxy without limit, or as
fast as it can.

**Before loading.** Three things to check on the host:

- Caddy listens on the host's own addresses (a process on the host, or a
  container with the host's network). The file's chain is in the `input`
  hook, which sees what is delivered to the host. A port that Docker
  publishes for a container is forwarded and passes the chain unseen. This
  deployment's Caddy proxies to `127.0.0.1`, so it is on the host's network;
  the check is `ss -ltnp 'sport = :443'`, which must name `caddy`.
- `nft --version` answers (the file was checked with nftables 1.1.3).
- Nothing on the host runs `nft flush ruleset` after boot (a stock
  `/etc/nftables.conf` begins with it): that would remove this table, and
  Docker's with it. The file itself never flushes: it replaces its own table,
  `inet baylee_central`, and touches no other.

**Load.**

```sh
sudo install -m 0644 -o root -g root ops/central-limits.nft /etc/baylee-central/central-limits.nft
sudo nft -c -f /etc/baylee-central/central-limits.nft   # checks, changes nothing
sudo nft -f /etc/baylee-central/central-limits.nft      # replaces the table at once
```

Connections that exist go on; the counts start empty. To load it at every
boot, a unit of its own (not `nftables.service`, for the reason above):

```ini
# /etc/systemd/system/baylee-central-limits.service
[Unit]
Description=Baylee Central connection limits
Wants=network-pre.target
Before=network-pre.target

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/sbin/nft -f /etc/baylee-central/central-limits.nft
ExecStop=/usr/sbin/nft delete table inet baylee_central

[Install]
WantedBy=multi-user.target
```

**Check.**

```sh
sudo nft list table inet baylee_central
```

shows the four rules, each with a counter of the packets it dropped. Then,
from a machine that is not the host (the host's own requests arrive on the
loopback interface and are never counted):

- the proxy check of the next section (31 `Discover` in a minute end in one
  429) must give the same answer as before: 31 connections a minute are a
  tenth of the limit, so a 429 there is Central's, not the firewall's;
- a browser signs in, and a game client connects to the official gateway;
- the counters stay at zero while only that is done.

A counter that grows names no address. The sets do, while an address is
counted: `sudo nft list set inet baylee_central held4` (and `held6`,
`fresh4`, `fresh6`). They are in the kernel's memory only, hold source
addresses and no request, and forget an address two minutes after its last
new connection (`fresh`) or when its last connection is gone (`held`).
Nothing here writes a log. Whether the privacy notice's line on technical
access data kept briefly in memory needs a word about the firewall is the
owner's to judge.

**Remove.**

```sh
sudo nft delete table inet baylee_central
```

at once and without a restart of anything; with the unit,
`sudo systemctl disable --now baylee-central-limits.service`.

**What it does to a shared address.** A campus, an office behind one address
or a carrier's shared IPv4 address is one source. Past 512 connections held
at once (about 170 people playing, at three connections each) the next
connection from there is dropped until another closes: people who are
connected go on, new ones wait or fail. Past 300 new connections in a minute
after a burst of 300 the next ones are dropped: a connect is retried by the
client's system after one and three seconds, so a short excess shows as a
slow connect. If such a site reports that, look at the counters, and raise
the number in both places of the file (IPv4 and IPv6) rather than removing
the limit. A connection counts as held until both ends closed it, or until
the kernel's connection tracking forgets it.

**Tested, and not.** The file was checked (`nft -c`), loaded, reloaded and
removed with nftables 1.1.3 in a throwaway container with no network, and
exercised over IPv4 between two containers: a burst of 300 connections
passes, the rate applies after it, the 513th connection held is dropped, and
closing ten lets ten more in. It was not loaded on the server, not exercised
over IPv6 or UDP, and not run beside Docker's and the host's own rules.

### Sign-in guesses and address budgets

Since 11.11.2026 Central counts guesses at passwords and gives each client
address a budget ([native login](accounts/sign-in-limits.md) §"Guessing a
password online" has the numbers and the reasons). All of it is in memory:
nothing is written to the database or a log, and a restart forgets every
count and every "own place".

**What an operator sees.** Central logs none of this. A refusal is a 429
with the route's fixed text; the proxy's access log, if one is kept, shows
them (Caddy's sites here keep none, see below). There is no counter or
admin page for them yet. A person who is refused sees the client's or the
page's "busy" message and cannot tell for how long: at most until the hour
or the day ends, counted from the first guess of that window.

**What people may report, and what it means.**

- *One person cannot sign in, others can, existing sessions work.* The
  account's count is spent: someone guessed at it (30 an hour, 100 a day
  from places that are not its own). The account's own places are served,
  so the person can sign in where they did in the last 30 days, since the
  last restart. There is no switch for one account. A restart clears all
  counts, and with them every own place; a guesser who keeps asking spends
  an account's minute again within seconds, so a restart alone does not
  let a person in who is kept out on purpose. What does: keeping the
  guessing addresses away at the proxy (its access log shows them, if one
  is switched on for the purpose), then waiting for the window to end or
  restarting.
- *Nobody at one site (an office, a campus, a carrier's shared address) can
  sign in to an account they never used there.* That address spent its 30
  an hour or 100 a day on wrong passwords. Accounts that signed in there
  before are served.
- *Everyone is refused for seconds at a time.* The 32 requests a second all
  clients share are spent: a flood from several addresses (one alone is
  held to 600 a minute; an IPv6 subscriber with more than a /64, a /56
  say, is several). Since 12.11.2026 not quite everyone: an address that
  was served fewer than 30 such requests in the minute still draws on 8 a
  second kept for such addresses, so a person who signs in once is served,
  and a page or a client that asks often is not. Rate limits at the proxy
  or the network answer the flood itself.
- *Signed-in clients are refused for a moment right after a restart, or
  while signing in works.* A session's first request after a restart, or
  after half an hour without one, shares 64 a second with every bearer no
  answer has vouched for yet (600 a minute for one address); its first
  answer vouches for it. Very many clients at once fill that second, and
  so does a flood of made-up bearers from seven addresses or more. The
  client asks again within a second; sessions already answered are not
  held up ([native
  login](accounts/sign-in-limits.md#a-bearer-nobody-issued)).
- *Someone changed or reset a password and is refused elsewhere.* Another
  password ends the account's own places but the one it was set from. If
  the account's count is spent by guessing, the other devices are refused
  until the window ends; the place of the change is served.

**The proxy must send the client's address.** Caddy does by default. Check
it after any change to the proxy, to the host's firewall or to the site
block, and after every deploy of Caddy itself: 31 `Discover` requests
within a minute through the public name must end in a 429, and the same
from another address must not. From a machine that is not the host:

```sh
for n in $(seq 1 31); do
  curl -s -o /dev/null -w '%{http_code}\n' https://central.baylee.app/v1/native \
    -H 'Content-Type: application/json' \
    -d '{"operation":"discover","username":"proxy-check"}'
done | sort | uniq -c
```

must print 30 answers of `200` and one of `429`. Thirty-one of `200` mean
Central saw no address: the proxy does not send the header, or something
other than the proxy reaches the listener. Then run it once more within the
same minute from a second address: it must begin with `200`. If it begins
with `429`, both runs were counted as one address: something in front of
Caddy is the last hop. (The name is made up and need not exist; the answer
is the same for a name nobody has. The command is written from the wire's
definition and was not run against the deployed name here.)

Central also says so itself. On the deployed account listener, a request to
`/v1/native` or `/v1/reports` that arrives without the proxy's address is
served as before and counted, and the service's log has a fixed line for the
first one and then at most one an hour:

```
central: 12 request(s) since start reached the account listener without the proxy's address; they are counted by no address (docs/operations.md, "The proxy must send the client's address")
```

`journalctl -u <the unit> | grep "without the proxy's address"` shows them.
The line holds the count and nothing of any request; there is no address to
write. No such line is the normal state: the released gateway on the same
host reaches Central through the public name unless it was pointed elsewhere, so through Caddy, and
`/health/live` is not counted. A line means one of three things: the proxy
stopped sending `X-Forwarded-For` (run the check above), a process on the
host talks to `127.0.0.1:28790` directly (a script, a test left running), or
someone on the host does so on purpose. Such requests are not refused:
refusing them would refuse every local run and whatever on the host the
operator points at the listener, and whether to refuse them on the deployed
listener is the owner's decision. A development listener writes no such
line.

- Without the header the account listener counts no address at all: each
  account's own count (30 an hour, 100 a day) and the shared budgets still
  hold, the per-address budgets and the own places do not, and everyone
  who guesses shares each account's count with its holder. The browser
  listener refuses such requests (400).
- A CDN or a second proxy in front of Caddy makes its address the last
  hop: all clients are then one place, and 30 wrong passwords an hour from
  anyone keep everyone from signing in to accounts they have not used
  before from there. Do not put one in front as things are: Central
  believes the last hop only, and which hop to believe behind two proxies
  needs its own decision and code.
- Every local, preview and end-to-end run arrives as one place
  (`127.0.0.1`, or none on the account listener without a proxy): 30
  unproven guesses an hour for all accounts together, 10 for one account,
  600 requests a minute without a session. A test suite that makes more
  wrong sign-ins than that against one running Central is refused; start a
  fresh Central per run.

**Constants to tune**, each with the reason beside it in the code:
`central-identity/src/guesses.rs` (the guesses: per account 8 a minute, 30
an hour, 100 a day; per account at a place 10 and 30; per place 30 and 100;
per IPv6 /48 120 and 400; an own place's 30 days and eight per account; the
tables' 16,384 entries, which must stay above the number of accounts that
sign in within 30 days), `central-identity/src/limits.rs` (a place's 600
requests a minute without a session and 240 pairing requests, beside the
shared 32 and 64 a second; the 8 a second kept for places that were served
fewer than 30 in their minute; for bearers no answer has vouched for, 64 a
second together and 600 a minute a place; the 30 minutes an answer vouches
for a bearer, the 16,384 held at once and the four refusals that take it
back; a vouched-for bearer's own 128 control and 64 data requests a second,
its address's 256 and 128, of the 512 and 256 all share),
`central-http/src/addresses.rs` (the native
listener's `Discover` 30 and `LoginStart` 30 a minute, `LegacyLogin` 10 a
minute, `ResetStart` 10 an hour, the directory, the public figures and the
donation figures 60 a minute together, Ko-fi's webhook 30 a minute) and
`central-http/src/browser.rs` (the browser listener's). Lower numbers slow guessing and make it cheaper to
keep someone out; higher ones the reverse. Changing one needs a build and a
deploy; none is in `central.json`.

## Running staging

*Added 01.01.2027.* Central has two deployments, live and staging
(`central_api::Deployment`). Staging is a second installation for trying a
release before players get it. It can run the same signed release that then
goes live unchanged. For testing a commit, use a
[quick build](operations/staging.md) on staging alone. A document on the host
says which deployment it is. Each has compiled names.

| | live | staging |
| --- | --- | --- |
| Central | `central.baylee.app` | `central-staging.home.baylee.app` |
| official gateway | `gateway.baylee.app` and its compiled aliases | `gateway-staging.home.baylee.app`, no alias |
| Baylee's own page | `play.baylee.app` | `play-staging.home.baylee.app` |
| website | `baylee.app` | `staging.home.baylee.app` |
| Tower | `tower.baylee.app` | `tower-staging.home.baylee.app` |

The word is `"deployment": "staging"` in a document and `DEPLOYMENT=staging` in
the installer's settings. Without it everything is live, as before. Any other
value, `live` and `null` included, is refused, so a typing mistake stops a
program and never turns staging into live. Staging has an issuer of its own, so
no password record, token or encrypted document of one deployment opens at the
other.

**What to put where**, beside what every installation needs:

| File | On staging |
| --- | --- |
| `central.json` | `"deployment": "staging"`. `page.origin` is `https://play-staging.home.baylee.app`, `mail.site` `https://staging.home.baylee.app`, `tower_origin` `https://tower-staging.home.baylee.app`, each only if that part runs. No `legacy` |
| `migrate.json` | `"deployment": "staging"` beside `database` |
| `deploy-hook.env` | `DEPLOYMENT=staging` |
| the website's `web.json` | `"origin": "https://staging.home.baylee.app"`; it has no key of its own |
| the [official gateway](#the-official-gateway)'s row | its statement with `https://gateway-staging.home.baylee.app` as origin and website |
| the proxy | the names of the table, each to the same listener as on live, with the `Host` unchanged |
| secrets | its own, from `--generate-secrets`: OPAQUE setup, bridge, signing key and push key. Never a copy of live's |

Every document an operator gives a mode together with a `database` takes the
same key: the appointment, AI players, the sweeps and the counts, the rerank, the
deck lift, the page's gateways, the two steps after a restore, the cosmetics
imports and the card ingest. `--legacy-import-stdin`,
`--legacy-deadline-stdin` and `--import-reports-stdin` do not: what they bring is
live's alone.

**What stops a wrong combination:**

- The database knows whose it is
  ([migration 000090](operations/migrations.md#whose-a-database-is-migration-000090)).
  The migration writes it once, and refuses a database of the other deployment
  without a change. The service and every mode compare before they read or write
  anything, and say `the database belongs to another deployment than the document
  says`.
- A staging document with a `legacy` block does not start. Staging has no old
  accounts: discovery never names an old sign-in, every request of the move is
  refused, and a client bound to staging refuses to send an old password at all.
- A page, a Tower or a mail site of the other deployment does not start.
  `--check-accounts-stdin` finds all of these without connecting to anything.
- Where `central.json` and `deploy-hook.env` disagree, Central answers
  `/health/live` under its own name only, so the installer's check after the start
  fails and the installation goes back.
- No gateway can be registered at a name of the other deployment, nor at the
  official one of either.
- The website's browser code is one file for both. The page's own address
  decides which Central it is bound to: exactly staging's site is staging, any
  other is live.

Do not restore a dump of one deployment into the other. It carries the record of
whose it is and is refused there. There is no command that changes the record.
Begin staging with an empty database, accounts made there and the
[provisioning](#provisioning-once-as-a-database-superuser) of any other host.

## The browser listener

`browser.listen` in `central.json` (`{"browser": {"listen": "127.0.0.1:28791"}}`)
starts a second listener in the same process, for the website's registration
and sign-in ([web accounts](accounts/web-accounts.md)). It must be a numeric
loopback address and differ from `listen`; both are bound before the
database is reached. One signal stops both, and either one stopping stops
the other.

The account route `POST /api/v1` uses the operations of
`central_identity::browser_operation`, and answers 403 (`request not
permitted`) to anything that is not the site's own page: a `Host` other than
exactly `baylee.app`, an `Origin` other than exactly `https://baylee.app`,
`Sec-Fetch-Site` other than `same-origin`, a content type other than
`application/json`, no `X-Baylee-Central: 1`, any `Authorization`, a peer that
is not loopback, or an operation outside the list. No CORS header is ever sent.
Access and refresh credentials travel in separate [session cookies](accounts/browser.md#session-cookies).
Signing out clears both. Browser sign-in and status return the account’s
canonical username. This mode fixes the site to `baylee.app`. The
development launcher accepts a loopback origin. The [browser router](../crates/central-http/src/browser.rs)
also handles report parts, pictures and the socket on separate paths.

Per-address budgets read the last `X-Forwarded-For` hop, which Caddy sets to
the client it saw: 5 registrations an hour, 30 discoveries and 30 sign-in starts
a minute, and 60 reads of the gateway directory a minute (`GatewayDirectory`,
which needs no session; the website's `/gateways` page; `PublicFigures`, the
numbers the site shows, and `PublicFunding`, the donation figures, spend the
same 60). IPv6 addresses count by their /64. The counters live in memory only,
at most 4096 addresses per budget, and forget an address once its window has
passed (at the latest a window's length later). Every request that needs no
session also draws on its address's 600 a minute, and the sign-in's guesses
are counted by the same address ([above](#sign-in-guesses-and-address-budgets)).
The headers are checked
before a body is read; an address has at most four requests in flight (429
past them), a body two seconds to arrive and the service five to answer
(408), and the listener takes 128 connections at once (as the account
listener does). A request without a well-formed last hop is refused (400). Do not set
Caddy's `trusted_proxies` for this site unless a CDN in front of it appends its
own hop: without it Caddy ignores a client's own `X-Forwarded-For`.

The `baylee.app` site block ([the server-rendered website](#the-server-rendered-website-central-web)) passes `/api/*`
to it instead of answering 404, with the `Host` unchanged (Caddy's default for
a plain-HTTP upstream):

```caddyfile
	# Profile and group picture uploads (docs/accounts/profile-pictures.md): the route's
	# own bound, 8 MiB and its frame; the longer path is tried first.
	@picture_upload path /api/v1/picture /api/v1/groups/*/picture
	handle @picture_upload {
		request_body {
			max_size 9MiB
		}
		reverse_proxy 127.0.0.1:28791
	}
	# Central's browser listener (docs/accounts/web-accounts.md).
	handle /api/* {
		request_body {
			max_size 64KiB
		}
		reverse_proxy 127.0.0.1:28791
	}
```

## Database transport

`database` holds `host`, `port`, `name`, `user`, `password` and
`ca_certificate` (a PEM bundle). The connector (`central_postgres::ServerConfig`)
always uses `sslmode=verify-full`: the server certificate must chain to the
configured authority and carry the configured address as an IP subject
alternative name. A server that declines TLS ends the attempt; no plaintext
startup message or password follows (`tests/tls_refusal.rs`). After connecting,
the pool checks `pg_stat_ssl` for its own session. The password and authority
reach the driver through typed options, never through the connection URL.

The host must be a loopback or private IP literal. The driver's trust store is
the public web roots plus the configured authority, not that authority alone;
public authorities do not certify loopback or private addresses, so only the
configured authority can vouch for such a server. DNS names are refused because
any public authority could vouch for one. A CA-only verifier would lift this.

Server side, PostgreSQL needs `ssl = on` with a certificate for that address
and its key owned by the database user with mode `0600`. Central's database must
refuse unencrypted sessions in `pg_hba.conf`, above every other `host` line:

```text
hostnossl baylee_central all all reject
hostssl   baylee_central central_migrator,central_runtime,central_legacy all scram-sha-256
```

## Provisioning (once, as a database superuser)

Generate each password with a CSPRNG (`openssl rand -hex 32`) and keep it only
in the configuration files below. The runtime role must neither own nor be a member
of a role owning anything it uses; the store refuses to start otherwise.

```sql
CREATE ROLE central_migrator LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '<migrator>';
CREATE ROLE central_runtime  LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '<runtime>';
CREATE ROLE central_legacy   LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '<legacy>';
CREATE DATABASE baylee_central OWNER central_migrator;
REVOKE CONNECT, CREATE, TEMP ON DATABASE baylee_central FROM PUBLIC;
GRANT CONNECT ON DATABASE baylee_central TO central_migrator, central_runtime, central_legacy;
\connect baylee_central
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
```

The database is Central's alone. Putting a dump back takes out everything
`central_migrator` owns in it first, whoever made it.

Then run `--migrate-stdin` with the migrator login, and grant the runtime role
exactly the privileges its startup checks require: `ops/grants.sql`, as
`central_migrator`, which owns the tables. It needs no superuser, and the
installer, which runs it after every migration, refuses one. It is idempotent,
and it is SQL only: the installer refuses a file with a backslash in it, a
comment's too ([below](#the-grants-file-and-login)).

A later migration that adds a table also adds its grant to `ops/grants.sql`; the runtime
store's startup check names every table and privilege it needs. Upgrading a
running service across such a migration: stop it, migrate, grant, start it;
started before the grant, it refuses to run (the check fails closed).

The terms tables (`docs/accounts/terms.md`) get `SELECT, INSERT` only:
published gateway versions and acceptances are immutable records, and an
account's acceptances go with the account by cascade.

## Registration

Registration on `baylee.app` is open (owner, 10 and 11.11.2026; [registration
abuse](accounts/registration-abuse.md)): no key, but Central's own proof of
work, harder while registrations flood in, and the per-address budgets of the
browser listener (`Register` 5 an hour and 10 a day). The closed beta's keys
and `--issue-beta-keys-stdin` are gone; migration 000023 drops their table
and an unfinished registration's link to a key, nothing else.

**The brake.** An administrator closes registration during an attack, and
opens it again by hand, on the account overview of the website (or with
`AdminRequest::SetRegistration`); a change needs a password sign-in under 30
minutes old and is an audit event (`registration.closed`,
`registration.opened`). While closed, the page says registration is paused
and Central refuses every `Register`.

**Deploying it: the site first, then Central.** The register page of this
release asks for the proof that costs memory (`RegisterChallengeFor`,
answered `RegisterWork`); at a Central that does not know it, it asks the
older way and solves the older proof. So a Central with the SHA-256 proof
(the builds of 11.11.2026 before this one) goes on registering people
while the new site is already out, and there is no gap. The other order
has one: a Central of this release answers the older request with
"registration is paused" and takes no SHA-256 solution, so a register page
from before cannot register until it is replaced, and **a tab of it left
open cannot register until it is reloaded** (nothing else on that page is
affected; the message it shows is `register-closed`). Three things to know:

- `ops/deploy-hook` (until 28.12.2026) switches Central, then installs the server-rendered
  site (since 12.11.2026; it no longer touches the static build of `web/`,
  which is gone from the repository). What `baylee.app` serves is still
  Caddy's to say: until Caddy passes the site to `central-web`
  (§"The server-rendered website (`central-web`)"), production keeps the **frozen** static
  build, whose register page sends a key that no Central since migration
  000023 takes. So the first run of the hook (or the manual switch) after
  this release should be followed at once by the Caddy switch, or preceded
  by it with the unit installed and the site in place: in between,
  registration does not work. That timing is the owner's.
- Once `baylee-app-web` is installed, a website that does not answer
  within 30 s after the hook restarts it puts the previous site back and
  **fails the hook, which stops the gateway's deploy** as a failed Central
  does (Central itself stays deployed). The unit was written without a
  systemd at hand; the owner's first start is its test.
- Coming from a Central that still has the keys, neither order registers
  anybody in between: that Central knows neither challenge request, and
  this one takes no key. Keep that switch short.
- Migrate and grant (`ops/grants.sql` now grants the switch's row instead
  of the keys) before the new service starts, as for every migration. The
  proof itself needs no migration, grant or setting.

**What it costs the service.** Checking a registration's proof takes one of
the service's four workers, the ones sign-in uses, and 16 MiB while it
runs: 64 MiB for all four at the most, a few milliseconds of one core for a
wrong answer and eight times that for a right one
([registration abuse](accounts/registration-abuse.md) §"A proof that costs
memory" has the measurements and what one address can make Central
compute). With no worker free the page is told to wait and sends its
solution again.

## Administration

Central's administrators act on the website ([administration](administration.md));
the operator appoints the first one, and the way back in when none can sign
in, with the migrator login from a file the operator keeps:

```sh
central-service --appoint-admin-stdin < appoint.json
```

```json
{"database": {"host": "…", "port": 5432, "name": "baylee_central", "user": "central_migrator",
  "password": "…", "ca_certificate": "…"},
 "username": "…"}
```

The account must be enrolled. It prints `administrator appointed`, or
`already an administrator; nothing changed`, on standard error, and writes an
audit event with the operator as its actor. Keep the username out of the
repository and of shell history: the file holds it.

The audit keeps administrators' and the operator's actions for three years;
a daily timer deletes older events, the digests of expired reset codes,
expired pairings, e-mail addresses whose confirmation code has ended and
ranked queue tickets closed for a day ([ranked](gateways/ranked.md#publication-and-storage)),
and clears who changed an AI player's setup that long ago,
with the migration document
(`/etc/baylee-central/migrate.json`), under the same `systemd-run` user as
the installer's migration:

```ini
# /etc/systemd/system/baylee-central-sweep.service
[Service]
Type=oneshot
User=central
ExecStart=/opt/baylee-central/bin/central-service --sweep-stdin
StandardInput=file:/etc/baylee-central/migrate.json
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes

# /etc/systemd/system/baylee-central-sweep.timer
[Timer]
OnCalendar=daily
RandomizedDelaySec=1h
Persistent=true

[Install]
WantedBy=timers.target
```

The runtime role may grant and remove administrator roles and append audit
events, never rewrite or delete one (`ops/grants.sql`, checked at startup).
What a taken-over service gains by that is in [administration](administration.md)
and the [threat model](security/threat-model.md).

The same sweep counts the people active for the administration's statistics
(migration 000069, [administration](administration.md#statistics-18-december-2026)):
those who signed in with a password or a device in the day and the week before
it, and this week's retention by the week each account was made. Counts only, no account;
it deletes counts older than 25 months and prints how many. **Off by default;
on only after the privacy notice:** `--sweep-stdin` counts nothing; only the
sweep unit's `ExecStart` changed to `--sweep-and-count-stdin` (the same
document on standard input) counts, and that change is made only once the
privacy notice that names the counts is deployed on the website (the owner
approves that text first). Until then the unit stays as above, whatever is
deployed, and the sweep says `today's activity not counted (the sweep runs
without counting)`. It deletes old counts either way. The switch is no
field of `migrate.json`: the restore's steps and the imports read that
document too and refuse any field but `database`. The
counts begin with the first sweep that counts: there is no history before
it, and a day the timer did not run has no row. The installer applies the
migration and `ops/grants.sql` (the runtime reads the counts and writes
none).
It also deletes the country counts of months before the last 25 ([countries](#countries))
and prints how many.

## About you

Leave `about_you` absent or false until the owner has published the
[privacy notice of 2027-01-01](../legal/README.md). It covers the
[account details](accounts/about-you.md), their purposes, access,
retention and how to withdraw answers. The separate monthly
[country counts](#countries) do not grant permission to enable this feature.

Apply migrations 000091 and 000092 and the runtime grants before starting the service.
Configure the country lookup below for country codes. Without a match
the listener supplies no location beyond the unknown code. Set
`"about_you": true` in the service document and restart Central. Check
`AboutOffered` and let the web snapshot refresh before checking the form.
Use a synthetic registration on an isolated instance to verify the fields,
withdrawal, download and [administrator views](administration.md#account-details).
There is no backfill. The daily sweep removes activity before the current
UTC day minus 399 even when collection stops.

Disabling the setting stops new collection and access. It does not erase
existing answers. To retire the feature, stop collection first and have the
database owner remove the rows from `central_identity.account_days` and
`central_identity.account_about` under the account deletion policy.

### Native administration and daily cleanup

Apply [migration 000092](operations/migrations.md#native-administration-migration-000092)
and the runtime grants. Check the [administration](administration.md#from-the-game-client-25-december-2026)
with two separate test accounts in development. Confirm the role, prove a
fresh password and verify the corresponding audit entry. Never copy a
carry reply into a log or a ticket. A lost credential reply requires
revocation or replacement.

The sweep removes expired suspensions and announcements, heartbeat samples
older than a day and activity days outside the 400-day window. It records
completion in `central_identity.sweep_status`. Compare that time to the
scheduler. A blank backup time means Central has no completion record.
Check the backup job independently. Process counters and recent service
events start over after a restart.
Keep request bodies, referrers and query strings out of proxy logs.

## Countries

The administration's country counts ([administration](administration.md#countries-18-december-2026))
look up the country of a registration's and of a password sign-in's address
in DB-IP's "IP to Country Lite", a table under the Creative Commons
Attribution 4.0 licence that DB-IP publishes once a month. Its attribution,
"IP Geolocation by DB-IP" with a link to <https://db-ip.com>, stands on the
administration's statistics page, the one page that shows what the lookup
found. Central's listener looks the country up and lets only its two letters
in: no address is stored for it, and none is logged.

**Off by default; on only after the privacy notice.** The counting is off
until the service document names the table: without the `countries` setting
nothing is looked up and nothing is counted, not even `ZZ`, and the start
says `central: no country table set; nothing is counted by country`. Set it
only once the privacy notice that names the country counts is deployed on
the website (the owner approves that text first); until then leave it out,
whatever is deployed.

**The setting.** The service document (`central.json`) names the unpacked
CSV file by its absolute path, for instance:

```json
"countries": "/var/lib/baylee-central/dbip-country-lite.csv"
```

The service reads it once, at its start, and says on standard error how many
ranges it took (`central: country table with … ranges`). With a file it
cannot read (missing, larger than 256 MiB, a line that is no `start,end,XX`
range, overlapping ranges), it says so, counts every address as `ZZ` and
starts all the same. A file the service reads must
be readable by its user; it needs no other right.

**Every month,** in the first days of the month (DB-IP names its files by
year and month):

1. Download the month's file from the fixed address, with the month in it:

   ```sh
   curl -fsSLo /var/tmp/dbip-country-lite.csv.gz \
     "https://download.db-ip.com/free/dbip-country-lite-$(date -u +%Y-%m).csv.gz"
   ```

2. Unpack it beside the old one, not over it:

   ```sh
   gunzip -c /var/tmp/dbip-country-lite.csv.gz > /var/lib/baylee-central/dbip-country-lite.csv.new
   ```

3. Compare the **unpacked** file's checksum with the SHA-1 that
   <https://db-ip.com/db/download/ip-to-country-lite> shows for the CSV of
   that month. DB-IP publishes MD5 and SHA-1, no SHA-256, and both are of
   the unpacked CSV, not of the `.csv.gz`: for December 2026 the page's
   SHA-1 `54e57bdf…` was the unpacked file's, and the download's was
   another. Stop, and delete the `.new` file, if they differ:

   ```sh
   sha1sum /var/lib/baylee-central/dbip-country-lite.csv.new
   ```

4. Put it in place in one step, so the service never reads half a file:

   ```sh
   chmod 0644 /var/lib/baylee-central/dbip-country-lite.csv.new
   mv /var/lib/baylee-central/dbip-country-lite.csv.new /var/lib/baylee-central/dbip-country-lite.csv
   rm /var/tmp/dbip-country-lite.csv.gz
   ```

5. Restart the service (the table is read at the start; sessions live in
   the database and stay) and check its line in the journal:

   ```sh
   systemctl restart baylee-central
   journalctl -u baylee-central -n 20 | grep 'country table'
   ```

   December 2026's file held 711,243 ranges, IPv4 and IPv6 together in one
   file (about 30 MB unpacked), and the loader read it in about a tenth of
   a second; a count far below that, or the line saying it was not read,
   means the file is not the one expected.

A month skipped keeps the older table: addresses that moved since count
under their old country, and new ranges as `ZZ`.

**What is kept.** One count per month, country and event (`registration`,
`sign_in`), in `central_identity.country_counts` (migration 000070): no
address, no account, nothing by the day. The runtime may add one to a count
and nothing else (`ops/grants.sql`, checked at start). The daily sweep
deletes months before the last 25 and prints how many counts it deleted.

## Ranked deck titles and records

The two players of a ranked match can see each other's deck title and that
deck's ranked record
([ranked](gateways/ranked.md#a-deck-at-the-table), 19.12.2026).

**Off by default; on only after the privacy notice.** The notices up to
18.12.2026 say that Central never keeps a deck name, and name the display name
with its tag as what the opponent sees. The version that names the title and
the record is 2026-12-20 (`legal/README.md`). Switch this on only once that
version is deployed on the website. While it is off, whatever is deployed, Central refuses the request as a
release without it does, keeps no title a client sends, and shows nobody a
title or a record.

**The setting.** In the service document (`central.json`), a boolean:

```json
"ranked_table_decks": true
```

It is read at the start, so restart the service (`systemctl restart
baylee-central`); clients that ask already need no new release, and there is no
migration to run. The start says which it is: `central: ranked players see each
other's deck title and record`, or `central: ranked deck titles and records are
off; none is kept or shown`.

**Off again:** set it to `false` or take it out, and restart. Titles of running
matches stay unread and go with their matches.

**Before an older binary runs,** take the setting out of the document: a release
from before it refuses a document with a field it does not know, as it refuses
any other. The installer's way back starts such a binary if the release that
brings the setting does not come up, so set it after that deploy, not before.

## The players of a ranked game in the administration

An administrator of Central can see the players, ratings and ranks of running
and finished games in the client. Deck titles and ratings are available only
while the game runs. A title also requires `ranked_table_decks` and a client
that sends it. Administrators see sleeves and playmats when following a live game
([administration](administration.md#who-sits-in-a-ranked-game)).

**Off by default.** The website must serve the
[privacy notice of 2027-01-01](../legal/README.md) before you switch this on.

**The setting.** In the service document (`central.json`), a boolean:

```json
"admin_ranked_players": true
```

It is read at the start, so restart the service (`systemctl restart
baylee-central`); there is no migration to run and no client to update. The start
says which it is: `central: administrators see who plays a ranked game, with
rating and deck`, or `central: administrators are not told who plays a ranked
game`.

**Off again:** set it to `false` or take it out, and restart. **Before an older
binary runs,** take it out: a release from before it refuses a document with a
field it does not know. The installer's way back starts such a binary if the
release that brings the setting does not come up, so set it after that deploy,
not before.

## The browser's sign-in at a gateway

For the request, referrer and browser checks see [gateway consent](accounts/pairing.md#which-request-the-gateway-consent-page-accepts).

A person can sign in at a gateway from the browser, on `https://baylee.app/authorize`
([web accounts](accounts/pairing.md#signing-in-at-a-gateway-from-the-browser)). **It is off
until the service document (`central.json`) turns it on:**

```json
"web_play": true
```

Absent or `false`, Central answers its requests as operations it does not know, and the
page says that the sign-in is not available yet. Any other value stops the service. It
is read at the start, which says either `central: browsers may sign in at approved
gateways` or `central: the browser's sign-in at a gateway is off; its requests are
refused`.

**Two switches make playing in the browser available,** each in its own document and
each off when absent: `"web_play"` here lets people sign in at a gateway from there, and
`"browser"` in the website's `/etc/baylee-app/web.json` offers it on the pages
([the website](#the-server-rendered-website-central-web); it is not the `browser` of
`central.json`, which says where the browser listener is). `web_play` comes first: with
the website's alone, its pages would lead people to a sign-in that is not available yet.

**Turning them on**, in this order:

1. Deploy as usual: migration 000072, `ops/grants.sql`, the service and the website.
   Neither setting is in its document yet.
2. Add `central_identity.play_codes` and `central_identity.play_sessions` to the tables
   whose rows `baylee-backup` leaves out (`skip_data` of its configuration), beside
   `sessions`. Without it a backup taken while somebody plays names a website session
   it does not hold, and its restore fails at that foreign key.
3. Publish the privacy notice that names the play sessions and the gateway's cookie; the
   owner approves that text first.
4. Set `"web_play": true` in `/etc/baylee-central/central.json` and restart the service
   (`systemctl restart baylee-central`). Its start says so, and `/authorize` stops saying
   that the sign-in is not available yet. `central-deploy front` then says whether what
   stands before the website passes on what that page needs; run it also after a change
   there. From then on `central-deploy check` asks the same, before every installation: a
   word that is not passed on refuses it, a site that does not answer is a line in the log.
5. Deploy the gateway's release that signs browsers in. It asks every five minutes whether
   Central does, and offers it from then on (`"web_sign_in": true` in its `/auth/config`).
   Sign in there once from a browser.
6. Set `"browser": true` in `/etc/baylee-app/web.json` and restart the website
   (`systemctl restart baylee-app-web`): its pages offer the browser now.

**`"web_play_referrer": true`** requires the official gateway’s origin as
referrer. Set it beside `web_play` once the gateway serves a compatible
page (0.6.0 or later). Remove it before reverting the gateway or Central
to an earlier build. It defaults to false. Startup reports the setting and
rejects non-Boolean values. Registered gateways use their heartbeat version.

The official gateway is a target only with its registry row, approved and enabled
([above](#the-official-gateway)); a registered one once an administrator approved it.

**Turning them off** goes the other way round: `browser` out of `web.json` first, so that
nobody new is led there, then `web_play` out of `central.json`, each with its restart.
**The second ends every game played from a browser, at the latest ten minutes later:** a
page renews its sign-in every ten minutes, Central refuses that from then on, and the
gateway then ends the session, in the middle of a game too. So take `web_play` out, and go
back to an older binary, only while nobody plays from a browser. This says how many do (as
the migrator):

```sql
SELECT count(*) FROM central_identity.play_sessions WHERE expires_at > now();
```

A person can still end a play session on the account page while `web_play` is off, and a
new password, a deleted account and a disabled gateway still do.

**Before an older binary runs,** the service's or the website's, take its setting out of
its document: a release from before it refuses a document with a field it does not know.
The installer's way back starts such a binary if the release that brings the setting
does not come up, so set it after that deploy, not before. An older service refuses the
renewals as well, so what is said above about turning `web_play` off holds for it. The
migration can stay ([PostgreSQL](operations/migrations.md#a-browsers-sign-in-at-a-gateway-migration-000072)).

The daily sweep deletes the play sessions that ran out and prints how many. Nothing of
this sign-in is logged: no code, no `sid`, no origin a page was asked for.

## Baylee's own page

The whole client also runs as a web page at `https://play.baylee.app`, which can sign in
like an installed client ([the page's sign-in](accounts/page-sign-in.md)). **It is off until the
service document (`central.json`) names its listener and its origin:**

```json
"page": { "listen": "127.0.0.1:28797", "origin": "https://play.baylee.app" }
```

`listen` is a loopback address of its own, any free port. `origin` is there so that the
document says what it turns on: the live service knows one origin and refuses to start
with another, so that no file can hand accounts to another site. The start says either
`central: Baylee's own page at https://play.baylee.app may sign accounts in` or
`central: Baylee's own page is off; its requests are refused`.

**Turning it on**, in this order:

1. Publish the privacy notice that says what the page keeps in the browser
   ([what it gains](accounts/web-accounts.md)); the owner approves that text
   first.
2. Deploy as usual: migration 000084, `ops/grants.sql`, the service and the website.
   The setting is not in the document yet, and the website's `/authorize-page` says that
   the sign-in is not available yet.
3. Add `central_identity.page_codes`, `central_identity.socket_tickets` and
   `central_identity.ranked_page_tickets` to the tables whose rows `baylee-backup` leaves
   out (`skip_data` of its configuration), beside `sessions`. The first two point at
   sessions, which no backup holds; without the third the ranked place of a page would be
   restored without the page.
4. In the site block of `central.baylee.app`, send `/v1/page` and `/v1/page/*` to the
   page's listener, before the rule for the account listener. Host and Upgrade are passed
   on as they are. Neither the access log nor a body log may see these paths. Nothing but
   these two may reach the listener, and it is never published by itself.
5. Raise the unit's `LimitNOFILE` if it is counted closely: the page's listener has its
   own places for connections, and its push sockets and ranked relays are as many again as
   the account listener's.
6. Set `"page"` and restart the service (`systemctl restart baylee-central`).
7. Write the page's `connect-src` (below), then publish the page.
8. Sign in once from the page, reload it, and end it from the account page.

**Which gateways the page may reach.** With the same document `--migrate-stdin` takes,

```sh
central-service --page-gateways-stdin < migrate.json
```

prints one line for `connect-src`: every approved and enabled gateway as its `https` and
`wss` origin, the official one first; how many there are goes to standard error. It reads
only. When it fails it prints nothing and exits with 1, and the list there is stays. Run
it whenever a gateway was approved, disabled or deleted.

**Turning it off:** take `"page"` out and restart. The page's sessions then open nothing,
since no listener takes them, and they end by themselves within twelve hours. To end them
at once (as the migrator):

```sql
DELETE FROM central_identity.sessions WHERE kind = 'page';
```

**Before going back to a release without migration 000084's kind, do the same:** an
older service reads the table of sessions and does not know the kind `page`.

## A device's key

[Device sign-in](accounts/device-sign-in.md) has no configuration switch.
The native requests are available whenever a service that supports them runs.

1. Obtain approval for the [privacy wording](accounts/device-sign-in.md#what-central-keeps)
   and publish it before offering the flow.
2. Apply [migration 000087](operations/migrations.md#device-sign-in-migration-000087)
   and `ops/grants.sql` with the service and website.
3. Put `central_identity.sign_in_devices` beside `sessions` in the backup
   tool’s `skip_data`. A restore must leave removed devices revoked.
   Sign in with a password and enroll again after a restore.

**Rollback.** A service from before 000087 cannot renew a device session.
Its password freshness check sees the Unix epoch, but its email controls
and administrator sign-out predate device permissions. End device
sessions as the migrator when rolling back, before serving requests.
Otherwise their remaining lifetime can reach 30 minutes.

```sql
DELETE FROM central_identity.sessions WHERE device IS NOT NULL;
```

The previous website cannot list devices. The client keeps its record
and asks for the password. When service support returns the record can
work again unless the password changed, the account was reset or the
device was removed. To revoke every device, including after replacing
the service secrets that protect the sealed halves, run as the migrator:

```sql
DELETE FROM central_identity.sign_in_devices;
```

## AI players

AI players ([AI players](play/ai-players.md)) are accounts with no password
that fill a lonely person's ranked search and play each other in the
carousel. An administrator manages them on the website
(`/account/admin/ai`); the operator, who signs in to the website as no
administrator, uses one command under the migrator login instead. Both take
the same code, the same checks and write the same audit events; the
operator's name the operator as their actor.

```sh
central-service --ai-players-stdin < ai-players.json > runner-token.txt
```

```json
{"database": {"host": "…", "port": 5432, "name": "baylee_central", "user": "central_migrator",
  "password": "…", "ca_certificate": "…"},
 "players": [
   {"display_name": "KI-Haus-Expert", "tag": 6699, "kind": "house", "profile": "house:expert",
    "label": "Haus-KI · Expert", "max_games": 4, "enabled": true},
   {"display_name": "KI-Haus-Mittel", "tag": 6700, "kind": "house", "profile": "house:medium",
    "label": "Haus-KI · Mittel", "max_games": 4, "enabled": true}
 ],
 "settings": {"fill_in": false, "global_seats": 16, "carousel_games": 8, "carousel_daily": 10000},
 "revoke": [],
 "remove": [],
 "token": {"name": "runner-build-pc", "accounts": ["KI-Haus-Expert", "KI-Haus-Mittel"], "days": 90}}
```

Every field but `database` may be left out. The plan is applied in one
transaction, whole or not at all:

- **`players`.** An AI player is named by its display name (any valid one
  that is not reserved; the `KI-` prefix is optional) and its tag. With neither taken, it is created switched off,
  with no password, and `enabled` then switches it on. With both held by one
  AI of the same kind and profile, it is reported as `unchanged`, or
  `changed` when the label, `max_games` or `daily_games` differ; nothing is
  made twice. Anything else is ambiguous and refuses the whole plan: a tag a
  person or another AI holds, the name under another tag, another kind or
  profile (a mind is fixed, [AI players](play/ai-players.md) §1). `daily_games`
  is optional: left out, Central sets no limit. `house:seer` is refused.
- **`settings`.** The settings for every AI; those left out stay. Calibration
  is `fill_in` false with high `carousel_games` and `carousel_daily`
  (§7); `global_seats` 0 stops every AI. `global_seats` reaches 32 and
  `carousel_games` 16 (migration 000057); `global_seats`' default stays 8.
  What the runner machine carries bounds them first: on the laptop the Baylee AI
  takes about 3.4 GB and 1.2 GB a seat, so the house AIs' `max_games`
  together stay at 12 or less, and seats past that are language models'
  ([AI players](history/ai-seats.md), "More AI seats at once (28
  November 2026)"). Each AI seat that fill-in gives a person also holds that
  person's relay among the people's 32: past 16 such seats, people meeting
  people find fewer relays, so spend seats above 16 in the carousel (`fill_in`
  false when people play each other a lot).
- **`league_decks`.** Decks the AIs of an upper league are dealt from
  ([AI players](play/ai-setup.md) §13), each
  `{"league": "platinum", "format": "standard", "name": "…", "cards": "4 …\n…", "reserve": "2 …"}`:
  two pasted lists, the reserve empty for none. One of the same league, format
  and name is replaced; decks an AI was dealt already stay as they are. The
  input takes 128 KiB, so bring one league a call: `cargo xtask league-decks
  <directory>` writes such a plan for each league from
  `<league>-<format>-<any>.txt` and its `.reserve.txt`. They are dealt when an
  administrator presses "Create the missing AIs".
- **`revoke`.** Runner token ids, as the listing prints them. Each ends every
  session it minted in the same transaction; one revoked already is no
  error, an unknown id refuses the plan.
- **`remove`.** AI players that have never played, each by its display name
  and tag as players read it (`"KI-GPT-Astra#1b66"`) or by its account id.
  Each goes as the website's Remove takes one (the same code): the account
  with everything it holds, its runner sessions among them, audited as
  `ai.removed` with the operator as the actor. One that has played refuses
  the plan (`has played 12 matches, cannot be removed; switch it off
  instead`): an AI's record stays for good. So does one no AI player is, one
  named twice, and one whose name or tag a player of the same plan has too:
  remove it in one plan, make the new one in the next.
- **`token`.** A runner token for one runner machine, listing 1 to 16 AI
  players by display name (each must name exactly one AI), living `days`
  (1 to 366, 90 when left out). A live token of the same name refuses the
  plan: revoke the old one in the same plan to rotate. Its text, `bat_` and
  64 hex digits, is the only thing the command writes to standard output,
  once, after the plan committed. Central keeps its digest alone; the text
  cannot be shown again.

What was done goes to standard error: each player's name, tag and outcome,
the settings as written, each revocation with the number of sessions it
ended, and the new token's id and expiry. A refused plan changes nothing.
The command names every fault first, one line each, each in its place, and
ends with `AI players rejected the input, found it ambiguous, or failed;
nothing was changed`:

```text
central: players[3].display_name "KI-DeepSeek-Flash": 17 characters, at most 16
central: players[3].max_games 0: 1 to 16
central: token.accounts[1] "B": not a name an AI player can carry
central: AI players rejected the input, found it ambiguous, or failed; nothing was changed
```

Everything the plan shows on its own (names, prefixes, tags, kinds,
profiles, labels, limits, settings, the token's fields, ids, a repeated tag
or name) is listed at once, before the database is asked. What only the
database shows comes after: a tag a person or another AI holds, a name under
another tag, another mind, a token account no AI player has, a live token
of the same name, an unknown id to revoke. A login that is not one is said
so, never quoted. These words are the operator command's alone; the
network's requests keep their one refusal.

`{"database": {…}, "list": true}` alone lists the runner tokens on standard
output, one line each: id, name, accounts, expiry, last use, revocation,
and whether an administrator or the operator made it. Never a digest or a
text.

### A runner token: issuing, rotating, revoking

- **Issuing.** One token per runner machine, 90 days. Write the command's
  standard output straight into the runner's credential, readable by root
  alone (for a systemd unit, `LoadCredential=` from a root-only file), and
  delete the plan's file or keep it where the migrator login is kept. The
  runner trades the token for sessions on the public native endpoint
  (`central_client::ai_runner_session`); there is no address allowlist.
- **Rotating.** Before the old token expires: run a plan with the old id in
  `revoke` and a `token` of the same name, then put the new text in place and
  restart the runner. The old token's sessions end with the commit, so the
  runner's running matches end with them: rotate between matches, or with
  `enabled` false for its players first and wait until their live matches
  are 0 (the administration's page or `Work` shows them).
- **Revoking.** At once, when a machine or its credential may be lost: the
  id in `revoke` (or the website's Revoke). Every session the token minted
  ends in the same transaction and every seat it held is revoked at its
  host. A thief with the token could play the AI players it lists, against
  people, until then; nothing else ([AI players](play/ai-players.md) §2,
  "What a thief gains").
- **Watching.** The listing's last use moves at every exchange; the AI
  page shows each player's last runner sign-in. A runner should alert when
  its token is refused.
- **An older binary.** A binary from before AI players knows no runner
  session and refuses nothing to one: it would serve a live runner session
  as an ordinary native session, through which a holder could set an
  address and a password for the AI. The installer's fallback goes to the
  binary just before, which knows them once this is deployed. Before running
  any older binary by hand, end every runner session as the migrator:
  `DELETE FROM central_identity.sessions WHERE runner_token IS NOT NULL;`
- **A binary from before the runners' relay budget** (migration 000057)
  counts every runner relay against the runner's address again, 32 places
  and 60 dials a minute it shares with people there, and its website refuses
  the wider settings. Before falling back to one, set `global_seats` to 16 or
  less and `carousel_games` to 8 or less (a plan with `settings` alone), and
  wait until the AIs' live matches are down to that.
- **The carousel's search window** (migration 000058, 29.11.2026). The
  carousel pairs two AIs only in the queue's Elo window, which widens with
  the asking AI's wait ([AI players](play/ai-matches.md) §7). The migration
  adds `ai_searches` and two indexes on `ranked_matches`; `ops/grants.sql`
  grants the runtime `SELECT, INSERT` and `UPDATE (since, asked_at)` on the
  table, which the startup check requires, so grant before the new binary
  starts, as the installer does. Nothing needs a setting. A binary from
  before it ignores the table and pairs AIs by the nearest free partner
  again, at any gap; falling back to one needs no step. While the field is
  small, a runner asks for some minutes before a far partner is taken: the
  house levels, which never ask, have always just begun, so a gap above 350
  waits until the asking AI has searched two minutes.

## The assistant

*2.12.2026.* The assistant ([the assistant](website/assistant.md)) is set
on the website, not in the service's configuration: an administrator
chooses the provider, enters its key and sets the tiers and budgets on
`/account/admin/assistant` ([administration](administration.md#the-assistant-2-december-2026)).
It is off until then. What stays the operator's:

- **Deploying** (migration 000059). The migration adds the one row of
  `assistant_settings`, off; `ops/grants.sql` grants the runtime `SELECT`
  and `UPDATE` on its columns but `singleton`, which the startup check
  requires, so grant before the new binary starts, as the installer does.
  A binary from before it ignores the table; falling back to one needs no
  step.
- **Local model servers** (migration 000060, 4.12.2026). The base URL may
  be `http://` to this host or a network it reaches privately, with a port
  ([the assistant](website/assistant-settings.md) §8, "Local model
  servers"): LM Studio or a llama.cpp server here, or a model host across a
  VPN; and the key is optional, so such a server is asked without one. The
  migration widens the base URL's CHECK to `http://` and drops the rule
  that the row is never on without a key; it changes no row and no grant. A
  binary from before it offers nothing with a local URL or without a key,
  so fall back only after saving an `https://` provider with its key. Such
  a server listens where Central can reach it, loopback for one on this
  host; nothing in the firewall opens for it.
- **The key is sealed under the OPAQUE setup** ([the crypto
  protocol](security/crypto-protocol.md#sealed-settings)). A dump alone
  does not hold it; the backup set, which holds the configuration beside
  the dump, does, as it already holds what permits offline password
  guessing ([secrets](#secrets)). The provider's key is a bill as well as a
  secret: its budget at the provider is the limit of money ([the
  assistant](website/assistant-settings.md) §5).
- **After a restore onto another installation** (other secrets), the
  stored key does not open: the page says so, the assistant offers nothing,
  and an administrator enters the key again. Nothing else needs a step.
- **A key that may have leaked** is revoked at the provider first; that is
  what stops it. Then an administrator enters the new one on the page.
- **Switching off without the website.** Under the migrator login:

  ```sql
  UPDATE central_identity.assistant_settings
     SET enabled = false, revision = revision + 1,
         changed_at = pg_catalog.clock_timestamp(), changed_by = NULL;
  ```

  The raised revision makes the running service take it at its next
  reload, within five minutes. Nothing writes an audit event for it; note
  it where the operator's steps are kept.
- **What the log says.** One line per job:
  `central: assistant job task=search tier=low outcome=done ms=1840 tokens_in=812 tokens_out=21`,
  with ` dropped` at the end when the player had cancelled or the job had
  been given up. `outcome` is `done`, `timeout`, `unreadable` or
  `unavailable`. Nothing a player typed, no filter, no answer and no
  account is in it. A run of `unavailable` is the provider: its status
  page, the key (401, 403) or its limit (429); each of those rests the
  offer a minute. A run of `unreadable` is the model: it writes keys the
  search language does not know or no JSON, which a different model or a
  higher tier mends. A settings read that fails says
  `the assistant's settings could not be read`, and the desk keeps what
  it holds.

## Deleting and exporting accounts

A person deletes and exports their own account ([account
deletion](accounts/account-deletion.md)); nothing is deployed for it, no
migration and no grant. What stays the operator's:

- **An administrator who wants to leave:** another administrator removes the
  role first; the last one is replaced by an appointment (above) first.
- **An export that says `complete: false`:** a list passed its 256 entries.
  Answer the rest by hand, read-only, under the migrator login: the
  account's rows in `terms_acceptances`, `gateway_admins` and
  `audit_events` (as `account_id` and as `actor_account`).
- **A moved account's copy at the official gateway:** a move keeps the
  source data there, its password retired; a deletion at Central does not
  reach it. Until M8 removes it, delete that copy at the gateway when the
  person asks (the official gateway's own runbook).
- **An origin registered again after its owner was deleted:** the old
  owner's terms for that origin are still stored. Before approving the new
  registration, delete them under the migrator login (their texts go with
  them):

  ```sql
  DELETE FROM central_identity.gateway_terms WHERE audience = '<origin>';
  ```

- **Backups** keep a deleted account until they rotate out, at most 12
  months, as the privacy notice says. A restored backup brings deleted
  accounts back; they are erased again by id ([below](#after-a-restore)).
- **An erasure by id,** after a restore, or on a request whose sender the
  operator has verified as the account's holder: `--erase-accounts-stdin`
  ([below](#after-a-restore)).

## Private chat files

Leave `chat_media` out of the service document until the published privacy
notice covers [private chat files](accounts/chat-media.md). Without it
Central rejects the operations, starts no file worker and shows no
controls. An empty object enables the defaults. This example spells
out all settings, in bytes, counts, seconds and days.

```json
{
  "chat_media": {
    "directory": "/opt/baylee-central/state/chat-media",
    "limits": {
      "picture_bytes": 8388608, "voice_bytes": 2097152, "video_bytes": 67108864,
      "hourly": 60, "account_bytes": 536870912, "store_bytes": 21474836480,
      "account_uploads": 2, "uploads": 16, "seconds": 60, "days": 30,
      "floor_bytes": 1073741824
    }
  }
}
```

Set the three file limits for sealed bytes including overhead. Each is
between 1 KiB and 64 MiB. The rolling hour counts starts, including
failed transfers, up to 3,600 per account. Both concurrency limits are
1–128. Account and store limits are 1 KiB to 1 PiB. Each account can hold
4,096 files including pending uploads. Central reserves the declared
bytes before streaming. It checks free space with `df -B1` outside
database transactions and caches disk and store totals for one second.
Admission checks the current store total and subtracts new publications
and pending reservations from the sampled disk space above the floor.
Allow headroom for directories, allocation units and other writers.
The deadline is 1–60 seconds. Every whole 128 KiB of a file adds one,
up to 240 in all. Lifetime is 1–365 periods of 24 hours.
A change applies to new files. Review the notice before changing it.

Use a dedicated private directory under the service state directory.
The [unit drop-in](../ops/baylee-central-chat-media.conf) and
`central-deploy` use the default path. For a different absolute directory,
provision it with the same permissions, set the unit's writable path and
include that filesystem in disk monitoring. Never serve this directory
from the web server or include it in backups. Check the owner and mode
and run `df -B1 /opt/baylee-central/state/chat-media` before restarting.
The installer creates the default directory if missing and checks its
owner, mode and available space. Keep all service instances on the same
state directory and limits.

Pass PUT `/v1/chat-media/upload` and POST `/v1/chat-media/download` to the
account listener. Preserve Content-Length. Allow the largest configured
file plus 69 bytes, and up to 4 MiB plus 16 bytes for a report part.
Disable body logging, caching and request buffering for both routes.
Disable response buffering on downloads and pass through the
[transfer deadlines and limits](accounts/chat-media.md#post-v1chat-mediadownload).
The native listener counts download starts and bytes in memory across
addresses and sessions. Restarting it clears these counts.
The website's administrator read uses the browser listener. Configure
the profile picture worker for picture evidence. A failed conversion
leaves the note available for review.

Every 30 seconds the native listener checks expiry and pending removals,
up to 256 rows per queue and 256 directory entries per pass. It resumes
the walk on the next pass. It reconciles missing files, unreferenced
files and abandoned temporary files. An active reservation or a writer's
file lock protects publication. Removing the account or withdrawing a
file ends new reads at commit. A failed unlink is retried. Queued bytes still count against
the store limit until removal succeeds. To retire the
feature, stop new uploads at the proxy, wait for expiry and reconciliation,
then remove the setting. Removing it immediately stops maintenance too.

## After a restore

Keep the service stopped and start with an empty private chat file
directory. Do not reconnect a previous copy. This avoids making a
withdrawn file readable again. The database dump contains metadata.
Restored rows without files fail closed and the bounded sweep removes
them. Until then they count against capacity. A copy submitted with
a [report](operations/reports.md#private-chat-reports) belongs to that
report and follows its database restore and purge rules.


*26.11.2026.* A restored backup is an earlier state of Central's database, and
two things in it are wrong for the present: the accounts deleted since the
backup are back, and every gateway's revocation stream stands at the backup's
number, behind what the gateways have read. `baylee-backup` runs both steps
after `pg_restore` and before it starts Central again, in this order, under
the migration document as the installer's migration does:

```sh
systemd-run --wait --collect --quiet --pipe -p User=central -p Group=central \
    /opt/baylee-central/bin/central-service --after-restore-stdin \
    < /etc/baylee-central/migrate.json
```

**`--after-restore-stdin`** takes the migration document as it is. In one
transaction it moves every gateway's revocation stream 2^40 past its last
number (`central_postgres::RESTORE_STEP`) and drops the numbers still held, so
that each stream's lowest number is its last plus one. A gateway that had
read any number then finds, at its next catch-up (within 30 seconds), that it
missed something it cannot learn, ends every Central session it holds, and
goes on from there; its players present fresh tokens, which Central gives
only to live sessions ([gateway
registry](gateways/gateway-registry.md#revocations)). No gateway needs a
restart. Streams are made for the official gateway and for every registered
gateway that had none, since a gateway may have read numbers the backup never
saw. The restore step also clears the stored bot ID. The next start with a
bot clears [Telegram](operations/telegram.md) links, codes and queued notices
so that a restored link cannot resume delivery after unlinking. 2^40 revocations at one gateway in the twelve months a backup
is kept would be 35,000 a second; a stream that would pass 2^53 - 1 refuses
the whole step (8,191 restores from 0). Central's own sessions stay: a backup
holds none (`baylee-backup` leaves `sessions`, the `sid`s and the revocations
out), and ending them would make a mistaken run cost everyone their password
instead of a fresh token. It prints `{"streams": N}` on standard output and
ends with 0, or a line on standard error and 1. Run again, it moves every
stream once more, which costs the gateways' players a fresh token and nothing
else.

**`--erase-accounts-stdin`** takes the migration document with the ids to
erase ([account deletion](accounts/account-deletion.md#the-operators-erasure)):

```json
{"database": {"host": "…", "port": 5432, "name": "baylee_central", "user": "central_migrator",
  "password": "…", "ca_certificate": "…"},
 "accounts": ["0193…-…", "…"]}
```

1 to 1,024 ids (`ERASE_BATCH`; a longer list goes in batches), each a UUID in
its hyphenated text form, in either case; a repeated one counts once. The
whole document is checked before anything is erased, and one id that is no
UUID refuses it all. Each account is erased in its own transaction, as its
own deletion does, with its legacy store row and an `account.erased` audit
event; an administrator and an open move are not refused. An id with no
account counts as absent. It prints
`{"erased": N, "absent": M, "administrators": K}` on standard output, never
an id, and ends with 0 once every id is erased or absent; `K` is how many
administrators are left, and at 0 it says on standard error to appoint one
(`--appoint-admin-stdin`, [above](#administration)). A failure ends it with
1 and says on standard error how far it got; what it erased stays erased,
and the same list runs again. Keep the ids out of shell history and logs:
`baylee-backup`, which runs as root, reads `migrate.json` itself and writes
the document to the mode's standard input.

Both steps are safe with Central running, too: a revocation numbered while the
step waits is covered by it, and an erased account's sockets learn within 70
seconds that their session ended. What a restore undoes beyond this (revoked
gateway tokens, role changes, used reset codes and friend invites) the
operator does again by hand; `baylee-backup`'s report lists it.

## Gateways and their tokens

Since 30.10.2026 Central's administrators approve, disable and enable
gateways on the website (`/{lang}/account/admin/gateways` since 12.11.2026; the
old build's `/admin/gateways` before), and owners mint and revoke their
gateways' tokens there ([gateway registry](gateways/gateway-registry.md)
§"Gateway tokens"). The installer applies `ops/grants.sql` after the migration,
which gives the runtime `INSERT (gateway_id, enabled)` and
`UPDATE (enabled, ranked_verified)` on
`gateway_approvals` and its rights on `gateway_tokens`; a binary from before
migration 000014 refuses to start over the wider grants, so roll back the
grants with the binary. The operator's SQL stays the fallback when no
administrator can sign in:

```sql
INSERT INTO central_identity.gateway_approvals (gateway_id)
    SELECT id FROM central_identity.gateways WHERE origin = 'https://…';
UPDATE central_identity.gateway_tokens SET revoked_at = clock_timestamp()
    WHERE gateway_id = (SELECT id FROM central_identity.gateways WHERE origin = 'https://…')
    AND revoked_at IS NULL;
```

### Enabling a ranked host

Sign in as a Central administrator, open **Administration → Gateways**, select
the approved origin and choose **Authorize ranked hosting**. The confirmation
names the origin entrusted with match results. When the host uses a named
gateway token, its owner opens the gateway's token form and explicitly selects
**Hosts ranked matches and reports results**. Deploy this newly issued token
through the host's normal credential store. Existing scoped tokens keep their
previous permissions. Withdrawing ranked hosting under Administration invalidates
outstanding assignments. To rotate a compromised named credential, revoke it
and withdraw ranked hosting before issuing a replacement.

### Replicated ranked operations

Roll out the Central migrations and runtime grants, then deploy compatible gateway and engine builds under at least two independently registered gateway owners. Both gateways must hold current ranked verification and advertise available capacity with the same compatibility digest. Two installations registered to one owner cannot form an independent pair. The native client displays the assigned operators and asks both players to approve private disclosure. Upgrading only one operator permits single-host play when the initial allocator finds no independent compatible pair.

During an outage, keep the remaining gateway online and advertise capacity on a compatible verified replacement. Each role holds a 45-second lease. An expired primary can be replaced by a standby that has certified the last committed position. A new generation fences prior host messages and revokes the old game admission. A newly assigned operator waits for both players' approval of that origin and the current terms before receiving the journal. During recovery the affected players see the paused table. The five-minute recovery window bounds the wait for an independent verifier. When none is there, the match goes on with the remaining host 75 seconds after the lost one was last heard ([ranked](gateways/ranked.md#when-one-host-stays-away)), and takes a host that both players have approved back as the second. A disagreement is quarantined. Its recovery deadline releases the table without Elo. Host verification can be withdrawn through the same administrator control at any time.

To update a host, install the new version and start it again. Running matches with a game are kept when it is back within 45 seconds, and matches on a single host within five minutes, provided that the gateway still runs their engine beside the new one ([ranked](gateways/ranked.md#a-host-that-comes-back-updated)). Do not restart both hosts of a pair at the same moment. A match that goes on with one host has only that host: restart it when the match is over, or be back within its five minutes. Deploy Central before gateways that count on this.

For triage, read the match identifier, generation, phase, certified position and number of receipts through restricted operational access. A row in `ranked_alone` says that the match was on one host, on which, and from and to which position; without a `until_position` it was so to the end, or still is. A row in `ranked_stops` names a host for which the match had to stop, with its generation and position; three rows of one host end its part in that match, not counting those with `shared`, where both hosts stopped at once, after the match has moved on. `cause` is `gone`, `late`, `unapproved` or `disagreed`; the last ends the part of a player's own host at once and names in `against_id` Central's own gateway, which it contradicted. If that happens often and with different players, or if one host is often in a dispute, that gateway or host may be the one that is wrong. A settled 1v1 match has two seat receipts. A technical void has zero. Use these metadata in incident reports. Private openings, deck pools, journal bodies, credentials and host evidence belong only on the restricted authority or approved executors. Successful games permit a two-minute post-finish replay window. A bounded maintenance pass then erases the authority's private replay bodies and opening. Voids become eligible for cleanup immediately. See [replication assurance](gateways/ranked-replication-assurance.md).

### An origin's host may not end in a dot (12.11.2026)

`https://host.` names the same host as `https://host` and was taken as a
second origin; Central now refuses it wherever an origin is checked
(`central_api::gateway::validate_origin`). A gateway that was registered
under such a spelling would have its registration, tokens and heartbeat
refused after the deploy. None is expected. Look once before deploying, as
the database's owner, and re-register what it finds under the plain
spelling:

```sql
SELECT id, origin FROM central_identity.gateways
 WHERE origin ~ '\.(:[0-9]+)?$';
```

### What gateways report (migration 000025)

Since 11.11.2026 a gateway may send its heartbeat as a `GatewayPulse` with
four counts (players, of those the players in a game, tables, games), and
anyone may read them and the number of accounts with `PublicFigures` ([gateway
registry](gateways/gateway-registry.md#activity-and-the-public-figures)). For
the operator:

- **Deploying it** is the usual order: stop, migrate, start. The migration
  adds five nullable columns to `gateways` and needs no new grant
  (`ops/grants.sql` is unchanged). The fourth count's column
  (`activity_playing`) is part of 000025 itself: a test database that ran
  the migration before that column was written into it is made anew
  ([PostgreSQL](operations/postgresql.md#gateway-activity-migration-000025)); 000025
  had run on throwaway databases only. Migrate before the new binary starts:
  the startup check asks about grants, not about columns, so the new
  binary would start over the unmigrated table, and then every heartbeat
  and every read of the figures fails until the migration is applied
  (gateways drop out of the directory's `online` after 90 seconds).
  The other way round is expected to work and was not tried: the earlier
  binary's statements name their columns, none reads a gateway's row
  whole, its startup check does not look at the migration history, and
  its heartbeat statement runs over the migrated table in the upgrade
  fixture; the earlier binary itself was not started over it.
- **Nothing is switched on here.** Central takes a pulse from every gateway
  that may send a heartbeat. Whether a gateway reports is its operator's
  setting on the gateway, the official one included; until the game's
  gateway sends pulses, `PublicFigures` lists no gateway and still answers
  the number of accounts.
- **Taking a gateway's numbers away.** Disabling the gateway
  (`/{lang}/account/admin/gateways`) hides them at once. To withdraw the numbers alone
  while the gateway stays listed, clear them; they come back with the
  gateway's next pulse, so its operator has to stop reporting as well:

```sql
UPDATE central_identity.gateways
    SET activity_players = NULL, activity_playing = NULL, activity_tables = NULL,
        activity_games = NULL, activity_at = NULL
    WHERE origin = 'https://…';
```

- **What it costs.** A read is one page of the gateway table; the number of
  accounts is counted over `accounts` once a minute at most and kept in the
  service's memory, so it starts again from a count after a restart. No
  history is kept, nothing is logged, and there is nothing to prune.

## The official gateway

The directory lists the official gateway (the bridge's,
`https://gateway.baylee.app`, `central_api::OFFICIAL_ORIGIN`) from a row of its
own: no owner, no credential, so the bridge stays the only authority for its
origins ([gateway
registry](gateways/gateway-registry.md#discovery-heartbeats-and-administrators)).
Migration 000009 makes room for it; listing it is the operator's, under the
migrator login (`central_migrator`, which owns the tables), once:

```sql
INSERT INTO central_identity.gateways (official, origin, name, version, website)
    VALUES (true, 'https://gateway.baylee.app', 'Baylee', '0', 'https://gateway.baylee.app/');
INSERT INTO central_identity.gateway_approvals (gateway_id)
    SELECT id FROM central_identity.gateways WHERE official;
```

Until its first heartbeat the entry shows these values and offline. The
official gateway's `BAYLEE_CENTRAL_CONFIG_FILE` gains `metadata` beside its
`bridge` (Baylee `baylee:docs/central-login.md`), for example `"metadata": {"name":
"Baylee", "version": "0", "website": "https://gateway.baylee.app/"}`; the website
must be on one of its origins, and the gateway sends its own binary's version in
place of `version`. It then sends `GatewayHeartbeat` with the bridge credential every
30 seconds, which replaces the name, version and website and marks it online.
Without `metadata` the entry stays listed and offline. A second official row is
refused, as is an owner or a credential on it; `RegisterGateway` for the
origin answers `Conflict`.

**Reaching it from here.** Central calls a gateway only over HTTPS to public addresses, and the
official gateway runs on this machine, where its public name may not lead back to it. Set
`official_address` to the numeric address its TLS terminator answers at, usually
`"127.0.0.1:443"`. It applies to the compiled `OFFICIAL_ORIGIN` host alone, and the URL, the name
sent in TLS and the certificate check stay what they were, so the terminator must serve that
name on that address. Only a loopback or private address is taken, and a value that cannot be read
stops the service. Without the setting the name is resolved like any gateway's, and if it does not
lead back here, revocations reach the official gateway by catch-up, in seconds rather than at once.

**The move to `gateway.baylee.app` (30.10.2026).** The official gateway's
canonical origin is `OFFICIAL_ORIGIN`, and its old address is an alias
(`OFFICIAL_ALIASES`), both compiled: a token asked for the old address is the official
gateway's, with that address as its `aud`; an acceptance of the gateway's terms under
either counts; the old address cannot be registered. The heartbeat finds the
row under either origin, so the operator moves the row in the deploy's window,
after checking that no registered gateway holds the new origin:

```sql
SELECT id FROM central_identity.gateways WHERE origin = 'https://gateway.baylee.app';  -- no rows
UPDATE central_identity.gateways SET origin = 'https://gateway.baylee.app',
    website = 'https://gateway.baylee.app/' WHERE official;
```

Until then the directory shows the old address, which the website does not
mark official. Dropping the alias is a release that empties
`OFFICIAL_ALIASES`, once installed clients ask for the new address. To hide the
entry, disable its approval:

```sql
UPDATE central_identity.gateway_approvals SET enabled = false
    WHERE gateway_id = (SELECT id FROM central_identity.gateways WHERE official);
```

## Display names and tags

Migration 000011 (the accounts and administration design, step 3; [web
accounts](accounts/web-accounts.md) §"Display name and tag") draws a tag
for every registered account from `0x1000` up, and moved accounts keep
the official gateway's tags, which must stay below that floor
(`profile::REGISTERED_TAG_FLOOR` in `central-api`, and the `4096` of the
migration's backfill). Before the migration runs in production, read the
official gateway's highest tag, guests included, on its own database:

```sql
SELECT max(tag), count(*) FROM account;
```

It answered `13 | 7` on 23.10.2026, so the floor stays. Were it `0x1000` or
more, the floor would move to the next multiple of `0x1000` above it, in
both places, before 000011 is applied. The official gateway makes no local
accounts once bound to Central, so the number cannot grow afterwards; a
carried tag that is taken anyway is replaced by a drawn one.

No grant changes. The deploy order: Central first (the hook does so: it
installs the revision the gateway links, migrates and grants before the
gateway starts), then the gateway whose bridge sends the name and tag
(Baylee pinned to this revision). The previous Central binary keeps working
on the migrated schema (it registers without a tag; the new one draws it at
that account's next sign-in), and a bridge from before keeps reserving
without name and tag. The privacy notice's new version (display name and
tag, `legal/privacy.*.md` §3, §6 and §9) has to be published before the
website offers the field.

## The legacy store

From the cutover until its deadline, Central signs in the official gateway's
accounts that had not moved, from its legacy store ([native
login](accounts/native-login.md#legacy-login)), and the gateway has no
password route. The store is schema `central_legacy` (migration 000015) with
a login role of its own; the runtime role has nothing in it.

**Once, before deploying a release with migration 000015** on a database
provisioned before it, as a superuser (`openssl rand -hex 32` for the
password), and add `central_legacy` to the `pg_hba.conf` line above:

```sql
CREATE ROLE central_legacy LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD '<legacy>';
GRANT CONNECT ON DATABASE baylee_central TO central_legacy;
```

`ops/grants.sql` grants it exactly what its startup check requires, and
nothing while the role does not exist; a service whose `central.json` has a
`legacy` block then refuses to start.

**The cutover,** in the official gateway's maintenance window, in this order
(Baylee `baylee:docs/central-login.md` §"Cutover"): stop the gateway and deploy its
release without password routes; then, as the migrator, in one pipe and
without a file in between:

```sh
{ cat /etc/baylee-central/migrate.json; sudo -u baylee env DATABASE_URL=… baylee-gateway legacy export; } \
  | central-service --legacy-import-stdin
```

The first document is the migration document (`{"database": …}`), the
second the gateway's export, which holds every remaining password hash and is
refused on a terminal. The import checks every row (canonical username, the
display-name and tag rules, the snapshot's shape and bound), refuses the whole
import for one bad row, for a username another Central account holds, for a
move closed already, for a non-empty store, or for a count or digest that is
not the export's, and stores nothing then. In one transaction it stores the
rows, reserves each account's identity under its name, and computes the count
and digest again from what it stored. Compare its line on standard error with
the export's: the counts and digests are equal. Then add the `legacy` block
(the `central_legacy` login, `{"database": {…, "user": "central_legacy", …}}`)
to `central.json`, restart Central, start the gateway.

Migration 000039 keeps the original SHA-256 and source bytes for accounts with larger
deck libraries. Above 192 KiB the import stages an account-bound manifest for encrypted
adoption in 64-KiB pages. Each such source must contain decks and its serialized
preferences must fit within 192 KiB. The maximum source size is 8 MiB per account.
The two input documents together must fit within 32 MiB, including JSON byte-array encoding.

**The deadline** is the owner's date, **30.06.2027** (end of day,
Europe/Berlin): migration 000015 sets it, so it holds without a step. The
operator moves it, or clears it, only on the owner's word:

```sh
central-service --legacy-deadline-stdin < legacy-deadline.json
```

```json
{"database": {"host": "…", "port": 5432, "name": "baylee_central", "user": "central_migrator",
  "password": "…", "ca_certificate": "…"},
 "deadline": "2027-06-30"}
```

The date is the last day a legacy sign-in is taken: the deadline is the end
of that day in Europe/Berlin; `null` clears it (the store then stays until a
date is set again). From then no legacy sign-in is taken, and the daily sweep (`--sweep-stdin`, [administration](#administration))
deletes every row left and every legacy reservation that never enrolled; it
deletes the row of a closed move at any time. Administrators see what is left
on the website, at `/{lang}/account/admin/legacy` (`AdminRequest::LegacyAccounts`). After the deadline's sweep,
remove the `legacy` block, revoke the role's grants and drop the role; a later
release removes the schema.

**Refused moves.** A forced password change or a ban in force at the gateway
refuses the move, after a correct password, with the same answer as a wrong
one; the listing shows them. Ten failed sign-ins in a row lock an account out
for an hour (the listing shows until when).

## Reports (migration 000018)

Bug and crash reports ([reports](operations/reports.md)) arrive on the
native listener beside `/v1/native`, from the bridge (the official gateway)
or an approved gateway's token with the `sso` scope:

- `POST /v1/reports`, JSON at most 64 KiB: `201 {"report_id": "<32 hex>"}`.
- `PUT /v1/reports/{id}/client` and `…/record`, `application/gzip` with a
  `Content-Length` (`411` without, `413` past 64 MiB): the credential and
  the report's announcement are checked before the body is read, which must
  be exactly the announced length; at most four uploads at once and two of
  one gateway (until 12.11.2026 two at once for everyone), each within
  60 seconds (the native listener's connections may last that long; every
  other request keeps its 5 seconds) and bringing at least 16 KiB in every
  five of them until it is whole, else `408` and its slot is free again;
  `204`.

Since 25.11.2026 report tokens use the same routes and more
([below](#report-tokens-migration-000052)), and the credential of every one
of them is asked for before its body is read. Metadata over 64 KiB is `413`
(it was `401`).

Before enabling [signed-in bug submissions](operations/reports.md#signed-in-bug-submissions),
complete the separate [privacy review](../legal/README.md) and publish
the approved notice, including the website translations. For the rollout,
apply migrations 000066 through 000068 and the current runtime grants, then deploy Central
before enabling the official gateway to send `bughunter`. Older listeners
reject unknown metadata fields. For a rollback, stop sending the field
first. Keep request bodies and session identifiers out of logs. The
[Bughunter](play/bughunter.md) counter uses the database clock. Its
optional [reviewed 2026 baseline and
rewards](play/bughunter-provisioning.md) require a separate offline role.
Reapply `ops/bughunter-importer-grants.sql` as schema owner after
migration 000068 to enable the optional HEVC import. Keep that role away
from the service login.

The browser listener adds `POST /api/v1/reports/{id}/client|record` for an
administrator's page, with every check of `POST /api/v1`, 120 a minute per
address; the answer is the gzip as stored. The proxy compresses the JSON
answers; the gzip parts it passes as they are.

The runtime's grants (`ops/grants.sql`, checked at startup like the
others): `SELECT, INSERT, DELETE` on `reports` and `UPDATE` of its triage
columns only; `SELECT, INSERT, DELETE` on `report_parts`, `report_notes`,
`report_seen` and `report_views` (with `UPDATE (query)`); `SELECT, INSERT`
on `report_audit`. The daily sweep (`--sweep-stdin`) deletes reports past
their retention and says how many. No secret and no setting is new.

### What reports may take, and how to make room (12.11.2026)

[Reports](operations/reports.md) §"What the reports may take" has the
rules and the reasons. The numbers are constants in the code; changing
one is a build.

| what | number | where |
| --- | --- | --- |
| a registered gateway's reports | 2 GiB | `central-postgres`, `GATEWAY_STORED` |
| the official gateway's reports | 8 GiB | `OFFICIAL_STORED` |
| all reports | 16 GiB | `ALL_STORED` |
| uploads at once | 4 | `central-http`, `UPLOADS` |
| uploads of one gateway at once | 2 | `UPLOADS_PER_GATEWAY` |
| uploads a gateway may leave unfinished in an hour | 30 | `UNFINISHED_PER_HOUR` |

**Before the first deploy with these bounds**, and whenever reports are
refused, look at the levels. As `central_migrator` (or any login that may
read the two tables), with the file from a checkout of the deployed
revision; the names are the installer's defaults:

```sh
docker exec -i baylee-postgres-1 psql -X -q -v ON_ERROR_STOP=1 \
    -U central_migrator -d baylee_central < ops/report-levels.sql
```

It prints a line for each gateway and one without a gateway for all:
`bytes` is what a filing is weighed against, `counted` the same in words.
It changes nothing and reads no part's bytes. If the official gateway's
line is near 8 GiB (8589934592) before the deploy, its reports will be
refused from the first one after it: purge first, or raise the number.

**What a gateway sees past a bound:** `429` to `POST /v1/reports`. The
released gateway asks twice more (after 250 ms and a second) and then
tells its player the report failed. Nothing is logged: Central writes no
line for a report, and none for a refusal.

**To make room:** an administrator purges reports on the website
(*Feedback*: move to the trash, then purge; the trash alone frees nothing
for its 30 days). The sweep frees what is done for 90 days, in the trash
for 30 or older than 1,095. A gateway that is filling its bound with
reports nobody asked for is disabled like any other (`/{lang}/account/admin/gateways`);
its reports stay until they are purged.

**Memory.** With four uploads at once, parts of the largest size (64 MiB)
can hold about 768 MiB for a moment (by reading the code, not measured;
two uploads: 384 MiB). The unit sets no memory limit. On a server that
cannot spare it, build with `UPLOADS` at 2; one gateway's two uploads
then refuse every other gateway's parts again.

**What these numbers do not bound:** the disk itself. PostgreSQL's files
do not shrink when rows go, and the write-ahead log, the indexes and the
backups take room of their own. Watch the volume as before.

Not tested: none of this ran on the server. The bounds and the levels
query are tested against the PostgreSQL fixture, the slots over HTTP
against a local listener.

### Report tokens (migration 000052)

[Reports](operations/report-tokens.md) §"Report tokens" has the rights,
the routes and the reasons. An administrator makes a token on
`/{lang}/account/admin/feedback-tokens`; its holder sends

```
Authorization: Bearer brt_<64 hex digits>
Baylee-Central-Protocol: 2
Content-Type: application/json
```

to `https://central.baylee.app` (the proxy passes the whole host to the
native listener, so nothing in Caddy changes). A request from a page is
refused as ever (`Origin`, `Sec-Fetch-Site`).

| request | right | body | answer |
| --- | --- | --- | --- |
| `POST /v1/reports` | `file` | the metadata, `"channel":"token"`, `"gateway":{}` | `201 {"report_id"}` |
| `PUT /v1/reports/{id}/client`, `…/record` | `file` | gzip, `application/gzip`, `Content-Length` | `204` |
| `POST /v1/reports/search` | `read` | `{"filter":{…},"sort","descending","offset","limit"}`, all optional | `{"reports":[…],"total"}` |
| `POST /v1/reports/facets`, `…/crashes` | `read` | `{"filter":{…}}` | counts, crash groups |
| `GET /v1/reports/stats` | `read` | none | `{"days":[…]}` |
| `GET /v1/reports/{id}` | `read` | none | the report, its notes and history |
| `GET /v1/reports/{id}/client`, `…/record` | `read` | none | `application/gzip`, `X-Record-Origin` with a record |
| `GET /v1/reports/admins` | `triage` | none | `{"admins":[…]}` |
| `PATCH /v1/reports/{id}` | `triage` | `{"change":{…},"expected_revision":n}` | the report |
| `POST /v1/reports/{id}/trash`, `…/restore` | `triage` | none | `204` |
| `POST /v1/reports/{id}/notes` | `triage` | `{"text"}` | the report |
| `DELETE /v1/reports/{id}/notes/{note}` | `triage` | none | the report; a token's own note |
| `POST /v1/reports/bulk` | `triage` | `{"reports":[ids],"bulk":{"do":"change","change":{…}}}`, or `trash`, `restore` | `{"changed"}` |
| `DELETE /v1/reports/{id}` | `purge` | none | `204`, from the trash only |
| `POST /v1/reports/purge` | `purge` | `{"reports":[ids]}` | `{"changed"}`, from the trash only, all or none |

A `HEAD` of a part is `405`. Ids are 32 lowercase hex digits. The filter's
parts are `statuses`, `kinds`,
`priorities` (`null` is none), `q`, `from`, `to`, `has_record`, `channel`,
`gateway`, `token`, `assignee`, `unassigned`, `label`, `reporter`,
`signature`, `duplicate_of` and `trash`; `central_api::report_api` is the
contract. A record a token files has `"origin":"client"`, at most 4 MiB, and
its `gateway` stays empty: a token speaks for none.

| status | means |
| --- | --- |
| `400` | the token is good, the request is not (an id, a body, a rule; a report that is not there); or the token was revoked while this was answered |
| `401` | the token is not good here: unknown, revoked, expired, its maker no administrator, or without the right; a gateway's refusals as ever |
| `409` | the report moved past `expected_revision`, or the part is stored already |
| `413` | a body over 64 KiB |
| `426` | another protocol |
| `429` | a budget (below), or a second request at once |
| `503` | the store is away |

| what | number | where |
| --- | --- | --- |
| live tokens, new ones a day | 32, 32 | `central-api`, `report_tokens` |
| requests of one token an hour besides filing, a selection one for every ten reports | 600 | `REQUESTS_PER_HOUR` |
| of them, downloads | 120 | `DOWNLOADS_PER_HOUR` |
| duplicates one request hands on to another original | 50 | `central-api`, `MAX_HANDED_ON` |
| calls at once, all tokens and one | 2, 1 | `central-http`, `slots.rs` |
| downloads at once, all tokens and one | 2, 1 | `slots.rs` |
| refused tokens an hour from one address | 30 | `addresses.rs`, `REPORT_REFUSALS` |
| reports an hour, uploads at once, stored bytes of one token | as a registered gateway's | above |
| a report's notes together, each with 256 bytes besides its text | 192 KiB | `central-api`, `MAX_NOTES_BYTES`, `NOTE_BYTES` |

All but the stored bytes, the duplicates and the notes are in the service's
memory: a restart forgets them. The four uploads at once and the 16 GiB of
all reports are tokens' and gateways' together. A request whose sender hangs
up keeps its call's slot until the store is done with it, five seconds at
most.

**A lost or leaked token** is revoked on the page, at once. Without an
administrator who can sign in, as `central_migrator`, by its id, since two
tokens may have one name (the page, a report's history and
`audit_events.report_token_id` name it):

```sql
SELECT id, name, created_by, created_at, last_used_at
FROM central_identity.report_tokens
WHERE revoked_at IS NULL AND expires_at > pg_catalog.clock_timestamp();
UPDATE central_identity.report_tokens
SET revoked_at = pg_catalog.clock_timestamp()
WHERE id = 'its id' AND revoked_at IS NULL;
```

**Removing an administrator** stops every token they made
([administration](administration.md#report-tokens-25112026)).

**Deploying.** Migration 000052 adds `report_tokens`, `reports.filed_by`,
`report_notes.token_name`, `report_audit.token_name` and
`audit_events.report_token_id`, each with a default or null, and rewrites no
row. Its grants are in `ops/grants.sql`:
`SELECT, INSERT (name, digest, file, read, triage, purge, created_by,
created_at, expires_at), UPDATE (revoked_at, revoked_by, last_used_at)` on
`report_tokens`, and nothing new on the others. The binary before it runs
over all of it; it shows a token's report like a gateway's of that name, and
it knows no report token, so their requests are refused by it. No secret
and no setting is new.

An administration page that was opened before the deployment stays at its old
build. It reads no answer that a token's report, note or change is in, nor
an audit page with a token's event, and says the request failed: reload it. Tell the administrators before the first
token is handed out.

**Memory.** Two downloads at once of the largest part (64 MiB) can hold
about 384 MiB for a moment, by reading the code and not measured, beside
the uploads' 768 MiB above.

### The one-time copy of the feedback service's reports

After the gateways file reports with Central (Baylee `BAYLEE_REPORTS_TO=central`),
the reports still open at the feedback service are copied once, with their
notes and history (Baylee `baylee:docs/feedback.md` §"The one-time copy to
Central"):

```sh
{ cat /etc/baylee-central/migrate.json
  echo '{"author": "<an administrator's account id, 32 hex digits>"}'
  sudo -u baylee-feedback sh -c 'set -a; . /etc/baylee-feedback/env; exec baylee-feedback export-reports'
} | central-service --import-reports-stdin
```

The migration document first, then the administrator the copied notes are
filed under on a line of its own, then the service's lines; its database
address is read from its own environment file, never from a command line.
In one transaction the import checks every report by the intake's rules
(and its status open, its labels, its issue), files it under the official
gateway with its id, times, triage and parts as they were, each note under
the author named, its first author's name in its text, and each line of the
old history at its time, its actor named in its detail; a report whose id is
here already is skipped. A count or SHA-256 that is not the lines', a line
out of the rules, a copy cut short or anything after its last line stores
nothing. Standard error says how many were stored and how many were here
already; run it again and every report is skipped.


## Secrets

Run `umask 077; central-service --generate-secrets > secrets.json` once and merge
the values into the service configuration. Optional `push.vapid_key` enables
Web Push; preserve an existing OPAQUE setup, bridge and VAPID key. `token_keys` signs every
token; it may be rotated ([below](#rotating-the-signing-key)) and is required. See
[notifications](website/notifications.md) for build tools, migration/grants,
network boundaries and subscription renewal. The OPAQUE setup must never be
regenerated: replacing it locks every enrolled account out. Keep an offline
copy. The bridge credential is shared only with the official gateway's
`BAYLEE_CENTRAL_CONFIG_FILE`, and only when legacy migration is enabled.
The mailer's token is not generated here: it is the one the mailer holds
for Central ([mail](#mail)). Neither are the donation platforms' two: GitHub
Sponsors' token and Ko-fi's verification token come from the owner's
accounts there ([donations](#donations)).

The OPAQUE setup together with a copy of the credential table permits offline
password guessing. Treat any backup that holds both as credential material.

### Rotating the signing key

`token_keys` is `{"active": [32 bytes], "published": [[32 bytes], ...]}`: the seed of the key
that signs, and the public halves of the others the key set lists, at most eight keys in all. The
seed stays in the configuration; a public key can go anywhere. A key is rotated in three restarts,
so that nobody holds a token no key verifies:

1. **Publish.** `umask 077; central-service --generate-token-key > new-key.json`. Add its `public`
   to `published` and restart. Gateways read the key set every five minutes, and on a `kid` they do
   not know, so wait at least ten minutes.
2. **Sign.** Move `seed` to `active`, take its `public` out of `published` (a key listed twice
   stops the start) and put the old key's public half there, and restart. The old seed goes, and
   the old key stays listed.
3. **Retire.** At least 12 hours and 30 seconds later, remove the old public key and restart: a
   Central token lives to its session's cap, and a gateway token an hour.

**A key that may have leaked** cannot wait for this. Replace `active`, drop the old key from
`published` and restart. Central stops taking what it signed at once, which signs every native
client out. A gateway goes on taking its tokens until it next reads the key set, up to five
minutes later, and only then sends its players back to Central. A forged Central token needs a
session's capability as well; a forged gateway token needs nothing else, so treat a leak as urgent.

## Mail

*Since migration 000026; the protocol and every number are in
[an account's e-mail address](accounts/email.md).*

Central sends the code that confirms an account's address, a reset code,
a notice to an address that was replaced or removed, and notices to the
account's confirmed address that a reset was finished, that the password
was changed and that an administrator made a reset code. It speaks no
SMTP. It hands each mail to `baylee-mailer` on the same host, one
`POST /v1/send` over loopback HTTP. The mailer's `API.md` is the contract.

Without the `mail` block Central sends no mail. An address that is stored
can be read and removed, none can be named or confirmed, and a request for
a reset code by mail is refused for every name. Reset codes from an
administrator work as before.

```json
"mail": {
  "endpoint": "http://127.0.0.1:<the mailer's port>",
  "site": "https://baylee.app",
  "token": "…",
  "logo": false
}
```

- `endpoint`: where the mailer listens. `http://`, a numeric loopback
  address and a port, nothing after it. **There is no default, and the
  mailer's default port must not be assumed**: read the port from the
  mailer's own configuration on this host. A name (also `localhost`),
  another host, `https://` or a path is refused.
- `site`: the origin the mails' links start with (`{site}/{lang}/reset`,
  `{site}/{lang}/account/security`, and the start page `{site}/{lang}/` in
  every mail's footer, shown as the origin's host). The website's
  canonical HTTPS origin, without a path or a trailing slash.
- `token`: the bearer token the mailer holds for Central, 32 to 256
  characters. It is a secret like the bridge: it lives in the root-owned
  configuration file and in the mailer's own configuration, never in an
  argument, the environment, a unit file or the repository. Whoever holds
  it can send mail through the mailer in Central's name, within the
  mailer's limits. To rotate it, change it in both places and restart
  Central.
- `logo` (optional, `true` or `false`; absent is `false`): whether the
  mailer attaches Baylee's logo. With `true` every mail asks the mailer
  for it (`"inline": ["baylee-logo"]` in the request) and shows it in its
  band beside the wordmark (`cid:baylee-logo`, a part of the mail, nothing
  loaded from elsewhere); with `false` the band shows the letter's tile and
  the request has no such field. **Deploy the mailer that has the picture
  first** (its own configuration names the image and attaches it as
  `Content-ID: <baylee-logo>`), **then set `logo` to `true` and restart
  Central.** An older mailer refuses the unknown field with `400`: with
  the flag set too early, every mail is refused and Central logs `central:
  a mail was not handed to the mailer` for the notices and reset codes;
  set it back to `false` and restart. To turn it off later, the other way
  round: first the flag, then the mailer.

A service whose block is malformed prints `central: invalid configuration`
and does not start; the line names no value. The development launcher takes
the same block, with a numeric loopback HTTP origin as `site`.

**Database.** Migration 000026 adds two tables, and `ops/grants.sql` their
grants ([PostgreSQL](operations/postgresql.md#an-accounts-e-mail-address-migration-000026)).
The installer applies both. The daily sweep (`--sweep-stdin`,
[administration](#administration)) deletes addresses that waited for a code
which has ended, and prints how many.

**What Central logs.** At start, with the block: `central: mail through the
mailer on this host`. Later, for a reset code or a notice the mailer did
not take: `central: a mail was not handed to the mailer`. No line holds an
address, a name, a code or which mail it was. A confirmation mail that was
not taken is answered `Busy` to the person and is not logged.

**Limits.** Central's own are in [the
numbers](accounts/email.md#the-numbers): for one account 5 confirmation
mails an hour and 10 a day; for one client address 5 requests for a reset
code an hour on each listener, and 30 an hour for everyone together; for
one account one mailed reset code in 10 minutes and 3 in 24 hours. Only the
last is in the database. The others are in memory, and a restart forgets
them. The mailer has limits of its own for each `limit_key` (Central sends
`account:` and the account's id), for each recipient and for each day. They
are the mailer's configuration and are not set here. The mailer's queue is
in memory: a mail it took is lost when the mailer restarts, and the person
asks again. A try counts also when the mailer did not take the mail. While
the mailer is down, an account that asked three times gets no mailed reset
code for 24 hours; an administrator's code is the way then.

**After a deploy that adds or changes the block**, check:

1. The unit is active and the journal has `central: mail through the mailer
   on this host`.
2. The port in `endpoint` is the one the mailer listens on (`ss -ltn`, the
   mailer's unit), on loopback only.
3. The mailer accepts Central's token. A wrong token or port shows as
   `Busy` to a person who names an address, and as `a mail was not handed
   to the mailer` in the journal for a reset code.
4. With a test account of the operator's own: name an address, confirm it
   with the mailed code, ask for a reset code by mail and see that mail
   arrive. Until the website has its forms, `central-client` asks these
   requests ([the SDK](accounts/email.md#the-sdk)).
5. The links in the two mails open the site's reset page and the account's
   security page.

**The legal texts.** An address is personal data that Central did not store
before. The privacy notice (`legal/privacy.*.md` §§ 3 and 6) names it as
"not available yet", speaks of reset links where Central mails codes, and
knows a reset code's digest only as an administrator's. Bringing those
lines up to date is the owner's review. This runbook does not decide
whether the block may be enabled before that.

## Donations

*Since migration 000032 (18.11.2026); the owner's order: the three
platforms added up in euros, with a bar and a sum. Not deployed yet.*

Central collects what the three donation platforms say and gives the
website totals only (`PublicFunding`, on both listeners, under the
directory's budget): each platform's monthly figure in euro cents with its
supporters, and the sum of what was given once with its count and the day
the count began. No row, no transaction id and no time of a single
donation leaves Central. The bar counts the recurring giving of the three
platforms against the monthly goal; what was given once is a figure of its
own, never part of the bar.

| platform | how Central learns it | what it gives |
| --- | --- | --- |
| Liberapay | `GET https://liberapay.com/AceVik/public.json` every 30 minutes, no key | the week's receipts as a month's (× 52/12) and the patrons' count |
| GitHub Sponsors | GraphQL at `https://api.github.com/graphql` every 30 minutes, with the sponsored account's token | the monthly estimate (US cents, converted at the latest rate each time it is read), the active sponsorships, and the one-time sponsorships and their refunds of the last 30 days (stored once each) |
| Ko-fi | Ko-fi's webhook delivers each payment to `https://central.baylee.app/v1/kofi` | a one-time payment counts to the sum; a membership's payments of the last 31 days make Ko-fi's monthly figure, each payment one supporter |

The euro reference rates come from the European Central Bank's daily feed
(`https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`), fetched
every six hours after a fetch that worked and 30 minutes after one that
failed, when GitHub or
Ko-fi is on. An amount in a currency without a rate is stored without a
euro value and **not counted**; it is converted once a rate comes, if that
is within seven days; the log names its currency's code, never an amount.
Nothing is guessed.

### The `funding` block

```json
"funding": {
  "liberapay": true,
  "github": {"token": "…", "on": true},
  "kofi": {"token": "…", "record": false, "on": true}
}
```

- Without the block Central reads Liberapay and nothing else; GitHub's and
  Ko-fi's figures and the one-time sum are **absent**, never zero, and the
  page names the two platforms as not counted yet.
- `liberapay` (optional, `true` when absent): `false` stops asking Liberapay.
- `github.token`: a token of the sponsored account (20 to 255 visible
  characters). GitHub does not document the scope these fields need; a
  classic token with `read:user` alone answers them (tested 02.12.2026:
  the figure appeared within a minute of the restart). A token without
  the scope gets an answer with errors, which Central treats as no
  answer: the log says `central: GitHub
  Sponsors' figures did not come …` once an hour and the figure stays
  absent. The query asks for no sponsor's name or login
  (`crates/central-funding/src/github.rs`).
- `kofi.token`: the verification token Ko-fi shows at
  `https://ko-fi.com/manage/webhooks` under *Verification token* (8 to 128 visible
  characters). Central keeps only its SHA-256 digest after the start.
- `kofi.record` (optional, `false` when absent): whether a verified payment
  is stored and counted. With `false` every delivery is verified and read
  and nothing is kept, and Ko-fi's figure is not shown: the state for
  Ko-fi's test delivery (below).
- `on` (optional, `true` when absent) in either block: `false` keeps the
  token in the file and switches the platform off. Switched off, GitHub is
  not asked, and `/v1/kofi` answers `404` as if it did not exist.
- A token of another shape, or an unknown key, stops the start
  (`central: invalid configuration`, naming no value); the check mode
  (`--check-accounts-stdin`) refuses it too.

**Where the tokens go.** Into `/etc/baylee-central/central.json` beside the
other secrets (root's, `0600`, opened by systemd as standard input), and
nowhere else: not in the repository, an argument, the environment, a unit
file, a URL or a chat. To change one: edit the file and restart the service.
To withdraw one: delete it at the platform, then remove it here.

**Outbound HTTPS** (port 443) from Central's host must be allowed to
`liberapay.com`, `api.github.com` and `www.ecb.europa.eu`. Central reaches
them through `central-outbound`: public addresses only, no proxy, no
redirect, 15 seconds a request, bounded bodies (64 KiB, 256 KiB, 64 KiB).
A poll that fails leaves the last figure standing until the next restart.

### Ko-fi's webhook

- **Address for Ko-fi's settings** (`https://ko-fi.com/manage/webhooks`,
  *Webhook URL*): `https://central.baylee.app/v1/kofi`. No secret is in the
  address; Ko-fi sends the token in the delivery. The `central.baylee.app`
  site block passes every path to the account listener already; Caddy needs
  no change.
- What the route takes: `POST` with `Content-Type:
  application/x-www-form-urlencoded`, at most 16 KiB (a longer one, up to
  64 KiB, is read, refused and counted as `size`; one past 64 KiB is
  refused with `413` before it is read and is in no count), one field
  `data` holding JSON.
  Central reads the token first and compares it in constant time; only with
  the right one does it read `type`, `amount`, `currency`,
  `is_subscription_payment`, `is_first_subscription_payment` and
  `kofi_transaction_id`. The giver's name, e-mail address, message,
  shipping data and links are never parsed into anything, stored or logged.
  `Tip` (Ko-fi's name for a one-time payment; `Donation`, its older name,
  is read the same) counts once (or as a membership's payment when
  `is_subscription_payment` says so), `Subscription` as a membership's
  payment; `Commission` and `Shop Order` are sales, verified and not
  counted. Every refusal (wrong or missing token, malformed body, unknown
  shape, hostile amount or currency) is the same plain `400`; a delivery
  taken, also one that comes again, is `200`; 30 deliveries a minute from
  one address, then `429`.
- **The format is confirmed in part.** Ko-fi's settings page (read
  02.12.2026) names the form, its `data` field holding JSON, a retry of
  the same `message_id` until a `200`, and the types `Tip`,
  `Subscription`, `Commission` and `Shop Order`; the fields' exact shape
  was taken from descriptions. The first test delivery (*Send single tip
  test*) decides:
  1. Deploy with `"kofi": {"token": "…", "record": false}` and restart.
     The start line says `central: donations: …, Ko-fi (verifying only,
     kofi.record is false)`.
  2. In Ko-fi's webhook settings enter the address above and press *Send
     Test*.
  3. Within a minute the journal says either `central: 1 Ko-fi
     delivery(ies) verified and read, and not recorded (kofi.record is
     false)`: the format fits; or `central: Ko-fi deliveries refused since
     start, by reason: …`: it does not, and the reason (`content type`,
     `form`, `json`, `token`, `shape`, `amount`, `currency`, `size`) says
     where. Neither line within a minute means the delivery never reached
     the service: a body past 64 KiB (`413`), or the `403` below.
     `token` alone means the token in the file is not the one Ko-fi shows.
     A delivery with an `Origin` or `Sec-Fetch-Site` header would be
     refused with `403` before it is read (the account listener's rule)
     and appear in neither line; then report it, do not loosen the rule by
     hand.
  4. When the format fits, set `"record": true` and restart. Ko-fi's test
     delivery is never counted that way, since it arrived while recording
     was off. A test sent while recording is on is stored like a donation
     (its id is Ko-fi's, and a second test with the same id counts once);
     only the migrator's login can take it out again, by its platform and
     the minute it came, before the sweep folds it into the sum.
- **Cancellations.** Whether Ko-fi reports a membership that ends is not
  known. Ko-fi's monthly figure therefore counts the membership payments of
  the last 31 days, each payment one supporter: a supporter who stops drops
  out at most 31 days after their last payment; one whose payments are
  fewer than 31 days apart (February) counts twice for up to three days.

### What is stored, and for how long

Migration 000032 adds `central_identity.donations`: platform, kind (given
once, a membership's payment, a refund), the amount in hundredths of its
currency, the currency, the amount in euro cents at the rate held when it
came (or none), when it came by Central's clock, and a SHA-256 digest of
the platform's transaction id, unique per platform, so that a delivery
that comes twice is kept once. Nothing about the giver. Rows are kept 40
days, longer than Ko-fi's window (31 days) and the window of GitHub's
activities that is read again (30 days), so that a swept row never comes
back as a new one. The daily sweep (`--sweep-stdin`) then adds what was
given once and what went back to `central_identity.donation_sums` (one
sum and one count per platform and kind) and deletes the rows; a
membership's payment past its window and a row that never got a rate are
deleted without a trace. `central_identity.donation_count` holds the day
the count began (the day the migration ran). The runtime may add a row,
set a row's euro value once, and read; it cannot change an amount, delete
a row or write a sum (`ops/grants.sql`, checked at every start).

### What Central logs

At the start: `central: donations: Liberapay, GitHub Sponsors, Ko-fi` (the
sources that are on). Then, each at most once an hour: that Liberapay's,
GitHub's figures or the ECB's rates did not come, that the store did not
answer, the currencies of donations waiting for a rate with their number of
rows, and Ko-fi's refusals by reason since the start. At once, when they
change: the number of Ko-fi payments recorded, verified while `record` is
off, or verified as sales. No line holds a token, an amount, a name, an id
or a body. The sweep prints how many donations it folded and deleted.

**The legal texts.** The website's privacy page says, in its part on
donations, what Central collects and keeps of a payment and for how long
(German and English; the nine other languages carry the English until a
translation follows). The binding privacy policy (`legal/privacy.*.md`)
says the same in § 3 and § 7 since its version 2026-11-18 (the owner's
decision of 18.11.2026; [legal texts](../legal/README.md)); like every
version it awaits the owner's full review before it is published.

**Figures one can diff.** The public sum changes when a donation is
counted, at most a minute later, so whoever watches `/funding.json` can
tell the amount of a single donation that came alone. It names nobody and
no time finer than the minute the site read it; hiding it would need the
figures to be published in steps, which is the owner's call.

## Supervision

Keep the configuration root-owned `0600` and let the supervisor open it, so the
service identity never reads the file itself:

```ini
[Service]
User=central
ReadWritePaths=/opt/baylee-central/state/chat-media
ExecStart=/opt/baylee-central/bin/central-service --accounts-stdin
StandardInput=file:/etc/baylee-central/central.json
Restart=on-failure
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
CapabilityBoundingSet=
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
MemoryDenyWriteExecute=yes
SystemCallFilter=@system-service
```

`LimitNOFILE=4096` belongs in it too: both listeners' push sockets, the game
relays and the connections can pass systemd's default of 1,024 together
([the push socket](#the-push-socket)). Whether the deployed unit sets it was
not read.

### Logs and how long they stay

The privacy notice (`legal/privacy.*.md` § 7 and the site's "Hosting")
promises: no access log, and server logs deleted after 14 days at the
latest. Three settings on the host carry that promise; none is in this
repository, so check them after every change to the host:

- Caddy has no `log` directive for these sites (the default writes no
  access log).
- journald is capped, `/etc/systemd/journald.conf.d/baylee.conf`:

  ```ini
  [Journal]
  MaxRetentionSec=14day
  ```

- Where journald forwards to rsyslog (`ForwardToSyslog=yes`, Ubuntu's
  default), the same messages are written again to `/var/log/syslog`, and
  the distribution's `/etc/logrotate.d/rsyslog` keeps four weekly files:
  about five weeks. Cap it to match, in that file:

  ```
  daily
  rotate 13
  maxage 14
  ```

  (in place of `weekly` and `rotate 4`; the same for
  `/etc/logrotate.d/fail2ban` if it is installed, whose log holds the
  addresses it banned). Turning forwarding off instead also works, but
  check first that nothing reads `/var/log/auth.log` (an older fail2ban
  does).

Read on 11 November 2026 (read-only, by the owner's leave): the live host
has the journald cap and no access log, and still the weekly `rotate 4` for
syslog and fail2ban. Until that is changed, "14 days" is not true of
`/var/log/syslog*`.

## The server-rendered website (`central-web`)

*Added 10.11.2026, not deployed* ([proposal](decisions/frontend-rewrite.md)).
Until the owner switches Caddy over, `baylee.app` keeps serving the static
build of `web/` already on the server; nothing here changes production by
being merged. Since 12.11.2026 that React build is gone from this
repository, and Central's package brings this site
([below](#updates-from-signed-packages)).

- **Once, by the owner** (in this order): write `/etc/baylee-app/web.json`
  (below; root's, `0600`), install `ops/baylee-app-web.service` as
  `/etc/systemd/system/baylee-app-web.service`, run the hook (or put the
  first build in place by hand), `systemctl daemon-reload`, `systemctl
  enable --now baylee-app-web`, check `curl -fsS -H 'Host: baylee.app'
  http://127.0.0.1:28794/robots.txt`, then switch Caddy (below). The unit
  runs the binary as a dynamic user with a strict sandbox
  (`ProtectSystem=strict`, no capabilities, `NoExecPaths=/` but for the
  binary and the system's libraries, `@system-service` system calls); it was
  written without a systemd at hand and is checked by that first start.

- **Build** (as the build user, beside `central-service`):
  `cargo build --release --locked -p central-web-server` and, with
  `BAYLEE_SRC=/opt/baylee/src` for the screenshots and the fallback card
  status, `cargo xtask site`
  ([xtask](operations/xtask.md#the-sites-assets-site)); it reads the
  locked graph offline, so on a machine that has not built the whole
  workspace `cargo fetch --locked` comes first. Stage
  `target/release/central-web` and `target/site/`.
- **Run** as an unprivileged user of its own (no database, no secret, no
  write access anywhere but the optional file for the count of page views,
  below), `central-web --config-stdin` with
  `StandardInput=file:/etc/baylee-app/web.json`:

  ```json
  {"listen": "127.0.0.1:28794", "origin": "https://baylee.app",
   "site": "/opt/baylee-app/site", "central": "127.0.0.1:28791",
   "github": true, "fallback": "/opt/baylee-app/site/fallback"}
  ```

  `verification` may carry a search console's verification value (never
  committed). The process asks `api.github.com` and
  `raw.githubusercontent.com` (Baylee's repository only, every ten minutes)
  and Central's browser listener on loopback (every minute): outbound HTTPS
  to GitHub must be allowed. It logs nothing about requests. The
  release list comes 20 releases a page: the newest page every ten minutes,
  every page hourly for the download page's counts (at most 200 releases).
  A round asks the API four times, 24 times an hour, and the older pages
  add one request an hour for each 20 releases, within the 60 an hour
  GitHub allows an address without a token. The counts show once every
  page was read and stay as they were when a page fails.

  **What the download page offers** follows the newest release by itself,
  within ten minutes and without a deploy. Android's test version
  (`Baylee-<version>-android-arm64-test.apk`) is shown once the release has
  the package with its `.sha256` and `.sig`, and nothing on the site speaks
  of Android before: the button on an Android device, the card with the
  steps, the line on the start page, the answer in the FAQ, the features
  page, the title and the structured data all hang on that file
  (`download::android`). While a later release has no package of its own,
  the newest one before it stays on offer under its version, with the word
  that the new one follows, as long as its servers would still take it: the
  process reads `PROTOCOL_VERSION` and `VIEW_VERSION` in Baylee's source at
  both tags (`fetch::protocol`) and compares them. Where they differ, or
  cannot be read, the page says only that the new one is on its way. Intel Macs are offered no file since 0.4.4; their
  visitors are led to `LAST_INTEL_MAC` (`central_web::data`), and the
  download counts keep them.

  **Baylee in the browser** (`https://gateway.baylee.app/play/`) is offered
  only with

  ```json
  "browser": true
  ```

  in `/etc/baylee-app/web.json`, absent or `false` by default: the button on
  the start page and the account's overview, the section *In the browser* of
  the download page, the question in the FAQ, the sentence on the features
  page and the structured data. Turn it on once a player can sign in there,
  which is the last step of [the browser's sign-in at a
  gateway](#the-browsers-sign-in-at-a-gateway): deploy this build first, then
  add the key and `systemctl restart baylee-app-web`. Before an older binary runs again, take the key out: a
  build from before it refuses a document with a field it does not know. The
  words are `br-*`, `reach-browser` and `faq-browser-*` in `locales/`.

  The donation page's bar and `/funding.json` show what Baylee Central
  says of the donations (`PublicFunding`, asked with the directory every
  minute; [donations](#donations)): each platform's monthly figure and
  the sum of what was given once, all in euros. This process asks no
  donation platform any more and needs no outbound HTTPS for them. A
  Central from before the figures, or one that does not answer, leaves
  the figures the site holds standing (at the start the fallback's
  `funding.json`, or none); with none the page shows the goal without a
  bar. **The `funding` setting is gone (18.11.2026)**: the file is read
  with unknown fields refused, so a `web.json` that still says
  `"funding": …` stops the start (`central-web: the settings are malformed`).
  Take the key out of `/etc/baylee-app/web.json` before the first deploy
  of this build.

  The systemd service for `https://baylee.app` keeps the public page-view
  counter in its managed state directory (`views.json`). The optional
  `views` configuration key may name a different file in a directory
  owned by the service (`StateDirectory=baylee-app`, or
  `ReadWritePaths=` under `ProtectSystem=strict`). The site counts
  how often a browser opens one of its pages and shows the number in the
  global status strip, and the privacy notice gains its section on it. The
  file is the one thing the process ever writes: the number and the day
  the count began, rewritten at most once a minute by a rename beside it,
  and once more at shutdown. Nothing about a request is kept, no address,
  no cookie, not even which page it was
  (`crates/central-web-server/src/views.rs`). Outside the managed baylee.app
  service, the counter is enabled only with an explicit file path. A
  file that is malformed, too large or cannot be written stops the start
  with a line that says so; it is never overwritten.
- **Caddy**: `/api/*` stays as it is (Central's browser listener);
  `/site/impressum*` and, new, `/site/contact` go to the feedback service
  (which needs `https://baylee.app` in `FEEDBACK_CONTACT_ORIGINS`);
  everything else to `central-web`, with `encode zstd gzip`. The `Cookie`
  header is removed on both ways that are not Central's: the session
  cookie is `__Host-central` with `Path=/`, so the browser sends it with
  every request to the site, and neither `central-web` nor the feedback
  service has any use for it. `/api/*` keeps the body bound it has
  [above](#the-browser-listener):

  ```caddyfile
  baylee.app {
  	@feedback path /site/impressum /site/impressum/* /site/contact
  	handle @feedback {
  		request_body {
  			max_size 32KiB
  		}
  		reverse_proxy <feedback service> {
  			header_up -Cookie
  		}
  	}
  	@picture_upload path /api/v1/picture /api/v1/groups/*/picture
  	handle @picture_upload {
  		request_body {
  			max_size 9MiB
  		}
  		reverse_proxy 127.0.0.1:28791
  	}
  	handle /api/* {
  		request_body {
  			max_size 64KiB
  		}
  		reverse_proxy 127.0.0.1:28791
  	}
  	handle {
  		reverse_proxy 127.0.0.1:28794 {
  			header_up -Cookie
  		}
  	}
  	encode zstd gzip
  }
  ```

  The security headers (CSP, Permissions-Policy, COOP, CORP, HSTS) come from
  `central-web` itself, on every answer it gives; Caddy adds none to those.
  HSTS is sent without `includeSubDomains`: whether every name under
  `baylee.app` is served over HTTPS for good is the owner's to say.
- **The BIMI mark**: `central-web` answers `/bimi/baylee.svg` itself (the
  catch-all handle above passes it), `image/svg+xml`, 200, the approved
  bytes, revalidated by its entity tag; every page's footer shows the same
  file. The DNS record `default._bimi.baylee.app` (`v=BIMI1;
  l=https://baylee.app/bimi/baylee.svg;`) belongs only after this site
  is live: the old `web/` build has no such file, and its `file_server`
  answers an unknown path with the app's HTML. DMARC must stay at
  `quarantine` or `reject`. A mark certificate (Gmail's CMC) asks that the
  mark was public on the domain for a year, from the day it first shows.
- **The administration is `central-web`'s** since 12.11.2026, under the
  account area: `/{lang}/account/admin/overview`, `/users` (and one
  account's `/users/<id in hex>`), `/gateways`, `/audit`, `/legacy` and
  the reset code's `/{lang}/account/admin` ([frontend
  rewrite](decisions/website-moderation.md) §25). It needs no Caddy handle
  of its own: the catch-all passes it, with `central-web`'s headers. The
  feedback's triage is `/{lang}/account/admin/feedback`, and the old
  build's `/admin…` addresses redirect to these pages (`central-web`,
  302), so no `handle /admin*` for the old build is needed.

## The session tokens release

Migration 000024 and the token model go out together with a gateway and a client that speak them;
older ones are refused (`426`), and no compatibility path exists. The same deploy applies the
website release's migrations 000023, 000025 and 000026 ([registration](#registration),
[what gateways report](#what-gateways-report-migration-000025), [mail](#mail)) and the
profile pictures' 000027 ([below](#profile-pictures)), whose own conditions are in those
sections. The owner's order, as in Baylee
`baylee:docs/central-login.md` §"Deploying this":

1. **`central.json`, before step 3.** Generate `token_keys` (`--generate-secrets` holds one, or
   `--generate-token-key`'s `seed`) and add it, with `official_address`
   ([the official gateway](#the-official-gateway)). `token_keys` is required: this revision refuses
   to start without it. `official_address` is optional, and without it the official gateway hears
   of revocations by its public name or by catch-up.
2. **The client release.** Publish it first, so that the updater finds it. Installed clients go on
   working until step 3. A client already updated cannot sign in until then: the old Central answers
   a bearer it cannot read. Keep this gap short.
3. **Central and the gateway, together.** A gateway deploy then installed the Central revision it
   links (`ops/deploy-hook`, until 28.12.2026), so one deploy did both. The hook first asks whether the
   grants' login reaches the database and whether the new build accepts the configuration
   (`--check-accounts-stdin`), and refuses the deploy while Central still runs. It then stops the
   service, runs `--migrate-stdin` and `ops/grants.sql`, and starts it; started before the grants,
   the service refuses to run. The migration drops `gateway_tickets` and `gateway_leases` and ends
   every native session, so every client signs in again; browser sessions stay. Do not get past the
   check by hand: after the migration the new binary would not start, and neither would the previous
   one, whose startup check needs the tables the migration drops.
4. **Clients update themselves.** The updater goes to GitHub Releases and needs no sign-in.

A client from before this release drops a refusal's body, so after step 3 it shows its own generic
sign-in failure until the updater has replaced it.

### Before the deploy: a dump

Two of this release's migrations cannot be undone, and there are no down migrations:
- 000023 drops `beta_keys` and the accounts' link to a key;
- 000024 drops `gateway_tickets` and `gateway_leases` and deletes every native session.

After 000024 the previous binary does not start (its startup check needs the tables 000024 drops).
000025 to 000027 only add. So the way back from this deploy is a restore. Right before step 3,
take a dump as the database's owner, the way the hook reaches it, into a file only root can read:

```sh
umask 077
docker exec baylee-postgres-1 pg_dump -w -U central_migrator -Fc baylee_central \
  > /root/baylee_central-before-000023.dump
docker exec -i baylee-postgres-1 pg_restore -l < /root/baylee_central-before-000023.dump | head
```

The dump holds the credential table. Together with the OPAQUE setup that is credential material
([secrets](#secrets)): keep it no longer than the deploy needs it.

A failure after the migration has started makes the hook start the previous binary and say that
the way back is this dump. **The way back:**
1. Stop Central.
2. Restore the dump into an empty `baylee_central` (`pg_restore --clean --if-exists`, as the
   owner).
3. Put `central-service.previous` back as `central-service`, and the previous `ops/grants.sql`.
4. Start it.

Rehearse the conversion and rollback on an isolated copy first.

## Profile pictures

What is built is in [profile pictures](accounts/profile-pictures.md); the
owner's decisions of 12.11.2026 are in the
[proposal](decisions/profile-picture.md) (§0 and §0.8). A fresh
`central-picture-worker` converts each upload in its
own sandboxed unit; for an animation it starts ffmpeg inside that unit.

**Once, before the first deploy with pictures** (the owner's steps; read
on the server on 12.11.2026, where neither package was installed):
1. **nasm** was for compiling the worker on the server. Since 28.12.2026 CI
   compiles it, and the server needs none.
2. **ffmpeg** for animations: `apt-get install --no-install-recommends
   ffmpeg` (`7:8.0.1-3ubuntu2`, component universe; `apt-get -s` listed 90
   new packages). It links `libaom-av1` (`libaom3` 3.13.1, installed
   already). Without it every animation is kept as its still.
3. **Ubuntu Pro** (owner, 12.11.2026): attach the server (`pro attach`),
   so that universe, ffmpeg and its libraries among it, gets security
   updates (`esm-apps`); `pro status` must list `esm-apps` as enabled.
   They then come with the server's other updates.
4. **Caddy** must let an upload through: the `/api/*` block bounds bodies
   to 64 KiB, so every picture larger than that would get 413. Add the
   `handle /api/v1/picture` block with `max_size 9MiB` before it, as both
   snippets above show (the route itself refuses more than 8 MiB, and
   1 MiB for SVG and ICO, from `Content-Length` before reading).
5. **The worker's units** (enabled on baylee.app on 30.11.2026):
   copy `ops/central-picture.socket` and
   `ops/central-picture@.service` to `/etc/systemd/system/`, run
   `systemctl daemon-reload` and `systemctl enable --now
   central-picture.socket`, and give the service
   `"pictures": {"socket": "/run/baylee-central/picture.sock"}`. Without
   it uploads answer `Unavailable` and stored pictures are still served.

**After every deploy, and after every ffmpeg update:**
- `/opt/baylee-central/bin/central-picture-worker --ffmpeg /usr/bin/ffmpeg
  --probe` prints `animations: ffmpeg with libaom-av1 found` and exits 0.
  It names the encoder it found: a line that names `libsvtav1` (ffmpeg's
  other AV1 encoder, which the worker falls back to) means `libaom-av1` is
  gone, and in this unit `libsvtav1` is killed by the system-call filter
  ([profile pictures](accounts/profile-pictures.md#animations)), so
  animations would be kept as stills: restore `libaom-av1` rather than the
  unit.
- With a test account, upload an animated GIF on the profile page. It
  must play there, and `curl -sI
  https://baylee.app/api/v1/pictures/<its key>.sequence.avif` must answer
  `200` with `image/avif`; then remove the picture. This is the only check
  of ffmpeg inside the unit's sandbox (its system-call filter,
  `MemoryDenyWriteExecute`, 32 tasks, 512 MiB, 25 s), which could not be
  tested before deploy.
- The service's journal must hold no line `central: an animation was
  kept as its still (…)`. `no_encoder` means ffmpeg or an AV1 encoder
  for the animation (`libaom-av1`; for an opaque one also `libsvtav1`) is
  missing or did not answer in time; `failed` that ffmpeg failed or was
  ended: look at `journalctl -u 'central-picture@*'` for a kill by the
  system-call filter (`SIGSYS`) or by the memory limit. Pictures still
  work then, as stills; change the unit only with a review.

## Updates from signed packages

[The release workflow](../.github/workflows/release.yml) builds and signs
one package per release tag. It contains `central-service`, `central-web`,
`central-picture-worker`, `central-deploy`, `ops/grants.sql`,
`ops/no-rights.sql` and the website files. The server installs binaries.
The [systemd timer](../ops/baylee-central-update.timer) schedules a run
one minute after boot and ten minutes after each run ends, with up to
30 seconds of random delay. Automatic updates use the settings below.

For [staging pushes](operations/staging.md) the operator supplies a signed
folder. A quick build is accepted only from a folder on staging and may go
back as far as the applied migrations allow. On a machine with
`DEPLOYMENT=staging` in the installer's own settings, installations skip
the ranked wait, database rehearsal and dump. The signature, manifest,
files and health checks still apply.

**Installation order for a release on live**

1. The installer asks GitHub for the newest release with a package. It
   skips prereleases. Even a manual install requires a commit that
   contains the installed revision. Version numbers and dates do not
   establish ancestry.
2. It verifies the manifest signature against `/etc/baylee-central/release-keys`
   before parsing the manifest. It checks the payload hash before unpacking,
   then each path, size and hash. It rejects an incompatible processor
   or a package that requires a newer glibc.
3. While Central runs, the candidate installer runs `central-deploy check`
   on settings, directories, keys, database access, GitHub and, where
   applicable, [the gateway consent route](#the-browsers-sign-in-at-a-gateway).
   The candidate service checks `/etc/baylee-central/central.json` with
   `--check-accounts-stdin`. The installer checks the grants for plain
   SQL, database login, dump space and mailer availability.
4. The installer waits for ranked matches, gateway deployments and backups.
   After half an hour of matches it asks Central to [pause pairing](gateways/ranked.md#while-an-update-waits).
   After three hours it allows pairing for the rest of the day and
   alerts the operator. It never interrupts a match.
5. With both locks held, the installer tries the candidate on a fresh
   copy while the old service keeps running. It discards the copy,
   pauses pairing and checks for matches again. If a match has started,
   the next attempt needs a fresh copy.
6. It saves the installed files under `/opt/baylee-central/before`, stops
   Central and creates a separate recovery dump. It reads the entire dump
   before replacing the programs, migrating and granting access. It starts
   Central and waits for `/health/release` to name the new commit. Then it
   updates the website and checks its response.

**The database rehearsal**

Approval of the `central-release` signing environment gates the release.
After the checks above, the server applies the signed migrations
automatically. See [the release gate](history/implementation-plan.md#live-migrations).

Before the copy starts, the state filesystem must have four times
`pg_database_size` plus 1 GiB free for the archive, database, WAL and rewrites.
A schema change can still need more space. The updater
uses one low-priority `pg_dump` with a five-second lock wait, then a separate
PostgreSQL 18 cluster with a random database name in a private systemd network.
The private cluster never connects to the live cluster. It creates only
the `central_…` roles present on the server, with fresh credentials.
A grant to a missing role fails here. The unit runs at nice 19, idle I/O
priority and at most one CPU, with parallel queries and index builds disabled.
Reading a snapshot still uses live database I/O. Allow for that in capacity tests.

The service migrates the restored data. The installer applies the package's
grants, runs `--check-database` with both store roles read-only and compares
the count of every pre-existing user table with the restored snapshot.
Only the migration ledger and tables explicitly listed in
`central_migration::row_changes` for migrations just applied may change counts.
An undeclared missing table also fails this check. When `back_to` names the installed
commit, it applies the package's revocations and the installed grants and runs
the installed service's check too.

The archive and cluster stay under the root-only state directory. Only the
isolated unit gets the dump on stdin and a writable mount of its working
directory. After failure or success both are removed before any live step.
After interruption the next run stops the unit and removes both before looking
for a release, even with updates switched off. To clear an interrupted run
immediately, run `central-deploy run`. A failed or interrupted rehearsal leaves
the live database and service alone. The installer attempts one alert
and waits for a new commit or `central-deploy retry`. A manual install
explicitly retries.

A start fails if systemd stops trying. After 30 seconds a dead process
or a response with the wrong commit also fails the check. A running
process that has yet to answer gets up to 15 minutes.

After interruption or reboot the next run first stops any remaining
migration unit (`baylee-central-step`) and its database sessions named
`central-deploy`. It leaves other sessions of that login alone. If Central
restarted in the meantime, the installer waits for ranked matches before
stopping it again.

**Failure notices**

The installer tries mail and the [separate private Telegram channel](operations/telegram.md#failure-notices-while-central-is-down)
independently. Only the subject goes to the channel. The installer checks
the channel and posting rights before each send and logs delivery failures.
Run `central-deploy alert test` after changing either destination.

The next scheduled run retries early failures such as invalid settings,
directory ownership or a bad signature. The third consecutive failure
triggers one alert, “Central's updates are stuck”. For a transient outage
such as GitHub being unreachable the threshold is one day. An interrupted
installation that cannot finish triggers an immediate alert. Without
`MAIL_TO` automatic installation stops. Manual `install` remains available.

**The gateway.** Baylee's release waits until the live Central has the revision
it links (`https://central.baylee.app/health/release`), so Central is updated
first. The deploy hook on the server (`ops/10-central`) checks the same in every
gateway deploy: when Central does not have the revision yet, it starts the
update and answers "not ready" (75), and the gateway's next run asks again. Where
it starts none, because the updates are off or `MAIL_TO` is missing, it says so and
names the command for it. The hook installs nothing.

**The switch.** `AUTO_UPDATE=off` in `/etc/baylee-central/deploy-hook.env` turns
it off, from the next run on; `on` or no such line is on. Anything else counts
as off, with an error in the log.

**By hand**, as root, with `/opt/baylee-central/bin/central-deploy`:

| Command | Does |
| --- | --- |
| `status` | what is installed, what answers, what it waits for, what failed, which dumps there are |
| `list <tag>` | checks a release's package and lists every file in it |
| `install <tag>` | installs this release now, with the same checks and the same waiting; also with the switch off |
| `install --from <folder>` | the same with a package's three files from a folder, when GitHub cannot be reached |
| `alert test` | sends a test to the operator and the linked private channel |
| `alert backup`, `alert mailer` | the infrastructure units' fixed failure notices |
| `retry` | lets the next run try a release again that failed |
| `restore <dump>` | puts a dump and the release that made it back |
| `check`, `check github` | whether a run of this program would get as far as looking at a release; changes nothing |
| `check-cpu` | whether this processor runs the programs |

The log is `journalctl -u baylee-central-update`. Should a new installer not run
after all, the one before it is `/opt/baylee-central/before/central-deploy`: copy it
to `/opt/baylee-central/bin` and call it by hand.

### The way back

A release is tried in CI before it is signed: it migrates the database of the
release before it, and then that release has to run on the result, with the rights
it gets on the server, and refuse its players nothing it did not refuse them
before. The database is filled through that release's own service and synthetic
players. Its store tests run from its verified commit on the migrated database
under the old grants, without reapplying old migrations. A failed test prevents
a rollback claim. For the first signed package CI builds the previous tagged
service from source and makes no rollback claim. The first line of the build
job's summary says how that went.

- **Way back: yes.** When the new Central does not start, the old one is put back
  with its own rights, and the operator gets a mail. The database keeps the new
  migrations.
- **No way back.** A migration took something away that the old release needs,
  or is named in `central_migration::ONE_WAY`, or there is no verified rollback target.
  A supplied predecessor package that fails verification stops the build. When such a release does not start after its migrations, **Central
  stands still**, the operator gets a mail, and a person decides
  ([below](#when-central-stands-still)). It is installed by itself all the same
  (decided 28.12.2026): whoever approves the signature has read the line.

A migration that fails changes nothing, so the old release is always put back
then. A website that does not start is put back alone; Central stays on the new
release. A release that failed is not tried again before `retry` or a newer one.
When it had migrated and was taken back, the next one has to contain its
migrations: Central migrates no database that has one it does not know, and the
old release runs on.

### When Central stands still

The mail says "Central stands still". Nobody can sign in, and no ranked match is
made. Gateways and running games go on. `central-deploy status` says why, and
`journalctl -u baylee-central` what the service said.

- **A corrected release.** Usually best: nothing is lost. It has to bring the
  migrations of the one that failed along, or the database refuses it. Tag it,
  approve it; the next run installs it, or `central-deploy install <tag>` at
  once.
- **The dump.** `central-deploy status` names it and says "for `restore`"; it
  was taken after Central was stopped, so nothing is missing from it.
  `central-deploy restore <dump>` puts it back with the release that made it,
  and does the step after a restore ([below](#after-a-restore)). What is in the
  database at that moment is dumped first (`instead-….dump`).

### The dumps

One is taken for each update, in `/var/lib/baylee-central-deploy/dumps`, for root
alone. It counts only once `pg_restore` has read all of it: with one that does not
read nothing is migrated, and the old Central starts again. It is removed after seven
days; while Central stands still none is removed.
Each is named after the release whose tables it has. When a second release fails
while Central stands still, its dump has the tables of the first one that failed:
`restore` refuses it, because the release that is kept cannot run on them, and takes
the one before.
They hold the credential table; together with the OPAQUE setup that is credential
material ([secrets](#secrets)). They are no backup.

### Settings

All are optional, in `/etc/baylee-central/deploy-hook.env` (root's, not writable
by others). A line that is not understood stops the updates.

| Setting | Default |
| --- | --- |
| `AUTO_UPDATE` | `on` |
| `DEPLOYMENT` | absent, which is live; `staging` is the only word ([running staging](#running-staging)) |
| `MAIL_TO`, `MAILER`, `MAILER_TOKEN` | set `MAIL_TO` for automatic updates. The local mailer defaults to `127.0.0.1:28795` and reads its token from `/etc/baylee-central/deploy-mailer.token` |
| `RELEASE_KEYS` | `/etc/baylee-central/release-keys` |
| `CENTRAL_ROOT`, `UNIT`, `LISTEN`, `BROWSER_LISTEN` | `/opt/baylee-central`, `baylee-central`, `127.0.0.1:28790`, `127.0.0.1:28791` |
| `WEB_BIN`, `SITE_ROOT`, `WEB_UNIT`, `WEB_LISTEN` | `/opt/baylee-app/bin`, `/opt/baylee-app/site`, `baylee-app-web`, `127.0.0.1:28794` |
| `CONFIG`, `MIGRATE_CONFIG` | `/etc/baylee-central/central.json`, `migrate.json` beside it |
| `DB_CONTAINER`, `DB_GRANTOR`, `DB_NAME` | `baylee-postgres-1`, `central_migrator`, `baylee_central` |
| `BAYLEE_SRC`, `BUILD_USER` | `/opt/baylee/src`, `deploy`: the gateway's sources, which name the revision it links, and whose they are |
| `GATEWAY_LOCK`, `GATEWAY_RECORD`, `BACKUP_LOCK` | what a gateway deploy and a backup hold |
| `UPDATE_STATE` | `/var/lib/baylee-central-deploy` |
| `RELEASES`, `DOWNLOADS` | this repository's releases on GitHub |

`TARGET_CPU`, `PGO`, `PGO_MINUTES`, `PROFILE_WAIT_MINUTES` and `PROFILES` were
about compiling and are passed over.

### The first installation

For a first [staging push](operations/staging.md#before-the-first-push),
prepare the settings and database there. The push installs the units.

Run this checklist once as root in Bash on the server. Stop at a failed
check. Start in a trusted, reviewed checkout of the chosen release for
`ops/`, with the public key independently confirmed by the owner. The
database, unit for Central, service credentials and mail relay come from
host provisioning. Keep an existing server's secrets and deployed revision.

- [ ] **Check the host and reserve the window.** Keep the old deploy hook
  idle and the updater timer off until the last step. Verify a recent
  recoverable backup. On a new host follow [provisioning](#provisioning-once-as-a-database-superuser)
  first, including verified TLS, the three separate logins and the local
  socket rule for the migrator. Confirm that the two configuration documents
  name the same database as the updater.

  ```sh
  set -euo pipefail
  umask 077
  OPS=$PWD/ops
  read -r -p 'Release tag (including v) ' TAG
  [[ $TAG =~ ^v[0-9][0-9A-Za-z.-]*$ ]]
  if systemctl is-active --quiet baylee-central-update.timer; then
    systemctl stop baylee-central-update.timer
  fi
  if systemctl is-active --quiet baylee-central-update.service; then
    echo "Wait for the current update to finish."
    exit 1
  fi
  systemctl is-active docker
  systemctl is-active baylee-mailer
  systemctl cat baylee-central.service >/dev/null
  id central
  docker exec baylee-postgres-1 nice -n 19 ionice -c 3 pg_dump --version
  docker exec baylee-postgres-1 psql -X -w -U central_migrator -d baylee_central -Atc \
    "SELECT current_database(), current_user, current_setting('server_version_num'), pg_database_size(current_database())"
  ```

- [ ] **Prepare the private cluster tools.** Install PostgreSQL 18 tools
  locally without creating a host cluster. The live server stays in Docker.
  The rehearsal account must have no other jobs, login or extra groups.

  ```sh
  apt-get install postgresql-common util-linux openssl jq curl ca-certificates ffmpeg
  grep -qx 'create_main_cluster = false' /etc/postgresql-common/createcluster.conf ||
    printf '\ncreate_main_cluster = false\n' >> /etc/postgresql-common/createcluster.conf
  apt-get install postgresql-18
  /usr/lib/postgresql/18/bin/pg_ctl --version
  id central-rehearsal >/dev/null 2>&1 ||
    useradd --system --no-create-home --shell /usr/sbin/nologin central-rehearsal
  id central-rehearsal
  ```

- [ ] **Prepare root's paths.** Inspect existing files first. Move old build
  trees out of these roots. Refuse links or untrusted binaries. Reconcile
  ownership with the host playbook. Allow four database sizes plus 1 GiB
  free on the state filesystem and space for the programs under `/opt`.

  ```sh
  install -d -m 0755 /opt/baylee-central/{bin,state,staged} /opt/baylee-app/bin
  install -d -m 0700 /etc/baylee-central /var/lib/baylee-central-deploy
  chown root:root /opt/baylee-central /opt/baylee-central/state /opt/baylee-app
  chown -R root:root /opt/baylee-central/{bin,staged} /opt/baylee-app/bin
  chmod go-w /opt/baylee-central /opt/baylee-central/state /opt/baylee-app
  chmod -R go-w /opt/baylee-central/{bin,staged} /opt/baylee-app/bin
  install -d -m 0700 -o central -g central /opt/baylee-central/state/chat-media
  df -B1 /var/lib/baylee-central-deploy /opt /opt/baylee-central/state/chat-media
  cd /etc/baylee-central
  for f in central.json migrate.json /etc/baylee-app/web.json; do
    test -s "$f"
    chown root:root "$f"
    chmod 0600 "$f"
  done
  if test -e /opt/baylee-central/bin/central-service; then
    grep -Eq '^[0-9a-f]{40}$' /opt/baylee-central/state/deployed
    test -s /opt/baylee-central/staged/grants.sql
  fi
  ```

- [ ] **Set the operator address and mail credential.** Register a dedicated sender
  credential with the local mailer and install its matching file from
  private provisioning. In the editor set `AUTO_UPDATE=off` and one
  `MAIL_TO=` line with the operator's address. Set `MAILER=` only for a
  different loopback endpoint. Set `BUILD_USER=` to the owner of the gateway's
  sources unless that is `deploy`: with a wrong one the hook of every gateway
  deploy fails. Keep this file and the credential off git.

  ```sh
  read -r -p "Path to provisioned sender credential " CREDENTIAL
  install -m 0600 -o root -g root "$CREDENTIAL" deploy-mailer.token
  stat -c 'BUILD_USER=%U' /opt/baylee/src
  touch deploy-hook.env
  chmod 0600 deploy-hook.env
  editor deploy-hook.env
  grep -qx 'AUTO_UPDATE=off' deploy-hook.env
  grep -q '^MAIL_TO=.' deploy-hook.env
  ```

  When the owner links a private channel, give the bot permission to post,
  provision `telegram.token` in `central.json` and copy the linked channel's
  negative decimal ID from the administrator settings. Run these commands
  then and on relinking. On unlink run `rm -f /etc/baylee-central/telegram-channel`
  as well. This independent copy works during database and service outages.

  ```sh
  read -rs -p 'Linked channel ID ' channel
  [[ $channel =~ ^-[1-9][0-9]*$ ]]
  printf '%s\n' "$channel" > telegram-channel.new
  chmod 0600 telegram-channel.new
  mv -f telegram-channel.new telegram-channel
  unset channel
  ```

- [ ] **Verify the bootstrap installer before executing it.** Compare
  `KEY` with the public half supplied separately. Expect
  `Signature Verified Successfully` and `central-deploy: OK`. The signed
  manifest must name the requested tag and exactly one installer.

  ```sh
  KEY='MsvENa819FIZQHI5qCLGrIdGyT38dIsoDSVCsB6Lqj4='
  grep -Fxq "$KEY" "$OPS/central-release-keys"
  printf '%s\n' "$KEY" > release-keys
  chmod 0644 release-keys
  DIR=$(mktemp -d)
  cd "$DIR"
  NAME=baylee-central-${TAG#v}-x86_64-unknown-linux-gnu
  for f in "$NAME.manifest.json" "$NAME.manifest.json.sig" "$NAME.payload.gz" central-deploy; do
    curl -fsSL --proto '=https' --max-time 600 -o "$f" \
      "https://github.com/AceVik/baylee-central/releases/download/$TAG/$f"
  done
  printf -- '-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA%s\n-----END PUBLIC KEY-----\n' "$KEY" > key.pem
  base64 -d "$NAME.manifest.json.sig" > sig.bin
  openssl pkeyutl -verify -pubin -inkey key.pem -rawin -in "$NAME.manifest.json" -sigfile sig.bin
  hash=$(jq -er --arg tag "$TAG" 'select(.tag == $tag) | [.files[] | select(.path == "central-deploy" and .run)] | select(length == 1) | .[0].sha256 | select(test("^[a-f0-9]{64}$"))' "$NAME.manifest.json")
  printf '%s  central-deploy\n' "$hash" | sha256sum --check --strict
  DEPLOY=/opt/baylee-central/bin/central-deploy
  install -o root -g root -m 0755 central-deploy "$DEPLOY"
  ```

- [ ] **Install the units and check both alert destinations.** Verify that
  the mail arrives and, when linked, that the channel gets the subject.
  The infrastructure playbook installs `baylee-operator-alert@.service` and
  the backup and mailer failure hooks. Check them after provisioning.

  ```sh
  install -m 0644 "$OPS"/baylee-central-update.{service,timer} "$OPS"/baylee-app-web.service \
    "$OPS"/central-picture.socket "$OPS"/central-picture@.service /etc/systemd/system/
  systemctl daemon-reload
  systemctl cat baylee-operator-alert@backup.service >/dev/null
  systemctl show -p OnFailure baylee-backup.service baylee-mailer.service
  "$DEPLOY" check-cpu
  "$DEPLOY" check github
  "$DEPLOY" alert test
  "$DEPLOY" list --from "$DIR"
  ```

- [ ] **Install once by hand.** A wait (75) means try again after the
  match, backup or gateway deploy. Check the commit and both services.
  The first package has no automatic way back after a committed migration.

  ```sh
  systemctl enable --now central-picture.socket
  umask 022
  "$DEPLOY" install --from "$DIR"
  "$DEPLOY" status
  test "$(cat /opt/baylee-central/state/deployed)" = "$(jq -er .commit "$NAME.manifest.json")"
  systemctl is-active baylee-central.service
  systemctl is-active baylee-app-web.service
  systemctl enable baylee-central.service baylee-app-web.service
  ```

- [ ] **Hand updates to the timer.** Change the single switch to
  `AUTO_UPDATE=on`. Ask the hook about the gateway that runs: it has to say
  that the installed Central has its revision. Verify the next run and remove
  the bootstrap download.

  ```sh
  install -D -m 0755 "$OPS/10-central" /etc/baylee/deploy-hooks.d/10-central
  editor /etc/baylee-central/deploy-hook.env
  grep -qx 'AUTO_UPDATE=on' /etc/baylee-central/deploy-hook.env
  /etc/baylee/deploy-hooks.d/10-central prepare "$(cat /opt/baylee/state/deployed)"
  systemctl enable --now baylee-central-update.timer
  systemctl list-timers baylee-central-update.timer
  "$DEPLOY" status
  cd /
  rm -r -- "$DIR"
  ```

### Making a release

Tag the commit on main (`git tag -a v0.N.M <commit>`, pushed; releases go by tags,
the owner, 04.12.2026). `release.yml` trains the profile, builds, tries the
release, packs it and stops before `sign`. Read the first line of the build job's
summary, then approve the environment `central-release`. Publishing is what
installs it: the next timer run looks for it within ten minutes. The rehearsal and
any wait for matches, the gateway deploy or backup come before installation.

A tag with a hyphen (`v0.N.M-rc.1`) is published as a pre-release. The updater
passes over it, so it reaches a server only by hand
([the first installation](#the-first-installation)).

### The release key

An Ed25519 key of Central's own, apart from Baylee's keys. The secret is
`CENTRAL_SIGNING_KEY` in the GitHub environment `central-release`, which only
`v*` tags may enter and the owner approves. The job that reads it checks out
nothing and compiles nothing.

- **Making one:** `cargo run --release -p central-package -- new-key <file>`
  writes the secret into a new file only its owner may read and prints the public
  half. The secret goes into the environment and to a place outside GitHub; then
  the file goes.
- **The public half** goes into `ops/central-release-keys`, which the signer is
  held to, and into `/etc/baylee-central/release-keys` on the server. The server
  trusts its own file alone: no release can change it.
- **A new key:** add it to both files, sign with it from the next release on, then
  remove the old line from the server. When the old line goes from
  `ops/central-release-keys` before a release was signed with the new key, the next
  build stops because its previous package can no longer be verified. Keep
  both public keys through the first release with the new one.
- **A key that got out:** remove its line from the server's file first. Without a
  key left there, nothing is installed.
- **GitHub is gone:** the owner's secret signs a package that was built elsewhere
  (`cargo xtask package`, `central-package sign`), and
  `central-deploy install --from <folder>` takes it with the same checks.

What it does not protect from: whoever controls the build in GitHub and gets the
owner's approval gets a package signed.

### The grants' file and login

- **SQL only.** `ops/grants.sql` may hold no backslash, comments included: to
  `psql` a line that begins with one is a command, which can start a program. The
  installer refuses it, and so does the store's fixture.
- **The migrator's login, never a superuser.** `psql` runs as `DB_GRANTOR` with
  `-X` and `-w` over the database container's socket. The installer refuses a
  superuser before Central is stopped. The file can do what the migrations before
  it can do, and no more. The socket needs the line `local all all trust` of the
  image's `pg_hba.conf`, or one for `central_migrator` with the same method.
- **Going back** it first takes every right from the runtime, with the
  `no-rights.sql` of the package it goes back from (CI tried that very file; the
  old release cannot know what a newer one gave), and then gives the old
  release's: a release checks at its start that it has what it needs, and
  nothing from a newer one stays behind.

### Releases before the packages

The open beta's release of 27 November 2026 versions the service and website
`0.2.2-beta.o1`, the same as Baylee's release they were deployed with
(Baylee pins Central `d93c46d`). Production already runs `d93c46d` with
migrations up to 000055; this version commit changes no code, migration or
wire format, and its tag `v0.2.2-beta.o1` is what the website's footer
(`git describe` in `cargo xtask site`) names.

The 2 November 2026 preparation sets the service and website to
`0.1.0-beta.9c`, the exact version confirmed by the owner. Shared library
versions remain `0.1.0`; authentication, chat wire formats and persisted
credentials remain compatible. This is lower in SemVer than the preceding
`0.1.1-beta.9b`; native updater downgrade protection is unchanged. Preparation
and merging do not authorize a production migration or deployment. The
dependency review is in [beta9c.md](decisions/beta9c.md).

For the 30 October 2026 release, the service executable and website package
are versioned `0.1.1-beta.9b`. Reusable library versions and the authentication
protocol are unchanged, and the wire changes since `0.1.1-beta.9a` are only
additions, so the `0.1.1-beta.9b` gateway, which still links `0.1.1-beta.9a`
(3ae5035), works beside it. The release is main at c531e9c (#42 to #50: password
change, administration, login reset, deletion and export, the website's design
guidelines, account area, gateway tokens and administration) plus this version
commit on `codex/release-0.1.1-beta.9b`, deployed by hand (`10-central manual`);
#51 (the official gateway's new origin) waits for the gateway that accepts it.
The 28 October release (`0.1.1-beta.9a`) was the sunlit Baylee memorial,
parchment story and photo viewer.

## Sessions

An installed client starts a 30-minute native session. Renewal can extend
it up to 12 hours from the password proof or [device login](#a-devices-key).
A paired client inherits the browser’s password proof. An expired,
replaced or revoked session cannot renew. The [website cookies](accounts/browser.md#session-cookies)
and [game page session](accounts/page-sign-in.md#what-the-browser-keeps)
have separate lifetimes.

## Request limits and account recovery

Use the [sign-in budgets](#sign-in-guesses-and-address-budgets) and
[proxy connection limits](#connection-limits-in-front-of-the-proxy)
together. Central counts unauthenticated requests, unrecognized bearers
and active sessions separately. The in-memory counters restart with the
process. Include shared addresses, gateway traffic and a restart in
capacity tests. See [the request limits](accounts/sign-in-limits.md).

Both account listeners support [password changes](accounts/native-login.md#password-change)
and [resets](accounts/account-reset.md). The website’s account security
page handles password changes. An administrator can issue a reset code
from the account administration page. The reset page at `/{lang}/reset`
also accepts codes by [mail](#mail) when configured. The worker limits
mailed reset codes to 30 an hour across accounts, counted when made.

## Administrator notifications

[Telegram setup, delivery and shutdown](operations/telegram.md) covers the
optional `telegram` object in the service document and root's separate failure
channel.
