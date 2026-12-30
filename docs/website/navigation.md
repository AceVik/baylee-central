# Using the website

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for using the website. **For** website developers.

**In short.** How pages move, read and respond to keyboard input.

## Motion

Motion explains a change; it never decorates a still page. The client's
rule holds here too (Baylee `.claude/skills/game-animation`, `ambience.rs`):
a control settles in about 120 ms, which is under the 150 ms where it starts
to feel slow and over the 60 ms where it reads as a snap.

| token | value | use |
| --- | --- | --- |
| `--dur-fast` | 120 ms | hover, press, colour |
| `--dur` | 180 ms | a menu, a popover, a page's cross-fade, a dialog |
| `--dur-slow` | 320 ms | a section coming into view |
| `--ease` | `cubic-bezier(0.22, 1, 0.36, 1)` | arriving (ease-out) |
| `--ease-in` | `cubic-bezier(0.4, 0, 1, 1)` | leaving |
| `--stagger` | 45 ms | between the cards of a grid as they arrive, at most six steps |

- **Only `opacity` and `transform`** animate, and the colours of a control.
  Nothing animates layout (width, height, top, margin).
- **Hover** deepens a card's shadow and lights its edge; a button lightens.
  Nothing moves or changes size as a whole under the pointer (owner,
  11.11.2026). **Press** sinks a button into its own shade. A row of text
  does not grow.
- **Arriving**: a section rises 14 px and fades in once as it is first read
  (`useReveal`); what is on screen at load never waits. The cards of a grid
  follow each other by `--stagger`.
- **Between pages** the main column cross-fades in `--dur` through the View
  Transitions API where the browser has it; elsewhere the page simply
  changes.
