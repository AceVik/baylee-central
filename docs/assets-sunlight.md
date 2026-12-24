# Sunlight asset provenance

The owner requested Central's adaptation on 27 October 2026, using the approved
Baylee memorial assets. All sources come from the sibling `AceVik/baylee`
repository at commit `4fcd41de1` under `crates/baylee-client/assets/`.
Its `art/baylee/memorial/assets.json` records the generation identifiers and
photograph sources; `art/baylee/memorial/prompts.md` preserves the iterations.

The cloud uses the explicitly approved fourth portrait: Baylee remains small,
slender and curled up beside garden birds and pigeons. No new portrait was
generated or painted for Central. The cloud master SHA-256 is
`1c76c23d31ef8f447d3e403ecef6df92326f64f8d6d67c1a5912cfbb7eec316e`.
These are project-created visuals and owner-supplied photos, not Wizards assets.

| Website asset | Source in Baylee | Preparation |
| --- | --- | --- |
| `public/img/baylees-world.webp` | `scenes/baylees-world.png` | 1672 × 941, WebP quality 91 |
| `public/img/baylee-cloud.webp` | `scenes/baylee-cloud.png` | 1200 × 800, WebP quality 95, alpha quality 100 |
| `public/img/baylee-sunlight-960.webp` | `brand/baylee-logo.png` | 960 × 400, WebP quality 95 |
| `public/img/baylee-sunlight-480.webp` | `brand/baylee-logo.png` | 480 × 200, WebP quality 95 |
| `public/img/baylee-sunlight-icon.webp` | `brand/baylee-icon.png` (`4fcd41de1^`) | 192 × 192, WebP quality 95 |
| `public/favicon-32.png` | `brand/favicon-32.png` (`4fcd41de1^`) | Exact copy |
| `public/apple-touch-icon.png` | `brand/apple-touch-icon.png` (`4fcd41de1^`) | Exact copy |
| `assets/icon-192.png` | `assets/img/icon-192.webp` | `dwebp` to PNG, 192 × 192 (2026-12-09): the search result's icon at a fixed address |
| `public/favicon.ico` | `brand/baylee-icon.png` (`4fcd41de1^`) | Pillow, 16/32/48 px |
| `public/img/og.jpg` | `scenes/baylees-world.png` | FFmpeg resize and centre crop to 1200 × 630 |
| `public/img/memorial/baylee-{1..5}.jpg` | `memorial/baylee-{1..5}.jpg` | Exact copies of the existing metadata-stripped, maximum 1400 px derivatives |

WebP derivatives use `cwebp`, preserving aspect ratio with `-resize WIDTH 0`.
For example: `cwebp -q 95 -alpha_q 100 -resize 1200 0 INPUT.png -o OUTPUT.webp`.
Only size/format conversion was applied. Hover light, halo and movement are
separate browser layers, so they never repaint Baylee's likeness.

The photos, in album order, derive from the owner's `PXL_20260212_084326728.jpg`,
`PXL_20260127_075332867.jpg`, `PXL_20260113_125944795.jpg`,
`PXL_20260131_092837183.jpg` and `PXL_20260212_084306146.jpg`.
Original files remain untouched. The full approved family remembrance now replaces the short draft: eight
chapters, 37 paragraphs, identical to the native client in each language.
The date range explicitly describes her time with the family; no birthday
is invented. The cloud in the album masthead uses the same approved asset.

## Parchment album and ten photographs — 27 October 2026

The five additional owner-supplied photos are, in album order 6–10:
`PXL_20260116_225450836.MP.jpg`, `PXL_20260324_064651597.jpg`,
`PXL_20260409_112337689.jpg`, `PXL_20251220_022019300.jpg`, and
`PXL_20260307_202151314.jpg`. New previews have a maximum side of 960 px.
All ten `public/img/memorial/full/baylee-{1..10}.jpg` preserve the full original
4032-pixel-side composition. FFmpeg decodes the original and writes JPEG quality
2 with `-map_metadata -1`; motion-photo trailers and capture/location metadata
are not shipped. The owner’s source files are unchanged. Hashes and provenance
are recorded in Baylee's `art/baylee/memorial/assets.json`.

Only the small preview uses cover cropping, individual subject anchors, rounded
corners and a mild CSS vignette. The modal uses contain at fit, explicit bounded
zoom and drag. Full images load only when opened. Stationary parchment and
italic ink carry the complete 37 paragraphs; chapter six uses the family's
requested description of increasing size and weeping. Page leaves, finite slide
transitions and layered shadows respect reduced motion; controls never scale.

## The header's small icon — 4 December 2026

