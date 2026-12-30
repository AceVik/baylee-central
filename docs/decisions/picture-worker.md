# Isolating picture conversion

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** The service hands decoding and conversion to a worker.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 7. Design for the build

### 7.1 Crates

**`central-picture`** (library and the `central-picture-worker` binary,
source-available) holds:
- `reencode(png: &[u8]) -> Result<Picture, Refusal>`, which runs
  `picture-formats.md` §3.2's checks, the decode, our area average, the
  PNG master and the AVIF (`ravif`); the worker binary calls it;
- the protocol;
- the answer checks the service uses, and the master's SHA-256 (`sha2`,
  already approved), computed in the service, never taken from the
  worker.

**Callers.**
- `central-identity` calls the worker.
- `central-postgres` stores the result.
- `central-http` serves the routes.

**Licences.** The AGPL crates (`central-api` and the others) gain types
only and never build on `central-picture`.

### 7.2 Wire: new variants only

Every answer refuses unknown fields, so no existing request or answer gains
a field. Old gateways and clients never send the new requests and so never
receive the new answers.

**For the account:**
- `Request::MyPicture` → `Response::MyPicture`, which holds:
  - `picture: Option<Picture { key: [u8; 16], side: u16, avif_bytes: u32,
    png_bytes: u32, sha256: [u8; 32], set_at: i64 }>`, where `sha256` is
    the PNG master's;
  - `notice: Option<PictureNotice { at, reason, note }>`;
  - `blocked_until: Option<i64>`.
- `Request::RemovePicture` → `Done`.
- `Request::MyPictureReports` → `Response::MyPictureReports { reports }`:
  the reports this account filed, with reason, time and state, for the
  export.

**Social:**
- `SocialRequest::Pictures { tags }` (at most 300 tags) →
  `SocialResponse::Pictures { pictures: Vec<{ tag, key }> }`.
  - Every tag outside the caller's contacts and groups spends one unit of
    the existing lookup budget (`picture-formats.md` §3.5).
  - Unknown tags, accounts without a picture and blocked pairs are simply
    absent.
- `SocialRequest::ReportPicture { tag, key, reason, note: Option<String> }`
  → `Done`.

**Administration:**
- `AdminRequest::PictureReports { state, before }`: the queue, 50 a page;
- `AdminRequest::PictureCase { account }`: the current picture, its open
  and decided reports, the notice and the block;
- `AdminRequest::DecidePicture { account, sha256, decision: Keep |
  Remove { reason, note }, block: None | Days(u16) | UntilLifted }`;
- `AdminRequest::LiftPictureBlock { account }`;
- with matching new `AdminAnswer` variants.

**On which listener:** the browser listener only. The native listener
refuses these, as it does `SetDisplayName`, until M6 (§7.8).

### 7.3 Routes and budgets

**`PUT /api/v1/picture`**, the body a raw PNG. The browser listener's
64 KiB body bound does not fit, so this is a route of its own, like the
report parts. The checks run in this order:

1. **Headers, before any byte is read:**
   - `Host` and `Origin` exact;
   - `Sec-Fetch-Site` `same-origin` when it is sent;
   - `Content-Type: image/png` exactly;
   - `X-Baylee-Central: 1`;
   - no `Authorization`;
   - the loopback proxy and the client address, as for `POST /api/v1`,
     including its place in flight;
   - `Content-Length` present and at most 2 MiB.

   `image/png` and the custom header both force a CORS preflight, which is
   never granted.
2. **The account, before any byte is read:**
   - the session cookie, with Central's terms accepted;
   - no upload block;
   - its budget: 10 uploads an hour and 30 a day, in one durable row per
     account (`picture_budgets`);
   - an upload slot: two at a time in all, one per account; otherwise
     `429`.
3. **The body**, read to `Content-Length` within 20 seconds, else `408`.
   From here the upload counts against the budget, whether it is stored or
   refused.
4. **The worker** (`picture-packages.md` §6.2), at most two at a time, as
   the socket's `MaxConnections` says; otherwise `429` after two seconds.
   - **A refusal answers `422`**, with the `Refusal` code in a small JSON
     body, so the page can say which check failed. It must not be
     `401 Rejected`: the account island reads that as an ended session and
     signs the person out.
   - **The service checks the worker's answer** before storing it
     (`picture-packages.md` §6.2):
     - the framing and the sizes;
     - the PNG master's signature and IHDR (256 × 256, 8-bit, RGB or RGBA,
       not interlaced);
     - the AVIF's top-level boxes.

     The service computes the master's SHA-256 itself.
