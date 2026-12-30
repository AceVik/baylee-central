# Creating an account and signing in

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** The steps the website takes from registration to an authenticated session. **For** website developers.

**In short.** The browser creates the account key and shows a recovery code. On later visits it proves the password and receives cookies.

## Flows

**Registration** (website, no session yet):

1. The browser asks for a challenge. A valid friend invite can authorize a
   registration even when public sign-up is closed. `Register` sends the
   solution, names and optional invite code. Central checks the proof,
   reserves the name, draws a tag and returns an identity and an enrollment
   ticket. See [registration requests](browser.md#registration-requests)
   and the [reservation transaction](../../crates/central-postgres/src/accounts/registration.rs).
2. The browser runs OPAQUE registration with the context
   `(issuer, identity.account, identity.epoch)`; `EnrollmentStart { ticket,
   message }` → `EnrollmentChallenge`.
3. The browser makes a random master key, wraps it under the OPAQUE export key
   (the 73-byte wrapper of `vault.rs`), makes a recovery code and wraps the same
   master key under it (below), and seals the initial account document (below)
   as object 1. `EnrollmentFinish { ticket, record, wrapped_master, document,
   recovery }` → `Done`. The commit is atomic and spends the enrollment ticket.
4. The page shows the recovery code once (the ways to keep it below, §"Keeping
   the recovery code", and a confirmation that it was kept) and signs in
   (below) to accept Central's terms; the sign-in's `AccountSummary` gives it
   the tag, and the code's step then shows the whole handle, `Name#3fa2`.
   Where Central mails, the step also takes an e-mail address for the
   account; it is named after the code is kept and the terms are accepted.

**Sign-in** (website): `Discover` → `LoginStart` → `LoginFinish`, as native.
On the browser surface `LoginFinish` answers `BrowserSession { identity,
username, wrapped_master, expires_at }` and sets the [session cookies](browser.md#session-cookies). The token never
reaches the page. `SessionStatus` there answers `BrowserStatus { identity,
username, expires_at }`; `username` is the account's canonical (lowercase)
name. The native `SessionStatus` answer is unchanged: clients built before
these refuse unknown fields. The worker opens the master key. Where chat is set up it derives
the chat keys. See [keys in the browser](browser-crypto.md). Then `TermsStatus`, and `AcceptTerms` where Central's terms in
force are not accepted. `Logout` ends the session and clears the cookies.

**Playing.** The native client signs in at Central for a gateway whose
`/auth/config` says `central` (Baylee `baylee:docs/central-login.md`): discover, login,
read and validate the document, `ConfirmRestore`, then a gateway token. The
official gateway, in bridge mode, admits an identity with no legacy account by
making it a local projection, as a registered gateway does (Baylee change G1).

### The initial account document

The plaintext sealed as object 1 is exactly

```json
{"version":1,"gateways":["https://baylee.acevik.de"],"preferences":{},"legacy":null,"chat":{"devices":[],"installations":[]}}
```

Baylee's `baylee_account::data::AccountData::read` accepts it (`preferences`
defaults field by field), so a freshly registered account lists the official
gateway after its first native sign-in. Baylee holds a test that parses these
exact bytes.

### The recovery code

20 random bytes, shown as 32 Crockford base32 characters in eight groups of four
(`XXXX-XXXX-…`), read back case-insensitively with `O`→`0`, `I`/`L`→`1`. The
recovery wrapping key is HKDF-SHA512 over the 20 bytes with salt
`baylee-central/recovery/v1` and the context's AAD as info (the password
wrapper's 86 bytes; [crypto protocol](../security/crypto-protocol.md) §"Recovery code"
spells out every byte); the wrapper is the
same 73-byte XChaCha20-Poly1305 format as `wrapped_master` with the AAD domain
`baylee-central/recovery-wrap/v1\0`. No password stretching: the code carries 160
bits. `central-crypto` gains `RecoveryCode` (generate, parse, wrap, unwrap) with
known-answer tests. Central stores the 73 bytes as `recovery_wrapped_master`;
reset, which uses it, comes with M1.

### Keeping the recovery code

See the review of [saving a recovery code](../assurance/2026-11-10.md#ways-to-keep-a-recovery-code-and-an-address-at-registration-12-november-2026).

`crates/central-web/src/islands/keep.rs`, used by the code's step
of a registration and of a sign-in that makes a code for a moved account
(`auth.rs`, `code_view`), and since the same day by the reset page's step
that shows a new vault's code (`reset.rs`, `code_view`; it knows no
address, so its mail leaves the recipient to the mail program). Each way is made in the page when its button is
pressed and not before; none of them sends anything to Central, logs the
code, keeps it in the page's storage or puts it into the page's address.

- **Copy** to the clipboard (`clip.rs`), as before.
- **Save as a text file**, `baylee-recovery-code.txt`: the title, the
  sign-in name, the code on a line of its own, and two lines on what it
  does and how to keep it. A `data:` link is made for the click and taken
  away again; until then no attribute of the page holds the code.
- **Print**: the button draws a sheet with the same words into the step
  and asks the browser to print. While the sheet is in the page, a print
  shows it alone, also from the registration's dialog (`pages.css`); on a
  screen it is never shown.
- **Save in password manager**, only where the browser has
  `PasswordCredential` (Chrome, Edge and the other Chromium browsers): the
  code is offered as a password under the id "Baylee recovery code
  (<sign-in name>)". The browser asks the person; the page learns only
  whether the browser took the offer, not whether it was saved. Firefox
  and Safari have no `PasswordCredential` and no other way for a page to
  offer a password: there the button is not shown.
- **Mail it to myself** opens the person's own mail program with the code
  in the body (`mailto:`): to the address typed into the step's e-mail
  field where it is one Central would mail to, else to nobody yet. The
  subject and body are made in the page on the click; Central never sees
  them. A warning stands before the button and describes it: the code
  then lies in the mailbox, and whoever reads the mailbox can have a reset
  code sent there too, and with both reset the sign-in and open the data.

The e-mail field (a registration only, and only where `EmailRequest::Status`
says this Central mails and the account has no address): an address typed
there is checked by Central's rule when the person goes on, and named once
the code is kept and Central's terms are accepted, which naming one needs
([e-mail](email.md)). The step after it is the account area's e-mail
section (`email.rs`, `Begin::Name`) as a step of its own: it sends `Set`
without asking for the password, since the registration's sign-in is less
than five minutes old, and shows the code's field; the person confirms the
code there or later on the security page. Where Central refuses `Set`
(most likely because the sign-in became older than five minutes; the
mailer refusing the address is answered the same), the section's form asks
for the password and signs in once more, as in the account area. Leaving
the field empty skips all of it.

### Signing in again

The [account area](browser.md#the-account-area) lists sessions and registered
[sign-in devices](device-sign-in.md). See [what Central keeps](device-sign-in.md#what-central-keeps)
for the data, retention and activity counts to cover in the privacy notice.

## A recovery code after a sign-in

*Added 22.10.2026 (the accounts and administration design, step 2).* An
account moved from the official gateway has no recovery code: Baylee's
client enrols it without one, and the website used to tell it to keep one
safe. Such an account makes its code on the website:

1. After `LoginFinish` the page asks `AccountSummary` while the sign-in's
   Worker still holds its state. For an account without a code the Worker
   runs `recovery_create` in place of `login_confirm`: it opens the master key
   with the sign-in's wrapping key (so a wrong key fails as `login_confirm`
   does), makes a new `RecoveryCode` and wraps the same master key under it
   with the account's context (§"The recovery code"). The page keeps only the
   code and the 73-byte wrapper, never the key; the Worker ends with the
   sign-in. When `AccountSummary` does not answer, the sign-in confirms the
   password as before and offers no code.
2. On `/signin` the terms come first, since storing the code needs them
   accepted; then the code is shown with the registration's step (copy,
   download, "I kept it"), or put off with "Not now", which throws it away:
   nothing of it reaches Central. Only after "I kept it" does the page send
   `SetRecovery`, and it keeps the 73 bytes until Central answers, so a lost
   answer is retried with the same bytes; "Not now" is gone once a request
   may have stored the code.
3. Later, the account page's "Make a recovery code" asks for the password
   again ("To make the code, sign in again") and signs in anew the same way,
   which replaces the browser session. The master key exists only inside one
   flow's Worker, so the code is made right after a sign-in and never from a
   stored key.

`SetRecovery { recovery }` stores the 73 bytes when the browser session's
account is enrolled, has finished moving (`legacy_closed`, or registered),
has no wrapper and the [password proof](browser.md#session-cookies)
is less than ten minutes old. The same
bytes again are `Done` at any time; other bytes while a wrapper exists are
`Conflict`; an unfinished move, a sign-in 10 minutes old or older, a
malformed wrapper or no live browser session are `Rejected` (the design left
these two codes open). A registered account keeps the wrapper of its
registration. Replacing a code comes with password reset (M1). Migration
`m20261022_000010_legacy_recovery` lets an enrolled legacy account hold the
wrapper (`account_recovery`: none while pending, required for an enrolled
registered account, allowed for an enrolled legacy one), and
`invalidate_legacy` clears it with the vault epoch it was bound to; whatever
later raises the epoch (an administrator's reset, M1) must clear it in the
same statement.

### Display name and tag

*Added 23.10.2026 (the accounts and administration design, step 3).* What
other players see of an account is its handle, `Name#3fa2`: a display name,
which is not unique, and a tag, which is. The username is the private
sign-in name (`Discover` treats it so): the account page shows it small, as
"Sign-in name", and nothing else does; the header and the account page show
the handle.

- **The name** keeps the gateway's rule exactly (central-api's
  `profile::valid_display_name`, Baylee's `auth.rs` `valid_display_name`,
  tested on the same table of cases in both repositories): 3 to 16 ASCII
  letters and digits, with `_` and `-` only inside, case kept. A person may
  not choose `admin`, `administrator`, `baylee`, `central`, `moderator`,
  `official`, `support` or `system`, compared without case, `_` and `-`
  (`profile::reserved`); a name carried from the official gateway is kept as
  it is.
- **The tag** is unique at Central, positive, at most `i32::MAX` (a
  gateway's column), drawn as `handle.rs` draws it (`7` is `0007`, `0x10000`
  is `10000`, `profile::tag_text`). It changes only when an administrator
  sets another one ([administration](../administration.md) §"Gateways, tokens
  and tags (30.10.2026)") before the first Central chat device registration.
  Older gateway whispers stay under the previous tag pair. A registered
  account draws its tag with its reservation, at random (operating-system
  randomness, rejection-sampled) from `REGISTERED_TAG_FLOOR = 0x1000` to
  `0xffff` while fewer than half of those are taken, then from
  `[16f, 256f - 1]`, and so on to `i32::MAX` (`profile::tag_ranges`). Each
  draw runs in a savepoint; one another account holds is drawn again, eight
  draws in all (`TAG_DRAWS`), then the request is `Busy`, as it is once no
  range is left. An abandoned registration frees the tag with its name.
  Random rather than counted, so a tag says nothing about how many accounts
  exist.
- **A moved account** keeps the name and tag it had at the official
  gateway. Those tags are the gateway's identity values, below the floor
  (its highest was 13 on 23.10.2026, guests included; it makes no local
  accounts once bound to Central). The bridge sends both in `LegacyReserve`
  ([native login](native-login.md)); a carried tag another account holds is
  replaced by a drawn one, and the name is kept.

*Departures from the design, found in the code:* names written before
15.09.2026 (when the gateway's rule was 3 to 32 characters without the edge
rule, and the importer of `gateway-store.json` copied names unchecked) may
not keep the rule, which migration 000011's CHECK holds; the bridge
therefore sends no name for such an account, which keeps its tag and
chooses a name on the website. So `LegacyProfile` sets name and tag once
while the account has **no tag** (a moved account has a name only with its
tag), not "while it has no name", and `SetDisplayName` refuses a moved
account whose tag the bridge has not carried yet, so the website never asks
a moved account for a name before its own arrives.

**Wire.**

- `Register` gains `display_name: Option<String>` (`#[serde(default)]`,
  absent when `None`); a malformed or reserved name is `Rejected`, after
  the key check. `None` chooses it later.
- `SetDisplayName { display_name }` (browser listener, the cookie's session,
  Central's terms accepted) → `Done`, only while the account has no name
  (renaming comes later): the same name again is `Done`, so a retry after a
  lost answer takes; another while one is set is `Conflict`; a malformed or
  reserved name, no live browser session, or an account without a tag (a
  moved one not carried yet) is `Rejected`.
- `AccountSummary` carries `display_name` and `tag` (its shape is step 2's).
- `LegacyReserve` and `LegacyProfile`, the bridge's, are in [native
  login](native-login.md); what a gateway learns of them, in its token's
  `name` and `tag`, in [gateway registry](../gateways/gateway-registry.md#session-tokens).

**Schema: migration `m20261023_000011_profiles`.** `accounts.display_name
text` with the rule as a CHECK (`^[A-Za-z0-9][A-Za-z0-9_-]{1,14}[A-Za-z0-9]$`),
`display_name_at timestamptz` (when the name was set, present exactly with
the name), and `tag integer UNIQUE CHECK (tag > 0)`. A `DO` block draws a
tag for every registered account, pending or enrolled, the same way (over
`random()`: tags are public); legacy rows stay without one until the bridge
carries it. `tag` stays nullable, so the previous binary, which the deploy
hook restarts when a new one fails, still registers (000007's rule); the new
binary draws a missing tag at that account's next sign-in, and a sign-in
whose draw fails goes on without one. No grant changes: the runtime updates
`accounts` already.

**The website.** Registration has "Display name" below the username ("How
other players see you: 3 to 16 letters, digits, - and _. Your tag is drawn
for you."). An account without a name sees "Choose your display name" first
on the account page, once the terms are settled; until it chooses, gateways
show it as `Player` with its tag (step 4). A moved account whose name and
tag have not been carried yet is told they come with its next sign-in at the
official gateway with the Baylee client.

## Related pages

- [Browser requests and sessions](browser.md)
- [Signing in from the website](pairing.md)
- [Keys in the browser](browser-crypto.md)
