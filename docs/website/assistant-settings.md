# Assistant requests and settings

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for assistant requests and settings. **For** website developers.

**In short.** The service bounds the text, checks the model’s answer and charges each request to a budget.

## 1. The wire

One new native operation, `Request::Assistant { request }`
(`central-api/src/assistant.rs`). No existing type gains a field, so no
client of today reads anything new.

| Request | Answer |
| --- | --- |
| `Offer {}` | `Offer { tasks, tiers, provider, left, daily }`: what is offered to this account now. `tasks` empty when nothing is |
| `Ask { tier, language, ask }` | `Asked { job, within_secs }`, or `Declined { reason }`. `language` (`en`, `de`) is the client's, for the note. Help with a zone may also hear `Unlisted { cards }` or the reason `too_large` ([above](assistant.md#help-with-a-zones-cards)) |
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
  note of what it understood. The pool holds cards, not printings: a
  finish (foil, etched), an artwork, a frame, a crossover look, a printed
  language or a price is chosen in the deck, through the client's printing
  picker ("Druck wählen…", "Choose printing…"), and the prompt says so.
  Words the language cannot express leave the box's filter as it was
  (`is:playable` for an empty box, since an answer's filter is never
  empty), and the note must then say plainly what the search cannot do;
  where it does not, Central gives its own (implementation pass 6).
- **Table loop rules** are opt-in. The offer lists the extra capability
  `table_loops`, ignored as an unknown task by older clients. A create form
  that sees it may send `loop_rules: true` on a normal table ask. Only then
  may the checked answer contain `loops` with `off`, `break` or `draw`.
  An absent value preserves the chosen rule. The client previews it in the
  form and still requires the player to create the table. Seat presets
  cannot opt in. Older clients receive the original shape.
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
`central-outbound`, which DeepSeek, Google's Gemini API and others accept,
or Anthropic's Messages API.
An administrator sets the kind of API, the base URL, the model, the key
and, per tier (`low`, `medium`, `high`), whether it is offered, the
reasoning effort, the token cap and the time limit (§8). The client shows
the tiers as "Schnell", "Ausgewogen", "Gründlich" and the provider's
display name, which the administrator sets and `Offer` carries.

The kinds differ only where their endpoints do: OpenAI's own API takes
the token cap as `max_completion_tokens`, every other kind as
`max_tokens` (Baylee's `baylee-seat/src/llm/openai.rs` found that live on
31.10.2026); `reasoning_effort` is sent only where a tier sets an effort.
An answer cut off by the cap (`finish_reason: length`) or an empty one is
`Unreadable`.

Anthropic's Messages API is the one kind of its own: a call goes to
`{base}/messages` with the key as `x-api-key` (not `Authorization`) and
`anthropic-version: 2026-10-21`; the body carries the system prompt as
`system`, the player's fenced words as the one user message, the cap as
`max_tokens` and a tier's effort as `output_config.effort`. It has no
JSON mode, so the prompt alone asks for the object, which the reading
already finds alone or in one code fence; no temperature (that version
refuses one) and no prefill. Current Claude models think before they
answer, and that thinking counts against `max_tokens`: a tier's cap is
set with room for it. The answer is its `text` blocks, its thinking
passed over; one that stopped other than by itself (`stop_reason`
`max_tokens`, `refusal` or anything but `end_turn` and `stop_sequence`)
or holds no text is `Unreadable`, and Anthropic's 529 ("overloaded")
rests the provider like any 5xx.

Each call asks for a JSON object (`response_format`; the Messages API
by its prompt), with no tools. The
answer is read as the task's closed type (`deny_unknown_fields`), so a
field the model invents, a second object or prose around it refuses the
answer, and the job fails with `Unreadable`. Central never retries with
the model's own output in the prompt.

The provider's errors map to `Unavailable` (its outage, a refused key, a
limit) or `Timeout`. A provider that answers 401, 403, 429 or 5xx, or that
cannot be found or connected to, makes Central offer nothing for a minute
(`Offer.tasks` empty), so a run of players does not each wait for a dead
provider, and a refused key does not spend everyone's daily count one
quick failure at a time; a save ends the minute at once. A slow answer
rests nothing. A failure Central caused before the provider was called is
given back to the account's count.

## 3. Injection

The defence is the shape, not a promise in the prompt:

- **Closed output.** Every field is an enum, a bounded number, an index
  into a list the client sent, or a bounded single line without control
  characters (`Answer::check`). The search filter is one line of at most
  300 characters whose keys Central checks against the language's own list
  of keys; the client parses it with its own parser and refuses one with a
  key it does not know.