5. **One transaction:**
   - lock the account row;
   - check the session and the block again;
   - replace the row with a new key;
   - mark open reports about the old digest `gone`.

The answer is the JSON of `Response::MyPicture`.

**The `GET` routes** are as `picture-formats.md` §3.5 describes. Other
methods on these paths answer `405`. Nothing of a body and no key is
ever logged.

### 7.4 Migration 000027

000027 is free: no branch has a migration file with that number, and
[docs/operations/postgresql.md](../operations/postgresql.md) says it "was kept … and is not used".
000024 stays reserved for the session-token line of work. If another line
lands first, this takes the number after it.

```sql
CREATE TABLE central_identity.pictures (
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    key bytea NOT NULL UNIQUE CHECK (octet_length(key) = 16),         -- independent randomness
    avif bytea NOT NULL CHECK (octet_length(avif) BETWEEN 32 AND 163840),
    png bytea NOT NULL CHECK (octet_length(png) BETWEEN 67 AND 327680),
    sha256 bytea NOT NULL CHECK (octet_length(sha256) = 32),          -- of the PNG master
    side smallint NOT NULL CHECK (side = 256),
    set_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp()
);
ALTER TABLE central_identity.pictures ALTER COLUMN avif SET STORAGE EXTERNAL;
ALTER TABLE central_identity.pictures ALTER COLUMN png SET STORAGE EXTERNAL;

CREATE TABLE central_identity.picture_reports (
    id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7()
        CHECK (pg_catalog.uuid_extract_version(id) = 7),
    account_id uuid NOT NULL REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    sha256 bytea NOT NULL CHECK (octet_length(sha256) = 32),          -- the PNG master reported
    reporter_id uuid REFERENCES central_identity.accounts(id) ON DELETE SET NULL,
    reason text NOT NULL CHECK (reason IN
        ('sexual', 'violence', 'hate', 'harassment', 'impersonation', 'private', 'other')),
    note text CHECK (char_length(note) BETWEEN 1 AND 1000),
    created_at timestamptz NOT NULL DEFAULT pg_catalog.clock_timestamp(),
    state text NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'kept', 'removed', 'gone')),
    decided_at timestamptz,
    decided_by uuid,
    CHECK ((state = 'open') = (decided_at IS NULL)),
    CHECK (reporter_id IS DISTINCT FROM account_id)
);
CREATE UNIQUE INDEX picture_reports_open
    ON central_identity.picture_reports(account_id, sha256, reporter_id) WHERE state = 'open';
CREATE INDEX picture_reports_queue ON central_identity.picture_reports(state, created_at);

CREATE TABLE central_identity.picture_notices (     -- what the person is told; one per account
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    removed_at timestamptz NOT NULL,
    reason text NOT NULL,                            -- the same closed list
    note text CHECK (char_length(note) BETWEEN 1 AND 500),
    blocked_until timestamptz                        -- NULL none, 'infinity' until lifted
);

CREATE TABLE central_identity.picture_budgets (     -- one fixed row per account
    account_id uuid PRIMARY KEY REFERENCES central_identity.accounts(id) ON DELETE CASCADE,
    hour_start timestamptz NOT NULL, hour_count smallint NOT NULL,
    day_start timestamptz NOT NULL, day_count smallint NOT NULL
);
```

**Runtime grants.** The startup check refuses any grant wider or narrower
than these:

| Table | Runtime role |
| --- | --- |
| `pictures` | `SELECT, INSERT, UPDATE (key, avif, png, sequence, sha256, side, set_at), DELETE` |
| `picture_reports` | `SELECT, INSERT, UPDATE (state, decided_at, decided_by)`, no `DELETE`: the moderation record is append-only for the runtime, as the accounts-admin design's step 8 has it |
| `picture_notices` | `SELECT, INSERT, UPDATE, DELETE` |
| `picture_budgets` | `SELECT, INSERT, UPDATE` |

**The sweep.** The operator's `--sweep-stdin` deletes decided reports past
their retention (Q8). The runtime cannot.

**Earlier binaries.** The previous binary names none of these tables, so it
runs unchanged over the migration.

### 7.5 Store and service

**Visibility** is one SQL predicate, used both by the `GET` routes and by
`SocialRequest::Pictures`. A picture is visible to:
- a signed-in account whose Central terms are accepted;
- an administrator;

unless a block exists in either direction between the viewer and the
owner. A block hides the picture between those two accounts only.

It is tested as a matrix (§7.10).

