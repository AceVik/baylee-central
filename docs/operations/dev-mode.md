# Running Central locally

[Documentation](../README.md) › [Operations and development](README.md)

**What this is.** A reference for running Central locally. **For** new developers.

**In short.** The development command binds to loopback. Account tests use an isolated database and the usual authorization checks.

Run with `cargo run --locked -p central-service -- --dev`. The explicit flag is
required. Defaults: http://127.0.0.1:28780, 64 KiB request bodies, 32 concurrent
connections. Environment settings:

- BAYLEE_CENTRAL_LISTEN: numeric loopback socket address; port 0 selects a free port.
- BAYLEE_CENTRAL_REQUEST_BYTES: 1024..1056768 (native mode requires the upper bound).
- BAYLEE_CENTRAL_CONCURRENT_REQUESTS: 1..128.

Keep the names uppercase. Central rejects unknown settings in the reserved
namespace. The local process uses the same authorization rules as the
service. Use synthetic data and separate configuration and storage for
each run.

## Which listener to use

`/health/live` checks that the process is running. The plain `--dev`
[router](../../crates/central-http/src/boundary.rs) returns 503 at
`/health/ready` by design. For accounts use `--dev-accounts-stdin` with a
disposable PostgreSQL database. For the website use `cargo xtask dev-site`.

Current HTTP scope of `--dev`: native local tooling only; exact Host, no browser
Origin or Fetch-Metadata, no CORS, no keep-alive. Host and Origin filtering is
defense in depth, not authentication. A body that is late (not there a quarter
of a second after its headers) or larger than 64 KiB needs one of its address's
four places among a quarter of the listener's connections, else 429
([operations](../operations.md#the-account-listeners-connections)); every local
run is one address, `127.0.0.1`. The website's browser listener has its
own origin and CSRF policy ([web accounts](../accounts/web-accounts.md)); for local runs
`--dev-accounts-stdin` can serve it for a numeric loopback page origin with
every other check unchanged ([native login](../accounts/native-login.md)).

## Reusable libraries

The [architecture](../architecture.md) shows where `central-api`,
`central-client` and `central-crypto` fit. The SDK keeps the caller’s
transport separate from the protocol. Database connections and signing
configuration belong on the service side.

Public Rust APIs are documented; no pre-1.0 stability guarantee yet. Library users
must preserve trusted input and transactional persistence requirements. No release
to crates.io until license/API/security gates pass.

Use `cargo xtask gate` and `cargo xtask smoke` on any platform
([xtask](xtask.md)). Smoke tests launch their own server
on an ephemeral loopback port and always stop that exact process, checking port
closure. Agent-started interactive clients must likewise be closed after testing.
Use `cargo xtask smoke --exercise-failure` to deliberately fail immediately after
startup and verify the same cleanup path. It must report Synthetic development
failure only after cleanup; a cleanup error is a failure, not an expected result.
CI exercises both paths on Linux x86-64, the server's one platform (owner,
29.10.2026; [xtask](xtask.md#which-runner-runs-what)). Cleanup probes have
deadlines and require a refused connection; a probe timeout is not proof of closure.

The policy checker scans all first-party source trees, including hidden paths.
Targets and workspace members cannot live under excluded .git/target/node_modules
directories or import sources through filesystem links. Dependency versions and
Cargo feature names must match the reviewed inventory exactly. Synthetic fixtures
test these boundaries, while compiler probes cover expanded/generated Rust.

Native platforms: the server is built and tested for Linux
x86-64 (CI runner `ubuntu-24.04`). The crates the Baylee
client links (central-api, central-client, central-crypto) are checked on Linux
x86-64, Windows x86-64, macOS ARM64 and x86-64 (CI: windows-2025, macos-15 and
macos-15-intel run `cargo xtask gate --client`).

For the isolated PostgreSQL 18 fixture see [database development](database-development.md)
and `cargo xtask postgres`. Production modes are in the [runbook](../operations.md).
