# Picture formats and codecs

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** The input formats, encoders and scaler used to produce the two still images.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 1. What the answers mean for the design

**"Alles was HTML5 fähig ist."** Two readings are possible:
- the browser may open the file (design A);
- the server must parse it (design B).

Both reach the outcome the owner names: Central ends up with a modern format
it made itself.

They differ in mechanism. In A the original is never uploaded: the server
converts a lossless PNG of what the browser showed, not the original file.
If "the server converts it" is meant literally, that is the owner's call
(Q1). §2 compares the two honestly.

**"Besonders gut überprüfen und testen."**
- §2 to §5 report what was run.
- `picture-animation.md` §9 separates the verified, the assumed and the
  unmeasured.
- `picture-worker.md` §7.10 lists a hostile-file test for every input
  path.

**"Sehr schnelle stabile und gepflegte Crates auf der neusten Version."**
- Every package is at the newest release its dependents allow:
  `cargo update --dry-run --verbose` moves none of them. Where a newer
  major version exists, such as `rand` 0.10, a dependent's requirement holds
  it back.
- The cost of that in this workspace is spelled out in `picture-packages.md`
  §5.4.
- One concrete reason against "newest" is reported rather than acted on:
  `crc32fast` 1.5.5 (Q2).

**"Alle."** I read it as every signed-in account. Signed-out visitors and
gateways are a further step that the answer does not settle (Q4).

## 2. Design A against design B

### 2.1 Design A: the browser converts, the server checks

1. The page opens the chosen file with `createImageBitmap(file, {
   imageOrientation: "from-image" })`. If that fails, as it does for SVG,
   it uses an `<img>` with a `blob:` address of the file.
2. The person places a square: by dragging, with the arrow keys, and with a
   zoom slider.
3. The page draws the square on a canvas of 512 px, or of the square's own
   size if smaller but at least 256, and uploads `canvas.toBlob("image/png")`.
4. Central checks that PNG (§3.2), decodes it, scales it to 256 × 256, and
   writes the AVIF and the PNG master (§3.3).

**Checked in a browser on 12.11.2026.** A loopback page in the desktop
app's browser pane (Chromium 156) showed:
- a JPEG with EXIF orientation 6 (300 × 200 stored) came out of
  `createImageBitmap` as 200 × 300, so the orientation was applied;
- `toBlob("image/png")` gave an 8-bit, RGBA (colour type 6),
  non-interlaced PNG for every input, the opaque JPEG included;
- an AVIF and an animated WebP decoded to a still;
- `createImageBitmap` refused an SVG, but the `<img>` and `blob:` path drew
  it, the canvas was not tainted, and the script inside the SVG did not run.

Firefox and WebKit were not checked. Their behaviour, and canvas read-back
in hardened browsers, are assumptions for the end-to-end tests
(`picture-animation.md` §9).

**What A costs:**
- **The site's CSP gains `blob:` in `img-src`**, sent on the profile page
  only. A CSP cannot limit it to SVG; the page uses it only for SVG. It makes a
  `blob:` address from the file the person chose, draws it, and revokes
  it. An SVG drawn through `<img>` runs no script and loads nothing from
  elsewhere.
- **Hardened browsers.** Firefox with `resistFingerprinting` and Tor
  Browser ask before a page may read a canvas, and give a blank picture
  without permission; Brave and Safari add faint noise. This comes from
  those browsers' documentation and was not run. The page says so, and the
  person sees the stored picture straight after saving.
- **The native client (M6) must produce the PNG itself.** Baylee already
  links `image` 0.25.10.
- **Colour.** The browser manages it (assumed for canvas drawing). Central
  treats the PNG as sRGB.

### 2.2 Design B: the server decodes every format

Each format's decoder was resolved against the repository's lock in the
scratch copy, newest versions, with `cargo deny` and `cargo audit` run on
each:

