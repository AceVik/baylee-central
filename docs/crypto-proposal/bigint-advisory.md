# Bigint advisory scope, 28 October 2026

## Licence-only review, 12 December 2026

Compared `crates/central-crypto` with the last review at `83bd820d`.
Commit `8d67725e` added LICENSE-MIT and LICENSE-APACHE and updated the
manifest licence and its comment. All Rust sources, tests, features and
dependency declarations in the crate are unchanged. The reverse graph
still runs through elliptic-curve 0.13.8, opaque-ke 4.0.1 and voprf
0.5.0. The guarded tree including licence files now hashes to
`7626897c4c594da3211d60e5cc437329f4b4b6414d8721a89687fb45def74507`.
The guard still covers all files. This is a diff review by the author.

## Original assessment

[RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)
describes secret-dependent branches in `crypto-bigint` arithmetic. The advisory
remains valid. This repository retains 0.5.5 as an indirect dependency, with a
reviewed **unreachable-code exception**, not a patched-library claim.

## Reachability review

Rechecked for `0.1.0-beta.9c` on 2026-11-02: the private suite still fixes
Ristretto255 for both OPRF and TripleDH. `opaque-sha2` explicitly names the
same SHA-512 0.10.9 type required by opaque-ke; other application hashes/HMACs
move to the current RustCrypto traits. Argon2 0.6 and Blake2 0.11 add no edge
to elliptic-curve or bigint. The previous Argon2 integration is a test-only
compatibility oracle. Upstream Ristretto implementations and their message
expansion callers were inspected again; no generic suite selection or bigint
arithmetic became reachable. Chat changes consolidate equivalent dependency
aliases and update the test RNG trait; the existing known answers pass.

The reviewed source fingerprint is
`823835c3ae4a69df21a07a4c2975e57ee7c4bd51473d1fa28ea5437f9ffc1e10`
(§"Changes since the review", 13 November 2026).
Source mutation/link checks and all exact caller/feature negative checks remain
mandatory. The source fingerprint's SHA-256 hexadecimal encoding is unchanged
by its migration to digest 0.11.

`opaque-ke 4.0.1` and `voprf 0.5.0` require `elliptic-curve 0.13.8`, which
requires bigint 0.5. An independent lockfile bump to the corrected >=0.7.6
generation is incompatible. The published OPAQUE prerelease also retains the
old dependency. No crypto fork, protocol replacement or credential migration is
introduced to silence the scanner.

The unchanged private `central-crypto::opaque::Suite` fixes both OPRF and
Triple-DH to Ristretto255, with SHA-512. Its upstream implementations use
`curve25519-dalek 4.1.3` points/scalars for multiplication, reduction and inversion.
The reached `elliptic-curve::hash2curve::ExpandMsgXmd` and `Domain` helpers use
hashes, byte arrays, XOR and public lengths, without bigint arithmetic. `U256`
there is a typenum length. Neither callers nor remote messages can select a
different suite. Client, server and browser share this fixed implementation.

Reviewed sources (registry checksums remain in Cargo.lock):