`crates/central-web/assets/img/icon-96.webp` is the header's mark at 96 ×
96 px for screens up to about twice its drawn size of 2.15rem (the 192 px
file, `baylee-sunlight-icon.webp` above, now `icon-192.webp`, serves
denser ones through `srcset`). Source: `brand/baylee-icon.png` in Baylee's
`crates/baylee-client/assets/` at commit `d00e0979` (1254 × 1254, the same
picture as the 192 px file), made with
`cwebp -q 95 -alpha_q 100 -resize 96 0`, cwebp 1.3.2; 5 534 bytes against
the 192 px file's 17 220, which every page asked for before its first
paint.

## The sharing image with the wordmark — 18 December 2026

`crates/central-web/assets/img/og.jpg` (1200 × 630, the picture a shared
link shows, `og:image` and `twitter:image`) is the same crop of the world
painting as before with the sunlight wordmark laid over its sky, so a
shared link says whose it is. Both sources are the ones above, read from
Baylee's `crates/baylee-client/assets/` at commit `4fcd41de1` with
`git show` (the painting at `scenes/baylees-world.png` has since been
replaced by another picture in Baylee; the website keeps this one):
`scenes/baylees-world.png` (1672 × 941, SHA-256
`1d43c67ee33b9f69d3e0cd8426849b4a727d77bc95847bcacc99b4252f3f3609`) and
`brand/baylee-logo.png` (1942 × 809 with alpha, SHA-256
`f099699401206d2c8fbef87d59d8708bbfeca88c2c570857d8a2fce915610588`).
No other picture, no text and no name of a game are in it. Made with
FFmpeg 9.1:

```bash
ffmpeg -i baylees-world.png -i baylee-logo.png -filter_complex \
  "[0:v]scale=1200:-2:flags=lanczos,crop=1200:630:0:(ih-630)/2[bg];[1:v]scale=640:-1:flags=lanczos[logo];[bg][logo]overlay=x=(W-w)/2:y=56:format=auto,format=yuvj420p" \
  -frames:v 1 -q:v 4 -map_metadata -1 og.jpg
```

Result: 189 KiB, SHA-256
`ff91f6a7ecfb47d82100b9184eac90fb84f661d17fa108ea801278c04a6d3dd3`.

## Game art on the website — 18 December 2026

The owner's yes of 18 December 2026 (through the PM): the game's own
paintings (the Adventure world's maps and regions, the Tower scenes, the
ranked arena and the rank artwork), the Higgsfield world art included, may
be shown on the website; Baylee's `docs/legal.md` records it beside the
Higgsfield entry. Four of them stand on the site: Adventure's card in "New
in Baylee" on the start page (Starhaven, until its recording is made) and
under the features page's Adventure, Challenges and Ranked parts and the
minigames guide's Tower part. None shows a card, a card's art, a logo or
anything of Wizards of the Coast's, and none needs a credit.

All sources were read from Baylee's `crates/baylee-client/assets/` at
commit `5d1a315232` (0.4.2-beta.o1) with `git show`:

| Website files | Source | What, and where its provenance is |
| --- | --- | --- |
| `assets/img/art-starhaven-{320,510}.{avif,webp}` | `world/regions.png` (1020 × 1020, SHA-256 `412e771993d16de8ad0e421363f6289b494e26dae49242d03e3a5f74671b0d4e`), its middle-right 510 × 340 cell (`crop=510:340:510:340`), High Town in Starhaven | Higgsfield `nano_banana_3`, text only, 17.12.2026, job `af45ecac-76e9-426b-9fc8-5e2a1d59340b`; Baylee `art/baylee/world/starhaven.md` |
| `assets/img/art-sonnenhain-{600,900}.{avif,webp}` | `world/heartlands.png` (900 × 900, SHA-256 `447d427414ab785ae5c5fdf3bd79d62536217111f36bd30ba40f30f5b836b0fc`), its top 900 × 300 strip (`crop=900:300:0:0`), Sonnenhain | Higgsfield `nano_banana_3`, 17.12.2026, job `5eebe808-3d35-469a-a7cd-b658cc644004`, with the regions sheet as its only reference; `starhaven.md` §"Companion landscapes" |
| `assets/img/art-tower-{768,1536}.{avif,webp}` | `tower/scenes/tower.png` (1536 × 1024, SHA-256 `51e5e6859161d393a44b0179235b13ba57bb6a3e2e07f3d612725af91e88ccfd`) | the built-in ImageGen tool, text only, 16.11.2026; `crates/baylee-client/assets/tower/scenes/README.md` |
| `assets/img/art-arena-{768,1536}.{avif,webp}` | `tower/scenes/ranked-arena.png` (1536 × 1024, SHA-256 `6d1284ec446f1508f4560ec9725c81e23ea5e4fa5deedf517b0f1b68ebca1e8c`) | the built-in ImageGen tool, text only, 23.11.2026; the same README §"Ranked arena" |

