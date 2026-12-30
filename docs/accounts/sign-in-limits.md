# Sign-in attempts and request limits

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** How Central counts password attempts and requests from the same caller. **For** account developers.

**In short.** Central counts sign-in attempts separately from requests under a session.

## Guessing a password online

A client can stop after receiving the first answer, so Central counts
the start of the exchange. `LoginStart` and `DeleteAccountStart` count
once. `ChangePasswordStart` counts twice. A refusal returns `Busy` and
does not spend a unit. The [attempt counters](../../crates/central-identity/src/guesses.rs)
and [request limits](../../crates/central-identity/src/limits.rs) live
in memory for the lifetime of the process.

A **place** is the client address as the listener counts it: an IPv4
address, or an IPv6 address's /64.

| Counted | An hour | A day | Besides |
| --- | --- | --- | --- |
| One account, from every place that is not its own | 30 | 100 | 8 a minute |
| One account at one place | 10 | 30 | |
| One place, at all accounts it is not an own place of | 30 | 100 | |
| One IPv6 /48, over its /64s | 120 | 400 | |

- **A proof gives the guess back.** A start whose proof verifies gets its
  hour and day back wherever they were counted; the minute stays, since the
  evaluation happened. Signing in with the right password spends nothing,
  however often.
- **An account's own places.** A place an account signed in from, or set
  its password from, is its own for 30 days, at most eight for one
  account; a ninth takes the place of the one that would end
  first. At an own place a start draws on that account's count at that
  place and on nothing else. So what everyone else guesses at an account
  does not keep its holder out where the holder signs in, and the sign-ins
  of a household or an office do not spend their address's count. Another
  password ends them: after a change or a reset only the place it was made
  from is the account's own, so whoever knew the old password guesses at
  the new one as a stranger does, and a deletion leaves none. A place
  becomes an account's own only when the store has issued the session or
  stored the new password: a sign-in begun before a change and finished
  after it proves the old password, gets its guess back and no place.
- **Ids that are nobody's** (made up, or an account without a credential
  for the epoch asked) are answered as before, with OPAQUE's stand-in
  record after the same work. All of them together count as one account (8
  a minute, 30 an hour, 100 a day), besides the place's own counts, and
  take no entry among the accounts.
- **A reset's start** needs a valid reset code before anything is
  evaluated. It spends one of the account's eight evaluations a minute and
  nothing of its hour or day, so guessers who spent those do not keep a
  holder with a code from the reset ([account reset](account-reset.md)).
- **Legacy sign-in** also has its [own limits](native-login.md#legacy-login).
  It counts one guess at the address and credits a successful proof.
- **Order.** Check the available counters before taking a worker. The
  service takes the worker before counting an attempt or consuming a
  pending proof. The store determines whether an account exists.
- **Storage.** Four bounded tables of 16,384 entries hold accounts,
  account and address pairs, addresses and accounts with remembered
  addresses. Expired entries leave first. A full counter table prefers
  the least used entry for the day, then the oldest. The remembered
  address table uses the time of the last successful proof.

## Requests per address

[The native listener](../../crates/central-http/src/addresses.rs) checks
these limits alongside the attempt counts.

| Native operation | Budget per address |
| --- | --- |
| `Discover` | 30 a minute |
| `LoginStart` | 30 a minute, apart from `Discover` |
| `LegacyLogin` | 10 a minute |
| `ResetStart` | 10 an hour |
| `GatewayDirectory`, `PublicFigures`, `PublicPopulation`, `PublicFunding` and public Ranked requests | 60 a minute together |
| `ResetMail` | 5 an hour |
| `AiRunnerSession` | 60 exchanges an hour, 30 refused exchanges an hour |
| Refused report tokens | 30 an hour |
| Ko-fi's webhook (`POST /v1/kofi`, [operations](../operations.md#donations)) | 30 a minute, its own, spent before the token is read |

Both listeners apply the following limits to requests without sessions.

| Request group | Per address per minute | Shared per second |
| --- | --- | --- |
| Public requests | 600 | 32, plus 8 in reserve |
| Client pairing (`PairClaim`, `PairPoll`, `PairRedeem`) | 240 | 64 |

The reserve serves addresses with fewer than 30 requests served in
the minute. For IPv6 this count covers the surrounding /48. Requests
using the reserve count toward the 30. A request needs a known address
to use the reserve.

The native listener uses the peer address. For a loopback proxy it uses
the last `X-Forwarded-For` hop instead. Without a valid hop, a native
loopback request uses the account and shared counters. The browser
listener requires a valid hop. Addresses are used for counting only.

## A bearer nobody issued

A request can carry a credential that Central has never seen. Counting it
as a signed-in request would charge the wrong budget. Central distinguishes
three cases below. The store still checks the caller’s authority on every
request.

**Recognizing a bearer.** Central remembers the digest when it issues a
session, or after an operation that can succeed only with a valid
credential. The `tells` function in [the limiter](../../crates/central-identity/src/limits.rs)
lists the operations. The bridge credential is recognized from the start.

Central remembers up to 16,384 digests for 30 minutes from the last
qualifying answer. A new entry replaces the oldest when the table is full.
Four consecutive `Rejected` answers or a session-ending operation clear
the entry. This timer is separate from the [cookie lifetimes](browser.md#session-cookies).

**Signed native sessions.** The listener verifies the [signed token](../gateways/gateway-registry.md#session-tokens)
before using the session counters. It permits 1,024 signature checks a
second. One IPv4 address or IPv6 /48 has a quarter of that budget.
Verified entries for recognized sessions can be reused until token
expiry. The session credential inside the signed token determines which
budget applies.

### Counted

| A request that needs a session, with | draws on |
| --- | --- |
| a recognized bearer | 128 control and 64 data requests a second per bearer, 256 and 128 per address, 512 and 256 overall |
| any other bearer | 64 a second for all of them together, 600 a minute for one place |
| no bearer | the public request allowance |

The first qualifying answer moves a previously unknown bearer to the
recognized group. The limiter checks the bearer’s allowance, then the
address’s share, then the shared budget. A refused request spends nothing.

The store identifies the owner of a gateway credential, heartbeat token
or link token. All gateway credentials belonging to that owner share
one allowance. Each account session and the official bridge have separate
allowances. When the store cannot identify the owner, the limiter waits
for another qualifying answer.
