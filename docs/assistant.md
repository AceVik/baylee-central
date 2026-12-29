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

Assets: the provider's key, at rest in Central's database and in use, and
its balance; Central's availability for sign-in, chat and ranked; what a
player types and what a page holds (it reaches a third party); the player's
trust that what the assistant fills in is what they asked for; Central's
network position (it must not become a proxy into private networks or onto
the web for anybody).

Callers: a signed-in native session of a person's account that accepted
the terms in force. Not the website (the client is the only place it is
used, but for an administrator's [drafts for AI players](#drafts-for-ai-players-22-december-2026)),
not an AI account's session (a runner has no use for it), not a
gateway, not a stranger. An administrator sets the provider, its key and
the budgets on the website (§8), with a fresh sign-in. The provider is a
third party: its answers are untrusted input. A fetched page is hostile
input.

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
3. **Central fetches no page (§4).** Should a site's terms ever allow it,
   it fetches only what the player pasted, once, on their press:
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
6. **Unconfigured means not offered.** Switched off, or with a stored key
   that does not open, the operation answers that nothing is offered, and
   the client shows no entry. A client newer
   than the Central it talks to hears `Rejected`, probes once per session
   and shows no entry either.
7. **The key goes to one host and is never shown again.** It is sealed in
   the database, bound to the host it was entered for, and leaves Central
   only in the `Authorization` header of a call to that host (§8).

## Game explanations and voluntary report reviews (18 December 2026)

The existing session offer adds `game_log` and `bug_review`. Older
clients ignore unknown tasks. A client must see the specific task offered
before asking. The same operator-configured provider receives both, with
the same account and global budgets, job isolation, timeout and expiry.
Disable the assistant in existing settings to stop new requests.

**Design.** The client must disclose the provider and send only a player's
explicit question or draft and a bounded excerpt from that player's
visible log. Exclude chat, names, credentials, replay state, screenshots
and other attachments. Free text can still contain private information.
Central has no game authority and cannot authenticate the excerpt.
The model has no tools and its response cannot submit, suppress or
modify a report, perform a game action or establish evidence of a fault.
Submitting without assistance must always remain available.

**Implementation.** Both asks carry a single-line `prompt` (1–400
characters for a question, 1–2000 for a draft) and `lines` (1–100
single-line events, 1–400 characters each, 12000 combined, optionally
an empty array for reviews). All input stays inside random fences
in the user message. A malicious line may still bias a model.
The only response fields are `explanation` (plain text, 1–1200
characters) and `misunderstanding` (boolean, always false outside
reviews). Render as inert text and attribute any saved note to the
model. Central rejects extra fields, common link forms, angle brackets
and directional overrides. The client must repeat answer validation.

**Verification.** API and assistant fixtures test Unicode limits, role
confusion, hostile log lines, malformed model answers and both provider
dialects. The native session fixture checks remaining quota after each
request. With the development fake only, include `test-warning` in a
draft to simulate a warning. A normal question never sets the flag.

## Structured log explanations (18 December 2026)

Native signed-in clients can opt into `log_explanation` only when the
session offer includes it. Legacy tasks and their wire shapes stay unchanged.
Central binds every user and event reference to one English Oracle entry,
printing ID and finish before charging. A missing catalog entry, invalid
finish or unavailable English text declines the whole request as not
offered, at no charge; tokens, emblems, digital and art-series printings
and languages outside the card search's are not in the catalog, so a
client leaves them unlinked. No client field can replace the catalog. See
[operations](operations.md#assistant-card-catalog).

The provider sees one fenced JSON document. The catalog contains the
canonical tuple, English name and English Oracle text. Input links use
compact indexes into that catalog. One-based event numbers include turn and
phase. Output links must repeat an exact tuple from the request. Marks are
inclusive ranges over this one excerpt with a fixed presentation kind.
Only Central supplies the image allowlist. A provider attempting to grant
image access gets an unreadable result. Restricted cards remain usable as
text. The model has no commands, tools or report action.

Windows cover three through nine turns, at most 100 events and 12,000 event
characters, 32 distinct tuples and a 128 KiB serialized evidence ceiling.
The client can respond to a bounded request for earlier turns with a fresh
metered ask. Neither the provider nor Central reads game history itself.
All observations remain untrusted. A valid printing reference proves
catalog membership only, never ownership or facts about a game. Like a
deck, a structured explanation may write at least 4,096 tokens and take
at least 60 seconds whatever its tier (§5): its answer and its excerpt
are longer than a filter's, and a cut-off answer is still charged.

## Waiting-room host proposals (12 December 2026)

**Design.** The new optional `room` task accepts one explicit request and a
chair count (2–8). It requires no session of the game, roster, pairing
address, deck catalogue, credential or local path. Central cannot identify
the host from these data and is never the authority for a game. The client
only offers this task to the host. A client seeing an older offer keeps
the three earlier tasks. Old clients read the extra task as `Other`.

**Implementation.** The same tier, account budget, cancellation, private
input handling and provider boundary apply. The model may suggest one
typed action in `central_api::assistant::room`. Numbers are one-based
and bounded by the request. Named choices must occur in the input.
Suggestions carry no gateway requests. A host sees a local preview,
and must confirm it while still the host of the same room. The client
resolves names and current pairing requests itself. The gateway rechecks
each operation, including locks, offer revisions and seat ownership.
Passwords and adapter keys remain in their normal private forms.

**Adversarial checks.** The provider reader rejects additional fields,
unknown actions, links, out-of-range seats, repeated recipients and
invented choices. The fake provider exercises a position swap through
the native SDK and local HTTP fixture in the PostgreSQL suite. No
production provider, account or game is needed for these checks.

## Changes in a waiting room (23 December 2026)

Owner, 23 December 2026: what a host can do in the waiting room, the assistant
should be able to do on the host's word, with a clear proposal first that the
host accepts, refuses or answers with another sentence. The one action of
[the proposals above](#waiting-room-host-proposals-12-december-2026) could not
express "seat the players of the two teams by turns", because it knew the
number of chairs and nothing else.

**Design.** A new task, `room_steps`, beside `room`, which stays as it is for
clients in the field. Those read the new word in an offer as `other` and never
ask for it; a new client on an older Central is not offered it and keeps to
`room`. The ask is the host's words and a picture of the room in numbers: for
each chair who has it (nobody, the host, a person, the house AI, a model), its
team and whether it is fixed or ready, and the room's rules. The answer is 1 to
24 steps of a closed list (`central_api::assistant::steps::Step`): who sits
where, teams, fixed seats, chairs, rules, starting positions, the room's and a
team's name, the ban list, AIs, their levels and decks, a person sent out of
the room, the host, the invitation, being ready, the start; and `cannot` with
one of thirteen reasons for what the words want and the room does not offer.
There is no note in it, and two kinds of text: a new name, which has to be in
the host's words, and the names of starting cards. A card's name is the model's own where the host writes
in another language, so it is either in the host's words or shaped as English
cards are called: at most 80 characters and 14 words, letters, digits and the
marks in card names, a capital letter in every word but the small ones between
them, no address and no control or direction sign; 12,000 characters together.
Every card name up to December 2026 is shaped so, and prose is not. A client
looks each up in its own cards and does not show one it does not find.

It changes nothing. The client works out what every step would change in the
room as it is at that moment, shows that, and sends what the host accepted
through the same controls the host presses. The game host judges each request
as before. Central never learns whether anything came of it.

**What the provider gets.** The words and the numbers. A name is in the picture
only where the host wrote it: the client looks the words up in its own room and
sends the piece of the sentence it matched (`called`, and the lists of decks,
ban lists and models), and Central refuses an ask with a name that is not in
the words. So the names of the people at the table, their decks and everything
else they wrote stay in the client, the provider still learns no one who is not
in the sentence, and a player who names themselves after an order has no way to
the model. The client sends no sentence that speaks of a password.

**An earlier proposal.** The host may go on from a proposal. The ask then holds
the earlier sentences (at most four) and the earlier *steps*, each with what
became of it: still open, refused, or not possible. They are the closed type
again and are held to the picture and the words again, so the only text that
goes back into a prompt is the two kinds named above. A step whose sentence is
no longer among the four told goes out of it (`StepsAsk::trim`, before the
client sends). This is still one call for one job, and Central keeps
nothing between two.

**Bounds.** Seat numbers count from 1 and mean who has that chair in the
picture; who sits where is a permutation of all chairs; what the room has once
stands once, and no chair gets more cards or decks from all steps together than
it holds. A person's chair is not given to an AI unless the same answer sends
the person away, their deck stays theirs, and only a person becomes the host.
What else fits the room the client works out, which knows it as it is by then,
and shows with the reason. A new name is a piece of the host's words, without a
link. A start and the host's readiness stand only where the words ask for them, in the new sentence or in the
ones before it while the start they led to is still open. A start is read only
out of a clause whose every word belongs to a request to begin the game, in the
client's languages (`steps/wish.rs`), so "start with 30 life" and "do not start
yet" are none. Elsewhere the reading puts `cannot` with `start` in its place, so
the host reads that this part was not taken, and the check refuses the step. A
name that is not in the words, a card that is not shaped as one and a chair that
is not the step's to give away are taken out in the same way. Any other entry
that is not right refuses the whole answer. The task has a deck's limits
(§5): 24 steps of eight seats are longer than a filter.

**Sending a person away.** Owner, 23 December 2026: the host of a waiting room
may remove a seated player, and the assistant may propose it (`remove_player`,
one step for one person). The host cannot undo it, so it stands only where the
host's own words send that very person away, and Central and the client both
hold the answer to that (`StepsAsk::asks_to_remove`):

- The person is named, by the name the picture has from the words or by their
  seat's number. "Remove everybody" names nobody. After a verb that is said of
  things as well, a seat alone is not enough: "remove seat 3" may be about the
  chair, "remove the player on seat 3" and "kick seat 3" are not.
- The part of the sentence that names them is a request to send somebody away
  and nothing else, by word lists in the client's languages
  (`steps/wish/away.rs`). "Swap Ben and me", "remove Ben's starting life",
  "take away a chair", "kick off" and "Ben is out of town" are none.
- The sentence has no "not", "if", "later", "somebody says" or the like, does
  not name the person again ("take Ben out and put Ben on seat 3"), is no mere
  question and is not taken back by the next one.
- What cannot be told apart is none. The host then removes the person by hand.
- Every name in the picture is blanked before the words are read, so what a
  player, a deck or a model is called is neither a verb nor a number.
- Earlier words count while the removal of this same seat is still open and the
  new words do not say that the person stays. A refused one needs new words.

Without that the reading puts `cannot` with `remove_player` in the step's place.
Only a person's chair can be meant: a removal of the host, an AI or an empty
chair becomes `cannot` with `unclear`, and the same person twice refuses the
answer. A chair that is freed so counts as empty for the other steps of the
same answer, whatever their order ("throw Ben out and put a strong AI there");
one whose removal was taken out does not, and the person cannot become the host.

**Implementation.** `central-api` (`assistant/steps.rs`) has the types and both
checks, `central-assistant` (`room.rs`) the prompt and the reading. The prompt
names every step the schema has, and its examples are read by a unit test. The
development model knows a few plain wishes, so the client can be driven without
a provider.

**Adversarial checks.** Asked and answered by tests:

- *Can a name reach the model that the host did not write?* No: another name,
  another case, an order as a name and a second line are all refused in the
  ask, over the real listener too.
- *Can a model that follows a hostile sentence do more than propose?* No: a
  step the list does not have, a field it does not know, a link, a seat that is
  not there and any text around the object refuse the answer, and an invented
  name or prose in a card's place is taken out of it. Its text is bounded so;
  its aim is not: which of the steps and seats it names is the model's reading
  of the words, right or wrong. The worst case is a proposal the host does not
  want, on the host's own screen: it says what it would do and waits.
- *Can somebody be sent away whom the host did not send away?* Not by a player's
  name that reads like an order, nor by a model that names another seat, an AI
  or everybody: each of these is a test, and so are requests and sentences that
  only look like one in every language of the client. The word lists are not
  the language, so an unusual sentence can still be misread; the step is then a
  line of the proposal that says it cannot be undone, and waits for the host.
- *Can an earlier proposal carry text back in?* Only a room's or a team's name,
  which must be in the host's words, and names shaped as cards are called. The
  client that sends them is the one whose player reads the answer.
- *Can the picture be used to spend more?* No: eight chairs, twelve names in
  each list, four earlier sentences and 24 earlier steps with 12,000 characters
  of card names are the most there is, and the job counts in the same budgets.
- *Does an ask or an answer reach a log?* No: the job's line has the word
  `room_steps`, the tier, the outcome and the token counts.

What stays: Central cannot tell whether the picture is true. A client that lies
about its room gets steps that do not fit it, and only its own player sees them.

## Drafts for AI players (22 December 2026)

Owner, 22 December 2026: an administrator configures the AI players
([AI players](ai-players.md) §11, §12) with the assistant's help too.

**Design.** On the pages of the AI players an administrator says in words
what they want or want to know. The assistant answers with one paragraph and
at most six drafts out of a closed list (`central_api::admin::ai::draft::Draft`):
a new AI, its name, label and limits, on or off, a rating set by hand, another
deck, a deck in or out of the draw, the prompt, and what a model may change in
its decks. It changes nothing. The page shows each draft with all of what it
would change and what follows from it, as the same change by hand does: where a
rating would stand on the ladder, a deck's cards also where it is a ready-made
one or a copy, and what a match under way keeps. Only the administrator's own
press sends the request it stands for (`Draft::request`), which is the one the
page's forms send: with the sign-in less than 30 minutes old, the store's checks
and the audit. A draft Central cannot take any more (a deck or a prompt changed
meanwhile, an AI that is still on) is refused like a form's. Drafts that wait
stay when the administrator asks again; the new ones stand under them.

It is an administrator's request (`AdminRequest::AiDrafts`) and exists on the
website's listener alone; the native `Request::Assistant` has no word for it.
Every step asks the store for the administrator again. The job belongs to that
account and counts in its budget (§5), and neither kind of job can be polled as
the other. It has a deck's limits and takes the most careful tier offered. The
page shows the card only while the assistant is offered.

**What the provider gets.** The administrator's words, and of every AI player
its name, mind, label, limits, ratings, decks by name with what the check said,
and its rules for own changes; the prompt only of the AI whose page it is asked
from. No account ID, no person, no opponent, no match, no key: Central holds
none for a runner. The lists carry numbers in place of IDs, and the answer
names an AI, a deck or a mind by its number.

**Implementation.** `central-identity` (`drafts.rs`) reads the lists as the
page reads them, `central-assistant` (`drafts.rs`) writes the fenced prompt and
reads the answer. One entry that names what is not there, leaves a bound or
gives a house AI a prompt refuses the whole answer. What it says is one
paragraph without a link, shown as text; a longer or link-shaped one is
dropped. The bounds in the prompt and the ladder in the data come from the
rules themselves, so neither can fall behind them.

**Adversarial checks.** The texts that others write into the lists are a
runner's reasons for a refused deck, a language model's deck names and an
administrator's prompts. All of them are inside the fence, and a runner's reason
that gives orders reaches the model as data (unit test). Should a model follow
it, the worst it can do is a draft on the page, which says what it would do and
waits. It can draft no administrator, no gateway, no person's account and no
setting for every AI, because the list has no such entry. A rating at or above
Master is refused here as in the form. The job's log line says `ai_drafts`,
its tier, outcome and token counts, and none of the words. Over the real
listener, an account without the role is refused, and after a finished job the
AI players read exactly as before.

## Help with a zone's cards

*29 December 2026.* In the client's zone dialog a player looks through a
library, a graveyard or another zone, or chooses cards out of one. The task
`zone_help` answers a question about these cards. It is a new question beside
the others: an older client reads it in an offer as `other` and never asks it,
and a new client on an older Central is not offered it.

**Design.** The ask (`central_api::assistant::zone::ZoneAsk`) is the player's
words, what the game asks (one word of ten, how many cards, what they must add
up to), the card the question comes from and up to eight cards the player points
at. It wants one of two things:

- `explain`: what the question or a card means. For every table, ranked too.
- `advise`: what to choose, and why. Only this one has a place for the board:
  the rows offered, each with whether it may be chosen, the player's own hand,
  and for every seat its life, its permanents and the size of its piles, with
  the turn and phase. An `explain` that brings any of it does not decode.

The answer is up to three marks, each a number and one sentence, and up to four
lines of plain text. A mark is a pointer. It chooses nothing, and the client
shows it beside the row and never as a tick.

**Two limits that Central cannot hold.**

- *Advice where another person plays.* Central has no authority over a game and
  cannot tell who sits at a table. That advice is offered only where no other
  person plays, and never in a ranked game, is the client's rule alone.
- *An explanation that gives no advice.* The compiled prompt of `explain`
  forbids to rank cards or to recommend one, whatever the words say. That is a
  prompt's promise and no check: no code reads whether a sentence recommends.

A changed client, or a sly question, gains by either what any chat window gives.

**What the provider gets.** The words, the question, and names and English rules
texts from Central's own catalogue; under `advise` the board as above. No
printing's ID goes there, only names. Seats are numbers. There is no field for a
name, a chat, a log, a deck, the order of a library or another player's hand,
and a field that is not on the list refuses the ask. What Central cannot see is
the client's duty: a face-down card and a card the player has not seen are not
named, only counted in `unlisted`, as tokens are.

**Bounds.** Each is a constant of `central_api::assistant::zone`.

| Part | Bound |
| --- | --- |
| Words | one line, 1 to 400 characters |
| Cards to choose, least and most | 0 to 250; a sum of mana values, power or counted symbols up to 999 |
| `cards` | 200 different entries of the catalogue, each named by some other field |
| `focus` | 8 |
| `offered` | 120 rows `[card, copies 1 to 99, legal]` |
| `hand` | 30 |
| `seats` | 8, exactly one the player's: life -999 to 9,999, 60 permanents, piles to 999 |
| Turn | 1 to 999 |
| Data for the model | 128 KiB |
| Marks | 3, each on another row or card; a sentence of 1 to 160 characters on one line |
| `say` | 600 characters on 4 lines, none of them empty |

An entry of `cards` that nothing else names is refused, so an `explain` reaches
no further than nine cards. Under `advise` a mark must be on a row that is
offered and legal; under `explain` on the source or a card in focus. A mark or
`say` has to be there. Nothing in an answer is shaped like a link, and no angle
bracket, control or format sign is in it ("What a model may write", below). One
thing out of bounds refuses the whole answer: it is `unreadable`, and it counts. Central takes away only the
space around a sentence and empty lines, and the one code fence that every
task's answer may stand in (§2).

**The catalogue.** Each card is an Oracle ID, a printing ID and a finish, as in
a [structured log explanation](#structured-log-explanations-18-december-2026),
and Central finds them all before it counts the ask. Where one is missing the
answer is `unlisted` with the places of the missing cards, at no charge, so the
client can ask again without them; nothing else is answered so. A request whose
texts pass the 128 KiB is declined with a word of its own, `too_large`, at no
charge too: fewer cards may fit. The texts are added up before anything is built
from them, since an account with nothing left may ask as well. A log explanation
that is too long goes on hearing `not_offered`: released clients ask again
without its cards on that word alone. The task is offered only while the
catalogue is there ([operations](operations.md#assistant-card-catalog)).

**What a model may write.** This holds for every text of an answer that a player
reads, whatever the task (`central_api::assistant`, `unlinked` and
`link_shaped`). A scheme, `www.`, `@`, Markdown's `](` and a domain with a path
(`name.top/`) are links, also where invisible signs part their letters. A domain
alone is none, because real cards name some. In 433,063 lines of card names,
rules and flavour text the two shapes new on 29 December 2026, `](` and the
domain with a path, find nothing that the older ones did not. Unicode's format
characters are refused: direction signs, zero-width spaces, soft hyphens, tags.
The zero-width joiner and non-joiner stay, for emoji and scripts that need them.
A player's own words may hold any of these, as pasted text does, and a card's
name copied out of a pasted list loses them.

**Implementation.** `central-api` (`assistant/zone.rs`) has the types and both
checks, `central-assistant` (`zone.rs`) the two prompts, the binding and the
reading. The numbers in the prompts are the constants of the check. The task has
a deck's floor of tokens and time (§5). The development model marks the first
rows that may be chosen, so a client can be driven without a provider.

**Adversarial checks.** Asked and answered by tests:

- *Can a card's text or the player's words give orders?* Both stand inside the
  fence, the rules text of every card too, though it is Central's own copy. A
  model that obeys a hostile text is refused where it marks a row that may not be
  chosen, writes an address or adds a field.
- *What can a turned model do at worst?* Mark three cards that may be chosen
  with a wrong sentence, on the asker's own screen. It names a number, and the
  client puts the card's name to it.
- *Can an ask cost more than a deck?* No: the same tokens, time and budgets, and
  the data is bounded before the ask is counted.
- *Does a word, a card or an answer reach a log?* No: the job's line has the word
  `zone_help`, the tier, the outcome and the token counts.
- *Does an answer come back after a cancel or the time limit?* No. Both count,
  since the provider was asked.

What stays: Central cannot tell whether the board is true or whether the player
may know it. A client that lies gets an answer about its own story.

## 1. The wire

One new native operation, `Request::Assistant { request }`
(`central-api/src/assistant.rs`). No existing type gains a field, so no
client of today reads anything new.

| Request | Answer |
| --- | --- |
| `Offer {}` | `Offer { tasks, tiers, provider, left, daily }`: what is offered to this account now. `tasks` empty when nothing is |
| `Ask { tier, language, ask }` | `Asked { job, within_secs }`, or `Declined { reason }`. `language` (`en`, `de`) is the client's, for the note. Help with a zone may also hear `Unlisted { cards }` or the reason `too_large` ([above](#help-with-a-zones-cards)) |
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
or Anthropic's Messages API (owner, 4.12.2026).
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
recorded in Baylee's `docs/legal.md`, "The assistant's deck import reads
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
`docs/legal.md` before the fetch is switched on.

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
numbers ([above](#help-with-a-zones-cards)), and the client's language. Nothing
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

## 8. Settings (design pass 2, 2.12.2026)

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

**Local model servers (owner, 4.12.2026).** "Doch http lokal sollen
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

**The key is optional (owner, 4.12.2026).** "API Schlüssel ist optional.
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
protocol](crypto-protocol.md#sealed-settings). It protects the key against a copy
of the database alone: a dump, a read through the store's role, a replica.
It does not protect it against the backup set, which holds
`/etc/baylee-central/*.json` beside the dump (`baylee-backup`'s
`docs/backup.md`), against root on the host, or against the running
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

## Order

1. The wire and `Offer`, answering "nothing offered". Baylee pins it and
   builds the client against it.
2. The settings: the row, the sealed key, the administration's page.
3. Jobs, budgets, the provider adapter, search and table, the development
   fake. The administration's connection check follows as its own change
   (pass 3b): it needs a job of its own, since a call outlives a
   connection's ten seconds.
4. The deck task from pasted text (pass 4). From a link: not built; the
   sites' terms are quoted in Baylee's `docs/legal.md`, and on 2.12.2026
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
  protocol](crypto-protocol.md#sealed-settings)); no dependency was added.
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
  development model instead ([native login](native-login.md)), switched on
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
  table's CHECKs ([PostgreSQL](postgresql.md)); the store's suite saves the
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
