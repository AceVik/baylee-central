# Pictures in motion

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** Animation formats, client support and the package inventory.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 8. Questions for the owner

Each question lists the recommended option first. Q2 and Q3 apply only if
Q1 is answered (a).

**Q1. Where are the uploaded formats decoded?**
- (a) **In the browser.** The page uploads a lossless square PNG, and
  Central converts that to AVIF and decodes nothing else. Any format the
  browser shows works, SVG included; that adds `blob:` to `img-src` in the
  CSP of the profile page. *Recommended.*
- (b) On the server, from the original. About 98 packages, libdav1d (C) or
  `rav1d`'s assembly for AVIF, an SVG renderer, and more gate exceptions.

**Q2. Accept the package set and its gate changes?**
- (a) **The newest releases:** `png` 0.18.1 and `ravif` 0.13.0 (`rav1e`
  0.8.1, assembly and threading off). 46 packages, 42 built; the four
  licence exceptions, six duplicate skips, the `paste` exception widened to
  `rav1e`; the six web-sys features. *Recommended.*
- (b) The same with `rav1e`'s assembly on: about twice as fast, identical
  output. It adds 94 hand-written assembly files to the build, and nasm on
  x86-64 servers.
- (c) The same with `flate2` 1.1.9 and `crc32fast` 1.5.0. One skip fewer
  and smaller SIMD in `crc32fast`, but not the newest.
- (d) Not now.

**Q3. Which fallback for browsers without AVIF?**
- (a) **PNG, 256 px**, which is also the lossless master: about 100–145 KB,
  no new package, transparency kept. *Recommended.*
- (b) PNG, 128 px: about 27–37 KB, no new package, softer.
- (c) JPEG, 256 px, quality 85: about 13–23 KB. Needs `jpeg-encoder` 0.7.1
  with an IJG licence exception, and transparency is flattened.

**Q4. "Alle": beyond every signed-in account and administrators?**
- (a) **No: signed-in accounts and administrators only.** *Recommended.*
- (b) Also signed-out visitors, through public URLs.
- (c) Also the gateways a person signs in to, later, for in-game avatars
  (Baylee work).

**Q5. How is a picture decoded and encoded?**
- (a) **In a fresh process per upload with no secrets, no network and
  bounded memory and time** (systemd socket activation in production, a
  child process in development). *Recommended.*
- (b) Inside the service, on a blocking thread. Simpler, but a bug in the
  encoder or the checksum crates could reach the database password, and a
  hang holds the slot until the service restarts.

In both, a conversion an exploit took over chooses the bytes served to
signed-in browsers (`picture-packages.md` §6.2).

**Q6. What does a report hold?**
- (a) **A reason from the list and an optional note of up to 1000
  characters. Administrators see the reporter; the reported person never
  does.** *Recommended.*
- (b) A reason only.
- (c) As (a), but the reporter is not stored.

**Q7. What can an administrator do, and what happens to a removed
picture?**
- (a) **Remove it with a reason the person is told, and optionally block
  uploads for some days or until lifted. The picture's bytes are deleted at
  once; only the digest stays with the reports.** *Recommended.*
- (b) Remove only; the bytes are deleted at once.
- (c) As (a), but the bytes are kept hidden for 90 days in case an
  authority asks. That needs a legal check.

**Q8. How long are decided picture reports kept?**
- (a) **One year.** *Recommended.*
- (b) Three years, the privacy notice's maximum.
- (c) 90 days.

## 9. Verified, assumed, not verified

**Verified, by commands, probes and one browser:**
- the graphs of design A and of B's decoders, format by format;
- the new packages, their features and which are built, on five targets;
- `cargo deny`, `cargo audit`, and `cargo xtask policy` with the proposed
  entries;
- `cargo update --dry-run`;
- marker counts and native files;
- provenance of the packages named in `picture-packages.md` §5.3;
- the encoder's sizes and CPU times on Apple Silicon, its worst cases and
  peak memory;
- one thread: `user` ≤ `real`, and a thread count sampled every 50 ms
  through 18 encodes never above one;
- the lock's growth: exactly the 46 entries, plus the new member;
- assembly on and off giving identical bytes;
- the AVIF's boxes;
- the fallbacks' sizes, and the scalers' unsafe counts;
- `gamut-avif`'s sizes and times;
- caniuse figures (data of 11.11.2026);
- Chromium 156: EXIF orientation applied, canvas PNG as 8-bit RGBA and not
  interlaced, AVIF and animated WebP drawn as stills, SVG through `<img>`
  and `blob:` without running its script and without tainting the canvas;
- that no branch has migration 000027.

