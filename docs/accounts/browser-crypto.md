# Keys in the browser

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** A reference for keys in the browser. **For** account developers.

**In short.** A worker runs the cryptography for registration, sign-in and chat.

## Browser crypto (`central-web-crypto`)

A `cdylib`, `#![forbid(unsafe_code)]`, linking `central-crypto` (client side),
`central-api` (the live issuer) and `wasm-bindgen`. Its exports take bytes and
strings and return opaque state objects and objects of bytes; every network
call is the page's.

- `enrollment_start(password, account, epoch)` → an `Enrollment` state whose
  `message` is the registration request (32 bytes)
- `enrollment_finish(state, response)` → `Enrolled { record, wrapped_master,
  recovery_code, recovery, document }`; freeing it wipes the code
- `login_start(password, account, epoch)` → a `Login` state whose `message`
  is KE1 (96 bytes)
- `login_finish(state, response)` → a `LoginKey` state whose `message` is KE3
  (64 bytes); a wrong password fails here, before anything is sent
- `login_confirm(key, wrapped_master)`, which fails when the master key does
  not unwrap
- `recovery_create(key, wrapped_master)` → `Recovered { recovery_code,
  recovery }`, in place of `login_confirm` for an account without a recovery
  code: it fails as `login_confirm` does, then wraps the same master key
  under a new code; freeing it wipes the code (`web-accounts.md` §"A recovery
  code after a sign-in", added 22.10.2026)
- `reset_start(password, account, epoch, recovery_code?)` → a `Reset` state
  whose `message` is the registration request (32 bytes) for `ResetStart`.
  With a recovery code the vault is kept and the password registered at
  `epoch`; without one a new vault is made and the password registered at
  `epoch + 1`, as `central-client`'s `reset` does. The recovery code is read
  here, before the reset code is sent anywhere
  ([account reset](account-reset.md), added 12.11.2026)
- `reset_keep(state, response, recovery)` → `ResetKept { record,
  wrapped_master }`: the challenge's recovery wrapper opened with the code
  and the same master key wrapped under the new password; a code that does
  not open it fails here, before `ResetFinish`, so the reset code is not
  spent
- `reset_new(state, response)` → `Enrolled`, as a registration's: a new
  master key under the new password and under a new recovery code, and its
  first document, for `ResetVault::New`
- `password_start(key, wrapped_master, current, new)` → a `PasswordChange`
  state whose `login` is KE1 (96 bytes) and whose `registration` is the
  request for the new password (32 bytes), for `ChangePasswordStart`. It
  takes the `LoginKey` of a sign-in made in the same Worker and opens the
  master key with it ([native login](native-login.md) §"Password change",
  added 12.11.2026)
- `password_finish(state, challenge, registration)` → `PasswordChanged {
  proof, record, wrapped_master }`: KE3 for the current password (a wrong
  one fails here) and the same master key under the new one, as
  `Session::change_password` makes them
- `from_page(origin)` binds the module to the deployment whose website is at
  `origin`; the Worker calls it once, with its own `self.location.origin`, before
  the first step. Exactly staging's site is staging, any other address is live,
  and a second call changes nothing (01.01.2027,
  [running staging](../operations.md#running-staging))
- `central_origin()`, the Central the module is bound to (live's, or staging's
  on staging's page)
- `work_start(nonce, memory, passes, parts, difficulty)` → a `Work` state,
  and `Work.search(part, from, tries)` → the first of `tries` counters
  from `from` that solves the part, or nothing: registration's proof of
  work (11.11.2026), `central_crypto::proof`, the function Central checks
  with. `work_start` refuses a price above the ceilings before it takes
  memory. The Worker searches in turns of eight counters, so the page can
  show how far it is. The page ends that Worker when the proof is found
  and stretches the password in a fresh one.

*Changed 21.10.2026 while building it:* `login_finish` first took
`wrapped_master` too, but that only arrives in the answer to the KE3
`login_finish` makes, so the check is a step of its own. The states are
exported objects rather than fields of plain objects, which would have needed
`js-sys` as a direct dependency; a step that takes a state empties its
JavaScript object, and an error is `rejected` or `unavailable`.

A state is opaque, consumed by the step that takes it and wiped when dropped,
also when the page frees it unused. Argon2id (64 MiB) runs in a module
Worker, one per flow, terminated at the flow's end. Registration has one
more before it, for its proof's 16 MiB, ended when the proof is found: a
Worker's memory does not shrink, so the two never share one. The JS glue is made by
`wasm-bindgen` (CLI, the same version) and committed under
`crates/central-web/crypto/` with its SHA-256 sums, so `npm run build` needs no
Rust toolchain; `cargo xtask wasm` rebuilds it on x86-64 Linux (other machines use the
pinned container), and `cargo xtask wasm --check` (a CI job) proves the
committed bytes are what the source builds ([xtask](../operations/xtask.md)).

## Web pages (`crates/central-web/`)

The sign-in and registration forms send cryptographic work to a worker.
The worker uses the same Rust primitives as the native client. The
[registration and sign-in flows](web-accounts.md#flows) define which
messages reach Central. For a chat identity kept across a page reload,
see [chat](central-chat.md). The [page sign-in](page-sign-in.md) has its own
rules for keeping the master key.
