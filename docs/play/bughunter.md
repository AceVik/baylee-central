# Bughunter badges

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for bughunter badges. **For** game integrators.

**In short.** Central counts eligible submissions and combines them with the reviewed baseline.

## What earns the badge

The first credit earns a permanent Bughunter badge. From **1 January 2027
at 00:00 in Berlin** (`2026-12-31T23:00:00Z`, inclusive) the counter combines
the reviewed 2026 baseline and subsequent attributable bug submissions.
For ongoing submissions the report's database creation time decides
eligibility. The client cannot supply a date.

A report counts when Central accepts its metadata. Uploading attachments,
triage, assignment, closure and marking two independent submissions as
duplicates do not change the count. One submission delivered repeatedly
earns one credit. Reports without attribution remain available through
the [existing feedback workflow](../operations/reports.md) and do not earn credit.

## Decisions

The owner (relayed by the PM) decided on 18.12.2026:

- **Privacy texts approved.** The privacy policy at version 2026-12-18
  and the website's `privacy-bughunter` section describe this page,
  with the badge and its count on a public profile. Counting attributed
  submissions rests on Art. 6(1)(b) GDPR. By the owner's choice the texts
  name no legal basis for the 2026 starting count; they describe it as it
  works: entered once, only at the player's request, never raised or
  changed, deleted only with the account ([legal texts](../../legal/README.md)).
- **Every attributed submission counts.** That is intended: a second
  report about the same bug counts too, and only a repeated delivery of
  one submission does not. The count is bounded only by the official
  gateway's report budget.
- **No export of its own.** Neither the account download nor a new
  question carries the receipts, the 2026 start count or its release
  time. The account sees their sum on its badge (`OwnAwards`); an
  Art. 15 request goes through the Impressum's contact.

## Reviewed 2026 baseline and collection

The [offline importer](bughunter-provisioning.md) accepts one reviewed
positive total per immutable Central account UUIDv7. The operator checks
human authorship, attribution, deduplication and the 2026 date range outside
the service. Central receives no report contents, aliases, evidence files
or individual assignments. The service cannot independently verify a
reviewer's decisions. Withhold ambiguous cases. A legacy account can be
added once its migration has completed. Existing totals are immutable,
so only submit a final total for each account.

The dedicated [operator role](../../ops/bughunter-importer-grants.sql) may
execute a fixed-search-path routine. It checks account enrollment, restored
credentials and completed migration and excludes all AI accounts, including
disabled ones. The role has no direct access to the account table or
baseline ledger. Import checks roll back the entire transaction. Publication
serializes with Advent and Ranked art provisioning. An exact replay adds
nothing. Conflicting totals, altered picture bytes, captions or mat framing
abort the batch, including any newly staged items.

PostgreSQL sets availability to the later of the cutoff and the import
transaction timestamp. At or after that instant the baseline contributes to
the badge and qualifies for a sleeve at one submission and a playmat at ten.
**Only the 2026 baseline qualifies for these two items.** For example, nine
reviewed credits plus one 2027 submission display ten and unlock only the
sleeve. A late baseline or catalog is visible on the next authorized read.
Neither a scheduler nor a claim request is required.

The private catalog uses the immutable Advent asset store with a separate
source and foreign keys for kind and source. The existing native
`Collection` response uses `Source::Unknown` and ordinary `image/webp`
`AssetMeta`. Its size and SHA-256 cover the default WebP containing the
poster and `BAV1` animation. Legacy reads always return that file. A separate
WebP may hold the same poster with a single `BHVC` animation. It has its own
size, SHA-256 and cache identity.

Clients with hardware AV1 decoding use the default. Clients lacking it
but supporting hardware HEVC can ask for `Variants { scope }` before any
download. The reply contains the default metadata and optional HEVC
metadata only. Choose HEVC if available, otherwise software AV1.
`AssetVariant` takes the same scope, one chosen digest and the usual offset
and cache key. The server verifies the selected digest on every page and
cache hit. It never uses the digest as a lookup outside that scope.
If an older server rejects the metadata query, use a fresh, authorized
default request before downloading anything. Do not fetch a second
representation after beginning a transfer.

Casual hosts use the matching `HostRequest::Variants` and
`HostRequest::ArtVariant` with the original game, chair, proof and slot.
Both require the same confirmed, live invitation as ordinary art reads.
Ranked seats use the equipped scope. Closing the table or losing the
grant blocks further pages, metadata and cache confirmations.
The same released entitlement authorizes owner downloads and equipment.
A database trigger also rejects premature or unearned equipment references.
Other seats receive only the existing match-scoped presentation rights.
Account deletion cascades to the baseline and its equipment references.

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

Apply migrations 000066 and 000067 and [runtime grants](../../ops/grants.sql) before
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
recorder. It can read released items through `bughunter_available`. It
cannot inspect or insert raw receipts or baselines, stage imports or read
the campaign mapping. Startup checks those privileges. A badge refresh
reads committed totals.

## Profile protocol

Since 24.12.2026 the website and the game client read the count with
everything else a player earned ([awards](../accounts/browser.md#awards)): kind
`bug_hunter` with its `count`, listed from the first credit on, without a
metal (`tier` is null) and without a next step.

The website before that requested `OwnBadges` and `PublicProfile` with
`X-Baylee-Badges: 2`, and Central still answers it. This presentation capability never grants access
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
production binary has no configurable clock override. The separate
collection fixture moves its synthetic availability times across the
database clock, races two identical publications, checks conflicting
replays, incomplete legacy enrollment and the two thresholds, and attempts
unauthorized asset reads and direct equipment inserts.

Both single-movie files share one item and one permission boundary.
Adding HEVC changes the operator pack digest and preserves the default
download digest. Approve both variants before the first import. Replay
checks reject changes to either file or removal of a variant. Only the
offline importer reads the additional container and sample headers. It
bounds box counts and timing, validates geometry against the isolated
worker's poster and accepts only self-contained video. The unit tests
exercise padding, order, duplication, truncation, invalid B-frame timing,
parameter-set mismatches and invalid picture boundaries. The
[operator check](bughunter-provisioning.md#private-catalog) verifies a private pack
through the same importer without creating entitlements and rejects damaged
copies of the optional HEVC track even alongside a valid AVIF.