**Errors.** Every answer keeps the existing vocabulary: `Rejected`,
`Conflict`, `Busy`, `Unavailable`, `TermsRequired`. The upload route adds
its `422` refusals.

### 7.6 Reports and moderation

**Why a table of its own.** [Reports](../operations/reports.md)' bug-report table does
not fit:
- a gateway files every report there;
- the reporter is a gateway's pseudonym;
- its privacy invariant forbids joining a report to an account.

The model is the accounts-admin design's unbuilt step 8 (`account_reports`,
branch `c41/accounts-admin-design`): a category, a note of 1 to 1000
characters, open or decided, decided by an administrator, append-only for
the runtime, with the reported person told of a decision but never of who
reported. `picture_reports` has its shape, so one `/admin/reports` queue
can show both later.

What is reused:
- the administration's rules: the role checked in the acting transaction,
  a password sign-in under 30 minutes for a change, the audit written in
  the same transaction;
- the website's list-and-drawer components.

**Filing.** Since every signed-in account sees pictures, every signed-in
account can report one.
- "Report picture" sits in the menu (⋮) of a contact row, a conversation's
  head and a group member, and beside a picture shown after a lookup.
- The report holds a reason from the closed list and an optional note.
- The server records the picture's **digest** (the PNG master's), so a
  decision applies to exactly the picture that was reported, whatever the
  encoder settings.
- Refusals:
  - one's own picture: `Rejected`;
  - a picture one cannot see, or a key that is not the account's current
    one: the same `Rejected`;
  - a second open report on the same picture: `Conflict`;
  - more than 20 reports an hour, or 100 open, from one reporter: `Busy`.
- The reported person is not told of a report, only of a decision.

**Deciding (administrators, `/admin/reports`).** The queue shows the
picture through the same `GET` routes (administrators may see every
picture), the reasons with their counts, and the notes as text. For each
picture:
- **Keep:** the open reports on that digest become `kept`, audited as
  `picture.kept`.
- **Remove:**
  - the picture is deleted;
  - its reports become `removed`;
  - a notice is written with a reason from the list and an optional
    sentence of at most 500 characters, shown to the person;
  - optionally, uploads are blocked for N days or until lifted;
  - the audit records `picture.removed`, plus `picture.blocked` when a
    block was set.
- **Lift a block:** audited as `picture.unblocked`.

Every decision needs the fresh password, and `audit_events.detail` holds
reason codes only.

**If the person replaced the picture before a decision**, its reports read
`gone`. The administrator then judges the current picture, or blocks if the
pattern repeats.

