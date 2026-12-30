# Website decisions · account pages and chat

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** Server rendering, the signed-in area and the installable messenger.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 11. As built: phase 2 (server and content pages)

- `crates/central-web` (pages, islands, the words), `central-web-server`
  (the binary), `central-web-islands` (the module); `cargo xtask site`.
- The words: `locales/<lang>/site.ftl` turned into typed functions by
  `build.rs` (332 messages each; a missing message, an argument English does
  not have, or other tags than English fail the build).
- Phones: below 40rem only the page scrolls and the bottom bar sits below
  it, so it never covers a control (axe's target-size rule found that a
  sticky bar does); 40–60rem: a menu button in the bar opens the same sheet.
- Fonts subset further to Latin-1 and the punctuation used (−35 % for
  Alegreya Sans), declared with `unicode-range`.
- Trusted Types are enforced (`trusted-types baylee`): the islands start
  Workers only through the `baylee` policy, which vouches for the site's own
  hashed scripts alone.
- The theme switch, the invoker-command fallback and the account link's
  name are `boot.js`; dialogs, menus and explanations are HTML
  (`<dialog>`, `popover`, invoker commands) and work without script.
- Tests: `central-web` (words, markdown, data, contrast of every token pair
  in both schemes), `central-web-server` (every page in both languages:
  one `h1`, canonical, hreflang, OpenGraph, JSON-LD that parses, no inline
  style or script, sized pictures, the Fan Content notice, nothing from
  elsewhere; addresses and status codes; the download by machine), and
  `crates/central-web/browser/e2e-site` (Playwright, CI job `site`).

**Measured (10.11.2026, local, Lighthouse 13.5.0, behind gzip as Caddy
encodes):**

| Page | Mobile perf. | LCP (mobile) | Desktop perf. | A11y | Best pr. | SEO |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `/en/` | 96 | 2.8 s | 100 | 100 | 100 | 100 |
| `/en/download` | 99 | 1.8 s | 100 | 100 | 100 | 100 |
| `/de/contact` | 97 | 2.4 s | 100 | 100 | 100 | 100 |
| `/en/gateways` | 99 | 1.8 s | 100 | 100 | 100 | 100 |
| `/de/faq` | 99 | 1.9 s | 100 | 100 | 100 | 100 |
| `/de/impressum` | 97 | 2.6 s | 100 | 100 | 100 | 69 (`noindex` on purpose) |

Mobile is Lighthouse's simulated slow 4G; the start page's LCP is the
painting. CLS ≤ 0.014 everywhere. The Rich Results Test needs a public
address (staging).

## 12. As built: phase 3 (sign-in and the signed-in area)

- **Islands** `SignIn`, `Register`, `Account` (one per section page:
  overview, profile, security, privacy and data, gateways and tokens). The
  server renders the frame, the headings and the navigation and never sees
  the session; the islands talk to `/api/v1` with `central-api`'s own
  request and response types (strict parsing, refusals by status only).
- **Crypto**: `crates/central-web/js/crypto-worker.js`, a module Worker
  (started only through the Trusted Types policy) that loads the committed
  `central-web-crypto` module unchanged; `cargo xtask site` checks its bytes
  against `SHA256SUMS` before shipping them. The page sends the password
  and bytes and receives bytes and words; the master key stays in the
  Worker. The kept chat identity (IndexedDB `baylee-chat`/`kept`) and its
  format are unchanged.
