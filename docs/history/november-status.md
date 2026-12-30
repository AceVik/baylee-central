# Milestone notes · November

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Profile pictures, 12 November 2026

Implementation record ([profile pictures](../accounts/profile-pictures.md), the owner's
decisions in the [proposal](../decisions/profile-picture.md) §0 to
§0.8):
- an optional picture per account, shown to everyone wherever its display
  name is, under a random key; reports with a reason and a note, removal
  with a reason the person is told, blocks, a year's retention of decided
  reports; deletion and export;
- every format a browser shows: the page sends a square PNG it drew, or
  the file itself where it cannot draw it, or where it moves; Central
  decodes every original in a fresh sandboxed worker and stores a 256 px
  AVIF and PNG, and for an animated GIF, WebP or APNG an AVIF image
  sequence made by ffmpeg with `libaom-av1` (or, for an opaque one where
  ffmpeg lacks it, `libsvtav1`) from the worker's own frames;
- migration 000027, the routes on the browser listener, the wire's new
  variants, `central-client`'s functions, the website's card, avatars and
  moderation.

## Donation figures, 18 November 2026

Baylee Central collects what GitHub Sponsors, Liberapay and Ko-fi report and
gives the website totals in euros ([operations](../operations.md#donations)):

- a new crate, `central-funding`, reads the platforms' answers, the ECB's
  rates and Ko-fi's deliveries strictly; the polling task and the optional
  `funding` block in `central-service`; one new inbound route, `POST
  /v1/kofi`; migration 000032 (40 days, then one sum per platform);
  `PublicFunding` on both listeners; the website reads it and asks no
  platform itself.

## The push socket, 19 November 2026

Central serves the Baylee client's `GET /v1/ws` ([push socket](../website/push-socket.md)),
with presence, by the owner's decision of the same day; rebuilt on `main`, not
ported from the earlier attempt:

- `central-http`: the route, the handshake (the approved `sha1`, newly in the
  build, and `base64`), first-party framing of control frames, the sockets' own
  set with a shutdown; `keep_alive(false)` stays for every other connection;
- `central-identity`: the registry, which tells exactly the accounts a change
  concerns, presence in memory, the socket and dial limits;
- `central-postgres`: `Concerns` from every social operation, `live_sessions`
  and `live_friends`, the tag in a session's status; no migration.

The legal texts follow (owner, 19.11.2026: presence rests on the contract,
the terms describe it): terms and privacy policy at version 2026-11-19, so
every account accepts the terms anew, and the website's privacy page in its
eleven languages (`legal/README.md`).

## A status for presence, 19 November 2026

By the owner's decision of the same day, a person chooses whether its friends
see it online, away or offline, and the client says whether it is playing or
at a table ([push socket](../website/push-socket.md#status)):

- `central-api`: `presence` (`Choice`, `Activity`, `Shown` and the frame's
  letters with a reader that falls back to online), `SetPresence` (either
  listener) and `ReportPresence` (native only);
- `central-identity`: the choice and what the client reports in the registry,
  friends told only when how an account is shown changes, never of one that
  chose offline; budgets of 10 choices and 30 reports a minute a session;
- `central-http`: the presence frame's `states` and `me`, at most one presence
  a second;
- `central-postgres`: migration 000033, `accounts.presence`, online by
  default;
- `central-client`: `set_presence`, `presence_choice`, `report_presence` and
  `read_presence`;
- the account's export stays as released (a frozen copy of the released
  types decodes it); `Presence` reads the choice, and the website's download
  adds it.

The privacy policy and the terms (still version 2026-11-19, unpublished) and
the website's privacy page say what friends see. Open: the owner's look at the
changed paragraph; migration through the [signed updater](../operations.md#updates-from-signed-packages); the
Baylee client, which has yet to report and choose.

## Report tokens, 25 November 2026

By the owner's order of the same day, administrators hand out tokens for the
report API with levels ([reports](../operations/report-tokens.md) §"Report tokens"):

- `central-api`: `report_tokens` (the rights `file`, `read`, `triage`,
  `purge` and their needs, the text form `brt_…`, the header's two kinds) and
  `report_api`, the contract scripts read, apart from the administration's
  types; `Channel::Token`;
- `central-postgres`: migration 000052 (`report_tokens`, `reports.filed_by`,
  the token's name on a note and a line of the history,
  `audit_events.report_token_id`); one actor type for administrators and
  tokens; a report's notes bounded together, its history shown by its newest
  200 lines;
- `central-identity`: the token's hour, its calls and what a selection costs;
  `ReportTokens`, `CreateReportToken` and `RevokeReportToken`;
- `central-http`: the report routes, their credential before their body, one
  call and one download at a time, refused tokens counted by their address;
- `central-web`: the page *Feedback tokens* in eleven languages, and a token
  named as one in the list, the filters, the facts, the notes, the history
  and the audit.

The owner settled the questions the first build left open the same day
([reports](../operations/reports.md) §"Decided by the owner"). Open: the privacy
policy's version 2026-11-26, which names a hosted AI agent's provider as a
processor before a read token goes to one, drafted and waiting for the
owner; the nine languages besides English and German for a speaker to
read, which does not hold the change back; migration through the [signed updater](../operations.md#updates-from-signed-packages).

## Erasure by id and the step after a restore, 26 November 2026

For `baylee-backup`, which restores an older backup and must then delete
again the accounts deleted since (Art. 17), Central has two operator modes
under the migrator login ([operations](../operations.md#after-a-restore),
[account deletion](../accounts/account-deletion.md#the-operators-erasure)):

- `--after-restore-stdin` moves every gateway's revocation stream 2^40 past
  its last number and drops what is held, so every gateway ends the Central
  sessions it holds at its next catch-up, without a restart;
- `--erase-accounts-stdin` erases up to 1,024 accounts by id, each as its
  own deletion does, plus its legacy store row and an `account.erased`
  audit event; idempotent, an administrator or open move not refused;
- `--modes` names the modes of a build; a mode that is none ends with 2.

No migration, no grant and no route. Tests: the store's erasure against
the real roles (every table empty of the account, its gateways told, the
audit kept, again absent, a restored administrator and open move and a
bare reservation erased, a deletion and an appointment racing it, the
runtime unable), the step (refused whole at the bound, a racing session end
covered, every stream past its last with nothing below, nothing to push,
numbering going on), and the launcher (bad lists refused before a
connection, nothing echoed, every named mode dispatched). Open:
`baylee-backup` calling them, and a production deploy of a Central that
has them.