**Checked in only one browser.** Design A's intake was checked in Chromium
156 alone, nothing was measured on x86-64, and the worker's sandbox is
designed, not run. These come first among the open points.

**Assumed, to be checked in the end-to-end tests.** Design A rests on
these:
- Firefox's and WebKit's orientation handling and canvas PNG output;
- canvas colour management to sRGB;
- canvas read-back in hardened browsers (Firefox `resistFingerprinting`,
  Tor, Brave, Safari);
- Safari's HEIC;
- canvas taint for SVG in WebKit.

If one fails, the person sees a turned, dull, noisy or blank picture, or an
error. Central's safety does not depend on any of them.

**Not measured:**
- anything on x86-64: timings, the assembly path, nasm;
- the worker's systemd sandbox, which is designed, not run;
- the server's real load.

**Not verified:**
- `rav1e`'s compiled-unsafe count beyond the source reading in
  `picture-packages.md` §5.1;
- the provenance of the smaller helpers;
- release notes beyond the commit feeds;
- whether the notice, the export and the moderation text meet the GDPR's
  and the DSA's duties, which is the owner's legal check;
- a third-party audit of any package.

## 10. Formats for animations and the game client

Written for the owner's form of `profile-picture.md` §0.8. Two
researchers worked in parallel: this build and the project lead's own
probe. Numbers marked *(lead)* come from the lead's report of 12.11.2026
(its clips: synthetic, or built from macOS's stock account pictures;
measured in an Ubuntu 26.04 arm64 container on an Apple M1 Max at load
averages of 11 to 34). The rest was measured here, on the same machine.

### 10.1 Browsers

| Format | Support | First versions |
| --- | --- | --- |
| AVIF | 96.71 % (caniuse, StatCounter October 2026); Baseline "widely available" since 25.07.2026 (web-features) | Chrome 85 (25.08.2020), Edge 121 (25.01.2024), Firefox 93 for stills and 113 for sequences (09.05.2023), Safari 16.4 on macOS (27.03.2023; 16.1 to 16.3 partial), iOS 16.1 |
| WebP, animated | 97.24 % *(lead)* | every current browser |
| APNG | 97.39 % *(lead)* | every current browser |
| JPEG XL | 69.25 % (53.99 % full, 15.26 % partial) | Chrome 155, Firefox 158, Safari 17 partial (stills only *(lead)*); Edge and Samsung Internet none |

- **Animated AVIF in browsers.** Chromium 156 decodes ffmpeg's sequences
  as animated, 50 frames of 80 ms with alpha, and macOS 26.6 ImageIO, which
  Safari builds on, reads all 50 frames with alpha *(lead)*. Firefox and
  Safari themselves were not checked. A developer reports on Apple's forum
  (July 2025, no answer from Apple) that animated AVIF with transparency
  shows black instead of transparent in Safari 16.6, 18.3 and 18.5, while
  17.5 is right.
- **Sources** (read 12.11.2026): caniuse.com/avif and caniuse.com/jpegxl;
  MDN's "Image file type and format guide"; the web-features explorer's
  AVIF page; developer.apple.com/forums/thread/794196.

### 10.2 Encoding on the server

Bytes for one clip *(lead)*: 50 frames of 256 px at 12.5 fps (4 s) of a
photo zoomed and turned; SSIM over RGB against the clean frames.