Only cropping, scaling and format conversion were applied, with FFmpeg
9.1 (Lanczos), cwebp 1.6.0 and SVT-AV1 4.3.0 (one still frame, 8-bit
4:2:0; the files carry the `avif` brand):

```bash
ffmpeg -i SOURCE.png -vf "crop=…" CROPPED.png        # Starhaven and Sonnenhain only
ffmpeg -i CROPPED.png -vf "scale=WIDTH:-2:flags=lanczos" -frames:v 1 W.png
cwebp -q 82 -m 6 -metadata none W.png -o art-NAME-WIDTH.webp
ffmpeg -i W.png -frames:v 1 -c:v libsvtav1 -preset 4 -crf 30 -pix_fmt yuv420p -map_metadata -1 art-NAME-WIDTH.avif
```

The restrictions recorded with the sources travel with them: they are not
a stock library to redistribute, and Higgsfield's §5.2(iv) forbids using
its outputs to train a machine-learning model, which the website does not.

| File | SHA-256 |
| --- | --- |
| `art-arena-1536.avif` | `1e36ca889173d8f46d0edb99666ff480dd3b7522e00cd9d5d8d88d529c70146b` |
| `art-arena-768.avif` | `1bfc0c77758e1033b82fb7d0bd9e8db00645ffe1ca88affaf466dbfdc8d614b1` |
| `art-sonnenhain-600.avif` | `04e38bb2ccbe32f66a850e92eb613a33e58266b2a97475869eddcdcdaf7e2565` |
| `art-sonnenhain-900.avif` | `612e951ac280c8c963065fbd7e563d6e1090a4e6a4f19ea783f6076ac158d3f3` |
| `art-starhaven-320.avif` | `9316d0f1722420df594f56d6babc128332fb3b8bb5b33c10562827d5840e8684` |
| `art-starhaven-510.avif` | `e2b44dfdb4f9e8e8ff55dcfe6c6544b645f62672f545dc6c1df92abc7d0f3845` |
| `art-tower-1536.avif` | `1b3c2f8b41b3964ebab46644dbb2d7baddd97ef2e017354106593387d759fb92` |
| `art-tower-768.avif` | `2773c0ed00aac75ff4bbb3ffc05fb2b74139bad7d1dc2efcaf8094d7e94f681f` |
| `art-arena-1536.webp` | `2feadf353a827912a66765204de8d746dd39e695ef8da94d7f369486abf5a93a` |
| `art-arena-768.webp` | `49ada21f049988adfa5f554e5548d4c9bce8193eef97cd47d7fd294c434b8c64` |
| `art-sonnenhain-600.webp` | `ae1fc9988294a4f38cec44be1cf387137d82abdb3d9d72b2f1ab5bbaa82c743e` |
| `art-sonnenhain-900.webp` | `4e7a41e153eb29a151d4541d4159fe7cebdbebbd421c0ebd5fde018d2d482a66` |
| `art-starhaven-320.webp` | `0a8d29a6dcf3877a7573de282b46eeff55a75f879ef5c234c4df2ea3a0928495` |
| `art-starhaven-510.webp` | `7625b2836104064cb23357feb4a6d855405339ad667c3800d5e8dbe46e2687be` |
| `art-tower-1536.webp` | `3bd6900f84f7f9a4b7ed05a96ab346a72fade0b6d77aca539eebae5275363c50` |
| `art-tower-768.webp` | `93f6144a9d88bd2b504177a20136c4a51e66531b16ea02ae51fb66611a6f6b4b` |

## The emblems of the leaderboards' bar — 24 December 2026

`assets/img/rank-emblems-player.webp` and `assets/img/rank-emblems-deck.webp`
(1056 × 96, eleven squares of 96 px from Paper to Champion) are the project's
own rank badges as the site already serves them, side by side and small: from
`assets/ranks/player/` and `assets/ranks/deck/` the files `papier`, `holz`,
`eisen`, `bronze`, `silber`, `gold`, `platin`, `diamant`, `master`,
`grandmaster` and `champion` (`.png`). Nothing was drawn anew; the badges'
provenance is Baylee's `art/baylee/ranks/README.md`. Per ladder:

```sh
# each input: [n:v]format=rgba,premultiply=inplace=1,scale=96:96:flags=lanczos,unpremultiply=inplace=1[sn]
ffmpeg -i papier.png … -i champion.png -filter_complex "…;[s0]…[s10]hstack=inputs=11" -frames:v 1 strip.png
cwebp -q 86 -alpha_q 90 -m 6 strip.png -o rank-emblems-LADDER.webp
```

| File | SHA-256 |
| --- | --- |
| `rank-emblems-player.webp` | `3d887a695782b460754d3e97792ca38885003671ca47dcb644f5a46324ea800b` |
| `rank-emblems-deck.webp` | `6284a2d4961135c2c64ad5afa8979c6a5ace4f7a51994a7a544fb90e336d3e16` |