- **Ambient**: the online dot breathes slowly (2.4 s); the painting drifts
  with the scroll; the hero's light and Baylee's cloud move slowly, and only
  while the hero is on screen and no dialog covers it. The hero's clouds
  (`js/clouds.js`) drift on a wind that comes in slow gusts and gather into
  their banks: cumulus, small puffs in front of them and thin streaks high
  behind, light in both colour schemes (sunlit by day, as bright under the
  blue hour's veil as the painted ones) with a soft shade of their own and a
  warm rim towards the sun. Their wisps turn over slowly in a calm sky, each
  finer layer drifting against the coarser. The pointer stirs the air they
  ride in, a small fluid on the GPU (stable fluids with vorticity
  confinement on a 112-cell-high grid, the clouds on a finer one): it drags
  the air along its path, a swift stroke more of it than a slow one and
  never faster than itself; stirred vapour thins, rises a little and is
  drawn out like smoke, and gathers again as the air forgets the stir, with
  nothing pulled back or popping in; a press sends a gust outwards. The air
  moves alike at every refresh rate: at most a hundred steps a second while
  stirred (a 120 Hz screen shows every second frame), thirty while calm,
  when the solve rests altogether. Thinner behind the words, fuller towards
  the edges, and under the veil that keeps the words readable; a still
  picture under reduced motion and where WebGL 2 renders in software, the
  painting alone without WebGL 2. The memorial's light
  is its own (limited to 20 draws a second, its GPU context given back when
  the album closes). Nothing else moves by itself.
- **One state giving way to another** (owner's second round, 11.11.2026),
  through the same View Transitions API and only where it exists: a new
  colour scheme spreads in a circle from its switch (560 ms), and the
  gateway directory's cards glide to their new places when a chip, the sort
  or the layout is pressed (360 ms; up to 48 gateways, more change at
  once); typing in the search does not wait for it. A menu comes in with its rows one after the other (260 ms) and
  leaves as it came (150 ms).
- **Baylee's album**: a page turns as paper does (920 ms): the leaf is cut
  into ten strips, each hinged on the one before, so it bends while its
  edge lifts and lies flat where it lands, with its shade on the page
  below; a photograph is laid on the one before it (460 ms). A finger's
  sideways stroke turns either.
- **For those who look**: typing "baylee" outside a field lets paw prints
  cross the foot of the window once.
- **Reduced motion** (`prefers-reduced-motion: reduce`): every transition,
  animation, drift and count-up stops, and content is shown at once
  (`base.css` §"stillness", `motion.ts`). This is WCAG 2.3.3 and the same
  promise as the client's *reduce motion*.

## Words

The words are Fluent messages, one file per language in
`crates/central-web/locales/<code>/`; the build refuses a language
that lacks a message, a variable, a tag or a plural form the English has.
English and German are written by hand; French, Italian, Spanish, Brazilian
Portuguese, Russian, Japanese, Korean and both Chinese scripts are machine
translations: every such page says so in its footer, and a legal page adds
that the German and the English text apply where its translation differs.
The reader is *du* in German. A button says what it does, as a verb ("Create token",
"Revoke"), and a question asks in the words of the button that answers it.
An error says what happened and what to do next; it never blames, and it
never shows a server's diagnostic.

### Words for a search

A search for a rules engine led to the guide about the stack, not to the
start page. Two pages used the same words for
themselves, and every page linked the guide with exactly those words. So
every page has one job:

- **The start page is the answer to "a free rules engine and fan client for
  Magic: The Gathering"**: its title, its `h1`, its description, its
  structured data (whose `url` is the start page wherever the block
  stands) and the words of every link home from running text and from the
  footer say so.
- **Every other page has a narrower subject** and says only that in its
  title and its headings: the stack, layers and combat; Commander on a PC;
  playing against the computer; the deck builder; Linux; the cards set by
  set. None of them calls itself the rules engine, and no link gives that
  phrase to one of them.
- **Baylee is the product's only name.** "Magic: The Gathering" and "MTG"
  say what it is for: at most once in a title and twice in a description,
  never first in a title or a heading, and beside "fan" or "unofficial" on
  the start page. A subpage goes without them where it can. "Arena" stands
  in no title, description, heading or file name.
- **The Highlander the site describes is European Highlander**, the one the
  game plays in ranked duels, at tables and in the deck builder: at least
  100 cards, no sideboard, no points list, Vintage's pool with the bans of
  the format's council. Its guide links the council's rules page once
  (`guide::HIGHLANDER_COUNCIL`) and says that Baylee has no connection to
  the council.
- A page whose words change gets its day in `changed()`
  (`central-web-server/src/generated.rs`), which the sitemap gives as
  `lastmod`.

Held by `crates/central-web/tests/search.rs`, in every language: who owns
the phrase, where its links lead, titles and descriptions unique and short
enough for a result, the marks' limits, the game's structured data, the
Highlander format's name and its one link to the council.

## Accessibility

WCAG 2.1 AA, mobile first:

- Landmarks (`header`, `nav`, `main`, `footer`), one `h1` per page, a skip
  link to `#main`, `document.title` per page. A page's title says its own
  name and then the site's ("Contact – Baylee") unless its own already
  names Baylee (`shell::titled`); the preview a link gets elsewhere keeps
  the bare title, since `og:site_name` names the site. The footer is one
  navigation landmark: its three columns are lists named by their heading
  (`ul[aria-labelledby]`), not three regions more on every page. A named
  region's name is its own on the page (the account's "Play" card met the
  footer's "Play" column once).
- Every control works by keyboard, in reading order, with a visible focus
  ring (`--focus`, 3 px, offset 3 px). Menus close with Escape and return
  focus to their button, and close when focus or a tap goes elsewhere.
- Focus never falls to the page: when the element that had it goes away (a
  button that did its job, a list read again) a page moves it to the words
  that say what happened or to the next row, and the app frame catches the
  rest at the main content.
- Windows' high contrast (`forced-colors`) keeps a focus ring in every
  field and outlines the current page and a pressed choice.
- The root size follows the browser's own text setting (16 to 20 px at
  its usual size), and the page keeps clear of a phone's notch
  (`safe-area-inset`).
- Touch targets are at least 44 × 44 px.
- An asynchronous result is announced (`aria-live` / `<output>`), and a list
  that loads says it is busy (`aria-busy`).
- Text scales to 200 % without loss; nothing is wider than 320 px forces.

## Areas

| area | paths | frame |
| --- | --- | --- |
| Public | `/`, `/download`, `/cards`, `/gateways`, `/ranked`, `/contact`, `/donate`, legal pages | the bar, sections, the footer |
| Account | `/account`, `/account/chat`, `/account/contacts`, `/account/security`, `/account/gateways` | the app frame; the messenger on chat and contacts |
| Administration | `/admin` (the overview), `/admin/feedback`, `/admin/feedback/<id>`, `/admin/users`, `/admin/users/<id>`, `/admin/gateways`, `/admin/audit`, `/admin/legacy`, `/admin/ai` | the app frame, loaded only for an administrator |
| Sign-in | `/signin`, `/register`, `/reset` | a dialog over the page that asked; at its own address, over the start page |

The account area and the administration are loaded lazily and only after a
sign-in; a visitor's first page fetches neither.

An address the site had and took away for good answers 410, in every
language, with a page that says so and leads to the start page
(`Page::REMOVED`, `Page::Gone`). `/challenges` is one since 18.11.2026:
Daily and Weekly tasks, the Tower, their rankings and the consent to be
listed in them are shown by the game client, and the website shows none of
it. The boards of ranked play are another matter: they are public without
consent (the privacy notice's ranked part), and since 28.11.2026 the
website shows them at `/ranked` ([below](pages.md#the-leaderboards)). A page whose content lives on elsewhere on the site is a permanent
redirect instead (`/cards` to `/#cards`).

The three forms (signing in, registering, a new password with a reset code)
are dialogs, never pages of their own. Every page outside the account area
carries them closed; a link to one opens it and puts the form's address in
the bar, closing it goes that step back, and Back closes it. Entered
directly (or reached from a reset mail, whose code rides in the fragment),
the address shows the start page with the dialog open, and closing it
leaves for the start page. Without script the address shows the start page
under a line that says the form needs script. The addresses stay out of the
index and the sitemap. Leaving a form for good (signed in, declined) takes
its entry's place in the history, so Back does not open it again.

A form can be followed by a step in the same dialog: the recovery code of a
new account (or of a reset), and Central's terms where the current version
is not accepted yet. A step is the dialog's whole matter (`.step`): the
dialog widens to 46rem, its own heading and line make way for the step's,
which is centred, and the step ends in `.step-actions`, the one way on as
wide as the step with its glyph, or two answers of equal width.

- **The code step** says first that the account exists and names it, the
  username in the title's ink and its tag in gold (`.who`). The code stands
  in a dashed gold frame and breaks at its hyphens into lines of equal
  length. The ways to keep it (`.keep-ways`, `islands/keep.rs`) are tiles
  of one size, each a glyph over its words: two in a row on a phone, all in
  one row from 600 px. Mailing it to oneself is the last of them and no more
  than a `mailto:` the person's own mail program opens; its warning (the
  code then lies in a mailbox) unfolds under the row when the tile is
  pressed or an address is typed (`.unfold`: it opens downward and fades
  in, stands at once under reduced motion, and is not there for a reader or
  the keyboard while shut), and the line under the tiles says that the mail
  program was asked.
- **The terms step** shows the text in a box that scrolls, with a line
  under it that fills as the reader goes down and turns to `--ok` at the
  end. Accepting waits for the end of the text, as it does in the game
  client: until then the button is `aria-disabled` (it keeps its place in
  the tab order and its sentence, `aria-describedby`), and a press makes
  that sentence speak up instead. A text that fits its box without
  scrolling counts as read. Declining is the quiet button of the two.

### The donation page

`/donate` asks for help with what Baylee costs each month, and it is the
one page that does. Baylee's `baylee:docs/legal.md` ("Donations") binds every
word of it: a donation buys nothing, no donor is named, Wizards is not put
beside a request for money, and the page says that a donation is a gift to
a private person and not tax-deductible.

- **The goal** (`.goal-card`) is the amount in the title face, what the
  recurring donations of the three platforms add up to against it, and the
  bar (`.give-meter`). The bar is a drawing, since the policy allows no
  inline width: an SVG stretched over the track with one rectangle for
  each platform (`.give-part-github`, `-liberapay`, `-kofi`), its width
  the platform's share of the goal, or of the sum once the sum is past the
  goal. The three parts have fixed colours of their own, the same in both
  schemes, because the schemes' accents fall together in the light one.
  Under the bar a legend names each platform with its colour and its
  amount (`.give-split`), then one line counts the supporters. Only what
  a platform said is drawn: a platform without a figure has no part and is
  named in a line as not counted yet, without any figure the bar is left
  out and a line says so, and where nobody gives yet the line invites the
  first instead of counting nobody. Every figure comes from Baylee Central
  (`PublicFunding`, read with the directory each minute; `docs/operations.md`
  §"Donations"); the site asks no platform itself. "Not counted yet" means
  that Central has no figure for that platform: it is not configured there
  (GitHub Sponsors without its token, Ko-fi without its webhook or with
  `kofi.record` still `false`), it has not answered since Central started,
  or GitHub's monthly figure waits for the first dollar rate. A platform
  that is counted and has no supporters is a part of nought with its
  amount in the legend, not a platform "not counted".
- **What was given once** (`.give-once`) is a figure of its own under the
  month's, never a part of the bar: the sum in euros, since when it is
  counted, how many donations it holds, and a line saying that other
  currencies were converted at the rate of the day they came. It is shown
  only when the sum is known: when Central collects GitHub Sponsors or
  records Ko-fi's payments; with Liberapay alone, which publishes no
  single donations, there is none.
- **What a month costs** stands beside the goal, each amount a thinner bar
  against the goal (`.cost-bar`, the browser's `<progress>`). The goal
  card's button leads down to the three places.
- **The three places** (`.way`) are cards of one build: the platform's
  name with a sign, one line on what kind of giving it is, its address as a
  QR code, the address as text, and the button. The code stands on a white
  tile in both schemes (a camera wants dark on light) and is a file made by
  Baylee's `cargo tools site qr`, not drawn by script; below 30rem it is
  left out, since a phone does not photograph its own screen. Every link
  to a platform opens a new tab with `noopener noreferrer`.
- **A donation button's light.** A button that leads to giving (`.give`,
  and the bar's `.nav-give`) has the shape, size and place of its
  neighbours and catches the eye by light alone: every six seconds a sheen
  crosses it and its heart glows. Nothing moves or changes size, and under
  reduced motion the button is still.
- **Where it is linked.** The bar's last entry before the account's, a
  heart before its word in a soft frame (the frame replaces the bar's
  underline); the footer's project column; and one card on the start page
  after the open-source section (`.give-band-card`): a heart, a sentence,
  the amount and the button. The site asks nowhere else.
- **`/funding.json`** says the same to a program, the game client first:
  the goal in euro cents, what is covered, the percentage and the number
  of supporters where a platform answered, which platforms the figure
  counts and each one's monthly amount (`platforms`), what was given once
  (`once`: sum, count, since when) where it is known, the page's address
  and the three places. It names nobody.

### Going from page to page

Every page is a complete document at its own address, and that is what a
first visit, a search engine and a browser without script get. Between
pages of the public site `js/nav.js` fetches the next page (the same
request a navigation makes) and puts its part of the document in place of
the one on screen: the title, the head's words about that page, and the
body. The fonts, the scripts and the WebAssembly stay, the
bar does not blink, and Back and Forward bring a page back where it stood.
Every page has the styles of `site.css`, and most one sheet of their own
(`Page::sheet`, `style/bundles.txt`): the next page's is loaded before the
page is shown, and the last page's leaves with it. A page never loads rules
only another one draws with, and what a script may show on any page (the
update offer) is in the shared one (`tests/sheets.rs`); before 24.12.2026
all of them were one file, 490 kB in front of every first paint.
A link is fetched a moment before its press (the pointer over it, the
keyboard on it, a finger down), not at all where the device asks to save
data; a page that still takes longer than a blink shows a line running
under the bar. After a swap the keyboard is on `<main>` and a status line
says the page's title.

The document is loaded anew, exactly as before, when the link leaves the
language, enters or leaves the account area, when an island on screen was
taken over (its state ends with its document), and when the response is
not a page of the build on screen, not HTML, or failed. Structured data is
not carried over: it is for readers of the server's document.

The scripts of a page follow one contract: `baylee:leave` goes out before a
page is taken away (stop loops, let go of what hangs on the document),
`baylee:page` once the next one stands (start over on its nodes). A script
that binds only to a page's own nodes needs the second alone. A page with
something typed answers `baylee:leaving`, which goes out before a link or Back
is followed, by preventing it: the next page is then loaded as a document, and
the browser's own question about unsaved changes comes first.

What makes this safe (`docs/assurance/README.md`, the three passes): the
response is parsed into a document that runs nothing, and its nodes are
put in place as nodes; a script that came with it does not run, a page's
own scripts are made here from their address and integrity value, and the
address must be one of the site's hashed scripts (`/assets/<name>.js`).
The Content Security Policy holds for what is put in place as for any
page: no inline script, no inline handler, no foreign origin. Trusted
Types allow one more policy for this, `baylee-nav`, which passes a string
to the parser for that one use and vouches for no other script address.
What the strip counts is a visit (`central-web-server`, `views.rs`): a document sent to a
navigation that did not start on one of the site's own pages and is not a reload. Going from page to page is never counted again, whether the page is put in place here or loads a document (another language, the account area).
