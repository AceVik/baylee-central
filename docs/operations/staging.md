# Staging

[Operations](../operations.md) › Staging

Use `cargo xtask staging push` to try the committed `HEAD`. You need a full
checkout and ssh access to two machines. The commit needs no tag, GitHub
push, CI run or measured profile.

## The two machines

Use Baylee's `~/.config/baylee/staging.toml`, outside the checkout. What
only Baylee's tool needs there (`client_key`, `client_target`) is passed over.
Both destinations must work over your own ssh without a password. The
staging machine runs the installer as root: log in as root or as a user
whose `sudo` asks nothing. The machines need no access to each other.

```toml
builder = "user@host"
machine = "user@host"
# The defaults: Central's folder is `central` in Baylee's
# build_dir = "/var/lib/baylee-staging/build"
# central_build_dir = "/var/lib/baylee-staging/build/central"
```

The **builder** needs a separate writable folder for Central, Linux x86-64,
a glibc no newer than the staging machine's, Git, `flock`, Rust through
rustup, the wasm32-unknown-unknown target and the tools for
[`cargo xtask site`](xtask.md). Give it OpenSSL and Docker or the PostgreSQL
18 programs for the trial. Only push commits you trust to run as the
builder. It holds Baylee's staging key.

Run `cargo dev staging key` in Baylee once if the key does not exist.
`cargo xtask staging key` reads the same private file
`<build_dir>/keys/staging.key` on the builder and prints only the public
half and a comment. Keep the file private to the builder's user, mode 0600.
Confirm the public half independently. Pin it on the **staging machine**
in `/etc/baylee-central/release-keys`. Live pins release keys alone.

## Before the first push

Use the standard paths and unit names. The machine needs the following.

- Linux x86-64-v3 with systemd, GNU core utilities, curl, Docker,
  `/usr/bin/ffmpeg` and the `central` user and group.
- An empty staging database on PostgreSQL 18 or newer, its TLS and the
  [three logins and socket rule](../operations.md#provisioning-once-as-a-database-superuser).
- Root's `/etc/baylee-central/deploy-hook.env` with `DEPLOYMENT=staging`.
  Use `AUTO_UPDATE=off` for pushes alone. Check the
  [database and listener settings](../operations.md#settings).
- Root's public pins and three private documents, mode 0600 for the
  documents. Put `central.json` and `migrate.json` in `/etc/baylee-central`
  and `web.json` in `/etc/baylee-app`. Follow
  [Running staging](../operations.md#running-staging) for their contents.
  Give staging its own secrets and configure its gateway and reverse proxy.

A first push lists missing prerequisites, one per line. Before the first
installer runs, your computer checks the signature against the machine's
pins and checks the installer's hash there. The installer installs the
Central and website units, picture socket and worker unit, and the updater
service and timer. It leaves the timer disabled. Later pushes use the
installed `central-deploy`.

## The commands

```sh
cargo xtask staging push
cargo xtask staging status
cargo xtask staging key
```

1. A push waits its turn. A third push replaces the waiting second one.
   Uncommitted changes stay on your computer. Git sends the missing
   history to the builder, which keeps one checkout and one target folder.
2. Cargo builds the four programs with `quick`, incremental with 64 codegen
   units and no link-time optimisation. Unchanged website assets stay put.
   The builder packs and signs `v<version>+quick.<commit>`. A release
   cannot have that version.
3. While your computer sends the package, the builder tries the service
   with synthetic players on a throwaway PostgreSQL. With neither Docker
   nor local PostgreSQL 18 it says the trial was skipped. A failed trial
   fails the command even if the new Central already answers.
4. `central-deploy install --from <folder>` checks the signature, manifest,
   files, host, configuration and health. Only the installer's own
   `DEPLOYMENT=staging` lets it skip waiting for matches, the rehearsal
   on a database copy and the dump. Gateway and backup locks still apply.
   A push can interrupt a game. Push an older commit to go back if its
   migrations still begin with every applied migration in order.

The table gives seconds per step and in all. `status` shows the installed
version, the commit that answers, the last push and how long ago it ended.
It asks the local gateway to reject an empty message. Its reply distinguishes
loaded Central keys from no keys. An inconclusive reply says `unknown`.

## What is not there yet

- A push cannot undo a migration. Use a compatible commit or provision a
  fresh staging database.
- An existing installation needs a version of `central-deploy` that
  understands quick builds. Upgrade it from a signed release first.
- A quick build stays on staging. Build a [release](release.md) for live.
