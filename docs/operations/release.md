# Building and trying a release

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** A reference for building and trying a release. **For** operators and developers.

**In short.** Use a measured profile to build the package and try the installer on a throwaway server.

## Profile-guided builds (`pgo`)

`cargo xtask pgo` builds what the production host runs (Linux x86-64,
`--target-cpu x86-64-v3` unless another is given) under `[profile.release-pgo]`:
fat link-time optimisation and one codegen unit. All three binaries are
built from a profile of their own work:

- `central-web`, the server-rendered website, trained in its deployed mode
  (`--config-stdin`, no GitHub, no Central) on the site `cargo xtask site`
  built and the synthetic data of `crates/central-web-server/tests/data`:
  every page its sitemap lists in every language (so a page added there is
  trained without a change to the task; one it does not list must be added
  to `SLUGS` in `crates/xtask/src/pgo/train.rs`), and under each of the
  eleven language prefixes the listed pages, the sign-in,
  registration, reset and offline pages, the account area as a visitor
  without a session gets it, a player's profile, an invitation, a removed
  page (410) and a missing one (404); the addresses without a language in
  several browsers' languages (the redirects, `robots.txt`, the sitemap,
  `funding.json`, the service worker); the card suggestions; every hashed
  asset with Brotli, gzip and neither, and again with its `ETag`. Six
  passes, with a count of page views as production may keep one.
- `central-picture-worker`, one process per picture as systemd starts it:
  pictures ffmpeg draws from its `testsrc2` pattern in each format a browser
  uploads (JPEG at 1600 × 1200 and 720 × 1280, PNG with and without alpha,
  lossy and lossless WebP, a still and a moving GIF, a BMP), an ICO around
  the drawn PNG, an SVG, the codec tests' fixtures (AVIF, JPEG, WebP), the
  worker's own AVIF answer read back, a photo cut short, a PNG declared as a
  JPEG and bytes that are no picture. ffmpeg (with libwebp, as Ubuntu's has
  it) must be on the `PATH`; no photo, no person.
