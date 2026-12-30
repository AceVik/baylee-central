# Reports · original design

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

**Status: Central's part built (31.10.2026, owner's go the same day); the
website's section and the switch follow (§"Order").**
Owner decisions, 2026-10-20: reports go to
Central; clients report through their gateway, which forwards; a client signed
in nowhere reports directly; Central absorbs Baylee's feedback service. Later
the same day: the open reports move to Central, resolved ones are not
migrated, and the triage UI is reworked with quality-of-life features and
more. The owner chose transport (i), raw-body routes in `central-http`, on
the same day. This page is the design pass (security assurance pass 1).

## Today (Baylee `baylee:docs/feedback.md`)

- A signed-in client sends `POST {gateway}/reports`; the gateway adds its own
  record of the game (up to 64 MiB) and forwards to the operator's feedback
  service (`BAYLEE_FEEDBACK_URL`).
- A client signed in nowhere sends `POST {service}/client/reports` (a device
  id kept only as an HMAC, per-address and service-wide hourly allowances,
  its own record up to 4 MiB of gzip, marked `client`).
- The service also counts offline games (`/client/alive`), takes the landing
  page's contact form and serves the Impressum, and has its own triage UI
  with its own admin accounts.
- A reported **chat message** is moderation, not a bug report: it goes to the
  gateway's moderators (`POST /social/reports`) and stays there. A gateway is
  the hosting service for what is said on it.

## Proposal

1. **Central takes reports only from gateways**, under a gateway's
   credential or the bridge's. A client signed in nowhere reports to the
   official gateway's public client-report route, which forwards it marked
   `client`. Central's native boundary stays credential-only, and the per-
   address limits a public write needs already exist on the gateway; Central
   has only global budgets today (roadmap M3).
2. **Not the native wire.** A report's `client` part reaches 2 MiB (an
   embedded screenshot), a gateway's record 64 MiB; the native wire carries
   1 MiB and writes bytes as JSON numbers. Two transports fit, neither is
   the native wire:
   - **(i) raw-body routes in `central-http`** (chosen, owner 2026-10-20):
     `POST /v1/reports` (metadata and `client` JSON, bounded),
     `PUT /v1/reports/{id}/record` (the gzip as a raw body, streamed with
     its own limit and checked against its declared length and SHA-256),
     and for triage the matching reads, under a gateway's credential or a
     triage credential. New HTTP surface, so the three passes and the
     owner's review; M4's admin area needs the same routes to download a
     record, so they are not throwaway.
   - **(ii) a `central_reports` schema** in `baylee_central`, owned by
     Central's migrator and used by the feedback service under a narrow
     TLS role. No new network surface, but a cross-repository schema
     contract without a version, and Central's runtime would not use the
     reports until M4.
   The owner chose **(i)**. The routes go through the three passes of
   `docs/assurance/README.md` before their code; (ii) is not built.
3. **Central stores the gzip as it came** and never unpacks it: no new
   dependency (`flate2` stays out), no decompression bomb on the server. The
   triage UI unpacks in the browser (`DecompressionStream`) or an operator
   tool does. Body shape is checked with bounded `serde_json` types.
4. **"Cannot be manipulated" is a server-side property.** The client is AGPL
   and can be changed; Central's terms forbid connecting a modified one, and
   a report carries the client's build and commit. What Central guarantees:
   a report names the gateway it came from (authenticated, never a claim),
   whether its record is the gateway's own or a client's (`record_origin`),
   and the record's hash; a stored report never changes but for its triage
   status, every status change is audited with the admin's account id, and
   the runtime role cannot rewrite or delete one (deletion is the sweep's).
5. **Retention**, as the draft privacy policy says: a report is deleted 90
   days after it was marked done, three years after it arrived at the
   latest; a sweep runs before each read of the list. Records go with their
   report.
6. **Contact form and Impressum** move with the website: they are browser
   requests and belong behind M3's same-origin `/api`, not the native wire.
   The anonymous offline count goes the same way, or is dropped.
7. **Triage** needs admins and browser sessions (M2, M3) and the admin area
   (M4). Until then one of:
   - **(a) transitional**: the feedback service's UI keeps running and reads
     reports from Central through a loopback operator route (the pattern its
     admin console already uses for the gateway), and gateways forward to
     Central at once; or
   - **(b) all at once**: reports keep going to the feedback service until
     M2 to M4 exist, then intake, storage and triage move together.

   The owner's answer (2026-10-20) moves the open reports and reworks the
   UI, so the path is **(a)**. Order: the UI and its new triage features
   come first, in Baylee's feedback service, against its own database, with
   the new columns shaped as the Central schema below, so that the later
   move is a copy; then reports move to Central over the chosen transport
   (2), and the UI reads them there until M4 moves it into the website.
   A one-time migration copies every open report (`new`, `triaged`,
   `in_progress`) with its record and audit rows; `resolved`, `wont_fix` and
   `duplicate` are not migrated.

## Dependencies

None new for (i) or (ii): `serde_json`, `sha2`, SeaORM and the existing HTTP
stack suffice; the gzip stays opaque.

## Pass 2: the routes, the schema and the order (31.10.2026)

The owner asked for the feedback view in the website's administration,
"complete with every feature the feedback UI has, and more", and chose, on
31.10.2026, the path above (Central stores the reports; no proxy to the
feedback service) and the whole of its triage (not the official gateway's
operations console, which stays the feedback service's, as the gateway is
the operator's). This pass makes the transport (i) concrete. Nothing here
is built before the owner's go.

### Order

1. **Central** (this repository, one pull request): the schema, the intake
   routes, the triage requests, the downloads, the sweep, their tests.
   Nothing reaches it yet, so it changes nothing in production.
2. **The website** (this repository, its own pull request after #57): the
   *Feedback* section of the administration, every feature below.
3. **The switch** (Baylee, its own session, landed by the PM): the gateway
   forwards to Central instead of the feedback service; the official
   gateway takes direct client reports and forwards them marked `direct`;
   a one-time copy of the open reports, their notes and audit rows
   (`central-service --import-reports-stdin`, JSON Lines a Baylee export
   writes). The feedback service keeps its contact form, Impressum, offline
   count and gateway console until they move (point 6 above).
