# Importing reviewed Bughunter totals

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for importing reviewed Bughunter totals. **For** operators.

**In short.** An offline import records reviewed credit and the signed rewards.

Only a designated operator can stage the manually verified 2026 human
account totals and the private pair of rewards. The command has no HTTP
route. It never accepts raw reports, reporter pseudonyms, contact data,
display names, tags, session credentials or a report-to-account mapping.
Keep the reviewed totals, the artwork and the catalog outside the checkout,
builds, public hosting and logs.

## Prepare the operator

1. Apply Central's migrations through 000068. Have the DBA create the restricted
   `central_bughunter_importer` NOLOGIN role. As schema owner, apply
   `ops/bughunter-importer-grants.sql` and grant the role to a dedicated
   minimally privileged login with database CONNECT. Reapply these grants
   after upgrading an existing operator to migration 000068. Only this
   operator may insert HEVC bytes. It can read back sizes and digests for
   replay checks, never the payloads. Keep that role separate
   from service, bridge, migration and regular campaign logins. Exclude
   parameters, statement bodies and private errors from database and audit
   logs, including during a check. Restrict replicas, WAL and backups too.
2. Use a trusted installation of `central-service` with its matching
   `central-picture-worker` next to it. Use a private, operator-owned pack
   directory with no concurrent writers, following the
   [Advent directory safeguards](advent-provisioning.md).
3. Enter a total only for an account whose holder asked for a starting
   count (the privacy policy says so; owner, 18.12.2026). Review only
   independently confirmed human account totals. Deduplicate
   technical retries before summing. Send one final total per account for
   2026. Defer accounts still awaiting restoration or enrollment.
   A second batch can add accounts but cannot increment or overwrite
   previous totals.

## Check and apply

Use the protected operator pipe to feed two consecutive UTF-8 JSON objects
to standard input, then close the pipe. Keep credentials and records out of
arguments, environment variables, history and temporary files.

* The first object (at most 128 KiB) has `database` in the
  [Advent TLS settings format](advent-provisioning.md) and an optional
  `pack_root` absolute directory path. Reserve `loopback_fixture` for
  disposable local databases.
* The second object (at most 12 MiB) has integer `year` equal to 2026 and a
  `totals` array with at most 100,000 objects. Each contains only `account_id`
  (the immutable lowercase hyphenated Central UUIDv7) and `count` (an integer
  from 1 through 4,294,967,295). Omit `pack_root` for a totals-only run or
  send an empty array to stage only the pair. At least one must be supplied.

Run `central-service --bughunter-2026-check-stdin` first. It validates the
whole input with the target database role and rolls back the transaction.
Review the aggregate result. Then send the same approved input to
`central-service --bughunter-2026-import-stdin`. This mode commits the
entire batch atomically. Both modes repeat all checks. A failed or uncertain
run can be retried with identical input. Conflicting totals or catalog slots
fail the batch. Diagnostics omit accounts, titles, paths and database errors.
Remove the dedicated login's role when provisioning is complete.

## Private catalog

The pack root contains `catalog.json` (up to 64 KiB), with two required
image objects named `sleeve` and `playmat`. Each has a relative `path`, the
lowercase hexadecimal `sha256` of the **entire** file, and a `title` with
`de` and `en` fields. Only the playmat may include
[`mat_framing`](advent-provisioning.md#optional-playmat-composition).
Use distinct, privately approved assets.

Each file is at most 16 MiB including **all** embedded animations. Use one
ordinary VP8 or VP8L WebP still, then exactly one RIFF `BAV1` chunk
containing an AVIF sequence with major brand `avis`. Optionally append
one final `BHVC` chunk containing the same loop in HEVC. Update the RIFF
size and zero-pad each odd chunk length. The still and every animation
must measure 750 × 1050 for the sleeve and 1800 × 720 for the playmat.
Encode 240 frames at 30 fps in 8-bit 4:2:0 with BT.709 matrix. In AVIF the
primaries and transfer may be BT.709 or unspecified.

The optional HEVC file uses the FFmpeg fast-start MP4 layout with one
self-contained `hvc1` Main video track, progressive scan, BT.709 primaries,
transfer and matrix, and limited range. Use four-byte NAL lengths, one
slice per sample, one initial IDR and a single closed GOP. Keep the VPS,
SPS and PPS in `hvcC` and disable encoder information SEI. Use B frames,
the FFmpeg composition offsets and a single edit so that every presentation
time occurs exactly once and display order differs from decode order by
at most 15 frames. Include no audio or other tracks.

The isolated worker decodes the reconstructed still. The operator command
checks sequence headers, dimensions, timing, media offsets and sample
boundaries. It does not decode video or establish that two tracks depict
the same scene. Verify complete playback, visual quality, alignment and the
loop transition separately before approving the full-file digests.

The combined file is only for the offline operator. Import reconstructs
one WebP with the poster and `BAV1`, plus an optional separate WebP with
that poster and `BHVC`. Each has a corrected RIFF size, the original
compressed movie bytes, an independent length and SHA-256. A default
AVIF-only file remains byte-identical. An authorized client requests
only one representation. Select both variants before initial publication.
Changing, adding or removing a variant later fails the immutable replay
check, even when the default digest still matches.

To check an approved catalog and its worker offline without a database,
set `BAYLEE_E2E_COSMETICS` to the absolute pack directory for the ignored
test only. To compare a combined pack with the approved AVIF-only originals,
set `BAYLEE_E2E_COSMETICS_BASELINE` to that second absolute directory.
The test checks the default files byte for byte and validates each
standalone HEVC carrier. Run these commands in the same profile and target
directory.

```text
cargo build -p central-picture-codec --bin central-picture-worker
cargo test -p central-service --bin central-service advent_import::bughunter::tests::operator_approved_catalog -- --ignored --exact
```

Staging does not release rewards early. At 2026-12-31 23:00 UTC
(2027-01-01 00:00 in Berlin), Central's clock enables authorized inventory
delivery of the sleeve at one credited report and the playmat at ten.
Reports submitted in 2027 or later can increase the overall account count.
Only the reviewed 2026 total qualifies for this particular pair.
