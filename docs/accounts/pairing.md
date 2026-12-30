# Signing in from the website

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** A reference for signing in from the website. **For** account developers.

**In short.** A person can approve another sign-in without giving the other program a website cookie.

## Pairing

The owner's decision of 30.10.2026 (Baylee `baylee:docs/proposals/deep-links.md`
§"Protocol specification" is the contract): a person signed in on
`baylee.app` starts Baylee's client signed in, without typing the password
again. The password opens the master key once, where it was typed, and is
dropped; the page brings the master key to the client sealed to a key the
client made, and Central hands the client a native session only together
with that sealed key, once.

**The key check.** `accounts.key_check` (32 bytes, migration 000016) is
derived one way from the master key (`docs/security/crypto-protocol.md`
§"Derived from the master key"). It is set once, with `SetKeyCheck`, while
none is set and within two minutes of the session's password proof: the
client and the page send it after a password sign-in when `KeyCheckStatus`
says there is none, so a new account and an existing one gain it at their
next sign-in. A new vault (a reset to a new one) clears it, and the next
sign-in sets the new vault's. Unlike Baylee's specification, neither
`EnrollmentFinish` nor `ResetVault::New` carries a check: the sign-in after
either sets it. Both requests work on either listener; a set check is
`Conflict`, a late one `Rejected`. A stolen session or cookie therefore
cannot plant a check of its own. No pairing starts for an account without
one.

**The steps.**

1. `PairStart` (browser listener, cookie) → `PairStarted { handle,
   expires_at }`: five minutes, at most three open per account and a
   thousand in all; ended pairings are swept first.
2. The page opens `baylee://pair?h=<handle>&s=<S>`, `S` being 32 random bytes
   of its own that Central never sees.
3. `PairClaim { handle, public_key, challenge, mac }` (native listener, no
   session) → `PairAccepted { expires_at }`: within the pairing's first two
   minutes, once. The same claim again, as a client resends it after losing
   the answer, gets the same answer (compared in constant time); any other
   is `Conflict`.
4. `PairStatus { handle }` (the starting cookie) → `PairClaimed { … }` or
   `Pending`. The page checks the MAC under `S`, shows the comparison code
   and the account's name beside Approve.