- `crates/central-crypto/`, especially `src/opaque.rs` and `src/opaque/server.rs`.
- [opaque-ke's Ristretto implementation](https://docs.rs/crate/opaque-ke/4.0.1/source/src/key_exchange/group/ristretto255.rs).
- [voprf's Ristretto implementation](https://docs.rs/crate/voprf/0.5.0/source/src/group/ristretto.rs).
- [elliptic-curve's message expansion](https://docs.rs/crate/elliptic-curve/0.13.8/source/src/hash2curve/hash2field/expand_msg/xmd.rs)
  and [domain handling](https://docs.rs/crate/elliptic-curve/0.13.8/source/src/hash2curve/hash2field/expand_msg.rs).

This agrees with the sibling native client's existing reviewed scope in
`docs/central-login.md`. It is a source reachability review, not a new external
cryptographic audit or a general safety statement about bigint 0.5.5.

## Re-review for the legacy store's check, 30 October 2026

`central-crypto` gained `src/legacy.rs` behind `server` (Argon2id under the
official gateway's fixed parameters, for the legacy store's sign-in,
[native login](../native-login.md#legacy-login)) and `pub(crate)` on the
OPAQUE stretch's module and its `WorkBuffer`. The new module calls `argon2`
through opaque-ke's re-export alone (blake2,
base64ct, password-hash), which was already compiled in as opaque-ke's KSF;
`argon2`, `blake2`, `password-hash` and `base64ct` neither depend on nor
mention bigint or elliptic-curve. No suite, group, OPRF or key-exchange type
is touched; `FixedKsf` and its 64 MiB profile stay private to `opaque`. The
manifest and the lockfile are unchanged. Reverse dependencies stay `crypto-bigint ← elliptic-curve ←
opaque-ke/voprf ← central-crypto`, and the graph guard's versions and
features are unchanged. Reviewed by an independent agent pass (no finding on
reachability; its one hygiene finding, that argon2's own H0 and final block
are not wiped without argon2's `zeroize` feature, holds for the OPAQUE stretch
as well and waits for that feature's approval) and by the author; the
fingerprint is pinned again (`crypto_scope/sources.rs`). The gateway's own hash is reproduced by the module's test
vector and was checked against OpenSSL's Argon2id.


**argon2's `zeroize` feature, the same day.** The owner approved argon2's
`zeroize` feature (the crate itself was approved for the legacy check), so
`central-crypto` names `argon2 =0.5.3`, the version opaque-ke already uses,
as a direct dependency with that feature alone, and `legacy.rs` imports it
from there instead of through the re-export. No package is added: the
lockfile gains the edge `argon2 → zeroize` (zeroize was in the graph) and
`central-crypto → argon2`. Features unify, so the OPAQUE stretch's argon2 is
the same crate with the same feature: argon2 now wipes its own H0 and final
blocks for both, which closes the review's hygiene finding above; the
caller-owned work buffer is still wiped by `WorkBuffer`. Bigint's consumers
and the graph guard's versions and features are unchanged. Reviewed by the
author (a manifest line and an import); the fingerprint is pinned again.
## Enforcement

`cargo xtask crypto-scope` is mandatory in `cargo xtask gate` on every native CI
platform and in the dependency job **before** audit/deny. It checks:

- Exact registry versions/sources and features of the five reviewed upstream
  packages and of the pairing's three (`hpke`, `x25519-dalek` and the second
  `curve25519-dalek` generation, 5.0.0, beside 4.1.3); no other duplicate
  versions, and no missing resolution nodes.
- All-feature metadata without target filtering, including inactive optional
  consumers. Reverse dependencies must remain
  `crypto-bigint ← elliptic-curve ← opaque-ke/voprf ← central-crypto`.
- Central crypto must be the workspace member at the expected manifest path.
  Its entire crate tree, including manifest and tests, must match the reviewed
  SHA-256 fingerprint. Added, removed, renamed or changed files fail; links fail.
  Relative paths use `/`, text normalizes CRLF to LF, and fields are length-prefixed.

The fingerprint is pinned in `crates/xtask/src/crypto_scope/sources.rs`, not
automatically regenerated. A change requires source/graph review, regression
validation and a review-record update. Synthetic negative tests cover changed
sources/versions/features, new consumers at every affected boundary, missing or
duplicate nodes, and source-tree edits/additions/removals/renames/links.

`.cargo/audit.toml` and `deny.toml` name only this advisory exception. Audit and
deny alone do not establish its applicability: run the scope check and full
gate too. Other advisories and all existing warnings remain blocking.

## Removal condition

Remove both exceptions and this guard when a compatible maintained upstream
OPAQUE/VOPRF stack no longer resolves the affected bigint. Before migration,
review the complete graph and run published vectors, stored-credential/wire
compatibility checks and the browser rebuild. No protocol, KDF strength, data
format, cryptographic dependency or new dependency-internal operations changed
in this fix.

## Changes since the review

Each change to `central-crypto` repeats the source and graph review for it,
moves the fingerprint only afterwards, and is recorded here.

### 30 October 2026: two values derived from the master key

`src/vault/derived.rs` (with `tests/derived-vectors.py`) derives the key
check and a local vault's key from the master key with HKDF-SHA-512
(`../crypto-protocol.md` §"Derived from the master key"), and
`Context::bound` became `pub(crate)` for it. No dependency, feature or graph
edge changed: `hkdf` and `sha2` were `central-crypto`'s already. Neither value
touches `opaque::Suite`, its Ristretto arithmetic or `elliptic-curve`, so
the reachability above is unchanged. Fingerprint `3d0f6adb…`; a second
model reviews the change before it lands (`Review: pending`).

### 30 October 2026: the pairing's seal

`src/pairing.rs` (tests in `src/pairing/tests.rs` and
`tests/pairing-vectors.py`) adds the pairing's MACs, its comparison code and
its RFC 9180 seal through `hpke` 0.15.1 (`../dependency-proposal/hpke.md`);
`MasterKey` gained two crate-private accessors for the seal. The graph
gained `hpke` 0.15.1 (from `central-crypto`), `x25519-dalek` 3.0.0 (from
`hpke`) and a second `curve25519-dalek`, 5.0.0 (from both), whose
`fiat-crypto` 0.3.0 sits behind a cfg no build sets. All-feature metadata
shows none of them depending on `elliptic-curve` or `crypto-bigint`:
`crypto-bigint`'s only caller is still `elliptic-curve`, whose only callers
are still `opaque-ke` and `voprf`. The seal's X25519 shares no type with the
Ristretto suite, which is unchanged. The guard now pins the three, their
features and reverse edges, exactly the two `curve25519-dalek` generations,
and 4.1.3's callers (`opaque-ke`, `voprf`), which it did not pin before; a
third generation, a new consumer of any of them or another feature fails
(`graph/tests.rs`, and with the 5.0.0 pin removed two of its tests fail).
Fingerprint `b3ab6d24…`; `Review: pending`, as above.

After the second model's review of the same day, `KeyCheck` derives `Clone`
only: equality was variable-time and unused. No other source, dependency or
edge in `central-crypto` changed. Fingerprint `2cb6fb13…`.

The owner then chose HPKE's PSK mode for the seal: `seal_for_pairing` and
`open` take the link's secret, which becomes the pre-shared key with the
handle as its ID (`hpke`'s public `PskBundle`, no new feature or edge), and
the tests add RFC 9180 Appendix A.2.2. The graph and the reachability above
are unchanged. Fingerprint `d7adcac6…`.

### 31 October 2026: the legacy store's check and the pairing together

Merging the pairing onto the legacy store (§"Re-review for the legacy
store's check", fingerprint `a55d829a…`) changes no line of either reviewed
change. They touch different files but two: the manifest, where each adds
its own dependencies (`argon2` with `zeroize`; `hmac`, `hpke` and
`getrandom`'s `sys_rng`), and `lib.rs`, where each adds its own module.
Both reviews stand as written. Fingerprint `36dc9ccf…`.

### 31 October 2026: the crate keeps the AGPL under the new workspace licence

The source-available workspace licence (PR #9) does not apply to
`central-crypto`, which the Baylee client links: its manifest replaces
`license.workspace = true` with `license = "AGPL-3.0-only"` and a comment
saying why. Merged onto the pairing and the legacy store (fingerprint
`36dc9ccf…`), those two manifest lines are the only difference in the crate
tree. No source, dependency, feature or graph edge changed, and the reviews
above stand. Fingerprint `6db63ad9…`.


### 11 November 2026: registration's proof of work with a cost in memory

`src/proof.rs` is new and `lib.rs` names it (`pub mod proof;`, on every
build, not behind `server`: the page's Worker searches with it and Central
checks with it, [registration abuse](../registration-abuse.md) §"A proof
that costs memory"; the owner accepted the change on 11 November 2026,
[crypto protocol](../crypto-protocol.md) §"Registration's proof of work").
The module calls four items of `argon2` 0.6.0, already the crate's direct
dependency with its one feature (`zeroize`): `Params::new`, `Argon2::new`,
`Block::default` and `hash_password_into_with_memory`, the calls
`legacy.rs` and the OPAQUE stretch make. Its inputs are public (a label,
Central's nonce, a part's index, a counter) and it derives no key. Its test
compares one output with the Argon2 that `opaque-ke` brings, the
development dependency `opaque/stretch.rs` already used as its oracle, and
its pinned output was reproduced with OpenSSL 4.1.0's Argon2id.

Neither the manifest nor the lockfile changed: no package, feature or graph
edge is new, and `argon2`, `blake2`, `password-hash` and `base64ct` still
neither depend on nor mention bigint or elliptic-curve. The module shares no
type with `opaque::Suite`, its group, the OPRF or the key exchange, which
are unchanged; reverse dependencies stay `crypto-bigint ← elliptic-curve ←
opaque-ke/voprf ← central-crypto`. The reachability above is unchanged.
Fingerprint `52af94ea…`. This is the author's source and graph review
(one agent pass, the one that wrote the module).

A second reading the same day, by the agent pass that took the change into
the website's branch (another pass of the same model, not another model
and not a person): `proof.rs` line by line against the paragraph above;
the diff of the manifests and the lockfile, which is empty; the pinned
output computed again with OpenSSL 4.1.0's Argon2id from the bytes the
test's comment names, equal to the test's; and Central's side, which
allocates for a check only at the price it kept with the nonce, never
above its own 16 MiB (`central-identity`'s `challenge.rs`). It found
nothing to change. A review by another model or a person is still open
(`Review: pending`).

### 13 November 2026: the token format and the proof of work together

Combining the session tokens (§"Re-review for the token format", fingerprint
`aea8b222…`) with the website's release, which brought the proof of work above
(fingerprint `52af94ea…`), changes no line of either reviewed change. They
touch different files but one, `lib.rs`, where each adds its own module
declaration (`jwt` behind its feature, `proof` on every build); the manifest
is the token format's, since the proof of work changed neither manifest nor
lockfile. Every other file of the crate is byte for byte one side's, which was
checked file by file against both branches, and each side's fingerprint was
recomputed from its own tree before the combined one was pinned. Checked by
running: `cargo xtask crypto-scope` (graph guard, then the fingerprint) passes,
and `cargo tree -i crypto-bigint --all-features`, read in full on the final graph
(with the profile pictures' codec crates merged as well, which reach neither),
still shows exactly `crypto-bigint <- elliptic-curve <- opaque-ke/voprf <-
central-crypto`, and from there only Central's own crates. Both
reviews stand as written. Fingerprint `ddbb3498…`. This is the merging agent's
check, not an independent review.

Later the same day one comment in `src/proof.rs` changed: the path of the
browser spec it names moved from `web/e2e-site/` to
`crates/central-web/browser/e2e-site/` when the `web/` folder went. Only
that comment line changed (`git diff` of the crate shows nothing else), so
the review stands and the fingerprint is `823835c3…`.


## Chat source and graph review, 2 November 2026

The imported `central-crypto::chat` is Baylee's `baylee-seal` implementation:
Ed25519 signatures, X25519 wraps, XChaCha20-Poly1305, SHA-256/SHA-512 and HKDF.
The port changes module/import paths and a checked base64 index conversion;
the 117 original vectors/adversarial tests pass unchanged in their expected bytes.
The new account identity uses the existing HKDF-SHA-512 dependency, an independent
domain, the master key, and the fixed issuer/account/epoch context. It is covered
by an independent stdlib HMAC known answer and context-separation tests.

Review of the lock and all-feature resolution shows no new caller of bigint or
elliptic-curve and no change to the private OPAQUE suite. New paths are
`central-crypto → ed25519-dalek 3.0.0 → curve25519-dalek 5.0.0` and direct
`central-crypto → x25519-dalek 3.0.0`. Curve 5 has no elliptic-curve/bigint edge.
Ed25519's `ed25519 → signature` type-trait edge also reaches neither. The guard
now pins these packages' registry sources, versions, enabled features and exact
reverse edges, with negative tests for each new boundary. The existing Ristretto
4 path and its reviewed hash-expansion reachability remain unchanged. This is
an author source/graph review, not an independent cryptographic audit.

Existing SHA-2 0.11.1 and HMAC 0.13.0 enable their safe `zeroize` implementations;
this also enables digest 0.11.3 and block-buffer 0.12.1 wiping. Source inspection
of those feature-gated Drop/Zeroize implementations finds calls to the already
approved zeroize API, no new unsafe blocks, native module or assembly. Existing
unsafe buffer/CPU implementations remain covered by the prior package approvals.
The expanded inventory records these exact features; the owner-approved new
Ed25519 scope is recorded in `docs/dependency-proposal/chat.md`.

## Web Push trait generation — 2026-11-02

The reviewed push graph (docs/dependency-proposal/push.md) adds signature 2.2.0
(`alloc,std`) solely for jsonwebtoken 11.1.0 (no features). The graph guard now
pins both signature generations, their exact callers and features. AWS-LC is the
provider; no new consumer reaches elliptic-curve, crypto-bigint or voprf. Every
previous caller/feature check remains in force, as does the central-crypto source
fingerprint. Negative tests reject enabling JWT's RustCrypto provider or adding
an edge from JWT to any affected arithmetic boundary. This is a trait-inventory
extension, not an extension of the advisory's reachable-code exception.

## Re-review for the token format, 6 November 2026

`central-crypto` gained `src/jwt.rs` and `src/jwt/` behind a new feature `jwt`: the
compact JWS of the session tokens, Ed25519 only. Signing also needs `server`. The new
module imports `ed25519-dalek`, `sha2` 0.11, `base64ct`, `serde`, `serde_json`,
`zeroize` and `getrandom`, all approved and already in the graph with the features
used here, and nothing from `opaque`. No package is added. Nothing that existed
changes except the module's declaration in `lib.rs` and the manifest: no suite, group,
OPRF or key-exchange type is touched, and no `opaque` source differs.

Checked by running, not only by reading: `cargo tree -i crypto-bigint` with all features
still shows exactly `crypto-bigint <- elliptic-curve <- opaque-ke/voprf <- central-crypto`,
and the graph guard, which runs before the source check, passes with its callers and
features unchanged, `ed25519-dalek` keeping `central-crypto` as its only caller. The
new path signs and verifies through `curve25519-dalek` 5.0.0, which has no edge to
`elliptic-curve` or `crypto-bigint`. The affected arithmetic stays unreachable from it.

The new reviewed source fingerprint is
`aea8b222bd01ea3e0faa2682007a2050ef89c34613e07b45b582d1462c7f4904`.
This is the implementing agent's review, not an independent audit. Any later change to
the crate pins the fingerprint again and repeats this check.

Pinned once more the same day: a verified payload, which holds a Central token's capability, is
now wiped when dropped. No import or dependency changed.

## One signature generation again — 2026-11-18

The dependency upgrade the owner asked for on 18.11.2026
(docs/dependency-proposal/upgrade-2026-11-18.md) takes jsonwebtoken 12.0.0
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

### Ranked seat credentials and scoped proof, 23 November 2026

Independent review compared the entire central-crypto crate against the previously pinned main revision `52f8bd30`. Four files changed. Gateway claims encode a separate `ranked_seat` purpose, optional generation and match-scoped subject. Claims validation checks the UUID shape, match, generation and omission of identity metadata. Regression tests exercise that restriction. The existing one-hour maximum was moved to a shared constant and re-exported through its former path. Signing and signature verification still use the same Ed25519 implementation. The proof parser in central-api accepts exactly 32 lowercase hexadecimal characters and decodes into 16 bytes; the authority checks the scoped admission in its transactional store.

The manifest, fixed Ristretto OPAQUE suite and its OPRF/TripleDH callers are identical to the previous review. Locked all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of `elliptic-curve 0.13.8`; its callers remain `opaque-ke 4.0.1` and `voprf 0.5.0`. The changed paths operate on bytes, public integer fields and timestamps. They introduce no new caller of the affected arithmetic. Existing graph and source-mutation checks continue to apply. The independently computed whole-crate SHA-256 is `fa10ed2a3713c2f3625bce90f1cda9bbd037d2b714e9b9ba495d1f272e66449a`. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### Context identifier and replay cache tests, 25 November 2026

Independent review compared the entire `central-crypto` crate against the previously pinned main revision (`fa10ed2a…`). Only two files changed, both test-only: `src/context.rs` adds a `#[cfg(test)]` module checking UUIDv7 version/variant boundaries, issuer/epoch bounds and single-bit AAD uniqueness, and `src/jwt/tests.rs` adds replay-cache expiry-boundary and zero-capacity/non-eviction tests. Production code, `Cargo.toml`, `Cargo.lock`, the fixed Ristretto255 OPAQUE suite and its OPRF/TripleDH callers are unchanged. Locked all-feature metadata still has `crypto-bigint 0.5.5` as a dependency of `elliptic-curve 0.13.8`, called only by `opaque-ke 4.0.1` and `voprf 0.5.0`. Existing graph and source-mutation checks continue to apply. The independently computed whole-crate SHA-256 is `82d4fdc9bba676d52515dd77ccb1eb875520939886c0e7cb63258e34158a9289`. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

### `sha2` 0.11.2 in the manifest, 25 November 2026

The dependency upgrade the owner asked for on 25.11.2026
(docs/dependency-proposal/upgrade-2026-11-25.md) changes one line of the reviewed crate: its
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

### `sha2` back to 0.11.1, 1 December 2026

#120 ("Restore the reviewed SHA-2 pin") set the manifest's `sha2` pin back
to `=0.11.1` and the source pin back to `82d4fdc9…`, the tree the record
of 25 November started from (0.11.2 has since been yanked). The record
above describes the step up; this one records the step back, which
restored a reviewed state and needed no new review.

### The assistant's sealed key, 2 December 2026

The change adds `src/sealed.rs` behind the `server` feature and the two
lines in `src/lib.rs` that declare it: Central's own small secret, the
assistant's provider key, sealed in its database
(`docs/crypto-protocol.md` §"Sealed settings"). HKDF-SHA-512 derives a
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

### `serde_json` 1.0.157 in the JWT manifest, 7 December 2026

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

### `serde` 1.0.230 in the JWT manifest, 9 December 2026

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

### `sha2` 0.11.3, `hpke` 0.15.2 and `getrandom` 0.4.4, 9 December 2026

The reviewed crate's manifest moves three pins, the upgrades held back since
30.11 (`dependency-proposal/upgrade-2026-12-09.md`); no source file of the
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

### The crate's licence, 10 December 2026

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

### `hpke` 0.15.3, 15 December 2026

The reviewed crate's manifest moves one pin, `hpke` 0.15.2 to 0.15.3, held
back on 14.12.2026 (`dependency-proposal/upgrade-2026-12-15.md`); no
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

### A token for one act on one game, 23 December 2026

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

### A token for one order at a gateway, 26 December 2026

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

### The page puts its key and its question away, 29 December 2026

Compared with `c1c678b8`, the last reviewed tree, four files of the crate
differ: `src/pairing.rs`, `src/vault.rs`, `src/vault/page.rs` and
`src/pairing/tests.rs`. All of it is for Baylee's own page alone
([signing in from Baylee's own page](../page-sign-in.md)), which the browser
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

### Every order about a gateway itself, 29 December 2026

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

### An order's name without `Debug`, 29 December 2026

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

## The release package's signature, 28 December 2026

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

## `curve25519-dalek` 4.1.4 and 5.1.1, 29 December 2026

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
and their fingerprint as they are. RustSec still names only `>= 5.1.0` as
fixed (rustsec/advisory-db#3838 is open), so RUSTSEC-2026-0620 stays ignored,
now for that reason alone. This is the implementing agent's review of the
sources' differences, not an independent audit.

## Two pins of the reviewed crate, 29 December 2026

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

## The orders and the two pins together, 29 December 2026

Two branches changed the crate beside each other: one its orders
([every order](#every-order-about-a-gateway-itself-29-december-2026),
[the name without `Debug`](#an-orders-name-without-debug-29-december-2026)), the other the two
pins above. They meet in no file: `Cargo.toml` is the one reviewed with the pins, everything
under `src` the one reviewed with the orders. Nothing else is in the merged crate, so
neither review has anything new to look at, and the graph check passes with the pins' versions.

The whole-crate SHA-256 of both together, computed by the separate implementation that
reproduces `877a4d09…` and `adc88e22…` on the two sides, is
`356be03598032f8cd4f0c936ab1d896e37d32e8744d05898320f6c4e441d33d3`. This is the
implementing agent's review, not an independent audit.

## A device's own key, 30 December 2026

`crates/central-crypto` gained one module, `src/device.rs`, one line in `lib.rs` that names it,
and two changed lines of a comment in `vault.rs`
([what it does](../crypto-protocol.md#a-devices-key)). `Cargo.toml` and every other file of
the crate are as they were.

- *What it calls.* `VerifyingKey::from_bytes`, `is_weak` and `verify_strict` of `ed25519-dalek`
  3.0.0, a direct dependency since the chat, whose arithmetic is `curve25519-dalek` 5.1.1's;
  `getrandom::fill`; and the crate's own `MasterKey`. Its tests sign with the same crate.
- *What it does not touch.* `opaque::Suite`, its Ristretto group, the OPRF, the key exchange and
  the 4.1.4 generation behind them. It names no item of `elliptic-curve` or `crypto-bigint`, and
  what it calls has no path to them.
- *The graph.* No package, version, feature or edge is new in it, and the check is unchanged and
  passes. The client library's tests sign with `ring`, which was in the graph for TLS, so that
  the callers of `ed25519-dalek` stay the two that are pinned.

The whole-crate SHA-256, computed by a separate implementation that reproduces `356be035…` before
the change, is `752f155fe1e1f4516a138cab314cd8d81ef00b38dba7c9db1d7aab2fe438551f`. This is
the implementing agent's review, not an independent audit.
