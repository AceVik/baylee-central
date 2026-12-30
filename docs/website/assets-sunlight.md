# Sources of the website artwork

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for sources of the website artwork. **For** website maintainers.

**In short.** Keep the source and permitted use with each asset.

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

## Parchment album and ten photographs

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

## The header's small icon

`crates/central-web/assets/img/icon-96.webp` is the header's mark at 96 ×
96 px for screens up to about twice its drawn size of 2.15rem (the 192 px
file, `baylee-sunlight-icon.webp` above, now `icon-192.webp`, serves
denser ones through `srcset`). Source: `brand/baylee-icon.png` in Baylee's
`crates/baylee-client/assets/` at commit `d00e0979` (1254 × 1254, the same
picture as the 192 px file), made with
`cwebp -q 95 -alpha_q 100 -resize 96 0`, cwebp 1.3.2; 5 534 bytes against
the 192 px file's 17 220, which every page asked for before its first
paint.

## The sharing image with the wordmark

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

## Game art on the website

The owner's yes of 18 December 2026 (through the PM): the game's own
paintings (the Adventure world's maps and regions, the Tower scenes, the
ranked arena and the rank artwork), the Higgsfield world art included, may
be shown on the website; Baylee's `baylee:docs/legal.md` records it beside the
Higgsfield entry. Three of them stand on the site,
under the features page's Adventure, Challenges and Ranked parts and the
minigames guide's Tower part. None shows a card, a card's art, a logo or
anything of Wizards of the Coast's, and none needs a credit.

All sources were read from Baylee's `crates/baylee-client/assets/` at
commit `5d1a315232` (0.4.2-beta.o1) with `git show`:

| Picture | Source | What, and where its provenance is |
| --- | --- | --- |
| `art-sonnenhain` | `world/heartlands.png` (900 × 900, SHA-256 `447d427414ab785ae5c5fdf3bd79d62536217111f36bd30ba40f30f5b836b0fc`), its top 900 × 300 strip (`crop=900:300:0:0`), Sonnenhain | Higgsfield `nano_banana_3`, 17.12.2026, job `5eebe808-3d35-469a-a7cd-b658cc644004`, with the regions sheet as its only reference; `baylee:docs/starhaven.md` §"Companion landscapes" |
| `art-tower` | `tower/scenes/tower.png` (1536 × 1024, SHA-256 `51e5e6859161d393a44b0179235b13ba57bb6a3e2e07f3d612725af91e88ccfd`) | the built-in ImageGen tool, text only, 16.11.2026; `baylee:crates/baylee-client/assets/tower/scenes/README.md` |
| `art-colosseum` | `tower/scenes/ranked-arena.png` (1536 × 1024, SHA-256 `6d1284ec446f1508f4560ec9725c81e23ea5e4fa5deedf517b0f1b68ebca1e8c`) | the built-in ImageGen tool, text only, 23.11.2026; the same README §"Ranked arena" |

How the files are made: the next section.

The restrictions recorded with the sources travel with them: they are not
a stock library to redistribute, and Higgsfield's §5.2(iv) forbids using
its outputs to train a machine-learning model, which the website does not.

## Every picture as AVIF

Owner, 24.12.2026: the large pictures as well compressed AVIF, smaller ones
for phones. Since then `cargo xtask pictures` makes the world, the cloud,
the wordmark and the game's art from `crates/central-web/pictures.json`,
which names each original with its commit and SHA-256 (`docs/operations/xtask.md`
§"The site's pictures (pictures)"). Only cropping, scaling (FFmpeg, Lanczos,
16 bits a channel) and format conversion are applied: AVIF with
avifenc 1.3.0 (libaom
3.13.1, speed 2, ten bits, 4:4:4, constant quality), one WebP with FFmpeg's
libwebp. The files of the first table above that these replace are gone from
the site.

Two pictures are new on the start page:

