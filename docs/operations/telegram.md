# Telegram for administrators

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** How to configure, link and withdraw optional notices.
**For** operators and Central administrators.

**In short.** Central uses one bot. Each administrator chooses their
own destinations and events. Telegram processes the notices outside
Central. Bot chats lack end-to-end encryption. Review the privacy notice,
external processing and [release gates](../history/implementation-plan.md)
before enabling delivery.

Check the recipient and transfer wording against Telegram's privacy policy
before enabling the bot. The policy dated 21 August 2026 (§§ 1.4, 4.1 and
8.2) places the provider in the British Virgin Islands and
describes transfers within its group under the European Commission's
standard contractual clauses. This statement concerns transfers within
that group. It does not establish where a player's display name is stored.

## Setup

1. Create a dedicated bot with Telegram's official `@BotFather` using
   `/newbot`. Keep group privacy on. Do not configure a webhook. No other
   process may poll this bot. Central uses outbound HTTPS to
   `api.telegram.org:443`. It opens no listener.
2. Apply migration 000088 and the updated `ops/grants.sql` before starting
   the new service. Deploy the website and Central together. Remove the
   `telegram` field before rolling back to a version that rejects it.
3. Provision the `telegram` object in root’s `/etc/baylee-central/central.json`
   (mode 0600). It takes `token` and an optional `website`, a numeric
   loopback address and port for the website, typically `127.0.0.1:28794`.
   Use the operator’s separate `telegram-bot.sh` helper on a trusted
   machine. Enter the token only at the hidden prompt. Keep it out of
   messages, tickets, arguments and environment variables. Require the
   helper to pipe it over SSH on standard input, validate the configuration
   with the installed `--check-accounts-stdin` and replace the file atomically
   only on success. Restart separately. Keep the log facade off in both
   executables. The credential travels in the API path and the client
   refuses calls when logging is enabled.
4. Restart Central. Check the administrator overview after the bot answers
   `getMe`. Central retries failed requests and logs the first failure
   in a series. For rate limits it waits as instructed by Telegram.
   Each change requires a password sign-in less than 30 minutes old.
5. For a direct chat request a code, open the displayed
   `https://t.me/<bot>?start=<code>` link and press Start. For a private
   channel give the bot administrator rights to post, request a channel code
   and post exactly the code in the channel. Restrict membership to the
   intended readers. Remove public usernames and linked discussion groups.
   Delete the code post afterwards.
   Refresh the overview to check the destination. Codes last ten minutes,
   apply to one slot and work once. Each replaces the previous code in
   that slot. Treat them like passwords. Possession authorizes linking.
   A chat or channel belongs to one administrator at a time.
   A channel post does not prove which of its administrators wrote it.
6. Review the switches and save. German pages select German messages, other
   pages English. Saving makes the selection explicit, including when a
   channel is added or removed later. Unlink and link again for defaults.

### Failure notices while Central is down

[The installer](../../crates/central-deploy/src/alert.rs) uses a separate
subscription. Copy the linked channel’s negative decimal ID to
`/etc/baylee-central/telegram-channel` as one line, owned by root, mode
0600. It uses that file and the bot token from root’s configuration
without accessing the database. It verifies the private channel and
posting rights before sending only the event subject. Configure email
separately. Each route is tried even if the other fails. Central never
writes root’s configuration.

### Turn it off

Unlink either destination on the administrator overview. Blocking the bot
or removing it from the channel also removes the link when Telegram reports
it. A send already handed to the network may finish. Removing the
administrator role deletes both slots, pending codes and their jobs.
Delete root's failure-channel file separately, including when changing a
channel or removing its owner. That subscription is independent of the page.

To disable the entire integration, remove the `telegram` object from root's
configuration and restart Central. Starting without it, or with another bot
id, forgets the links, codes and queued jobs. For an exposed token revoke
it with BotFather, replace it at the hidden prompt and restart. Remember
that unlinking cannot retrieve a message already delivered to Telegram.

## Events and boundaries

| Switch | Default destination | What leaves Central |
| --- | --- | --- |
| Direct message | Private chat | Sender's display name after two minutes |
| Contact request | Private chat | Requester's display name, once a day for each person |
| Human feedback | Channel | Kind, build version and the administrator feedback page |
| Crash | Channel | Count by signature for one hour, told when the hour is over, build version and the feedback page |
| Central, official gateway, client | Channel | Component and new version, each separately selectable |
| Registration | Channel | A registration finished |
| First play | Channel | Gateway name, without player identity |

With automatic settings, the private chat also receives global events
if the administrator has no channel. Notices omit report text, chat
bodies, sign-in names, codes and crash stacks. Central sends plain text
with previews disabled. It shortens names and replaces punctuation that
could form a link or mention.

* Central sees encrypted device deliveries. It cannot see which conversation
  is open or whether the recipient read it. Fetching the latest direct
  delivery on any recipient device cancels the alert, even on a background
  sync. Until then only one alert is sent per conversation per target.
  Group messages and already accepted contacts produce none.
* Only reports with a verified human seat notify. The existing official
  gateway bug attribution qualifies. For other kinds, including crashes,
  the gateway must supply the optional `human` proof described in
  [report intake](reports.md#human-attribution-for-administrator-notifications).
  An expired seat cancels the notice. The report still goes through.
  Unattributed reports, offline reports, imports, token filings and AI
  faults produce no notice. Central never infers a human seat from a
  name, a reporter pseudonym or the report text.
* Central compares its package version at startup and, every minute, the
  version in the official gateway's last heartbeats and the client's tag.
  The website reads GitHub's offers as before, and its public
  `/client-release.txt` gives the download page's tag over loopback, if
  configured. The first observation sets a baseline for each component.
  Only a new highest version triggers a notice. A restart, rollback,
  mixed gateway versions or an older website fallback cannot repeat it.
* Successful enrollment counts once. First play is the first observed
  issuance of an admission or ranked session at a gateway, or a redeemed
  browser play code. It does not prove a game began. Only human accounts
  registered after bot setup qualify because earlier play history can
  be incomplete. The marker stores only the account ID. Deleting the
  account removes the marker.

## Delivery and retention

Each producer writes in the same transaction as the event. One worker
leases what is due for one destination for 90 seconds, checks consent
again and acknowledges only that lease. A message has at most eight lines.
The worker groups identical events into one line with a count and takes
up to 200 events per batch. It closes the transaction before contacting
Telegram. It waits a second between batches and at least four seconds
between claims for the same destination. Temporary failures increase the
retry interval exponentially up to 15 minutes.
An HTTP 429 pauses delivery across the bot. Send jobs expire after seven
days. Sent contact markers expire after a day. A conversation marker
ends when the latest delivery is fetched or its message is removed. The worker
removes expired codes. Pending codes are random 256-bit capabilities. Only
their digests are stored. The administrator's download includes destination
ids, switches and language, never codes.

After restoring a backup, run [the restore procedure](../operations.md#after-a-restore).
`--after-restore-stdin` clears the bot ID. The next start with a bot clears
restored links, codes and queued notices. Link again on the page.

A restart retries unacknowledged work. Telegram's `sendMessage` has no
idempotency key. A lost acknowledgement after acceptance, including a
crash before the database commit, can duplicate a notice. Exactly-once
external delivery is impossible with this API.
