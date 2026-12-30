# Layouts by page

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for layouts by page. **For** website developers.

**In short.** The same layout rules apply to the lists, chat, moderation and the start page.

## The leaderboards

`/ranked` (`pages/ranked.rs`, the island `islands/ranked/`,
`style/ranked.css`) shows the public boards of ranked play
([global ranked play](../gateways/ranked.md) §"Publication and storage") as the Baylee
client's leaderboards show them (owner's wishes of 28.11.2026 and
24.12.2026): a season, a format (Standard, Highlander, Commander), the
players' or the decks' ladder, a league or one of its divisions, forty
places a page, each with Elo, wins, losses and draws. The page asks
Central's public `Board` and `Seasons` reads through `/api/v1`, the very
requests the client makes, and for a page of players one
[`BoardPictures`](../gateways/ranked.md#pictures-on-the-boards): no session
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
  ([profile pictures](../accounts/profile-pictures.md)), or their initials; an AI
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

## The gateway directory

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
  "Recommended". No gateway is called official.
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

## The messenger

The chat and the contacts (`src/chat/`, `styles/chat.css`, [chat](../accounts/central-chat.md))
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

## The feedback section

Bug and crash reports (`src/admin/feedback/`, `styles/feedback.css`,
[reports](../operations/reports.md) §"The website's section") follow the components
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

## The start page's first screen and the news

The owner, 18.12.2026: whoever lands on the start page sees at once,
without scrolling, what Baylee is (a free, unofficial fan client for
Magic: The Gathering with its own rules engine, played at a 3D table with
friends or the AI, on the desktop), the one thing to do (the download) and
the game itself. So the heading says it, in every language, with Baylee as
its subject and the game's name only as what the client is for (§29 of
the [frontend rewrite](../decisions/frontend-rewrite.md)); the slogan it had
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
Wizards', so Baylee's `baylee:docs/legal.md` §3 ("Recordings of the
game show its card images") binds it: drawn whole and at one scale,
nothing of ours over it (it stands above the hero's fading foot), no
filter, tint or fade of ours, the credit "Card images: Scryfall · ©
Wizards of the Coast" in its caption and the Fan Content notice at the
hero's foot. The painting keeps the one image preload. The picture stands
still from the first paint (`Shot::first`): Baylee's poster, 640 or 1200
wide, asked for with the page and at high priority, so it waits for neither
a script nor the recording. A build that has
`shot-hero-still` in AVIF at both widths offers that before it. `home.ts`
asks for the recording once the page has loaded.

**Loops**. `shot-hero`, `shot-combat`,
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

## The start page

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
their heading (owner, 18.12.2026; `docs/website/assets-sunlight.md`). The sleeves
and playmats of their recording are example designs, which nobody can earn;
a line below the picture on the features page says so (`Shot::note`).

## Pictures

Owner, 24.12.2026: pictures are well compressed AVIF, and a phone gets a
smaller one. `crates/central-web/pictures.json` lists every picture of the
site with its original, and `cargo xtask pictures` makes the files
(`docs/operations/xtask.md`): AVIF at a constant quality with ten bits a channel, in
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
  (`VITE_DEEP_LINKS`, the old the former website settings, removed 12.11.2026), and the reduced-motion
  preference hiding nothing.
- `npm run screens`: every page at phone and desktop width in both schemes,
  the account area and the administration signed in as well, for a person
  to look at before a change lands.
