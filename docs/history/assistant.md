# The assistant · implementation record

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Order

1. The wire and `Offer`, answering "nothing offered". Baylee pins it and
   builds the client against it.
2. The settings: the row, the sealed key, the administration's page.
3. Jobs, budgets, the provider adapter, search and table, the development
   fake. The administration's connection check follows as its own change
   (pass 3b): it needs a job of its own, since a call outlives a
   connection's ten seconds.
4. The deck task from pasted text (pass 4). From a link: not built; the
   sites' terms are quoted in Baylee's `baylee:docs/legal.md`, and on 2.12.2026
   the deck import was decided for pasted text only (§4).

## Implementation pass 1: the wire, nothing offered (2.12.2026)

- **`central-api::assistant`**: the closed types of §1. Every struct and
  enum refuses a field it does not know; `Request`, `Ask` and `Answer`
  have no `Debug`, so no `{:?}` puts a sentence, a page or an answer in a
  log. `Ask::check` holds a request to its bounds (one-line prompt of 400
  characters, filter of 300, pasted text of 60,000, at most 16 choices of
  40, a link of the shape in §4), `Answer::check` holds an answer to the
  ask it answers: same kind, a filter on one line, a table that picks only
  from the ask's lists and leaves a seat for the asker, deck rows within
  250 of 250 with a printing of the plain shape, and notes, table and deck
  names and card names that are never link-shaped (`://`, `www.`, `@`,
  since 29.12.2026 also `](` and a domain with a path; none of the 34,480 card
  names Baylee indexes is). `link_shape` takes
  `https://`, a lowercase DNS name with a dot and a letter in its last
  label, no user, port or fragment, printable ASCII only; an address
  literal, `localhost` and every other scheme are refused before anything
  resolves.
- **`central-identity`**: `Request::Assistant` is a game client's
  operation (not a browser's), after the terms, refused to an AI runner's
  session and to the official gateway, and an answer vouches for the
  bearer as every session operation's does (`Tells::Proves` in the request
  limits). `IdentityService::assistant` resolves the session to its
  account, with or without a tag (`AccountStore::session_account`: an
  account moved from the legacy store may have none yet, which the
  real-HTTP suite found), and hands the request to an `AssistantDesk`;
  the default desk, `NoAssistant`, offers nothing, declines every ask as
  `not_offered`, and answers a poll or a cancel with `gone`. An ask out
  of its bounds is `Rejected` before any desk sees it.
- **`central-client::assistant`**: `assistant_offer`, `assistant_ask`,
  `assistant_poll` and `assistant_cancel` on a `Session`. An ask out of
  its bounds is never sent; an offer that could not have come from Central
  (a provider's name over two lines, a tier slower than two minutes, more
  left than a day has) and an answer that fails `Answer::check` against
  its ask are `Rejected`, never shown.
