# Source and graph reviews

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** The recorded changes to the reviewed sources and their dependency graph.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## One signature generation again

The dependency upgrade the owner asked for on 18.11.2026
(docs/history/upgrade-2026-11-18.md) takes jsonwebtoken 12.0.0
with jsonwebtoken-openssl 3.0.0. jsonwebtoken 12 builds on signature 3.0.0
(`alloc`, `rand_core`), so signature 2.2.0 leaves the graph and one
generation serves Ed25519 and the JWT provider trait. The guard pins
signature 3.0.0 with exactly the callers ed25519 and jsonwebtoken and
exactly those two features, and jsonwebtoken 12.0.0 with no features (its
RustCrypto provider, which would reach p256 and with it elliptic-curve,
stays off). elliptic-curve is still reached from opaque-ke and voprf alone
and crypto-bigint from elliptic-curve alone (checked on the resolved graph
of that day). The negative tests that enable JWT's RustCrypto provider or
add an edge from JWT to the affected arithmetic stay. This is a
trait-inventory change, not an extension of the advisory's reachable-code
exception.

The same day the source fingerprint of `central-crypto` was renewed to
`90a16779381ae9646d5c460fd42db79c060e91b3fd40738f58a9359990aa865c` for one
line of its manifest: `zeroize` 1.9.1 → 1.9.2. No source file, feature or
other dependency of the crate changed; `opaque-sha2` 0.10.9 and `rand`
0.8.8 stay pinned to OPAQUE's generation.

### 22 November 2026 · Ranked seats and large legacy deck imports

The change to the reviewed crate is confined to the gateway JWT claims and their tests. The ranked purpose binds an already signed gateway token to a required 16-byte match ID. A paginated legacy import can attach an optional 32-byte source digest to a claim that already carries the legacy account ID. Validation inspects enum tags, fixed-length bytes, and the public UUID version and variant bits. The signing and verification functions, Ristretto suite, KDFs, and hash-to-group code are unchanged. An independent source review checked both the crate diff and its resolved arithmetic dependency paths against the existing advisory scope. The source fingerprint for this revision is `f626b2a4fa0ede961db84fafe99112bfed8e943fb30b20b2d10ae1948cf70e17`. Source and graph checks continue to fail closed on changes. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### Ranked seat credentials and scoped proof

Independent review compared the entire central-crypto crate against the previously pinned main revision `52f8bd30`. Four files changed. Gateway claims encode a separate `ranked_seat` purpose, optional generation and match-scoped subject. Claims validation checks the UUID shape, match, generation and omission of identity metadata. Regression tests exercise that restriction. The existing one-hour maximum was moved to a shared constant and re-exported through its former path. Signing and signature verification still use the same Ed25519 implementation. The proof parser in central-api accepts exactly 32 lowercase hexadecimal characters and decodes into 16 bytes; the authority checks the scoped admission in its transactional store.

The manifest, fixed Ristretto OPAQUE suite and its OPRF/TripleDH callers are identical to the previous review. Locked all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of `elliptic-curve 0.13.8`; its callers remain `opaque-ke 4.0.1` and `voprf 0.5.0`. The changed paths operate on bytes, public integer fields and timestamps. They introduce no new caller of the affected arithmetic. Existing graph and source-mutation checks continue to apply. The independently computed whole-crate SHA-256 is `fa10ed2a3713c2f3625bce90f1cda9bbd037d2b714e9b9ba495d1f272e66449a`. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### Context identifier and replay cache tests

Independent review compared the entire `central-crypto` crate against the previously pinned main revision (`fa10ed2a…`). Only two files changed, both test-only: `src/context.rs` adds a `#[cfg(test)]` module checking UUIDv7 version/variant boundaries, issuer/epoch bounds and single-bit AAD uniqueness, and `src/jwt/tests.rs` adds replay-cache expiry-boundary and zero-capacity/non-eviction tests. Production code, `Cargo.toml`, `Cargo.lock`, the fixed Ristretto255 OPAQUE suite and its OPRF/TripleDH callers are unchanged. Locked all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of `elliptic-curve 0.13.8`, called only by `opaque-ke 4.0.1` and `voprf 0.5.0`. Existing graph and source-mutation checks continue to apply. The independently computed whole-crate SHA-256 is `82d4fdc9bba676d52515dd77ccb1eb875520939886c0e7cb63258e34158a9289`. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### `sha2` 0.11.2 in the manifest

