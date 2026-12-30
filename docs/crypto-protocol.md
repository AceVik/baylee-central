# Native cryptographic integration spike, transcript version 2

Status: isolated reusable library, not a deployed login service. The owner accepted
the inventoried crypto dependencies on 2026-10-19 subject to review and tests.
No production account, password migration, recovery endpoint or session exists.

## Fixed profile

central-crypto uses opaque-ke 4.0.1, Ristretto255 OPRF and 3DH with SHA-512.
The private suite uses Argon2id v19, 65536 KiB, three passes, four lanes and
64-byte output. Servers cannot negotiate cheaper or arbitrarily costly settings.
The KSF delegates to the approved Argon2 implementation with caller-owned memory,
wiping its 64-MiB work area on success, error or unwinding. It matches the
upstream Argon2 KSF for the same parameters. The zero salt matches that adapter;
account/password separation comes from the OPRF, not an invented salt scheme.

RFC 9807 is a CFRG/IRTF Informational publication, not an IETF Standards Track
certification: https://www.rfc-editor.org/rfc/rfc9807.html
Argon2 parameter reference: https://www.rfc-editor.org/rfc/rfc9106.html#section-4

Passwords are bounded to 1..1024 UTF-8 bytes and are not normalized here. New
password policy belongs in the enrollment service; old migration passwords may
not meet the new policy. OPAQUE proofs/records must also never be logged.
Every received OPAQUE message must match the fixed suite's exact serialized length
before parsing or running the KDF. This rejects trailing-byte aliases accepted by
some upstream parsers. Lengths come from opaque-ke's suite-associated types.
The public client library does not link HTTP or database crates. Server APIs
require an explicit Cargo feature and cannot construct a client wrapping key.

## Binding and key hierarchy

The client supplies a trusted immutable deployment identifier (32 bytes), account
UUIDv7 (16 bytes) and nonzero vault epoch. These values do not authenticate
themselves. OPAQUE binds deployment/account identifiers and a fixed versioned
protocol transcript plus the vault epoch encoded as eight big-endian bytes.
Both peers must agree on that epoch. Transcript v2 replaces the undeployed v1
spike without a downgrade/fallback path; wrapper wire version remains 1.
The wrapper binds deployment/account/epoch and version. Fixed-width transcript
and wrapper context buffers require no heap allocations.
Normal central IDs are allocated by PostgreSQL before enrollment; see postgresql.md.

Generate a random 256-bit master key on the client. Derive its wrapping key with
HKDF-SHA-512 from the OPAQUE CLIENT EXPORT KEY, using separate fixed salt/info
labels. The shared OPAQUE session key is known to both parties and is never
used for the vault. XChaCha20-Poly1305 wraps the master key using a fresh random
192-bit nonce. Wire format is exactly 73 bytes: version 1 + 24-byte nonce +
48-byte ciphertext/tag. No plaintext key serialization API exists.
A parse/authentication error never creates a replacement vault.
Wrapping and unwrapping use fixed zeroized buffers instead of temporary AEAD heap
buffers. A compatibility test compares the detached operation with the upstream
allocating API; the version-1 ciphertext/tag layout is unchanged.

## Recovery code

Registration on the website ([web accounts](web-accounts.md)) also wraps the
master key under a recovery code, shown to the person once.
`vault::RecoveryCode` is that code:

- 20 bytes of operating-system randomness, written as 32 symbols of
  Crockford's base32 (`0123456789ABCDEFGHJKMNPQRSTVWXYZ`), most significant
  bit first, in eight groups of four joined by hyphens:
  `XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX`. Read back in any case, with `O`
  as 0, `I` and `L` as 1, hyphens and ASCII whitespace anywhere ignored, at
  most 128 input bytes and exactly 32 symbols; anything else is refused.
- Its wrapping key is HKDF-SHA-512 with the 20 bytes as input, the salt
  `baylee-central/recovery/v1` and as info the password wrapper's 86 bytes:
  `baylee-central/master-wrap/v1\0`, the 32-byte issuer, the 16-byte account,
  the epoch as eight big-endian bytes. No stretching: the code carries 160
  bits.
- The wrapper is the 73-byte version-1 format above (XChaCha20-Poly1305, a
  fresh random nonce) with the associated data
  `baylee-central/recovery-wrap/v1\0` followed by the same issuer, account
  and epoch (88 bytes), so neither wrapper opens as the other.

