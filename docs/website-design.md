# Website design guidelines

*Status, 12.11.2026: the React app these rules were written for was removed from `web/`. The paths marked as removed below are gone.*

*30.10.2026.* How baylee.app looks, moves and is put together: the public
pages, the account area and the administration. It binds every change under
`crates/central-web/`. The words were in the old `web/README.md` §"The words" (removed 12.11.2026); the security rules of
the pages are in [web accounts](web-accounts.md). Where this document and a
stylesheet disagree, the stylesheet is wrong.

## The mood

Baylee in sunlight by day, the blue hour by night.

- **Light scheme: sunlight.** Warm ivory ground, garden teal for structure,
  soft gold for the one thing to do. The owner-approved painting of Baylee
  among clouds, birds and blossoms leads the start page; nothing competes
  with it.
- **Dark scheme: the blue hour.** The client's lobby key (Baylee
  `docs/client-lobby.md`): a deep twilight blue ground, cool cornflower for
  information, and the same warm gold as the last light on the horizon for
  the one thing to do.
- **Calm.** One accent per view. Few borders, generous space, no badge or
  glow that does not answer a question.
- **Symmetric.** Page heads, section heads and dialogs are centred. Columns
  are equal, gutters are equal, a grid of cards fills its rows evenly. On a
  wide screen, content stands in the middle and never hugs a corner.

## Principles

1. **Read at a glance.** A visitor answers "what is this, what state is it
   in, what can I do" without hunting. State is shown in form *and* in
   words: a dot and "online", a pill and "revoked", never colour alone.
2. **One primary action per view.** It is the gold button. Everything else
   is a ghost button, a link or a quiet icon button.
3. **Feel fast.** Every pointer, key or touch gets an answer within a frame;
   transitions take 120–200 ms. Anything slower than 400 ms is a loading
   state, and it says so.
4. **Honest.** A button that is live succeeds. A list that failed says it
   failed and offers to try again; it never shows an empty list instead. A
   secret is shown once, in its own box, with what to do with it.
5. **Nothing from elsewhere.** No font, script, tracker or picture from
   another host, except the ones the CSP names (`web/scripts/csp.ts`, removed 12.11.2026).

## Colour