| Picture | Source | What |
| --- | --- | --- |
| `art-tavern` | Baylee `art/baylee/lobby/master.png` (2720 × 1536) at `3105eb063b92` | the painting Baylee's lobby is drawn in; its provenance is in that folder's `README.md`. The cards the painted people hold are painted for it, none is a real card |
| `profile-book` | `crates/central-web/pictures/profile-book.png` (1740 × 1019) | the client's own profile, page "awards", photographed in the running client on 24.12.2026 without its top bar: Baylee's own badges and painting, invented test data, no card picture |

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `art-colosseum-480.avif` | 18049 | `3ea3b442550e4b09f1c2934998cf85caebdf396b78ff3afc4eba4c22abbaa00b` |
| `art-colosseum-960.avif` | 58834 | `25326cf2e08c054ea56bd9eb82ce1ade471396944793b4948275ccff34f91d97` |
| `art-colosseum-960.webp` | 105074 | `86da7c00f5956a97a5c878fd27b55260de24c3279c0d1e17328451bf12f26ad8` |
| `art-colosseum-1536.avif` | 120425 | `6cba81423bbe92244ffcfd8640efaf3e344590c620172ff6d9896a0bbb670bf3` |
| `art-sonnenhain-480.avif` | 13326 | `e1e049a5a6ec0cc502f93aca32c46ea18487b6f56d1ae9317f86f51268bb4071` |
| `art-sonnenhain-900.avif` | 33832 | `77f47cde3bdf83fd75c30ebc80ab0614ba9fa837b537440e780e1210cebbeabd` |
| `art-sonnenhain-900.webp` | 48928 | `77e0fe703134a6ebc1f686236df967f5779a89ee7ce6bcdd12f648a11e118e9d` |
| `art-tavern-480.avif` | 16070 | `5f9a87c5c833fa733f1e878fd8b4dbd7a991829e3dc6c246cf95433131762438` |
| `art-tavern-800.avif` | 35027 | `f821811bc8477434f6aa1dfd5c79954b5a7a83bb1f275ff50bc51beec85a5764` |
| `art-tavern-800.webp` | 54088 | `43b5411bade0715b6d2ee968664b8e2cf960275a668b441f6bd59a0d81fdde9a` |
| `art-tavern-1200.avif` | 65610 | `41290a065cdf3a48a56e572a665c979cb9a5001a8fb2256172dee72c639843b6` |
| `art-tower-480.avif` | 12939 | `ac4486ab80bc265ef1c30af32467d793bd7dc89d98c0d3e7f2e61d269a43c18c` |
| `art-tower-960.avif` | 39709 | `c178855b3b4b58a741d50c4596cdf754928b2299c8b598ffe0416f6905e9de98` |
| `art-tower-960.webp` | 72722 | `9dadf65f239580250b87683842f8d44a019831dde9fcb679525e72d3107b21ff` |
| `art-tower-1536.avif` | 78569 | `fc04288fcc4c0cad978eb8b1e1318feb1ad449d75bd0e39fd3284a54a22c1ea2` |
| `cloud-300.avif` | 15001 | `f844754cd5c8165346ad29eab32b3a69417c62b500aa2e918b23002950d2e58a` |
| `cloud-600.avif` | 41037 | `be907b944158861055edbf3e0cfbf555674633ddad489ab58df1629cf4f7ccd3` |
| `cloud-600.webp` | 85214 | `42f34b0de9a2004bbc2c0a51c6f44b4e95156fbc1eaf4377611452bb9afdf6f0` |
| `logo-480.avif` | 30317 | `c6bc9b050ae0f73abbbe45c926aa2b43d9d60098ab48527c9ea9cf40d563bef1` |
| `logo-480.webp` | 54016 | `de35c31600ee1a278d83865c12ca3d1ec9243a5ce966f5ec26ebf0bcbd8c1ce0` |
| `logo-640.avif` | 45724 | `43dca79eae49f1940a3c05c130abcc2fb62cc46ca28cb1d447bb724642347ea4` |
| `logo-960.avif` | 80706 | `fa2b7699f077c5edc7f3b7f21f5a5ed5cce0984a3f02247246c46e972aaa136a` |
| `profile-book-480.avif` | 11548 | `0bd3e4b1071d524678cbf2eec1ba3520d6ee0886e8eeda78a4d85ec294fe8f57` |
| `profile-book-800.avif` | 24960 | `5cd46154996cc158aab140093a10bf2119003918db223b456ead94d171194829` |
| `profile-book-800.webp` | 30968 | `a57e9c204874ec0dfb853e92026e7c1df32105ceae4d2b0febe2543d0eba8b4a` |
| `profile-book-1200.avif` | 46025 | `f4c1db9c5b7bb17e788bfb5ffbb1beb6b95337b3a418e18ec739b0674be7dc07` |
| `world-480.avif` | 17439 | `c6df831bdad3ef67079f52e90b989719bf8f8a63d8435b473af30ef4c0305b50` |
| `world-828.avif` | 43670 | `1d4081018b5e47c71cfbcc51f1df38450dd0d33055e1702c779050b0bf0ae35d` |
| `world-960.webp` | 93554 | `0861ff5de970fcce562a2345ca3ff889ad356370cd9e785962fa2492653665b3` |
| `world-1200.avif` | 79263 | `2fc8a07b9b44aa7b390111529a8fd3b733ab446926ca403731cb69dd901961f4` |
| `world-1600.avif` | 112051 | `e8f073050be584eae1547e549f3e7971aa572651e5c105c8c2e996f363eb8b34` |

## The emblems of the leaderboards' bar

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
