# Signing in with a device's own key

A person who has signed in to the game client with the password can let that device sign
in again the way they unlock it. The system releases a secret that never leaves the device,
and the client signs Central's question with a key made from it. Central learns neither
the secret nor whether the system checked a finger, a face or a code.

- **a device**: one installation of the client on one machine, for one account. Its *id*
  is Central's (UUIDv7).
- **the secret**: 32 random bytes, sealed by the device's system. The client derives an
  Ed25519 signing key and a wrapping key from them (`baylee-quick` in the client's
  repository). Central holds the public half of the first and never the second.
- **the half**: 32 random bytes Central makes for a device and keeps sealed. The client
  wraps the master key under the secret **and** the half, so what lies on the device
  opens only after a sign-in here.
- **a device's session**: the installed client's session (`native`) made by a device's
  key instead of a password.

## Who can do what, and what each check stops

| Step | Who can reach it | What is checked | What that stops |
| --- | --- | --- | --- |
| 1. `DeviceEnroll`: public key, label, platform | A `native` session of a person's account | Its password was proven in the last ten minutes, by a password and not by a device; the terms are accepted; at most five devices; a canonical Ed25519 point that is not of small order | A stolen or old session adds nothing. A device adds no other device. A key anybody can sign for is none |
| 1a. Central answers the device's id and its half | The same session | Nothing more | The half alone opens nothing: it is one of two |
| 2. `DeviceChallenge` | Anyone who can reach the native listener | Only the budget of requests without a session. Every id gets a nonce; nothing is looked up | Asking says nothing of which ids exist |
| 3. The system asks the person to unlock the device, the client signs | Whoever the device's system lets in | The system's own check and its own rules for too many tries | Somebody else at the device. Central is told nothing of it, and does not claim to know it |
| 4. `DeviceLogin`: id, nonce, signature | Whoever can sign with the device's key | The nonce was given for this id less than 60 seconds ago and is spent by the first attempt that names it; the signature is exact over [the message](#what-the-device-signs); the device is still there, at the account's credential revision and epoch, used in the last 90 days | A recorded, altered, late or second answer; one made for another Central, account or device; a device that was removed or is older than the password |
| 5. Central answers the session, the account and the half | The same | The device is asked for again under the account's lock | A device removed between 4 and 5 |
| 6. The client opens its record | Whoever has the secret and the half | The record is bound to origin, account, epoch, name and device; one that does not open ends the session | A record put in another's place |
| 7. Requests of the session | Whoever has its bearer | What every native session is asked, and [what asks for the password](#what-still-asks-for-the-password) refuses it | A device key that ends an account or opens a new way into it |

**What is not stopped:**

- Whoever can use the unlocked device *and* pass its system's check is signed in. That is
  what was turned on. They cannot change the password, delete the account, or add a device.
- Whoever holds a live native session whose password was proven in the last ten minutes
  can add a device. The website lists it, and changing the password removes it.
- Whoever knows a device's id can spend its five failures an hour and keep it out for that
  long; the password still signs in. Only the account's own list and the device itself have
  the id.
- Central can refuse a device and can withhold its half. It cannot sign in as one and
  cannot open what the device keeps.

## What the device signs

```
"baylee/quick/login/v1" 0x00
length of the origin, two bytes, big endian
the origin of this Central, as in `Endpoint::origin`
the account, 16 bytes
the device, 16 bytes
the nonce, 32 bytes
```

Ed25519 (RFC 8032), checked strictly: a canonical `s`, no key or `R` of small order.
`central_crypto::device` holds the bytes and the check, and tests the client's own
vectors. The epoch is not signed: Central compares its row's epoch with the account's and
answers the account's, and the client's record opens for that one alone.

## One answer for every refusal

An unknown id, a removed device, another account's key, a wrong signature, a nonce that
was used, made up, given to another id or too old, and fields of the wrong length are all
answered `401` with the same words. For an id nobody has, the signature is checked against
a key nobody has, so the work is the same too.

After **five** failures in an hour an id is answered `429` before anything of the request
is looked at. That is counted alike for ids that exist and ids that do not, so it is no
answer to the question either. A sign-in costs nothing of it. Both the nonces and the
counts are in the memory of the process, bounded and never logged; a restart forgets them,
and the client library asks once more before it takes a refusal for one. `DeviceChallenge`
and `DeviceLogin` spend the same budget as a password sign-in's messages.

## The session

It is the account's one native session: it takes the place of the one before, whose `sid`s
are revoked, exactly as a password sign-in does, and a password sign-in takes its place
again. It lasts 30 minutes, renewed while it is used, for at most **12 hours from the
sign-in**. The client then asks for the device to be unlocked again.

The row names its device. When the device goes, the session goes with it (a foreign key),
and its `sid`s are revoked by the triggers every session has. A device is no session: one
that nobody is signed in with stays in the list.

## What still asks for the password

A session of a device's has proven no password, ever. One file says when a password was
proven, `central-postgres`'s `accounts/proof.rs`, and every statement asks it. The database
says so too: such a session's `proven_at` is the first second of 1970 and a constraint
keeps it there (`session_device_unproven`), so a statement that asked in another way would
find an old proof. A test reads the crate's sources and fails for a statement that names
those columns elsewhere, and for a use of `proof::fresh` this table does not count.

| What | How recent the password | Where it is asked | A device's session |
| --- | --- | --- | --- |
| Adding a device | 10 minutes | `devices.rs` | `ProveAgain` |
| The account's export | 30 minutes | `export.rs` | `401` |
| The key check of an account that has none | 2 minutes | `pairing.rs` | `401` |
| The e-mail address: to set it | 5 minutes | `email.rs` | `401` |
| The e-mail address: a new code, the code, to withdraw or remove it | any age, in a session of the password's | `email.rs`, `proof::BY_PASSWORD` | `401`, and it reads the address |
| Every administrator view, permit and change at Central, including watching a game | any age | `dispatch.rs`, `admin.rs` | told to prove it again |
| Registering a gateway, naming its administrators and asking for administrator, act or order tokens | any age | `dispatch.rs`, `gateways.rs`, `streams.rs` | `ProveAgain` |
| An order at a gateway that changes what runs there or ends games | 30 minutes | `streams.rs` | `ProveAgain` |
| An administrator's change at Central, from the client, of those that [ask for it](administration.md#what-asks-for-the-password-again) | 30 minutes | `admin.rs` | told to prove it again |
| A gateway token, and the deletion of one's gateway | 30 minutes | `tokens.rs` | refused: the website's alone |
| The recovery code | 10 minutes | `recovery.rs` | refused: the website's alone |
| The recovery code by mail: asking and its address | 30 minutes | `email.rs`, twice | refused: the website's alone |
| The profile details' export | 30 minutes | `profiles.rs` | refused: the website's alone |
| The sign-in of Baylee's own page | 10 minutes | `page.rs` | refused: the website's alone |

An administrator signs in with a device as a player. On `ProveAgain` the client calls
`Session::prove_password` and retries, asking for any permit or gateway token anew.
The same client session keeps its document and revision. Central checks the old bearer
at `LoginFinish` and replaces it, so a copy gains no rights. The shorter time limits
in the table still apply.

A changed password and the account's deletion are not in the table because they are not a
matter of time: both are made with the password itself. A device's session can never be the
website's: the table keeps it to the kind `native`.

`AccountSummary.signed_in_at` is 0 for a device's session, so a client that counts the
minutes itself counts far too many. The list of sessions shows when it began.

## What removes a device

- *Remove* on the website's page of sign-ins or in the client (`OwnerRequest::RemoveDevice`),
  and *Remove all* (`RemoveDevices`);
- a new password, a reset of either kind, a new vault: a trigger on the account
  (`account_credential_ends_sign_in_devices`), and a row that outlived it signs nobody in,
  since its credential revision and epoch are compared at every use;
- the account's deletion;
- an administrator who ends every session of the account;
- the daily sweep, 90 days after its last sign-in, or after it was added. The same 90 days
  are asked at every sign-in, so nothing depends on the sweep.

Removing deletes the row, the half with it, and the session the device made. Ending the
client's session, or signing out, leaves the device. A sign-in with the password leaves it
too.

An AI player's account has no device: adding one is refused, and a row of an account that
became one signs nobody in.

## What Central keeps

`central_identity.sign_in_devices` (migration 000087): the account, the epoch and the
credential revision it was made at, the public key, the half sealed under a key derived
from the server's keys (`baylee-central/device-half/v1`, bound to account, epoch and
public key), the label its holder gave, the platform (`android`, `macos`, `windows` or
`other`), when it was added and when it last signed in. The runtime role may insert,
delete and set `last_used_at`; it can change neither a key nor whose the device is.

