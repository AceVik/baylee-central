# Setting up an AI player

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for setting up an AI player. **For** game integrators.

**In short.** Central keeps the playing settings and records who changes a rating.

## 11. The setup at Central

Owner, 22 December 2026: an administrator configures an AI on the website,
with several decks, one drawn for each match, and a prompt for language
models. Until then the runner's machine held all of that and Central only
the limits. Now Central can hold it, and the runner reads it.

**The mind** is fixed when the AI is created, as before (`kind`, `profile`).
The people who met this AI met that mind, and its rating is that mind's. "Copy
as new AI" on the page takes everything else into a new account instead. The
choice offers the house's levels, what the runners announced
(`ai::Request::Announce`) and what the AIs here play already. No key for a
model ever reaches Central: the runner keeps its own.

**Decks.** An AI has at most 16 decks a format, each with its versions. A
deck comes from a pasted list, a ready-made deck or another AI's deck, and is
a copy of its own from then on. Central reads the text into rows (copies,
name, section) and knows neither cards nor legality. The runner fetches each
version, runs the code a host runs on a person's deck, and answers with the
frozen deck's commitment or with the reasons (`Checked`). Until then the page
says "being checked", and the AI plays with its others. Without a deck in the
draw that passed it makes no offer, the page says so, and it cannot be switched
on (`SetAiEnabled` is `Conflict`; an AI without any deck here, which plays its
runner's, can). A change is a new version and
is checked again; the versions before stay, so a change can be taken back and
a match under way still finds its cards (`Recall`).

As soon as an AI has one deck here, the decks here are all it plays. An AI
with none plays the decks on its runner's machine, so nothing changed for the
AIs that existed.

**The draw.** The runner offers every deck that passed (`OfferDecks`), and
Central keeps the set in `ai_offer_decks`. It draws one of them evenly
(`gen_random_uuid`, PostgreSQL's strong generator) into `ai_offers.commitment`
when the offer is made, and again in the transaction whose match used it. So
the deck is drawn before anybody knows the opponent, one draw serves one
match, and the seat is bound to one commitment exactly as a person's is.
Renewing an offer keeps the drawn deck while the set holds it: asking again
never draws again. Fill-in and the carousel read the commitment as before.
Central takes only commitments of versions in the draw that passed, from an
offer of a set and from an older runner's offer of one deck alike; another
answer is `Conflict`, on which the runner reads the setup again. Where
Central holds none of the AI's decks, its runner offers what it has.

**A check again.** A runner checks a version anew when the host's card data
change. A version then refused leaves the offers; its former commitments, the
last eight, stay beside it (`ai_deck_versions.earlier`), so that a match that
began with one still finds its list.

**Ready-made decks** belong to the AI whose runner named them first: its
runners keep them up to date, another's report of the same key changes
nothing, and they go with that AI or 30 days after the last report.

**What a deck starts at.** Deck ratings stay per deck, by the rule for
everybody's (`docs/gateways/ranked.md`, "What a deck counts and where it starts"): a new
one starts at 1,750, a changed one with its edit deduction. An administrator's
start rating (§12) is the AI's own Elo and sets no deck's.

**The prompt**, at most 4,000 characters, is a language model's alone, shown
and edited by administrators only and kept by version. The runner puts it
after the seat's own rules, marked as the operator's wishes: it adds to the
rules on honesty, hidden information and legality and replaces none.

**A model that changes its decks.** Off unless an administrator allows it:
how many cards after a loss (0 or 1) and after one by which it fell a
division or a league (0 to 3), colours, sets and forbidden cards. One card out
and one in is one card. What counts is the last match played with that very
deck: a win, a match the house finished (§13) and an unfinished one earn
nothing, and what was changed since the loss is taken off. A deck can hold a
**reserve**, a list an administrator gave: then only its cards come in, and
what goes out waits there. Its last card stays in it, since a deck without a
reserve takes any card. Central counts the cards, holds the forbidden ones
back and refuses a change from an older version. Colours and sets need card data, which the
runner's check has. Each change is a version with the model's reason, which
an administrator reads and can take back.

**A ban list changed.** A deck in force that the runner's check now refuses is
no longer offered. Its model may mend a deck that has a reserve, twice in a row
at most (`MAX_REPAIRS`), whatever its rules say about other changes: the request names the banned cards, and Central takes it only for a
refused version, only if no other card goes and no more cards come in than
went. Such a version is marked (`ai_deck_versions.repair`) and counts against
nothing. Central knows no ban list; the runner reads it at the game host.

**What the runner says.** The page shows whether the runner read the last
change (`ai_setups.read_revision`), and why an AI that is on makes no offers,
from a closed list (`setup::Problem`): nothing of the machine reaches the
page.

**An older runner** never asks for a setup. It plays its machine's decks as
before while Central holds none for the AI; from the first deck here on its
offers are refused and it plays nothing until it is updated, and the page says
that its runner has not read the setup. **An older Central** refuses the
question, and the runner plays its machine's decks.

**Who changed it.** A deck, a version, a prompt and a rating set by hand name
the administrator's account for as long as that account exists and for three
years at most, as the audit does: a reference that empties itself, and the
operator's daily sweep. No words of an administrator are kept beside them.

## 12. A rating set by hand

An administrator can give a new AI a start rating in each format and change
an AI's rating later, from 500 to 2,239: Master and above are only played for
(their gate also asks for six months and recent games). An AI with a place in
an upper league can be set up to 2,700 (§13).

- **Only an AI, and only while it stands still.** The AI is switched off and
  no match of its can still settle; otherwise the answer is `Conflict`. The
  store asks for the `ai_players` row, and `ai_rating_changes` refers to it,
  so the database refuses a person's account as well.
- **What it sets:** the public and the search Elo, the score and the placement
  estimate behind them, the outstanding allowance (0) and the rank that
  follows from the Elo.
- **What stays:** confirmed games, results and dates, so an AI in its ten
  placement games stays unranked until it played them; every receipt; every
  deck's rating; and what each opponent won or lost.
- **A new season** that the AI has not played in gets its row now, as its
  first match there would write it: the career carried over, and the deck
  versions with 40 games frozen as references (`scoring::players::load`).
- **No badge.** The trigger that records a season's badges, and with them
  the cosmetics, passes such a write by (`central.rating_by_hand`, set for
  the one statement).
- **It is seen.** `ai.rating_set` stands in the audit with the format and both
  numbers, and the page shows every change and who made it.
  [Runner sessions](ai-players.md#2-how-the-runner-signs-in) cannot request
  an account export. Opponents keep their own receipts in their exports.

## 13. The AIs of the upper leagues

Owner, 23 December 2026: from Platinum up every league gets a few language
models, so that whoever climbs there finds an opponent and a goal. They play
people alone, each with several decks of that league, and an administrator
sets everything on the website. Where no person of that strength searches yet,
they simply wait.

**The plan.** `ai_leagues` says for each of the five leagues how many AIs it is
to have (0 to 8) and how hard they think (`Effort`); `ai_models` lists the
models: a key, the provider, the model's ID as the provider writes it, the
label players see, the lowest league it plays in, the ways to it in their
order, and its turn as a substitute. "Create the missing AIs" (`Fill`) makes
them: each takes a model of its league that plays there least, a start rating
spread evenly over the league, and three decks per format from the league's
list (`ai_league_decks`, brought by the operator's plan, `docs/operations.md`),
those held least first. A new AI is switched off.

**Who meets whom.** A league AI is found by a search only within 350 Elo of its
own, by the queue's Elo of both, at most twice by the same person in six hours,
and never by another AI: the carousel answers `Off` for it. The rules of §3
hold beside that.

**Its rating.** It is set by hand with its place (§12) and moves with each game
like anybody's. Three things differ:

- It counts as placed: its rank follows its rating from the first game, up to
  Champion, without the months and games a person needs there. It holds no
  numbered Champion place, takes nobody's, and earns no badge.
- It stands on the boards of the AIs and of its league's filter "AI players",
  and not among "Everyone": the first place of a league is a person's.
- In its first 30 games in a format, since its rating or its mind was last set,
  the person's gain and loss against it are at most ten points, for their
  deck as well. Another model ID and another effort are another mind: each is
  written down with its day (`ai_mind_changes`), and the 30 games begin anew.

With a new season its next offer sets it to its start rating again. In between
it moves freely; the page marks one that left the league it was put into.

**Its name.** It is made with a working name and cannot be switched on under it.
Its model proposes names, Central says for each what stands against it (the
form of a name, an office, a provider or model, an insult, a well-known
person, somebody's name here), and an administrator takes one. An answer never
says whose name it resembles. The language models that played before can be
asked in the same way; they keep their ratings and records.

**The ways to a model.** Keys and sign-ins stay beside the runner and never
reach Central; the page has no field for them. The runner says how each way
stands (`Paths`), from a closed list. A provider's limits (`ai_providers`) are
numbers the runner keeps to; an empty one is none, and the hard stop is the
limit set with the provider itself.

**When a model gives out in the middle of a match** the runner goes on with the
next way: the same model by its other way, then the substitutes in their turn,
then the house. No question of the game stays open. A substitute is reported
(`Substituted`) with its model and the turn before its first answer, and the
badge beside the name shows it from then on, where the model stands in
`ai_models`; the match counts as usual, with the ten-point cap. Where the house finishes (`HouseTook`), the badge says so
and the match counts as one against the house: for the person at the house's
rating, and the AI's own ratings stay. A match that changed hands, to a
substitute or to the house, moves the person and their deck by at most ten
points, whatever the AI's games. Only the runner of an AI with a place in a league may
say either, and the AI's page counts both for the day. A substitute plays that
one match only.

**A place taken away.** The AI keeps its decks, its name and its ratings, and a
rating above what any AI may be set to (`MAX_HAND_ELO`) comes down to it. Every
change of the plan stands in the audit with the account or the key and the
numbers.

## 14. Faults an AI noticed

A language model at a table reads every question and every card, so it notices
where the program does something else than the card or the rule says. It
reports that (`ai::Request::Fault`): the match, the turn, the question, the
cards, what it expected and by which rule, what happened, and the model and
version. The report comes to the administration's reports (`docs/operations/reports.md`)
with the label `ai`.

- **One fault, one report.** Reports of the same kind, question and cards are
  one entry with a count and its sightings (`ai_fault_sightings`), the first
  five in full. One marked done opens again when a newer version shows it; one
  with the label `misread` never does, nor one without the label `ai`, a
  person's report the fault was joined to.
- **What it may say.** The text is plain text everywhere. Both players' names
  are taken out by Central, from the model and the version too; a report holds no chat, and names no card that was
  hidden from the seat.
- **How much.** 25 a match and 50 a day per AI, and 300 a day of all AIs
  together. A report never holds up the game: the runner sends it beside the
  answer.

The consent a person gives before meeting a language model says that such a
fault is reported without their name.

Migration `m20261223_000080_league_ai` creates `ai_models`, `ai_leagues`,
`ai_providers`, `ai_league_players`, `ai_mind_changes`, `ai_paths`,
`ai_league_decks`, `ai_match_substitutes`, `ai_match_houses`,
`ai_deck_reserves`, `ai_exchange_rules`, `ai_names`, `ai_faults` and
`ai_fault_sightings`, and adds the column `ai_deck_versions.repair`. No right
on an older table changes, so the binary before starts over it
(`docs/operations.md`, "The setup of AI players").
