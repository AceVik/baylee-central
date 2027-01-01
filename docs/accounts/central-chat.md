# Account chat and groups

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** Message format, key checks and delivery rules for direct and group chat. **For** chat client authors.

**In short.** Central checks the sender and recipients. The devices encrypt and read the message.

[Private chat files](chat-media.md) travel separately. A device puts the
reference, access secret and decryption key inside the encrypted body.
The delivery format and the size of that body stay the same.

## Who can use chat

`central-api::{social,chat,groups}` defines one account-owned protocol for the
browser cookie listener and the native bearer listener. Gateway credentials are
not accepted. The existing origin/CSRF, body-size, session-kind and terms gates
apply before database access.

`operation: social` carries an `action` of `contacts`, `lookup`, `contact`,
`chat` or `group`. Chat and group commands are nested under `request`.
The typed Rust enums are the normative closed request/response vocabulary.
Unknown fields, invalid tags and unauthorized transitions fail closed. Contacts,
groups, display names, device public keys, delivery times and message sizes are
server-visible metadata; message bodies and account keys are not.

## Identity and confidentiality

The existing Baylee Ed25519/X25519/XChaCha20-Poly1305 message format lives in
`central-crypto::chat`. It includes ciphertext key commitments and a signature
over the exact header/ciphertext bytes. Recipient wraps use the native `d` field.
The account SDK derives 96 bytes of chat material from the recovered master key
using HKDF-SHA512, salt `baylee-central/chat-identity/v1`, and info comprising
`baylee-central/chat-identity/v1\0`, issuer (32), account (16), epoch (8 BE).
Those bytes are the signing seed, agreement seed and local vault key. Derivation
has an independently computed HMAC known-answer test and context-separation tests.
A password rewrap preserves the identity; a new-vault epoch creates another.
The account's public tag cannot be reassigned after a chat device is registered:
self-signatures, peer pins and conversation IDs bind that tag permanently.

Each message gets independent OS randomness. This protocol has no double ratchet
and does not promise forward secrecy after compromise of a recipient's key.
Peer directories use TOFU; subsequent key-set changes block sends until the user
confirms the exact displayed snapshot. The barrier survives directory rollback
and restart. A safety-number comparison over an independent trusted channel is
needed to authenticate first contact against a malicious directory. Group
membership is authorized by Central, not a cryptographically authenticated group
transcript. The SDK refuses injected own-account devices even on first use.

The website's worker owns the unlocked WASM keys. A sign-in to an account with
a public tag unlocks the chat in the sign-in's own worker: `chat_unlock` opens
the master key exactly as `login_confirm` would, so it proves the password the
same way, derives the chat identity and wipes the master key; from then on the
worker answers only the chat's steps (`web/src/chat/steps.ts`, removed 12.11.2026). The page keeps
that worker (`web/src/chat/held.ts`, removed 12.11.2026) while it is open.

The owner decided on 3 November 2026 that a signed-in account sees its chats and
contacts without unlocking anything, on the website as in the client. So the
browser keeps the chat identity while the sign-in lasts (`web/src/chat/kept.ts`, removed 12.11.2026):
right after `chat_unlock` the worker takes the identity's 96 secret bytes from
the module (`Chat::keep`), seals them with AES-256-GCM through the Web Crypto
API under a key generated non-extractable for that one record, with the
account, epoch and tag in the associated data, stores key and ciphertext in
IndexedDB and overwrites its copy of the bytes; they never reach the page. After
a reload the chat's own worker opens the record for exactly that account, epoch
and tag and rebuilds the identity from it (`chat_resume`); a record for anything
else, or one that does not open, is deleted and the chat page falls back to the
password once (a browser that never kept it, blocked storage). The browser holds
one record: signing out, the session's end (also when it ended while no page
was open), Central's refusal of the session, a sign-out in another tab and
another account's chat forget it.

What this costs: whoever can run script in this origin or read this browser
profile while the record exists can obtain the chat identity, as they could
the session and the page's memory before. It is no key to anything alone:
message ciphertext lives only on Central and is read with a session; once the
record is forgotten the browser holds neither. The non-extractable key keeps
the raw secret out of reach of script that cannot run in this origin and of a
copy of `localStorage`; it is no protection against the profile's owner. The
wasm-bindgen copy of the bytes is freed but not overwritten. A password rewrap
keeps the identity; a new vault epoch makes a record useless.

Only encrypted peer trust is stored in localStorage, scoped to the immutable
account ID. Messages remain in memory and are replayed from encrypted delivery
history. Local trust storage authenticates contents, not freshness: deletion or
rollback of that storage can remove previous TOFU knowledge. A damaged trust
record fails the chat's start closed (nothing is registered or read) without
failing the sign-in. Closing the worker clears its state. JavaScript does not
promise physical erasure of previously rendered text or password strings.

