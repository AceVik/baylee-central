# Ranked matches and ratings

[Documentation](../README.md) › [Gateways and Ranked](README.md)

**What this is.** A reference for ranked matches and ratings. **For** gateway and client developers.

**In short.** Central pairs players, assigns hosts and records ratings. The hosts run the game.

## Permanent division cosmetics

Completing ten placement games in a format starts the player's cosmetic collection.
Each reached player division earns a sleeve and a playmat for the whole account.
A jump from Gold IV to Gold II includes Gold III. Wood, Iron, Bronze and Silver
each have three divisions. Gold, Platinum and Diamond each have four. Paper,
Master, Grandmaster and Champion each have one set, for 28 sets in total.
Champion requires publication on the player track of the global Top 100.

Central derives ownership from its confirmed player badge ledger across
Standard, Highlander and Commander. The first acquisition persists through
demotion, another format and future seasons. The migration recognizes existing
players' highest recorded achievement and uses the migration time for older
acquisitions whose original timestamp was never recorded. Newly imported
assets become available immediately to qualifying accounts.

The native `Collection` request returns account-owned items with a ranked or
calendar source. Calendar-only clients keep their original `Inventory` and
`Claim` operations. Both sources use the same private media and per-deck
selection paths. Central checks ownership, the equipment slot and current seat
authorization before delivering the privately provisioned image.

## Play

The native client enters Standard, European Highlander or two-player Commander through its signed Central session. Each format has a player ladder and a deck ladder. The home gateway stays selected throughout a match. Personal contacts, private chat and the deck vault retain their Central account scope.

## Who can do what