- **No free text from a page.** The deck task carries no note: what the
  client says about an import ("3 cards not found", "read by the
  assistant, please check") it composes itself. The search and table
  notes come from the player's own words; Central still removes anything
  shaped like a link from them. The one note Central writes itself is
  fixed text: a search that expressed nothing and said nothing is told
  "Nothing in your words could be written as a filter." in the client's
  language.
- **Review before effect.** A filter is undoable and changes nothing kept;
  a table plan fills the sheet and the player presses "Tisch erstellen"; a
  deck lands in the import dialog's preview and the player presses "Deck
  übernehmen". So the worst an injected answer can do is fill in something
  the player sees and declines.
- **Fences.** The page's text and the player's words sit inside fences of
  a fresh random token. Text that tries to close the fence cannot guess it.
  The system prompt names the fence and says what is inside is data.
- **One shot.** One model call per job. No answer goes back into a prompt as
  text: an earlier proposal for a waiting room returns as its own closed steps
  and is checked again ("Changes in a waiting room").

## 4. Fetching a page

**Not built.** The deck task reads pasted text only (decided 2.12.2026,
recorded in Baylee's `baylee:docs/legal.md`, "The assistant's deck import reads
pasted text, not deck sites"): Moxfield's and Archidekt's terms forbid
automated requests, and MTGGoldfish's are a grey area the owner may free
later. `Task::DeckLink` is never offered, and an ask with a link is
declined `NotOffered` before any prompt is made. The rest of this section
is the shape a fetch would take for a site whose terms allow it, after the
owner's recorded okay.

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
`baylee:docs/legal.md` before the fetch is switched on.

## 5. Budgets

The counts are in memory, like the request limits: a restart forgets
them, which a deploy causes and nothing else. The limits are settings
(§8). The provider's balance stays the hard limit of money.

| Budget | Default | Range |
| --- | --- | --- |
| Running requests per account | 1 | fixed |
| Requests per account per UTC day | 30 | 0 to 16,384 |
| Running requests in all | 8 | 1 to 128 |
| Requests in all per UTC day | 2,000 | 0 to 1,048,576 |
| Tokens out per call | 2,048, 4,096, 8,192 by tier | 256 to 131,072 |
| Time per call | 20, 45, 90 s by tier | 5 to 1,024 s |
| A deck job, a structured log explanation, a waiting room's changes or help with a zone's cards, at least | 4,096 tokens, 60 s | within the two above |
| Jobs held, running and finished | 256 | fixed |

The ranges were widened on 4 December 2026 (owner: higher limits; migration
000063 repeats them in the table's CHECKs): a large model's whole answer, a
slow model on the operator's own machine. Every top is a power of two, and
the page offers the powers of two in each range beside free typing (§8).

**The time a client is told.** An offer and a started job say a tier's
time as at most 120 seconds (`MAX_WITHIN_SECS`, `settings::said_secs`),
whatever the tier is set to: the clients released before the ranges were
widened take no longer time for a plausible answer and would show no
assistant at all. The time said only draws the progress; a client keeps
asking how its job stands until Central says it ended, so a job set to run
longer has all of its tier's time (`MAX_TIER_SECS`) before it fails with
`timeout`.

A request is counted when its job starts and given back when Central
fails before the provider was called. A finished job is kept two minutes
for its poll; a running one is ended after its tier's limit. `Cancel`
drops the job; a call already out finishes and its answer is thrown away,
and its running slot is held until then.

## 6. Privacy and logs

The provider gets the task's text: the player's sentence, the current
filter or the client's lists, the pasted text or the page's text, a waiting
room in numbers with the names the host's words have, the sentences and steps
of an earlier proposal for it, the excerpt of a game's log a player asks
about, the cards of a zone with their texts and, for advice, the board in
numbers ([above](assistant.md#help-with-a-zones-cards)), and the client's language. Nothing
else. Central's privacy text names the provider as a recipient before the
operation is switched on in production (an owner decision, like the provider
itself).

A job logs its task, tier, outcome, duration and the provider's token
counts. It never logs the sentence, the filter, the page's address or text,
or the answer; a unit test holds that the log line of a job carries none
of them.

## 7. What it does not do

No conversation: every request stands alone, and one that goes on from an
earlier proposal brings it along. No change of its own, for an administrator
or a host neither. No card knowledge in Central but the names and texts of its
catalogue: the client resolves names, legality and prints. No pictures. Nothing
is stored beyond the in-memory job and budgets.

## 8. Settings

The owner asked on 2.12.2026 for the provider to be set in Central's
administration, "Sammt API Art, API Key, API URL, etc.", instead of in the
service's configuration file. So the settings are one row in the database
and one page of the administration, `/account/admin/assistant`.

| Setting | Range |
| --- | --- |
| On | off by default; on needs one tier offered (the key is optional since 4.12.2026) |
| Kind of API | DeepSeek, Gemini, OpenAI, Anthropic (4.12.2026), OpenAI-compatible |
| Base URL | `https://` and a lowercase DNS name with a dot, or `http://` and a local host (`localhost`, a loopback, private or VPN address, below); then an optional port, a path, no user, query or fragment, at most 200 characters, no trailing `/` |
| Model | 1 to 100 of `A-Z a-z 0-9 . _ : / -` |
| Display name | one line of at most 40 characters, not link-shaped (a domain with a path is allowed, as "z.example/model"); players read it |
| Key | optional (4.12.2026); 20 to 255 visible ASCII characters; write-only |
| Per tier | offered, effort (none, low, medium, high), token cap, time (§5) |
| Budgets | §5 |

The kinds preset the form (DeepSeek `https://api.deepseek.com/v1`, Gemini
`https://generativelanguage.googleapis.com/v1beta/openai`, OpenAI
`https://api.openai.com/v1`, Anthropic `https://api.anthropic.com/v1`);
Central stores what was saved, and the kind decides the token cap's name,
and for Anthropic the Messages API with its own path, headers and body
(§2). Every address is held to
`central-outbound` at the call: an `https://` one to public addresses on
the port it names (443 without one), no redirect.

**Local model servers.** "Doch http lokal sollen
zugelassen sein (lm studio z.B.)", also on the live host: LM Studio or a
llama.cpp server can run on Central's own machine, and a model host such
as the laptop can be reached across a VPN. So a base URL may also be `http://`
to `localhost`, a numeric loopback or private IPv4 address (`127/8`,
`10/8`, `172.16/12`, `192.168/16`), the shared space VPNs number their
peers in (`100.64/10`), or in brackets the IPv6 loopback or a unique local
address (`fc00::/7`), each written as Rust prints it, with a port. A name
other than `localhost` stays `https://`. At the call such a URL goes
through `central-outbound`'s `local_agent`, which dials only those
addresses, never a public one and never a link-local one (where a cloud
host answers about itself), whatever `localhost` resolves to; an
`https://` URL never reaches them. The key is bound to the host with its
port, so a server on another port is another host. A local server is
reached by whoever administers this page, which is why the page asks for a
fresh sign-in: the reach is the same as the provider's, a `POST` of the
chat request to `{base}/chat/completions` (or the Messages API's to
`{base}/messages`), a path no `?` or `#` can cut short, read only as a
chat completion (or a message).

**The key is optional.** "API Schlüssel ist optional.
Bitte so machen und kennzeichnen." The page labels the field optional; on
without a key is saved, and the desk then asks the server with no
`Authorization` header at all, as LM Studio and a llama.cpp server expect
by default. A hosted provider without a key answers 401, which rests the
offer a minute like any refusal (§5). A stored key that does not open, or
was entered for another host, is not the same as none: the desk offers
nothing until it is entered again or removed, and the page says so.

**Who changes it.** An administrator, with a fresh sign-in for every
change, as for a runner token: a new URL alone sends every player's text
somewhere else. Each change writes `assistant.settings_changed` to the
audit log with the numbers, the switches, the kind, the base URL's host
and what happened to the key (`kept`, `set`, `removed`); never the key,
never the path, model or display name. The host is recorded because where
the players' text goes is what an audit of this page is for.

**The key on the wire.** Only in `SetAssistantSettings`, as a
`ProviderKey`: checked for its shape when it is read, zeroed when dropped,
and redacted in `Debug`. No answer carries it or any part of it; the page
learns whether a key is set, the host it is bound to and when it was set.

**The key at rest.** Sealed with XChaCha20-Poly1305 (the
`chacha20poly1305` crate Central's vaults already use), under a key
derived by HKDF-SHA512 from the service's `opaque_setup` secret with the
salt `baylee-central/assistant-key/v1`, a fresh 24-byte nonce per seal,
and the format's version and the host as associated data. The
construction is in `central-crypto` behind its `server` feature and
recorded in [the crypto
protocol](../security/crypto-protocol.md#sealed-settings). It protects the key against a copy
of the database alone: a dump, a read through the store's role, a replica.
It does not protect it against the backup set, which holds
`/etc/baylee-central/*.json` beside the dump (`baylee-backup`'s
`baylee:docs/backup.md`), against root on the host, or against the running
process. `opaque_setup` never changes while accounts exist (every OPAQUE
record depends on it), so a seal lives as long as its key. A seal that
does not open (a database restored under another installation's secret)
reads as no key: nothing is offered, the page asks for the key again, and
the service starts as before.

**Bound to its host.** The row keeps the host the key was entered for. A
save that changes the host keeps no key: it carries a new one or none.
Removing the key leaves calls without one (until 4.12.2026 it switched the
assistant off). So the key leaves Central only in the `Authorization`
header of a call to the host it was typed for.

**Reloading.** The row carries a revision that every save raises. After a
save the service reads the row back and hands it to the desk, which takes
a revision only if it is newer than the one it holds, so two saves in a
race end on the later one. The desk also reads the row at the start and
every five minutes. A read that fails keeps what the desk holds.

**Development.** `--dev-accounts-stdin` reads the same row from its own
database. Its configuration may switch on a fake model instead (PR 3),
which calls nothing; the production configuration has no such field.
Without it a development Central calls what the row names, a model server
on the developer's machine (`http://127.0.0.1:1234/v1`) included.
