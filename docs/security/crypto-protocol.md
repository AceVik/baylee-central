# How sign-in protects the account key

[Documentation](../README.md) › [Security](README.md)

**What this is.** The password proof, account key and recovery format. **For** protocol implementers.

**In short.** OPAQUE lets a device prove it knows the password. A separate key that only the device derives opens the account’s master key.

## Fixed profile

`central-crypto` uses `opaque-ke` 4.0.1, Ristretto255 OPRF and 3DH with SHA-512.
The private suite uses Argon2id v19, 65536 KiB, three passes, four lanes and
64-byte output. Servers cannot negotiate cheaper or arbitrarily costly settings.
The KSF delegates to the approved Argon2 implementation with caller-owned memory,
wiping its 64-MiB work area on success, error or unwinding. It matches the
upstream Argon2 KSF for the same parameters. The zero salt matches that adapter;
account/password separation comes from the OPRF, not an invented salt scheme.

RFC 9807 is a CFRG/IRTF Informational publication, not an IETF Standards Track
certification: https://www.rfc-editor.org/rfc/rfc9807.html
Argon2 parameter reference: https://www.rfc-editor.org/rfc/rfc9106.html#section-4

Passwords are bounded to 1..1024 UTF-8 bytes and are not normalized here. Enrollment applies the new-password policy separately. OPAQUE proofs/records must also never be logged.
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
Both peers must agree on that epoch. The transcript uses version 2 and the wrapper uses version 1.
The wrapper binds deployment/account/epoch and version. Fixed-width transcript
and wrapper context buffers require no heap allocations.
Normal central IDs are allocated by PostgreSQL before enrollment; see docs/operations/postgresql.md.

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

Registration on the website ([web accounts](../accounts/web-accounts.md)) also wraps the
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
([web accounts](../accounts/web-accounts.md) §"A recovery code after a sign-in"). Nothing
in the code, the key derivation or the wrapper changes.

Known-answer tests pin the written form, the key and the wrapper for two
vectors computed apart from the crate (`tests/recovery-vectors.py`: Python's
base32 translated to Crockford's alphabet, pyca/cryptography's HKDF and
libsodium's XChaCha20-Poly1305); all 584 wrapper bits, a changed issuer,
account, epoch or code, and each wrapper under the other's domain are refused.

A [reset code](../accounts/account-reset.md) authorizes a new login. To keep the
existing encrypted document, a device must also recover its master key.
The recovery code opens the recovery wrapper on the device.

Password changes re-enroll the new password and re-wrap the same master key.
See [password change](../accounts/native-login.md#password-change). The service checks a fresh
OPAQUE proof of the current password inside the change, bound to the starting
session. The record, wrapper and raised credential revision commit together.
The vault epoch changes when
intentionally creating a new vault, not automatically on each password change,
so the recovery wrapper stays valid across a change.

[Deleting an account](../accounts/account-deletion.md) requires a fresh OPAQUE proof inside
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
`baylee:docs/proposals/deep-links.md` §"Protocol specification", owner's decision
of 30.10.2026). Both are HKDF-SHA-512 with the master key as input, as the
object keys are; each has a salt of its own, and its info is its domain
followed by the 32-byte issuer, the 16-byte account and the epoch as eight
big-endian bytes, the same fields the wrappers bind. Each value comes from a
method that answers it alone (`vault/derived.rs`).

A third wrapper of the master key is Baylee's own page's, for
its reload ([signing in from Baylee's own page](../accounts/page-sign-in.md#what-the-browser-keeps),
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

Known-answer tests pin both for two vectors computed apart from the crate
(`tests/derived-vectors.py`: RFC 5869 over Python's standard-library HMAC,
itself checked against RFC 5869's test case 1). A test also holds that every
input (key, issuer, account, epoch, scope) moves every output and that no two
purposes share a value; `Debug` prints neither.

## A device's key

An installed client can keep a fourth wrapper for [device sign-in](../accounts/device-sign-in.md).
Its contract calls for a 32-byte device secret, released by the operating
system. The client derives an Ed25519 signing key with HKDF-SHA-256. For
the XChaCha20-Poly1305 wrapping key it also needs Central’s 32 random
bytes as salt. The client implements this record outside Central.

The [native API](../../crates/central-crypto/src/device.rs) lends the
master key bytes to the wrapping callback through `MasterKey::lend_to_device`.
That method is absent from WebAssembly builds. The client returns the key
through `from_device` and wipes its own copy.

- **Message.** Concatenate `baylee/quick/login/v1\0`, a two-byte big-endian
  origin length, that many origin bytes, the account and device IDs (16 bytes
  each) and a 32-byte nonce. The origin must be 1 to 512 bytes. The domain
  separates this use of the key and the length fixes the field boundaries.
- **Verification.** Enrollment requires a canonical public key that passes
  the small-order check. Central uses `ed25519-dalek`’s `verify_strict`.
  For a missing device it verifies against an RFC 8032 test key and
  rejects the login regardless of the result.
- **Central’s half.** `DeviceHalf` uses operating-system randomness.
  [The service](../../crates/central-identity/src/device.rs) seals it under
  `baylee-central/device-half/v1` with the account, epoch and public key
  as associated data. It cannot open the device record on its own.

Two client vectors pin the encoded messages, public keys and signatures.
Tests also change each message field and each signature byte and exercise
small-order points.

## Sealed settings

Central seals the
assistant's provider key, which an administrator types on the website
([the assistant](../website/assistant-settings.md) §8). `central-crypto::sealed`, behind the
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
  ([operations](../operations.md#secrets)), so a seal lives as long as its key.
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

`pairing.rs` (the contract is `docs/accounts/pairing.md` §"Pairing"). Every
value is 32 bytes but the seal (80); every received MAC or proof is
compared in constant time (`hmac`'s `verify_slice`).

- **Claim MAC**: HMAC-SHA-256 under the page's one-time secret `S` over
  `baylee-central/pair-claim/v1\0`, the issuer, the handle, the client's
  X25519 public key and its challenge (SHA-256 of its verifier).
- **Comparison code**: Crockford base32 of the first 30 bits of SHA-256 over
  `baylee-central/pair-code/v1\0`, the handle and the public key, written
  `XXX-XXX`: one glance on both screens, nothing typed.
- **Seal**: RFC 9180 HPKE through the `hpke` crate (owner's choice,
  `docs/decisions/hpke.md`), PSK mode (mode 1) with `S` as the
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

Before creating an account, Central checks that a browser spent memory and time before `Register`.
[Registration abuse](../accounts/registration-abuse.md) §"A proof that costs memory" has
the service's side, the reasons for the numbers and the measurements.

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

## Protocol tests

The OPAQUE integration uses the operating system for randomness. Its
infallible interface can panic if the system source fails. A failed
operation must never supply a replacement key or issue a session.


- RFC 9807 Appendix C.1.1 registration upload, KE2/KE3, export key and both peers'
  session keys match published bytes. Login checks both client and server.
  The reference vector uses Identity KSF only in its separate test executable.
  The application suite is private and always uses the fixed Argon2 profile.
  Mutations at all 320 KE2 byte positions and 64 KE3 byte positions are rejected.
- Real serialized enrollment/login, wrong password, missing account, substituted
  account/issuer/epoch, corrupted final proof and replay to another attempt are tested.
- All six OPAQUE message types reject an otherwise valid message with a suffix.
- Password change and restoration succeed; old wrapping key cannot open the new
  wrapper. All 584 individual bits of the 73-byte wrapper are mutation-tested, as are foreign
  account/issuer/epoch/key contexts, invalid versions, sizes and redacted Debug.