## Authorization, concurrency and storage

Every mutation rechecks the session under a row lock after acquiring affected
account locks in UUID order. Revocation, quota checks and opposing contact requests
therefore serialize. Group operations and sends first lock the group, then its
accounts; membership cannot change between recipient selection and commit.
PostgreSQL may abort a transaction that conflicts with an administrative account
deletion; no partial send or membership transition is committed.

Registration verifies the public statement against the account tag. Only devices
from the account's current vault epoch appear in directories, receive new messages,
may send, or may read an inbox. Old ciphertext is not silently deleted on reset.
At most five devices are registered per epoch. Native and browser account sessions
can read their shared logical device's durable history independently.

Direct messages require an accepted contact and no block in either direction.
A group permits up to 50 members and invitations, and each account may hold 20
memberships and invitations combined. A member may invite an accepted friend;
the invite grants no directory access, messages or earlier history. Only the owner
may rename, transfer ownership, remove another member or delete the group. An
owner must transfer or delete before leaving. Departing inviters' pending invites
are removed. A recipient who blocks a group sender still appears in the required
wrap set but receives no delivery, so the sender cannot infer that block from a
send response. New members get only messages accepted after joining. Previously
delivered ciphertext remains accessible after leaving or deleting a group.

A send verifies header ownership, canonical conversation, UUIDv7 correlation,
signature, exact current recipient set, wrap uniqueness, sizes and timestamp.
The server stores ciphertext once with device-specific wraps in the same
transaction. Exact retries return the original ID and acceptance time; conflicting
bytes for an existing sender/ID fail. All recipients' account locks are held
through sequence allocation and commit, so the ordered per-device cursor cannot
skip a later-committing transaction. Inbox reads return at most 50 deliveries and
only the authenticated device's wrap. Reads do not destructively acknowledge or
delete history. Clients retain the same ciphertext after an uncertain response.

Resource bounds: text at most 1000 characters / 4000 UTF-8 bytes; encoded plaintext
at most 4096 bytes; ciphertext at most 4144; signed header at most 512; envelope at
most 65536; directory lookup at most 60 accounts. Creation/invitation shares the
fixed account request budget (60/hour); exact public profile lookup has 120/hour.
Sending has 60/minute and a lifetime retained cap of 5000 messages per sender;
each device's retained inbox also caps at 5000. The service checks both counts before inserting a delivery.

### Full inboxes and one sender's share

A sender can use half of another account’s device inbox. The sender’s
own devices use the full limit. A group message goes to each eligible
device with room. Central returns `Busy` when the sender cannot keep a
copy or no other account has room.

If the reply is lost, retry the same sealed message with the same
correlation ID. Central recognizes the previous delivery before checking
space again. An accepted retry adds no second copy. See
[the send transaction](../../crates/central-postgres/src/accounts/social/chat/send.rs)
and [chat limits](../../crates/central-api/src/chat.rs).

Migrations 000020/000021 add devices, messages, deliveries, groups and members.
Central object IDs use PostgreSQL UUIDv7 defaults with INSERT RETURNING. The
sender-generated message correlation UUIDv7 is an explicit offline-client
exception, distinct from the database primary key. The delivery sequence is a
bounded ordering cursor, not an identity or authorization capability. Runtime
roles have the exact new table privileges and sequence USAGE; they own no schema.
Apply forward migrations with the operator command and update runtime grants
before restarting the service. Backups must include the new tables as well as
account wrappers and server OPAQUE keys. There is no automatic down migration.

## What the tests exercise

Implemented regression coverage includes native/browser session separation,
forged device statements/signatures, wrong-account inboxes, incomplete/duplicate
wraps, retries, parallel senders, epoch reset, group invitation privacy, membership
and send races, block suppression, owner transfer and group quotas against real
PostgreSQL 18.6 under the restricted runtime role. SDK tests cover interoperability between installations, context binding,
TOFU persistence, changed keys, own-device injection and malformed plaintext.
Browser tests cover strict response parsing, acknowledgement-ID binding, worker
cancellation/timeouts, account changes, coalescing and stale contact/group reads.

PWA installation, opt-in notifications, granular profile switches and administrative
notification categories are described in [notifications](../website/notifications.md). Chat
keys and plaintext never enter the PWA cache or push payloads.

An optional [Telegram notice](../operations/telegram.md#events-and-boundaries)
for an administrator depends on which encrypted deliveries a recipient
device actually fetches. The store ignores the cursor and the extra row
it reads to see if another page exists. Even background sync can cancel
a notice. A fetch reveals neither an open window nor a read receipt.
