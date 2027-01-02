# Filing and reviewing reports

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** A reference for filing and reviewing reports. **For** gateway and website developers.

**In short.** The service takes reports and their attachments separately and limits who can read each part.

## Privacy invariants

- The stored reporter is the gateway's pseudonym (an HMAC under
  `BAYLEE_FEEDBACK_KEY`, which stays on the gateway) or a direct reporter's
  device HMAC. Neither key reaches Central. For a [signed-in bug
  submission](#signed-in-bug-submissions) Central separately resolves the
  session to an account during intake to count submissions. The reporter
  pseudonym is never used for that lookup.
- A direct client report comes through the official gateway, which keeps
  checking a client record's shape (it links the decompressor); Central never
  decompresses.

## Data

As the feedback service's `feedback_report` has it today, plus the triage
columns its reworked UI adds, so a move is a copy:

- `reports(id uuidv7, created_at, updated_at, gateway, gateway_name,
  gateway_url, gateway_version, channel gateway|direct, reporter, kind,
  status new|triaged|in_progress|resolved|wont_fix|duplicate, text, game_id,
  client jsonb ≤ 2 MiB, record bytea ≤ 64 MiB, record_complete,
  record_origin gateway|client, issue_number, assignee, priority, labels,
  duplicate_of, signature, revision, done_at, deleted_at)`.
- `report_notes(id, report_id, at, author, text)`: internal notes, their own
  table, going with their report.
- `report_audit(report_id, at, actor, action, detail)`: every change of a
  report's state, kept after the report goes, without its text.
- `report_views(id, admin, name, query, created_at)` and
  `report_seen(admin, report_id, at)`: an admin's saved lists and which
  reports they opened, theirs alone.
- Runtime role: `SELECT, INSERT` on all five; `UPDATE (status, issue_number,
  assignee, priority, labels, duplicate_of, revision, done_at, deleted_at,
  updated_at)` on `reports` by column grant; `DELETE` on `reports` (the
  trash's purge and its 30-day sweep), `report_notes`, `report_views` and
  `report_seen`. No `UPDATE` of a body, a client object or a record, and
  none of `report_audit`.
- The migration copies an open report's triage as it is; an open report is
  nobody's duplicate (leaving `duplicate` clears `duplicate_of`), so no link
  points at a report left behind. Notes and audit rows of the reports left
  behind stay in the feedback service until it is retired.

### Intake: native listener, raw bodies

Both on the native listener beside `/v1/native`, each with its own body
bound (the wire's 1 MiB does not apply, and nothing here is wire JSON):

**Gzip all the way (owner, 31.10.2026: "the feedback traffic should be
sent gzipped").** What is heavy travels and rests compressed: the `client`
object (system details, the window's picture) and the record are gzip from
the gateway to Central to the administrator's browser, and Central stores
those bytes as they came. Central never unpacks them: it checks their
length and SHA-256 against what the report announced, so it needs no
decompressor (no new crate) and no compressed body can grow inside it. The
browser unpacks one (`DecompressionStream`) and stops past a bound (16 MiB
for `client`, the record only on download). What a list filters and
searches by stays plain JSON in the report's metadata: the build, and a
crash's message and place. Answers to the browser are compressed by the
proxy as every answer is (`encode zstd gzip`).

- `POST /v1/reports`, `Authorization: Bearer <credential>`: the bridge's
  credential (the official gateway), or a live gateway token with the `sso`
  scope of an **approved** gateway (a pending one files nothing: a public
  intake for strangers is what approval exists for). Body, the metadata
  only, `deny_unknown_fields`, at most 64 KiB: `gateway {name, url,
  version}` as the gateway says it, `channel` (`direct` only from the
  bridge), `reporter` (1–128 hex), `kind` (`bug`, `improvement`,
  `feedback`, `crash`, `other`; a chat message is the gateway's
  moderation and refused), `text` (1–20000 characters), `game_id` (≤ 128),
  `build {version, commit}`, `crash {message, location} | null` (≤ 2000 and
  512 characters), and for each part it will send `{bytes, sha256}`:
  `client` (≤ 2 MiB of gzip) and `record` (`{complete, origin, bytes,
  sha256}`, ≤ 64 MiB, 4 MiB when its origin is `client`). The gateway is the
  authenticated one, never the body's claim (its name and address are
  stored beside what it says of itself). Answers `201 {"report_id"}`; the
  report is listed at once, its parts shown as awaited until they come.
- `PUT /v1/reports/{id}/client` and `PUT /v1/reports/{id}/record`, the same
  credential and the same gateway, the gzip as the raw body
  (`Content-Type: application/gzip`, `Content-Length` required): read with
  the announced length as the bound while hashing, refused unless length
  and SHA-256 equal what the report announced, starting with gzip's magic,
  written once (`409` again), within an hour of the report. Four uploads
  at a time, two of one gateway, and none for a gateway that left thirty
  unfinished in the hour (§"What the reports may take" below; until
  12.11.2026 two at a time for everyone, a semaphore).
- Budgets: per gateway 120 reports an hour, besides the native listener's
  global budget every request spends, and what a gateway's reports and
  all reports may take in the store (below); `429` past them. Nothing of a
  body is logged, and nothing else of a report: Central writes no line
  when one is filed. (This said until 11.11.2026 that the log names the
  report id and the gateway; no such line exists.)
- The crash signature is made at intake as the feedback service makes it,
  with SHA-256 (no MD5 crate), its first 16 bytes in hex.

### Signed-in bug submissions

The official gateway may include an optional `bughunter` object in the
metadata for `POST /v1/reports` when `channel` is `gateway` and `kind` is
`bug`. Both fields are arrays of 16 bytes. An all-zero value is invalid.

- `sid` identifies the signed-in player in the gateway's authenticated
  session. The gateway supplies it from its own session state.
- `request_id` identifies this submission. Reuse it for retries by the
  same account, even after renewing the session.

Central authenticates the filer before reading the bounded body. Only the
official bridge credential may supply this object. A gateway name or URL,
an approved community gateway's credential and a report token cannot
confer this right. Unknown fields, including an account or a submission
time, are rejected. Reports without the object continue to work and earn
no credit.

In the filing transaction Central verifies a live human session for this
gateway and purpose, resolves its account and uses the database's report
creation time. Automatic [Bughunter](../play/bughunter.md) credits start at midnight in
Berlin on 1 January 2027, inclusive (`2026-12-31T23:00:00Z`). Reviewed
2026 totals use a separate [offline process](../play/bughunter-provisioning.md).
A retry while the original report exists returns
the same report ID. A separate account receipt prevents double credit
after report expiry. Triage decisions and subsequent attachment uploads
do not change the count.

The report stores a retry digest. The account receipt uses a different
digest and contains no report ID. Neither record needs the raw session or
request ID. These values stay out of attachments, logs and triage views.
The official gateway is trusted to relay a real submission. A compromised
bridge with a valid session could invent submissions for that player.
Changes in a publicly visible badge count may also reveal when someone
filed a bug.

### What the reports may take

An approved gateway is a stranger's server that an administrator let in.
Until this date one of them could fill the disk (120 reports an hour,
each announcing up to 66 MiB of parts: about 7.7 GiB an hour) and could
hold both upload slots with uploads that never finish. Four numbers
answer that. Each is a constant in the code with its reason beside it,
and each is the owner's to change.

**In the store** (`central-postgres`, `accounts/reports/level.rs`). A
filing is weighed before it is written, and refused with `429` (`Busy`)
past a bound:

| whose reports | may take | constant |
| --- | --- | --- |
| a registered gateway's | 2 GiB | `GATEWAY_STORED` |
| the official gateway's | 8 GiB | `OFFICIAL_STORED` |
| everyone's together | 16 GiB | `ALL_STORED` |

- What counts: every report as 64 KiB (`REPORT_BYTES`, its body's bound,
  whatever its length), and each part it announced as its announced
  length while the part is stored or may still come. A part may come for
  an hour after its report; one that never came stops counting then. So a
  gateway that announces and never sends holds room for an hour at most.
- No count is kept beside the reports. The level is asked of the reports
  themselves in the filing's transaction (one pass over the reports'
  rows and the parts' index; no part's bytes are read). It cannot drift,
  a restart changes nothing, and a report that goes (a purge, the sweep)
  frees its room. No migration was needed.
- One filing is weighed at a time, under a transaction's advisory lock
  that is tried and never waited for. Two filings cannot both take the
  last room. A filing that finds another being weighed is `429` and is
  sent again by its gateway (the released gateway waits 250 ms, then a
  second, before it tells its player the report failed).
- The report is refused whole, so nothing of it is stored and no part can
  follow. The released gateway answers its player `503` then; the report
  is lost unless the player sends it again later.
- 2 GiB is 31 reports with both parts at their largest, about 2,000 with a
  megabyte of parts each, or 32,768 without parts. A gateway that
  announces all it may reaches it in a quarter of an hour.
- The official gateway has four times as much, since most players play
  through it. What the one-time copy brought counts in it. The copy
  itself is the operator's and is not weighed.
- The official gateway at its bound leaves four registered gateways
  theirs. More approved gateways than that can fill everyone's 16 GiB
  between them, and then every gateway's reports are refused, the
  official one's too.
- Room comes back when reports go: an administrator purges them (the
  trash alone frees nothing until its 30 days are over), or the sweep
  takes them (done for 90 days, in the trash for 30, older than 1,095).
  [Operations](../operations.md) §"What reports may take, and how to make
  room (12.11.2026)" has the query that shows each gateway's level.
- What the numbers do not say: the database's files do not shrink when
  rows go, and the write-ahead log, indexes and backups take room of
  their own. 16 GiB counted is more than 16 GiB of disk.

**At the listener** (`central-http`, `uploads.rs`). In the service's
memory, so a restart frees every slot and forgets the counts:

| what | number | constant |
| --- | --- | --- |
| uploads at once | 4 | `UPLOADS` |
| uploads of one gateway at once | 2 | `UPLOADS_PER_GATEWAY` |
| uploads a gateway may leave unfinished in an hour | 30 | `UNFINISHED_PER_HOUR` |

- Two for one gateway is what the released gateway sends at once
  (`baylee-gateway`, `report/central.rs`). With four in all, one gateway
  that holds its two no longer refuses every other gateway's parts. Two
  approved gateways that each hold two still do. The official gateway is
  counted like any other, by its id.
- Memory. A slot holds its part once while it is read and, by reading the
  code and not by measurement, up to three times while it is stored (the
  bytes read, the statement's parameter, the driver's message). A record
  of 64 MiB is then about 192 MiB, and four of them stored in the same
  moment about 768 MiB; with two slots it was 384 MiB. (This document
  said 128 MiB until 12.11.2026, which counted the reading only.) Parts
  are usually far smaller. A server that cannot spare that much needs
  `UPLOADS` at 2 again, and then one gateway's two uploads refuse
  everyone else's as before.
- Unfinished is an upload that took a slot and ended without its part
  stored: too slow (`408`), a connection that went away, the upload's
  minute over, or bytes other than announced. A part that the gateway's
  other upload stored meanwhile (`409`) and a store that failed (`503`)
  are held against nobody. Past thirty in an hour, counted from the first,
  the gateway's uploads are `429` until that hour is over.
- Why thirty. The released gateway sends a part at most five times (after
  2, 8, 20 and 40 seconds) and a report has two parts, so a report whose
  every send fails leaves ten. Thirty is three such reports in one hour.
  A gateway restarted in the middle of its uploads leaves two. A restart
  of Central forgets the count. A part that stalls is answered `408` and
  is not sent again, so it leaves one.
- A record too large for its gateway's line to carry in a minute is the
  honest case that reaches the count soonest. The gateway's own minute
  may end before Central's does, and then it sends the record five times:
  six such records in an hour are thirty. No number is out of reach of a
  line that carries nothing.
- What the count costs an honest gateway that reaches it: its parts are
  `429` for the rest of that hour and are given up after five sends, the
  small ones that would have arrived among them; the reports themselves
  are still filed, without those parts.

### Triage

The browser listener accepts `Admin { request }` for these actions.

Reads and changes as `AdminRequest`s, the administrator checked in the
statement's transaction like every admin request, changes needing the
fresh password sign-in and writing `report_audit` in the same transaction:

| request | answer |
| --- | --- |
| `Reports { filter, sort, page }` | a page (50, at most 200) and the total, metadata only: no `client`, no record |
| `ReportFacets { filter }` | counts per status, kind, priority, assignee, label, gateway, channel and the busiest reporters, each under the filter but its own dimension |
| `Report { report }` | one report's metadata, notes, audit rows, whether `client` and a record exist and their sizes |
| `ReportNeighbours { report, filter, sort }` | previous, next, position, total in that list |
| `CrashGroups { filter }` | crashes by signature: count, open, first, last, latest, message, location |
| `ReportStats` | reports per UTC day and kind, 30 days |
| `SetReport { report, change, expected_revision }` | status, issue number, assignee, priority, labels, duplicate of, as the feedback service's §"Triage" rules them (one duplicate level, revision `Conflict`) |
| `ReportsBulk { reports ≤ 200, change \| trash \| restore \| purge }` | one transaction, an audit row per report and part |
| `TrashReport`, `RestoreReport`, `PurgeReport` | the trash, 30 days |
| `AddReportNote`, `RemoveReportNote` | notes, 1–4000 characters, removed by their author only |
| `ReportViews`, `SaveReportView`, `DeleteReportView` | an administrator's saved lists, at most 50 |
| `SetReportsSeen { reports ≤ 500, seen }` | the unread marker, per administrator |

The filter is the feedback service's (`status`, `kind`, `priority` several
each; `q` words and pieces of the text, a crash's message or the id, `%`
and `_` literal; days `from`/`to`; `has_record`; `channel`; `gateway`;
`assignee` (an account or none); `label`; `signature`; `duplicate_of`;
`trash`; `unseen`), typed and bounded in `central-api`, never SQL text.
The assignee is an administrator's account id, shown by its handle.

Two raw reads on the browser listener, because a `client` object (2 MiB of
gzip, a screenshot inside) and a record (64 MiB) exceed the wire and are
not JSON numbers: `POST /api/v1/reports/{id}/client` and
`POST /api/v1/reports/{id}/record`, both `application/gzip` as stored, with every header
check of `POST /api/v1` (Host, Origin, Sec-Fetch-Site, `X-Baylee-Central`,
no Authorization, an administrator's cookie) and an empty body. The page
fetches them and makes the download itself. A screenshot inside `client`
(a PNG data URL) is checked for the PNG signature and turned into a `Blob`,
shown through a `blob:` address: `img-src` gains `blob:` and keeps `data:`
out (#55).

### Schema: migration 000018

As §"Data" above, in `central_identity`, with the gzip parts in a table of
their own (`report_parts(report_id, part client|record, gzip bytea, bytes,
sha256)`, so a list never touches them) and `reports` holding the plain
metadata, the announced parts' lengths and hashes, `build_version`,
`build_commit`, `crash_message` and `crash_location`, `report_notes`, `report_audit`,
`report_views`, `report_seen`. Indexes for the list's sorts and filters.
Runtime grants as §"Data", checked at startup like the others (a wider or
narrower grant refuses to start). Migration 000017 is the PM's (the
gateway directory's auth-mode badge); this one follows it whichever lands
first.

### Retention and the sweep

Before a list is read, in its transaction: a report done for 90 days, or
in the trash for 30, or older than three years, goes with its record,
notes, views' references and seen rows; its audit rows stay without its
text (Central's privacy notice, "deleted once the bug is dealt with, after
three years at the latest"). The operator's daily sweep does the same.

### Triage privacy

The reporter is the gateway's pseudonym, the device's HMAC or a fresh
reference for a [private chat report](#private-chat-reports). Triage
does not expose the account or the [badge metadata](#signed-in-bug-submissions).
Moderation of messages sent through a gateway stays with that gateway.
The `client` object and the record are read only by an administrator or,
since 25.11.2026, by the holder of a report token that may read
([below](report-tokens.md#report-tokens)), one report at a time, and never logged.
Who may hold such a token is the administrators' to decide: the
administration's own tools, and a hosted AI agent only once its provider
is a processor under contract and named in the privacy policy
(§"Decided by the owner" there).

### The website's section

`/admin/feedback` with the feedback UI's features, in the website's own
components: the inbox and the other views with counts, search and every
filter in the address as pills, facets, sortable columns, pages, saved
views, crash groups, a drawer beside the list and a page per report with
`j`/`k`, the record and the `client` object (a JSON tree, the screenshot,
the card chips with Scryfall's pictures), every triage field, notes, the
issue link with the neutral summary (never the player's words), the trash
with undo, bulk changes, the unread marker, CSV of the selection or of all
that match (made in the browser, a formula-starting cell prefixed with
`'`), the 30-day chart, a quiet refresh every 30 seconds while visible that
announces new reports, and `?` for the keys. Beyond it: the Overview's
tile for open reports and new crashes, and the navigation's count of
unread ones.

The new site (`docs/decisions/website-moderation.md` §26) has the section
at `/{lang}/account/admin/feedback` and a report at
`/{lang}/account/admin/feedback/<id in hex>`, on the same requests and the
same query string, so saved views carry over. It leaves out the drawer,
the single-key shortcuts, the quiet refresh, and Scryfall's pictures (its
`img-src 'self'` admits no other origin); the screenshot is drawn from its
checked bytes into a canvas, never through an address.

### Faults the AI players noticed

A language model at a ranked table reports what the program does wrong
([AI players](../play/ai-setup.md) §14). Its report is an ordinary one, with the
label `ai`, no client part and the match's game where it is known, so its
record is found like a player's. Two fields of the answers are its own:
`ReportSummary.times`, how often the fault was seen, absent for every other
report, and `ReportDetail.sightings`, the newest 50 with match, turn, model
and version, the first five with their text. The label `misread` says that the
model misread a rule: such a report never opens again by itself. A sighting
adds no unread mark.

## Related pages

- [Reports · original design](../history/report-design.md)
- [Reports · checks and import](../history/report-import.md)
- [Report tokens](report-tokens.md)

## Human attribution for administrator notifications

For a [Telegram notice](telegram.md#events-and-boundaries) the official
bridge can supply `human` on a gateway report. It has the same shape as
`bughunter`. Supply only one. Both the current seat’s `sid` and the
submission’s `request_id` must be nonzero. Resolve the seat from the
gateway’s live session. Never rely on a client-supplied identity.

Central checks the seat, generation and AI exclusion in the filing
transaction. A valid Bughunter attribution already qualifies. A
well-formed `human` proof that no longer identifies a live human seat
leaves the report in place without a notice. The proof earns no credit,
is never stored and appears in no read. Reports without either proof
remain silent.

## Private chat reports

The [native file contract](../accounts/chat-media.md#reporting-a-delivery)
has its own intake for a signed-in recipient. It uses the feedback desk's
direct channel, the source Central, a fresh reporter reference per filing
and the existing triage, trash and purge flow. All such reports share one
source budget of 120 filings per rolling hour and 2 GiB within the
combined 16 GiB. Reserve the declared size of a recording until the part
arrives or the hour ends. For a picture or a video reserve 2 MiB, the
most its kept PNG may have, or the declared size if that is greater.
The report alone costs 64 KiB. Count the stored copy at its actual size.

The account has a separate limit of five filings per rolling hour and
20 per rolling day. A filing charges the report and the reserved copy,
rounded up to whole MiB, against 256 MiB per account. Daily UTC sums cover today and the previous
1,095 days. They age out independently of review, early purge or whether
an announced copy arrived. No report reference is kept in these counts.
A fingerprint per original prevents a repeat filing by the same account
and goes away with the original.

On the website, open the report and choose to show the picture or the
video's stills, or to save the recording. Only the website administrator's
session can read the copy. Each successful read records
`report.media_opened` with the administrator in the same transaction. The
binary POST uses the same checks as other report parts with the part name
`evidence`. Pictures, and the sheet of stills that
stands for a video, pass through the profile picture worker and count
towards its conversion budget. They keep their edges and shape, at most
2,048 pixels a side and 2 MiB. A recording is an untrusted binary
attachment. The reporter supplied this copy.
Check the circumstances before deciding on the original. Confirming
withdrawal requires a recent password sign-in and records the action.

The report and its copy are database data. Purge removes both. The
ordinary retention sweep removes them after 90 days done, 30 days in
the trash or 1,095 days from filing, whichever comes first. Withdrawing
or expiring the original leaves a filed copy under that rule.
