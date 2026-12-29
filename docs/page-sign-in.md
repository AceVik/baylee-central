# Signing in from Baylee's own page

*The owner's decision of 29.12.2026: the account's master key may be in a page of
Baylee's own origin, `https://play.baylee.app` and no other, and stay there, sealed,
across a reload. Off until the operator names the origin.*

The whole game client also runs as a web page. That page signs in like an installed
client: it gets a session at Central and the account's master key, and with them
decks, chats and settings. This is not the browser's sign-in at a gateway
([web accounts](web-accounts.md#signing-in-at-a-gateway-from-the-browser)), whose page
gets neither. Three words are used for one thing each:

- **the page**: Baylee's client at the one configured *play origin*;
- **the website**: `https://baylee.app`, the only place where a password is typed;
- **page session**: the session at Central the page gets, a kind of its own beside the
  installed client's (`native`) and the website's (`browser`).

## Who can do what, and what each check stops

| Step | Who can reach it | What is checked | What that stops |
| --- | --- | --- | --- |
| 1. The page makes its key pair, verifier and state, and sends the browser to the website with the public halves in the address's fragment | Anyone can send a browser there with values of their own | Nothing yet; nothing secret is in the address, and a fragment reaches no server | An address in a log or a `Referer` gives nothing |
| 2. The website shows who asks and what is given | Whoever followed the link | The origin shown and gone to is Central's configured one, never a word of the link. The page names no other origin, because it cannot | A link that claims to be another site, and an answer sent to another site |
| 3. The person types the password on the website | Whoever knows it | OPAQUE, on `baylee.app` alone, every time, also for somebody already signed in there; the page has no request that takes a password | A page that asks for a password gets nothing Central would take, and a press on a link gives nothing by itself |
| 4. `PageStart` | A website session (cookie) whose password was typed in the last ten minutes | Same-origin and cookie checks of the browser listener; the age of the password proof; three open codes for an account | An old or stolen website cookie starts nothing |
| 5. The website seals the master key to the page's key; `PageApprove` | The same website session | The proof under the account's key check over the code, the page's key, the challenge and the seal | A stolen cookie cannot approve: it lacks the master key. A seal cannot be exchanged later |
| 6. The browser goes back with the code, the seal's secret and the state in the fragment | Only the configured play origin, which Central named | The page takes an answer only to the question it asked itself: the state is compared with its own, and the question is forgotten either way | Somebody else's code put into a person's browser, which would sign it in to the wrong account. A person who approves a request that somebody else began: the code goes to the play origin, not to the one who began it |
| 7. `PageRedeem` | Whoever has the code **and** the verifier | The code's digest, one use, 60 seconds, the play origin it was made for, the verifier against the challenge, the website session that approved it still alive, the account's credential unchanged. The first redeem that names a code spends it, whatever it finds | A code read from an address or a history, a second use, a code for an origin the operator has since changed |
| 8. The page opens the seal | Whoever has the page's private key and the seal's secret | HPKE with the secret as pre-shared key, bound to issuer, account, epoch, code and end | Central cannot read the key, and cannot put a key of its own in its place, because it never sees the secret |
| 9. Requests of the page session | Whoever has the page session's bearer | The page's listener takes only page sessions, and the other two listeners take none; the configured `Origin` exactly; a closed list of operations | A stolen page bearer at the installed client's listener; administration, a password change, the account's deletion, and everything else outside the list, whoever asks |
| 10. A socket | A page session, which gets a ticket for it | One use, 30 seconds, for one kind of socket, the session looked up again | A ticket in a log, a second use, a ticket for another socket |
| 11. The end | The page, the account page, the website's password change, a reset, the deletion | The session's row is gone, and every ticket and socket with it | A page forgotten on somebody else's computer |

**What is not stopped**, and was accepted with the decision:

- Code that runs in the page at the play origin can use the session and the key while
  the page is open: a fault in the page, or whoever serves its files, can expose the
  decks, chats and settings of the accounts that sign in there. The page's content
  policy limits where such code could send them: to itself, to Central and to the
  gateways on [the list](#which-gateways-the-page-may-reach).
- In 0.5.5 the master key stays in the page's account worker and never enters the
  game's memory. The chat identity and the key of the settings still do.
- The key at rest is sealed under a key of the browser that scripts of the play origin
  can use but not read. Whoever can run code in that origin, or as that browser on
  that computer, can open it.
- `Origin` says where a page came from only for browsers. A program can send any, so
  nothing rests on it alone.

## The steps

All bytes in an address are lowercase hex. In requests and answers they are arrays of
numbers, a `Token` too (32 of them), as everywhere in this protocol; a bearer and a
socket's first message carry a `Token` as 64 lowercase hex digits.

1. **The page asks.** It makes an X25519 key pair, a verifier and a state (32 random
   bytes each), keeps them sealed for at most ten minutes, and sends the browser to

   ```text
   https://baylee.app/authorize-page#key=<64 hex>&challenge=<64 hex>&state=<64 hex>
   ```

   `key` is the public key and `challenge` the verifier's SHA-256. The three fields
   come once each, in any order, and nothing else is taken.
2. **The website asks Central** `PageServed {}` (browser listener, no session) →
   `PageServed { origin }`, or `401` where no origin is configured. It shows that
   origin, what is given and for how long, how to end it sooner, and that it is only for
   somebody who has just opened the game on a computer they trust. The same card asks
   for the name and the password. A press counts only after the card has stood in front
   of the person for a moment.
3. **The website starts**, after the password sign-in, `PageStart { public_key,
   challenge }` → `PageStarted { code, expires_at }`. `code` is 32 random bytes, kept
   as its digest, bound to the account, its epoch, this website session, the public
   key, the challenge and the play origin. `expires_at` is 60 seconds away. `Conflict`
   when the password is older than ten minutes, `TermsRequired` while Central's terms
   are open, `Busy` with three open codes.
4. **The website seals and approves.** Its crypto Worker makes the secret `S` and seals
   the master key exactly as a pairing does
   ([crypto](crypto-protocol.md#pairing)), with the code as the handle and
   `expires_at` as the end, then `PageApprove { code, sealed, proof }` →
   `PageApproved { return_to }`. `return_to` is the configured origin and `/`.
   `PageCancel { code }` ends it instead.
5. **The browser goes back** to

   ```text
   <return_to>#code=<64 hex>&secret=<64 hex>&state=<64 hex>
   ```

   The website goes there only if `return_to` is the origin of step 2 and `/`. The page
   takes the fragment out of the address before anything else runs, compares the state
   with its own, and drops the answer when it differs.
6. **The page redeems** `PageRedeem { code, verifier }` (page listener, no credential)
   → `PageSession { token, identity, username, display_name, tag, sealed, seal_until,
   expires_at, ends_at }`. `token` is the session's bearer, `seal_until` the
   `expires_at` of step 3, which the seal is bound to, `expires_at` the session's end
   unless renewed, and `ends_at` the end no renewal moves.

A refusal is `401` with one body for every cause.

There is no polling and no comparison code: the browser itself carries the answer, so
there is no second device to compare with.

## The page session

One for an account; a new one ends the one before it. It ends 30 minutes after its last
renewal (`RenewSession`, as for the installed client) and 12 hours after the
**password on the website**, whichever comes first. It lives beside the installed
client's session and the website's and ends neither.

Both limits are named values in one place, `central_api::page` (`IDLE_MINUTES`,
`TOTAL_HOURS`); the store and the website's words follow them. What longer ones cost:

- **A longer idle time** leaves a page that was closed or forgotten signed in for that
  much longer, on a computer that may be somebody else's: whoever sits at it next has
  the game, the decks and the chats. Nothing else has to change up to the total.
- **A longer total** lets a copied session live longer, since a renewal needs no
  password. Up to 24 hours the table takes it. Past 12 hours the signed bearer has to
  be made anew as well, because Central signs none for longer
  (`CENTRAL_TOKEN_SECONDS`); the build refuses such a total until that is done. Signing
  in once a day would need both: an idle time as long as the total, and a total of 24
  hours with a bearer that is renewed.

It ends with `Logout`, with the button on the account page, with a password change, a
reset and the account's deletion. Signing out on the website does not end it, as it
does not end the installed client's; the consent page says where it is ended.

It is never an administrator's, whatever roles the account has: administration, tokens
for a gateway's administration and every operation of the website are not on its list,
and the store refuses the kind besides.

What it may do is what a player does in the game: decks and settings, the display name
and the picture, friends, chats and the assistant, the gateways' directory and joining
one, ranked play, the Tower, Advent, the challenges, awards and finished games, and the
list of the account's sessions. What concerns the account itself stays on the website or
in the installed client: the password and recovery, the email address, the profile's
details, the export and the deletion, gateways of one's own and their tokens, a pairing,
and ending the installed client's session. The list is `page_operation`
(`crates/central-identity/src/page.rs`), which names every operation there is, so a new
one does not compile until somebody decides it there.

## The page's listener

| | |
| --- | --- |
| `POST /v1/page` | the requests, in the same body and answers as `POST /v1/native` |
| `POST /v1/page/picture` | a new profile picture, with the checks and limits of the installed client's `PUT` ([profile pictures](profile-pictures.md)) |
| `GET /v1/page/ws` | the push socket ([events](push-socket.md)) |
| `GET /v1/page/ranked/socket` | the ranked relay |
| `OPTIONS` on the first two | the browser's question before a request |

It is a listener of its own on a loopback address behind the proxy of
`central.baylee.app`, which sends it `/v1/page` and what is under it. The paths of the
other listeners are not found here, and these are not found there.

- `Origin` must be there once and be the configured origin, on every request and
  socket. Anything else is `403` and gets no permission header.
- A cookie is refused, not ignored.
- The permission is `Access-Control-Allow-Origin` with that origin, `POST`, and the
  headers `authorization`, `content-type`, `baylee-central-protocol` and
  `baylee-mat-framing`, for two hours (the most a browser keeps). `Date` may be read.
  It is on every answer to the configured origin, refusals too: without it a page
  would only see that the network failed. Credentials are never allowed.
- Nothing is ever redirected.

## Tickets for sockets

A page cannot send a header with a socket, so it asks first and shows a ticket as the
socket's **first message**, never in the address: one binary message of the ticket's 64
hex digits, within three seconds. The ranked relay already works like that. A socket
whose first message is no ticket, or which says nothing, ends without a word; a ticket
that opens nothing closes it with `1008`, and `1011` says that Central could not look.

`SocketTicket { socket }` (page session) → `SocketTicket { socket, origin, ticket,
expires_at }`. `socket` names what the ticket opens and `origin` where:

| `socket` | Opens | Redeemed by |
| --- | --- | --- |
| `push` | `/v1/page/ws` at Central | Central |
| `tower` | the Tower service's player socket at `origin` | the Tower service, with `TowerSocket {}` and the ticket as its bearer on `/v1/native` → `TowerSocket { token, identity }` |

`token` is then an ordinary Tower token of that session
([Tower access](tower-access.md)): the service asks `TowerIdentity {}` with it as it
does today, and it dies with the session. A ticket shown for the wrong socket is spent
and opens nothing.

The ranked relay keeps its own ticket (`SocketTicket` of the relay's calls,
[ranked](ranked.md)). The Adventure socket (`/world/ws`) is a gateway's, under that
gateway's own session, so its ticket is the gateway's own (`POST /ws-ticket`) and
Central has no part in it.

## Which gateways the page may reach

The page's content policy is written from Central's registry: every gateway that is
approved and enabled, the official one first, as its `https` and `wss` origins in a
fixed order. `central-service --page-gateways-stdin` prints them as one line
([operations](operations.md#baylees-own-page)). A gateway that is not on the list cannot
be reached from the page; the installed client can still use it. A gateway whose host
has characters that mean something in a content policy is left out.

## Ranked, in the page and in the installed client

An account has one place in ranked, whichever client asks. Whoever queues first holds
it, and the other is told so ([ranked](ranked.md#one-place-two-clients)). The match runs
through Central's relay, so the page dials no gateway for it.

## In the client library

`central-client`, module `page`:

```rust
PageSignIn::begin(&endpoint) -> Result<PageSignIn, Error>       // step 1
sign_in.address() -> String                                     // where the browser goes
sign_in.put_away() -> Zeroizing<Vec<u8>>                        // for the time away
PageSignIn::take_up(&endpoint, &bytes) -> Result<PageSignIn, Error>
sign_in.redeem(&transport, fragment) -> Result<(Session, PairedAccount), Error> // 5 and 6

session.put_away() -> Result<Zeroizing<Vec<u8>>, Error>         // token, identity, master key
Session::take_up(&transport, &bytes) -> Result<Session, Error>  // asks Central at once
session.socket_ticket(&transport, PageSocket) -> Result<SocketTicket, Error>

session.page_session(&transport)                                // the installed client's word on it
session.end_page_session(&transport)
session.ranked_elsewhere(&transport)                            // who holds the ranked place

tower_socket(&transport, &ticket, own_origin)                   // for the Tower service
```

`Endpoint` names the addresses (`page_url`, `page_picture_url`, `page_socket_url`,
`page_ranked_socket_url`, `site`). The transport chooses among them: in a page a request
goes to `page_url`, where an installed client's goes to `native_url`, and a picture by
`POST` to `page_picture_url`. In development they are set with
`Endpoint::with_page(listener, site)`, since the listeners and the website have ports
of their own there.
