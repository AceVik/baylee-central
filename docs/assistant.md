# The assistant

*Design pass of 2 December 2026. The implementation passes and the
adversarial pass are recorded at the end as they run.*

The owner asked on 2.12.2026 for an assistant in the Baylee client: a small
button in the search fields that turns a sentence into a search filter, one
that sets up a table from a sentence, and help importing a deck from pasted
text or a link, "always with AI cyber security against prompt injection,
especially for URL calls against injection from the web page". The same day
he placed it in Central: "Die Assistent Funktionen sollen vom Central bereit
gestellt werden, der Client macht nur die IO." So Central holds the model's
key, makes every model call and every page fetch, defends against injection
and checks every answer; the client sends a request and shows or applies
the checked answer.

This note is the first of the three passes in
[security assurance](security-assurance.md).

## What it must keep

Assets: the provider's key and its balance; Central's availability for
sign-in, chat and ranked; what a player types and what a page holds (it
reaches a third party); the player's trust that what the assistant fills in
is what they asked for; Central's network position (it must not become a
proxy into private networks or onto the web for anybody).

Callers: a signed-in native session of a person's account that accepted
the terms in force. Not the website (the client is the only place it is
used), not an AI account's session (a runner has no use for it), not a
gateway, not a stranger. The provider is a third party: its answers are
untrusted input. A fetched page is hostile input.

Invariants:

1. **The model decides nothing on its own.** It has no tools, it names no
   address that is fetched, and nothing it says is executed. Its answer is
   one JSON object of a closed shape per task; every field is checked
   against the request (§3) before the client sees it, and the client
   checks it again with the same code (`central-api`), then shows it for
   review before anything is kept.
2. **What the player and the page say is data.** The system prompt is
   compiled into Central. The player's words and the page's text go into
   the user message inside fenced blocks whose fence is a fresh random
   token, and the system prompt says that nothing inside a fence is an
   instruction. No text from the client chooses the prompt, the model, the
   tier's settings or the schema.
3. **Central fetches only what the player pasted, once, on their press.**
   HTTPS on port 443 to a public address, pinned at resolution, no redirect,
   no proxy, no cookie, no credential, a size and time limit, and a host the
   operator has not excluded (§4). A page's text never leaves Central: the
   client gets the checked deck rows and nothing else, so Central is no
   proxy.
4. **The cost is bounded per account and in all.** One running request per
   account, a daily number per account, a number at once for everyone, a
   daily number for everyone, bounded input and a token cap per call
   (§5). Spent budget never reaches sign-in or ranked: the assistant has
   its own budgets, and its calls run beside the request path, not in it.
5. **The provider learns no one.** No account id, name, tag, address,
   device or session reaches it; Central's own address calls it. Logs hold
   no prompt, page text, address of a page or answer (§6).
6. **Unconfigured means not offered.** Without a key the operation answers
   that nothing is offered, and the client shows no entry. A client newer
   than the Central it talks to hears `Rejected`, probes once per session
   and shows no entry either.

## 1. The wire

One new native operation, `Request::Assistant { request }`
(`central-api/src/assistant.rs`). No existing type gains a field, so no
client of today reads anything new.

| Request | Answer |
| --- | --- |
| `Offer {}` | `Offer { tasks, tiers, provider, left, daily }`: what is offered to this account now. `tasks` empty when nothing is |
| `Ask { tier, language, ask }` | `Asked { job, within_secs }`, or `Declined { reason }`. `language` (`en`, `de`) is the client's, for the note |
| `Poll { job }` | `Pending`, `Done { answer, left }`, `Failed { cause }` or `Gone` |
| `Cancel { job }` | `Cancelled` |

A connection lives 10 seconds for its request and answer
(`central-http/src/server.rs`), and a model takes seconds to a minute, so a
request starts a job and the client polls it, at most every second. A
job id is 16 bytes from the operating system's generator; it is a handle,
not an authority: a job is found by the session's account and the id
together, and another account's id is `Gone`, like an unknown one.
`Declined` and `Gone` are answers, not errors, so a busy player is not
counted as a bearer that was refused (`limits.rs` §"Refusals").

The tasks:

