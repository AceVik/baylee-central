# Signing in with a device’s own key

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** The contract for an installed client that signs in with
a device key. **For** client developers and security reviewers.

**In short.** A recent password proof lets you register one installation
for one account. The operating system releases a secret locally. Central
checks a signature and starts a native player session. Operations that
require the password still require it, even for an administrator.

## How a device signs in

1. **Register the key.** The installed client generates 32 random bytes
   and protects them with the operating system. It derives a signing key
   and sends `DeviceEnroll` with the public key, label and platform. Central
   requires accepted terms and a native password proof less than ten minutes
   old. AI accounts cannot enroll or use a device. Central accepts up to five devices per
   account and verifies that the Ed25519 key is canonical and rejects
   small-order points. Enrolling the same key again replaces its record.
2. **Keep the account key.** Central returns a UUIDv7 device ID, the account
   identity and its own random 32-byte **half**. The client wraps the master
   key using both the device secret and the half. Keep only the wrapped
   record, bound to the Central origin, account, epoch, name and device.
   Remove the enrollment if saving the record fails.
3. **Unlock locally.** Ask the system to release the secret before requesting
   a challenge. The system decides who can unlock the device and how often
   to allow an attempt. Central receives no biometric data or unlock method.
4. **Answer a challenge.** Anyone can ask the native listener for
   `DeviceChallenge`. It returns a random nonce without looking up the ID.
   Send `DeviceLogin` with the ID, nonce and signature. After the rate check, Central
   consumes the nonce before checking the signature. The nonce must match
   the device and be less than 60 seconds old.
5. **Start the session.** Central verifies the signature, then checks the
   device again under the account lock. The public key, account, credential
   revision and vault epoch must still match. Central returns a session,
   account details and the half. Open the record for that identity. If it
   fails, the library requests logout.

## What the device signs

Use [the exact message format](../security/crypto-protocol.md#a-devices-key)
from `central_crypto::device::login_message`. It binds the signature to
`Endpoint::origin`, account, device and nonce. Central checks the epoch
against the account separately. The client checks it when opening the record.

## One answer for every refusal

Missing and removed devices, a mismatched key, a bad signature, a nonce
that is wrong, spent or expired and incorrect byte lengths give the same
`401` response. For an unknown device with a valid challenge, Central
still runs signature verification with a test key.

After five failures in an hour Central answers `429` for that ID, whether
it exists or not. Central counts each attempt before checking it and
returns the slot on success or a service error. Keep the ID private.
Password sign-in remains available during the wait. Central keeps
bounded nonce and failure tables in memory, omits them from logs and
loses them on restart. Both messages use the [sign-in request budgets](sign-in-limits.md).

## The session

A device login replaces the account’s one native session and revokes its
gateway session IDs. A password login can replace it in turn. Renewal can extend
the 30-minute session up to 12 hours from creation. Then unlock again. The session list gives its start time. `AccountSummary.signed_in_at`
reports zero because this session has no password proof.

## What still asks for the password

[The store’s proof rules](../../crates/central-postgres/src/accounts/proof.rs)
distinguish the start of a session from a password proof. The
`session_device_unproven` constraint fixes a device session’s `proven_at`
at the Unix epoch. A source test checks where SQL reads those times and
counts the uses of `fresh`. Renewal never supplies proof.

| Operation and source | Required password proof |
| --- | --- |
| Enroll a device (`devices.rs`) | Within 10 minutes, otherwise `ProveAgain` |
| Export account metadata and the About you supplement (`export.rs`) | Within 30 minutes, otherwise `401` |
| Set a missing key check (`pairing.rs`) | Within 2 minutes, otherwise `401` |
| Set an email address (`email.rs`) | Within 5 minutes, otherwise `401` |
| Resend, confirm, withdraw or remove an address (`email.rs`) | In this session, any age. A device can read the address but gets `401` for changes. |
| Read an administrator view, watch as an administrator or request a permit (`dispatch.rs`, `admin.rs`) | In this session. An administrator using a device gets a prompt to prove the password. |
| Make an administrative change (`admin.rs`) | In this session. [Specified changes](../administration.md#what-asks-for-the-password-again) require proof within 30 minutes. |
| Register a gateway, choose its administrators or ask for administrator, action or order tokens (`dispatch.rs`, `gateways.rs`, `streams.rs`) | In this session, otherwise `ProveAgain` |
| Change what runs at a gateway or end games (`streams.rs`) | Within 30 minutes, otherwise `ProveAgain` |
| Mint a gateway credential or delete a gateway (`tokens.rs`) | Website only, within 30 minutes |
| Add recovery (`recovery.rs`) | Website only, within 10 minutes |
| Approve the game page’s sign-in (`page.rs`) | Website only, within 10 minutes |
| Request recovery backup mail and read its destination (`email.rs`) | Website only, within 30 minutes for both operations |
| Export profile details (`profiles.rs`) | Website only, within 30 minutes |

On `ProveAgain`, call `Session::prove_password` and request any permit or
gateway pass again. Central checks and replaces the bearer at `LoginFinish`.
The previous bearer gains no rights. The client retains its document and
revision. Changing the password and deleting the account each require a
new proof as part of the operation.

## What removes a device

The website and native API support listing devices and removing one
(`OwnerRequest::RemoveDevice`) or all (`RemoveDevices`).
Removing a device deletes Central’s half and ends the session it created.
Signing out or replacing that session leaves the device registered.

A password change, either reset, a new vault, account deletion or an
administrator ending all sessions removes the devices. The store also
checks for 90 days of inactivity on every login, measured from last use
or enrollment. The sweep removes expired and invalid records. See
[migration 000087](../operations/migrations.md#device-sign-in-migration-000087)
and the [restore and rollback rules](../operations.md#a-devices-key).

## What Central keeps

Central keeps the IDs, credential revision, vault epoch, public key,
sealed half, label (up to 64 bytes), platform (`android`, `macos`,
`windows` or `other`) and enrollment and last-use times. It stores no
address with the device. Enrollment queues a [notice](email.md#notices-that-the-login-changed)
to the confirmed address after commit. Delivery does not affect enrollment.
The [website download](account-deletion.md#export-art-15-and-20) includes
the list under `sign_in_devices`.

Before offering this flow, cover those fields, deletion and inactivity,
local unlocking and sign-in activity counts in the privacy notice. A
device login updates the same last-sign-in time as a password login.

## In the client library

- [`Session::enrol_device`](../../crates/central-client/src/device.rs)
  returns the ID, identity and half, or `None` if proof is needed.
  Wrap the key inside `Session::lend_master_key`.
- `device::sign_in(transport, id, &record)` asks `DeviceRecord` to sign
  the nonce and open the record. It retries a rejected login once with a
  fresh nonce. On final `Rejected`, discard the record and ask for the
  password. Keep it on `Busy` or `Unavailable`. An older server that
  rejects the challenge counts as unavailable.
- Use `Session::devices`, `remove_device` and `remove_devices` to manage
  the list. Removing the current device also ends this session.