**What the person sees** on the profile page: "An administrator removed
your profile picture on {date}. Reason: {reason}. {note} If you think this
is wrong, write to us: {the legal notice's contact}." When a block is set:
"You can choose a new picture from {date}." Terms §6 promises the "why"
and the "how to object". Whether these sentences meet any legal duty (the
DSA's statement of reasons, for instance) is the owner's question; this
document makes no such claim.

Q6 to Q8 settle what a report holds, what removal does and how long
decided reports are kept.

### 7.7 Website

**The profile page** (`islands/account.rs`, a new `islands/picture.rs`)
gains a "Profile picture" card:
- the picture at 128 CSS pixels, or the initials avatar;
- "Choose a picture…": a file input accepting `image/*`, then the cropper
  of `picture-formats.md` §2.1, working on the decoded bitmap, with a live
  preview in a `<canvas>`;
- "Save", which sends the `PUT` with `fetch`;
- "Remove picture", behind a confirmation;
- the notice and the block of §7.6, when there are any;
- a line: "Every signed-in player can see your picture. Your browser sends
  a square copy without the photo's details (place, camera, time)."

**Errors** are named: too large, cannot be opened in this browser, each
`422` refusal, `Busy` ("try again in a moment" or "later today"), blocked
until a date.

**Behaviour:**
- keyboard: arrows move the square, Shift takes larger steps, a range
  input zooms;
- a live region announces each step;
- no hover that moves or resizes anything.

**Where pictures are drawn.** `islands/chat/talk.rs`'s `avatar()` draws
every avatar today: the signed-in person on the chat's side, contact rows,
conversation heads and group members. It gains an optional key and draws
`picture-formats.md` §3.5's `<picture>` inside the same circle. It falls
back to the initials when there is no picture or the image fails. The chat
fetches keys with `SocialRequest::Pictures` beside its contact snapshot.

Also:
- a lookup by exact tag shows the picture;
- the administration's account page and the report queue show it;
- the export section offers the PNG master and the report list
  (`picture-formats.md` §3.6).

**CSP.** The `Content-Security-Policy` header gains `blob:` in `img-src`.
A CSP cannot limit `blob:` to SVG.
- The site sends it on the profile page only.
- The page uses it only to decode an SVG the person chose: a `blob:`
  address made from that file, revoked once it is drawn.
- No inline script, no `data:`.

**What is added:**
- web-sys features `CanvasRenderingContext2d`, `File`, `FileList`,
  `ImageBitmap`, `ImageBitmapOptions` and `ImageOrientation`, to be
  approved with the packages;
- small header readers in the islands' WebAssembly for PNG, JPEG, GIF, WebP
  and BMP dimensions (`picture-formats.md` §3.1);
- texts in every language the site has.

### 7.8 Later, not in this step

**The native client (M6).** The native wire carries 1 MiB and writes bytes
as JSON numbers, so the client needs a raw route on the native listener:
`PUT /v1/picture`, with the bearer and the same checks. The client converts
the person's file to the PNG with its own `image` 0.25.10, which Baylee
already links. That is Baylee's graph, not Central's.

**Gateways.** Pictures for gateways would be a new request,
`GatewayPicture { lease, purpose }`, under `GatewayProfile`'s lease check.
Today a gateway learns the name and tag of whoever signs in there; it would
learn their picture too, and a gateway is a stranger's server. Q4 asks
whether that is wanted.

### 7.9 Privacy notice and threat model (drafts)

The privacy notice, in English; the binding German is the owner's:

> **§3** – **Profile picture (optional):** a square picture you choose.
> Your browser makes a copy of it without the photo's details (such as
> place, camera or time); we turn that copy into a 256 × 256 pixel AVIF
> and PNG picture that holds nothing else, and keep it with its fingerprint
> and the time you set it – to show your account. Every signed-in user of
> Baylee Central and our administrators can see it. *Art. 6(1)(b) GDPR*
>
> **§3** (added to "Reports about content or accounts, moderation
> decisions") – A report about a profile picture holds the reporting
> account, the picture's fingerprint, the reason and the note written; the
> reported person is not told who reported it.
>
> **§6** – Other users: everyone signed in to Baylee Central can see your
> profile picture.
>
> **§7** – A profile picture is kept until you replace or remove it, an
> administrator removes it, or you delete your account; it is then deleted
> at once.

The privacy policy needs a new version before this goes live. Its words
"(a profile picture will follow)" go.

A new row for the [threat model](../security/threat-model.md):

| Threat | Required control | Evidence before release |
| --- | --- | --- |
| A profile picture: a hostile file, a decompression bomb, a polyglot, hidden metadata, a bug in the decoder or the AVIF encoder, offensive content | The browser converts to a square PNG; Central takes only that, up to 2 MiB and 256–1024 px a side, with its header checked by our code before decoding. Decoding (`png`, which forbids unsafe) and encoding (`rav1e` without assembly) run in a fresh process per upload with no secrets, no network, and bounded memory and time. The service checks the answer's framing and headers and computes the digest itself. The output is made from pixels only. Pictures are served same-origin under random keys with `nosniff`, a sandbox CSP and CORP, to signed-in accounts only. Reports, and administrators' removal with a reason | The hostile-file tests and mutation tests of §7.10, the worker's crash, hang and oversized-answer tests, the unit's sandbox check, the visibility matrix, the routes' headers |

What remains, stated for Q5: a worker that an exploit took over still
chooses the bytes Central serves to every signed-in browser. The service
checks framing and headers, not the content. Those bytes reach browsers as
`image/avif` or `image/png` with `nosniff`, where only the browser's own
image decoders read them. The in-process alternative has the same exposure,
and the database password besides.

### 7.10 Tests, with hostile files on every input path

**The page** (unit tests; Playwright on desktop and Pixel 7, and on WebKit
and Firefox where the test setup allows):
- a JPEG with EXIF orientation;
- CMYK and progressive JPEG;
- 16-bit and palette PNGs with `tRNS`;
- animated GIF, WebP, AVIF and APNG, giving their first frame;
- SVG with a script, an external `href`, a huge `viewBox`, and an entity
  bomb;
- a 30,000² PNG and JPEG in a small file, refused from the header;
- HTML renamed to `.png`;
- an empty file, and one of 26 MiB;
- HEIC on WebKit;
- the hardened-browser text;
- no CSP violation;
- the stored AVIF and PNG decode in the browser, at 256 × 256. Central
  links no AVIF decoder, so this is where the AVIF is decoded again.

**`central-picture`, the PNG path:**
- *Accepted:*
  - every colour type and bit depth: grey 1, 2, 4, 8 and 16; grey with
    alpha 8 and 16; RGB 8 and 16; RGBA 8 and 16; palette 1, 2, 4 and 8,
    with and without `tRNS`;
  - interlaced input;
  - sides 256, 257, 511, 512 and 1024.
- *Refused before decoding:* not a PNG; IHDR not first or not 13 bytes
  long; a side of 0, 255 or 1025; not square; an invalid depth and colour
  pair; compression or filter other than 0; interlace above 1; `acTL`.
- *Refused while decoding:*
  - a CRC error in any chunk;
  - every prefix of a valid file;
  - a bad zlib header or Adler-32;
  - too little image data;
  - a palette image without PLTE, or a `tRNS` of the wrong length.
- *Bounded, each within a time bound:* the IDAT and zTXt bombs of
  `picture-formats.md` §3.2; `iCCP` bombs; `eXIf`, script text and bytes
  after IEND absent from the output.

**`central-picture`, the outputs:**
- the PNG master: 256 × 256, decodes again to the same pixels (the round
  trip), holds only IHDR, IDAT and IEND, is RGB when opaque and RGBA
  otherwise, has colour 0 under alpha 0, is the same bytes twice, and gives
  itself back when processed again;
- the scaler averages exactly: a checkerboard becomes even grey, and halves
  stay halves;
- the AVIF, for noise, transparent, white, checkerboards and extreme alpha
  at 256²: within its column bound, with the boxes of `picture-formats.md`
  §3.3 and no Exif, XMP or ICC.

**Mutation testing without a new dependency:**
- seeded mutations of valid and hostile PNGs in `cargo test`: fixed seeds
  and an xorshift in the test code; byte flips, insertions, deletions and
  chunk-length edits, with CRCs corrected so the mutations reach the
  decoder;
- each case ends in a refusal or a valid answer, never a panic, within a
  time bound;
- `cargo xtask picture-fuzz --seconds N` runs the same loop for longer.

Coverage-guided fuzzing would need `cargo-fuzz` and libFuzzer, which is a
tool decision. The worker reads standard input, so an external fuzzer (such
as AFL++ in its binary-only mode) can drive the release binary in a
separate environment without changing the build.

**The worker and its protocol:**
- a length prefix that lies, a truncated frame, an oversized frame;
- a worker that crashes, hangs, or answers too much or malformed (a test
  stand-in), each giving a refusal and a killed process;
- the environment cleared;
- the service's own digest, and its answer checks;
- on Linux CI, `systemd-analyze security` on the unit, as a check that it
  says what `picture-packages.md` §6.2 says.

**`central-http`:**
- every header refusal happens before the body is read and before any slot
  is taken;
- `Content-Length` missing or too large; a slow body (`408`); a body of
  the wrong length; another content type;
- the `422` refusals;
- `GET` without a cookie, blocked, and with an unknown key: all the same
  `404`;
- the answer's headers byte for byte;
- `HEAD` and other methods `405`;
- the `GET` budget, apart from `POST /api/v1`'s places.

**`central-postgres` fixture:**
- set, replace and remove; a new key each time, and the old key `404`;
- the visibility matrix: self, any signed-in account, blocked either way,
  administrator, signed out;
- `Pictures`: the lookup budget spent per tag outside contacts and groups;
- reports: one's own refused; not visible refused with the same answer as
  unknown; a duplicate open report `Conflict`; the rate `Busy`;
- decisions: only with a fresh password; the exact audit rows; `gone` on
  replacement;
- a block that refuses uploads until its end, and lifting it;
- deletion: the cascade, and `SET NULL` so no row names the account;
- the export answers;
- the grants, both ways;
- the sweep;
- the previous binary over the migrated schema.

**Gates:** `cargo xtask gate`, `policy`, `postgres`, `smoke` and
`secrets`, `cargo deny check` and `cargo audit --deny warnings`.

### 7.11 Order


1. The owner's answers and acceptance.
2. The next design round: the exact routes, schema, grants, wire, worker
   protocol and units. Then the implementation and adversarial passes.
3. `central-picture` with the worker and its tests.
4. The migration, store, service, routes and administration.
5. The website.
6. The units and the operations notes.
7. The privacy policy's new version.
8. M6: the native route and the client's own conversion to PNG.

Then the docs: web accounts, administration, the threat model's
"Upload parser compromise" row, `docs/operations/postgresql.md`,
`operations.md`, `docs/history/status.md` and the roadmap.