| Route | Bytes (SSIM) | CPU | New for the server | Verdict |
| --- | --- | --- | --- | --- |
| ffmpeg 8.0.1 + `libaom-av1` 3.13.1, inter, CRF 32 | 50,213 (0.954) | 2.2 s for 50 frames with alpha, 137 MB peak; 3.7 s for 100 *(lead)* | the ffmpeg package (§10.3) | **chosen (`profile-picture.md` §0.8)** |
| `rav1e` 0.8.1, inter, one thread, speed 8 | 98,248 (0.948) at quantizer 80; 134,726 (0.960) at 60; 71,277 (0.933) at 100 | 3.3, 3.8 and 2.8 s | an `avis` writer of our own, a few hundred lines | about twice libaom's bytes at equal SSIM |
| ffmpeg + SVT-AV1 | fast | 0.2 s for 30 frames | the ffmpeg package | no alpha track: 4:2:0 only, which the `avif` muxer refuses for alpha |
| `ravif` per frame (all intra) | about 636,000 | | the writer | no smaller than WebP *(lead)* |
| Animated WebP, lossy (ffmpeg's `libwebp`) | 595,404 (0.945) *(lead)* | | the ffmpeg package | 12 times AVIF |
| Animated WebP, lossless (`image-webp` 0.2.4 and our own writer) | 4,658,116 for 30 grainy frames | 0.03 s | the writer | too large |
| GIF | 2,882,693 (0.982) *(lead)* | | | |
| `zenavif`, `zenwebp`, `jxl-encoder` | | | AGPL-3.0-only or commercial | out for source-available crates |

- `rav1e`'s numbers were measured here on the same clip: raw OBU streams
  without a container, decoded by ffmpeg and compared as the lead
  compared libaom's file. Its alpha track, for this opaque clip, was
  1.2 KB.
- `avif-serialize` 0.8.9, the newest, writes stills only (no `moov`).

### 10.3 The server's ffmpeg

Read on 12.11.2026 with read-only commands:
- **Production server** (Ubuntu 26.04.1 LTS, x86-64): `ffmpeg: command
  not found`. The candidate is `7:8.0.1-3ubuntu2` from universe. Its
  `libavcodec62` links `libaom3` (3.13.1-2ubuntu0.1, already installed),
  `libsvtav1enc2` 2.3.0, `librav1e0.8`, `libdav1d7`, `libwebp7` 1.5.0 and
  `libjxl0.11` 0.11.1. `apt-get -s install --no-install-recommends ffmpeg`
  there lists 90 new packages (the lead counted about 190 from a bare
  container). **`nasm` is not installed either** (candidate 3.01-1); the
  deploy hook's build needs it for `rav1e`'s and `rav1d`'s assembly.
- **This Mac:** Homebrew's ffmpeg 9.0.2 has SVT-AV1 but neither
  `libaom-av1` nor a WebP encoder, so animations with alpha cannot be
  encoded here; the tests run Ubuntu 26.04's ffmpeg in a container
  (`crates/central-picture-codec/tests/ffmpeg`).
- **Traps** (the lead's and this build's), each handled in
  `src/ffmpeg.rs`:
  - the `avif` muxer refuses a pipe ("does not support non seekable
    output"), so the worker gives it a file in a private directory;
  - the alpha branch needs `setparams`, or `libaom` fails;
  - input cut inside a frame still exits 0, with fewer samples, so the
    worker counts the samples itself;
  - `ffprobe` 8.0.1 crashed on such a partial file *(lead)*: ffmpeg's
    parsers never see a stranger's file here;
  - the encoder's time base follows the frame rate by default, which
    rounds per-frame times away (seen with SVT-AV1: 0, 0, 499 ms instead
    of 100, 40, 250 ms); `-enc_time_base 1/1000` keeps them;
  - repeating frames on a grid and dropping duplicates (`mpdecimate`)
    loses the last frame's duration *(lead)*; this build does not do that
    (`profile-picture.md` §0.8).

### 10.4 Decoding in the game client

- **Bevy 0.20.1** has no AVIF feature (`bevy_image` 0.20.1). `image`
  0.25.10's `avif-native` decodes through C `libdav1d` and `mp4parse`.
- **`avif-decode` 3.0.0**, measured here: a 256 px still from the worker
  decodes in 3.6 ms (median of 300, Apple M1 Max, load average 11) and adds
  1.55 MB to a stripped binary (1.89 MB against 0.34 MB, thin LTO).
- **`rav1d` 1.1.0:**
  - its published crate lacks `src/arm/asm-offsets.h`, so its arm64
    assembly does not build from crates.io (tried here; upstream issue
    1449 *(lead)*), and `avif-decode` turns the assembly off away from x86
    anyway: on Apple Silicon and Android it decodes in plain Rust;
  - it does not compile for `wasm32-unknown-unknown` (`libc::ptrdiff_t`
    unresolved, tried here): the client's browser build cannot link it;
  - its interface is only the `unsafe` C ABI of dav1d;
  - 1.3 to 4.4 ms per 256 px frame *(lead)*.
- **Containers:** `avif-parse` 2.1.0 refuses `avis` files ("Animated AVIF
  is not supported"). `mp4parse` 0.17.0 (MPL-2.0, 29.05.2023) reads
  sequences and has no `unsafe` in its sources. A reader of the sample
  tables of Central's own files was 73 lines in the lead's probe.
- **`rav1d-safe` 0.6.0** (AGPL-3.0-only or commercial) has a safe interface
  and compiles for wasm32 *(lead; not run there)*. Not chosen
  (`profile-picture.md` §0.8).
- **Animated WebP** the client could decode today: it links `image-webp`
  0.2.4 through Bevy's `webp` feature, 0.8 to 1.8 ms a frame *(lead)*. Not
  chosen: the bytes of §10.2.
- **Not measured:** x86-64, Windows and Android builds and timings; an
  Android cross-build needs its Rust target, which was not downloaded.

### 10.5 JPEG XL

Not now: no Edge, no Samsung Internet and no animation in Safari; no lossy
encoder in Rust under a licence Central's crates can take (`jxl-encoder`
0.3.4 is AGPL-3.0-only or commercial, `jpegxl-rs` 0.16.0 binds C++ libjxl
under GPL-3.0-or-later, `zune-jpegxl` 0.5.2 is lossless only). Decoders
exist (`jxl-oxide` 0.12.6, `jxl` 0.8.0). Worth a look again in a year.

## 11. For the game client

The client plan of `profile-picture.md` §0.8, as a brief for whoever
builds it there.

- **Files per picture key** (all 256 × 256, 8 bits, BT.709 primaries, sRGB
  curve, BT.601 coefficients, full range):
  - `/api/v1/pictures/{key}.avif`: the still, 4:4:4, alpha as an
    auxiliary image when transparent; for a moving picture, its first
    frame;
  - `/api/v1/pictures/{key}.png`: the same still, RGB or RGBA;
  - `/api/v1/pictures/{key}.sequence.avif`, only when the picture moves:
    `avis`, 4:2:0, a colour track and, when transparent, an alpha track
    (`auxv`, referenced by `auxl`); each sample's duration in `stts`; the
    loop count in the edit list (ffmpeg's `-loop`, 0 for ever); a still
    item (the first frame) in `meta`; 2 to 100 samples, at most 512 KiB.
- **Learning whether it moves** without downloading:
  `SocialRequest::Pictures { tags }` answers `TaggedPicture { tag, key,
  moving }`; the account's own `PictureRequest::Mine` answers `Picture {
  sequence_bytes, .. }`. `central-client` has `picture_keys` and
  `picture_path(key, PictureFile::{Avif, Png, Sequence})`.
- **Caching:** the `ETag` is the digest; `Cache-Control: public,
  max-age=3600`. A key is new at every upload, and a replaced, removed or
  deleted picture's key answers 404 at once: drop the cached copy then.
  A key is never an account's id.
- **Decoding** (owner, `profile-picture.md` §0.8): `rav1d` 1.1.0 behind a
  small `unsafe` wrapper in the game client. Stills: the AV1 item of the
  AVIF (through `avif-parse` 2.1.0 or a reader of its own). Sequences: a
  reader of the sample tables (`stsz`, `stco`, `stsc`, `stts`) bounded as
  Central bounds them (refuse more than 100 samples, more than 512 KiB,
  another size than 256 px). Central serves only files its own checks
  passed, and another player can choose only pixels, never the AV1
  bitstream.
- **Platforms:** x86-64 with `rav1d`'s assembly (nasm when building);
  arm64 in plain Rust from the published crate (§10.4); the browser build
  cannot link `rav1d` 1.1.0 and shows the PNG still, or the browser's own
  decoder later.
- **Playback** (owner: everywhere): keep the compressed file and decode in
  a background task into one image per avatar at each frame's time; a
  loop restarts at sample 0, a key frame; keep each sample's duration and
  the loop count. A decoded frame is 262 KB. Open for the owner: whether
  the client follows the system's "reduce motion" setting, as the website
  does.
- **Fallback:** on any decoding failure, the PNG still, which Bevy's `png`
  feature reads today.

## Appendix A: the new packages of design A

Resolved on 12.11.2026 against the lock at `5529fe4`, with `png` 0.18.1 and
`ravif` 0.13.0 without default features.
- **"Built"** means compiled for x86_64 Linux. The same holds for aarch64
  Linux, both macOS targets and Windows MSVC.
- **"Unsafe sites"** counts textual markers in all of the package's Rust
  files, tests and cfg-inactive code included.
- **"Native files"** counts C, C++ and assembly sources in the package.
- **"Features"** are those the graph enables.

| Package | Licence | Built | Build script | Unsafe sites (files) | Native files | Crate root | Features |
| --- | --- | --- | --- | ---: | ---: | --- | --- |
| adler2 2.0.1 | 0BSD OR MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | forbid | – |
| aligned 0.4.3 | MIT OR Apache-2.0 | yes | no | 12 (1) | 0 | – | – |
| aligned-vec 0.6.4 | MIT | yes | no | 56 (2) | 0 | – | default, std |
| arbitrary 1.5.0 | MIT OR Apache-2.0 | lock only | no | 5 (3) | 0 | – | – |
| arg_enum_proc_macro 0.3.4 | MIT | yes | no | 0 (0) | 0 | – | – |
| as-slice 0.2.1 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | – |
| av-scenechange 0.14.1 | MIT | yes | yes | 48 (15) | 27 (only with `asm`) | – | – |
| av1-grain 0.2.5 | BSD-2-Clause | yes | no | 16 (4) | 0 | – | create, default, diff, estimate, nom, num-rational, parse, v_frame |
| avif-serialize 0.8.9 | BSD-3-Clause | yes | no | 0 (0) | 0 | – | – |
| bitstream-io 4.10.0 | MIT/Apache-2.0 | yes | no | 0 (0) | 0 | forbid | alloc, default, std |
| built 0.8.1 | MIT | yes (build-time) | no | 1 (1) | 0 | – | – |
| crc32fast 1.5.5 | MIT OR Apache-2.0 | yes | yes | 23 (2) | 0 | deny | default, std |
| crossbeam-deque 0.8.8 | MIT OR Apache-2.0 | yes | yes | 42 (1) | 0 | – | default, std |
| crossbeam-epoch 0.9.21 | MIT OR Apache-2.0 | yes | yes | 192 (11) | 0 | – | alloc, std |
| equator 0.4.2 | MIT | yes | no | 46 (5) | 0 | – | – |
| equator-macro 0.4.2 | MIT | yes | no | 3 (1) | 0 | – | – |
| fdeflate 0.3.7 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | forbid | – |
| flate2 1.1.11 | MIT OR Apache-2.0 | yes | no | 37 (4) | 0 | – | any_impl, default, miniz_oxide, runtime_detection, rust_backend |
| imgref 1.12.3 | CC0-1.0 OR Apache-2.0 | yes | no | 12 (1) | 0 | – | default, deprecated |
| interpolate_name 0.2.4 | MIT | lock only | no | 0 (0) | 0 | – | – |
| libfuzzer-sys 0.4.13 | (MIT OR Apache-2.0) AND NCSA | lock only | yes | 9 (1) | 53 | – | default, link_libfuzzer |
| loop9 0.1.5 | MIT | yes | no | 1 (1) | 0 | – | – |
| maybe-rayon 0.1.1 | MIT | yes | no | 0 (0) | 0 | – | – |
| miniz_oxide 0.8.9 | MIT OR Zlib OR Apache-2.0 | yes | no | 0 (0) | 0 | forbid | default, simd, simd-adler32, with-alloc |
| miniz_oxide 0.9.1 | MIT OR Zlib OR Apache-2.0 | yes | no | 0 (0) | 0 | forbid | default, simd, simd-adler32, with-alloc |
| new_debug_unreachable 1.0.6 | MIT | yes | no | 3 (3) | 0 | – | – |
| no_std_io2 0.9.4 | Apache-2.0 OR MIT | yes | no | 11 (3) | 0 | – | alloc, default, std |
| nom 8.0.0 | MIT | yes | no | 4 (1) | 0 | – | alloc, default, std |
| noop_proc_macro 0.3.0 | MIT | yes | no | 0 (0) | 0 | – | – |
| num-derive 0.4.2 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | – |
| num-rational 0.4.2 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | default, num-bigint, std |
| pastey 0.1.1 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | – |
| png 0.18.1 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | forbid | – |
| profiling 1.0.18 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | default, procmacros, profiling-procmacros |
| profiling-procmacros 1.0.18 | MIT OR Apache-2.0 | yes | no | 0 (0) | 0 | – | – |
| quick-error 2.0.1 | MIT/Apache-2.0 | yes | no | 0 (0) | 0 | – | – |
| rav1e 0.8.1 | BSD-2-Clause | yes | yes | 319 (50) | 94 (only with `asm`) | – | wasm, wasm-bindgen (wasm32 only) |
| ravif 0.13.0 | BSD-3-Clause | yes | no | 0 (0) | 0 | – | – |
| rayon 1.12.0 | MIT OR Apache-2.0 | yes | no | 67 (11) | 0 | – | – |
| rayon-core 1.13.0 | MIT OR Apache-2.0 | yes | yes | 87 (9) | 0 | – | – |
| rgb 0.8.53 | MIT | yes | no | 77 (9) | 0 | – | – |
| simd-adler32 0.3.10 | MIT | yes | no | 36 (6) | 0 | – | const-generics, default, std |
| simd_helpers 0.1.0 | MIT | yes | no | 0 (0) | 0 | – | – |
| v_frame 0.3.9 | BSD-2-Clause | yes | no | 8 (1) | 0 | – | – |
| y4m 0.8.0 | MIT | yes | no | 3 (1) | 0 | – | – |
| zlib-rs 0.6.8 | Zlib | lock only | no | 463 (30) | 0 | – | rust-allocator, std |