- **Tests**: the API's unit tests (requests and answers refusing invented
  fields, kinds and tiers; every bound; link shapes good and bad), the
  surface classifier's, the client's offer check, and the real-HTTP suite
  in `central-client/tests/support/assistant.rs` (nothing offered, nothing
  started, an out-of-bounds ask and a link to an address literal refused,
  no answer without a person's live session).

No migration, no new dependency, no configuration. A Central built from
this answers every client "nothing offered", which is what the Baylee
client needs to build against.

## Implementation pass 2: the settings (2.12.2026)

- **Migration 000059** adds `central_identity.assistant_settings`, one row,
  off, with the defaults of §8. The table holds every range of §8 again, a
  key only whole (seal, host and time together, 61 to 296 bytes of seal)
  and never on without a key and an offered tier. The runtime role gets
  `SELECT` and `UPDATE` on the named columns (`ops/grants.sql`), no
  `INSERT`, `DELETE` or `TRUNCATE` and not `singleton`; the startup check
  refuses any other grant. PUBLIC holds nothing.
- **`central-crypto::sealed`** seals the key ([the crypto
  protocol](../security/crypto-protocol.md#sealed-settings)); no dependency was added.
- **`central-api::admin`**: `AdminRequest::AssistantSettings` reads,
  `SetAssistantSettings { settings, key }` changes and needs the fresh
  sign-in (`AdminRequest::fresh`), `key` being `Keep`, `Set { value }` (a
  `ProviderKey`, zeroed on drop, redacted in `Debug`) or `Remove`. The
  answer, `AdminAnswer::AssistantSettings { settings, key, changed_at }`,
  carries a `KeyState`: the host, when it was set, and whether it opens
  here. Neither request has `Debug`.
- **`central-postgres`**: `admin_assistant_settings` for an administrator,
  `assistant_settings` for the service, `set_assistant_settings` with the
  fresh sign-in, all in one transaction that locks the row: a kept key
  whose host is not the new base URL's, a seal made for another host and
  switching on without a key are `Rejected`, and nothing is written. The
  audit event `assistant.settings_changed` carries the detail of §8 (a
  test holds its exact text and that the model, the path and the display
  name are not in it).
- **`central-identity`**: a new key is sealed for the base URL's host
  before the store sees it; a read opens the stored seal to say whether it
  opens, and answers only that. After a save the service hands the desk a
  `Configuration` (settings, revision and the key, opened, for the
  settings' host only) if it is newer than what the desk holds. The desk
  of this pass, `Absent`, takes none and still offers nothing: the reload
  at the start and every five minutes comes with the desk of pass 3, which
  is the first to use it.
- **`central-web`**: the page `/{lang}/account/admin/assistant`
  (`islands/admin/assistant/`), in the administration's menu after the AI
  players, in the eleven languages. It shows whether the assistant is on
  and when it was last saved, the provider (the kind fills in its address
  and name only where they are still the kind's own), the key, the three
  tiers and the budgets. The key's field is a password field that no
  password manager fills (`autocomplete="off"`, `data-1p-ignore`), with an
  eye to check what was typed; it says for which host a key is stored and
  since when, or that the stored one does not open here, and offers to
  remove it. A save is checked by Central's own rules first and names the
  field that stops it, with the keyboard there: an address of another
  shape, a model or name out of shape, a key that is no key, a key that is
  needed (on without one, or the stored one does not open), a key stored
  for another host, no tier offered while on, a number out of its range.
  Every save asks for the password once more where the sign-in is older
  than 30 minutes. The key's field is emptied once a save is done (after
  a refusal it stays, to be corrected) and when the page is put away
  (`pagehide`), with the password. The audit's page names
  `assistant.settings_changed` in words.
- **Tests written** (what ran is below): the settings' and the form's unit tests (every field's
  check, the presets, the key's rules for every state of the stored key);
  the store's suite in `central-postgres/tests/support/accounts/assistant.rs`
  (the grants and the table's own checks, nobody but an administrator,
  the defaults, a key set, kept with its time, refused across hosts on
  and off, replaced for the new host, removed; every refusal writes
  nothing; a stale sign-in reads and does not save; one audit event per
  save with the key's fate and host in order and neither seal, model nor
  path); the real-HTTP suite in
  `central-client/tests/support/assistant_settings.rs` (over the website's
  listener: no read before the role; a key goes in once, the database
  holds a seal of the right length without it, no answer carries it; a
  seal moved to another host by hand, and one from another installation,
  read as unreadable); and the browser specs in
  `central-web/browser/e2e-site/admin-assistant.spec.ts` against the
  stand-in Central (the form as read, a save stopped at its field, the
  password once more, the key sent once and never shown, the presets,
  the key bound to its host, a key that does not open).

Nothing is offered to players yet: the default desk offers nothing, and
the configuration it is handed is dropped. A Central built from this
needs migration 000059 and the grant before its binary starts, as the
installer does.

**What ran, and where.** On this Mac, at the tip that adds the tests:
Clippy and the unit tests of the API, the store, the identity service and
the page, the wasm build of the page, and a type check of both Postgres
suites. The release of Baylee's client needed this Mac's processors that
evening, so the Postgres suites, the browser specs, the gate and the other
checks ran first on the pull request's CI; their results are recorded here
when they are in.

## Implementation pass 3: the desk (2.12.2026)

- **`central-api::assistant::search`** lists the 36 keys the client's
  search language reads (`cardquery` in Baylee's `baylee-client-core`) and
  cuts a filter's words as the client cuts them. `Answer::check` refuses a
  filter with any other key (`Fault::SearchKey`): the client would keep
  it as a term that matches nothing and show an empty pool. The client
  runs the same check, and Baylee holds its parser's keys equal to this
  list in a test once it pins this revision.
- **`central-assistant`** is the desk (`Desk<M: Model>`, implementing
  `central-identity`'s `AssistantDesk`):
  - `prompt.rs` compiles the system prompt per task (the search
    language's keys and examples; the table's fields, never a password)
    and puts the player's words, the box's filter and the client's lists
    in fences of a fresh 128-bit token from the operating system, drawn
    again should the data hold it. A test reads the keys and examples
    from the prompt itself and holds each to the answer's check.
  - `provider.rs` writes the chat-completions body (§2: `response_format`
    `json_object`, `stream` false, the cap's name by kind, the effort only
    where set, no `user`) and reads the reply: 401, 403, 429 and 5xx are
    `Unavailable` and rest the offer, any other status is `Unavailable`
    alone, and a 200 that is no completion, is cut off or is empty is
    `Unreadable` with the provider's token counts.
  - `read.rs` reads the model's text as the task's closed shape: one
    object, alone or in one code fence; an array of the fields, a second
    object, a duplicate or invented field or prose around it refuse it. A
    note or table name that is long, on several lines or link-shaped is
    dropped; the rest is held to `Answer::check` against the ask.
  - `model.rs` carries a call: `Outbound` posts through
    `central-outbound` (port 443, public addresses pinned at resolution,
    no redirect or proxy, 3 s to connect, the tier's time in all, at most
    1 MiB read, the key only in the `Authorization` header). A name that
    does not resolve or a connection that does not open in time is the
    provider down (rests); a slow answer is a `Timeout` (rests nothing).
  - `desk.rs` holds the jobs and budgets of §5 under one lock, used for
    bookkeeping only; each job runs on its own thread and keeps the
    configuration it began under. A job is charged when it starts; a
    failure before the provider is called (no randomness, no thread) is
    given back. One running job per account; the calls out, cancelled
    ones included, are held to the running limit until they return; 256
    jobs held; a finished job waits two minutes for its poll and is read
    once; a running one past its time and five seconds more fails as a
    `Timeout`. Today's requests spent for everyone, a resting provider,
    no key or no offered tier offer nothing. A save (a newer revision)
    ends a rest at once; an older revision changes nothing. Each job logs
    one line with its task, tier, outcome, duration and token counts
    (`docs/operations.md`, "The assistant"), and a test holds that the
    player's words, the filter, the answer and the key are not in it.
  - `fake.rs` is the development model: it answers a search from the
    colours, types and "cheap" it recognises in the player's words
    (English and German) and a table with a template and a number of
    chairs, through the same reading and checks, with no network.
- **`central-service`**: the deployed service always has the desk with
  `Outbound`, which offers nothing until an administrator switches it on;
  it hands the desk the stored settings at the start and every five
  minutes (`assistant.rs`), besides the hand-over after each save. The
  development launcher's optional `assistant_fake` (`true`) gives it the
  development model instead ([native login](../accounts/native-login.md)), switched on
  with the default settings and a placeholder key until an administrator
  saves any, so a fresh local stack offers it at once; a saved row,
  switched off included, is taken as it is. The production document
  refuses the field, which a test holds.
- **Tests**: the desk's own (unconfigured, configured and replaced, older
  revisions ignored; a search through the provider, read once, the body
  the provider was sent; an answer out of shape, a 400, a timeout; 401,
  429, 503 and an unreachable provider resting the offer for a minute and
  a save ending it; one job per account, the running limit, the daily
  counts and a new UTC day; a cancel freeing the account but not the
  call; a job past its time; a finished one kept two minutes; a table
  held to its lists; the log line), the prompt's, the reading's, the
  provider dialect's and the development model's; and the real-HTTP
  suite, whose fixture now runs the desk with the development model:
  after the administrator's save a player is offered the assistant, asks
  a search and a table and polls answers the client checks as it reads
  them, and once the settings are removed nothing is offered.

The connection check on the administration's page is its own change
(pass 3b, "Order").

## Implementation pass 4: the deck from pasted text (2.12.2026)

- **What is offered**: `Task::Deck` joins search and table; `DeckLink`
  stays unoffered and a link is declined `NotOffered` (§4). The client
  sends the text only where its own reader (`baylee-deckio`) leaves lines
  unread, so a clean export never costs a call.
- **`prompt.rs`**: the deck's system prompt asks for one object of four
  lists, `name`, `commander`, `main` and `side`, each row an array
  `[copies, name, set or null, number or null]`: a hundred rows as arrays
  cost about a third of the tokens of a hundred objects. It asks for the
  English card name, a printing only where the text names one (never a
  guess), the text's order and rows (nothing added, dropped or joined),
  and an empty deck where the text holds none. The pasted text is the
  first fence; the player's words about it, where given, the second. A
  deck has no note, so its prompt names no language.
- **`read.rs`**: the four lists are read with `deny_unknown_fields`, a row
  as `[n, name]`, `[n, name, set]` or `[n, name, set, number]`, commanders
  first; a name is trimmed, a deck name that is too long, on several
  lines or link-shaped is dropped, and a set code or collector number
  that is not one is dropped with the card kept (the client finds a card
  by its name; a number without its set says nothing). Everything else
  is `Answer::check`: 1 to 250 rows of 1 to 250 copies, card names never
  link-shaped. No rows at all is no answer (`Unreadable`).
- **`provider.rs`, `Limits`**: a deck job writes at least 4,096 tokens and
  takes at least 60 s, whatever its tier says, within the settings' upper
  bounds; `Started::Job` tells the client the time it was given. The
  other tasks keep their tier's.
- **`fake.rs`**: the development model reads an export's lines (a count,
  `4x` too, a name, `(SET) number`; `Commander`, `Deck` and `Sideboard`
  start their lists), through the same reading and checks.
- **Tests**: the prompt (the text fenced first, the words second, a link
  with no prompt), the reading (sections in order, printings dropped and
  kept, every bound, prose and other shapes refused), the limits (a low
  tier raised, a high one kept, the settings' bounds), the desk (a link
  not offered), the development model through the real reading, and the
  real-HTTP suite, which now also asks a deck and is given 60 s.

## Implementation pass 5: wider limits, the day's counts, the page reworked (4.12.2026)

The owner asked for higher limits, the powers of two to choose from, and a
page with figures (§5 holds the ranges and what a client is told of a
tier's time).

- **`central-api`**: the ranges' tops (`MAX_TOKENS`, `MAX_TIER_SECS`,
  `MAX_DAILY_PER_ACCOUNT`, `MAX_RUNNING`, `MAX_DAILY_ALL`), and
  `said_secs`, which says a tier's time to a client as at most
  `MAX_WITHIN_SECS`. The administration's `AssistantSettings` answer
  carries `usage` where a desk counts (`Usage`: offered, resting, the
  requests today, the accounts that asked today, the requests running),
  absent on the wire otherwise, so an older page reads the answer as
  before. The counts name no account and no request.
- **`central-migration`, `central-postgres`**: migration 000063 widens the
  table's CHECKs ([PostgreSQL](../operations/postgresql.md)); the store's suite saves the
  top of every range and is refused one above each.
- **`central-assistant`**: the desk answers `usage` from the state it
  already keeps for its budgets, and says `said_secs` in an offer and in a
  started job.
- **`central-web`**: the page opens with four figures (the state in
  words, the provider, the key, the requests today against the day's
  budget with the accounts and the running requests under it), read again
  on request without emptying the form. A number is a field with the list
  of the powers of two in its range (`islands/number.rs`), typed freely or
  chosen; the three tiers stand side by side; the save bar says that
  something is unsaved and offers to discard it. An assistant that is
  switched on and not offered (no model answers, or the key does not open
  here) is said in the state's figure in the fault colour.
- **Tests**: the ranges and `said_secs` (`central-api`), the desk's counts
  and the time it says, the store's CHECKs, and the page in a browser
  against a stand-in (`admin-assistant.spec.ts`: the figures, the list by
  pointer and by keyboard, the top of every range saved, a number outside
  its range not sent, the counts read again).

## Implementation pass 6: what the search cannot express (6.12.2026)

The owner's QA of 6.12.2026 asked the builder's wand for foil printings
without crossover art and got `is:playable` with "Filter set.": the model
had nothing it could write, filled the box with a stand-in and said
nothing. The pool cannot answer that question at all (a printing, its
finish and its art are chosen per card in the client's printing picker),
so the assistant has to say so.

- **`central-assistant::prompt`**: the search prompt says what the pool
  cannot tell apart (finish, artwork, frame or border, a crossover or
  Secret Lair look, printed language, price; `s:` finds every card printed
  in a set, not that printing) and names the printing picker as the
  client's menu names it in the client's language, a second closed word
  the language picks. Words it cannot express are filtered by what is
  left of them; with nothing left the box's filter stays as it was, or
  `is:playable` for an empty box, and the note is then required, at most
  160 characters (a longer one is dropped by the reading).
- **`central-assistant::read::said`**: a search answer that leaves the
  box as it was (spaces and case aside), or answers an empty box with
  `is:playable` alone, and has no note after the reading gets Central's
  fixed note in the client's language, so the client never shows "Filter
  set." for it. Every other answer passes as it is.
- **The development model** keeps the box's filter when it recognises
  nothing, as the prompt asks of a model.
- **Tests**: the prompt names the picker once per rule in each language
  and the stand-in is a known filter; the reading's note for a stand-in, a
  box given back, a note the model gave and one dropped as too long; the
  development model through the real reading with a box.

No change to the wire or the client: a client in the field shows the note
in place of "Filter set.".
