# Website decisions · public pages

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** The start page, search engines and download choices.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 28. As built: the start page's last PageSpeed points

PageSpeed Insights gave `https://baylee.app/` 98 on desktop and on phones
(Lighthouse 13, field data not yet enough). The two missing points had
different causes:

- **Phone: the largest paint at 2.4 s.** The largest paint is the hero's
  logo. Its `sizes` said `72vw`, the desktop rule, while `hero.css` draws
  it at `min(15.5rem, 78vw)` below 480 px; at a phone's density of 2.6 to
  3 the browser took the 960 file (122 kB) where the 480 one (41 kB)
  covers the drawn width. The header's icon is drawn at 2.15rem and was
  offered only at 192 px (17 kB). Lighthouse's simulation counts every
  request that ends before the largest paint, so both counted in full.
- **Desktop: 110 ms of blocking time.** The start page has some 1,100
  elements. While it opens, the browser styles all of them twice in full:
  once for the first paint and once when the web fonts arrive (a loaded
  font invalidates every element's style). `boot.js` then asked every
  `.reveal` part where it stands, which laid out every band down to the
  footer. Under PageSpeed's throttling each full pass is a long task.

What changed:

- `home.rs`: the logo's `sizes` is
  `(max-width: 480px) min(15.5rem, 78vw), min(19.5rem, 72vw)`, the two
  widths `hero.css` draws it at. A phone now fetches the 480 file.
- `shell.rs`: the header's icon has a 96 px file beside the 192 one
  (`assets/img/icon-96.webp`, 5,534 bytes, from the same source as the 192
  file; `docs/website/assets-sunlight.md`) with `sizes="2.15rem"`. The service
  worker's offline list (`xtask/src/site.rs`) holds both.
- `home.css`: every band after the hero has `content-visibility: auto`
  with `contain-intrinsic-size: auto 50rem`. A band is styled, laid out
  and painted when it comes near the screen; `auto` keeps the height it
  was drawn at, so drawing it again later moves nothing above it.
- `boot.ts`: the reveal loop asks a part where it stands only when its
  band reaches the first screen. Asking a part further down would lay its
  band out at once and undo the waiting. What is marked seen is the same
  set as before, at every size measured (PageSpeed's desktop, 1350 × 2200,
  Pixel 7).

Measured locally (Chromium, the live site mirrored with the changed files
substituted, 4 × CPU slowdown as PageSpeed applies it):

- The largest style pass at load touched 1,137 elements (60 to 115 ms)
  before and 281 after (20 to 45 ms). The second full pass after the fonts
  arrive is gone with it, and so are the layouts `boot.js` forced. Whole-page
  blocking time under the local slowdown varied too much from run to run to
  quote one figure; PageSpeed itself varies by a few points between runs.
- On a phone, 92 kB less is fetched before the largest paint (logo
  122 → 41 kB, icon 17 → 5.5 kB).

Looked at and kept: `font-size-adjust: from-font` (`base.css`) is
inherited and makes every style pass about 2.5 × as expensive. It also sets
the type: without it Inter draws 7 % larger and bold Literata 1 % larger,
and setting it only on the sans and mono rules still moved the headings by
about 1 %. With the bands waiting, the first passes style a quarter of the
elements they did, so the type stays as it is.

Checked against the live site (the same mirror, before and after): the
page's final height is the same (desktop 7,983 px, phone 14,333 px);
screen by screen the pictures differ by at most 2 device pixels of
sub-pixel placement; scrolling down with the wheel shows the same layout
shifts as live and no new ones.

Tests: `crates/central-web/tests/first_paint.rs` reads the widths from
`hero.css` and `header.css` and checks that the rendered start page's
`sizes` says them, that both files are offered, and that the bands below
the hero keep `content-visibility: auto` with an `auto` intrinsic size.

## 29. As built: search engines and Magic searches

The owner asked for baylee.app on Google's first page for Magic: The
Gathering, MTG and Commander searches, in every language of the site, and for
a search result that looks good. Search Console on 09.12.2026: 122 pages
indexed, but in the first week of December 110 impressions in all, every one
for the site's name; no search for the game found it. The head (canonical,
`hreflang`, breadcrumbs, sitemap) was sound. What was missing was the
words: the start page's title and heading named neither the game nor
Commander, and no page answered what players search for.

The rule for the game's name, all languages (the Fan Content Policy asks for
no use of Wizards' marks; naming the game a fan game is for is descriptive):
Baylee is the subject, "Magic: The Gathering" or "MTG" only says what it is
a fan game *for*; never a title that holds the mark without Baylee, never
"official", never a mark in an address, a logo or the sharing picture.

**Titles and descriptions** (first step): the start page's title is now
"Baylee – free Magic: The Gathering fan game for PC & Linux" (its heading
keeps the slogan; the lead under it says what the game is for), the
download, FAQ, gateway and leaderboard pages name the game and their
subject, and every description says what the reader gets and on which
systems, in about 150 characters. Japanese, Korean and Chinese add the name
the game goes by there. The FAQ answers Commander, the computer opponent,
formats and the game's languages (its menus are in English and German,
which the nine translated sites now say). The site names no other project,
in its pages, code, metadata or documentation, and names Magic: The
Gathering only to describe what the game is for: never at the start of a
title or heading, "MTG" sparingly, the publisher and the card database
only in legal texts and credits.

