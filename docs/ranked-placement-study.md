# Ten-game player and deck placements

*28.11.2026: leagues and divisions follow the Elo alone since this day ([ranked play](ranked.md#progress-and-deck-edits)); the game-count gates, the Bronze cap of the ten-game reveal and the division buffer this study measured are gone. Its rating results stand; its league counts describe the earlier rule.*

*23.12.2026: a new deck starts at 1,750 since 22.12.2026 and counts as that to its opponent until its tenth result ([ranked play](ranked.md#what-a-deck-counts-and-where-it-starts)). The deck Elo of the first table, the full replacement in "Changes to a placed deck" and the 1,500 a first deck starts at describe the earlier rule; [the last study](#new-decks-under-the-rule-of-22-december-2026) has the present figures. The player figures came out identical when all studies ran again.*

On 22 November 2026 the production ranked rules processed 2,764,800 simulated victories and defeats across 27,648 new careers. The three tracks share these rules and keep separate records. Each of nine scenarios used six fixed seeds with 512 careers per seed. A career lasted 100 games at ten games per simulated day. The first deck started at 1500 Elo. The experiment supplied opponents directly and measured the rating and league decisions after each match.

In the dense field, opponents were established accounts with true skill equal to the nearest 50-point interval around the seeker's provisional matchmaking Elo. Each opponent brought a 1500-Elo deck. In the two-player fields the returning rival kept its earned player and deck ratings. Its intrinsic strength stayed fixed, as did the seeker's. The chance of winning was 4% plus 92% of the logistic Elo probability. Player strength alone determined outcomes. Deck Elo therefore measures how much of an initially unknown player's strength was attributed to their deck. These are controlled synthetic estimates.

| Field | True player Elo | Mean wins at game 10 | Player Elo at 10 | Matchmaking Elo at 10 | Deck Elo at 10 | Player Elo at 100 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dense | 1100 | 1.69 | 1409.8 | 1361.8 | 1382.2 | 1120.4 |
| Dense | 1500 | 5.01 | 1500.5 | 1500.8 | 1500.9 | 1500.8 |
| Dense | 1900 | 8.33 | 1591.2 | 1639.9 | 1619.2 | 1880.5 |
| One 1000-Elo opponent | 1100 | 6.31 | 1480.5 | 1419.5 | 1396.3 | 1333.3 |
| One 1000-Elo opponent | 1500 | 9.13 | 1500.8 | 1501.0 | 1489.2 | 1501.9 |
| One 1000-Elo opponent | 1900 | 9.55 | 1503.9 | 1513.5 | 1503.9 | 1531.3 |
| One 2000-Elo opponent | 1100 | 0.47 | 1497.4 | 1487.4 | 1496.8 | 1470.4 |
| One 2000-Elo opponent | 1500 | 0.91 | 1501.2 | 1500.8 | 1512.2 | 1500.0 |
| One 2000-Elo opponent | 1900 | 3.75 | 1527.4 | 1587.3 | 1607.4 | 1666.1 |

Every account stayed unranked through game nine and received a rank at game ten. Against dense opponents, 1,981 of 3,072 weaker players opened in Paper, 2,051 average players opened in Iron, and 1,415 stronger players opened in Bronze. Provisional players won 15,742 times against a favourite rated at least 350 points higher during the first ten games in the strong-rival field. The largest favourite loss was 10.00 points.

Repeated games against just one opponent gave little information about absolute skill. A true 1900-Elo player who won 95.54 of 100 games against the same initially 1000-Elo rival finished at 1531 on average. This is the trade-off for reduced repeat stakes and bounded adjustments. These results support showing the number of opponents played alongside public Elo when presenting sparse-pool statistics. Queue waiting times and seasonal progression were examined in the separate Baylee league lab.

## Time to the elite leagues

A second run followed 384 careers at each of three fixed strengths for 320 consecutive days, ten games per day, in the dense field. Central processed 3,686,400 additional results. The table counts the first occasion a player held each league. Day 1 is the first day played. The median only includes players who reached the league.

| True player Elo | Reached Master | First / median day | Reached Grandmaster | First / median day |
| ---: | ---: | ---: | ---: | ---: |
| 2100 | 158 of 384 | 200 / 249 | 0 of 384 | — |
| 2300 | 384 of 384 | 200 / 200 | 384 of 384 | 250 / 254 |
| 2500 | 384 of 384 | 200 / 200 | 384 of 384 | 250 / 250 |

Every simulated Master had played 2,000 games over at least 200 play days. Grandmaster required at least 2,500. With repeated chances over 320 days, even some 2100-strength players briefly crossed the 2240 threshold. First passage does not measure how long they remained there.

The Baylee league lab measured rarity in eight mixed-activity fields of 12,000 accounts (seeds 610–617). On day 364, 567 of 96,000 held Master, 96 held Grandmaster and 39 held Champion. Those mutually exclusive shares were 0.59%, 0.10% and 0.041%. A separate field of 150,000 filled exactly 100 Champion seats from 198 candidates. The combined queue-and-rating study's six 5,000-account peak fields put 225 of 30,000 into Master or above (0.75%), 34 into Grandmaster or above (0.113%) and five into Champion (0.017%). These are end-of-period snapshots of the lab's shared player ladder. Live Central assigns per-format standings and deduplicates the global Champion allocation by account.

## Changes to a placed deck

The deck-revision study started with three established reference ratings and a 60-card main deck plus 15 sideboard cards. Copies shared identities. Each experiment changed one to 75 copies, applied the production inheritance and settlement functions, compared direct changes to staging with a match between edits, and then played ten games on the final version along both paths. The in-memory test book models a single established reference and indexes version records by the sorted multiset. The PostgreSQL store suite separately exercises persisted records.

Across 71,100 result applications, direct and staged edits had the same final-version starting Elo and ten-game record. All 2,700 returns to an original version or main/sideboard permutations kept Elo and completed games. Full replacement left 150 Elo. A control that repeatedly inherited from the immediate predecessor retained a median 1,189 additional Elo at full replacement.

## New decks under the rule of 22 December 2026

The first study again, with a deck that starts at 1,750. Every opponent brings a placed 1,500-Elo deck. Deck Elo of the seeker after 10 and 100 games:

| Field | True player Elo | Deck Elo at 10 | Deck Elo at 100 |
| --- | ---: | ---: | ---: |
| Dense | 1100 | 1526.8 | 1452.3 |
| Dense | 1500 | 1647.8 | 1507.4 |
| Dense | 1900 | 1769.6 | 1567.3 |
| One 1000-Elo opponent | 1100 | 1616.9 | 1552.6 |
| One 1000-Elo opponent | 1500 | 1721.1 | 1617.8 |
| One 1000-Elo opponent | 1900 | 1736.6 | 1670.7 |
| One 2000-Elo opponent | 1100 | 1704.6 | 1642.1 |
| One 2000-Elo opponent | 1500 | 1718.0 | 1671.6 |
| One 2000-Elo opponent | 1900 | 1799.2 | 1699.3 |

So an average deck among 1,500 decks gives the head start back within its first hundred games.

A fourth study plays a closed ladder: 120 populations of 60 pilots, 800 rounds each, 5,760,000 results for each rule. Before a match a pilot brings a new deck with a chance of 2% and returns to an old one with a chance of 2%. Pilots and decks have a fixed strength of their own. The mean Elo of all placed decks after every hundred rounds:

| Rule | 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before (first deck 1,500, every later one 150) | 695 | 493 | 409 | 362 | 332 | 312 | 297 | 286 |
| Since 22.12.2026 | 1756 | 1758 | 1759 | 1759 | 1760 | 1760 | 1760 | 1760 |

The earlier rule drew the whole deck ladder down with every new deck. The present one holds it at the value a new deck starts with, and does not inflate it.

In the deck-revision study a list reached in stages never starts or stands above the same list edited directly, in 71,100 results, and all 2,700 returns kept their Elo and games. Inheriting from the immediate predecessor would keep a median 634 Elo more at a full rebuild.

## Partners who lose on purpose

A fifth study lets two partners throw games to each other, ten an evening. The winner plays a real deck and the loser a throwaway, built from the real one by changing the same cards to others each time. The study uses the production rules for decks and players. Both real decks begin at 1,500 and the two win in turns. Elo of a real deck after 200, 1,000 and 2,000 games:

| Throwaway, games before the next one | Its own Elo counts (before) | Production | Its source pays too |
| --- | ---: | ---: | ---: |
| New deck, 1 | none gained | 2161 / 2427 / 2427 | |
| 38 of 75 changed, 1 | 1700 / 2101 / 2370 | 2150 / 2427 / 2427 | 1496 / 1496 / 1496 |
| 38 of 75 changed, 15 | 1670 / 2075 / 2363 | 2120 / 2427 / 2427 | 1496 / 1496 / 1496 |
| 20 of 75 changed, 1 | 2139 / 3601 / 4537 | 2260 / 3650 / 4562 | 1496 / 1496 / 1496 |
| 20 of 75 changed, 15 | 1992 / 3306 / 4279 | 2148 / 3395 / 4331 | 1496 / 1496 / 1496 |
| 1 of 75 changed, 1 | 2700 / 7500 / 13156 | 2700 / 7500 / 13156 | 1496 / 1496 / 1496 |
| 1 of 75 changed, 15 | 2310 / 5471 / 9328 | 2314 / 5475 / 9332 | 1496 / 1496 / 1496 |

- **New decks and rebuilds of about half the deck or more end at 2,427.** There a win against 1,750 rounds to nothing. A quick test holds this bound (`a_rebuilding_partner_gives_no_more_than_one_with_new_decks`).
- **Light edits have no bound, and had none before.** The edit's own Elo stays close to the real deck's however high that climbs.
- "Its source pays too" is no rule of Central's. There, a result of an edited list also moves the deck it was built from. Nothing appears from nowhere then, but trying out a variant costs the original deck. Beside the bound of 1,750 it also takes too much: two 2,000 decks sink to about 1,740, because the winner is paid for a 1,750 deck and the loser pays for a 2,000 one. It would have to replace that bound for edited lists.
- If only one partner wins, the pilots' gap ends it sooner: 1,940 with new decks from 1,500. Against throwaway rebuilds of a 2,000 deck a 1,500 one reaches 2,094 at 38 of 75 cards, as with new decks, and 2,128 at 20.

## Replaying the study

From the Central workspace, invoke the five opt-in tests with the pinned toolchain.

```sh
cargo test --locked -p central-postgres --lib placement_study -- --ignored --nocapture
```

The tests print the number of placements in every league, the mean public and matchmaking ratings, deck Elo, observed upset caps, the deck revision controls, the deck ladder under both rules and the partners' gains. They use the same settlement and league functions that Central uses for live results.
