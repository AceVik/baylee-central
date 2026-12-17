# Bughunter

## What earns the badge

The first attributable bug report received from **1 January 2027 at 00:00
in Berlin** earns a permanent Bughunter badge. Its counter is the number of
eligible submissions. The boundary is inclusive at `2026-12-31T23:00:00Z`.
The original report's database creation time decides eligibility. The
client cannot supply a date. There is no historical credit, import or
cosmetic reward.

A report counts when Central accepts its metadata. Uploading attachments,
triage, assignment, closure and marking two independent submissions as
duplicates do not change the count. One submission delivered repeatedly
earns one credit. Reports without attribution remain available through
the [existing feedback workflow](reports.md) and do not earn credit.

## Trust boundary

The official gateway may include an optional `bughunter` object on
`POST /v1/reports` for a signed-in player's `bug` submission. It contains
only `sid`, the gateway-specific session identifier from the authenticated
session, and `request_id`, a stable submission key. Each is a nonzero
16-byte JSON array. Neither is logged. The API accepts no account ID.
A report token, a registered third-party gateway and a direct submission
cannot claim a badge on behalf of an account.

Central validates the bridge credential, verifies the gateway origin,
locks the active native session and resolves the enrolled account. Admission
sessions and current ranked credentials qualify. Ranked proofs must be
unexpired and belong to the current replication generation. Revoked or
foreign sessions, AI seats, every account in `ai_players` and administrative
credentials fail attribution. The official gateway must omit attribution
for delegated and automated submissions. An invalid claim is rejected.
A missing claim follows the normal report path.

## Storage and replay

Apply migration 000066 and [runtime grants](../ops/grants.sql) before
enabling the gateway extension. The report, credit and audit entry commit
together. The service never scans existing reports for accounts. A
domain-separated SHA-256 digest of the account UUID and request identifier
on a new attributable report identifies retries. It contains no readable
account ID and is excluded from report views. While the report is retained,
a retry by that account returns the original report ID, including across
the cutoff. An unrelated account reusing an identifier cannot read or
suppress the original. Session locking serializes simultaneous deliveries.

A database routine with a fixed search path checks the filed report,
its digest, the official gateway, the session and the time boundary. Only
eligible submissions enter `central_identity.bughunter_receipts`. This ledger
stores the account UUID and a separate digest, under a different domain.
It contains no report ID, timestamp, report content, session identifier or
reporter pseudonym. The receipt primary key prevents a second credit even
after the report is purged. The ledger contains account-linked data.
Deletion of the account cascades to its receipts. Report retention remains
independent. If a pre-cutoff report has already been purged, its retry
digest is gone with it and a resubmission is treated as new.

The runtime reads `central_identity.bughunter_totals` and executes the
recorder. It cannot inspect or insert raw receipts. Startup checks those
privileges. A badge refresh reads committed totals.

## Profile protocol

The website requests `OwnBadges` and `PublicProfile` with
`X-Baylee-Badges: 2`. This presentation capability never grants access
to an account or bypasses profile privacy. Absent, duplicate and unknown
versions preserve the previous social badge vocabulary for cached clients.
The first credit adds one entry to `social_badges` with
`kind = "bug_hunter"`, `tier = "bronze"`, `count` and `next = null`.
The count increases without creating additional tiers. The invitation
dialog continues to read only Recruiter. The owner sees earned badges
through the authenticated browser session. Other visitors see them only
when the public profile is enabled.

## Verification

The design review separated credit issuance from triage and profile
permissions. The implementation uses bounded, parameterized SQL, explicit
session checks and an aggregate view. The adversarial fixtures use
synthetic accounts and reports. Run `cargo xtask gate` for validation,
redaction, badge progress and client negotiation and `cargo xtask postgres`
for migration replay, denied grants, cutoff boundaries, parallel retries,
revocation, AI exclusion, private profiles and deletion. The isolated
fixture overrides the report creation default at the boundary. The
production binary has no configurable clock override.