Every colour is a custom property in `web/src/styles/tokens.css` (removed 12.11.2026), defined
for the dark scheme in `:root`, for the light scheme under
`prefers-color-scheme: light` and again under `[data-theme="light"]`. The
header's colour switch went from the device's scheme to light, dark and back
(`src/theme.ts`); on the server-rendered site (`crates/central-web/js/boot.js`)
one press shows the scheme that is not on screen, and a choice the device
would make anyway is not kept, so the page follows the device again (owner,
12.11.2026: the first press on a light device had changed nothing). The
browser keeps the choice like the language (the
privacy notice's "language and display"), `public/boot.js` applies it before
the first paint, and `?theme=` overrides it for one visit. Colours that are the same in both schemes
are tokens too (the avatars' tints; the donation page's heart, its three platforms' parts of the
goal's bar and the white under a QR code). No other file names a raw colour, except
the artwork's own: the memorial's parchment (`memorial-book.css`,
`remembrance.css`) and the painted light over the world (`hero.css`,
`world.css`).

Tokens are named for what they mean, not for how they look:

| token | meaning | dark (blue hour) | light (sunlight) |
| --- | --- | --- | --- |
| `--bg` | the page ground | `#0f1b2d` | `#ebe6d6` |
| `--bg-alt` | every other section's ground | `#13223a` | `#dce6e0` |
| `--panel-solid` | a panel, card or field ground | `#172741` | `#fffffd` |
| `--panel` | the same, translucent over the painting | `rgba(23 39 65 / 0.94)` | `rgba(255 255 253 / 0.98)` |
| `--panel-2` | a raised or hovered surface inside a panel | `#1f3253` | `#e2e8dc` |
| `--ink` | body text | `#eef1f8` | `#14282d` |
| `--ink-soft` | secondary text | `#cdd6ea` | `#2e464a` |
| `--ink-faint` | captions, labels, meta | `#a3b3d1` | `#465d60` |
| `--title` | headings | `#fff7e4` | `#0e3037` |
| `--gold` | the primary action, the selected choice | `#e3c07e` | `#1b5562` |
| `--gold-ink` | text on `--gold` | `#1a1306` | `#fffaf0` |
| `--violet` | information: eyebrows, links in lists, the info accent | `#aebfff` | `#2a626d` |
| `--link` | a link in prose | `#ebcd8f` | `#6b4712` |
| `--focus` | the focus ring | `#ffe7a6` | `#1b5562` |
| `--ok`, `--warn`, `--bad`, `--off` | states: fine, attention, failure or danger, inactive | | |
| `--edge`, `--edge-soft` | a border that matters, a border that only separates | | |
| `--chart-reports`, `--chart-crashes` | the two series of the feedback section's 30-day chart, nowhere else | `#6f8ae8`, `#e0665a` | `#1b7fae`, `#b8402f` |

Rules:

- **Contrast**, WCAG 2.1 AA: text 4.5:1 on every surface it is drawn on,
  large text (≥ 1.2rem bold, ≥ 1.5rem) 3:1, borders that carry meaning and
  the focus ring 3:1. `web/test/styles/contrast.test.ts` (removed 12.11.2026) measures the token
  file in both schemes and fails a pair that drops below.
- **State colours are not the accent.** `--ok`, `--warn` and `--bad` never
  stand in for the gold, and the gold never says "fine".
- **Danger** (revoke, lock, delete) is a ghost button whose text and border
  turn `--bad` on hover, and always asks a second time in a dialog.
- **Card pictures** are never filtered, faded, blended or tinted (Baylee's
  `docs/legal.md` §3; `test/styles/rules.test.ts`).

## Typography

| role | family | where |
| --- | --- | --- |
| Display and prose | Literata (serif, variable, italic) | headings, paragraphs, the memorial |
| Interface | Inter (sans, variable) | buttons, navigation, labels, tables, pills, forms |
| Codes | the system monospace | addresses, versions, tokens, keys, recovery codes |

Both fonts are SIL OFL 1.1 and served from this site
(`crates/central-web/assets/fonts/`, each beside its licence text; the
Latin, extended Latin and Cyrillic subsets of `@fontsource-variable` 5.3.0,
chosen by `unicode-range`, so a page loads only the scripts it shows).
Since 24.12.2026 the files hold the weights 400 to 900 alone, and of the
OpenType features those a page uses: no text here is lighter, and the light
half was a quarter of every file in front of the first paint. Made with
fontTools 4.69.1, per file:
`fonttools varLib.instancer IN wght=400:`, then `pyftsubset --unicodes='*'
--layout-features=kern,mark,mkmk,ccmp,locl,liga,calt,rvrn,tnum,pnum
--name-IDs='*' --flavor=woff2`. The letters from 400 up are the same.
Japanese, Korean and Chinese are drawn with the reader's own system fonts
(`:root:lang(…)` in `base.css` names them per language): a web font for
them weighs megabytes, and the system's is the one its readers know. A
weight a font lacks is not synthesised.

The scale (`--text-*`, rem at a root of 16–20 px by viewport):

| token | size | use |
| --- | --- | --- |
| `--text-xs` | 0.78rem | eyebrows (uppercase, tracked 0.16em), pills |
| `--text-sm` | 0.9rem | captions, meta, table cells |
| `--text-md` | 1rem | body, buttons, fields |
| `--text-lg` | 1.12–1.32rem | card titles (`h3`) |
| `--text-xl` | 1.7–2.6rem | section titles (`h2`) |
| `--text-2xl` | 1.6–4rem | page titles (`h1`; the low end is a 320 px phone, where a long German title still stands whole) |

- Nothing smaller than 12 px on any screen.
- Prose uses old-style figures (`onum`); tables, counters, dates and times
  use tabular lining figures (`.num`, `font-variant-numeric: tabular-nums
  lining-nums`), so columns of numbers line up.
- Headings and leads balance (`text-wrap: balance`), paragraphs avoid
  orphans (`text-wrap: pretty`). A line of prose stays under 70 characters
  (`--prose`). A heading breaks inside a word only when the word alone is
  wider than the screen (`overflow-wrap: break-word`).
- What belongs together stays together: the words mark it (`<nb>…</nb>` in
  a message becomes `.keep`, one unbreakable piece, as each sentence of the
  start page's title is), and a compound that begins with a figure is
  written with non-breaking hyphens (`64‑Bit`, `4‑Spieler‑Runde`).
- A name a person chose (a display name, a gateway's name) is drawn in
  `<bdi>`, never translated (`translate="no"` on handles), and cut with an
  ellipsis rather than wrapped in tight places.

## Space and layout

- **One step is 4 px.** The scale is `--space-1` (4 px) to `--space-12`
  (96 px): 4, 8, 12, 16, 24, 32, 40, 48, 64, 80, 96. Padding, gaps and
  margins take a step from it.
- **Widths.** `--prose` 46rem for reading, `--wrap` 72rem for a page,
  `--wrap-app` 80rem for the account area and the administration.
  `--gutter` 16 px at the screen's edge on a phone.
- **Breakpoints.** Three, no others: 600 px (phone to tablet), 860 px
  (one column to two, the bar to its menu) and 1100 px (the app's side
  navigation to a top row).
- **Grids** use `repeat(auto-fill, minmax(…, 1fr))`, so every column of a
  row is as wide as the others; a lone last card sits in the middle
  (`.grid-centred`). The gateways' cards (`.gateways`) are one, two or
  three in a row by the breakpoints, on a grid with twice as many columns,
  so a last row that is not full stands in the middle too; the cards of a
  row share their lines (subgrid), so their figures and buttons stand
  level.
- **Sections** alternate `--bg` and `--bg-alt`, each with an eyebrow, a
  centred title and an optional lead.
- **No sideways scroll** at 320 px. Wide tables scroll inside their own box.

## Shape and depth

- Radii: `--radius-sm` 8 px (fields, codes), `--radius-md` 12 px (pills,
  small panels), `--radius` 18 px (cards, panels, dialogs), and pills for
  buttons.
- Depth: `--shadow` for a resting panel, `--shadow-lift` for one under the
  pointer (a deeper shade, the panel itself stays where it is),
  `--shadow-menu` for what floats over the page (a menu, a dialog's card):
  a sheen at its top edge, a hairline, and four shades from close to far,
  the farthest in the accent's colour. In the light scheme every shade is
  the scheme's own ink. Glass (`.glass`) only where a panel stands over the
  painting.

## Components

Each lives in one stylesheet named after it and one component under
`web/src/components/` (removed 12.11.2026) when it has behaviour.

- **Buttons** (`buttons.css`): `.button` gold, primary, one per view (one
  exception: a list whose rows each offer the same step gives that step
  the gold in every row: the gateways awaiting approval, and the gateway
  directory's "Open in Baylee");
  `.button-ghost` for every other action; `.button-danger` (ghost that
  turns `--bad`) for revoke, lock and delete; `.round-btn` for an icon
  alone, always with a hidden label; `.chip-btn` for a filter or a choice
  among few. 44 px high at least, on every screen. A button whose action
  takes a moment stays focusable while it works (`BusyButton`:
  `aria-disabled` and a spinner, never `disabled`), and a row's buttons are
  described by the row's name.
- **Fields** (`forms.css`): label above, hint below (or behind the field's
  question mark, see "What a field is for"), error below the hint in
  `--bad` with an icon and the words; `aria-describedby` ties both to the
  field, and `aria-invalid` marks it while the problem stands. A field's
  border is 3:1. A password field (`PasswordInput`) has a button that shows
  what was typed (pressed state, spellcheck off) and says when Caps Lock is
  on.
- **Facts** (`.kv`): label and value side by side, the labels one column as
  wide as the longest, no rule under each; one column on a phone.
- **Copying** (`app/Copy.tsx`): a value someone pastes elsewhere (an
  address, a sign-in name, an id) has a quiet round copy button beside it,
  named in words; it shows a check for a moment and the live words say it,
  also the second time. An address (`Address`) breaks after `//` and before
  a dot, never inside a name, and is never cut with an ellipsis: its end (a
  port) is often what tells two apart.
- **Figures** (`.admin-figures`, `islands/admin/parts.rs`): what a page of
  the administration counts, as a strip at its top. One figure is a card: a
  glyph in a soft square beside what is counted as an eyebrow, the value
  large in tabular figures under them, one line under it, and where a whole
  is known a bar that repeats the value for the eye only (`aria-hidden`). A
  figure that asks for attention is in the state colour and says so in its
  words, nowhere a badge without them. The cards of a strip are as high as
  the highest, and every row is filled to its end: one abreast on a phone,
  two from 30rem, three or four where the page is wide and they come in
  threes or fours; one left over takes its row whole. The administration's
  first view draws them as tiles (`.admin-tiles`): each has the way to its
  work at its foot, and the whole card leads there (the link reaches over
  it; under the pointer the card's edge warms and the arrow steps ahead).
  The way's words are never cut: a long one takes a second line, and every
  foot keeps the room of two, so the rule above the feet stays one line.
  Every tile stands from the first paint: a value still read is a block
  that breathes in its place, and one Central did not give is a dash with
  the words that say so, so nothing moves when an answer comes. A button
  beside the page's lead reads them again without emptying the strip, and
  its glyph turns while it does. A part of a page of the administration is
  headed the same way (`.admin-head`): its glyph in the soft square, then
  its title.
- **What a field is for** (`.field-tip`, `islands/field.rs` `help`): in the
  administration and wherever a form would otherwise carry a line of small
  print under each field, that line is behind a question mark at the
  field's end (before the field's own tool where it has one), beside a
  legend, a switch's label or a card's heading. It is the site's `.tip`: a
  button that opens the words in a popover under it, on a click, on the
  keyboard, and under a resting pointer where the browser has interest
  invokers; Escape and a tap elsewhere close it. The words stay the field's
  description (`aria-describedby`), so a reader hears them with the field
  without opening anything. What must be read without asking stays in
  sight (`field::spelled`): a live line (the stored key's state), an error,
  the hints of the form a person reaches in trouble (a login to reset), and
  why a password is asked for once more in the middle of a change.
- **Rows of fields** (`.admin-pair`, `.admin-trio`, `.ai-numbers`,
  `.fb-fields`): fields side by side are equally wide and fill their row to
  its end: one to a row on a phone, two from 40rem, three where the page is
  wide and they come in threes; one left over takes its row whole. They
  stand on their row's floor, so a label of two lines moves no field. The
  reports' filter counts by the room of its own panel (a container query),
  not the window's: four abreast only from 60rem, where a choice such as a
  long sort still shows its whole words; beside the sidebar it is two.
- **Number fields** (`.num-field`, `islands/number.rs`): a limit an
  administrator sets is a text field with a button that opens the list of
  the powers of two in its range (a combobox with a list box: the pointer,
  the arrow keys, Home, End, Enter and Escape). Typing narrows the list to
  what starts with the digits typed and is never refused while typing; the
  range stands at the end of the label's line and turns to the fault colour
  while the number is outside it. The standing number is ticked in the
  list, in a column of its own, so the notes beside the numbers stand in one
  line whichever is ticked. Every power of two between the ends names its
  exponent, `1` and `2` too (`2⁰`, `2¹`), so no row's note stands empty
  beside its neighbours'. The arrows start beside the standing number when
  the list does
  not have it. One look for every page, so that a limit is set the same way
  wherever it stands.
- **Choices** (`.choice-field`, `islands/choice.rs`): one of a few named
  things is chosen from the same list under a field that looks as a
  number's does, each choice with its glyph (an AI player's kind wears the
  mark it has beside the player's name), the chosen one's glyph at the
  field's start. A combobox that only selects: a click or Enter opens it,
  the arrows, Home and End walk it, a letter goes to the next choice that
  begins with it, Escape leaves what stood.
- **The calendar** (`.dp-popover`, `islands/ui/datepicker.rs`): a date is
  typed as the language writes it or chosen from a calendar under the
  field. The calendar keeps its size whatever it shows: a month is always
  six weeks (the neighbours' days stepped back), and the months' and the
  years' grids take the days' room, so nothing under the pointer moves. A
  birth date is chosen year first and has no "today"; any other day (the
  reports' filters) opens at today's month. On a phone it is as wide as its
  field.
- **Switches**: a box that turns a whole page or a tier on or off is drawn
  as a switch in the administration (`.admin-switch`), and so is the
  profile's public player profile (`.profile-public-row`, on a full
  target); it stays a checkbox for the keyboard and for a reader.
- **Empty lists** (`.admin-empty`, `parts::empty`): a list with nothing in
  it says so in its place, a glyph over the words, as a status; the
  reports' list too, whose count line is then quiet. A password that a
  decision needs (the reported pictures) is asked for only while there is
  something to decide.
- **Movement in the administration**: a list, a calendar and a hint come
  down under their field once (`drop-in`); a caret turns; a switch's knob
  slides; from page to page the navigation holds still and only the page
  beside it gives way. Nothing is pushed aside and nothing grows under the
  pointer, and where less motion is asked for, none of it runs.
- **Finding** (`data-find`): a page with a list long enough to search has one
  search field, which Ctrl+K (Cmd+K on a Mac) reaches from anywhere on the
  page (`aria-keyshortcuts`); Escape empties it. A search that asks Central
  follows the field after a short pause, the newest answer winning, and
  stands in the address (`?q=`).
- **Panels and cards** (`.glass`, `.card`): 18 px radius, one soft border,
  `--shadow`. A card that is a link deepens its shade under the pointer.
- **Pills** (`.pill`): a state in words, coloured by the state token,
  `--text-xs`, never alone without the word.
- **The AI badge** (`.ai-badge`, `islands/ui/ai_badge.rs`): beside every
  name of an account Central marks as an AI player ([AI
  players](ai-players.md) §6), on the public profile, on the leaderboards,
  in a mention's preview and in the administration: an info pill with the kind's mark (a house AI
  and an unknown kind the bot, a language model the sparkles, the trained
  AI the chip) and the administrator's label, cut with an ellipsis rather
  than wrapped. The kind is its pointer tip, and a screen reader hears
  "AI player, <kind>:" before the label.
- **Awards** (`awards.css`, `islands/ui/awards.rs`): what a player has
  earned, drawn once for every place that shows it: the account's overview,
  the public player page and, shortened, the chat's preview of a person. No
  page orders awards itself: the order comes with Central's answer
  ([awards](web-accounts.md#awards)). A tile is the symbol over its name,
  the metal's word and the count beside the next step's, with a thin line
  for the way there; it has no frame of its own. Six stand abreast on a wide
  page, three on a narrower one, two on a phone, by the width of the card
  and not of the window. What is still ahead stands last in its section,
  its symbol paler and without a line; its words keep their contrast. The
  sections are Ranked, Challenges, Tower, Advent and Community, each headed
  with how much of it is held.
  A tile is a button: what it counts, how it is earned and the next step
  come in a popover under a resting pointer, the keyboard's focus or a tap
  (`field::explained`, which a field's question mark shares), and what it
  counts is the button's description for a reader. The head of the overview
  and of the player page holds the four figures (the highest rank is the
  highest ever, a deck's not counted) and, under **This season**, the places
  in the running season, whose best is the ring around the picture; the
  Ranked section holds only what stays after a season. The account's profile
  page has the form alone and a link to the overview.
- **Ranked games** (`games.css`, `islands/ui/games.rs`): the last card of the
  public player page, because it is the one that grows. A game is one row:
  the result as a pill in words, the opponent over format and season, the
  day, and the Elo change over the Elo after it. By the width of the card the
  row becomes two lines: opponent and Elo, then result and day. An opponent
  Central does not name reads "A player", in italics and without a link, and
  only then a line under the title says why. "Show more" puts the next page
  below and moves the focus to its first game; a page that failed keeps the
  games shown, says so and offers to try again.
- **Tables** (`tables.css`): for administration only. Header row in the
  interface face, tabular figures, row hover, the first column the thing's
  name (in the heading's ink, underlined under the pointer), the last column
  its actions. A table stands in its own scroll box (`TableBox`), which the
  keyboard reaches and a screen reader names; on a phone each row stays one
  line and the box scrolls. (A list of cards on a phone was the first plan;
  restyling table rows drops their table semantics in Safari, so it waits
  for explicit roles.)
- **The app frame** (`app.css`): the account area and the administration
  share one shell: a side navigation on the left at 1100 px and wider, a
  row of tabs above the content below it, one line that scrolls sideways
  with the current tab in sight. The current item is marked with
  `aria-current="page"` and the gold rule. Its head is start-aligned, beside
  the navigation, unlike the centred page heads of the public pages.
  The account's navigation is in two groups, the account (overview,
  profile, security, privacy and data, notifications) and playing (chat,
  which holds the contacts, and gateways and tokens); the group names show
  beside the side navigation and not above the row of tabs. No page outside
  the administration links to it. A page of the administration holds two
  sets of rubrics, the administration's (the way back to the account, then
  its pages by what they are for: the administration, people, services,
  feedback) and the account's, and the style sheet shows one: the
  administration's to an administrator (`html[data-admin]`, which the
  island sets once Central said so and `boot.js` remembers, so that the
  next page is drawn right at once), the account's to anyone else and
  wherever the page refuses the visitor. Moving between its pages keeps the
  document (`nav.ts`), as everywhere in the area.
- **The account's overview** (`.me`, `.play-card`, `.tiles`): who is
  signed in first (own picture or the name's first letter, display name
  with its tag, the sign-in name, when the session ends), then what needs
  attention, then for an administrator the administration's pages, then
  the game (the start page's download button for the reader's machine and
  the gateway list), then every part of the area as a tile that is one
  link: its sign over its name and one line on what is there, the sign
  beside the words on a phone.
- **The header's sections** (`.nav` in `header.css`): bold and a little
  smaller than the text (0.9rem, weight 700; owner, 24.12.2026), in one line
  at every width that shows them, in every language. On a phone they stand
  in the menu at the text's size, each 48 px high.
- **The header's account link** (`.nav-account`, `boot.js`): signed out
  it says "Sign in"; signed in it shows the own picture, the display name
  and the tag where a page noted them (`docs/web-accounts.md`), otherwise
  "Your account". The name is cut with an ellipsis before the bar breaks,
  the tag never; a screen reader hears "Your account:" before the name.
- **The strip** (`.strip` in `header.css`, `site/strip.rs`): Baylee in
  numbers under the bar, in five groups (owner, 02.12.2026: compact,
  nothing left out, "Konten: (Mensch) n (KI) m Summe"): the gateways
  online of all that are listed; the people online and in a game, as the
  gateways count them, and the AIs online at Central (looking for a ranked
  match or playing one; 04.12.2026, so that the two add up to who is
  online); the running games and open tables; the human accounts, the
  AI accounts and their sum (Σ); and the visits. A group is a cell: a
  short label over its figures, each figure a glyph and a value whose name
  a screen reader hears and the pointer shows; a live dot marks a group
  where something is going on. A number nobody reported is no figure, and
  a group without one is no cell. A phone shows the gateways, the players
  and the games in one line, and the accounts and visits beside the
  gateways' numbers on the start page and in the directory (`.strip-rest`);
  from 600 px all share one line, sized to their figures, with a hairline between neighbours and before the sum,
  and from 1100 px a cell is one line, label, then figures. The cards'
  numbers are not here; they have their section.
- **Dialogs** (`components/Modal.tsx`): the native `<dialog>`, centred,
  focus inside, Escape and the close button close it, focus returns to the
  opener (or to the main content when the opener is gone). A dialog the
  browser closes by itself while its owner keeps it (a secret shown once)
  opens again. A dangerous change names the thing it acts on and asks for the
  change in words on its button ("Revoke token"), never "OK".
- **The secret box** (`.secret`): a token, key or code shown once. Mono,
  selectable, a copy button, the warning "shown only now" above it, and the
  dialog does not close on a click outside until the person says they kept
  it. A secret is never put in a URL, the page's storage or a log.
- **States of a list**: loading is a skeleton of the list's shape
  (`.skeleton`) under `aria-busy`, empty is a sentence and the next step,
  failure is the reason and "Try again" (`Failed`). The three never look
  alike. A list says how many it shows; "More" focuses the first new row and
  takes no second press while it loads.
- **Live words** (`<output>` or `role="status"`): what an action did ("Address
  copied", "Token revoked") is said in a live region next to it.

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

### Words for a search (24.12.2026)

A search for a rules engine led to the guide about the stack, not to the
start page (owner, 24.12.2026). Two pages used the same words for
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
website shows them at `/ranked` ([below](#the-leaderboards)). A page whose content lives on elsewhere on the site is a permanent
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
one page that does. Baylee's `docs/legal.md` ("Donations") binds every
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

What makes this safe (`docs/security-assurance.md`, the three passes): the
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

### The leaderboards

`/ranked` (`pages/ranked.rs`, the island `islands/ranked/`,
`style/ranked.css`) shows the public boards of ranked play
([global ranked play](ranked.md) §"Publication and storage") as the Baylee
client's leaderboards show them (owner's wishes of 28.11.2026 and
24.12.2026): a season, a format (Standard, Highlander, Commander), the
players' or the decks' ladder, a league or one of its divisions, forty
places a page, each with Elo, wins, losses and draws. The page asks
Central's public `Board` and `Seasons` reads through `/api/v1`, the very
requests the client makes, and for a page of players one
[`BoardPictures`](ranked.md#pictures-on-the-boards): no session
(`may_refresh_after` leaves them out, so an expired session stops nothing),
the directory's budget of sixty a minute.

- **The page's head** (`.ranked-head`) is one slim line over the board: the
  page's name and what it shows, one above the other on a phone.
- **The panel** (`.ladder`) is the client's walnut by candlelight, and
  parchment by day. Its colours are tokens of their own (`--board-*`,
  `--medal-*`, `--plate-*`, `--rate-*`, `--tier-*` in `tokens.css`, each
  pair measured by `tests/contrast.rs`), and the panel hands them to the
  site's own controls inside it (`--gold`, `--ink`, …), so a chip, a menu
  or a button there needs no rule of its own. A little of the league's
  colour lies behind its head.
- **The choices** (`.ladder-tools`): the format, who (everyone, people, AI
  players: `Board.players`) and the ladder (players, decks) as joined
  buttons, the season as a menu (the running one, then every season Central
  lists with its dates); in a line, wrapping as the language's words ask.
  On a phone they are folded behind one button that names them
  (`.ladder-fold`, "Standard · Players", with who is listed once that is
  narrowed), and "Refresh" stands beside it, so the first three places are on
  the first screen (390 × 844) in every language. The chips are `.chip-btn`,
  the menu the gateway directory's sort field (`.dir-sort`). What is chosen stands in
  the address (`?format= &track= &who= &league=gold-2 &season=<id>`),
  defaults left out; a value the page does not know falls back to its
  default.
- **The league and its bar.** The league's badge (`badges.js`, as on the
  profiles) beside its name and a line naming format, ladder, filter and
  season, "Refresh" as a round button at the end. Under them the twelve
  leagues by their emblems, from the first steps to Champion (the names
  under the pointer and for a reader, six and six on a phone), and the
  divisions of the league on screen with all of them last, in its colour;
  a league without divisions shows none. The emblems of a
  ladder are one picture (`assets/img/rank-emblems-*.webp`,
  [provenance](assets-sunlight.md)), so the bar costs one request.
- **The highest league with standings.** Central serves one league at a
  time. Where the address names none, the page asks from Champion down and
  shows the first league anybody stands in (at most twelve questions, the
  newest answer winning), and remembers it for that season, format, ladder
  and filter, so coming back costs one question. "Refresh" forgets it. The
  bar presses the league the page found.
- **The rows** have the client's order: the place (Champion's published
  place, else the place on this board, a medal before the first three), the
  rank's badge, the portrait in the rank's frame, the handle linking the
  public profile with the AI badge beside an AI player's name, under it the
  rank, an AI's kind and a deck's own id, the season's wins, losses and
  draws with how many of a hundred games were won and their shares as a bar
  (an SVG, since the CSP refuses a width in a `style`; in placement: the
  games of the ten), and the Elo. Figures are tabular. The first three
  stand higher, in gold, silver and bronze; light runs over them once as
  they arrive, and not at all under reduced motion. Under 1000 px
  the badge goes, since the portrait's frame says the rank (on the deck
  ladder the deck's mark goes instead); on a phone the record moves under
  the name, the AI badge stands beside the rank, and all rows are one height,
  the one the empty and the waiting board reserve.
- **Portraits.** A person's picture, still or moving
  ([profile pictures](profile-pictures.md)), or their initials; an AI
  player's mark by its kind, as in the client; a deck's mark on the deck
  ladder. The pictures of a page are one question, asked once the rows
  stand and only for the league finally shown; each is loaded as it comes
  into view, onto a disc of its size.
- **A league of few.** Up to the eight rows the first answer waits in, the
  places nobody has yet are dashed outlines with their number, hidden from
  a screen reader, so a league of one or two is a board and not a gap.
- **The reader's own row** has the site's blue at its edge and says "You",
  so it is no second first place under the gold one. The page compares the
  rows with the header's note of who is signed in (`session::noted_handle`)
  and asks and sends nothing for it.
- **Nothing jumps.** Every control is at least 44 px high whatever is
  chosen; the board's body is as tall as the eight rows the first answer
  waits in (`.bone`s that pulse, still under reduced motion), and a board
  without rows keeps that height; while the next answer is on its way the
  rows on screen stay, dimmed under `aria-busy`. The pages are two ghost
  buttons and the count between them ("Page 2 · 40 places"); a button with
  no page to go to says so (`aria-disabled`) and keeps its place. After a
  turn the board's title takes the focus, and a live line says the page.
- **States** each in their own words, the trophy (a warning's mark for a
  failure) over a sentence and the way on: an empty group ("show everyone"
  where a filter narrowed it, "show the highest league with standings"
  where a league was named), nobody anywhere this season (the download),
  no season running (earlier seasons in the menu), too many requests
  (429), and a failure with "Try again". No answer for the pictures is no
  state: the initials stand.
- **Without script** a line says the boards need it.

### The gateway directory

Every gateway Central lists (`pages/info.rs`, the card in `pages/home.rs`,
`style/gateways.css`, `js/directory.js`), and its first four on the start
page in the same look. It shows what Central has and derives the rest from
it; nothing is made up, and a number nobody reported is never a zero.

- **In numbers.** Four equal tiles above the list: the gateways online of
  those listed ("5 / 7"), the players online, the games running and the
  open tables, added up from what the online gateways report. Four in a
  row, two and two on a phone; while no gateway reports, the first alone in
  the middle.
- **A gateway.** A card: a mark (the first letter of its name on one of the
  six avatar tints, chosen by its address), its name, its host under a lock
  (the address without `https://`; the copy button gives it whole), and
  whether it is online, as a pill with the word. Then the four counts it
  reports, each a glyph, a figure and its word; the share of its players
  in a game as a bar and a sentence (the bar is drawn in twentieths from
  `data-load`: a page carries no inline style); its version, with the pill
  "Current" when it is exactly the newest release's and no word when it is
  not (a gateway may run a newer build, and the suffixes do not order).
  One that reports nothing, or is offline, has a line in words in place of
  the figures. An offline gateway is flat, without the card's light and its
  mark's tint, and never dimmed: its words keep their contrast.
- **What to do.** "Open in Baylee" (gold, the same step on every card) is
  the client's link `baylee://gateway/add?origin=…`, offered only while
  the gateway is online; beside it two round buttons, copying the address
  and the gateway's website. A line under the list says what the link does
  and where the client is to be had.
- **The order.** Online before offline, then Central's own order, then the
  busier first; this is the order without script and the one called
  "Recommended". No gateway is called official (owner, 12.11.2026).
- **The bar.** One search field (name or address), the order, the layout,
  and under them the chips with their counts and how many are shown. The
  chips narrow together: "Online", "With open tables" and "Current
  version" pressed at once show what is all three; "All" lets go of them.
  From 860 px the bar stays in sight under the page's own. What is chosen
  stands in the address (`?q= &show= &sort= &view=`). Nothing found is a
  panel with the sentence and "Show all".
- **The list.** From 1100 px the layout can be a list: one panel, a
  gateway a row, the same parts in columns under a head that names them;
  the head's sortable columns are buttons that sort (pressed again: the
  recommended order), the one in use in gold. It is a list restyled, not a
  table, and a figure keeps its word for a screen reader. Below 1100 px
  the cards stay cards. The start page shows its four as such rows from
  1100 px, without the sorting, and as shorter cards below (three on a
  phone).

### The messenger

The chat and the contacts (`src/chat/`, `styles/chat.css`, [chat](central-chat.md))
are one window, as in Baylee's client and any messenger, not panels of
settings:

- **Two panes.** From 760 px the conversations and contacts stand beside the
  open conversation, the window as tall as the screen allows; below, one pane
  at a time with a way back, and the page's heading only for screen readers.
- **The side.** Who is signed in (an avatar of initials, six tints mixed from
  the palette, the same for the same person everywhere), a new group and a new
  contact as icons, and two tabs: *Chats* (group invitations, then every
  conversation by its last line, its time and a count of what arrived unread,
  newest first, with a search) and *Contacts* (adding by the exact handle,
  requests to answer, friends who open their conversation, requests sent, the
  blocked folded). Rare actions sit in a row's menu (⋮), never as a row of
  buttons; whatever cannot be taken back asks first.
- **The conversation.** A head with the avatar, the name and "End-to-end
  encrypted" (a group's members), the safety number behind a shield that turns
  to a warning when keys changed, a group's settings sliding in from the side;
  the messages as bubbles, the own on the right in `--gold`, by day with a
  divider, a run of one sender's lines closer together (a new sender, a new
  day or five quiet minutes start another), the time in each bubble's corner,
  and in a group the sender's face and name once per run; the composer grows
  with its text, Enter sends and Shift+Enter starts a line (a phone's keyboard
  keeps Enter for the line), the send button round.
- **Empty and waiting.** The list says it is loading until the contacts, the
  groups and the inbox's first read are in, and says that it failed, with "Try
  again", rather than look empty. An empty place says so in one line in the
  site's voice and offers the way on: no conversation, "Add a contact"; no
  contact, "Copy your handle"; no message yet, "Write the first message".
- **Locked.** A sign-in unlocks the chat; only after a reload the conversation
  pane asks for the password once, while the contacts and groups stay usable.

### The feedback section

Bug and crash reports (`src/admin/feedback/`, `styles/feedback.css`,
[reports](reports.md) §"The website's section") follow the components
above, with these of their own:

- **The list.** The views (inbox, open, mine, unassigned, done, all, trash)
  are a row of chips with their counts; the search and every filter stand
  in the address, the filters beyond the view as pills that take themselves
  out ("Clear filters" once there are two). A report's first line is the
  row's name, its labels, notes, record and issue under it; the columns
  sort with `aria-sort`. An unread report has a dot, the word "Unread" for a
  screen reader, and a heavier line. On a phone the first line wraps and the
  rest of the row scrolls in the table's box.
- **The drawer.** From 1100 px a report opens beside the list and the list
  keeps the columns that matter (the report, when it came, its status);
  below, a report opens on its own page, which carries the list's query, so
  the way back and `k`/`j` go through the same list.
- **What happened.** Every change says so in a notice at the foot of the
  screen (its words in a live region of their own, so its buttons are not
  read out), the trash's with "Undo" for ten seconds; a failure stays until
  it is dismissed. New reports found by the 30-second refresh are announced
  above the list and shown on a press: no row moves under the reader.
- **Keys.** `?` lists them. They act only when no field has the keyboard,
  and one switch, kept by the browser, turns every single key off (WCAG
  2.1.4); Ctrl+K and the buttons always work.
- **The 30 days.** Folded until asked for: a column a day, the crashes
  (`--chart-crashes`) stacked on the other reports (`--chart-reports`) with
  a gap of the surface between them, a legend in words with the totals, each
  day's numbers on hover and in a table. The two tokens are checked for
  colour vision against the panel in both schemes; in forced colours they
  become the system's text and highlight.
- **What the client sent.** The screenshot fills the column and opens large
  in a dialog; a card the text names is a chip whose picture shows under
  the pointer or the keyboard; the rest folds (the log, the system, the
  settings, the whole object as a tree drawn only as it is unfolded).

### The start page's first screen and the news (18.12.2026)

The owner, 18.12.2026: whoever lands on the start page sees at once,
without scrolling, what Baylee is (a free, unofficial fan client for
Magic: The Gathering with its own rules engine, played at a 3D table with
friends or the AI, on the desktop), the one thing to do (the download) and
the game itself. So the heading says it, in every language, with Baylee as
its subject and the game's name only as what the client is for (§29 of
the [frontend rewrite](proposals/frontend-rewrite.md)); the slogan it had
("Build your decks. Gather your friends. Just play.") gave way to it. The
lead under it names the systems, the players and the formats.

Beside the words stands one recording of the table (`.hero-shot`): the
hero's own still (`shot-hero` in Baylee's `web/site/img/`) where the
build has it, else the duel's, else none. From 1100 px it is the hero's
right half, below that it follows the heading, before the lead and the
download, so that a phone shows it in its first screen too. Beside a
recording, a phone (up to 480 px) and a screen under 800 px high draw the
mark and the heading smaller, and a phone shows the download before the
badges, the lead and the community links, so the heading, the game and the
download share the first screen (e2e: 1440 × 900, 1280 × 720, 1366 × 650,
1100 × 700 in five languages, and a Pixel 7 in six). Its card images are
Wizards', so Baylee's `docs/legal.md` §3 ("Recordings of the
game show its card images") binds it: drawn whole and at one scale,
nothing of ours over it (it stands above the hero's fading foot), no
filter, tint or fade of ours, the credit "Card images: Scryfall · ©
Wizards of the Coast" in its caption and the Fan Content notice at the
hero's foot. The painting keeps the one image preload. The picture stands
still from the first paint (`Shot::first`): Baylee's poster, 640 or 1200
wide, asked for with the page and at high priority, so it waits for neither
a script nor the recording (owner, 24.12.2026). A build that has
`shot-hero-still` in AVIF at both widths offers that before it. `home.ts`
asks for the recording once the page has loaded.

**Loops** (owner, 18.12.2026). `shot-hero`, `shot-combat`,
`shot-deck-builder` and `shot-sleeves-playmats` (all four of Baylee 0.4.4), `shot-adventure` and `shot-table-entrance` are loops of four
to eight seconds: `shot-<name>.avif`
(and `-640`) is the animated AVIF, `shot-<name>.webp` its still poster of
the same size. Each `<picture>` offers the loop first, as
`<source type="image/avif" media="(prefers-reduced-motion: no-preference)">`,
and the poster as its `<img>` (with `width`, `height` and alt text), so a
reader who asked for less motion, or a browser without AVIF, sees the
still and nothing moves. Every AVIF has that condition, whether it moves or
not, but a still of its own (`shot-<name>-still`). Nothing of them is
preloaded. The screenshots of "Inside the game" are drawn by `home.ts`: the
poster shortly before its tile comes into view, the loop once the tile is in
sight, because a browser's own lazy loading would fetch a phone's Adventure
loop (about 1 MB) with the page. On a phone the hero and the tiles take the
smaller loop alone; opened large, a tile gets the larger one.
The poster stands until the loop is there, in the same box; a visitor
without scripts keeps it. `cargo xtask site` takes an AVIF only beside its
poster (`shot_files`). Held by `tests/hero.rs`
(`a_loop_comes_first_under_its_motion_condition_and_the_poster_after_it`)
and the browser suite, which reads which file the browser chose with and
without reduced motion.

### The start page (24.12.2026)

The owner: tidy the page up and bring it up to date. It answers in the order
a visitor asks, says each thing once and leaves the rest to the page that
is about it:

1. the hero: what it is, one recording, the download;
2. `#screens`, "Inside the game": four recordings, two in a row, Adventure
   among them. One that no longer looks like the game goes (the room's and
   the ranked entrance's did);
3. `#about`: what Baylee does, in six cards;
4. `#new`: what the newest releases brought, two cards with a picture over
   four of words;
5. `#cards`: the card numbers, from the release's own data;
6. `#gateways`: where people play online now;
7. `#trust`: passwords and chats, the open source, whom to ask;
8. the card about donating, and Baylee's album behind the logo.

The cards of 3, 4 and 7 have one shape (`.ways` in `ways.css`, `Way` in
`home.rs`): a sign with a title, a few words, and at the foot where they
lead, so that the links of a row stand in line. Three in a row (four for
the news), two on a tablet, one on a phone; an odd last one takes its whole
row. The page shows no form: writing to us is the contact page's, the
opponents in full stand at the end of the guide about playing the AI, and
the open source promise with the repository's state at the end of the
technology guide.

When a release brings something new, the news card about the oldest thing
goes. A card says only what the released client has. Pictures there are
Baylee's own: the tavern's painting, and the profile's book from the running
client on a page without a card picture. The features page's Challenges and
Ranked parts, its Adventure part and the minigames guide's Tower part stand a painting of ours under
their heading (owner, 18.12.2026; `docs/assets-sunlight.md`). The sleeves
and playmats of their recording are example designs, which nobody can earn;
a line below the picture on the features page says so (`Shot::note`).

### Pictures

Owner, 24.12.2026: pictures are well compressed AVIF, and a phone gets a
smaller one. `crates/central-web/pictures.json` lists every picture of the
site with its original, and `cargo xtask pictures` makes the files
(`docs/xtask.md`): AVIF at a constant quality with ten bits a channel, in
two to four widths, and one WebP for a browser without AVIF. The quality is
chosen by looking: no bands in skies and dark wood, faces that stay faces;
the list keeps the lowest SSIMULACRA2 score each picture's files may have.
`site/pictures.rs` puts them on a page. `sizes` says the width a picture is
drawn at, width and height are always set, what lies below the first screen
is lazy, and the start page's sky alone is preloaded, with the same set of
files. The sky behind every other page takes the two smaller files only.
Recordings of the game (`shot-*`) come finished from Baylee's repository.
Held by `tests/pictures.rs`: the page, the list and the files agree, and
each file and the first screen have a limit in bytes.

## How it is held

Today (the server-rendered site):

- `crates/central-web/tests/hero.rs`: the start page's heading in every
  language, the hero's recording (which one, its widths, its credit, nothing
  over it, not preloaded), the order of its sections and its cards.
- `crates/central-web-server/tests/pages.rs` renders every page in every
  language and reads the markup: one title and one `h1`, the head's words,
  the policy, no inline script or style, each part of a page this document
  describes.
- `crates/central-web/browser/e2e-site/` runs the site in Chromium against
  synthetic data: every page in both schemes with axe-core (WCAG 2.2 A/AA
  and its best practices), 44 px controls, no request to another origin, no
  sideways scroll from 320 to 2560 px in every language, the keyboard's
  paths, and each island's steps. The desktop project runs every spec; the
  phone project runs those whose subject depends on the layout, and a test
  that sets its own window sizes runs once (its `README.md`,
  `playwright.config.ts`).

What held the React app until it was removed on 12.11.2026, kept for the
rules it names:

- `test/styles/contrast.test.ts`: the token pairs above in both schemes.
- `test/csp.test.ts`: the policy names GitHub only at Baylee's repository,
  takes no `data:` picture (`blob:` only for one the page made from bytes it
  checked: a report's screenshot) and switches off unused browser features.
- `test/styles/rules.test.ts`: no inline script or style in the shell, card
  pictures untouched, no raw colour outside `tokens.css`, a reduced-motion
  rule beside every animation.
- `e2e/`, under the production CSP at a phone's and a desktop's width:
  no sideways scroll on the main pages and on every page of the account
  area and the administration, signed in (`area.spec.ts`, against
  `e2e/area.ts`) (`expectNoSideScroll`; the memorial
  at 320 px too), a gateway card's controls 44 px high with copying its
  address as the first action while gateway links are off
  (`VITE_DEEP_LINKS`, the old `web/README.md` §"Settings", removed 12.11.2026), and the reduced-motion
  preference hiding nothing.
- `npm run screens`: every page at phone and desktop width in both schemes,
  the account area and the administration signed in as well, for a person
  to look at before a change lands.