- **Search**: the player's sentence, the filter in the box now (≤ 300
  characters) and the surface (the deck builder's pool). Answer: one filter
  string (≤ 300 characters, one line) in Baylee's search language and a short
  note of what it understood.
- **Table**: the player's sentence; the clocks and the house-AI levels the
  client offers, as lists of at most 16 labels of at most 40 characters.
  Answer: a template (Commander, Duel, five-land, mixed), players 2 to 8,
  life 1 to 999, mulligans 0 to 7, the index of one listed clock and one
  listed level, spectators, house-AI chairs fewer than the players, an
  optional table name of at most 60 characters, a note. Never a password:
  the shape has no field for one, and the client never sends its own.
- **Deck**: the player's pasted text (≤ 60,000 characters) or one link.
  Answer: a name, at most 250 rows of count (1 to 250), card name (≤ 141
  characters, the longest printed name), optional set code and collector
  number, and the section (main, side, commander). Card names are checked
  against the catalogue by the client, which lists what it does not know.

The limits are constants in `central-api`, so both sides check the same
numbers. `Task`, `Declined` and `Cause` read a word a later Central adds
as `other`, so a new task, reason or cause costs an older client that
entry and nothing else. What a client sends (`Tier`, `Language`,
`Surface`, the ask's kind) stays closed: Central refuses a word it does
not know.

## 2. The model

Central speaks the OpenAI chat-completions dialect over
`central-outbound`, which DeepSeek, Google's Gemini API and others accept.
The operator names the base URL, the model, the key's file and, per tier
(`low`, `medium`, `high`), the reasoning effort, the token cap and the time
limit (`docs/operations.md`). The client shows the tiers as "Schnell",
"Ausgewogen", "Gründlich" and the provider's display name, which the
operator sets and `Offer` carries.

Each call asks for a JSON object (`response_format`), with no tools. The
answer is read as the task's closed type (`deny_unknown_fields`), so a
field the model invents, a second object or prose around it refuses the
answer, and the job fails with `Unreadable`. Central never retries with
the model's own output in the prompt.

The provider's errors map to `Unavailable` (its outage, a refused key, a
limit) or `Timeout`. A provider that answers 429 or 5xx makes Central
offer nothing for a minute (`Offer.tasks` empty), so a run of players does
not each wait for a dead provider.

## 3. Injection

The defence is the shape, not a promise in the prompt:

- **Closed output.** Every field is an enum, a bounded number, an index
  into a list the client sent, or a bounded single line without control
  characters (`Answer::check`). The search filter is one line of at most
  300 characters whose keys Central checks against the language's own list
  of keys; the client parses it with its own parser and refuses one with a
  key it does not know.
- **No free text from a page.** The deck task carries no note: what the
  client says about an import ("3 cards not found", "read from
  archidekt.com, please check") it composes itself. The search and table
  notes come from the player's own words; Central still removes anything
  shaped like a link from them.
- **Review before effect.** A filter is undoable and changes nothing kept;
  a table plan fills the sheet and the player presses "Tisch erstellen"; a
  deck lands in the import dialog's preview and the player presses "Deck
  übernehmen". So the worst an injected answer can do is fill in something
  the player sees and declines.
- **Fences.** The page's text and the player's words sit inside fences of
  a fresh random token. Text that tries to close the fence cannot guess it.
  The system prompt names the fence and says what is inside is data.
- **One shot.** One model call per job. No answer goes back into a prompt.

## 4. Fetching a page

Only for the deck task, only for one link the player pasted and pressed
"Seite abrufen" for:

- The link is `https://` with a DNS name (no address literal, no user, no
  port but 443), at most 2,048 characters. Hosts the operator excludes are
  refused before any request; Moxfield is excluded from the start, since it
  refuses automated requests (Baylee's `baylee-deckio/src/source.rs`).
- `central-outbound`: public addresses only, pinned at resolution, HTTPS
  only, no proxy, no redirect (a redirect is `PageRefused`), port 443,
  connect 3 s, whole call 8 s.
- Central asks the site's `robots.txt` first and fetches nothing it
  disallows for every agent or for Central's.
- No cookie, no `Authorization`, a fixed user agent naming Baylee Central
  and its public page. A 401 or 403 is `PageNeedsSignIn`, anything else
  but 200 is `PageUnreachable`.
- The body is read up to 2 MiB; a longer one is `PageTooLarge`. Only
  `text/html`, `text/plain` and `application/json` are read.
- HTML is reduced to its text in Central's process by a linear pass written
  for it (no parser crate, no new dependency): the contents of `script`,
  `style`, `noscript`, `template` and `svg` are dropped, tags become
  spaces or line breaks, a closed list of entities is decoded, whitespace
  is collapsed, and the first 60,000 characters are kept. It is safe Rust
  over at most 2 MiB, so unlike the picture worker it needs no process of
  its own.

The legal side (whether Central may fetch a deck site's page at a player's
request) is the owner's decision and is recorded in Baylee's
`docs/legal.md` before the fetch is switched on.

## 5. Budgets

In memory, like the request limits: a restart forgets them, which a deploy
causes and nothing else. The provider's balance stays the hard limit of
money.

| Budget | Default | Operator |
| --- | --- | --- |
| Running requests per account | 1 | fixed |
| Requests per account per UTC day | 30 | `CENTRAL_ASSISTANT_DAILY` |
| Running requests in all | 8 | `CENTRAL_ASSISTANT_RUNNING` |
| Requests in all per UTC day | 2,000 | `CENTRAL_ASSISTANT_DAILY_ALL` |
| Tokens out per call | per tier | `CENTRAL_ASSISTANT_TIERS` |
| Jobs held, running and finished | 256 | fixed |

A request is counted when its job starts and given back when Central
fails before the provider was called. A finished job is kept two minutes
for its poll; a running one is ended after its tier's limit. `Cancel`
drops the job; a call already out finishes and its answer is thrown away,
and its running slot is held until then.

## 6. Privacy and logs

The provider gets the task's text: the player's sentence, the current
filter or the client's lists, the pasted text or the page's text, and the
client's language. Nothing else. Central's privacy text names the provider
as a recipient before the operation is switched on in production (an owner
decision, like the provider itself).

A job logs its task, tier, outcome, duration and the provider's token
counts. It never logs the sentence, the filter, the page's address or text,
or the answer; a unit test holds that the log line of a job carries none
of them.

## 7. What it does not do

No conversation: every request stands alone. No card knowledge in Central:
the client resolves names, legality and prints. No pictures. Nothing is
stored beyond the in-memory job and budgets.

## Order

1. The wire and `Offer`, answering "nothing offered" (this pull request).
   Baylee pins it and builds the client against a fake.
2. Jobs, budgets, the provider adapter, search and table.
3. The deck task from pasted text, then from a link once the owner agreed.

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
  names and card names that are never link-shaped (`://`, `www.`, `@`;
  none of the 34,480 card names Baylee indexes is). `link_shape` takes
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
