# Checking the website’s security diagrams

[Documentation](../README.md) › [Security](README.md)

**What this is.** The evidence behind each arrow and caption on the security page. **For** editors of the security page.

**In short.** Each row ties a statement to its source. Check both the words and the arrows before changing a flow.

## Rules for the page's words

- Mechanisms, not adjectives: no "sicher", "secure", "safe", "unbreakable",
  no words about legal compliance. `security.rs`' test `no_promises` refuses
  them in each language.
- "Never" and "only" stand beside what bounds them: the password sentence
  beside the legacy exception (A8), "end to end" only as the mechanism (C2 to
  C4) beside the metadata and the trust placed in each participant (C5 to C8).
- Every flow ends in its limits, and the page ends in a list of what none of
  it can do (E1 to E7).
- The browser and the client differ in what stays in memory (B3, B7, B10).
  The page says so instead of one sentence for both.

## 1. Signing in and registering (`sec-signin-*`)

| Claim | Where to check |
| --- | --- |
| **A1** Sign-in and registration use OPAQUE (RFC 9807; opaque-ke, Ristretto255 OPRF, 3DH, SHA-512); the server receives protocol messages, not the password and no plain hash of it | [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) · [opaque.rs](../../crates/central-crypto/src/opaque.rs) (Suite) · [auth.rs](../../crates/central-web/src/islands/auth.rs) |
| **A2** The password is stretched on the device with Argon2id, 64 MiB, three passes; the server cannot choose other settings | [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) · [stretch.rs](../../crates/central-crypto/src/opaque/stretch.rs) · [opaque.rs](../../crates/central-crypto/src/opaque.rs) (the transcript names the profile) |
| **A3** Browser: the first message is 96 bytes (KE1), a wrong password fails on the device before the proof is sent, the proof is 64 bytes (KE3) | [crypto.rs](../../crates/central-web/src/islands/crypto.rs) · [auth.rs](../../crates/central-web/src/islands/auth.rs) · [flow.rs](../../crates/central-web-crypto/src/flow.rs) |
| **A4** On success the service returns the wrapped key and sets access and refresh cookies that page scripts cannot read. | [auth.rs](../../crates/central-web/src/islands/auth.rs) · [Session cookies](../accounts/browser.md#session-cookies) · [browser.rs](../../crates/central-http/src/browser.rs) |
| **A5** Registration: the device draws a random 256-bit master key and wraps it once under a key derived from OPAQUE's export key and once under a recovery code; Central stores the OPAQUE record and both wrappers, never the key | [flow.rs](../../crates/central-web-crypto/src/flow.rs) · [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) |
| **A6** The wrapping key comes from OPAQUE's export key, which the server does not learn; so the wrapper "opens only on your device, with the right password" | [opaque.rs](../../crates/central-crypto/src/opaque.rs) · [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) |
| **A7** The master key protects the account and its chat identity. The password wrapper uses the fixed Argon2id profile. | [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) · [derived.rs](../../crates/central-crypto/src/vault/derived.rs) |
| **A8** **Legacy exception.** To move an account the installed client sends the old password to Central over verified TLS. Central checks the legacy hash. Subsequent sign-ins use OPAQUE. | [Legacy login](../accounts/native-login.md#legacy-login) · [api legacy.rs](../../crates/central-api/src/legacy.rs) · [identity legacy.rs](../../crates/central-identity/src/legacy.rs) · [crypto legacy.rs](../../crates/central-crypto/src/legacy.rs) · `baylee:crates/baylee-account/src/account.rs` |
| **A9** The website directs legacy accounts to the installed client for migration. | [auth.rs](../../crates/central-web/src/islands/auth.rs) (`Discovery::Legacy => return Err(Problem::NotMoved)`) |
| **A10** The sign-in diagram shows the password exchange between the device and Central. A gateway receives its own pass. | [Sign-in](../accounts/web-accounts.md#flows) · [OPAQUE](crypto-protocol.md#fixed-profile) |
| **A11** Step 1 "blinds" the password: OPAQUE's OPRF combines it with a fresh random scalar, and the server computes on the blinded element with its own key | RFC 9807 §3 and §4 (OPRF) · [opaque.rs](../../crates/central-crypto/src/opaque.rs) (`OprfCs = Ristretto255`) |
| **A12** Central counts sign-in attempts by account and address. When a limit is reached it returns `Busy`. | [Attempt limits](../accounts/sign-in-limits.md#guessing-a-password-online) · [Counters and tests](../../crates/central-identity/src/guesses.rs) |
| **A13** A start counts before a proof arrives. A valid proof credits the relevant hourly and daily counters. | [Known addresses](../accounts/sign-in-limits.md#guessing-a-password-online) · [Guesses::weigh](../../crates/central-identity/src/guesses.rs) |

Arrows: 1 device → Central (blinded request, A11, A3), 2 Central → device
(A1), 3 on the device (A2, A3), 4 device → Central (proof, A3), 5 Central →
device (session and wrapper, A4, A6).

## 2. Password and keys in memory (`sec-memory-*`)

| Claim | Where to check |
| --- | --- |
| **B1** Browser: the Worker's Rust code holds the password in `secrecy::SecretString` (overwritten when dropped) only until the OPAQUE step ends | [opaque.rs](../../crates/central-crypto/src/opaque.rs) · [flow.rs](../../crates/central-web-crypto/src/flow.rs) |
| **B2** OPAQUE's export key and session key are overwritten after the wrapping key is derived; Argon2id's 64 MiB of working memory is overwritten on success, error or unwinding. The page says "the keys it derived on the way and holds itself": what `opaque-ke` holds inside (its states are `ZeroizeOnDrop`; an HKDF state within a call was not traced) and the copy made as the string enters the module are not claimed | [opaque.rs](../../crates/central-crypto/src/opaque.rs) · [stretch.rs](../../crates/central-crypto/src/opaque/stretch.rs) · [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |
| **B3** The worker opens the account key and derives chat keys for a chat account. | [flow.rs](../../crates/central-web-crypto/src/flow.rs) · [vault.rs](../../crates/central-crypto/src/vault.rs) |
| **B4** Browser, account with a chat: the Worker derives the chat keys (HKDF-SHA-512) from the master key and overwrites the master key | [flow.rs](../../crates/central-web-crypto/src/flow.rs) · [derived.rs](../../crates/central-crypto/src/vault/derived.rs) · [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |
| **B5** The page empties its password field after submitting and drops its copy after handing it to the Worker; the sign-in page ends its Worker when the flow ends. Not every Worker: a chat page starts one of its own that holds the chat keys unsealed while it is open, and the chat page's password fallback keeps its sign-in Worker as the chat's | [auth.rs](../../crates/central-web/src/islands/auth.rs) · [crypto.rs](../../crates/central-web/src/islands/crypto.rs) · [crypto-worker.js](../../crates/central-web/js/crypto-worker.js) · [chat module](../../crates/central-web/src/islands/chat/mod.rs) · [engine.rs](../../crates/central-web/src/islands/chat/engine.rs) |
| **B6** **Limit**, browser: the typed text, the message to the Worker and JavaScript strings belong to the browser; they are freed, not overwritten (neither the page's own Rust copies, which could be, nor the browser's, which cannot), and when that memory is reused is the browser's decision | [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) · [auth.rs](../../crates/central-web/src/islands/auth.rs) · [crypto.rs](../../crates/central-web/src/islands/crypto.rs) · [crypto-worker.js](../../crates/central-web/js/crypto-worker.js) |
| **B7** Kept in the browser while signed in: the chat keys, sealed with AES-256-GCM under a non-extractable Web Crypto key, in IndexedDB. Signing out and deleting the account delete the record; after a session that ended by itself, the next page of the site that loads deletes it (or an open chat that is refused) | [crypto-worker.js](../../crates/central-web/js/crypto-worker.js) · [account.rs](../../crates/central-web/src/islands/account.rs) · [engine.rs](../../crates/central-web/src/islands/chat/engine.rs) · [boot.js](../../crates/central-web/js/boot.js) (the block after `signedIn`) · [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |
| **B8** **Limit**: script running on this site, or whoever can read the browser profile while the record exists, can use or obtain the chat keys | [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |
| **B9** Client: the typed password is held in memory that is overwritten when released (`Zeroizing<String>`) and dropped right after the sign-in | `baylee:crates/baylee-account/src/account.rs` |
| **B10** Client: the master key stays in memory while signed in, because the client opens the account's encrypted data with it | [session.rs](../../crates/central-client/src/session.rs) · [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |
| **B11** The password is never stored, by the browser's code or the client | [Worker](../accounts/browser-crypto.md) · [Keys](crypto-protocol.md#binding-and-key-hierarchy) |

Arrows: 1 page → Worker (B5), 2 in the Worker (B1, B2), 3 in the Worker
(B3, B4), 4 Worker → storage (B7), 5 the Worker is ended (B5). The frame
says that all of it happens inside the browser.

## 3. Chat (`sec-chat-*`)

| Claim | Where to check |
| --- | --- |
| **C1** A chat key is an Ed25519 key that signs and an X25519 key that messages are wrapped for. The wire calls it a device and allows five per epoch; today every browser and client of an account derives the same one from the master key, so the page says "chat key", not "device" | [device.rs](../../crates/central-crypto/src/chat/device.rs) · [derived.rs](../../crates/central-crypto/src/vault/derived.rs) · [chat.rs](../../crates/central-client/src/chat.rs) · [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) |
| **C2** Sending: one random key per message; the text is encrypted with XChaCha20-Poly1305 under it; the message key is wrapped for each chat key the recipient's account has registered (X25519); the sender's chat key signs header and ciphertext (Ed25519) | [message.rs](../../crates/central-crypto/src/chat/message.rs) · [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) |
| **C3** Central checks signature and recipients, stores the ciphertext with the wraps and hands each chat key only its own wrap; it has neither message keys nor account keys | [send.rs](../../crates/central-postgres/src/accounts/social/chat/send.rs) · [inbox.rs](../../crates/central-postgres/src/accounts/social/chat/inbox.rs) · [Delivery](../accounts/central-chat.md#authorization-concurrency-and-storage) |
| **C4** Receiving: check the signature, unwrap the message key with the account's chat key, decrypt | [message.rs](../../crates/central-crypto/src/chat/message.rs) |
| **C5** Central sees metadata: contacts, groups with their names and members, display names, the public chat keys, and each message's signed header in plain text (sender, conversation, signing key, time, kind) and its size; as any server, the address of a request | [chat.rs](../../crates/central-api/src/chat.rs) · [groups.rs](../../crates/central-api/src/groups.rs) · [send.rs](../../crates/central-postgres/src/accounts/social/chat/send.rs) · [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) |
| **C6** The account derives the chat identity from its master key. A recipient uses the corresponding key to open messages in the stored history. | [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) · [derived.rs](../../crates/central-crypto/src/vault/derived.rs) · [inbox.rs](../../crates/central-postgres/src/accounts/social/chat/inbox.rs) |
| **C7** The first contact uses the keys Central supplies. Compare safety numbers over a separate channel. A later change blocks sending until confirmed. | [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) · [chat.rs](../../crates/central-client/src/chat.rs) · `baylee:crates/baylee-client-core/src/social/keys.rs` |
| **C8** Central checks group membership. | [Chat keys](../accounts/central-chat.md#identity-and-confidentiality) |

Arrows: 1 and 2 on the sender's device (C2), 3 sender → Central (C3), 4
Central → the contact's device (C3), 5 on that device (C4).

## 4. Signing the client in by a link (`sec-pair-*`)

| Claim | Where to check |
| --- | --- |
| **D1** Purpose: someone signed in on the website starts the client signed in; the password takes no part in the exchange | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [client pairing.rs](../../crates/central-client/src/pairing.rs) |
| **D2** The page asks Central for a pairing (valid five minutes) and draws a one-time secret that Central never sees | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |
| **D3** The link `baylee://pair` carries handle and secret to the client on the same device | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [client pairing.rs](../../crates/central-client/src/pairing.rs) |
| **D4** The client makes a fresh X25519 key pair and sends Central the public half and an HMAC-SHA-256 under the secret | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |
| **D5** The page verifies that value; both sides show the same short code; the person approves on the page | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |
| **D6** The page seals the master key to the client's public key with HPKE (RFC 9180) in PSK mode with the secret; Central stores the seal once | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |
| **D7** Central cannot open the seal and, not knowing the secret, cannot make one of its own | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) |
| **D8** The client redeems once, receives a session with the seal, opens it with its private key and the secret; the pairing is deleted whatever the redeem finds | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) · [client pairing.rs](../../crates/central-client/src/pairing.rs) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |
| **D9** Pairing preserves the time of the browser’s password proof. Approving a link does not start a new period of recent authentication. | [postgres pairing.rs](../../crates/central-postgres/src/accounts/pairing.rs) · [Pairing](../accounts/pairing.md#pairing) |
| **D10** The page that pairs has the master key only when it has just opened it with the password | [Pairing](../accounts/pairing.md#pairing) · [Seal](crypto-protocol.md#pairing) |
| **D11** The diagram includes a separate pairing status message. | [Pairing diagram](../../crates/central-web/src/site/pages/security.rs) · [Status text](../../crates/central-web/locales/en/security.ftl) |

Arrows: 1 website → Central (D2), 2 website → client, past Central (D3), 3
client → Central (D4, D5), 4 website → Central (D6, D7), 5 Central → client
(D8).

## 5. What none of it can do (`sec-limit-*`)

| Claim | Where to check |
| --- | --- |
| **E1** The design trusts the device, browser and client handling the unlocked key. | [Trust boundaries](model.md) |
| **E2** The trust model separates stored ciphertext from metadata, service availability, first-contact keys and group membership (C7, C8). | [Trust boundaries](model.md) · [chat.rs](../../crates/central-client/src/chat.rs) |
| **E3** The page distinguishes engineering review from an independent audit. | [Review method](../assurance/README.md) |
| **E4** Restoring old data requires the key, a device that still holds it or a way to open a wrapper. | A5 · [Recovery code](crypto-protocol.md#recovery-code) |
| **E5** The website trusts its origin for the code it runs. The page also checks resource integrity and uses a Content Security Policy. | [shell.rs](../../crates/central-web/src/site/shell.rs) (`integrity=`) · [routes.rs](../../crates/central-web-server/src/routes.rs) · [Trust boundaries](model.md) |
| **E6** The client checks a signature (Ed25519) before it installs an update; an archive without a valid one is refused | `baylee:crates/baylee-update/src/lib.rs` · `baylee:crates/baylee-update/src/check.rs` |
| **E7** Sign-in follows OPAQUE (RFC 9807) with Argon2id (RFC 9106) and pairing seals with HPKE (RFC 9180): informational RFCs of the IRTF, not IETF standards. The pairing's sequence and the chat format are Baylee's own combinations of standard primitives | [Trust boundaries](model.md) · [crypto pairing.rs](../../crates/central-crypto/src/pairing.rs) |

## 6. The two links to the page

| Claim | Where to check |
| --- | --- |
| **F1** FAQ (`faq-security-a`): the device proves with OPAQUE that it knows the password without sending it; chat messages are encrypted on the device; "the one exception and the limits" are on the page | A1, A8, C2 |
| **F2** Sign-in page (`sec-signin-link`): a link, no claim | none |

## How the page is built

- The server draws each diagram as inline SVG. The script in
  `crates/central-web/ts/security.ts` adds timed narration when available. Radio
  buttons before it choose "play" or one step, and `style/security.css`
  reads which is checked. The site's policy (`style-src 'self'`, no inline
  style, no inline script) is unchanged; the page adds no request to another
  origin. The four documents it links to open in a tab of their own with
  `rel="noopener noreferrer"`.
- Many languages. SVG text neither wraps nor shrinks, so a diagram holds no
  sentence: only its actors' names (`sec-actor-*`, a word or two) and the
  steps' numbers. Each name has room for twice its English width; the test
  `names_fit_with_room_to_grow` measures every language of `Lang::ALL`, and
  the browser test measures the drawn text. What a step sends
  (`sec-*-c1` to `c5`), its title and its sentence are HTML in the list
  beside the diagram, under the same number and the same sign. Every word,
  visible or spoken, is localized. See [the security messages](../../crates/central-web/locales/en/security.ftl).
- The diagram is hidden from assistive technology (`aria-hidden`); the
  ordered list beside it says the same steps in words. The radio group is
  reachable by keyboard, its labels are 44 px targets, and the ring shows on
  the chosen step's label.
- Choosing a step stops the loop (WCAG 2.2.2). A step that stands back dims
  its drawing only: its number and every word keep their contrast.
- `prefers-reduced-motion: reduce`: nothing moves; the whole diagram is
  shown at rest, the first button reads "All steps", and choosing a step
  only lights it.
- Hovering changes colours only (`tests/hover.rs`).

## Related pages

- [The website security page · review](../history/security-page.md)