The dependency upgrade the owner asked for on 25.11.2026
(docs/history/upgrade-2026-11-25.md) changes one line of the reviewed crate: its
manifest's `sha2` pin, 0.11.1 → 0.11.2, the hash the vaults and chat use. No source file, feature
or other dependency of the crate changed; `opaque-sha2` 0.10.9 and `rand` 0.8.8 stay pinned to
OPAQUE's generation, so the Ristretto255 OPAQUE suite and its OPRF/TripleDH callers resolve exactly
as before. The graph guard, which runs before the source check, passes unchanged: locked
all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of `elliptic-curve 0.13.8`,
called only by `opaque-ke 4.0.1` and `voprf 0.5.0`. The whole-crate SHA-256 was computed by a
separate implementation of the same algorithm, which reproduces the previous pin
(`82d4fdc9…`) on the tree before this change, and is
`31c963b62ac4de941163a139d59478822448ae3a0b00f8241f1fd77704323506`. This is the implementing
agent's review, not an independent audit. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### `sha2` back to 0.11.1

#120 ("Restore the reviewed SHA-2 pin") set the manifest's `sha2` pin back
to `=0.11.1` and the source pin back to `82d4fdc9…`, the tree the record
of 25 November started from (0.11.2 has since been yanked). The record
above describes the step up; this one records the step back, which
restored a reviewed state and needed no new review.

### The assistant's sealed key

The change adds `src/sealed.rs` behind the `server` feature and the two
lines in `src/lib.rs` that declare it: Central's own small secret, the
assistant's provider key, sealed in its database
(`docs/security/crypto-protocol.md` §"Sealed settings"). HKDF-SHA-512 derives a
32-byte key from `ServerKeys::to_secret_bytes` with a salt naming the
purpose (an empty one is refused) and the info `seal`; XChaCha20-Poly1305
seals with a fresh 24-byte nonce from `getrandom`; the associated data is
the version byte followed by the caller's (the host the key belongs to).
Key, input bytes, plaintext copies and the opened secret are `Zeroizing`;
the key is neither `Clone` nor serializable and is redacted in `Debug`;
every failure returns `CryptoError::Invalid` and nothing panics on input.
Tests cover a known answer for a fixed setup, every bit after the version,
each wrong version, a seal one byte short or long, exactly the overhead,
the largest seal plus one, other associated data, another key and another
purpose.

