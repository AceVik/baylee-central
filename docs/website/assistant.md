# What the assistant can do

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for what the assistant can do. **For** client and service developers.

**In short.** Central sends a bounded request to the model and checks the answer before returning it to the client.

## What it must keep

Assets: the provider's key, at rest in Central's database and in use, and
its balance; Central's availability for sign-in, chat and ranked; what a
player types and what a page holds (it reaches a third party); the player's
trust that what the assistant fills in is what they asked for; Central's
network position (it must not become a proxy into private networks or onto
the web for anybody).

Callers: a signed-in native session of a person's account that accepted
the terms in force. Not the website (the client is the only place it is
used, but for an administrator's [drafts for AI players](#drafts-for-ai-players)),
not an AI account's session (a runner has no use for it), not a
gateway, not a stranger. An administrator sets the provider, its key and
the budgets on the website (`assistant-settings.md` §8), with a fresh
sign-in. The provider is a third party: its answers are untrusted input.
A fetched page is hostile input.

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
   only in the `Authorization` header of a call to that host
   (`assistant-settings.md` §8).

## Game explanations and voluntary report reviews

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

## Structured log explanations

Native signed-in clients can opt into `log_explanation` only when the
session offer includes it. Legacy tasks and their wire shapes stay unchanged.
Central binds every user and event reference to one English Oracle entry,
printing ID and finish before charging. A missing catalog entry, invalid
finish or unavailable English text declines the whole request as not
offered, at no charge; tokens, emblems, digital and art-series printings
and languages outside the card search's are not in the catalog, so a
client leaves them unlinked. No client field can replace the catalog. See
[operations](../operations.md#assistant-card-catalog).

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

## Waiting-room host proposals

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

## Changes in a waiting room

Owner, 23 December 2026: what a host can do in the waiting room, the assistant
should be able to do on the host's word, with a clear proposal first that the
host accepts, refuses or answers with another sentence. The one action of
[the proposals above](#waiting-room-host-proposals) could not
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

The suggestion describes the room supplied by the client. Only the
requesting player sees it.

## Drafts for AI players

Owner, 22 December 2026: an administrator configures the AI players
([AI players](../play/ai-setup.md) §11, §12) with the assistant's help too.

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
a [structured log explanation](#structured-log-explanations),
and Central finds them all before it counts the ask. Where one is missing the
answer is `unlisted` with the places of the missing cards, at no charge, so the
client can ask again without them; nothing else is answered so. A request whose
texts pass the 128 KiB is declined with a word of its own, `too_large`, at no
charge too: fewer cards may fit. The texts are added up before anything is built
from them, since an account with nothing left may ask as well. A log explanation
that is too long goes on hearing `not_offered`: released clients ask again
without its cards on that word alone. The task is offered only while the
catalogue is there ([operations](../operations.md#assistant-card-catalog)).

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

The assistant explains the view supplied by the client. The game host
decides which actions are legal.

## Related pages

- [Assistant requests and settings](assistant-settings.md)
- [The assistant · implementation record](../history/assistant.md)
