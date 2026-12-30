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
2. Apply migration 000088 and the updated `ops/grants.sql` before starting
   the new service. Deploy the website and Central together. A Central from
   before this migration rejects the new configuration field and does not
   start with it. Remove that field before going back to one.
3. Once this Central is live, run the owner's `telegram-bot.sh` helper on the
   operator's trusted machine. Paste the BotFather token at
   the hidden prompt only. Never send it in chat, in a ticket, as a shell
   argument or in an environment variable. The helper pipes it to SSH on
   standard input, has the installed Central check the new configuration
   (`--check-accounts-stdin`) and only then replaces root's
   `/etc/baylee-central/central.json` atomically with mode 0600. A Central
   that does not know the field refuses it, and nothing changes. The helper
   does not restart the service. The new
   `telegram` object has a `token` and an optional `website` (the numeric
   loopback address of the website, normally `127.0.0.1:28794`). Central reads
   that file on standard input just as for the mailer. Keep the log facade
   disabled in both executables. The HTTP library can log a request path
   with tracing on, so the bot refuses requests if logging is enabled.
4. Restart Central. Check the administrator overview after the bot answers
   `getMe`. While it does not, Central says so once in its log and tries on.
   Each change requires a password sign-in less than 30 minutes old.
5. For a direct chat request a code, open the displayed
   `https://t.me/<bot>?start=<code>` link and press Start. For a private
   channel give the bot administrator rights to post, request a channel code
   and post exactly the code in the channel. Remove that post afterwards.
   Refresh the overview to check the destination. Codes last ten minutes,
   apply to one slot and work once. Each replaces the previous code in
   that slot. Treat them like passwords. Possession authorizes linking.
   A chat or channel belongs to one administrator at a time.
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
| Contact request | Private chat | Requester's display name, once a day for each person |
| Human feedback | Channel | Kind, build version and the administrator feedback page |
| Crash | Channel | Count by signature for one hour, told when the hour is over, build version and the feedback page |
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
  [report intake](reports.md). A proof that no longer holds costs the notice,
  never the report. Older unattributed reports, offline reports,
  imports, token filings and the AI fault path stay silent. There is no
  inference from a name, reporter pseudonym or words in the report.
* Central compares its package version at startup and, every minute, the
  version in the official gateway's last heartbeats and the client's tag.
  The website reads GitHub's offers as before, and its public
  `/client-release.txt` gives the download page's tag over loopback, if
  configured. The first version seen is where the comparison begins. After
  that only a version newer than every one before is told, once. A restart, a
  way back, two gateways on two versions and the website's older fallback
  copy say nothing.
* Successful enrollment counts once. First play is the first observed
  issuance of an admission or ranked session at a gateway, or a redeemed
  browser play code. It does not prove a game began. Only accounts
  registered since the bot was set up count: of an older one nobody knows
  whether it played before. The marker contains only the account id and goes
  with the account. AI seats do not qualify.

## Delivery and retention

Each producer writes in the same transaction as the event. One worker
leases what is due for one destination for 90 seconds, checks consent
again and acknowledges only that lease. A message has at most eight lines.
Events that read the same share one with their number, up to 200 at a time,
so that a rush of registrations is one message. No network request holds a
database transaction. Sends are spaced by at least a second, four seconds
for one target. Temporary failures back off exponentially to 15 minutes.
An HTTP 429 pauses delivery across the bot. Send jobs expire after seven
days, sent conversation markers with the delivery or its fetch. The worker
removes expired codes. Pending codes are random 256-bit capabilities. Only
their digests are stored. The administrator's download includes destination
ids, switches and language, never codes.

After a restore from a backup `--after-restore-stdin` makes the next start
forget every link, code and queued notice, because a link given up since the
backup would be back. Link again on the page.

A restart retries unacknowledged work. Telegram's `sendMessage` has no
idempotency key. A lost acknowledgement after acceptance, including a
crash before the database commit, can duplicate a notice. Exactly-once
external delivery is impossible with this API.