**What a result shows.** Google takes the site's name from the domain's
home (`WebSite`, unchanged), the icon from a square picture larger than 48
pixels at an address that stays (`/icon-192.png`, beside `favicon.ico`),
breadcrumbs from `BreadcrumbList` (desktop only since January 2025). The
game's structured data is `["VideoGame", "SoftwareApplication"]` with its
platforms, genre, play modes and 1 to 8 players; its languages are the
client's. No rating or review is claimed: Google's software result needs
real ones, and there are none, so none is shown. `FAQPage` stays on the FAQ
but promises nothing: Google no longer draws it.

Tests: `a_search_result_says_what_baylee_is` (`tests/pages.rs`).

Since 24.12.2026 only the start page answers for "rules engine" and "fan
client"; the subpages have narrower subjects and link home with the phrase
(`docs/website/navigation.md` §"Words for a search",
`crates/central-web/tests/search.rs`).

**Guides** (second step): `/{lang}/commander` and `/{lang}/play-vs-ai`,
two searches where the results had no answer from Baylee (Fable's look at
the results, 09.12.2026: "Commander against the AI", "play Magic against the computer",
in English, German, French, Spanish, Portuguese, Korean, Japanese, Russian
and Chinese alike). One shape for every guide (`site/pages/guide.rs`): a
head with the download, parts of plain prose (`rich_paragraphs`: a
message's paragraphs with its links), questions with their answers, the
other guides, the download again; `WebPage` and `BreadcrumbList`, no
`Article` (no author, no news) and no more `FAQPage`. A guide is its words:
`locales/<lang>/guides.ftl`. Every fact in them was read from the client's
`v0.3.3-beta.o1` tree (formats, the six levels and what each does, what
works offline, that a language model sits only at a gateway's table); the
limits are said too (Brawl, Oathbreaker and Planechase not built, no
browser or phone, menus in English and German, not every card yet). The
guides lead the footer's map, a row of their own over the three columns,
and stand as a line of links under the start page's features, so every
page links to them; the sitemap dates them by the day their words changed.

Tests: `the_guides_are_pages_of_their_own_and_linked_from_everywhere`,
`guide::tests`.

**More guides** (third step): `/{lang}/formats` (casual tables and their
templates, Commander, Standard, European Highlander with its council's list,
the formats the deck builder checks, ranked play; what is not built),
`/{lang}/rules` (what the engine keeps track of, legal moves only, fair by
construction, deterministic replays, where it falls short, and the start
page's card numbers of the newest release below its parts) and
`/{lang}/deck-builder` (the search syntax, statistics, legality, import and
export, offline). The number of cards is never written into the words: it
is the release's, read with the rest of the public data.

`/{lang}/linux` (the native client, its three packages, what it needs,
a gateway of one's own) and `/{lang}/cards`: instead of a page per card,
which Fable and the advisor both advised against (24,000 names times eleven
languages without rules text of our own is thin, mass-made content to
Google, and Scryfall's terms forbid republishing its data), one page per
language with every set of the newest release: its name, code and day,
how many of its cards play and whether it plays completely. The server
reads the sets with the totals (`sets.json`, the same file as before,
`fetch::coverage`); a set is shown only as plain as the page needs it
(`SetCoverage::checked`: a code of letters and digits, one line of name, a
date, counts within the total), a list of more than 2,000 is no list, and
the table is newest first. The sitemap dates the page by the counts' day.

Tests: `the_cards_guide_lists_every_set_newest_first`,
`fetch::tests::a_set_is_shown_only_as_plain_as_the_page_needs_it`.

**Fresh words** (fourth step). `/en/changelog`: the newest twelve
releases and what each changed, as their notes on GitHub list it under
"What's Changed": each item's title as text, linked where it names one of
Baylee's pull requests (`fetch::changes`; another site's address or one
that climbs out of Baylee's is no link). The notes are English, so the page
is too (Google advises against translating only the frame around text in
another language): one address, in the sitemap once and without
translations (`Page::only`), every other language's address leading there
for good, the footer's link carrying `hreflang="en"`. The leaderboards'
page says, below the island, how ranked play works (one on one, the
formats, Elo, the ten placement games, the leagues, seasons, AI players),
so its words are in the first response and not only behind a script.

Tests: `the_changelog_is_one_english_page`,
`fetch::tests::a_release_s_changes_are_its_listed_titles_and_baylee_s_pull_requests`,
`fetch::tests::the_changelog_keeps_the_newest_plain_releases`.

**Every format and every feature** (sixth step, the owner's word of
09.12.2026: "not only Commander", all formats, the AI tools, modern, fast,
efficient, ranked, the Advent calendar, the minigames, the deck builder,
eight players at a table, offline and online, "bläh das ruhig auf mit all
unseren Features"): `/{lang}/standard` and `/{lang}/highlander` beside
Commander, `/{lang}/minigames` (the Daily and Weekly challenges, the Tower,
the Advent calendar; not `challenges`, which stays gone: the challenges'
rankings remain the client's to show), `/{lang}/technology` (Rust, the
deterministic engine, native builds for x64 and ARM64, profile-guided
builds with their measured gains, signed updates) and `/{lang}/features`,
everything on one page with the guides that tell more. The start page's
description and lead name Commander, Standard and Highlander, eight
players at a table, offline and online. Every number is a measured one
with its date; nothing planned or paused is promised.

**"MTG rules engine" leads to the start page** (seventh step, owner,
18.12.2026). A search for "mtg rules engine" found Baylee far back, and its
one result was not the start page. What the live site answered that day:
the start page is indexed (`index, follow`, no `X-Robots-Tag`), its
canonical (`https://baylee.app/en/`) and `hreflang` are absolute and
right, the robots file refuses only the account area, `/site/` and
`/api/`, and the sitemap lists it. Three things worked against it:

- The words. Its heading was the slogan and named neither the game nor
  the engine, while `/{lang}/rules` (since 09.12.) carried "MTG rules
  engine" in its title and "rules engine" in its heading: for that search
  the guide was the better match, and most probably the page Google
  showed (Search Console's queries and pages for "mtg rules engine" can
  confirm it). Now the start page's title has "MTG rules engine", its
  heading "a free fan client for Magic: The Gathering, with its own rules
  engine", its description "Magic: The Gathering rules engine", in every
  language in its words, and the game's structured data the same as
  `keywords`. The guide's title says how the engine works instead, and its
  first words lead home ("Baylee, the free MTG rules engine and fan
  client"); its `WebPage` is `about` the game at the start page's address.
- Two addresses. `/en` answered the start page too, beside the canonical
  `/en/`; it is a permanent redirect now (`routes.rs`).
- The old host. `baylee.acevik.de` redirects only its root; every deeper
  address there answers 404, so whatever links and history the old
  addresses had are lost. That is the proxy's (Caddy, operations), not
  this code's: the old host, `www.` and `http://` each redirect
  permanently to the same path on `https://baylee.app` (`www.` and
  `http://` already do).

Every page's footer leads home by the words that say what Baylee is, and
the sitemap dates the start page by the day its words changed even before
any data was read. Tests: `every_page_leads_home_and_the_start_page_is_the_answer`
(`tests/pages.rs`), `crates/central-web/tests/hero.rs`,
`addresses_and_status_codes` (`/en`).

## 30. As built: the systems of release 0.4.4

The owner's decisions for Baylee 0.4.4: an Android test version, the
browser client, no more builds for Intel Macs.

- **The words are true in every state.** The APK joins a release hours
  after it, and the browser client goes live on its own day, so a page is
  right with or without either. The guides, titles and descriptions say
  only what always holds (the full version runs on Windows, macOS and
  Linux); what depends on the release or the deployment is said where the
  page knows it: the download block, the download page, the FAQ, the
  features page's last part and the structured data. "Coming soon" is
  gone: what is not there is not promised.
- **Android** hangs on one thing, the package in the newest release with
  its checksum and signature ([operations](../operations.md#the-server-rendered-website-central-web)).
  At the next release it would be gone for the hours until that one's is
  signed, while the app's own update button leads to this page: the package
  before it stays, with its version, if it speaks the newest release's
  protocol, and else the page says that the new one is on its way.
  Wherever it is offered stands what a test version is, in the words the
  app itself uses (Baylee's `TestVersionNotice`), right below the button or
  on its card, never folded away; the menu and the start page's line lead
  to that card and not to the file. Android tablets count as Android; an
  iPad that calls itself a Mac cannot be told from one.
- **The browser** hangs on `"browser": true` in `web.json`.
- **Intel Macs**: `Platform::MacX64` stays for the downloads counted, and
  `Platform::offered` keeps its files off the pages. Such a Mac is led to
  0.4.3; a Mac whose browser does not name its chip (Safari and Firefox
  never do) reads the same sentence below the Apple silicon file.
- **The recordings' places** are one list (`site/pages/shots.rs`), for the
  start page and the features page, which shows recordings since. A place
  takes the first file the build has, so the 0.4.4 recordings need their
  files and alt texts and no change here. Every AVIF but a `-still` is
  offered under `prefers-reduced-motion: no-preference`, so nobody has to
  say whether a file moves.

Tests: `nothing_promises_android_or_the_browser_before_they_are_there`,
`android_is_offered_with_the_release_that_has_it`,
`the_browser_is_offered_where_the_deployment_says_so`,
`an_intel_mac_is_led_to_the_last_release_that_runs_there`
(`central-web-server/tests/pages.rs`),
`until_its_own_package_is_there_a_release_offers_the_one_before`,
`the_android_package_is_offered_once_it_and_what_checks_it_are_there`,
`an_older_android_package_is_offered_only_while_it_speaks_the_newest_protocol`
(`fetch.rs`), `android_is_a_platform_of_its_own_and_the_intel_mac_keeps_its_history`
(`central-web/tests/downloads.rs`),
`a_place_takes_its_new_recording_as_soon_as_the_build_has_it` (`hero.rs`).