After a device is added, Central queues a notice to the account's confirmed address, if
any, in its language. It gives the device's name (up to 64 bytes, escaped in HTML), the
time in UTC and a link to account security. It explains how to remove the device and
asks the reader to change the password if somebody else added it. The usual [mail
limits](email.md) apply. Adding the device never waits for delivery or depends on it.

No address is kept with a device and no attempt is logged. The account's export file
has the list under `sign_in_devices`:
the website puts it there, since released clients decode Central's own answer strictly.

**The privacy notice has to name all this before a client offers it**; its words are the
owner's.

## In the client library

`central_client::device`:

1. *Turn on.* `Session::enrol_device(transport, &public_key, label, platform)` answers the
   id, the identity and the half, or none when the password has to be proven again. The
   client wraps the master key inside `Session::lend_master_key` and writes its record; if
   it cannot, it removes the device again.
2. *Sign in.* The client has the system release the secret **first**, then calls
   `device::sign_in(transport, id, &record)`. The record implements `DeviceRecord`: it signs
   a nonce and gives the master key back for an identity and a half. `Rejected` means that
   the record is of no more use and is deleted; `Busy` and `Unavailable` say nothing about
   it, and it stays.
3. *The list.* `Session::devices`, `remove_device`, `remove_devices`.

A Central from before this refuses `DeviceChallenge`, which one that has it never does. The
library answers `Unavailable` then: the client asks for the password, keeps its record, and the
device signs in again once Central knows it.
