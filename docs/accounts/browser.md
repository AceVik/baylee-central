# Browser requests and sessions

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** The website’s routes, cookies and account permissions. **For** account developers.

**In short.** The website uses its own listener. The browser sends the cookies and the service checks the session behind them.

## Server (Central)

The account records how it was enrolled. A website registration stores a
recovery wrapper. A legacy account can add one after signing in.
The registration switch controls new applications. See [registration
checks](registration-abuse.md) and [the account flows](web-accounts.md).

## Session cookies

A website sign-in sets two cookies. Both have `Secure`, `HttpOnly`,
`SameSite=Strict`, `Path=/` and no `Domain`. Script cannot read them.
Central stores separate digests for browser access, refresh, native and
page credentials.

| Cookie | When it works |
| --- | --- |
| `__Host-central` | Access for 15 minutes. A request still needs a live browser session. |
| `__Host-central-refresh` | One refresh within three days. A successful exchange replaces both cookies. The session ends at most 30 days after it began. |

`RefreshSession` rotates the digests. Reuse of the previous refresh value
revokes the session. Refresh does not move the password proof used for
sensitive operations. See [the proof rules](../../crates/central-postgres/src/accounts/proof.rs).
Signing in to the website and signing in to the
installed client create separate sessions. A gateway’s [play session](pairing.md#signing-in-at-a-gateway-from-the-browser)
and [Baylee’s own page](page-sign-in.md) have their own rules.

## Registration requests

The browser asks for `RegisterChallengeFor { signals }`. With a friend’s
single-use code it asks for `RegisterInviteChallenge { signals, invite_code }`.
An active invite also permits registration when public registration is
closed. If neither condition holds the answer is `RegistrationClosed`.

- `RegisterWork` supplies a nonce, the number of parts, difficulty, memory,
  passes and expiry. The browser checks the limits in `central_api::register`
  before starting. The [registration checks](registration-abuse.md) explain
  how the page and Central use the same Argon2id function.
- `RegisterChallenge` is the older request. It returns `RegistrationClosed`
  on the browser interface. The native interface rejects registration.
- `Register` carries the login name, display name, nonce, counters and an
  optional invite code. Central verifies the work before reserving a name.
  The store locks and claims a supplied invite in the same transaction that
  reserves the account. `Enrollment` contains the identity and ticket.
- `EnrollmentFinish` gains `recovery: Option<Vec<u8>>` with
  `#[serde(default)]` and `skip_serializing_if = "Option::is_none"`, so native
  clients pinned before the change still decode, and a legacy enrollment is sent
  exactly as before. It is required for registered accounts and refused for
  legacy ones; the schema holds the same rule.
- `Register` is checked in this order: the address's budgets (the
  listener), a worker of the service's four (`Busy` without one; the
  challenge stays, and the page sends the same solution once more), then
  the challenge leaves the table (one use), then the counters are checked
  off the executor, part by part, ending at the first that does not hold.
  A wrong answer to a living challenge costs Central one evaluation of
  16 MiB, a right one eight.
- `Rejected` covers an invalid proof or name. A name already in use
  returns `Conflict` after the proof and registration checks.
- A name is taken by any enrolled account, any legacy account (also one whose
  migration is unfinished) and any registration whose ticket still lives. An
  abandoned registration (its ticket expired) gives its name back to the next
  registration and to a legacy migration; each registration also removes up to
  16 abandoned ones, oldest first. A legacy name is never given to a
  registration.

## Browser routes and permissions

The [HTTP router](../../crates/central-http/src/browser.rs) serves the
website under `/api/`. `POST /api/v1` takes a tagged JSON request. Separate
routes carry pictures, report attachments and the push socket. Configure
the listener with `browser.listen` and preserve the host through the proxy.

