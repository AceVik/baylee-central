# AI players · settings review

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Implementation and adversarial pass of §11 and §12 (22 December 2026)

What §11 and §12 add to the invariants above, and where each is held:

1. **A match is played with a deck an administrator put in the draw and the
   runner's check passed**, wherever Central holds the AI's decks. `Offer` and
   `OfferDecks` ask the same question (`offers::allowed`): only commitments of
   versions in force, in the draw and passed, in the transaction that writes
   the offer; and the seat is bound to the drawn commitment as before. A
   changed or removed deck withdraws the offer that names it.
2. **Nobody chooses the deck for an opponent.** The draw stands before the
   pairing asks who it is. The runner cannot draw again by renewing, and a new
   draw follows each match, a void one included.
3. **A person's rating cannot be set.** The gate takes administrators of the
   website alone; the store asks for the AI's row; the foreign key of
   `ai_rating_changes` refuses the rest.
4. **A prompt is a language model's alone** and leaves Central only for a
   runner session of that account. A house or Baylee AI's answer has none even
   if a row stood there.
5. **A model's change is bounded in Central**: what the last loss earned, the
   forbidden cards, the reserve and the version it changes are checked under
   the lock of the AI's row, so two sessions of one AI cannot spend it twice.

Checks, as run by the store suite (`cargo xtask postgres --ai-only`,
`ai_setup.rs`) on PostgreSQL 18: creation with ratings, decks and prompt; the
choice of a list, template and copy; a check of an older revision, a foreign
deck and a second commitment refused; offers of unchecked, removed and
foreign decks refused, in a set and as an older runner's single deck; a
version checked again and refused, still found by a match that began with it;
a ready-made deck another runner reports; who changed a prompt gone with the
account and after three years; an offer renewed thirty times keeps its deck, and the
draws of many matches reach every deck; what a loss earns, a stale version, a
forbidden card; a change taken back; the bounds, a person's account, a
switched-on AI and an unsettled match refused for a rating; a season carried
over; no badge; a match played out, after which each AI moved from the Elo it was
given and each deck from 1,750; the removal of an AI with all of it.

**The page keeps what is typed.** It reads everything again after each change,
and puts what it read into a field only where nothing is typed. A deck or a
prompt is sent with the version it changes, so another's change in between is
`Conflict`; the limits and the rules for own changes have no version, and the
page reads them once more right before it sends them. Either way the other's
version stands beside what is typed, and the administrator takes it or keeps
their own and saves that over it. A closed deck keeps its text, a deck taken
away in the meantime leaves it as a new list, and the browser asks before a page
with unsaved text goes. What a change does to a match under way is said before
it is saved.

What the design leaves to others: colours and sets are held by the runner's
check, because Central knows no card, and every deck is checked again by the
game host at the table, as a person's is. Deck lists of AIs are kept in clear,
unlike a person's library: they belong to nobody.

Still to build: a key of the page's own for `Create` and `AddDeck`, so that a
request sent twice makes one AI or one deck (today the page reads everything
again after a lost answer and shows what is there); and a run of the previous
binary's tests over the new schema.
