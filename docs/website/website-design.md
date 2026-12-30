# Designing a page

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for designing a page. **For** website contributors.

**In short.** Use the same spacing, type, colours and controls on public pages and in the account area. These rules apply to `central-web`.

## The mood

Baylee in sunlight by day, the blue hour by night.

- **Light scheme: sunlight.** Warm ivory ground, garden teal for structure,
  soft gold for the one thing to do. The owner-approved painting of Baylee
  among clouds, birds and blossoms leads the start page; nothing competes
  with it.
- **Dark scheme: the blue hour.** The client's lobby key (Baylee
  `baylee:docs/client-lobby.md`): a deep twilight blue ground, cool cornflower for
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
  `baylee:docs/legal.md` §3; `test/styles/rules.test.ts`).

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
  players](../play/ai-players.md) §6), on the public profile, on the leaderboards,
  in a mention's preview and in the administration: an info pill with the kind's mark (a house AI
  and an unknown kind the bot, a language model the sparkles, the trained
  AI the chip) and the administrator's label, cut with an ellipsis rather
  than wrapped. The kind is its pointer tip, and a screen reader hears
  "AI player, <kind>:" before the label.
- **Awards** (`awards.css`, `islands/ui/awards.rs`): what a player has
  earned, drawn once for every place that shows it: the account's overview,
  the public player page and, shortened, the chat's preview of a person. No
  page orders awards itself: the order comes with Central's answer
  ([awards](../accounts/browser.md#awards)). A tile is the symbol over its name,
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
  and the tag where a page noted them (`docs/accounts/web-accounts.md`), otherwise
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

## Related pages

- [Using the website](navigation.md)
- [Layouts by page](pages.md)
