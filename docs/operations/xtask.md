# Development tasks

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** A reference for development tasks. **For** anyone changing Central.

**In short.** Run `cargo xtask docs check` for links and `cargo xtask gate` for the workspace. The database and smoke tests are separate commands.

`crates/xtask` runs the repository's checks in Rust, one implementation for
Linux, macOS and Windows. The alias builds it
under its own profile (`xtask`, in `target/xtask`), so the workspace builds
the gate starts never replace the running executable, which Windows refuses.

| task | does | replaced |
| --- | --- | --- |
| `cargo xtask gate [--client]` | `cargo fmt --check`, the policy with its compiler probe, the documentation check, clippy `-D warnings`, every test, the doc tests, the release build; `--client` limits clippy and the tests to the client's crates and drops the release build ([below](#which-runner-runs-what)) | `scripts/test.ps1` |
| `cargo xtask crypto-scope` | exact graph and source bounds of the unreachable bigint advisory; also mandatory in `gate` | (new, 2026-10-28) |
| `cargo xtask chrono-scope` | `chrono` (RUSTSEC-2026-0543) is in `Cargo.lock` at 0.4.45 only and in no build; also mandatory in `gate` | (new, 2026-11-18; `sqlite-scope` before it, 2026-11-12 to 2026-11-18) |
| `cargo xtask docs <check\|fix\|known>` | every page and section the documentation and the code name exists, and is rewritten after a move ([the documentation check](../docs-check.md)); `check` is also mandatory in `gate` | (new) |
| `cargo xtask policy [--compiler-probe]` | the code policy (below) | `scripts/check-policy.ps1` |
| `cargo xtask postgres [--exercise-failure]` | the `PostgreSQL` integration fixture ([database development](database-development.md)) | `scripts/test-postgres.ps1` |
| `cargo xtask smoke [--exercise-failure]` | the development listener's HTTP boundary ([dev mode](dev-mode.md)); build `--release` first | `scripts/smoke-dev.ps1` |
| `cargo xtask secrets` | the secret scan of the tree and the full history, after the scanner's own regressions | `scripts/scan-secrets.ps1`, `scripts/test-secret-scanner.ps1` |
| `cargo xtask wasm [--check]` | `central-web-crypto` built to WebAssembly with its wasm-bindgen glue, written to `crates/central-web/crypto/`; `--check` requires the committed files to equal a fresh build | (new, 2026-10-21) |
| `cargo xtask league-decks <directory>` | The upper leagues' decks as plans for `central-service --ai-players-stdin`, one a league in `target/league-decks/` | (new, 2026-12-23) |
| `cargo xtask pictures [name…]` | the site's pictures as AVIF in several widths and one WebP, from the originals `crates/central-web/pictures.json` names ([below](#the-sites-pictures-pictures)) | (new, 2026-12-24) |
| `cargo xtask site` | the server-rendered site's assets into `target/site/` ([below](#the-sites-assets-site)) | (new, 2026-11-10) |
| `cargo xtask pgo [--compare] [--profile-only \| --profile-use <file>]` | the website, the picture worker and `central-service` trained, built from their profile and checked that it took; `--compare` measures them against a plain release build ([below](release.md#profile-guided-builds-pgo)); needs Docker and OpenSSL for the service's database | (new, 2026-11-25; rebuilt 2026-11-28; `central-service` 2026-12-04) |
| `cargo xtask package --tag <tag> --programs <dir> --site <dir> --out <new dir> [--before <dir>]` | the package a server installs a release from, tried and unsigned ([below](release.md#the-package-package)); needs Docker and OpenSSL | (new, 2026-12-28) |
| `cargo xtask staging push`, `status`, `key` | [push committed HEAD, see what runs or print the staging public key](staging.md) | (new, 2027-01-01) |
| `cargo xtask deploy-test` | the installer of releases on a throwaway server ([below](release.md#the-installer-on-a-throwaway-server-deploy-test)); needs Docker on Linux x86-64 | (new, 2026-12-28) |

`cargo xtask` is an alias (`.cargo/config.toml`) for
`cargo run --locked --quiet -p xtask --`. The policy's regressions are
ordinary tests of the crate (`crates/xtask/tests/policy/`), so `cargo test`
and the gate run them (they replaced `scripts/test-policy.ps1`). CI runs the
tasks under bash, on the runners the next section names.

`cargo xtask postgres --advent-only` runs the [private cosmetic store
checks](../play/advent-assurance.md) with the owned database, synthetic accounts
and restricted importers. It includes migration rollback, calendar and
Bughunter grants, ranked participation and casual presentation. The
full PostgreSQL gate continues to run these checks and the SDK suites.

`cargo xtask postgres --store-only` reruns the store's three suites, two for the
replicated ranked matches (`--replicas-only`) and one for everything else, without
repeating an already successful SDK transport suite. The default still requires all of them.
`cargo xtask postgres --tower-only` runs the expedition authority regression
against the same owned PostgreSQL 18 fixture and cleanup checks, omitting the
unrelated account/HTTP suites. It is a focused development check, not a replacement
for the full `postgres` release gate, which also includes the expedition tests.
`cargo xtask postgres --tower-access-only` exercises just native Tower identity
issuance/introspection through the real SDK, HTTP listener and PostgreSQL, including
credential separation, concurrent refresh bounds and revocation. It uses the same
owned fixture and cleanup checks. The full command includes it as well.

`cargo xtask postgres --tower-awards-only` runs the v2 permanent award store and
native SDK/HTTP slices: restricted issuer grants, atomic/deduplicated progression,
receipt ordering, bounded account export, migration and deletion races, credential
scope confusion, browser refusal and bound SDK acknowledgments. It does not run
game rules. The full PostgreSQL command includes both scenarios.

`cargo xtask postgres --web-play-only` runs the store's half of a browser's
sign-in at a gateway ([gateway consent](../accounts/pairing.md#which-request-the-gateway-consent-page-accepts)): one use of a code
under concurrent redeems, its binding and expiry, what ends a play session,
and the races between them. The full command includes it, and the same
sign-in over both real listeners.

`cargo xtask postgres --page-only` runs both halves of the sign-in of Baylee's own page
([its contract](../accounts/page-sign-in.md)): the store's, and the client library's over the real
listeners.

`cargo xtask postgres --devices-only` checks [device sign-in](../accounts/device-sign-in.md)
in the store and through the client library over the real listeners.

`cargo xtask postgres --ai-only` runs the AI players alone
([docs/play/ai-players.md](../play/ai-players.md)): their life, runner tokens, the operator's
plans, decks and the draw, ratings set by hand and the carousel. The full
command and `--store-only` include them.

`cargo xtask postgres --replicas-only` runs the replicated ranked matches alone
([docs/gateways/ranked.md](../gateways/ranked.md#replicated-games)): the choice of hosts, votes, recovery,
hosts that come back and, as a suite of its own, matches that go on with one. The
full command and `--store-only` include them.

`cargo xtask postgres --administration-only` runs what an administrator reads and
orders alone ([administration.md](../administration.md)): roles and accounts, games,
statistics, countries, and the orders from the game client. The full command and
`--store-only` include it.

## Which runner runs what

The [foundation workflow](../../.github/workflows/ci.yml) runs on
`ubuntu-26.04`. Its jobs share artifacts only within the run. A pull
request can read the dependency caches but only a push to main saves them.
The release workflow takes no artifact from these checks.

- `tools` builds the task runner and prepares the pinned binding tool.
  `fast-checks` checks formatting, policy, advisory scopes and documentation.
  `lint` checks native code and both browser builds. The dependency and
  secret scans have their own jobs.
- `native` builds the workspace with all features and runs the doc tests.
  `test` runs its nextest archive. The same build supplies the site server
  and both [database test programs](database-development.md#running-real-database-checks).
- `wasm` compares the crypto module byte for byte while `site-assets` builds
  both sets of islands. `web` checks the scripts and proves the four
  [browser shards](../../crates/central-web/browser/README.md) together
  list every test exactly once.
- `build-release` builds for x86-64-v3 and checks the development listener
  and cleanup. `deploy` uses that build for the [installer rehearsal](release.md#the-installer-on-a-throwaway-server-deploy-test).
- `verify` requires every one of these jobs to succeed, including every
  browser shard. It also runs when a prerequisite fails or is skipped.

`gate --client` runs the format check (the whole tree), the policy with its
compiler probe and the crypto scope exactly as `gate` does, then clippy
`-D warnings`, the tests and the doc tests with all features and a `-p` for
each package of its set. It skips the release build: Baylee's packaging builds
those crates in release for all six client targets.

The set is read from `cargo metadata`, not listed by hand: `central-api` and
`central-client`, the two crates Baylee pins in its root `Cargo.toml`, and
every workspace member they reach through normal or build dependencies.
Development dependencies serve only their own tests, so they do not count.
Today that is `central-api`, `central-client` and `central-crypto`. `xtask`
brings `central-package` along, which it packs releases with. The task
prints its set first, and a unit test (`crates/xtask/src/client/tests.rs`)
pins it, so a new dependency changes this page as well. `xtask` joins the set
because its policy regressions (links, junctions, case-insensitive paths)
depend on the platform the gate runs on, and brings `central-docs-check` along.

Two limits remain:

- Testing `central-client` still compiles the server crates (`central-http`,
  `central-identity`, `central-postgres` and `central-migration`, with SeaORM
  and Tokio) in debug on those runners. They are development dependencies of
  its PostgreSQL integration test (`tests/postgres.rs`, ignored there and run
  by `cargo xtask postgres`), and cargo builds every development dependency
  for any test target of a package. Their own tests do not run there.
- Nothing checks the server on Windows or macOS any more. It may still build
  there, but CI no longer shows whether it does.

## The code policy

The gate additionally enforces the reviewed Ristretto advisory scope through
`crypto-scope` ([review and removal condition](../decisions/bigint-advisory.md)).
CI's dependency job requires it to pass in `fast-checks` before running
the pinned audit and deny tools. A scanner
pass alone does not validate the exception's reachability bounds.
It enforces the `chrono` advisory's exception the same way through
`chrono-scope` ([the bound and its removal](../decisions/chrono-advisory.md)):
the package may be in the lock file at 0.4.45 and in no build. (Until
18.11.2026 `sqlite-scope` held `libsqlite3-sys` the same way;
[ended](../history/sqlite-advisory.md).)

- The workspace sets `unsafe_code = "forbid"`. Every member inherits the
  workspace lints, is not published (an absent `publish`, which allows
  crates.io, is refused too), lives inside the reviewed tree and outside the
  tool output, and every target's root says `#![forbid(unsafe_code)]`.
- The whole tree, hidden paths included, holds no symbolic link or junction,
  no C/C++ or assembly source, and no unsafe block, inline assembly or unsafe
  allowance in any `.rs` file (textually: comments and strings count). Only
  tool output is skipped: `.git`, `target` and `node_modules` at the root, and
  `crates/central-web/browser/node_modules` exactly, as a real directory. No Cargo target may live in
  any of them.
- `.cargo/config.toml` has `aws-lc-sys` build the AWS-LC sources it carries
  (`AWS_LC_SYS_USE_SYSTEM`, forced to `0`). Without the line its build script
  links an AWS-LC of the build host, and nothing in the build says so.
- Every dependency outside the workspace comes from crates.io at a version
  `docs/dependency-proposal/approved-packages.json` approves, with only the
  features it approves (names compared exactly); a path dependency must be a
  workspace member.
- With `--compiler-probe`, rustc must reject direct, macro-generated and
  `include!`d unsafe code under the forbid lint. The probes are text files in
  `crates/xtask/probes/`, since every `.rs` file is scanned for that very
  text; they are compiled only in a temporary directory.

## The website's WebAssembly (`wasm`)

The browser crypto of [web accounts](../accounts/web-accounts.md) is a Rust crate the
website runs as WebAssembly. Its build is committed under
`crates/central-web/crypto/` so that the website builds without Rust; this task
makes it and proves it:

- `cargo build -p central-web-crypto --target wasm32-unknown-unknown
  --profile wasm` (one codegen unit, link-time optimisation, panics abort),
  with `--remap-path-prefix` for the repository (`/central`) and Cargo's home
  (`/cargo`), so the module holds no local path; a module that still names
  either fails the task.
- The wasm-bindgen CLI at 0.2.131, the version of the crate's
  `wasm-bindgen` dependency, installed with `cargo install --locked` into
  the target directory's `wasm-bindgen-cli/0.2.131` on first use and checked
  by its `--version` on every run; `--target web`, with the name and
  producers sections removed.
- The four files and `SHA256SUMS` (the SHA-256 of each) go to
  `crates/central-web/crypto/`; `--check` writes them to a temporary directory
  instead and fails unless the committed directory holds exactly those files
  (and its `README.md`), equal byte for byte, with equal sums, and names the
  sizes and the first differing byte when they are not. CI runs the check.
- **Only on x86-64 Linux (glibc)**, CI's host, and the task refuses any
  other. Cargo folds the build host into every crate's `-C metadata`; that
  changes the symbols' names and, through link-time optimisation, the
  module's layout, so a build on macOS differs from CI's in every function
  although no path or flag does (measured 21.10.2026: the crate's
  disambiguator `Csl73WTcpK3im` on Linux, `CsgacuhQaamlp` on macOS). Remapping
  cannot change that, and cargo's `trim-paths` is not stable in 1.101. The
  build is reproducible on that host: two machines' builds there are equal.

From any other machine, the same task runs in the pinned Rust image
(x86-64, emulated on ARM; slow the first time), its target directory beside
the host's so neither replaces the other's binaries:

```bash
docker run --rm --platform linux/amd64 -v "$PWD":/work -w /work -e CARGO_TARGET_DIR=target/linux-amd64 rust:1.101.0-bookworm@sha256:2c873f08f668851095c2df73442a1a3097ba696d5a3ad46b05b52b69cf6b2e19 bash -c 'rustup target add wasm32-unknown-unknown && cargo xtask wasm'
```

(`cargo xtask wasm --check` in its place compares instead of writing.) On a
Linux host the container writes `target/linux-amd64` and the five files as
root; give them back with `chown`.

An isolated x86-64 Linux/glibc VM is an equivalent build host when container
emulation is unavailable. Install the same pinned Rust and WASM target, transfer
only the source/lockfile, run both `cargo xtask wasm` and `cargo xtask wasm --check`,
and copy back only the four generated files plus `SHA256SUMS` after verifying the
hashes. Keep credentials outside the VM and close its owned process/listener after
building; there is no need to modify or restart unrelated container services.

The 2026-11-02 chat bundle passed that build and byte comparison in an isolated
QEMU 11.1.3 VM using the official [Ubuntu 24.04 amd64 image, 20261017](https://cloud-images.ubuntu.com/noble/20261017/),
verified against its published SHA-256
`04e8f2461a16a44e78a370284471f29616cdd9baf1893df25807b71f985b6c94`,
and Rust 1.99.0. The resulting WASM SHA-256 is
`c24adad5b8a4eaa4bed0f2ed1e44a3a2bd00505959b0737583b5962b50870c36`.
The task's host restriction and byte comparison were not bypassed.

The 2026-11-03 bundle (`Chat::keep`, `chat_resume`) was built with the command
above, in the pinned Rust image on Apple Silicon under Docker Desktop's Rosetta
emulation of x86-64 (QEMU emulation crashed `rustc`), and `cargo xtask wasm
--check` passed in the same container. The resulting WASM SHA-256 is
`7983d3ec71c4702ab124660038d92a0a0b3f76c40bfa644e440fcc8574f46025`; CI's
`wasm` job checks it again on its own runner.

The 2026-11-26 bundle is the same source built by Rust 1.100.0, the
toolchain move of that day: on x86-64 Linux (glibc), CI's host, with
`cargo xtask wasm` and then `cargo xtask wasm --check`, which passed. Only
the module changed (613 689 to 614 363 bytes); the glue and both type files
are equal. The resulting WASM SHA-256 is
`286fff87f401ee1d90b3509bc5b526a8efec3a073ae19903aab8b4523c7ab1fe`.

The 2026-11-12 bundle (`reset_start`, `reset_keep`, `reset_new`,
`password_start`, `password_finish`) was built the same way, with the
command above under Rosetta, and `cargo xtask wasm --check` passed in the
same container. The resulting WASM SHA-256 is
`abeaad928229eb30338a15db4bdc9d5864ed85ffa07c882521675d5cceebbc39`.

The 2026-11-13 bundle is the same crate built from the combined sources of
the session tokens (#63), the website (#64) and the profile pictures (#65):
`central-api`'s `Error::UpdateRequired`, which the chat's errors name, and
the signed token in `central-client`'s session. Its exports and glue did not
change. Built the same way, under Rosetta, and `cargo xtask wasm --check`
passed in the same container. The resulting WASM SHA-256 is
`0c7ae18b463d4dbcf3db0ddfec091b09cf2d3004cde2cd3268ec455ffca3d1b1`.

The 2026-11-17 bundle is the same crate built from the Tower branch's
sources: `central-api`'s and `central-client`'s Tower operations, and
`enrollment_finish` in `central-web-crypto`'s `flow.rs`. Its three glue
files did not change. Built with the command above, in the pinned Rust image
on Apple Silicon under Docker Desktop's x86-64 emulation, and `cargo xtask
wasm --check` passed in the same container. The resulting WASM SHA-256 is
`dc2af609bbd78db237d96a87e2a242f8c9773596a486c09cbebff86b1dffba31`.
`cargo xtask site` takes the committed module (checked against its
`SHA256SUMS`) and builds none of its own.

**No SIMD** (measured 28.11.2026): the module's Argon2id, the browser's
key stretching (64 MiB, three passes, four lanes, RustCrypto `argon2` 0.6,
which has no WebAssembly SIMD path of its own), built once without and once
with `-C target-feature=+simd128` in a scratch crate, took 133 against
164 ms in Node 25 (V8) on Apple Silicon, the median of seven alternating
runs (137 against 169 and 147 against 176 in two repeats): the compiler's
own vectorisation makes it slower. The module stays without `simd128`,
which would also lock browsers before Safari 16.4 out of signing in. A
faster stretch would need a SIMD kernel, which this repository does not
write itself (no custom cryptographic code); a reviewed crate with one would
be the owner's decision.

## The site's assets (`site`)

The server-rendered website (`crates/central-web`, [the proposal](../decisions/frontend-rewrite.md))
is served by `central-web` from `target/site/`, which this task writes:

- the islands, as two modules (`site::MODULES`): `central-web-islands`
  built for `wasm32-unknown-unknown` under the `islands` profile
  (size-optimised, one codegen unit, LTO, `panic = "abort"`), paths
  remapped as `wasm` remaps them (a module that still names the repository
  or Cargo's home fails), then the pinned wasm-bindgen CLI (the same
  0.2.131 install as `wasm`); once without features, the public module
  (`islands.wasm`, `islands-glue.js`), and once in a cargo run of its own
  with `--features admin`, the administration's (`admin-islands.wasm`,
  `admin-islands-glue.js`), which only `/{lang}/account/admin…` loads
  ([the proposal](../decisions/website-moderation.md) §27). Each gets
  `crates/central-web/js/islands.js`, the bootstrap, with the hashed
  addresses of its glue and its module written in (`islands.js`,
  `admin-islands.js`). A public module that holds one of the
  administration's marks (`site::ADMIN_ONLY`), or an administration's that
  lacks one, fails the build. Both are built with the toolchain's baseline
  features and `simd128` off, then shrunk with `wasm-opt -Oz`, which is not
  given SIMD either, where it is installed (`CENTRAL_REQUIRE_WASM_OPT=1`
  requires it, as CI does; about 15 % smaller). From 25 to 28.11.2026 they
  were built with `simd128`. Measured 28.11.2026 on the public module after
  wasm-bindgen: with it 5 872 428 bytes (Brotli 1 093 039), without
  5 972 556 (1 103 789), so SIMD made it 1 % smaller after compression, and
  the compiler used it in about 22 000 places; its effect on hydration was
  not measured. With it browsers before Safari 16.4 (iOS 15) could not run
  the islands, and so could not sign in, which the open beta should not
  cost for 1 %;
- the stylesheets: the files of `crates/central-web/style/` joined into
  `<name>.css` as `style/bundles.txt` lists them (`site` for every page, one
  more for most), every `url("/assets/<name>")` rewritten to the hashed
  file (a missing one fails);
- `boot.js`, `pwa.js` and `pow-worker.js`, the crypto Worker with the
  committed `central-web-crypto` module (checked against its `SHA256SUMS`),
  the fonts and pictures of `crates/central-web/assets/`;
- every file under `/assets/<name>.<sha-256 prefix>.<ext>` and recorded in
  `manifest.json` with its address and a `sha384-` Subresource Integrity
  value; `/favicon.ico`, `/icon-192.png` (the icon Google Search shows
  beside a result) and `/apple-touch-icon.png` at the root;
- `/sw.js` at the root with this build's stamp (the digest of every
  asset's address, so any changed file makes a new service worker) and the
  hashed files the offline page needs written over its two placeholders
  (a changed placeholder fails);
- `notices.txt`: the fonts' and icons' licences and every crate in the
  islands' modules (the same graph for both) with its licence files, each
  text once (read with
  `cargo metadata --locked --offline`: on a machine that built only this
  site, run `cargo fetch --locked` first, as CI's `site` job does);
- Brotli and gzip copies of every text file where `brotli` and `gzip` are
  on the `PATH` (without them, Caddy compresses);
- with `BAYLEE_SRC` set to a Baylee checkout, the
  client's recordings (`web/site/img/shot-<name>.*` at 1200 × 703 and
  `shot-<name>-640.*` at 640 × 375, each as a WebP still and an AVIF that
  may be a loop; an AVIF without its WebP poster is skipped,
  `shot-<name>-still.avif` excepted) and a fallback card status
  (`fallback/cards.json` from `web/site/data/sets.json`, the totals and every
  set, and the newest `v*` tag). Which recording stands where is
  `crates/central-web/src/site/pages/shots.rs`: a place on the start page or
  the features page names what may stand there, best first, and shows the
  first one the build has, so a new picture needs its files under that name
  and its alt text (`shot-…-alt` in `locales/*/home.ftl`). The card status is
  only what the site shows until GitHub has answered: deployed, the server
  reads `sets.json` at the newest release's tag every ten minutes.
  Both carry Wizards' material and never enter this repository.

Unlike `wasm`, the output is not committed and not checked byte for byte:
it is built where it is deployed.

## What the tasks guarantee

- No program runs through a shell; arguments are lists. A secret (a fixture
  password, a canary) reaches a child only through its environment or its
  standard input, never an argument or the output.
- Randomness comes from the operating system (`getrandom`).
- Temporary directories have random names, are removed with their contents,
  and are checked to be under the temporary directory first; links inside
  them are removed, never followed.
- Processes a task starts run in a process group of their own (Unix) and are
  stopped with their whole tree (Windows: `taskkill /T`); a task proves the
  process gone and its port refusing connections, also after a failure, and
  reports a cleanup that could not be proved as a failure.
- The `PostgreSQL` container is found by the random name chosen before it was
  created and removed only with the ownership label and the expected id.
- gitleaks 8.30.1 is pinned by SHA-256 for Linux (x86-64, ARM64), Windows
  (x86-64) and macOS (ARM64, x86-64), downloaded once into `target/gitleaks`
  and checked on every run. The Linux and Windows x86-64 values are the
  PowerShell script's; the others are from the release's checksum file, whose
  entries for those two match the pinned ones.

## The site's pictures (`pictures`)

`cargo xtask pictures` makes every picture of the site from its original,
`cargo xtask pictures world logo` only those two. The list is
`crates/central-web/pictures.json`: for each picture the Baylee commit and
path of its original (or a path in this repository, for a picture of the
running client), the original's SHA-256, the part that is shown, the shape,
the widths, avifenc's constant quality for colour and transparency, the
lowest SSIMULACRA2 score a file may have, and the width and quality of the
one WebP. The paintings are read from a Baylee checkout (`BAYLEE_SRC`) with
`git show`, so an original is always the lossless one and never a
derivative.

The files go to `crates/central-web/assets/img/` and are committed; a build
makes none. A file under its score fails the task. Without `ssimulacra2`
and `avifdec` it says that nothing was measured: look at the pictures then.
To add one: put it in the list, run the task, look at the files, add it to
`site/pictures.rs`, and write its source into `docs/website/assets-sunlight.md`.

## Tools it calls

`cargo`, `rustc`, `git`, and for the tasks that need them `docker` and
`openssl` (postgres), `curl` and `tar` (secrets: Windows 10 1803 and later
ship both, as do macOS and the CI runners), the wasm-bindgen CLI it
installs itself (wasm), and `llvm-profdata` (the toolchain's `llvm-tools`)
and `ffmpeg` (pgo, pictures), `avifenc` with, where they are installed,
`avifdec` and `ssimulacra2` (pictures). A missing tool fails its step
with that step's sentence.

## Dependencies

Only crates the inventory already approves, with their approved features:
`serde_json`, `regex`, `getrandom` and `sha2` (without default features). No
HTTP client: the smoke test speaks HTTP over a socket, and the download runs
`curl` (Linux, macOS and Windows 10+ ship it) with HTTPS only.

## What changed against the PowerShell scripts

- An unset `publish` is refused (the PowerShell check had accepted it).
- gitleaks has pins for macOS and Linux ARM64 besides the CI platforms.
- The PowerShell scripts set and restored environment variables; the Rust
  tasks never change their own environment, only their children's.

## Baylee's own page in the local run

For the optional registration section use
`CENTRAL_DEV_ABOUT_YOU=1 cargo xtask dev-site` with an isolated development
database. Start at `/de/?from=winter`, follow the registration link and
open the section on a small screen. The answers are editable under
`/de/account/profile`. Use a separate development administrator for
`/de/account/admin/users`, the individual account and the statistics page.
Five synthetic registrations with the same campaign show its count.
Leaving the variable unset preserves the default form.

`cargo xtask dev-site` leaves the page’s sign-in off. With the
page's origin named it is on:

```bash
CENTRAL_DEV_PAGE=http://127.0.0.1:<port> cargo xtask dev-site
```

Its listener is then `http://127.0.0.1:28796`, the page's
`Endpoint::development("http://127.0.0.1:28790")` with
`.with_page("http://127.0.0.1:28796", "http://127.0.0.1:28794")`.

## Related pages

- [Building and trying a release](release.md)
