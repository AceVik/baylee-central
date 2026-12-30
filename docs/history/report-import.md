# Reports · checks and import

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Pass 3: as built (31.10.2026)

What the building decided beyond pass 2:

- **A part's upload is authenticated before it is read.** The handler
  checks the credential, the report and the announcement first (a report
  of this gateway, filed within the hour, the part announced and not stored
  yet), then the declared length must equal the announced one, then it
  takes one of two slots and reads exactly that many bytes. A stranger's
  slow body holds no slot and is never read; the boundary only refuses a
  missing or oversized `Content-Length`. Since 11.11.2026 the gateway's own
  body must keep a pace too (16 KiB in every five seconds until it is
  whole), so one that is withheld gives its slot back then, with `408`.
  What that does not hold is an approved gateway that keeps the pace and
  never finishes: a part that was not stored may be sent again, and twice
  at once, so one gateway can hold both slots while other gateways' parts
  are answered `429`. Open since 11.11.2026, with the bound on stored
  bytes ([security assurance](../assurance/README.md), "The review's other
  findings"). Since 12.11.2026 there are four slots, two for one gateway,
  a count of a gateway's unfinished uploads, and bounds on stored bytes
  ([above](../operations/reports.md#what-the-reports-may-take), with what stays open).
- **Triage asks for no fresh password; a purge does.** Triage is daily
  work, reversible and in the report's history; only the purge cannot be
  undone (`AdminRequest::fresh`).
- **A duplicate needs its original.** When a report goes (a purge, the
  sweep), its duplicates that stay are opened again as `triaged`, with a
  line in their history, before it is deleted; the schema holds that a
  duplicate names its original and that `done_at` goes with the done
  statuses.
- **The record's and the client's bytes are a table of their own**
  (`report_parts`), written once and never updated; the announced lengths
  and hashes are columns of the report, so a list reads none of the bytes.
- **The operator's daily sweep** takes reports too (`Swept::reports`), so the
  retention holds when nobody reads a list.

Tests: the API's bounds, crash signatures, the change's leave-or-clear and
the filter's types; the HTTP boundary (an upload's declared length, its
handler reading the body) and the browser listener's part route (the
site's proofs, the cookie, the bytes as stored, its own budget); and the
PostgreSQL fixture (`tests/support/accounts/reports.rs`): a pending
gateway files nothing, direct only through the bridge, a part's wrong
length, hash or magic refused and a second one `Conflict`, administrators
only, the filters and facets, the revision, assignees who are
administrators, one duplicate level and the hand-on, notes by their
author, a selection, the trash and a purge with a fresh password, the
released duplicate, views, the unread marker per administrator, the sweep
keeping the history, and the grants both ways.

## Pass 4: the one-time copy (31.10.2026)

Step 3's copy of the reports still open at the feedback service, as built:
Baylee's `baylee-feedback export-reports` writes them as JSON Lines (its
`baylee:docs/feedback.md` §"The one-time copy to Central" is the format), and
`central-service --import-reports-stdin` takes them under the migration login
(`docs/operations.md`).

- **Only open reports**, outside the service's trash; done ones stay there.
  Each keeps its id (the service's are UUID v7), its times, status, issue,
  priority and labels, its `client` object and record as the gzip they
  were, and a crash's signature made here.
- **What has no account here keeps its name in words.** Every copied
  report is filed under the official gateway, its service name as its
  label. A note is filed under the administrator the operator names, its
  first author's name before its text; a line of the old history keeps its
  time, its actor's name in its detail and its action where it reads as
  Central's (`imported` otherwise); the assignee is named in the report's
  own first line of history, since an account here cannot be guessed from a
  name there. Seen marks and saved lists stay at the service.
- **All or nothing, and once.** One transaction; the last line's count and
  SHA-256 over the lines before it must match, so a copy cut short stores
  nothing; a report whose id is here already is skipped, so running it
  again copies nothing twice.
- **The gzip travels as hex**, which Central reads without a decoder of its
  own and without a new dependency.
- **The checks are the intake's own** (`ReportIntake::validate`), the
  status open, the labels Central's, the issue within its range.