| Operation | Authority |
| --- | --- |
| Read seasons, division boards or public profiles | Anyone, including a signed-out native client. The native and browser listeners apply the directory rate budget. |
| Read a player's finished ranked games | The player, with their own session; anyone else only while that player's profile is public, and an opponent is named to them only while the opponent's is too ([the list](../accounts/browser.md#ranked-games-of-a-player)). |
| Find the games the gateway ran for a [public profile](#finished-matches-for-a-public-profile) | The verified official gateway, by the player's canonical public handle. |
| Read your own placement progress | An authenticated session. The account comes from that session. Before the first confirmed game, each format shows Unranked at 0/10, including for accounts without a public handle. |
| Export your own ranked rows for the account download | An authenticated native or browser session, the only non-public ranked operation the browser listener serves. The account comes from that session; no acceptance of the current terms is needed ([below](#own-data-in-the-account-download)). |
| Join, inspect or cancel a ticket | The live native Central session for its own account. A join requires acceptance of the current terms. |
| Give the own deck a title at the table and read both decks' titles and records | Only where the operator switched it on ([below](#a-deck-at-the-table)): a native session of either assigned seat of a live match, including an assigned AI runner. Each seat sets only its own title, once per match, and needs the current terms accepted for it. |
| Enable a ranked host | A Central administrator using the existing fresh web administration session. Directory approval and ranked verification are separate stored decisions. |
| Advertise capacity or claim, start, finish or void a game | A verified host using its registered host credential, a named token explicitly granted the ranked scope, or the official bridge. Operations on a match also require its assigned host and current verification epoch. |
| Check [a friend's visit](#friends-at-a-ranked-duel) | The verified single host of the running game, with the home session of the player and, for admission, the visitor. |
| Assign ranks and award points | Central, once for the engine-confirmed result of the assigned game. |
| Create, change, switch or remove an AI player; issue or revoke an AI runner token | A Central administrator on the website (a fresh sign-in except to switch off, stop all and revoke), or the operator with `central-service --ai-players-stdin` ([AI players](../play/ai-players.md) §5). |
| Offer an AI's decks, read its work, ask the carousel | A runner session of that AI account, minted by a runner token that lists it ([AI players](../play/ai-players.md) §2, §4). |

The queue holds at most one active ticket per account across all formats. A client retains its request key on retries and its frozen deck commitment. In a busy queue the matcher checks older tickets and nearby Elo neighbours. Its range grows with waiting time. In a sparse queue it opens the broadest range after 60 seconds. Recent repeats cost preference, so two people alone can still play. A fresh capacity announcement and a free slot on a verified host are required to reserve an opponent. The reservation also ends every `admin` session the two have at any gateway, in the same transaction: whoever plays a ranked match administers nothing while it lasts ([gateway registry](gateway-registry.md#session-tokens)).

For native admission the Central listener authenticates the participant, resolves the current verified primary and presents a match-bound ranked token on the relayed connection. Its host-scoped subject and revocable session are distinct from ordinary lobby admission. The primary verifies the frozen deck commitment against the submitted legal deck and binds both seats to one engine game. A single-host table can settle its own engine result. A protected table settles on matching evidence from both executors, or as a single-host table while only one is left ([below](#when-one-host-stays-away)). Removing verification fences outstanding assignments.

### One place, two clients

An account may be signed in twice since [Baylee's own page](../accounts/page-sign-in.md): in the
installed client and in the page. It still has one place in the queue and one match.

- Whoever queues first has the place, until the ticket or the match ends. A join from
  the other client is a `Conflict`; it can neither cancel, claim nor play that match.
- `Elsewhere` (native and page listener) says who has it: `held` names the client
  (`installed` or `page`), the format, and whether a match was found already. It is
  `null` when the place is free or the one who asks has it.
- The place belongs to the kind of client, not to one session. A person who signs in
  again on the same kind goes on with their match.
- When the client that has the place is signed in no more, the other takes it over, so a
  lost computer or a closed browser costs no match once its session has ended.

## AI opponents

Some accounts are AI players ([AI players](../play/ai-players.md)): accounts with
no password that an administrator or the operator creates, always shown
with an AI badge (kind and label). Their display names may begin with
`KI-` and since 4 December 2026 need not. People cannot choose that prefix,
nor `AI-`, in any case or with `_`.

- **Consent.** A person meets an AI only when the search asks for one:
  `SeatRequest::Join` carries `ai` (`none` when absent, `local` for house
  and trained AIs, `any` also for language models). A client of protocol 2
  sends none, so it never meets an AI.
- **Fill-in.** When a search that accepts an AI has waited `fill_in_after`
  (0 by default: the Join itself is answered with the seat) and the queue
  could pair it with no other person at that moment, an eligible AI with a
  live offer for the format takes the other seat, on one host that keeps
  `host_reserve` slots for people. People who fit always come first; a
  person too far off in Elo right now holds no AI back. The `Waiting` reply's `ai_fill_in_at` is the earliest
  time an AI may be seated, not a promise.
- **The carousel.** Two AIs play each other only while no person waits in
  the format, within `carousel_games` at once and `carousel_daily` a day;
  calibration runs it with fill-in switched off.
- **Scoring.** A match with an AI seat scores as people's do, repeat damping
  included; only the limit on [what a loss costs](#what-a-loss-costs-a-person)
  and [what a win counts](#what-a-win-counts-for-a-person) are for people alone.
  An AI loses in full and wins what the other rules give it. AI players stand on the boards
  beside people; a board takes a filter (`players`: everyone, people or AI
  players). The language models placed in the leagues from Platinum up stand
  under "AI players" alone, hold no numbered place, are found only within 350
  Elo and cost or bring a person at most ten points while their rating is new
  ([AI players](../play/ai-setup.md) §13). Protocol 2 callers get
  no badge and no new field anywhere; there an AI is told by its name.
- **Caps.** One AI plays at most its `max_games` at once, all AI seats
  together at most `global_seats`, a language model at most its
  `daily_games` a UTC day. An administrator's switch-off stops new matches
  at once and lets running ones end.

## Progress and deck edits

Ten completed games in a format place the player. Deck placement requires ten confirmed results including inherited progress; a game that counts nothing for the decks (below) is not one of them. Below ten the rank is **Unranked**. Player and deck can finish placements on different games.

Once placed, league and division follow the Elo alone, as in chess or League of Legends: a higher Elo is never a lower rank, and the number of games played after placement changes nothing. Paper is below 1,200 Elo; Wood starts at 1,200, Iron at 1,320, Bronze at 1,440, Silver at 1,560, Gold at 1,680, Platinum at 1,840 and Diamond at 2,000, each league's span split evenly into its divisions (three from Wood to Silver, four from Gold to Diamond). Master starts at 2,240 and Grandmaster at 2,350; both also require at least 184 elapsed days since the first game and a game within the last 14 days, else the record shows Diamond I. A Champion title needs 2,490 Elo and the same two conditions, and goes to the best 100 (below). There is no buffer below a division once held: the rank moves with the Elo, while the division badges and cosmetics a record earned stay.

Until 28.11.2026 the rank also required a number of confirmed games (240 for Silver, 2,000 for Master, 3,000 for a Champion title, with a placement credit of up to 110 games up to Bronze) and kept a 15-point buffer below a held division. A player with more Elo but fewer games could then stand a division below one with less Elo. The operator's `central-service --rerank-stdin` (the migration document, and `"apply": true` to write; without it a dry run) gave every stored rank the new rule's once, from each record's own Elo, games and dates; the badge and cosmetic triggers granted what newly reached divisions earn.

A previously played composition resumes its stored Elo and placement count. Card identity and multiplicity are combined across main deck and sideboard for rating. The commitment sent for the game also covers the actual zones and play choices.

When a player explicitly requests a ranked deck preview, the native client sends the selected format, normalized card identity digests and copy counts using the player's Central session. Central compares only that owner's versions in a read-only database transaction and returns the projected Elo, comparison size, deduction and placement progress. Selecting an unplayed list registers nothing and earns no placement. Actual registration takes place with the verified result of a match.

### What a deck counts and where it starts

Since 22.12.2026 (owner; before that an account's first deck in a format started at 1,500 and every later one at 150):

- A deck is Unranked until its tenth confirmed result, inherited progress included. Until then it counts as **1,750** to its opponent, wherever its own Elo stands.
- A placed deck loses at most ten points to an Unranked one. The Unranked deck moves in full, in steps of up to 40 (24 once placed); a person's loses no more than its pilot may ([below](#what-a-loss-costs-a-person)).
- A new deck starts at 1,750 itself.
- A changed deck counts to its opponent **without its edit deduction**, but no more than 1,750 unless its own Elo is higher. The deduction is a debt of the edited version (`ranked_deck_deductions`): its Elo without the deduction moves by the same results, so the two meet as it wins the points back.
- **Games between the same two accounts** count for both decks in full up to the tenth in a week, half up to the twentieth, a quarter up to the thirtieth, and from there not at all, except that a person's win [brings their deck one point](#what-a-win-counts-for-a-person). Winner and loser move by the same share, the ten-point cap included; the limit on what a loss costs a person is not divided. The week begins on Monday at midnight UTC. The count takes in all formats, as the players' own rule for repeated games does. A game that counts nothing stays among the deck's games, wins and losses, but not among the ten of its placement (`ranked_deck_uncounted`). What a variant did not lose is not carried on.
- From about 2,430 on a win against a new or a rebuilt deck brings a deck no more than the one point every win of a person counts ([study](../history/ranked-placement-study.md#new-and-rebuilt-decks-as-opponents)).

The rule applies from the first match that settles after the deploy. Receipts and finished matches stay as they are.

The losses in this table and in the one on variants are those before the limit on [what a loss costs a person](#what-a-loss-costs-a-person), as an AI player still pays them. Between equal pilots a person's deck loses five points at most.

| Equal pilots | Before the match | After a win | After a loss |
| --- | ---: | ---: | ---: |
| Placed deck against an Unranked one | 1,500 | 1,519 | 1,495 |
| Placed deck against an Unranked one | 2,000 | 2,005 | 1,990 |
| New deck against a placed 1,500 one | 1,750 | 1,758 | 1,718 |
| Placed deck against a half rebuilt one (1,500, now 1,095) | 1,500 | 1,512 | 1,488 |
| Placed deck against a half rebuilt one (2,000, now 1,445; counts 1,750) | 1,500 | 1,519 | 1,495 |
| The half rebuilt deck itself against a placed 1,500 one | 1,095 | 1,117 | 1,093 |

### Which lists are the same deck

One definition (`rules/family.rs`) serves the settlement, the preview and what the opponent counts. Two lists are the same deck if they share at least a quarter of their copies, main deck and sideboard together. **Basic lands are left out of the comparison**: the five, Wastes and all snow-covered ones. Nonbasic lands count like any other card. A comparison covers at least 30 copies, so a deck that is nearly all basic lands does not become a new one by exchanging a handful of spells.

A list that shares less than a quarter with everything the account has played in the format is a new deck. Any other new list inherits an Elo. With `q = changed copies / compared copies` it loses the fraction `0.2q + 0.8q²` of the points above 150 of the version it is priced from, at least one point for a real edit. That version is the closest reference it shares a quarter with. A deck that starts a family is its reference from the first game on, and the reference follows its Elo through its first season. A version with at least forty results in a season becomes a further reference at the season boundary, frozen at its Elo then. A reference passes on the lesser of its frozen and its current rating. A deck changed bit by bit until it shares less than a quarter with every reference is priced from the closest version instead and starts a new placement family.

A list that shares at least three quarters with the one played last among such lists starts no higher than where that one stands. Otherwise exchanging one card took back every loss since the last edit.

### What variants lose

A list that shares at least half with the version it is priced from is a **variant** of that deck. A variant of a variant belongs to the same deck. From migration 000079 on:

- **The original keeps its rating.** No result of a variant moves it.
- What a deck's variants lose is taken off the start of its next variant, whichever list was played in between. Only points below a variant's own start count.
- A variant that wins takes those points back. Once they are back, nothing is carried on; the rule that a new list starts no higher than the similar one played last still holds. What a variant wins beyond its start is its own.
- A deck rebuilt by more than half is no variant. It carries nothing and has variants of its own.
- A list between two decks is a variant of the one it is priced from. Where a list comes from (a template, an import, an earlier copy) makes no difference: only the cards are compared, and only with lists the account has played in the format.
- For the opponent the carried points are results and no edit deduction, so it does not count them back.

The preview before a match shows the start, and its deduction includes the carried points. A list first played before the migration is nobody's variant. `ranked_deck_lines` keeps which deck a list is a variant of, where it had started without the losses before it, and what the deck's variants have lost.

| One of 75 cards changed, equal pilots, rivals at 1,500, losses in full | Elo | Carried on |
| --- | ---: | ---: |
| The original | 1,500 | 0 |
| First variant starts | 1,496 | 0 |
| It loses five games | 1,441 | 55 |
| Second variant starts | 1,441 | 55 |
| It wins five games | 1,507 | 0 |
| Third variant starts | 1,496 | 0 |

### What a loss costs a person

Since 25.12.2026 (owner) a single loss costs a person little. Only repeated losses to weaker opponents cost more, so that somebody rated too high still comes down. The rule holds for people alone. An AI player loses in full. What a win counts is [the next section](#what-a-win-counts-for-a-person)'s.

- To an opponent rated **the same or higher** a loss costs at most 5 points.
- To a **lower rated** one it depends on the player's level in the format: at most 5 points at level 0, 10 at level 1 and 15 at level 2. At level 3 it costs its full points, the streak of surprises included.
- **The level** is counted anew for every game, from the player's last twelve games of the format within fourteen days, the oldest first. It begins at 0. A loss to a lower rated opponent raises it by one, up to 3. A win over one lowers it by one and does not clear it, because somebody rated too high wins now and then too. Wins over the same person lower it only once within the twelve games, or one friend or second account could hold it at 0 for good; every win over an AI player lowers it, because Central picks those. Draws and games against equal or higher rated opponents leave it. Lower or higher goes by the two Elos before the game, as the receipt keeps them.
- **The deck** has the same limit in that game, whatever it is rated itself.
- **From Diamond on** (2,000) the relief fades, and from Master on (2,240) there is none. With `e` the player's public Elo before the game, a loss that costs `full` points by the rules above and `spared` by this section costs `spared + (full − spared) · (e − 2,000) / 240` in between. The deck's loss goes by the deck's own Elo in the same way, rounded to whole points, so a deck in Master loses in full also beside a pilot in Gold. What an edited deck still owes goes by its rating without the deduction, so a loss may shrink the deduction and never makes it larger. Both bounds are the leagues' own (`rules/ladder.rs`).
- A loss never costs more than without the limits: repeated games, a deck's ten points to an Unranked one and the ten points while an AI's rating is new still count. A draw never costs more than the loss would.

| Losses in a row below Diamond, each to another opponent this far below | 1st | 2nd | 3rd | 4th | 5th |
| --- | ---: | ---: | ---: | ---: | ---: |
| 100 or 200 below, a person | 5 | 10 | 15 | 15 or 18 | 15 or 18 |
| 300 below, a person | 5 | 10 | 15 | 24 | 24 |
| 300 below, an AI player | 15 | 18 | 21 | 24 | 24 |

The limits (`rules/spared.rs`) come last, on what the rules above have made of the game. They change neither the winner's gain nor an AI's result nor either allowance for unequal points. The spared points are not booked as an allowance: the next games would take them back, a point a game, and out of wins as well.

The rule applies from the first match that settles after the deploy. Nothing settled is recalculated, but games settled before count for the level.

**The price, and why the relief ends.** The points a loser is spared are new points. Between two people of the same Elo a game used to take from one what it gave the other; below Diamond the two now gain 7 points together, so every even game would lift the whole ladder. That is why Master, Grandmaster and Champion are earned by the full rule: there an even game makes no points. The fade slows the rise and does not end it, because everybody below Master still brings new points in and ratings carry over from season to season. In the [study](../history/ranked-placement-study.md#what-the-limits-on-a-loss-cost) a closed ladder that starts at 1,500 has a mean of 2,080 after 300 games each and of 2,377, past Master, after 1,000 (without the fade 2,172 and 3,645).

### What a win counts for a person

Since 27.12.2026 (owner) every win of a person counts, and winning again and again against weaker opponents brings a little more. Losses stay as they are.

- **At least one point.** Every rated win lifts the winner's Elo and their deck's Elo by at least one, as the receipt shows it. That comes after everything that makes a win smaller: rounding, the balance of unequal points, repeated games, and the week's limit on games between the same two accounts. A game past that limit still does not count for a deck's placement.
- **Wins in a row over lower rated opponents** add points to the player's gain: the second and the third win in a row one point each, every further one two. The first adds nothing.
- **The row** is counted anew for every game, from the player's last twelve games of the format within fourteen days. Any loss ends it, to whomever. A draw and a win over an equal or a higher rated opponent leave it as it is and get no bonus. The same person counts once in a row: a further win over them neither lengthens it nor gets the bonus. An AI player counts every time, because Central picks those. Lower or higher goes by the two Elos before the game.
- **From Diamond on** (2,000) the bonus fades as the relief for a loss does, and from Master on (2,240) there is none. The one point stays.
- The bonus lifts no win past the 12 points a win over an equal brings, and past ten while an AI's rating is new.
- **Decks** have the one point and no bonus. The rating of an edited deck without its deduction rises by one at least as well, so a win never makes the deduction larger.
- **AI players** win what the other rules give them. They play each other often, and a point more than the other one loses would lift all of their decks together.

| Five wins in a row below Diamond, each over an AI player this far below | 1st | 2nd | 3rd | 4th | 5th |
| --- | ---: | ---: | ---: | ---: | ---: |
| 200 below | 6.2 | 7.2 | 7.2 | 8.2 | 8.2 |
| 400 below | 2.4 | 3.4 | 3.4 | 4.4 | 4.4 |
| 600 below | 1.2 | 2.2 | 2.2 | 3.2 | 3.2 |
| 1,000 below | 1.0 | 1.8 | 1.8 | 2.8 | 2.8 |

The rule (`rules/won.rs`) comes last, as the limits on a loss do. The points are new ones and no allowance knows of them. It applies from the first match that settles after the deploy. Nothing settled is recalculated, but games settled before count for the row.

**How far it carries.** A player who begins at 1,700, whose opponents stay 200 to 400 points below that and who wins as often as the two ratings say, stops in Platinum or Diamond and not in Master. The [study](../history/ranked-placement-study.md#what-the-least-win-and-the-row-add) has the figures, and why the bonus is no larger.

### Starts by example

| From a 1,500 deck | Copies compared | Starts at |
| --- | ---: | ---: |
| 1 of 75 cards exchanged | 75 | 1,496 |
| 50 of 100 cards exchanged | 100 | 1,095 |
| 24 Mountains exchanged for Snow-Covered Mountains | 36 | 1,500 |
| Another deck with the same 24 Mountains and 36 other cards | 36 | 1,750, new |
| 4 nonbasic lands for 4 of 24 Mountains | 40 | 1,462 |
| All 4 spells of a deck with 56 basic lands | 30 | 1,445 |

Player Elo accounts for the opponent's expected strength. The consequences of a first upset across a wide gap are capped separately for each player. Further surprising results are evaluated with recent opponent history. The same two accounts repeatedly playing each other provide less independent evidence. The reproducible experiments and their assumptions are in the [placement study](../history/ranked-placement-study.md).

An edit keeps placement up to and including 75% replacement, tested without
rounding. A greater rebuild starts a new placement family unless it belongs to
another one of the account's. New lists inherit the family's highest placement progress, capped
at ten. They keep separate real results, dates, season totals and eligibility
for the forty-game cut. Each version freezes its credit at registration.
This applies to human and automated participants alike.

### The lift of the decks that began at 150

Before 22.12.2026 every deck but an account's first began at 150, or somewhat higher if its basic lands counted as shared. `central-service --lift-decks-stdin` lifts those decks once. The operator starts it by hand after the deploy ([operations](../operations.md#the-deck-lift)); no migration runs it.

- **Which:** a deck that is not the account's first in the format, began lower than it would today, and is a new deck by the definition above or an edit of such a deck. An edit of an established deck keeps its deduction, and an account's first deck keeps its start at 1,500.
- **How far:** all settled matches of the format are played again in the order they settled (at the same instant, by game ID). A deck that is lifted moves from its start under the present rule, by its own results and the pilots' gap as settled. It counts to an opponent with its rating in the replay; every other deck counts as it was settled, and so does every deck of an AI player. A match counts as the rule of its time had it: in full before migration 000079, since then by the games between the two accounts in its week. The limit on what a loss costs a person and the one point a win counts at least are left out, so a lifted deck may end a little lower than it would have.
- **What a receipt tells:** it does not name the deck version. A match is tied to one by the list's commitment, the version's first and last match of a season, or its Elo. A match that fits no version, or more than one, is left out, and so is one whose opponent has erased the account. Each such game on a deck's record counts as lost to a deck as strong as itself, so no deck rises above what its known results allow. The report counts these decks and games.
- **What stays:** no deck is lowered. Player ratings, receipts, matches and past seasons are not touched. The deck's row of the running season takes the new Elo and rank, and the badge triggers grant what it reaches, as after a settlement. A lifted deck not yet played in the running season keeps its old public row until its next match; the preview shows the new Elo at once.
- **Once:** with one lifted deck on record a further run changes nothing. `ranked_deck_lifts` keeps what each deck was; taking the lift back removes the points it gave and leaves what the deck won, lost or paid off since. A lifted deck stays as it is if its owner has since played a new list that is the same deck, because that list started from the new Elo. The report counts these. Badges stay.

Why lifted opponents do not count as they were settled: their ratings were too low for the same reason, and a lifted deck then loses in full to a deck shown at 300 and wins nothing from it. **Synthetic** fields of 60 pilots, no live data, placed decks after an account's first; mean Elo and, in brackets, the correlation with the deck's true strength:

| Rounds, chance of a new deck a match | Stored | Opponents as settled | Lifted opponents as replayed | This rule from the first match |
| --- | ---: | ---: | ---: | ---: |
| 30, 2% | 368 (0.33) | 1,639 (0.39) | 1,665 (0.38) | 1,753 (0.39) |
| 100, 2% | 364 (0.36) | 1,488 (0.31) | 1,630 (0.42) | 1,756 (0.50) |
| 300, 2% | 292 (0.40) | 1,352 (0.27) | 1,651 (0.47) | 1,758 (0.57) |
| 100, 8% | 214 (0.37) | 1,650 (0.39) | 1,737 (0.48) | 1,755 (0.50) |

## Publication and storage

Read a board by season, format, player/deck track, league and optional division. A keyset cursor breaks ties deterministically. Decks use opaque public identifiers so a spectator cannot match a public row against a known decklist hash. Profile lookup uses the public account ID or full display handle. It shows the standings the boards show, whatever the player chose; the awards belong to the public profile and are left out while that is switched off, and an account that never had a rating is found only while its profile is public. The daily Champion publication shares at most 100 distinct people across the formats and both tracks. A player who qualifies in several categories occupies one of those 100 places.

The website's leaderboards (`/{lang}/ranked`, [website design](../website/pages.md#the-leaderboards)) read the same `Board` and `Seasons` through the browser listener, with no session, and mark AI players with their badge.

### Pictures on the boards

`Request::BoardPictures { accounts }` answers the profile pictures of the players on a page of a board: the rows' public account IDs, at most 40 (`BOARD_PICTURES`, a page), and for each of them that has one to show its current key and whether it moves ([profile pictures](../accounts/profile-pictures.md)). One question serves the whole page. It needs no session, as the board does not, and spends the same public budget (`crates/central-postgres/src/accounts/ranked/boards/pictures.rs`).

An account answers under the conditions of its public profile (enrolled, named, the profile public) and only while it has a standing. So the question tells nobody a picture that the profile page of the same player would not show them. An unknown account, one without a standing, one with its public profile switched off and one without a picture are all absent, and nothing in the answer tells them apart. More than 40 accounts are `Rejected`. The IDs are random UUIDs a reader has from the board itself; the question takes neither a name nor a tag, so it cannot be used to look somebody up. Blocks play no part, as they play none on the public profile: a reader without a session is nobody's contact.

The board's `Row` carries no picture. Its answer is read strictly by every client there is, and a page of rows is useful before its pictures are known.

### Seasons and what is kept

The active season is the unique database interval containing the current time. Season boundaries are exclusive at the end. History, first-match age and career totals survive a rollover. The public profile distinguishes season results, career totals and awarded badges. A closed season has its own board. A result counts in the season its match began in, unless the account has already finished a match of that format in a later one; then it counts there. Results of one account settle one after another, also when several of its matches end at once.

An operator names, ends and opens seasons in SQL (`central_identity.ranked_seasons`: `name`, `starts_at`, `ends_at`; periods are half-open and cannot overlap, so a running season is ended before the next is inserted). A closed season's final standing is a season-finish award, unless the operator set `finish_awards` off for it (migration 000056). The first one is: the pre-season from the first ranked games until Season 0 (01.12.2026 to 31.03.2027, German time) closes without them, Elo and placements carried on. Division badges, cosmetics and Champion places are earned while a season runs and stay.

The authority receives account and opponent identifiers, timestamps, match/host identifiers, deck commitments, normalized card-identity digests and copy counts, confirmed outcomes and rating history. Normalized identities are derived from public card data and can be compared by the authority. Personal notes, reorderable cosmetics, encrypted library objects and seat tokens have no field in the public ranked protocol, and neither has a deck's name, with one exception that the operator must switch on: the title a player shows the opponent [at the table](#a-deck-at-the-table), which no rating row, board, receipt or export carries. Ranked account rows reference the account with erasure cascades. For the administrative procedure see [gateway verification](gateway-registry.md).

Central keeps ratings, deck versions with what they owe of an edit, what their variants have lost and what they were before the [lift](#the-lift-of-the-decks-that-began-at-150), receipts, matches, badges, cosmetic unlocks and Champion places until the account is deleted. Administrators read the finished matches, with each player's result and Elo change, on the website ([administration](../administration.md#ranked-games-18-december-2026)); never a deck, a commitment or a replica. Queue tickets are the exception. The operator's daily sweep (`--sweep-stdin`) deletes a ticket 24 hours after its waiting ended, or 24 hours after its match ended when it had one (`CLOSED_TICKET_HOURS`). It deletes in batches of 4,096 until a batch comes back short. Central marks a ticket closed only on its account's next queue request. The sweep therefore goes by those times, not by the mark: a ticket still marked waiting a day after its four minutes, or still marked assigned a day after its match ended, is deleted too. A ticket whose match is still reserved or playing stays. A day is far longer than anything that still reads an ended ticket:

- the admission cap of 24 tickets an hour, which counts the last hour's tickets;
- the sparse-queue check, which counts the last two minutes';
- a `Join` retried after a lost answer, which finds its own key instead of queueing again;
- `Status`, which shows the last match's result from its ticket.

Nothing settles from an ended ticket. A match's consent check reads its tickets only while the match is playing, and those are kept. A seat token needs a reserved or playing match. Rematch spacing reads `ranked_matches`. After pruning, `Status` answers `Idle`; the receipt stays. A retry of that key after the day is a new request: it is still the single ticket the account may hold, and the client shows it as waiting and can cancel it.

### Own data in the account download

`Ranked::Export { table, after }` pages through the session's own ranked rows, on both listeners. It needs no acceptance of the current terms, and the account comes from the session alone. Released clients never send it. `AccountExport` is unchanged. The website's account download adds the result as `ranked`, with one `{entries, complete, after}` object per dataset. A dataset stops at 7,680 rows and then reports `complete: false` and its `after` key. Pages are checked before their key is followed (`ranked::export::validate_page`). A malformed page fails the whole download.

| Dataset | Key, page | Contents |
| --- | --- | --- |
| `seasons` | season ID, 8 | Season metadata. For each format the stored player rating: career games, wins, losses and draws; rank (Unranked before ten games, without the boards' inactivity clamp); Elo and queue Elo; the rating model's score, placement estimate and upset allowance in thousandths of a point; first and last game. Also the season's badge peaks and its Champion place, with the deck's public ID when a deck earned it. |
| `decks` | public deck ID, 6 | Each rated version with its format, card-identity digests and combined copies, total copies, Elo, reference Elo, what it still owes of an edit, the deck it is a variant of with its start, what its variants have lost and its Elo before the lift where it has them, initial-reference flag and first season. Per season: career counts, season games, the games that counted nothing for the deck, rank, Elo, first and last game. |
| `receipts` | match ID, 30 | Format, settlement time, won/lost/drawn, the opponent's public account ID, Elo after the game and its change, player rank before and after, and the played deck's settlement. |
| `matches` | match ID, 30 | Season, format, this account's seat, own deck commitment and claim, host ID and origin, state, engine game ID, own result, reservation and end. Also this seat's own decisions about the named operators: host, origin, epoch, approved or declined, and the accepted terms version. |
| `tickets` | request key, 30 | Every ticket Central still keeps: season, format, own deck commitment, queue Elo, protection choice, state, match ID, admission and end of waiting. |
| `cosmetics` | league and division, 30 | Each unlocked division set and when it was earned. |
| `bars` | account ID, 30 | What keeps this account out of ranked matches, while it does: since when, until when and the reason. |

The opponent appears only as its public account ID on a settled receipt. Settlement gives both players a rating row, and with it a public profile under that ID. This also holds for an opponent without a display name. The export never carries the opponent's commitment, deck, ratings or seat, and never its operator decisions. It also leaves out the receipt's `opponent_established` and `elo_gap` columns, which describe the opponent. Host aliases, journals, witnesses, seeds, clocks, start fingerprints, ranked tokens and credentials have no field in it. Neither has a version's inherited placement credit. The private deck version hash is replaced by the deck's public ID. An account that never played gets empty, complete datasets.

### Friends at a ranked duel

The host asks `POST /v1/native` with its ranked credential. The operation
is `ranked_watch`. Its four fields sit beside `operation` in the same object
(`wire::Request::RankedWatch` with `ranked::WatchRequest`).

| Field | What the host sends |
| --- | --- |
| `match_id` | Central's assigned match UUID as 16 bytes |
| `game` | The engine game UUID bound at start, also 16 bytes |
| `player` | The player's home `SeatProof` at this gateway |
| `viewer` | The friend's home `SeatProof` here, or an explicit `null` to check the player's offer alone |

Central reads one PostgreSQL snapshot. The match must be playing on this
host under its current verification, with a live lease and uninterrupted
host offers. A replicated match stays closed to visits even while one host
continues alone. The player's session must belong to one of the seats.
Home proofs name a current admission from the installed client or the
page, or a live browser play session. A ranked alias, a ranked admission
and an administrator's session cannot take their place.

With a viewer, Central also requires a live session outside both seats
and an accepted friendship with the player. A block in either direction
between the viewer and either seat rules out the visit, including a block
with an AI account. A current suspension of a seat or the viewer rules
it out too.

The entire answer is `{"result":"ranked_watch","allowed":true}` or
`{"result":"ranked_watch","allowed":false}` (`ranked::WatchResponse`).
Only a yes with a viewer confirms a visit. It applies to that check alone.
Central gives the same no for a wrong proof, a foreign, unknown or ended
match and a refused visit. A malformed request or a caller without ranked
authority gets the usual native refusal. Central records no visit or audit
entry. The decision gives no seat, chat or replay rights.

The body is limited to 512 bytes. Visits and recording lookups share
16 of the 64 data requests a second for a known gateway credential,
counted together across a registered owner's gateways. The service runs
at most two visit checks at once so a host can still settle its games.

### Own finished matches in the gateway's replay list

A gateway's record of a ranked game names no account, because a host knows a player only by an alias made for the match. So that players find their own ranked games in the replay list of the official gateway, that gateway asks Central (`HostRequest::Played { proof, before }`):

- The question carries the session the person presented to the gateway, never an account. Central looks the session up: a native client's or a browser's own session at that gateway, not ended, not expired, of the current credential. A ranked seat's or an administrator's session is none, and a session that is unknown or over has played nothing (an empty answer).
- Only the official gateway is answered. Every other host is refused.
- The answer holds finished matches alone, and only those this host ran: the host's own game ID, the person's seat, and the opponent's public name, tag and kind of AI. It carries no account ID, no match ID, no rating and no deck. A running match or one that came to nothing is never named.
- It is read when somebody opens the list. Central writes nothing for it, and the gateway stores nothing in its record.
- The newest 512 come first (`PLAYED_PAGE`); `before` continues with the last game named. A gateway may spend a quarter of its data requests on the question.

A match goes with either player's account, so it leaves the other player's list when an opponent deletes theirs. A Central built before the question refuses it, and the gateway then shows the list without ranked games.

### Finished matches for a public profile

The official gateway calls `central_client::ranked::public_played` with
its bridge credential, a canonical `Name#tag` (lowercase hexadecimal tag)
and `before`. This asks `HostRequest::PublicPlayed { handle, before }`.
Only the verified official gateway may ask. Central refuses a malformed
handle. A private profile, an unknown name and a player without games
here all give `{ matches: [], more: false }`.

The same statement looks up the player as `PublicProfile` does, reads
only finished matches led by this gateway and checks each opponent's
profile. AI profiles are public. Each entry in `HostResponse::PublicPlayed`
has the gateway's `game` ID, the player's `seat` (0 or 1) and the fields
`day`, `format`, `result`, `delta` and `elo` from that player's
[settlement receipt](../accounts/browser.md#ranked-games-of-a-player).
The day is the UTC day since 1 January 1970. The opponent has only
`ai` (a boolean) and `handle` (null unless public). Neither account ID
nor Central's match ID is in the answer.

As for `Played`, the newest 512 game IDs come first. When `more` is true,
pass the last game as `before` for the next page. Both questions,
`GatewayPlayers` and `ranked_watch` share a quarter of the gateway's data requests. An
older Central refuses the new question, which the SDK returns as
`Ok(None)`. The gateway then omits these recordings.

The host must void a game stopped for moderation. A running or void match
and a game without a receipt never qualify. The gateway must also check
the [recording rules](gateway-registry.md#public-names-for-a-recording)
each time it serves the public view. Central keeps no recording or
viewing history for this lookup.

## Replicated games

Central prefers a pair of recently available verified gateways with the same rules and engine compatibility commitment, capacity for a duel and different registered owners. Among such pairs it takes first the one that Central's own gateway leads, then one whose hosts belong to neither player, then one that such a host leads, and only then two hosts of the players' own. Nobody waits for a better pair. The primary serves the table. The standby replays the same opening and the ordered decisions independently. Both players stay signed in to their home gateway. If Central can allocate only one compatible operator at the initial assignment, the participants see single-host protection. A replicated match needs both hosts' evidence for each position and for its result; [when one host stays away](#when-one-host-stays-away) for good, it goes on with the other.

The one host of a single-host match is chosen in this order: one that belongs to neither player; one with the build that both players' home gateways offer; the one with the most room. These are preferences. If no host is better by them, the match gets the one there is.

Each participant reviews the selected operators and their current terms before releasing private game information to them. Central issues a separate player alias for each match and each operator. Admission tokens for a ranked game contain that alias, their intended audience and match binding. The two assigned players can view each other's published handles through their authenticated Central sessions. The gateway's replay material contains both decks, the random opening and private decisions. This requires trusting every operator the participants approve with that material.

### A host that comes back updated

The build a host offers decides which **new** matches it gets. It says nothing about those it runs:

- A match with a game goes on when its host returns within its lease (45 seconds, replicated) or within five minutes (single host), whatever build it offers by then. It takes a gateway that still runs the match's own engine beside the new one. New matches are paired on the new build at once.
- In a replicated match this holds for a host that has voted in the match, and so has run its build. One that has not voted yet has to offer the build.
- After a lost lease the other host leads. The empty place goes to a verified host that offers the match's build, or else to one that has voted in this very match. The owner rule, both players' consent and the fresh vote of a new generation apply to either.
- A second host that has voted in the match and loses its lease keeps its place for the five minutes of the pause. It has all of them to start, to be approved again if its terms changed, and to catch up with the game: it reads the match, its first pulse gives it a lease, and with that it votes. The pause waits for it in one generation, so a host that never gets ready costs the leader one new start of its engine and not one every 45 seconds. A term in which it has already voted ends with its lease, for it votes once in a term.
- Meanwhile a host that offers the build is asked first and takes the place, unless the host that has it holds a lease again. Another host that is here by its vote is asked only when the one that has the place has not been heard for 90 seconds.
- The second host's pulse extends its lease while it offers the match's build, or while both players' approval of it stands. So a host that offers the build can wait for its approval and holds the place. One that is here by its vote waits without a lease. The leader keeps its lease meanwhile, and the pause ends the match if the players do not approve it in time.
- When both leases end, the lead is lost for good (except [on one host](#when-one-host-stays-away)), but the place of a second host that has voted is not. It takes the lead when it is back and has voted in the current generation, and the former leader is asked for the empty place.
- A host without the engine does not pulse for the game. The five minutes of the pause run on from their first beginning, whoever has the place.
- A replicated match without a game keeps to the build it was given for.
- A new verification, or five minutes of silence, ends what the host ran, as before. A host voids a single-host match that it cannot carry on.
- A single host that no longer knows the game cannot void the match either. When it answers a player who comes back, through Central's relay, that it has no seat for them in the game (403 with the error `no matching ranked seat`), a result has five minutes left to arrive. After that a player's poll ends the match unrated, and both players can search again. A seat for either player takes that back. Any other 403, such as one from a proxy in front of the host, says nothing about the game. A host that restarts gives no such answer: it is not reached until it has its games back.

### When one host stays away

A replicated match goes on with one host when the other is gone and nobody takes its place.

- **When.** 75 seconds after the last sign of life of the lost host: its lease of 45 seconds, and 30 of the pause. A restart or an update within that time changes nothing. If both hosts are there after a stop and one of them does not get ready, because its engine still catches up or the players have not approved it yet, the match goes on without it after 60 seconds of the pause.
- **Which host.** The one that has the lead then: the leader, or the second host once it has taken over. The second host takes the lead when the leader is gone, and also when it has voted for the last agreed position and the leader has not done so 60 seconds into the pause and 45 after that vote. A leader that is only slow gets the second place. Both players must have approved the host that goes on, and it must have voted for the last agreed position in the current generation, so it has played the match up to there itself. Two hosts must have agreed on the opening before. A match that is not that far waits out its pause and ends unrated.
- **Not on a player's own host.** A host whose registered owner is one of the two players certifies nothing by itself. The match stays paused, another host is asked for until the end of the pause, and if none comes the match ends unrated. The same holds for a host that takes over, returns or is newly placed. Central's own gateway has no registered owner and counts as neutral, whoever plays.
- **What it may do.** What the host of a single-host match may, and no more: its evidence alone certifies the next position and the result. Central still takes every input from the players themselves and orders it, keeps the clocks, and refuses the old generation.
- **What the players see.** The match is `playing` again without a question to them. `Hosts` names the hosts that decide the match, so it names one instead of two. A host that only catches up beside the running game is not in it: it decides nothing yet, and it reads under the approval that both players gave it in this match. While the match is paused both players see that it is, in the same words, whatever the reason.
- **Clocks.** Neither player loses the time of the outage, nor the time since the lost host's last pulse.
- **A second host again.** A host that both players have approved in this match, and that offers the match's build or has voted in it, is seated beside the running game. It reads the match, replays it and votes. With its first vote that equals the leader's for the newest position the match has two hosts again, and needs both from there on. A vote that differs is treated as [between any two](#when-the-two-hosts-disagree). No new operator is asked for meanwhile: the question would stop the game, and a refusal would end it without a score.
- **When that one is lost too.** The match pauses for five minutes from then. The host may come back in that time, or another approved host may take over after it has proven the last agreed position; either votes afresh in a new generation and can then go on alone under the same rule. Nobody's return moves the deadline. If it passes, the match ends unrated.
- **The result** is rated as that of a single-host match. `ranked_alone` keeps for each such stretch its generation, its host, and the positions from which and to which one host confirmed the match. The row goes when the match does.

### When the two hosts disagree

Both hosts work out the same game, so two different votes for one input mean that one of them is wrong.

- **Central's own gateway and one that belongs to a player.** The match goes on with Central's, and the player's host has no place in it any more. If Central's led, it is on its own after half a minute, as when the second host is lost; if it was the second host, it takes over at once. It votes afresh for the last agreed position and for the input that was open. Beside a match that is on Central's gateway alone already nothing stops.
- **Any other two.** Nobody is believed. The match is disputed and ends unrated after five minutes. That a host belongs to neither player lets it go on alone when the other is gone; it does not make its word the better one.
- **A host contradicts what is settled:** a certified position, a ruling of the clock or its own vote. A player's own host beside Central's is out in the same way. In every other case, also when Central's own is the one that does it, the match is disputed.

`ranked_stops` names the host that was dropped and the one it contradicted (`against_id`), so that it can be seen how often, and with how many different players, Central's own gateway was contradicted.

### A host that keeps the match waiting

While an input waits for its certificate nobody can move and no decision clock runs. So that wait has a bound of its own.

- **45 seconds.** If an input is not certified after 45 seconds of play, the match pauses and a new generation begins. Both hosts keep their places, start the engine again and vote afresh. When they agree, play goes on, and the open input has its 45 seconds again. A gateway gives its engine 30 seconds for one step, so a long computation ends before that; a host that has to replay a long match has the pause for it.
- **Two are forgiven.** Central writes down for which host a match that was being played had to stop (`ranked_stops`): it was gone, its vote for the open input was missing, or its approval had lapsed. Getting ready slowly in a pause is no stop. After the third stop a host has no place in that match any more and is treated as gone for good: a second host is replaced or done without, and the second host takes over from a leader at once. The next match starts from nothing.
- **Who is counted.** The host that was gone, or whose vote or approval was missing. A stop that hits both hosts at once counts for neither once the match has moved on, because it may have been Central that was away. The same holds for a host whose lease ends within three seconds, one pulse, of the one that the other holds at that moment. While the match stands at the same position it does count: after three of them there both hosts are out and the match ends unrated, since neither gets through that input. Beside a match on one host there is nobody to compare with, so there each stop counts. A host that only catches up holds nobody up.

[Who is missing, and what happens](ranked-replication-assurance.md#who-is-missing-and-what-happens) has every case with its time.

### An account that is kept out

An administrator can keep an account out of ranked matches until a day, with a reason that the player reads ([administration](../administration.md#kept-out-of-ranked-matches)). A waiting search is closed as it is set, a `Join` is refused (`Rejected`), and a match that is being played goes on and counts. `ranked::Request::Barred` answers the account's own session, on both listeners, with the bar that holds or with none. A client asks it after a refused `Join`, since the refusal itself does not say why; a Central from before migration 000085 refuses the question too, which means "nothing known".

### While an update waits

A new Central is installed when no ranked match is being played ([operations](../operations.md#updates-from-signed-packages)). When that has not happened for half an hour, the installer asks Central to make no new match (`ranked_pause`, migration 000083), so that the ones being played come to their end. For the moment before it stops Central it asks the same.

- Nobody is paired and no AI player comes. A search stays as it is and counts on; the player sees that it is still searching, as when no gateway has room.
- Matches that are being played go on, and an empty standby place is filled as always.
- The pause ends by itself. The installer asks for a quarter of an hour and asks again with its next run; what says more than an hour is ignored. After two and a half hours it stops asking for the rest of the day, and the operator gets a mail.

### A deck at the table

**Off by default.** Central serves this only where the operator set
`ranked_table_decks` in the service document, which waits for the privacy
notice that names it ([operations](../operations.md#ranked-deck-titles-and-records)).
While it is off, the request is refused before any budget, session or terms are
looked at, with the same answer as an operation Central has never heard of. A
title that a client sends all the same is dropped there: it reaches no table
and no log. Switching it on later needs neither a client release nor a
migration.

The replica operation `table_decks` takes the assigned `match_id`. New
readers send `placement_credit: true`. For previous readers Central omits
a standing whose progress exceeds the version's actual games, and for every
reader one whose progress is below them, as after a game that counted nothing:
a client would refuse the whole answer. Titles are always sent. The client
can include the selected deck's display `title` in its first request and omit
it when refreshing. The first title per seat stands. It is a single line of
1 to 128 UTF-8 bytes with no surrounding whitespace, control characters or
invisible direction marks (`gateway::shown_char`, the rule for every name
another person reads). It is this player's text: Central never takes a title
from their deck vault, where it is sealed, and cannot say whether it fits the
deck. Sending one needs the current terms accepted, reading does not.

Central answers with the same match ID, its format and two entries in seat
order, each with an optional title and an optional deck standing.

- **When.** Each seat reads its own title at once. The other seat's title and
  both records come once the host has started the game. Before that a player
  can still cancel the assignment or decline the host without a rating change,
  so a title shown earlier would let players pick their opponents by deck.
- **The record** is that of the exact pool the host registered at the start, for
  this account and format, with the deck board's rules for season totals,
  placement, inactivity and rank. A combination without a finished game has
  none. The caller cannot ask for another deck, and nothing a client sends
  becomes part of a record.
- **Not in the reply:** card lists, both commitments and the deck's public ID.
  The figures are the deck board's own, though, so whoever compares the Elo and
  the games with the opponent's rows there usually finds the deck's row. The
  board is public and shows no cards.
- **How long.** Titles live in `ranked_table_titles` (migration 000071,
  [PostgreSQL operations](../operations/migrations.md#titles-at-a-ranked-table-migration-000071))
  and go in the update that ends the match, by settlement, timeout or void, or
  with either account. A backup made during a match holds its titles. The
  account download does not carry them, like the running game's opening and
  decisions.

A client uses the same entries for the loading screen and the table, and asks
again a bounded number of times until the game has started. Older clients keep
using `participants`. A Central without the operation, or with it off, refuses
it; missing details never block joining or running a game.

### Connection and certification

The client connects to Central for ranked traffic. The assigned gameplay gateway sees the relay's network address. Central constructs the upstream request with a fixed set of headers and keeps the player's native credential on the Central connection. An operator who also hosts a player's ordinary lobby can still observe that separate lobby connection.

A reconnecting participant uses Central's committed match position. Each input carries a stable command identifier and its expected parent. A retry that matches the original seat, parent and payload returns the original journal position. The next certified position requires both executors' evidence for that position, or the leader's alone while the match is [on one host](#when-one-host-stays-away). Both reports have to agree on the private state digest, decision acceptance, outstanding decisions and terminal outcome. Player and deck Elo settle in the transaction that certifies the terminal position.

Both players must first reach the table before a player decision is admitted. Central allows 300 seconds of connected decision time per question (180 until 2026-12-02), the same as the ranked preset a single host counts itself, and 60 seconds away. An account heartbeat or the primary's socket observation protects a connected seat. Changing the opponent's question or reconnecting preserves the time already spent on one's own question. A player's time ends with the receipt for their input. Until that input is certified no other can be taken, so nobody's decision time runs; an absent player's time away does. After [45 seconds](#a-host-that-keeps-the-match-waiting) without a certificate the match pauses. Both-away abandonment and simultaneous deadlines yield a neutral result. When a deadline is reached, Central reserves that position until both executors have renewed their leases. A recovery refunds elapsed time following their last bilateral heartbeat. On one host that is its lease and its heartbeat. A valid expiry becomes one journal event bound to that seat and question, which both engines must execute before a result can settle.

When leadership expires, Central can promote an eligible standby that has independently certified the last committed position. A fresh standby needs approval from both players for that match and its current terms before receiving any prior game data. The replacement replays the certified prefix and pending decisions. After half a minute of the pause nobody new is asked for if the match can go on [with one host](#when-one-host-stays-away). A refusal, unresolved disagreement or expired recovery ends the match without rating it. [Operational recovery and privacy](../operations.md#replicated-ranked-operations)