5. `PairApprove { handle, sealed, proof }` (the starting cookie) → `Done`:
   `sealed` is the master key sealed to the client's key under `S` (HPKE's
   PSK mode, `docs/security/crypto-protocol.md` §"Pairing"), so Central
   cannot make one the client opens. Central checks the proof (HMAC under the
   stored key check over handle, key, challenge and the seal's digest) and
   stores the 80-byte seal, once.
   `PairCancel { handle }` ends a pairing at once.
6. `PairPoll { handle }` (native, no session) → `Pending` or `Approved`, at
   most 300 times; then `PairRedeem { handle, verifier }` →
   `PairSession { token, identity, username, display_name, tag, sealed,
   expires_at }`, the name and tag for the client's question beside the
   username. The pairing is deleted whatever the redeem finds: a wrong
   verifier, an account at another epoch or a proof too old each end it,
   and only a storage failure leaves it. The session replaces the account's
   native session as a sign-in does.

**The 12 hours.** A paired native session inherits the browser’s password
proof. Approval and renewal preserve its age. Redemption needs at least
one minute left. A null `proven_at` uses the session’s creation time.
[The proof rules](../../crates/central-postgres/src/accounts/proof.rs)
apply the same clock to exports, recovery, tokens, administration and the
account summary. A [device session](device-sign-in.md#what-still-asks-for-the-password)
has no password proof. Its twelve hours start at creation.

**Budgets.** `PairStart` 10 an hour and `PairStatus` 120 a minute per
address on the browser listener; `PairApprove`, `PairCancel` and the key
check's two requests have no address budget, since each acts on a live
session, which counts them as it counts its other requests. The native
listener's claim, polls and redeem have a window of their own (64 a second,
and of it 240 a minute for one address since 11.11.2026), so polling cannot
spend the sign-ins' budget and one address cannot spend everyone's polls,
besides the per-pairing limits above. `PairCancel` ends a pairing in any
state until it is redeemed, so a page that is left can end its own at
once. The browser listener
serves `PairStart`, `PairStatus`, `PairApprove`, `PairCancel`,
`KeyCheckStatus` and `SetKeyCheck`; the native listener refuses the first
four and serves the claim, poll and redeem.

**Deletion.** A pairing goes with its browser session (`ON DELETE CASCADE`):
signing out of the page ends it. An expired one goes with the next start and
with the operator's daily sweep ([administration](../administration.md) §"The
sweep").

## Signing in at a gateway from the browser

*19.12.2026, migration 000072; off until the operator turns it on
([operations](../operations.md#the-browsers-sign-in-at-a-gateway)).* Baylee's
`baylee:docs/proposals/browser-sign-in.md` is the contract. A person who opens a
gateway's browser client signs in on `https://baylee.app/authorize`, where the
password belongs, and the gateway gets an ordinary gateway token for them. Central
hands neither the password nor the website's session to any gateway, and the
gateway's page never sees a credential of Central's.

**The steps.**

1. The gateway's page makes a verifier and a state, 32 random bytes each, keeps
   them in its tab, and sends the browser to
   `https://baylee.app/authorize#gateway=<origin>&challenge=<hex>&state=<hex>`,
   `challenge` being the verifier's SHA-256.
2. The page (below) signs the person in if need be, shows Central's terms if they
   are open, and asks `WebPlayTarget { gateway }` (browser listener, cookie) →
   `{ origin, name, official, terms }`: the gateway as the **registry** has it, and
   its own terms while the account has not accepted the version in force. They are
   accepted with `AcceptTerms`, which the website may send for such a gateway and
   for no other.
3. On Continue, `WebPlayApprove { gateway, challenge }` → `{ code, return_to,
   expires_at }`. The code is 32 random bytes, stored as its digest, good for 60
   seconds and one redeem; at most three open for an account and a thousand in all.
   `return_to` is the registry's origin and the fixed path `/play/`: nothing of a
   request ever becomes an address.
4. The browser goes there with the code and the state in the fragment, and the
   gateway's page hands its server the code and the verifier.
5. The gateway sends `WebPlayRedeem { code, verifier }` (native listener, its own
   credential) → `{ token, expires_at, ends_at }`: an ordinary gateway token
   ([gateway registry](../gateways/gateway-registry.md#session-tokens)), `purpose` `admit`,
   `expires_at` its `exp`, `ends_at` the end no renewal moves. The code is deleted by
   the first redeem that names it, **whatever that redeem finds**: another
   gateway's credential or a wrong verifier spends it. Two at once cannot both have
   it, since the deletion returns the row to one of them. Without an approved
   gateway's credential it is no redeem, and no code is looked at.
6. `WebPlayRefresh { sid }` gives a new token and `WebPlayEnd { sid }` ends the
   session, both for a `sid` of that gateway alone. An end is `Done` for a `sid`
   that had ended or never was.

**Who may be a target.** The official gateway, and a registered one that an
administrator approved and that is enabled and can sign players in. An origin that is
unknown, malformed, waiting, disabled or deleted gets one answer, the same as a
request without a session: `Rejected`. The official gateway needs its registry row,
approved and enabled, like every other. A gateway that is no target is refused all
three of its requests.

**The play session.** One per account and gateway (`play_sessions`); a new one ends
the one before. It is no session at Central: it has a `sid` at one gateway and no
bearer, so nothing can be asked here in its name. It lasts 30 minutes from each
renewal and 12 hours from the **password sign-in on the website**, never from the
code. An approval whose password leaves less than a minute is `Conflict`; the page
asks for the password itself once less than an hour is left. Its tokens carry the
name, tag and accepted terms as they are at each renewal.

**What ends it**, each time a revocation of its `sid` in the gateway's ordinary
stream ([gateway registry](../gateways/gateway-registry.md#revocations)): signing out on the
website it was started from; a password change, a reset and the account's deletion;
a refresh token used twice; the gateway disabled or deleted; `WebPlayEnd`; the
button on the account page; a newer play session at the same gateway; the daily
sweep after it ran out. The triggers of migration 000072 end it where a credential,
an account or an approval changes, so no statement can forget it.
It does **not** end when the website's 15 minutes or three days simply run out, nor
when a sign-in elsewhere replaces the website's session: the person is still
playing. Signing in again in the same browser keeps the tie, so that browser's
sign-out ends it.

**The operator's switch.** While it is off, both listeners treat the requests as
operations they do not know, before any budget: `401` with the same body. The
website asks `WebPlayServed` (no session, answered `Done` when it is on) and shows
that the sign-in is not available. The account page's list and its way to end a
session stay, so that nothing already begun is out of reach.

**Asking whether it is served.** A gateway asks with `WebPlayEnd` and a made-up
`sid` every few minutes: `Done` where it is served, `Rejected` where it is not or the
gateway is not approved. That is one read, writes and locks nothing, leaves no line
in a log and no audit row, and has a budget apart from redeems and renewals.

**Budgets.** `WebPlayTarget` 30 a minute and `WebPlayApprove` 10 a minute for one
address. What gateways ask is counted a second, each kind by itself
(`crates/central-identity/src/limits.rs`):

| | redeems | renewals | ends |
| --- | --- | --- | --- |
| one account's gateways together | 16 | 64 | 16 |
| the gateways at one address together | 32 | 128 | 32 |
| all registered gateways together | 64 | 256 | 64 |
| the official gateway, beside all of those | 16 | 64 | 16 |

Only the credential of a gateway an administrator approved draws on them, as the store
said when it last looked. A session's capability, which anybody reads out of their own
desktop token, is refused when it comes bare, before anything is counted or asked. A
bearer nobody vouched for, and one of a gateway that waits for its approval, is the
store's to refuse, out of the second all strangers share and their address's part of the
minute. What the store says of the **credential** counts for or against it. What becomes
of the code, the verifier or the `sid` that came with it does not: anyone can post a
made-up code at a gateway's page.

### Which request the gateway consent page accepts

Open `/authorize` from the gateway page. The website serves it directly
in the visitor’s language with `no-store`. [The first script](../../crates/central-web/ts/boot.ts)
sets the language in the address, removes the fragment and keeps the
request in this tab for at most ten minutes. It must contain exactly
`gateway`, `challenge` and `state`, once each.

- A new navigation replaces the old request. When the browser supplies
  a readable `PerformanceNavigationTiming` entry, the fragment must be
  the one that opened the page. A changed fragment within the page
  cannot supply a new request.
- For a gateway under the website’s domain the page checks the browser’s
  site indication when present. The server passes a fixed `Sec-Fetch-Site`
  value in `Server-Timing`. The service worker leaves this page to the
  network. The expected value is `same-site`. The compatibility window
  for an older worker uses `OLD_WORKER_UNTIL`. Gateways elsewhere skip
  this site check.
- When `WebPlayTarget.referrer` is true, the referring origin must match
  the gateway. The gateway link uses `referrerpolicy="origin"`. For the
  official gateway the [operator](../operations.md#the-browsers-sign-in-at-a-gateway)
  sets `web_play_referrer`. For others Central uses the last heartbeat
  version, from 0.6.0 including prereleases. Central omits a false flag.
  An extension that hides the required origin can prevent sign-in.
- [Continue](../../crates/central-web/src/islands/authorize.rs) rechecks
  that the tab still holds the request shown. The title uses Central’s
  origin for the gateway. The page renders terms without links and uses
  `location.replace` only for that origin followed by `/play/`. The page
  disallows framing, sends no referrer and ignores presses for 600 ms
  after display, visibility or focus changes.

A copied link cannot supply the requesting tab’s state and verifier.
The installed client uses [pairing](#pairing). For the proxy checks see
[the review](../assurance/2026-12-04.md#gateway-consent).

## Signing in Baylee's own page

*29.12.2026, migration 000084; off until the operator names the page
([operations](../operations.md#baylees-own-page)).* The whole client in a browser, at
`https://play.baylee.app`, sends the person to `/{lang}/authorize-page`
([the contract](page-sign-in.md)). Unlike a gateway's page it gets the account's master
key, so the page asks for the password every time, also of somebody signed in already.

- `ts/boot.ts` takes the request out of the address before anything else runs and keeps it
  for this tab, under a name of its own beside a gateway's request, with the origin the
  browser came from and the mark in the query. A request is exactly `key`, `challenge` and
  `state`. It lasts ten minutes. A new navigation replaces the last request.
  The script marks a request sent within the open page as changed.
- The island asks nothing for a request that did not come straight from the page, or whose
  mark is not its own: it says that the request was changed and leads back to the page
  ([why](page-sign-in.md#the-request-is-the-pages)). The redirect from
  `/authorize-page` to the visitor's language is the site's one answer with
  `Referrer-Policy: origin`, since a redirect's policy counts for the way on.
- The island `authorize_page.rs` asks Central which page it serves (`PageServed`) and
  shows that origin, never a word of the link. One card says what the page gets, what it
  never gets, when the sign-in ends and how to end it sooner, and holds the form.
- The password opens the master key in the crypto Worker, as for a pairing
  (`pair::unlock`), and gives a session on this website too. The Worker seals the key to
  the page's; the seal's secret goes into the address the browser goes back to and never
  into a request.
- Who was signed in on the website stays so. A session this page made only to ask ends
  with the approval (`sign_out`), or by `Logout` when nothing comes of the request; that
  it made one is noted for this tab, so that Central's terms may come between.
- An approval that fails is taken back at once (`PageCancel`).
- The account's security page shows the page session while there is one, with a button
  that ends it (`OwnerRequest::PageSession`, `EndPageSession`).