The manifest and `Cargo.lock` are unchanged: `hkdf` 0.13.0, `sha2` 0.11.1,
`chacha20poly1305` 0.11.0 and `getrandom` 0.4.3 were already direct
dependencies of the crate. The only new call into the OPAQUE side is the
existing `to_secret_bytes`, now on each save and reload, whose path
(`ServerSetup::serialize`, the scalar's and the compressed point's byte
encoding in `opaque-ke 4.0.1`'s Ristretto255 group) is curve25519-dalek
encoding with no `elliptic-curve` or `crypto-bigint` arithmetic. Locked
all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of
`elliptic-curve 0.13.8`, called only by `opaque-ke 4.0.1` and
`voprf 0.5.0`. A second model reviewed the construction, the caller's host
binding and this reachability on the file before its findings went in;
those changes (the version in the associated data through `bound`, the
known answer through `sealed_under` with a fixed nonce, the extra length
cases, the empty purpose) were made after its read.
The whole-crate SHA-256 was computed by a separate implementation of the
same algorithm, which reproduces `82d4fdc9…` on main, and is
`ca517ea164359b5582138198e61c14b1c421c548f9908d685e0168e630a3e89a`. This is
an agent's review, not an independent audit.
[RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### `serde_json` 1.0.157 in the JWT manifest

The reviewed crate changes one line, the optional `serde_json` pin used
when its `jwt` feature is enabled. Version 1.0.157 fixes the raw JSON
validation and stack-usage advisories. The lockfile keeps the same
dependencies for `serde_json`, and the approved features stay `default`,
`raw_value` and `std`. The fixed Ristretto suite and its callers still
resolve `crypto-bigint` 0.5.5 through `elliptic-curve` 0.13.8, whose callers
remain `opaque-ke` 4.0.1 and `voprf` 0.5.0. The source fingerprint is
`22c0f01e420ebfd168358840cc8db32cd36a073615bac2035c57528a9170db48`.
[RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html)
· [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html)

### `serde` 1.0.230 in the JWT manifest

The registry yanked `serde`, `serde_core` and `serde_derive` 1.0.229, and the
reviewed crate changes one line again: the optional `serde` pin used when its
`jwt` feature is enabled moves to 1.0.230. The patch syncs `serde`'s
`rust-version` with `serde_derive`'s (1.71), drops build-script cfgs for older
compilers and no longer marks the inherent impls of `#[serde(remote)]` as
automatically derived; no `unsafe` line changes and no dependency is added.
The approved features of the three packages stay as they were. No source file of the crate
changes. The fixed Ristretto suite and its callers still resolve
`crypto-bigint` 0.5.5 through `elliptic-curve` 0.13.8, whose callers remain
`opaque-ke` 4.0.1 and `voprf` 0.5.0 (`cargo xtask crypto-scope` checks the
graph). The source fingerprint is
`a7a253268efa858ebc097b09ac3f66cf8d254af6f345f54390df08002fce6ea0`. This is
an agent's review, not an independent audit.

### `sha2` 0.11.3, `hpke` 0.15.2 and `getrandom` 0.4.4

The reviewed crate's manifest moves three pins, the upgrades held back since
30.11 (`docs/history/upgrade-2026-12-09.md`); no source file of the
crate changes. `sha2` 0.11.3 fixes its big-endian `aarch64` and 32-bit
RISC-V backends and brings 0.11.2's refactored `soft` backends (0.11.2
itself was yanked); the changed `unsafe` lines are NEON loads by index and
reads of the round constants by a const index bounded by a
`const { assert!(…) }`. `hpke` 0.15.2 changes no `unsafe` line and no
feature. `getrandom` 0.4.4 asks Apple's `CCRandomGenerateBytes` instead of
`getentropy` on Apple targets and moves its UEFI-only `r-efi` to 7. None of
the three is on the advisory's path: the fixed Ristretto suite and its
callers still resolve `crypto-bigint` 0.5.5 through `elliptic-curve` 0.13.8,
whose callers remain `opaque-ke` 4.0.1 and `voprf` 0.5.0; the graph check
now expects `hpke` 0.15.2 with the same features and callers. The source
fingerprint is
`6df70bc36646cfcaed7c3c58e81d4f53dbf9e02eaa6ce174819fa7303d6c47cd`; the
owner gave the go for it in the project thread on 9.12.2026 ("Go
6df70bc3"). This is an agent's review, not an independent audit.

### The crate's licence

`central-crypto` became `MIT OR Apache-2.0` (owner, 10.12.2026; earlier
`AGPL-3.0-only`) in #161, because the Baylee client links it: the manifest's
`license` field and its comment change, and `LICENSE-MIT` and
`LICENSE-APACHE` join the crate. No source file, dependency, feature or
build script of the crate changes, so the advisory's path is as on
9.12.2026: the Ristretto suite still resolves `crypto-bigint` 0.5.5 through
`elliptic-curve` 0.13.8, whose callers remain `opaque-ke` 4.0.1 and `voprf`
0.5.0. #161 left the fingerprint as it was, so `crypto-scope` failed on
`main` from 10.12. The source fingerprint is
`7626897c4c594da3211d60e5cc437329f4b4b6414d8721a89687fb45def74507`; the
owner asked in the project thread on 14.12.2026 to repair `main` ("dann
main reparieren"). This is an agent's review, not an independent audit.

### `hpke` 0.15.3

The reviewed crate's manifest moves one pin, `hpke` 0.15.2 to 0.15.3, held
back on 14.12.2026 (`docs/history/upgrade-2026-12-15.md`); no
source file of the crate changes. The release fixes a panic of
`setup_sender`/`setup_receiver` with `ExportOnlyAead` and a SHAKE or
TurboSHAKE KDF and parses X-Wing private keys through `x_wing`, both behind
features this crate does not enable; for its one suite (DHKEM(X25519,
HKDF-SHA256), HKDF-SHA256, ChaCha20-Poly1305) the only new code is a
comparison of the AEAD's id with the export-only id before `open` and
`seal`, constant and false here. No `unsafe` line, feature or dependency of
`hpke` changes, and the pairing tests with RFC 9180's Appendix A.2.1 and
A.2.2 pass. With it, `cpufeatures` 0.3.2 enters the lock file under `sha2`,
`sha1`, `chacha20`, `poly1305`, `argon2` and `curve25519-dalek` 5.1.0
(a new build script and an Android-only FFI call, disclosed in the
inventory); it is not on the advisory's path. The fixed Ristretto
suite and its callers still resolve `crypto-bigint` 0.5.5 through
`elliptic-curve` 0.13.8, whose callers remain `opaque-ke` 4.0.1 and
`voprf` 0.5.0; the graph check now expects `hpke` 0.15.3 with the same
features and callers. The whole-crate SHA-256, computed by a separate
implementation of the same algorithm that reproduces `7626897c…` on
`main`, is
`7fe06787ca343081f3dedbb2ad004f389f5bcd9a1ce510fbf9d0c191e10ffb91`; the
owner approved the new fingerprint with the upgrade in the project thread
on 15.12.2026 ("Ja zu cpufeatures, hpke und moxcms"). This is an agent's
review, not an independent audit.

### A token for one act on one game

The change to the reviewed crate is confined to the gateway JWT claims,
their tests and one shared constant. `src/jwt/claims.rs` gains the purpose
`admin_act`, the optional claim `act` (an act and a 16-byte game id) and
their rules in `well_formed`: the purpose and the claim only together, both
ids of UUID version 7, nothing that says who the subject is, and a life of
at most `GATEWAY_ACT_SECONDS`, 60 seconds, declared in `src/lib.rs`. The
rules of the other purposes are the same; the five "is absent" conditions
of a ranked seat moved into one function that both use. The tests fix every
other token to the byte with vectors computed apart from the crate. The
changed code compares enum tags, public id bytes and two timestamps.
Signing, verification, the header, the fixed Ristretto suite, the KDFs and
the hash-to-group code are unchanged, as are the manifest and `Cargo.lock`.
So the advisory's path is as on 15.12.2026: `crypto-bigint` 0.5.5 through
`elliptic-curve` 0.13.8, whose callers remain `opaque-ke` 4.0.1 and `voprf`
0.5.0 (`cargo xtask crypto-scope` checks the graph before the sources). The
whole-crate SHA-256, computed by a separate implementation of the same
algorithm that reproduces `7fe06787…` on `main`, is
`70d3dd20b1aff20374ac989eb37a1e2313dc26f517252f4020b5993c07b10557`. This is
the implementing agent's review, not an independent audit.

### A token for one order at a gateway

Compared with `dcbe43fc`, the last reviewed tree, three files of the crate
differ: `src/jwt.rs`, `src/jwt/claims.rs` and `src/jwt/tests.rs`. The claims
gain the purpose `admin_order` and the optional claim `order`: a closed list
of eight orders, each with the one thing it is about, a 16-byte id or a
card's number. `well_formed` takes the purpose and the claim only together
and never beside `act`, asks that the object is named, allows a ranked match
only for the two orders about a game, and holds the token to the rules of an
act's: nothing that says who the subject is, and a life of at most
`GATEWAY_ACT_SECONDS`, whose check moved into a function both use. For the
other purposes the match gained one position that must be empty; the fixed
vectors of the older tokens pass unchanged.

The question the advisory asks is whether any of this reaches
`crypto-bigint`'s arithmetic. It does not. The new code compares enum tags,
public id bytes and two timestamps, and none of it is secret: it is what the
token says in clear. The token is signed and verified as every other one,
through `ed25519-dalek` on `curve25519-dalek`; neither that code, the header,
the replay cache, the fixed Ristretto suite, the KDFs nor the hash-to-group
code has changed. The crate's manifest, its features and `Cargo.lock` are
the same bytes as at `dcbe43fc`, so the only path to the affected
arithmetic is still `crypto-bigint` 0.5.5 under `elliptic-curve` 0.13.8,
whose callers remain `opaque-ke` 4.0.1 and `voprf` 0.5.0 (`cargo xtask
crypto-scope` checks the graph before the sources). The exception stands as
it was and covers nothing new.

The whole-crate SHA-256, computed by a separate implementation of the same
algorithm that reproduces `70d3dd20…` on `dcbe43fc`, is
`64f5d3b11dc99c8d9db9e6aea14fb7e71fcd4908dd98188bd53eb93516243fa0`. This is
the implementing agent's review, not an independent audit.

### The page puts its key and its question away

Compared with `c1c678b8`, the last reviewed tree, four files of the crate
differ: `src/pairing.rs`, `src/vault.rs`, `src/vault/page.rs` and
`src/pairing/tests.rs`. All of it is for Baylee's own page alone
([signing in from Baylee's own page](../accounts/page-sign-in.md)), which the browser
closes and opens again. `ClientPairing::put_away` and `take_up` give the
private key and the verifier of a pairing's client half as bytes, in a buffer
that is wiped when it is dropped, and make the half of them. `PageHalf` is 32
random bytes that Central keeps with a page session; it wraps the master key
for what the page keeps, in the format of the password wrapper (the same
`seal` and `open`, XChaCha20-Poly1305 with the context as associated data),
under a key HKDF-SHA-512 makes of it with a salt of its own. No line that was
there has changed: not the seals, the claim, the approval, the OPAQUE flow, the
KDFs or the tokens.

The first form of this change gave the 32 bytes of the master key to its
callers (`MasterKey::put_away`). The review of the whole change found that what
the page keeps would then open after its session had ended, and that way out of
the crate is gone again: no caller can read the master key's bytes.

The question the advisory asks is whether any of this reaches
`crypto-bigint`'s arithmetic. It does not. Bytes are drawn, copied and hashed,
their length is checked, one more wrapper is made by the cipher that makes the
others, and `ClientPairing::take_up` makes the public key of its private one
with `hpke`'s `sk_to_pk`, one X25519 multiplication on `curve25519-dalek`, as
the key's generation makes it. The manifest, the features and `Cargo.lock` are
the same bytes as at `c1c678b8`, so the only path to the affected arithmetic is
still `crypto-bigint` 0.5.5 under `elliptic-curve` 0.13.8, whose callers remain
`opaque-ke` 4.0.1 and `voprf` 0.5.0 (`cargo xtask crypto-scope` checks the
graph before the sources). The exception stands as it was and covers nothing
new.

The whole-crate SHA-256, computed by a separate implementation of the same
algorithm that reproduces `64f5d3b1…` on `c1c678b8`, is
`5b12c573095f91726f748dcdfca0ce4f4a6cf561f865695238b37b9c9609eac2`. This is the
implementing agent's review. The review of the whole change by another model,
which the owner asked for before anything is merged, looks at this form of it
again; `Review: pending`.

### Every order about a gateway itself

Compared with `2840d69b`, the last reviewed tree, four files of the crate
differ: `src/jwt.rs`, `src/jwt/claims.rs`, `src/jwt/tests.rs` and the new
`src/jwt/order.rs`. `OrderClaim` moved into that file and grew from eight orders
to the closed list a gateway has now, among them a maintenance, a limit, a switch
and a release. An order names its object with an id, a number or an `OrderName`,
which is 1 to 64 of `A-Z a-z 0-9 . - _` begun with a letter or a digit and is
checked as it is read. `well_formed` holds the minutes of a maintenance and of a
log to their bounds beside the checks there were. What the other purposes ask of a
token is unchanged.

The question the advisory asks is whether any of this reaches
`crypto-bigint`'s arithmetic. It does not. The new code compares enum tags, public
names and small numbers, and none of it is secret: it is what the token says in
clear. The token is signed and verified as every other one; neither that code, the
header, the replay cache, the fixed Ristretto suite, the KDFs nor the vault has
changed. The manifest, the features and `Cargo.lock` are the same bytes as at
`2840d69b`, so the only path to the affected arithmetic is still `crypto-bigint`
0.5.5 under `elliptic-curve` 0.13.8, whose callers remain `opaque-ke` 4.0.1 and
`voprf` 0.5.0 (`cargo xtask crypto-scope` checks the graph before the sources). The
exception stands as it was and covers nothing new.

This review came after the change: the commit that brought the orders (`6d04da8c`)
left the fingerprint as it was, and the gate refused the branch until now. The
whole-crate SHA-256, computed by a separate implementation of the same algorithm
that reproduces `5b12c573…` on `2840d69b` and `64f5d3b1…` on `c1c678b8`, is
`862c72698773fdc8d90871b5173123a449cb6bec153c3f0c05d7497650914e3d`. This is the
review of the agent that merged the change, not an independent audit.

### An order's name without `Debug`

Compared with the tree of the review above, one file of the crate differs:
`src/jwt/order.rs`. `OrderName` no longer derives `Debug`, as no claim type does, and
`OrderClaim::well_formed` is public, so that the identity service can refuse an order that
names nothing or is out of its bounds before it grants anything. The signer and the verifier
call the same function as before, and its body is unchanged. A derive is gone and a visibility
is wider: neither computes anything, let alone with `crypto-bigint`, whose callers, features
and locked version are what they were. The exception stands as it was.

The whole-crate SHA-256, computed by the same separate implementation, is
`adc88e22ebf7cda7afe4181ecce0282358947520966d450bb1960809841f4e3e`. This is the review of the
agent that made the change, not an independent audit.

## The release package's signature

`crates/central-package` is the second caller of `ed25519-dalek` 3.0.0: the
release pipeline signs a package's manifest with it and the server's installer
checks that signature (`verify_strict`). It is a crate of its own, not a module
of `central-crypto`, so that the installer, which runs as root, links neither
OPAQUE nor any other secret-bearing code. `central-crypto` is unchanged, and so
is its fingerprint.

The new edge is `ed25519-dalek ← central-package`. `ed25519-dalek` runs on
`curve25519-dalek` 5.1.0, which depends on neither `elliptic-curve` nor
`crypto-bigint`, and `central-package` depends on nothing else of this scope,
so the only path to the affected arithmetic stays `crypto-bigint` 0.5.5 under
`elliptic-curve` 0.13.8, called by `opaque-ke` and `voprf`. The graph check
names the new caller beside `central-crypto` and refuses a third; versions and
features are the same. The exception covers nothing new. This is the
implementing agent's review, not an independent audit.

## `curve25519-dalek` 4.1.4 and 5.1.1

Both generations move one patch release: 4.1.3 → 4.1.4 under `opaque-ke`
4.0.1 and `voprf` 0.5.0, 5.1.0 → 5.1.1 under `ed25519-dalek`, `hpke` and
`x25519-dalek`. The graph check names the two new versions and refuses every
other one; callers and features are the same, and no crate that uses the
affected bigint arithmetic has moved.

- 4.1.4 repairs `negate_lazy` of the AVX-512 backend (RUSTSEC-2026-0620): the
  bias it subtracts from was 16p and is 32p, so no limb underflows. In 4.1 that
  backend is compiled on nightly only, and Central builds on stable. The rest
  runs nowhere: three lints allowed at five places (`deprecated` once,
  `unused_unsafe` three times, `stable_features` on nightly), the attributes of
  the documentation build, the corrected conditions of two test modules, new
  tests and comments.
- 5.1.1 puts one import and one test of the vector backends behind
  `precomputed-tables`, builds two tests without the table and corrects one
  comment. No code that runs has changed.

Neither changes an encoding, a scalar or a point, and OPAQUE's compatibility
vectors pass as before. This step leaves the files of `crates/central-crypto`
and their fingerprint as they are. RustSec named only `>= 5.1.0` as fixed at
first, so RUSTSEC-2026-0620 stayed ignored until it listed 4.1.4 on 29.12.2026
(rustsec/advisory-db#3838); the exception is gone since. This is the implementing agent's review of the
sources' differences, not an independent audit.

## Two pins of the reviewed crate

`crates/central-crypto/Cargo.toml` moves two exact pins and nothing else in the
crate changes: no source file, no feature, no test. So the fingerprint changes
and the reviewed code does not.

| Package | What its difference does | Why it is harmless |
| --- | --- | --- |
| `thiserror` 2.0.21 → 2.0.27 | The macro reads the text of an `#[error("…")]` more exactly: ranges and `:` inside it, names that are not ASCII, `}` as a fill character. `thiserror-impl` takes `unicode-ident`, already in the graph. | It runs at compile time and writes the text of error messages. It sees no key and has no path to `elliptic-curve` or `crypto-bigint`. |
| `rand_chacha` 0.10.0 → 0.10.1 | `get_word_pos` wraps at the end of the counter. | A dev-dependency: the tests' seeded generator. No build that ships takes it, and nothing here asks for the position. |

The graph check is unchanged and passes. The whole-crate SHA-256,
computed by a separate implementation of the same algorithm that reproduces
`5b12c573…` before the change, is
`877a4d0967a3654a1943736a906554ddaa26a646eaa2967316429f8188893067`. This is the
implementing agent's review, not an independent audit.

## The orders and the two pins together

Two branches changed the crate beside each other: one its orders
([every order](#every-order-about-a-gateway-itself),
[the name without `Debug`](#an-orders-name-without-debug)), the other the two
pins above. They meet in no file: `Cargo.toml` is the one reviewed with the pins, everything
under `src` the one reviewed with the orders. Nothing else is in the merged crate, so
neither review has anything new to look at, and the graph check passes with the pins' versions.

The whole-crate SHA-256 of both together, computed by the separate implementation that
reproduces `877a4d09…` and `adc88e22…` on the two sides, is
`356be03598032f8cd4f0c936ab1d896e37d32e8744d05898320f6c4e441d33d3`. This is the
implementing agent's review, not an independent audit.

## A device's own key

From `356be035…` the crate adds [device verification](../../crates/central-crypto/src/device.rs),
its module declaration and a comment change in `vault.rs`. The [protocol](../security/crypto-protocol.md#a-devices-key)
uses `VerifyingKey::from_bytes`, `is_weak` and `verify_strict` from
`ed25519-dalek` 3.0.0, with `curve25519-dalek` 5.1.1. The module also
uses `getrandom::fill` and `MasterKey`. Its tests sign with the same Ed25519
library. The client library’s transport tests use the existing TLS dependency
`ring`, leaving the two reviewed callers of `ed25519-dalek` unchanged.

The module adds no dependency, version or feature to the crate. It leaves
the OPAQUE suite, its Ristretto group, OPRF and key exchange on the 4.1.4
generation. The device calls add no path to `elliptic-curve` or `crypto-bigint`.
The whole crate before the documentation moves hashes to
`752f155fe1e1f4516a138cab314cd8d81ef00b38dba7c9db1d7aab2fe438551f`. This records a source
review. Independent review is separate.