- `central-service` (since 04.12.2026), in its deployed mode
  (`--accounts-stdin`) against a throwaway PostgreSQL 18, the fixture of
  `cargo xtask postgres` (Docker, and OpenSSL for its TLS authority),
  reached over verified TLS as production reaches its own. Its secrets are
  made as an operator makes them (`--generate-secrets`, into a pipe), the
  migrations applied by `--migrate-stdin` and `ops/grants.sql` as the
  migration login, as the installer does. `central-load`, a workspace
  crate that never ships, then plays an evening on both listeners: 16
  synthetic players, each from an address of its own in `198.18.0.0/15`
  (RFC 2544's benchmarking range) given as a proxy's `X-Forwarded-For`,
  register on the website (the proof of work, OPAQUE enrollment, the
  recovery code, the first private document), sign in there and in the
  client (OPAQUE both), open the account pages and accept the terms,
  befriend each other, and for six rounds, three seconds apart and each
  player beginning at its own point of the first pause, report their
  presence (and set and read their choice when it changes), read their
  contacts, keep the end-to-end chat (keys, sealed messages, the inbox,
  read and opened), hold the push socket open and answer its pings, check,
  renew and refresh their sessions and take a gateway token, ask ranked for
  their profile, standing, deck preview and boards, join and cancel its
  queue, read their challenges' progress and the Advent calendar, and on
  the website their summary, contacts and the ladder; then they sign out
  and in again. Beside them the official gateway presents the bridge
  credential (its keys, its revocations, the challenge host's inventory),
  and two visitors without a session, each round another person at
  another address, read the public pages' data (health, figures, the
  gateway directory, the terms, ranked seasons and boards, the challenge
  catalogue, profiles), ask for an unknown name and try a wrong password.
  The load keeps within the service's budgets as people do: requests on
  the public budget (32 a second for all), sessions' ten choices of
  presence a minute, an address's 600 requests a minute. Measured on
  04.12.2026 it made about 3 500 requests in 35 seconds, none refused; the
  training names the requests refused most and fails when a player cannot
  finish or more than a fifth of the requests are refused, since a
  training of refusals leaves the real work cold. The official gateway's
  ranked hosting is not trained: an official gateway with no host
  registered in the throwaway database is refused. No mailer, picture
  worker, Tower or Liberapay is
  configured and the official gateway's revocations go to a closed loopback
  port, so nothing leaves the machine; the database goes with its
  container. Not trained: a full ranked round (it needs two registered,
  verified operators), a Daily or Weekly package's publication and the
  Advent campaign's import, which are an operator's rare work.

Under a profile, code the training never ran counts as cold and is
optimised for size (LLVM's profile-guided size optimisation), so a training
that misses the real work makes that work slower; that is why each binary's
training is its deployed mode under its real requests.

The steps, each of which stops the task when it fails:

1. The three binaries instrumented (`-C profile-generate`), in `target/pgo-gen`.
2. The training above; the counts go to `<out>/profraw`.
3. `llvm-profdata merge` (the toolchain's `llvm-tools`) into
   `<out>/central.profdata`, and `rustc -vV` beside it in
   `central.profdata.rustc`: a profile is read only by the compiler that
   made it.
4. The three binaries from the profile (`-C profile-use`) in `target/pgo-use`,
   emptied first: the flag names the same file whatever it holds, so cargo
   cannot see a new profile, and a crate no commit touched would keep the
   code an older profile made.
5. The profile must have taken. The build asks the compiler to name every
   function it found no counts for (`-pgo-warn-missing-function`, and a
   changed function's `hash mismatch`); the task counts those lines, shows
   three, and fails above 5 % of the profile's own total of functions
   (`llvm-profdata show`). A profile that matches nothing still builds
   binaries that work: an unprofiled build under another name. Both builds
   select the same packages with the same flags, so a profile that took
   matches nearly every function.

Then `<out>/dist/` holds the three binaries and their `SHA256SUMS.txt`.
Every build passes `--target` with the host's triple, so the flags reach what
ships and no build script or procedural macro, which would otherwise be
instrumented too and write counts while the build runs.

- `--profile-only` stops after step 3.
- `--profile-use <file>` skips steps 1 to 3 and builds from a profile made
  elsewhere, which must have its `.rustc` file beside it naming this exact
  toolchain.
- `--compare` builds without a profile (`cargo build --release` with the
  same `-C target-cpu`, `target/pgo-baseline`) and times
  both builds' `central-web` on a pass over the pages and both workers on
  four pictures: nine rounds each after a warm-up, the builds taking turns
  to go first, medians compared. Both builds' `central-service` carry a
  smaller evening of `central-load` (12 players, four rounds, one visitor):
  one load each to warm up, then five each, the builds taking turns, every
  load in a fresh process on one migrated database. Compared are the CPU
  time the service used for the load (`/proc/<pid>/stat`, so neither the
  players' nor PostgreSQL's time is in it) and the median time of
  six requests (`login_finish`, `session_status`,
  `social/contacts`, `social/chat/send`, `social/chat/inbox`,
  `web:account_summary`). A report and not a gate: a shared runner's
  load moves the figures. A page's time includes the client's, so the
  server's own gain is larger than the figure shown.

`release.yml` runs for every tag `v*` and by hand (`workflow_dispatch`). It
first calls `profile.yml` (below), which trains the commit's profile, then builds from that profile with `cargo xtask pgo --profile-use
<it> --compare`, so a release is trained once. Before the build, a one-line
program is built from a profile of one function it does not have, and the
compiler's report must word a function without counts as step 5 reads it
(`no profile data available for function`). By hand, `portability-check`
builds from the profile again in a checkout and a Cargo home at other
paths.

Then it packs the release ([below](#the-package-package)), signs it in a job of its
own and publishes it ([operations](../operations.md#making-a-release)).

Measured on 28.11.2026 on ubuntu-26.04 runners with four vCPUs (release
runs 46102057709 and 46113854970, the same commit's code): 49 count files
merged into a profile of 89 709 functions (55 MiB), of which the build from
it reported none without counts, and none at the other paths either. The
instrumented build took 14 to 19 minutes, the training 5 to 8 seconds, the
build from the profile 10 to 13 minutes and `central-service` beside it 4 to
8. Against the deploy hook's build, `--compare` gave 4 and 9 % less time for
a pass over the website's 331 addresses (214.2 against 205.1 ms, 117.9
against 107.0 ms; the client's time included) and 3 to 9 % less for a
picture, each in a worker process of its own (`photo.jpg` 5 and 3 %,
`screen.png` 9 and 5 %, `lossy.webp` 8 and 6 %, `moving.gif` 6 and 3 %).

With `central-service` trained as well, measured on 04.12.2026 in a cloud
container with four vCPUs (not a CI runner, so the build times are only a
rough guide): 52 count files merged into a profile of 114 680 functions
(68 MiB), of which the build from it reported none without counts. The
instrumented build took 23 minutes, the whole training under two minutes
(the service's part 35 seconds, 3 459 requests, none refused), the build
from the profile 18 to 19 minutes. Against the deploy hook's build,
`--compare` gave the service 22 % less CPU time for the same load (2.57
against 1.99 s, median of five loads) and these requests' medians less
time: `web:account_summary` 19 %, `social/chat/inbox` 16 %,
`social/chat/send` 13 %, `session_status` 11 %, `social/contacts` 9 %,
`login_finish` 3 %.
An earlier run of the same code with a load that was refused in a sixth
of its requests gave 21 % less CPU time. In the same run the website took
5 % less time a pass and the worker 6 to 15 % less a picture; in an
earlier one the website took 3 % and `photo.jpg` 7 % more, so on a shared
machine single figures of a few per cent go either way.

A profile that matches nothing is no cheap failure. Built from a profile of
one function no build has, the whole selection did not finish in 80 minutes
(46102057709) nor in 50 (46113854970). In the second run its log grew to
57 829 lines within seven minutes, nearly all of them the blank line the
compiler writes after each report of a function without counts, which the
task counted and did not show (the last six lines were such blank lines, so
the reports reached the count through cargo); then it stood in
`central-web-server` for the rest of the time. Step 5 would refuse such a
build, but only after it; a profile is therefore only ever used for the
commit and the toolchain that made it, and a caller with a deadline has to
bound the build.

`profile.yml` trains the profile of a release (`--profile-only`), called by
`release.yml` for every tag `v*`, which builds the package's programs from it
in the same run, or by hand for main or a tag. The profile is that run's artifact.
Until 04.12.2026 it ran for every commit on main; since then commits on main run
the tests alone, and builds with their training belong to releases (the
owner, 04.12.2026). Until 28.12.2026 it was published in the pre-release
`central-profiles`, for the server that built from it
([operations](../operations.md#updates-from-signed-packages)).

No profile reaches the website's WebAssembly: the stable toolchain has no
profiling runtime for `wasm32-unknown-unknown` (`-C profile-generate` there
fails for want of `profiler_builtins`, tried with 1.100.0 on 28.11.2026). A
native build's profile is not expected to stand in (not tried): the
functions' names carry crate hashes that cargo derives with the target, so
they would not match.

## The package (`package`)

[Staging](staging.md) uses the same package layout. Its quick builds have
their own version suffix and signing key. The release signer refuses both.

Packs programs that are built already, `ops/grants.sql`, `ops/no-rights.sql` and
the site's files into one payload and writes the manifest beside it
(`crates/central-package`). What a server does with it is in
[operations](../operations.md#updates-from-signed-packages).

1. Ask the candidate for its migrations with `--migrations` and record
   the commits from the full checkout.
2. CI sets `CENTRAL_TRIAL_SOURCE` to the previous tag’s sources. Its commit
   must be an ancestor and match the verified `--before` package when
   supplied. A refused package stops the build. Without a package CI
   builds the previous service and stages its grants in `target/debug`.
   This path makes no rollback claim.
3. Start the predecessor on disposable PostgreSQL. Its own load driver
   fills the database. An empty accounts table fails the trial. Migrate
   with the candidate, apply its grants and check that it serves the
   expected commit.
4. For rollback to a signed predecessor, check for new migrations in
   `central_migration::ONE_WAY`. Revoke the candidate’s rights, restore
   the old grants and try the predecessor again. Its load run must add
   no new kind of refusal apart from `busy`, which depends on timing.
   Run `central-postgres --test release` from the old sources on the
   migrated database without resetting it or running the old migrator.
   Missing or failing store tests rule out a rollback claim. The manifest
   names the predecessor only if these checks pass.

The [trial](../../crates/xtask/src/package/trial.rs) uses synthetic data.
After signing, the installer also [rehearses on a private copy](../operations.md#updates-from-signed-packages)
before it stops the existing service.

`<out>/summary.md` says in its first line whether there is a way back. The
release job shows it before the owner approves the signature. Nothing is signed
here: `central-package sign <folder> <tag> <commit>` does that, with the secret on
standard input, and only for a manifest of that tag and commit;
`central-package check <folder>` checks a package as a server does.

`central-service` names its commit at `/health/release` when it is built with
`CENTRAL_COMMIT=<40 hex digits>`; the task refuses one that does not name this
checkout's.

## The installer on a throwaway server (`deploy-test`)

CI tests `central-deploy` and its units in a [container](../../crates/central-stage/Containerfile)
with systemd, PostgreSQL 18 and Git. The `central-stage` fixture simulates
the releases page, mailer, gateway deployment, backup and ranked matches.
Each scenario starts with an empty server and a synthetic release. Every
refusal must give a reason. Use `cargo xtask deploy-test restored` to run
only scenarios with `restored` in the name. CI runs `deploy-test --prebuilt`
with the three programs from its x86-64-v3 release build. Four independent
containers split the scenes by measured duration. All four must pass.

Use `cargo xtask deploy-test staging` for the first installation, pushing
over an older installation, going back until a migration prevents it and a
live installation refusing a quick build signed by a trusted key.

The rehearsal scenes interrupt the private cluster, deny disk space,
fail a migration and silently delete a row. They check the original
process and records, cleanup and absence of a second alarm on retry.
Another migration fails only after the running service stops.

One scene has the real `central-service` on its real tables
with `ops/grants.sql` and over TLS: it goes in, a release after it fails and it
comes back, the next one fails without a way back, its dump is restored, and a
corrected one goes in. The releases that fail are the real one with a table, a
schema and a right more that does not start. The website is made up there too.

- The container has no network and publishes no port. It is not privileged:
  systemd needs `CAP_SYS_ADMIN` and no AppArmor profile for mounts, plus
  `CAP_NET_ADMIN` for the private loopback used during rehearsal.
- PostgreSQL runs beside systemd and not in a container of its own; a stand-in
  for `docker exec` runs its programs there. Not tried here: Docker itself, the
  real website, and the server's own configuration.
- The image `baylee-central-stage` stays for the next run;
  `docker image rm baylee-central-stage` removes it.