- **Flows**: sign-in (discovery, OPAQUE, the master key opened in the
  Worker: checked, or a recovery code made for a moved account, or the chat
  identity kept), registration (beta key, names checked with central-api's
  rules, enrolment, the recovery code shown once with a download and "I have
  saved it", then a sign-in), Central's terms (texts must hash to the
  version's digest before "Accept" is offered), choosing the display name,
  sessions and signing the client out, signing out (forgetting the kept
  identity), the data export (JSON download, re-sign-in when the last one is
  older than 30 minutes), account deletion (the password proven in the
  Worker with the existing `login_start`/`login_finish`, then a last
  confirmation within Central's 60 seconds), gateways (register, tokens
  made after a fresh sign-in and shown once, revoked).
- **Not yet** (each needs new exports in `central-web-crypto`, i.e. a
  change to the committed, byte-checked module with its own review and the
  canonical rebuild): approving a pairing. The password change and the
  reset with a reset code came on 12.11.2026 (`website-recovery.md` §16).
  Notification settings come with the PWA (phase 4).
- **Tests**: unit tests of the form rules and term selection; server tests
  that every form and account page is an island page, `noindex`, one `h1`;
  `crates/central-web/browser/e2e-site/account.spec.ts` drives a sign-in through the real
  WebAssembly in its Worker against a stand-in Central that cannot answer
  OPAQUE truthfully (the Worker must refuse, the page must say "wrong
  sign-in", the password must appear in no request), the registration's
  early refusals and the signed-out account area; axe-core and the 44 px
  check now cover the forms and the account pages too.
- **Not verified here**: a full sign-in and registration against a real
  Central (`crates/central-web/browser/e2e-real` describes that setup: PostgreSQL 18 with TLS,
  Central in its deployed mode, a TLS stand-in for baylee.app). It is the
  first thing to run on staging before this replaces the old pages.
  *Done in phase 4*: `crates/central-web/browser/e2e-real/site-chat.spec.ts` (§13).

## 13. As built: phase 4 (the messenger and the app)

**The messenger** is one island for `/{lang}/account/chat` and
`/account/contacts` (`crates/central-web/src/islands/chat/`), so moving
between conversations and contacts never restarts the Worker or replays
the inbox.

- *Opening.* The Worker resumes the identity the sign-in kept
  (`resume`); where nothing is kept, a sign-in inside the chat's own Worker
  opens it (`sign_in_with`, then `unlocked`), which also works without
  IndexedDB. `boot.js` deletes `baylee-chat` whenever no session is live.
- *Work.* One job at a time (start, inbox, keys, send, try again, confirm),
  as the previous site's serial Worker; the inbox every 2 s in view, at once
  while `more`, backing off to 30 s; a quiet read changes nothing on the
  page. Central's 401 ends the chat and forgets the kept identity.
- *Checks* beyond `central-api`'s strict types, ported from `chat/api.ts`,
  `social/api.ts` and `chat/groups.ts`: base64 lengths and alphabets, at
  most a page, a cursor that only moves forward, keys only for the tags
  asked, an acceptance naming the sent id and conversation (the signed
  header), contacts and groups bounded and unique. A message that differs
  from one already shown under its id is refused, never replaced.
- *Sending* keeps the sealed envelope for "Try again" after re-checking
  members and keys; Conflict gives the text back to the composer; changed
  keys replace the composer until the safety number (groups of five) is
  compared and confirmed.
- *Keyboard.* The list is one tab stop (arrows, Home, End, Enter, real
  links), Ctrl/Cmd+K finds, Escape closes the details or returns from the
  composer to the list, Back returns to the row it came from, Enter sends
  (Ctrl/Cmd+Enter always; on touch keyboards Enter breaks the line). Days
  are headings, each message has a hidden "who, when", and one polite
  region announces arrivals at most every 3 s.
- *Not built from `frontend-rewrite.md` §6.3*: the single-key shortcuts and
  the Alt pairs (they were to ship only after a check with NVDA and
  VoiceOver, which this branch could not make; WCAG 2.1.4 favours shipping
  none), the "3 new messages" pill, the unread divider, and hiding the
  bottom bar while a conversation is open on a phone (the bar stays; the
  conversation fills the rest).
- *The Fan Content notice* (owner, 10.11.2026: "nicely and not bulky"): one
  quiet line with a link at the foot of a conversation's details.
- Icons in islands are drawn element by element: Trusted Types allow no
  `innerHTML` in the browser, and an island's view runs there. For the same
  reason an island holds no "inert" element: Leptos builds an element whose
  attributes and children are all literal (`<label for="x">Website</label>`)
  through `innerHTML` on a `<template>`, which works when the server
  rendered it and throws once the browser renders it again. Literal text
  goes in braces (`{"Website"}`), and `crates/central-web/tests/inert.rs`
  scans the islands and the views they share for any such element.
- Where an island replaces the part that held the focus, the new part takes
  the focus where it begins (`islands/focus.rs`). Before, the next Tab went
  on at the page's end and skipped, for one, the recovery code. This covers:
  - a form replaced by its next step;
  - the Impressum's button replaced by the details;
  - the contact form replaced by its thanks;
  - in the account area: re-auth, the deletion steps, the export, a new
    token and its gateway, the registration switch and the chosen display
    name;
  - push switches, which are marked busy instead of disabled while they
    save.

  Found by the keyboard walk of 11.11.2026 and kept by the browser tests.
- The gateway cards' field ids came from the origin's length, so two
  equally long origins shared their labels' targets. They now come from
  the gateway's id, and a test checks the page's ids are unique.

**The app.**

- `/sw.js` keeps one cache per build (`baylee-site-<stamp>`; `cargo xtask
  site` stamps it from every asset's address): the offline page in both
  languages and the files it needs, then hashed assets as fetched. Pages
  come from the network, and only without one the offline page answers in
  the address's language. `/api` and `/site` are untouched. A new build
  waits for the visitor; `baylee-public-*` caches go.
- `pwa.js` (a module with SRI on every page, the fifth script beside
  `frontend-rewrite.md` §2.3's four) registers it through a Trusted Types
  policy of its own, `baylee-sw`, that vouches for `/sw.js` alone (the CSP
  now names `trusted-types baylee baylee-sw`). It offers a waiting version,
  warns once about unsent text before reloading, and shows "Install as an
  app" in the account area after `beforeinstallprompt`. It registers the
  worker only for someone signed in, for the installed app (`display-mode`)
  and for a device whose notifications are on (the nonce in localStorage);
  for anyone else it removes a worker left from earlier and its caches, so a
  reader gets nothing stored (owner's decision, 11 November 2026). The
  removed worker goes on answering for the page that removed it, so the page
  tells it to retire (a `RETIRE` message): the worker leaves every
  request to the network from then on, waits for what it was writing and
  takes its caches away itself; the page removes the caches too, after
  the worker's word or three seconds (12 November 2026: a fetch under way
  while the cache went had made it again until the next page). The
  removal itself waits for nothing: the previous site's worker never
  answers. While such a page stays open, a browser hands the same worker
  to a page that registers it again (signed in in another tab), retired
  and with no cache, and nothing would install it anew before the next
  build; so a page that wants the worker says so (`KEEP`), and the worker
  caches again and fills its cache if it has none.
- `/{lang}/offline` (200, not indexed) and
  `/{lang}/account/notifications`: Web Push on this device and the
  account's categories, the protocol, bits, nonce and storage names
  unchanged. The browser's push interfaces are reached through
  `js_sys::Reflect`, so no `web-sys` feature was added. Sign-in,
  registration and sign-out turn this device's push off first, as before,
  and that never waits for a service worker the browser refused.
- The islands start after the page's `load` event, so their WebAssembly
  (2.75 MB, about 600 KB with Brotli, with the messenger) never competes
  with the first paint of the text.

**Found and fixed on the way.** A new account's recovery code is shown
before Central's terms again (phase 3 had them first, so declining lost the
code). Signed in, the bar's "Your account" pushed every page sideways
between 60 and 72rem. The contacts' section headings skipped a level.
Rendering the whole messenger on every inbox read (it lost composer text
and focus, and trapped in WebAssembly) became memos that pass only
changes.

**Measured (11.11.2026, the final build, local, Lighthouse 13.5.0, behind
gzip):**

| Page | Mobile perf. | LCP (mobile) | Desktop perf. | SEO |
| --- | ---: | ---: | ---: | ---: |
| `/en/` | 95 | 2.9 s | 100 | 100 |
| `/en/download`, `/en/gateways`, `/en/faq` | 99 | 1.7–1.8 s | 100 | 100 |
| `/en/contact` | 99 | 2.0 s | 100 | 100 |
| `/de/impressum` | 99 | 2.0 s | 100 | 69 (`noindex`) |
| `/en/signin`, `/en/register` | 99 | 1.8 s | 98, 100 | 66 (`noindex`) |
| `/en/account`, `/de/account` | 98–99 | 1.8–2.0 s | 100 | 66 (`noindex`) |
| `/en/account/chat`, `/de/account/chat`, `/en/account/contacts` | 98–99 | 1.7–1.8 s | 100 | 66 (`noindex`) |

Accessibility and Best Practices are 100 everywhere. CLS is at most 0.052
and TBT 0 ms. The account pages are measured signed out.

Three changes got there from 81 for register, chat and contacts and 94 for
the overview (CLS 0.134):
- The islands start after the first frame as well as after load. The
  WebAssembly fetch then never precedes the first paint, which had put it
  on the simulated critical path.
- The account column holds the window's height from the start, so the
  footer no longer jumps when the island's content arrives.
- The messenger's page renders a lead on the server. It stays one element
  until the messenger opens, so the largest paint never waits for the
  WebAssembly.

**The old site's look (11.11.2026, owner decision of that day;
`frontend-rewrite.md` §6.1).** Every page was ported to the old React
site's design, rewritten rather than copied: the start page (status
strip, hero with the memorial logo, screenshots with their dialog,
gateways, what Baylee is, the opponents, the card numbers, the contact
form, the open-source promise), Baylee's album as the old book, the
download page with its platform cards, the gateway directory with
finding and "Run your own", the contact page with "Found something
wrong?", the reading pages with their eyebrows and the privacy notice's
contents, sign-in and register beside Baylee's cloud, and the account
frame. The old texts came along word for word where the old pages had
them. Motion was added where it does not move a box on hover
(tests/hover.rs): cards rise into view on a scroll timeline, a sheen
slides across a card under the pointer, the cloud floats.

What that cost and how it was won back:
- The islands now also wait for the page's largest paint (a
  `PerformanceObserver`, a second at most), and islands far down a page
  (the start page's form) for the reader to come within a screen of one,
  or to reach into one. The start page fetches no WebAssembly at all
  until then.
- The start page's screenshots are drawn by `home.js` as their cards come
  near (a `<noscript>` picture without script): six stills inside the
  browser's lazy-loading reach delayed a phone's painting by about 250 ms.
  Their recordings (animated AVIF) load the same way.
- The stylesheet is built without comments, blank lines and indentation
  (24.5 to 19.1 kB gzip).

**Measured (11.11.2026, the old site's look, same setup):**

| Page | Mobile perf. | LCP (mobile) | Desktop perf. | SEO |
| --- | ---: | ---: | ---: | ---: |
| `/en/` | 96–98 | 2.3–2.6 s | 100 | 100 |
| `/en/download`, `/en/gateways`, `/en/privacy`, `/en/faq` | 98–100 | 1.6–2.1 s | 100 | 100 |
| `/en/contact` | 98–99 | 2.1–2.3 s | 100 | 100 |
| `/de/impressum` | 99 | 2.0 s | 100 | 69 (`noindex`) |
| `/en/signin`, `/en/register` | 98–99 | 1.9–2.3 s | 100 | 66 (`noindex`) |
| `/en/account`, `/en/account/chat`, `/en/account/contacts` | 98 | 2.1 s | 100 | 66 (`noindex`) |

Accessibility and Best Practices are 100 on every page measured; CLS at
most 0.046 (the start page on a desktop, as the download button's faces
arrive), TBT at most 85 ms. The start page's mobile LCP sits around
Lighthouse's 2.5 s line from run to run (the painting itself, 51 kB of
AVIF, behind the HTML, the stylesheet and three faces on simulated slow
4G).

**Tests.**

- Native units: model, wire checks, base64, times, push.
- `crates/central-web/browser/e2e-site/chat.spec.ts`: a stand-in Central and a canned Worker.
  Covers hostile markup kept as text, axe and 44 px with a conversation and
  its details open, the keyboard, changed keys and 320 px.
- `crates/central-web/browser/e2e-site/pwa.spec.ts`: offline in German, the cache's contents, and
  an update served by a server of its own. The update waits, warns, then
  reloads into the new cache.
- `crates/central-web/browser/e2e-real/site-chat.spec.ts` against a real Central, PostgreSQL 18
  and the committed crypto module, desktop and phone, the service worker
  registered. Two accounts register, become contacts by handle, write both
  ways, reload without a password, compare equal safety numbers, share,
  write to and leave a group, and keep a notification switch across a
  reload; localStorage holds no message and no password. Device Web Push
  itself needs a push service and was not run.

See [pairing](../accounts/pairing.md) for the exchange with the installed client.

## 14. As built: the owner's round of

What the owner asked for after seeing the old look back, and what came of
it. Each point names where it is held.

**Look.**

- Type: Literata for titles and prose, Inter for the interface, both
  variable, with Cyrillic; Japanese, Korean and Chinese in the reader's
  system fonts ([design](../website/website-design.md#typography)).
- Links are underlined once the pointer or the keyboard is on them, and
  where one leads is shown in the window's lower left corner (`hint.js`).
- The hero: what Baylee is as badges, Wizards' Fan Content notice at its
  foot, the old site's clouds (`clouds.js`, started when the page is idle,
  not sent to phones). Sections stand closer; panels have layered shadows.
- The bar folds into the menu button up to 1080 px and unfolds from 1081
  px: six sections do not fit beside each other below that in most of the
  eleven languages. From 1081 to 1279 px the language button shows its code
  without the name. `languages.spec.ts` holds one row at 1080, 1081, 1140,
  1279 and 1280 px in every language.
- Titles: the start page's title is one sentence a line (`<nb>` in the
  words), leads balance, and compounds that begin with a figure do not
  break ([design](../website/website-design.md#typography)).

**Eleven languages.** English, German, French, Italian, Spanish, Brazilian
Portuguese, Russian, Japanese, Korean, Simplified and Traditional Chinese:
the languages Magic is printed in. English and German are written by hand,
the other nine by a machine, which every such page says. The build refuses
a language that lacks anything the English has; a test in `xtask` refuses
a language whose text is still English in 12 % of its messages or more. The legal
texts apply in German and English; Central's terms exist in those two only.

**The security page** (`/{lang}/security`, in the bar, the footer and as
four cards on the start page): signing in, keys in memory, chat encryption
and pairing as diagrams in steps, drawn by the server and moved by the
stylesheet alone. Every sentence has a row in
[its evidence table](../security/security-page.md); a second reader's ten
corrections are in. A test refuses words that promise ("secure", "safe",
"guarantee") in any language.

**The figures.** Gateways may tell Central how many players, open tables
and games they have (`GatewayPulse`), and Central publishes those counts
and its number of accounts without a credential (`PublicFigures`;
[gateway registry](../gateways/gateway-registry.md)). The site's server reads them
with the directory once a minute; the strip under the bar adds them up and
a gateway's card shows its own. A number is drawn only while a source
reports it, and nothing is kept past the minute it was read in. The
gateway's half is Baylee's (a brief is with the project's notes); until a
gateway reports, the strip shows the accounts, the cards, the stars and
the gateways online (the stars left it on 12.11.2026,
`website-recovery.md` §19).

**The Impressum** is in `frontend-rewrite.md` §10, point 2.

**The bar** no longer links Discord; the start page,
the contact section and the footer do.

**Registration** was reviewed as an attacker would use it and hardened
([registration abuse](../accounts/registration-abuse.md), "Hardened"): a challenge
costs more for a request that looks automated (never a refusal), a flood
raises the price to 64 times the base, an address's block is counted, and
the page counts its three seconds from the challenge's arrival, which had
refused people on slow connections. The page shows the proof's progress
once it takes long.

**Signing in** counts guesses at a password
([native login](../accounts/native-login.md), "Guessing a password online"): per
account, per address, per account at an address and per IPv6 /48, by the
hour and the day, on both listeners, with every address's own share of
what all callers share. A sign-in with the right password spends nothing,
and an address an account signed in from stays open to it for 30 days
while strangers are refused. The owner accepted on 11.11.2026 what that
tells someone at the same address; the privacy page says it, the security
page names what guessing still finds and who can keep whom out. Nothing
on the wire changed, so the released client and gateway are served as
before.

**The proof of work costs memory** (owner, 11.11.2026;
[registration abuse](../accounts/registration-abuse.md), "A proof that costs
memory"): Argon2id at 16 MiB in SHA-256's place, because a script solved
the SHA-256 proof about thirteen times as fast as the page and now solves
this one 1.3 times as fast, one core against one. One Rust function finds
the answer in the page's Worker and checks it in Central, through the
`argon2` crate the password stretch already used; no dependency changed.
Central answers the page's request with a new answer, `RegisterWork`,
takes no SHA-256 solution, and now computes for each registration: one of
its four workers, 16 MiB, a few milliseconds. `Register` is unchanged on
the wire, and the released client and gateway send none of this. The page
solves the proof in a Worker of its own that ends before the password's
starts, and asks a Central from before the older way, so the site is
deployed first and Central after it
([operations](../operations.md#registration)); the other order leaves an
open register page unable to register until it is reloaded. The privacy
page says what the puzzle costs, what its difficulty depends on and that
Central computes part of it again.

## 15. As built: the owner's second round of

What the owner asked for after the first round, and what came of it. Each
point names where it is held.

**The strip under the bar.** Beside what it had, it shows how many players
are connected, how many of them are in a game, the open tables and the
running games (added up from the gateways that report; the pulse got its
fourth count for this, [gateway registry](../gateways/gateway-registry.md)), and how
often the site's pages were opened. That last number is the site's own: a
deployment that names a file (`views`) counts browser navigations into it,
one number for all pages and visitors and nothing about a request
([operations](../operations.md), [security
assurance](../assurance/README.md)); without the setting nothing is
counted or shown, and the privacy notice has its section only where it is
counted. On a phone four counts stand two and two (laid out anew on
12.11.2026, `website-recovery.md` §19).

**Menus.** The download's menu and the language menu lie on a layered
shade, come in with their rows one after the other and leave as they came
(`boot.js` holds a menu open for its leaving animation; without motion it
closes at once). The download's rows name their files, and the menu's head
names the release.

**Signing in and registering** open as dialogs over the page that asked,
where script runs; the pages stay, and are where a link leads without
script or with a modifier key. The dialogs hold the pages' own islands,
taken over only when a dialog first opens, so a visitor who never opens
one loads no WebAssembly. A form in an island that is not yet taken over
does not submit (`data-hydrated`). Fields carry a glyph, and a password's
field an eye inside it (`islands/field.rs`). `dialogs.spec.ts` holds it.

**Light.** The light scheme was set anew in its two blocks: a ground the
cards rise from, bands that differ, edges that show, and every shade in
the scheme's own ink. `tests/contrast.rs` holds AA for it as for the dark.

**Baylee's album.** A page turns as paper does: the leaf is a copy of the
chapter cut into ten strips, each hinged on the one before, so it bends
while its edge lifts, throws a shade on the page below and lies flat where
it lands; going back, the earlier chapter is laid down over the one being
left. A photograph is laid on the one before it. A finger's sideways
stroke turns the chapter or the photograph. With less motion asked for,
page and photograph change at once (`home.js`, `album.css`).

**The gateway directory** has its numbers as tiles (listed, online,
players, of them in a game, open tables, running games), a search over
name and address (Ctrl or ⌘ + K), chips that say how many each would show,
a sort (as listed, name, players, open tables, version), cards or a list,
and an address that says what is shown (`?q=&show=&sort=&view=`), so a
view can be passed on. All of it is `directory.js` over the cards the
server wrote; nothing is stored.

**Movement.** Where the browser can show one state giving way to another
(view transitions): pages fade over as before, a new colour scheme spreads
from its switch, and the directory's cards glide to their places on a
chip, a sort or a change of layout. All of it only where nobody asked for
less motion, and no hover moves or resizes an element as a whole.

**Something for those who look.** Typing "baylee" outside a field lets a
cat walk across the foot of the window (`hint.js`): paw prints, hidden
from a screen reader, in nobody's way, gone after a few seconds.