| Task | How the request is scoped |
| --- | --- |
| Read public pages | The gateway directory, figures, funding and public Ranked data can be read without an account. [Directory](../gateways/gateway-registry.md) |
| Sign in or reset a login | `LoginStart` and `LoginFinish` must use the same interface. [Reset](account-reset.md) uses its own code. |
| Read the account | `AccountSummary` includes the private login, public handle, source, recovery status and session times. A browser sees the administrator flag. The native response sets it to `false`. |
| Choose a name or add recovery | `SetDisplayName` can assign a name once from either interface. `SetRecovery` takes a browser session. [Recovery](web-accounts.md#a-recovery-code-after-a-sign-in) |
| Manage private details | The website offers an optional first name, last name and birth date. `ProfileDetails`, `SetProfileDetails` and `ExportProfileDetails` require a browser session. The [form](../../crates/central-web/src/islands/account.rs) checks the age using the [profile rules](../../crates/central-api/src/profile.rs). |
| Manage the account | [E-mail](email.md), [password changes](native-login.md#password-change), [export and deletion](account-deletion.md) and [pairing](pairing.md) have separate checks. |
| Play or follow a friend | [Chat](central-chat.md), [presence](../website/push-socket.md), [challenges](../play/challenges.md) and the account’s Ranked export use their own requests. The installed client handles matchmaking. |
| Manage gateways or administer Central | `Owner` checks the particular action. The website uses `Admin` and the game client uses a separate [administration interface](../administration.md#from-the-game-client-25-december-2026). |

The exhaustive checks are [`browser_operation`, `browser_only` and
`uses_session`](../../crates/central-identity/src/lib.rs). They decide
whether an operation belongs on this listener, whether it also belongs on
the native listener and when the cookie provides the session.
[Dispatch](../../crates/central-identity/src/dispatch.rs) then checks the
caller for the operation.

### Awards

Two questions answer everything a player has earned, in the
order both the website and the game client show it. Both listeners serve
them; neither needs accepted terms.

- `OwnAwards {}` (a live session of the website or the game client) answers
  `OwnAwards { awards }`.
- `PlayerAwards { handle }` (no session; the full handle, `Name#0007`)
  answers `PlayerAwards { player }`: display name, tag, picture, an AI's
  badge and `awards`. It answers for whom `PublicProfile` answers and
  refuses a private, an unknown and a malformed handle alike (`Rejected`),
  within the same budget.

`awards` (`central_api::awards::Awards`) holds the running `season`, the
`best_rank` of that season (the ring around a picture), the ranked
`standings` and `distinctions`, and the `medals`. "Highest rank" on a page is
`Awards::highest_rank`: the highest of the player's own standings and
distinctions of every season, never a deck's.
They come sorted: standings and distinctions with the highest rank first and
the player's before a deck's of the same rank; medals by section (Challenges, Tower,
Advent, Community), in each the highest metal first and what is still ahead
last. `Awards::groups` gives the medals section by section, `Medal::earned`
says whether one is held. A medal is `{ kind, count, tier, next }`:

| section | `kind` |
| --- | --- |
| Challenges | `daily`, `weekly`, `tactician`, `first_try`, `regular` |
| Tower | `echoes_victories`, `echoes_ascents`, `echoes_unbroken`, `tower_pathfinder`, `tower_summit`, `tower_unbroken` |
| Advent | `advent` ([the award](../play/advent.md#the-award)) |
| Community | `bug_hunter` ([no metal, no next step](../play/bughunter.md); listed from the first report), `recruiter` |

A reader skips a medal of a `kind` it does not know, so Central can add one
without breaking a released client; everything else is as strict as the rest
of the wire. A Central from before 24.12.2026 refuses both questions
(`Rejected`), which says nothing about the session.

`OwnBadges` and `PublicProfile` stay for the pages a browser still holds and
do not change any more: their readers refuse a field or a badge they do not
know. There `X-Baylee-Badges: 2` opts into the
[Bughunter counter](../play/bughunter.md#profile-protocol); a caller without that
capability receives the original badge vocabulary.

### Ranked games of a player

Two questions list a player's finished ranked games, the
newest first, for the profile book of the game client and the player's page
of the website. Both listeners serve them; neither needs accepted terms.

- `OwnGames { after }` (a live session of the website or the game client)
  answers `OwnGames { page }`. It does not depend on the public profile and
  names every opponent who has a display name.
- `PlayerGames { handle, after }` (no session; the full handle) answers
  `PlayerGames { player }`: display name, tag and `page`. It answers for whom
  `PlayerAwards` answers, refuses a private, an unknown, a deleted and a
  malformed handle alike (`Rejected`), and takes from the same budget.

A page (`central_api::games::GamePage`) has at most 25 `games`; nobody can
ask for more. A game is

| field | what it says |
| --- | --- |
| `day` | the UTC day it ended, in days since 1.1.1970, shown as that calendar day; never a time |
| `format`, `season` | the format, and the name of the season the game **began** in; at a season's turn it can count in the next one ([ranked play](../gateways/ranked.md#publication-and-storage)) |
| `result` | `won`, `lost` or `drawn`, for this player |
| `delta`, `elo` | what it changed in the player's Elo of that format, and that Elo after it |
| `opponent` | `person` (name and tag), `ai` (name, tag and badge) or `unnamed` |

**Who is named.** To anybody but the player, a person sitting opposite is
named only while that person's own profile is public, asked anew for every
page; otherwise the game says `unnamed`, and the name does not leave the
database. An AI player is always named, as on the boards, with the badge of
what played the seat at the end. A block changes nothing here: the public
page has no session, so it cannot know who asks.

**What it never says.** Decks, their fingerprints, titles and ratings; match
and account IDs; the gateway; replays; a time of day; who an unnamed opponent
is; games that did not count (void, casual, at a private table, still being
played). The wire has no field for any of them.

**Paging.** `next` is the place the following page begins at, `{ day, left }`:
every game before `day`, and the `left` earliest ones of that day. It is given
back as it came. It names no game, no time and no player, so nothing is
learned from one, and using it on another player's list reads only that list.
A place no page can end at is refused, and so is a `left` over 5,000. The queue
takes a person at most 576 times a day; the list of an AI player that finished
more than 5,000 in one goes on at the last 5,000 of them. Where an account of
an opponent is deleted between two pages, one game can be missed at the seam;
nothing is kept to prevent that.

A game leaves with either player's account ([account
deletion](account-deletion.md)), so the list can be shorter than the career
record beside it. No index was added: each format's receipts are read from
the cursor on by `ranked_evidence`, so the newest page and an old one of a
long career cost the same.

A Central from before 24.12.2026 refuses both questions (`Rejected`), which
says nothing about the session.

### Seasons and deck covers

`PlayerSeasons { handle }` and `PlayerDecks { handle }` each answer with
`{ player }`, including the requested display name and tag. Both listeners
and the game page use the same public budget and the same handle lookup
as `PublicProfile`. A person must have enabled the profile. AI players
have public profiles. The lookup and data share one read-only snapshot.
A read begun before withdrawal can finish with the earlier snapshot.
A new read after withdrawal is refused like an unknown name.

**Seasons.** `player.seasons` lists the newest twelve played seasons, up
to three formats per season and ten deck standings per format. The limit
on the serialized player is 512 KiB. Each format gives the player's board
standing and best recorded player badge for that season. The board's
career totals include earlier seasons. Wins, losses and draws outside
the career record count only that season. No idle format is carried over.

For a running season, `place` and `players` refer to the combined board
for that format, ordered by league, division, Champion place, Elo and
account ID. League AI players have no numbered place. Central keeps
season ratings, published Champions and earned badge peaks. It did
not freeze the full order and field size at closing. Recounting after
a deletion would give a different answer, so both numbers are absent
for past seasons. A peak badge is not a history of Elo or of positions.
A match can finish after the season boundary. The season record follows
settlement, as on the boards.

**Covers.** `OwnDeckCovers {}` returns `{ decks: { revision, covers } }`
for the signed-in owner. `PutDeckCovers { revision, covers }` replaces the
whole list atomically and returns `{ revision }`. Start with the revision
read, zero for a new list. A stale revision gives `Conflict`. Read again
before changing anything. Publishing needs accepted terms and a public
profile. Omit a cover to withdraw it. Making the profile private removes
every cover and advances the revision. Reopening does not restore any.
The account download includes the current owner list. An AI runner
can read and replace its own account's list through its play session.
The same bounds and terms apply. Its profile is always public.

| Owner field | Rule | Public answer |
| --- | --- | --- |
| `id` | Lowercase hyphenated client UUIDv7, unique within the account | Omitted |
| `fingerprint` | Optional ranked deck version, 64 lowercase hex digits, nonzero. Only for `standard`, `highlander` or `commander` | Board `deck` identifier on a match |
| `cover.name` | Same single-line title as at the ranked table, 1 to 128 UTF-8 bytes | Shown |
| `cover.format` | Client key of 1 to 24 characters from `a-z`, `0-9` and `-`, including for decks without a fixed format | Returned unchanged. The website omits unknown format names |
| `cover.colours` | Five-bit mask in WUBRG order, white in bit zero | Shown |
| `cover.commanders`, `cover.printing` | In any format, zero to two distinct commander printings and an optional cover printing, lowercase hyphenated UUIDv4 | Shown |
| `cover.last_played` | Optional UTC day since 1970, through today | Shown |

Up to 100 covers in the owner's order. The client supplies this metadata.
Central validates printing identifiers by shape. It does not retrieve art
or certify deck contents. The website shows covers as text.
A ranked version could confirm a guess about a deck. It stays between
Central and the owner. Public reads match account, format and version
inside PostgreSQL and use only the leaderboard's independent
`ranked_deck_versions.public_id`, generated without the cards. An
unmatched cover or one without a fingerprint has no board ID. Several
covers can match the same version. Each gets the same public ID. A season
shows the first such cover in the owner's order. No old title or image
is archived.

**Compatibility.** Older servers refuse these questions. The SDK returns
`Ok(None)` on refusal, including a private profile. It does not treat the
answer as an empty list, a successful save or a reason to sign out.
The website leaves unknown sections out.

### Browser request checks

A request is refused (403, `request not permitted`) unless all of these hold.
Each header is compared byte for byte and must appear exactly once.

- `Host` is `baylee.app`.
- `Origin` is present and is exactly `https://baylee.app`.
- `Sec-Fetch-Site`, when sent, is `same-origin`.
- `Content-Type` is `application/json` (no parameters).
- The header `X-Baylee-Central: 1` is present. A custom header forces a
  preflight cross-origin, and no CORS header is ever sent.
- No `Authorization` header is present: the session travels only in the
  cookie.
- The connection comes from loopback (the proxy), and the operation is one of
  the list above.

Other paths answer 404 and other methods 405, without reading the body.
The conditions above and the client address (below) are checked on the
headers alone, before the body is read; then the address takes one of four
places for its requests in flight, else 429 `Busy` at once (11.11.2026). A
body is at most 64 KiB (413) and must arrive within two seconds (408); the
service then has five seconds to answer (408).
A malformed or unknown request is `Rejected` (401), as on `/v1/native`; the
other answers keep the native statuses too (409 `Conflict`, 429 `Busy`, 503
`Unavailable`, 403 `TermsRequired`) with the same fixed text.


`Logout` takes either cookie. The refresh cookie names the same session
even after a renewal whose answer was lost. Central clears both cookies
when the session ends or is already gone. If the service cannot confirm
that, the page keeps the cookies for another attempt.

Per-address budgets read the last `X-Forwarded-For` hop, and only from the
loopback proxy. Without a well-formed last hop a request is refused (400).
IPv6 addresses count by their /64; an IPv4 address mapped into IPv6 is that
IPv4 address. Each budget remembers at most 4096 addresses, in memory only, and
forgets one once its window has passed (when the address asks again, or at
the latest a window's length later); when full, the oldest window makes
room, so a crowd of addresses cannot lock new ones out.

| Operation | Budget per address |
| --- | --- |
| `Register` | 5 an hour and 10 a day |
| `RegisterChallenge` and `RegisterChallengeFor` | 20 an hour, together |
| `Discover` | 30 a minute |
| `LoginStart` | 30 a minute, apart from `Discover` |
| `GatewayDirectory`, `PublicFigures`, `PublicFunding`, `AboutOffered` and `Announcements` | 60 a minute for them together, apart from the others |
| `ResetStart` | 10 an hour |
| Every request that needs no session | 600 a minute, of the 32 a second all clients share; when those are spent, an address that was served fewer than 30 in its minute draws on 8 a second kept beside them (12.11.2026, [native login](sign-in-limits.md#guessing-a-password-online)) |

The listener also tells the service the address, and the service counts
guesses at passwords by it (11.11.2026): each sign-in start, each start of a
password change (two) and of a deletion is a guess until its proof, with
counts per account, per address and per account at an address, and a proof
gives the guess back and makes the address the account's own for 30 days
([native login](sign-in-limits.md) §"Guessing a password online"). The
refusal is the same `Busy`, which the page shows as it shows any other; it
can last until the hour or the day ends, and the answer does not say how
long.

The global budgets of the native surface apply as well: `AccountSummary`
counts with the control requests (`SessionStatus`, `RenewSession`, …),
`SetRecovery`, `SetDisplayName` and the password change with the data
requests, per session, and none has a per-address budget, since each needs a
live browser session; a change's start also spends two units of the
account's login budget. The
native surface (`/v1/native`) is unchanged, except that it refuses
`Register`, `AccountSummary`, `SetRecovery`, `SetDisplayName`, `Admin` and a
browser session. `AccountSummary.admin` is the account's role since
28.10.2026.

### Local runs

 `central-service --dev-accounts-stdin` takes an optional
`"browser": {"listen": "127.0.0.1:<port>", "origin": "http://127.0.0.1:<page
port>"}`. The origin is a numeric loopback `http` origin with a port (as
`Endpoint::development`; `localhost` is refused), and that listener expects
`Host` to be the origin's authority and `Origin` the origin exactly, in place
of `baylee.app`; every other condition above holds, so the page's development
proxy must keep `Host` and add `X-Forwarded-For`. The issuer is the
development `endpoint`'s, the native listener's origin, so a WebAssembly build
for such a run uses `Endpoint::development(<endpoint>)`, never the committed
live issuer. The deployed `--accounts-stdin` has no origin field: `baylee.app`
is fixed there.

### The account area

`Request::Owner { request: OwnerRequest }` (central-api
`owner`) answers `Response::Owner { answer }`, or `Done`. The browser
listener serves all of it; the native listener only what
`OwnerRequest::from_a_client` names ([below](#from-the-game-client)) and
refuses the rest before anything else. The store finds the account through
a live session of the asking listener's kind and of the current credential,
so a cookie is no bearer and a bearer no cookie.

- `Sessions` returns the live browser and native sessions, the caller’s
  first. Each shows its kind, whether it is the caller, when it began,
  when it ends and the gateway origins of its tokens. It omits device IDs.
- `Devices {}` lists [sign-in devices](device-sign-in.md) newest first,
  with ID, label, platform, enrollment time and last use. The sign-ins
  page shows this section when there are devices. `RemoveDevice { device }`
  and `RemoveDevices {}` end the corresponding sessions and return `Done`
  even if nothing remains. The website and native client can make these
  requests. The game page cannot. See the [download](account-deletion.md).
- `PageSession` → the session of [Baylee's own page](page-sign-in.md), if there is one:
  whether it is the asking one, its password sign-in, when it ends unused and when at the
  latest. It is a question of its own, because a client from before could not read a third
  kind in `Sessions`. `EndPageSession` → `Done` ends it, asked by the website or the
  installed client; the page ends its own with `Logout`.
- `EndClientSession` → `Done`: deletes the account's native session, and with
  it its `sid`s, each a revocation the gateway that held it learns
  ([gateway registry](../gateways/gateway-registry.md#revocations)). The website's own
  session ends with `Logout`.
- `Gateways`, `AddGateway { origin, name }`, `CreateToken { gateway, name,
  scopes, days }` and `RevokeToken { token }`: [gateway
  registry](../gateways/gateway-registry.md) §"Gateway tokens". `CreateToken` and `DeleteGateway`
  require a password proof within 30 minutes (`OwnerRequest::requires_fresh_proof`).
- **Terms.** `AddGateway` and `CreateToken` need Central's terms accepted;
  reading the sessions and gateways, ending the client's session and
  revoking a token do not, so a person who will not accept new terms can
  still see what exists and shut it.

The pages: `/account` (the profile, as before), `/account/security` and
`/account/gateways`, in one frame with the administration's
(`/admin`, `/admin/users/<id>`, `/admin/gateways`, `/admin/audit`,
`/admin/legacy`), whose
part of the navigation only an administrator sees. A change that needs the
recent password asks for it first and signs in again (the same OPAQUE
sign-in, in its Worker), which replaces the browser session. A token is shown
once, in its text form, in a dialog that closes only when the person says
they kept it; the page keeps it nowhere.

### From the game client

The installed client can use the following account page requests with a native session.

| Request | In the client |
| --- | --- |
| `AccountSummary` | the account's name, tag and whether it has a recovery code. `admin` is always `false` in this response. |
| `Picture { Mine }`, `Picture { Remove }`, `PUT /v1/picture` | its picture ([profile pictures](profile-pictures.md#from-the-game-client)) |
| `SetDisplayName` | a name for an account without one, as on the website; no renaming |
| `Owner { Sessions, PlaySessions, EndPlaySession, PageSession, EndPageSession }` | where it is signed in |
| `Owner { Devices, RemoveDevice, RemoveDevices }` | lists or removes sign-in devices |
| `Owner { EndBrowserSession }` | ends the website's session, as `EndClientSession` ends the client's |
| `Owner { PublicPage, ShowPublicPage }` | the switch of the public page. A request of its own: the details beside it (`ProfileDetails`) are private, and a client that does not show them is never sent them. |

These are the account page controls. The client library also has separate
operations for [passwords](native-login.md#password-change),
[mail](email.md#the-sdk) and [export and deletion](account-deletion.md).

**What holds it.** The requests are named one by one
(`browser_only`, `OwnerRequest::from_a_client`), so a new one stays the
website's until somebody decides. An AI player's session is refused all of
them (`ai_gate.rs`), a gateway's credential too (`credential_operation`), and
they count in the session's budgets. A Central from before answers
`Rejected`, and the client opens the website's page.