A code may also be made after enrollment, for an account that has none (one
moved from the official gateway, whose client enrolls without it): right
after a sign-in the browser opens the master key with the password's
wrapping key and wraps the same key under a new code, byte for byte as above
([web accounts](web-accounts.md) §"A recovery code after a sign-in"). Nothing
in the code, the key derivation or the wrapper changes.

Known-answer tests pin the written form, the key and the wrapper for two
vectors computed apart from the crate (`tests/recovery-vectors.py`: Python's
base32 translated to Crockford's alphabet, pyca/cryptography's HKDF and
libsodium's XChaCha20-Poly1305); all 584 wrapper bits, a changed issuer,
account, epoch or code, and each wrapper under the other's domain are refused.
Reset by the code, which uses this wrapper, is later work (M1).

Password changes re-enroll the new password and re-wrap the SAME master key.
The service does so since 28.10.2026 ([native login](native-login.md)
§"Password change"): fresh authorization is an OPAQUE proof of the current
password inside the change, bound to the starting session; the record, the
wrapper and a raised credential revision commit in one transaction, which
refuses a revision changed since the start; every session ends in it and the
caller gets a new one; a lost answer is resolved by the old session's status
(ended means committed), so a retry is safe. Nothing in the wire formats, the
key derivation or the wrapper changes. The vault epoch changes when
intentionally creating a new vault, not automatically on each password change,
so the recovery wrapper stays valid across a change.

Deleting an account ([account deletion](account-deletion.md), since
28.10.2026) uses the same proof: a fresh OPAQUE login (KE1, KE2, KE3) inside
the deletion, bound to the starting session, listener and purpose, so a
sign-in's attempt finishes no deletion and a deletion's no sign-in. No key,
wrapper or wire format is added.

Secret-containing public types do not implement Clone or Serialize; their Debug
output is redacted or absent. OPAQUE states are consumed once. Owned secret
buffers use zeroization, including explicit export/session key cleanup. This is
best-effort memory hygiene, not proof against compiler/register copies, allocator
history, swap, crash dumps, hostile devices or every internal dependency temporary.
The upstream Argon2 adapter does not wipe its allocated work area; our wrapper
addresses that specific gap without replacing the algorithm.

## Derived from the master key

Two values are derived one way from the master key, for the pairing that
brings a signed-in website's key to Baylee's client (Baylee
`docs/proposals/deep-links.md` §"Protocol specification", owner's decision
of 30.10.2026). Both are HKDF-SHA-512 with the master key as input, as the
object keys are; each has a salt of its own, and its info is its domain
followed by the 32-byte issuer, the 16-byte account and the epoch as eight
big-endian bytes, the same fields the wrappers bind. Each value comes from a
method that answers it alone (`vault/derived.rs`).

A third wrapper of the master key, since 29.12.2026, is Baylee's own page's, for
its reload ([signing in from Baylee's own page](page-sign-in.md#what-the-browser-keeps),
the owner's decision of that day). It has the format and the cipher of the
password wrapper; its key is HKDF-SHA-512 over 32 random bytes (`PageHalf`) with
the salt `baylee-central/page-half/v1` and the wrappers' common context as info.
Central draws those bytes for one page session, keeps them in the session's row
sealed as below, and gives them to that session while it lives. The browser
holds the wrapper, sealed once more under a key that scripts can use and not
read. `ClientPairing` can be put
into bytes and taken up again, for the time the browser is at the website: its
private key and its verifier.

- **Key check**: salt `baylee-central/key-check/v1`, domain
  `baylee-central/key-check/v1\0`, 32 bytes. Central stores it; a proof
  made with it shows the holder of the master key without the stored value
  revealing the key. A new epoch gives a new check.
- **Local vault key**: salt `baylee-central/local-vault/v1`, domain
  `baylee-central/local-vault/v1\0`, then the vault's 32-byte scope. The
  client wraps one local chat vault's data key under it, so that vault
  opens without the password. Never stored, never sent, wiped on drop.

A fourth wrapper is not this repository's: the client's, for a device that signs in
[with a key of its own](#a-devices-key). It is the one use for which the master key's own
bytes leave this crate, lent to the client by `MasterKey::lend_to_device` and taken back by
`from_device`; no other call gives them out, and in a browser build there is no such call.

Known-answer tests pin both for two vectors computed apart from the crate
(`tests/derived-vectors.py`: RFC 5869 over Python's standard-library HMAC,
itself checked against RFC 5869's test case 1). A test also holds that every
input (key, issuer, account, epoch, scope) moves every output and that no two
purposes share a value; `Debug` prints neither.

## A device's key

`central_crypto::device`, since 30.12.2026 ([the contract](device-sign-in.md)). The device
keeps 32 random bytes `S`, released by its system. The client (`baylee-quick`) derives from
them, by HKDF-SHA-256, an Ed25519 signing key and, with 32 random bytes `H` of Central's as
the salt, the key under which it wraps the master key with XChaCha20-Poly1305. This crate has
the server's side of the first and the bytes of the second:

- **The message**: `baylee/quick/login/v1\0`, the length of Central's origin (two bytes, big
  endian) and the origin, the account, the device and Central's nonce (16, 16 and 32 bytes).
  Every part but the origin has one length and the origin's is said, so no two sign-ins share
  a message; the context keeps it apart from anything else a key could sign.
- **The check**: `verify_strict` of `ed25519-dalek`, so one signature has one form. A public key
  is taken once, when the device is added: it must be a point in its canonical encoding and
  not of small order. Without a device the same check runs against a key of RFC 8032's test
  vectors and the answer is no.
- **The half** `H`: `DeviceHalf`, from the operating system. The service seals it under
  `baylee-central/device-half/v1` with the account, the epoch and the public key as
  associated data. It says nothing of `S` or of the master key.

Tests pin the client's own two vectors (origin, nonce, public key, signature, and the message's
bytes), and hold that each part of the message, each byte of the signature and each point of
small order is refused.

## Sealed settings

*2.12.2026.* Central keeps one secret of its own in the database: the
assistant's provider key, which an administrator types on the website
([the assistant](assistant.md) §8). `central-crypto::sealed`, behind the
`server` feature, seals it; no account's key and no client is involved.

- **Key.** HKDF-SHA-512 with the service's OPAQUE setup as input
  (`ServerKeys::to_secret_bytes`: a version byte and the serialized
  `ServerSetup`, its 64-byte OPRF seed, 32-byte private key and 32-byte
  dummy public key), a salt that names the purpose
  (`baylee-central/assistant-key/v1`) and the info `seal`, 32 bytes. Not
  clonable, not serializable, wiped on drop, `SealKey(<redacted>)` in
  `Debug`. Another salt gives an unrelated key, so a later sealed setting
  takes a salt of its own and never shares this one.
- **Seal.** XChaCha20-Poly1305 with a fresh random 192-bit nonce from the
  operating system per seal; the associated data is the version byte
  followed by the caller's, which binds the seal to where it may be used
  (for the provider key, the host of the base URL it was entered for), and
  binds the version, so a later format cannot pass a seal off as this one.
  A known-answer test fixes the key and one seal for a fixed setup, so a
  change in HKDF, SHA-512 or the cipher fails the build rather than reading
  in service as a key that is gone. Wire format: version `1`, the 24-byte
  nonce, the ciphertext, the 16-byte tag; 1 to 512 secret bytes, so 42 to
  553 bytes in all (the table holds 61 to 296: a key is 20 to 255 bytes).
  Another version, a length out of bounds, another key, other associated
  data or a changed byte all fail alike, and a failure never yields a
  replacement.
- **What it protects against.** A copy of the database alone: a dump, a
  read through the runtime's role, a replica. Not against whoever also holds
  the service's configuration, which holds the setup: the backup set, which
  keeps `/etc/baylee-central/*.json` beside the dump, root on the host, or
  the running process. The setup never changes while accounts exist
  ([operations](operations.md#secrets)), so a seal lives as long as its key.
- **Restored elsewhere.** A database restored under another installation's
  setup holds seals that do not open; Central reads such a key as none,
  offers nothing and asks for the key again. Nothing stops at start.

The construction adds no dependency (`chacha20poly1305`, `hkdf`, `sha2` and
`getrandom` are the vault's) and no primitive. Tests: a seal opens under its
key and associated data and nothing else (another setup, purpose or host, a
flipped bit in every position, a shortened seal); two seals of one secret
differ in their nonce; the secret's bounds; `Debug` prints no key. There is no
known-answer vector: a seal never leaves the installation that made it, and
a derivation that drifted would read as "no key" (the page says so) rather
than as another key.

## Pairing

`pairing.rs` (the contract is `web-accounts.md` §"Pairing"). Every value is
32 bytes but the seal (80); every received MAC or proof is compared in
constant time (`hmac`'s `verify_slice`).

- **Claim MAC**: HMAC-SHA-256 under the page's one-time secret `S` over
  `baylee-central/pair-claim/v1\0`, the issuer, the handle, the client's
  X25519 public key and its challenge (SHA-256 of its verifier).
- **Comparison code**: Crockford base32 of the first 30 bits of SHA-256 over
  `baylee-central/pair-code/v1\0`, the handle and the public key, written
  `XXX-XXX`: one glance on both screens, nothing typed.
- **Seal**: RFC 9180 HPKE through the `hpke` crate (owner's choice,
  `dependency-proposal/hpke.md`), PSK mode (mode 1) with `S` as the
  pre-shared key and the raw handle as its ID, DHKEM(X25519, HKDF-SHA256),
  HKDF-SHA256, ChaCha20-Poly1305. PSK mode is the owner's decision after the
  second model's review (30.10.2026): Central knows everything else the seal
  binds and the client's public key, so in base mode Central, or anyone
  writing its database, could seal a key of its own choosing that the
  client would open and use; under `S`, which Central never sees, only the
  page that made the link can. `S` is 32 random bytes, RFC 9180 §5.1.2's
  floor; it also keys the claim MAC, where it is HMAC's key, while HPKE's key
  schedule reads it as labelled input. Plaintext the 32-byte master key, empty
  AAD, and `info` = `baylee-central/pair-seal/v1\0`, issuer, account, epoch
  (eight big-endian bytes), handle, the pairing's end (eight big-endian
  bytes). 32 bytes of encapsulated key and 48 of ciphertext and tag. A
  low-order public key, whose shared secret is all zero, is refused (RFC 9180
  §7.1.4). The client's private key is derived from 32 bytes of the system's
  randomness and never serialized; the sender's ephemeral key comes from
  getrandom's `SysRng`, which panics on an entropy failure as `opaque-ke`
  does.
- **Approval proof**: HMAC-SHA-256 under the key check over
  `baylee-central/pair-approve/v1\0`, the handle, the public key, the
  challenge and SHA-256 of the seal.

Tests: RFC 9180 Appendix A.2.1 (base mode) and A.2.2 (PSK mode) whole
through the crate's public API (the KEM's keys, the encapsulated key,
sequence numbers 0 to 256 both ways, the exporter), with a fixed-output RNG
in the test code only; every byte of a seal; another key, account, issuer,
epoch, handle or expiry; another secret, a seal made without it in base
mode and one under a guessed secret, as Central could make them; a low-order key;
the MACs and code against `tests/pairing-vectors.py` (the standard library's
HMAC and SHA-256); refusals of other secrets, fields and lengths; redacted
`Debug`.

## Registration's proof of work

*Added 11.11.2026.* Not part of the login protocol and no key derivation: a
proof that a browser spent memory and time before `Register`.
[Registration abuse](registration-abuse.md) §"A proof that costs memory" has
the service's side, the reasons for the numbers and the measurements.

**The owner's acceptance.** Asked on 11.11.2026: "Rätsel mit Speicherkosten:
Der Fork empfiehlt, das Registrierungsrätsel auf Argon2id umzustellen, weil
ein Skript das jetzige etwa 13-mal schneller löst als die Seite im Browser.
Das ist noch nicht gebaut." Answered the same day: "Beide Entscheidungen
meiner Seits beantworte ich mit: ja". It accepts Argon2id as the proof's
function. No dependency came with it: the `argon2` release, its one feature
and `Cargo.lock` are as they were
([the source and graph review](crypto-proposal/bigint-advisory.md)).

**The function** is `central_crypto::proof`, on every build of the crate:
the page's Worker reaches it through `central-web-crypto`, Central through
`central-identity`. There is no second implementation. For a challenge's
nonce, a part `p` and a counter `c`:

```text
Argon2id, version 0x13, one lane, m KiB, t passes, 32 bytes of output
  salt     = "baylee-central/registration-proof/argon2id/v1"
  password = nonce (its 64 lowercase hexadecimal digits, as sent)
             ‖ p (one byte) ‖ c (eight bytes, big-endian)      73 bytes
  no secret, no associated data
```

A counter solves its part when the output begins with at least
`difficulty` zero bits; a challenge is solved by one such counter for each
part, in the parts' order. The salt separates the domain: a fixed label
naming the purpose, the function and a version, so an output means nothing
where Argon2id is used otherwise (the password stretch inside OPAQUE and
the legacy check have other parameters, lengths and inputs). Every input is
public, and the output is compared with zero and dropped: no key and no
secret comes of it, and nothing here needs constant time.

**The parameters.** Central asks 16,384 KiB, one pass, eight parts and 4 to
10 bits. Both sides refuse a price beyond fixed ceilings before they take
memory (8 to 65,536 KiB, 4 passes, 16 parts, 16 bits; `central-api` and
`central-crypto` each hold them, and a compile-time assert holds them
equal). The page also keeps the whole (memory × passes × parts ×
2^difficulty) to what Central asks at its most, which another assert ties
to Central's own numbers. These numbers are a price and protect no
password: nothing secret is stretched, so RFC 9106's choices for passwords
and the fixed profile above are not their measure. Their measure is that
one evaluation costs a script about what it costs the page, and Central
one evaluation where the sender paid sixteen or more.

**Why this and nothing of our own.** The choices were the SHA-256 puzzle
that was there (measured thirteen times cheaper for a script than for the
page, and far cheaper on a graphics card), a construction of our own, or a
function made for proofs of work, which would have been a new dependency.
Argon2id is the reviewed, standardized function whose cost is memory
(RFC 9106), it is in this crate's accepted graph already, and it runs in
that Worker and in Central already. The project takes no custom primitive:
the module writes the 73 bytes, calls the crate's
`hash_password_into_with_memory` on memory it owns and counts zero bits.
Ours is only the frame (label, encoding, parts, the zero bits), and it is
the frame the SHA-256 puzzle had.

**Evidence.** A pinned vector (`proof.rs`, `the_pinned_vector_holds`): the
nonce `000102…1e1f`, 64 KiB, one pass, four parts and three bits give the
counters `[7, 25, 2, 7]` and, for part 0, 32 pinned bytes. OpenSSL 4.1.0's
Argon2id, which shares no code with the crate, gives the same bytes
(`openssl kdf -keylen 32 -kdfopt hexpass:… -kdfopt hexsalt:… -kdfopt
lanes:1 -kdfopt memcost:64 -kdfopt iter:1 ARGON2ID`), and one output is
compared with the Argon2 that `opaque-ke` brings. The same counters come
from the function the Worker calls (`central-web-crypto`, `tests/flow.rs`)
and from the committed WebAssembly module in Chromium
(`crates/central-web/browser/e2e-site/account.spec.ts`), so either side drifting fails a test.
Also tested: a solution for a lower price is refused, a search in turns
finds what one search finds, the ceilings and the nonce's shape are refused
before any work. Not done: a second reviewer has not read the module
(`Review: pending` in the advisory record), and nothing was measured on
tuned or graphics hardware.

## Evidence and remaining gates

- RFC 9807 Appendix C.1.1 registration upload, KE2/KE3, export key and both peers'
  session keys match published bytes. Login checks both client and server.
  The reference vector uses Identity KSF only in its separate test executable.
  The application suite is private and always uses the fixed Argon2 profile.
  Mutations at all 320 KE2 byte positions and 64 KE3 byte positions are rejected.
- Real serialized enrollment/login, wrong password, missing account, substituted
  account/issuer/epoch, corrupted final proof and replay to another attempt are tested.
- All six OPAQUE message types reject an otherwise valid message with a suffix.
  Both framing and epoch disagreement tests failed before their respective fixes.
- Password change and restoration succeed; old wrapping key cannot open the new
  wrapper. All 584 individual bits of the 73-byte wrapper are mutation-tested, as are foreign
  account/issuer/epoch/key contexts, invalid versions, sizes and redacted Debug.
- This covers one complete published registration/login vector, not every RFC
  suite/vector, a fuzz campaign, constant-time audit or independent review.
- The upstream OPAQUE API uses rand::OsRng's infallible interface: an OS entropy
  failure can panic. No fallback entropy or custom RNG was introduced. Future
  service integration must handle worker failure without issuing a session or
  replacing keys; this spike does not claim that lifecycle is implemented.
- Keep untrusted work off async I/O workers with bounded KDF concurrency. Capacity,
  client-device latency and cancellation behavior still need integration evidence.
- Registration tickets, enumeration-safe account discovery, rate limits, TLS,
  challenge expiry, final session/MFA issuance, persistent server secrets and their
  rotation are unresolved service gates. ServerKeys::generate is explicit and
  ephemeral for tests; no Default constructor silently replaces deployment keys.
- Reset by recovery code, pairing, encrypted object formats, rollback/fresh-device limits,
  browser SSO, legacy migration and production deployment remain separate work.
