# Telegram for administrators

This is optional. Configure one bot for Central. Each administrator decides
where their own notifications go. A channel can have other readers. Use a
private channel with only the intended readers, and remove public usernames
and any linked discussion group. Telegram bot chats are not end-to-end
encrypted. Enable delivery only after reviewing the privacy notice and the
operator's external processing and release gates.

## Setup

1. Create a dedicated bot with Telegram's official `@BotFather` using
   `/newbot`. Keep group privacy on. Do not configure a webhook. No other
   process may poll this bot. Central uses outbound HTTPS to
   `api.telegram.org:443`. It opens no listener.
2. Apply migration 000087 and the updated `ops/grants.sql` before starting
   the new service. Deploy the website and Central together. The old service
   rejects the new configuration field. Remove that field before a rollback.
3. On the operator's trusted machine run the owner's `telegram-bot.sh` helper.
   Enter the verified root SSH destination and paste the BotFather token at
   the hidden prompt only. Never send it in chat, in a ticket, as a shell
   argument or in an environment variable. The helper pipes it to SSH on
   standard input and updates root's existing `/etc/baylee-central/central.json`
   atomically with mode 0600. It does not restart the service. The new
   `telegram` object has a `token` and an optional `website` (the numeric
   loopback address of the website, normally `127.0.0.1:28794`). Central reads
   that file on standard input just as for the mailer. Keep the log facade
   disabled in both executables. The HTTP library can log a request path
   with tracing on, so the bot refuses requests if logging is enabled.
4. Check the file with `central-service --check-accounts-stdin` using input
   redirection as root. Restart Central. Check the administrator overview
   after the bot answers `getMe`. Each change requires a password sign-in
   less than 30 minutes old.
5. For a direct chat request a code, open the displayed
   `https://t.me/<bot>?start=<code>` link and press Start. For a private
   channel give the bot administrator rights to post, request a channel code
   and post exactly the code in the channel. Remove that post afterwards.
   Refresh the overview to check the destination. Codes last ten minutes,
   apply to one slot and work once. Each replaces the previous code in
   that slot. Treat them like passwords. Possession authorizes linking.
   A channel post does not prove which of its administrators wrote it.
6. Review the switches and save. German pages select German messages, other
   pages English. Saving makes the selection explicit, including when a
   channel is added or removed later. Unlink and link again for defaults.

### Failure notices while Central is down

Root's deployment tool can also use this bot. Provision this separately.
Copy the **negative decimal** channel id displayed on the linked channel into
`/etc/baylee-central/telegram-channel`, owned by root, mode 0600, one line.
The tool needs that file and `telegram.token` in root's configuration, no
database. Check that the channel is private and the bot can post before
sending. Only generic failure notices belong there. Keep failure email
configured separately. The deployment tool's integration is a separate
change. Central never writes a root configuration file.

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
| Contact request | Private chat | Requester's display name |
| Human feedback | Channel | Kind, build version and the administrator feedback page |
| Crash | Channel | Count by signature for one hour, build version and the feedback page |
| Central, official gateway, client | Channel | Component and new version, each separately selectable |
| Registration | Channel | A registration finished |
| First play | Channel | Gateway name, without player identity |

Without a channel the private chat takes the global events too. No report
text, chat body, account name used to sign in, code or crash stack goes
into a notice. Plain text, previews disabled. Names are shortened and
punctuation that could make a link or mention is neutralized.

* Central sees encrypted device deliveries. It cannot see which conversation
  is open or whether the recipient read it. Fetching the latest direct
  delivery on any recipient device cancels the alert, even on a background
  sync. Until then only one alert is sent per conversation per target.
  Group messages and already accepted contacts produce none.
* Only reports with a verified human seat notify. The existing official
  gateway bug attribution qualifies. For other kinds, including crashes,
  the gateway must supply the optional `human` proof described in
  [report intake](reports.md). Older unattributed reports, offline reports,
  imports, token filings and the AI fault path stay silent. There is no
  inference from a name, reporter pseudonym or words in the report.
* Central compares its package version at startup. The website reads
  GitHub's offers as before. Its public `/client-release.txt` gives the
  download page's tag. Central checks that loopback source every minute if
  configured. First observations establish baselines. Only a changed version
  on the official gateway's authenticated heartbeat counts.
* Successful enrollment counts once. First play is the first observed
  issuance of an admission or ranked session at a gateway, or a redeemed
  browser play code. It does not prove a game began. Ended sessions have
  no complete history. An existing account can therefore appear on its
  first observed play after enabling the integration. The marker contains
  only the account id and goes with the account. AI seats do not qualify.

## Delivery and retention

Each producer writes in the same transaction as the event. One worker
leases up to eight due events for one destination for 90 seconds, checks
consent again and acknowledges only that lease. No network request holds a
database transaction. Sends are spaced by at least a second, four seconds
for one target. Temporary failures back off exponentially to 15 minutes.
An HTTP 429 pauses delivery across the bot. Send jobs expire after seven
days, sent conversation markers with the delivery or its fetch. The worker
removes expired codes. Pending codes are random 256-bit capabilities. Only
their digests are stored. The administrator's download includes destination
ids, switches and language, never codes.

A restart retries unacknowledged work. Telegram's `sendMessage` has no
idempotency key. A lost acknowledgement after acceptance, including a
crash before the database commit, can duplicate a notice. Exactly-once
external delivery is impossible with this API.