| Format | Decoder | New packages | Unsafe in source (sites) | Native code | Gate |
| --- | --- | ---: | --- | --- | --- |
| PNG | `png` 0.18.1 | 9 | `png` and `fdeflate` forbid; the SIMD checksums have 23 + 36 | none | `miniz_oxide` duplicate |
| JPEG | `zune-jpeg` 0.5.15 (scalar only if used directly; `image` turns SIMD on) | 2 | 79 sites, none compiled without `x86` and `neon` | none | `zune-core` 0.5.3's packaged commit is not on GitHub (checked 12.11.2026) |
| GIF | `gif` 0.14.2 | 3 (`gif`, `weezl`, `color_quant`) | 0; `gif` and `weezl` forbid | none | passes |
| WebP | `image-webp` 0.2.4 | 3 | 0, forbid | none | passes |
| BMP, ICO | `image` 0.25.10 (bmp, ico) | 14 | `image` 8, `bytemuck` 348, `moxcms` 344, `pxfm` 224 | none | `miniz_oxide` duplicate |
| AVIF (`image`'s `avif-native`) | `dav1d` 0.11.1, `dav1d-sys` 0.8.3, `mp4parse` 0.17.0 | 19 | `dav1d` 49, `fallible_collections` 127, `hashbrown` 0.13 232 | **the system's libdav1d (C and assembly)**, found through pkg-config and at least 1.3.0; CVE-2024-1580 (memory corruption, fixed in 1.4.0) | MPL-2.0 (`mp4parse`), `Apache-2.0 WITH LLVM-exception`, `hashbrown` duplicate |
| AVIF, the alternative | `rav1d` 1.1.0, a Rust port of dav1d | 11 | `rav1d` 497 in 33 files; `zerocopy` 0.7 114 | 91 assembly files (on by default; nasm on x86-64) | BSD-2-Clause, CC0, `strum` duplicate |
| SVG | `resvg` 0.50.0 without default features | 28 | `tiny-skia` 151 (SIMD), `euclid` 44, `rgb` 77 | none | BSD-2-Clause (`arrayref`), `roxmltree` duplicate |
| SVG with defaults (text, system fonts, svgz, embedded rasters) | `resvg` 0.50.0 | 48 | adds `memmap2` 142 and about 240,000 lines of font code (`read-fonts`, `skrifa`, `harfrust`) | none | as above |
| HEIC, JPEG XL, TIFF | Safari only | — | — | libheif and libde265 are C | not considered |

All of them together (`image` with png, jpeg, gif, webp, bmp, ico, avif and
avif-native, plus `resvg` with defaults):
- 98 new packages, and 12 approved packages gaining features;
- `cargo deny` fails on eight duplicates and seven licences;
- one system C library to install and keep patched.

`cargo audit` reports nothing for any of these graphs.

**SVG in B.**
- Central would never serve SVG; it would rasterise it.
- That is an XML parser, a CSS parser, path and filter rendering, and
  optionally fonts, all fed by strangers' bytes.
- Filters and blurs can cost seconds of CPU, so only a timeout bounds them.
- External references (images, fonts, `href`) must be refused, and gzip
  (`svgz`) brings decompression bombs.

In design A the browser does this, in its own sandbox, for the person's own
file.

### 2.3 Comparison and recommendation

| | A: the browser converts | B: the server decodes everything |
| --- | --- | --- |
| Formats a person can use | whatever their browser shows, Safari's HEIC and JPEG XL included | only what Central compiles in |
| Parsers on strangers' bytes at Central | PNG only (`png` and `fdeflate`, both forbid unsafe) | eight or more formats, including SVG and AV1 |
| Native code at Central | none | libdav1d (C, assembly), or `rav1d`'s assembly |
| New packages | 46 (42 built) | about 98 for decoding and encoding |
| Gate changes | 4 licence exceptions, 6 skips, `paste` widened | more, plus MPL-2.0 and a system library |
| Location and camera data reach Central | never | always, then stripped |
| Depends on the browser | yes (orientation, canvas, hardened browsers) | no |
| The literal "the server converts" | from a lossless PNG of what the browser showed | from the original |

**Recommendation: A.** It meets the owner's security demand best: the only
parser Central exposes is one that forbids unsafe, and the original's
metadata never arrives. It covers more formats than B could. Q1 asks the
owner to confirm.

## 3. Requirements (design A)

### 3.1 What a person can choose

- **The file:** any file the browser opens as a picture, up to 25 MiB. That
  bound only protects the person's own device.
  - The picker offers `image/*`.
  - The page tries `createImageBitmap`, then the `<img>` and `blob:` path.
  - Failing both, it says that this browser cannot open the file.
- **Animation:** an animated GIF, WebP, AVIF or APNG becomes its first
  frame (an animated WebP was checked).
- **Huge files:** where the page can read the dimensions from the header
  first (PNG, JPEG, GIF, WebP, BMP, with small parsers of our own in the
  islands' WebAssembly), it refuses sides above 16,384 before decoding.
  Elsewhere the browser's own limits apply.

### 3.2 What Central accepts

**The request.** A square PNG, 256 to 1024 px a side:
- `Content-Type: image/png`;
- `Content-Length` of at most 2 MiB;
- the whole body within 20 seconds.

**Checks of our own, before the decoder runs:** the signature; IHDR first,
13 bytes long; equal sides; a valid depth and colour pair; compression 0,
filter 0, interlace 0 or 1.

**The decoder** (`png` 0.18.1):
- `Limits { bytes: 16 MiB }`;
- text and ICC chunks skipped unread;
- `acTL` (an animated PNG) refused;
- the first frame only, normalised to 8 bits;
- CRCs and the Adler-32 checked.

**Possible tightening.** Every browser checked so far emits 8-bit RGBA
without interlacing, so Central could accept only that. It does not yet:
it keeps accepting every valid PNG until the end-to-end tests show what
Firefox and WebKit emit. The native client would have to emit the same
narrow form.

**Bounds, measured** with a probe of `png` 0.18.1 on this Mac, on synthetic
hostile files:

| File | Result | Peak memory |
| --- | --- | ---: |
| IHDR 1024², an IDAT inflating to about 400 MB (398 KB file) | decoded to the picture's size; the rest never read; 1.5 ms | 11.4 MB |
| a valid 256² with a zTXt inflating to about 400 MB | chunk skipped unread | 3.3 MB |
| IHDR 100,000 × 100,000 | refused before any pixel buffer | 1.8 MB |
| `acTL` before IDAT (an animated PNG) | refused | 1.9 MB |
| a valid PNG followed by an HTML document | output byte-identical to the same picture without it | 2.9 MB |
| `eXIf` and a `tEXt` holding `<script>` | output byte-identical to the same picture without them | 3.2 MB |
| one bit changed in IDAT's CRC | refused (CRC error) | 2.4 MB |
| cut in half | refused (unexpected end) | 2.1 MB |

Every output held exactly IHDR, IDAT and IEND. A macOS input carried
`sRGB`, `eXIf`, `pHYs` and `iTXt`, and none of them survived.

### 3.3 What Central makes

**Scaling.** Exact area averaging from the upload's side to 256 × 256,
weighted by alpha, in safe Rust of our own (about 50 lines). A 512 → 256
scale took 0.9 ms. A fully transparent pixel's colour becomes 0, so nothing
hides under transparency.

**The PNG master and fallback.**
- 256 × 256, 8-bit; RGB when opaque, RGBA otherwise.
- Only the chunks IHDR, IDAT and IEND.
- Written with `Compression::High`.
- It is deterministic: the same pixels always give the same bytes.
- **Its SHA-256 identifies the picture.** Reports and re-upload checks then
  survive a change of encoder or setting.

**The AVIF.**
- `ravif` at quality 80 and speed 8, 8-bit, with alpha as an auxiliary
  item.
- Measured output boxes: `ftyp`, `meta` (`hdlr`, `pitm`, `iloc`, `iinf` with
  `av01` items, `iprp` with `ispe`, `av1C`, `pixi`, and `auxC` for alpha),
  `mdat`.
- No Exif, XMP or ICC item, and no `colr` box.
- The speed and quality are constants with their reasons beside them; §4.2
  has the table they were chosen from.

**Colour.** Pixels are taken as sRGB, and Central does no colour
management.

**Sizes for six sample photos.**

| | AVIF at speed 8 | PNG master | together |
| --- | --- | --- | --- |
| photos | 6–16 KB | 100–143 KB | about 120–160 KB per picture |
| worst case (noise) | 87 KB | about 263 KB | |

10,000 pictures take about 1.4 GB.

### 3.4 Where it is stored

**In PostgreSQL**, like everything else Central keeps: one row per account.
- The AVIF, at most 160 KiB.
- The PNG master, at most 320 KiB, with `STORAGE EXTERNAL` on both columns.
- The master's SHA-256, the side, and when it was set.
- **A key of 16 random bytes** that names it in URLs. It comes from
  independent randomness, not a UUIDv7, and is new at every upload.

Nothing of the upload itself is kept.

### 3.5 Who sees it, and how it is served

**"Alle"** means:
- every signed-in account whose Central terms are accepted;
- administrators.

Recommended against (Q4):
- **signed-out visitors**, because no page shows a signed-out visitor a
  person, and public URLs would let anyone collect pictures without an
  account;
- **gateways**, because a gateway is a stranger's server and would learn
  the picture of everyone who signs in there; that is in-game avatars,
  later work in Baylee.

**Privacy.** A display name and tag are public within Central already, but
a picture is more personal: it may show a face. Registration is open, so
"every signed-in account" is close to "anyone who registers". The page says
so beside the upload button, and the privacy notice says so too
(`picture-worker.md` §7.9).

**Enumeration.**
- The URL names a random key, never the account id or the tag.
- Tags are dense (from 0x1000 up), so a URL built from the tag could be
  crawled in an afternoon.
- A key is learned only from answers that name an account already: one's
  contacts, groups and chats, a lookup by exact tag, and the
  administration.
- Every tag outside the caller's contacts and groups counts against the
  existing lookup budget (120 an hour per account). Collecting pictures is
  then exactly as hard as collecting names is today.

**The routes:** `GET /api/v1/pictures/{key}.avif` and
`GET /api/v1/pictures/{key}.png` on the browser listener. They check:
- `Host` exact;
- `Sec-Fetch-Site` `same-origin` when it is sent;
- no `Authorization` header;
- the `__Host-central` cookie of a live session with the terms accepted.

Every refusal is the same `404`, so a key's existence is never confirmed.
Their own budget is 16 requests in flight and 600 a minute per address. The
page draws:

```html
<picture>
  <source type="image/avif" srcset="/api/v1/pictures/{key}.avif">
  <img src="/api/v1/pictures/{key}.png" alt="" loading="lazy">
</picture>
```

So the browser picks the format and no `Vary: Accept` is needed.

**Answer headers:**
- `Content-Type` (`image/avif` or `image/png`) and `Content-Length`;
- `X-Content-Type-Options: nosniff`;
- `Content-Security-Policy: default-src 'none'; sandbox`;
- `Cross-Origin-Resource-Policy: same-origin`;
- `Content-Disposition: inline`;
- `Cache-Control: private, max-age=3600`, and `ETag` set to the digest;
- `Referrer-Policy: no-referrer`.

No cookie is set and no CORS header is sent.

**Removal and deletion take effect at once.**
- The row goes, so both URLs answer `404` to everyone at once.
- A browser that already showed the picture may keep it for up to an hour.
  There is no shared cache and no CDN.
- A new upload makes a new key, so old URLs never show the new picture.

**Fallback reach.** caniuse data, updated 11.11.2026:
- AVIF is supported by 96.69 % of tracked usage, against 97.57 % for PNG
  with alpha, so about one viewer in a hundred gets the PNG;
- browsers without AVIF include Edge before 121 (January 2024), Safari
  before 16.4 on macOS and 16.0 on iOS, Chrome before 85 and Firefox
  before 93.

### 3.6 Account deletion and export

**Removal.** `RemovePicture` deletes the row, and both URLs answer `404`
at once.

**Account deletion.** `ON DELETE CASCADE` takes the picture, the reports
about it, its notice and its budget row. Reports the account filed lose
their reporter (`ON DELETE SET NULL`), so no row names the deleted account,
which is [account deletion](../accounts/account-deletion.md)'s test.

**Export.** `AccountExport` is unchanged, because answers refuse unknown
fields. The export page adds:
- the PNG master;
- the facts from `MyPicture`;
- the reports this account filed, from `MyPictureReports`.

Reports about one's own picture are not exported with their reporters
(GDPR Art. 15(4)). The person was told of every removal and its reason
(`picture-worker.md` §7.6). Whether that suffices is the owner's legal
question.

## 4. The output encoders and the scaler

### 4.1 AVIF encoders that exist in Rust now

| Candidate | Newest | Licence | Native code | Verdict |
| --- | --- | --- | --- | --- |
| `ravif` 0.13.0 with `rav1e` 0.8.1 | 19.01.2026 and 16.06.2025 | BSD-3-Clause and BSD-2-Clause | none with `asm` off; with it, 94 assembly files (nasm on x86-64, `cc` on aarch64) | **chosen** |
| `gamut-avif` 2.0.0 | 16.10.2026; releases since June 2026 | MIT OR Apache-2.0 | none; forbids unsafe, but `gamut-codec-abi` has 84 sites (an FFI seam for foreign backends) | 8 packages and no gate change, but 1.3–1.5 s of CPU per picture at its fastest setting and 5–12 s at its default, against `rav1e`'s 0.17–0.25 s. 11–27 KB at its "quality 80", about 1.7× `rav1e`'s bytes (the two quality scales are not calibrated against each other). Five months of releases, one maintainer |
| `zenavif` 0.1.6 and `zenravif` 0.1.3 | April and May 2026 | **AGPL-3.0-only** or commercial | — | out: an AGPL crate cannot enter source-available crates (LICENSE.md §6) |
| `libavif` 0.14.0, `avif-rs`, `modernimage` | — | — | C (libavif with libaom, SVT-AV1 or dav1d) | out: native code |
| `image`'s `avif` feature | — | — | — | the same `ravif`, wrapped in `image` and its other packages |

`gamut-avif` was measured the same way: the six photos, quality 80, on
this Mac. It is the safest-looking newcomer, but not yet "very fast and
stable". It is worth a look again in a year.

### 4.2 `ravif` and `rav1e`, measured

**Conditions.** A probe outside the repository, `default-features =
false`, so `asm` and `threading` are off unless stated. Six 512² photos,
scaled to 256², quality 80. Times are CPU (user) seconds: the machine was
under a load average of about 20 while measuring, which inflates wall times.
The encoder ran on one thread: `user` ≤ `real` throughout, and a sampled
thread count never exceeded one (`picture-packages.md` §6.2).

| Speed | Output bytes (6 photos) | CPU per picture | Noise with alpha: bytes, CPU, peak memory |
| ---: | --- | --- | --- |
| 10 | 8,109–18,205 | 0.05–0.06 s | 89,804 B, 0.10 s, 11.7 MB |
| 8 | 6,165–16,377 | 0.17–0.25 s | 86,741 B, 0.36–0.39 s, 14–15 MB |
| 6 | 5,829–16,052 | 0.22–0.35 s | 86,741 B, 0.40 s, 13.3 MB |
| 4 | 5,215–15,459 | about 0.5–0.8 s (wall) | not run |

**Other inputs** at speed 8:
- fully transparent: 707 B;
- white: 421 B;
- a 1 px checkerboard: 409 B.

**The output is valid.** macOS's ImageIO decoded the files, and so did the
browser in §2.1.

**`rav1e`'s assembly** (`asm`, aarch64) halves the wall time: 20–26 ms
instead of 47–57 ms at speed 10. The files were byte-identical (`cmp`, at
speeds 10 and 8). On x86-64 it needs nasm, which is not installed here;
x86-64 was not measured at all.

**Build cost** (release, this Mac):
- the probe with `png`, `ravif`, `jpeg-encoder` and `image-webp` built
  from clean in 28.7 s;
- rebuilding `ravif` and `rav1e` alone took 15.4 s;
- the binary grew from 0.69 MB (`png` only) to 2.81 MB, and to 3.13 MB with
  `asm`.

**Choice: speed 8.** It costs a quarter of a second of CPU and gives files
10–24 % smaller than speed 10 (about 13 % on average). Speed 6 gains 2–6 %
for about a third more time.

### 4.3 The fallback

| Format | Bytes (6 photos, 256 px) | Encode | Extra package | Transparency |
| --- | --- | --- | --- | --- |
| **PNG 256** (`png`) | 100,593–143,234 | 5–25 ms with the newest `flate2` | none | yes |
| PNG 128 | 27,122–36,565 | — | none | yes |
| JPEG 256, q85 (`jpeg-encoder` 0.7.1) | 13,323–23,420 | under 1 ms | 1, with an IJG licence exception | no; flattened |
| WebP lossless (`image-webp` 0.2.4) | 89,010–135,830 | under 1 ms | 3 | yes, but WebP support (97.24 %) is no wider than AVIF's |

**Recommended: PNG 256.**
- It is the lossless master anyway: a later encoder or size can be made
  from it without asking anyone to upload again.
- It needs no package and no licence exception, and keeps transparency.
- Its bytes go to about one viewer in a hundred.

**The JPEG option** (Q3), `jpeg-encoder` 0.7.1:
- no dependencies and no build script;
- forbids unsafe without its `simd` feature (6 sites, only with `simd`);
- packaged sources equal upstream at `baf40191ae25` (13 files);
- its licence is `(MIT OR Apache-2.0) AND IJG`.

### 4.4 The scaler

| Candidate | Unsafe in source | Verdict |
| --- | --- | --- |
| **Our own area average** | 0 | chosen: exact for any ratio, about 50 lines, 0.9 ms for 512 → 256 |
| `resize` 0.8.9 | 1 site, plus `rgb` (77) | no gain |
| `fast_image_resize` 6.1.0 | 695 sites in 114 files (SIMD) | not worth it: the work is one 1024² → 256² scale per upload |
| `pic-scale` 0.7.12 | 1,348 sites in 128 files | not worth it |
