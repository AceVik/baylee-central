# Ten-game player and deck placements

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

*28.11.2026: leagues and divisions follow the Elo alone since this day ([ranked play](../gateways/ranked.md#progress-and-deck-edits)); the game-count gates, the Bronze cap of the ten-game reveal and the division buffer this study measured are gone. Its rating results stand; its league counts describe the earlier rule.*

*23.12.2026: a new deck starts at 1,750 since 22.12.2026 and counts as that to its opponent until its tenth result ([ranked play](../gateways/ranked.md#what-a-deck-counts-and-where-it-starts)). The deck Elo of the first table, the full replacement in "Changes to a placed deck" and the 1,500 a first deck starts at describe the earlier rule; [the last study](#new-decks-under-the-rule-of-22-december-2026) has the present figures. The player figures came out identical when all studies ran again.*

*25.12.2026: what a loss costs a person below Master is limited since this day ([ranked play](../gateways/ranked.md#what-a-loss-costs-a-person)). All studies but the [last](#what-the-limits-on-a-loss-cost) count every loss in full, as an AI player's still is.*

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

So an average deck among 1,500 decks gives the head start back within its first hundred games. For a person's deck that ended on 25 December 2026 ([below](#what-the-limits-on-a-loss-cost)).

A fourth study plays a closed ladder: 120 populations of 60 pilots, 800 rounds each, 5,760,000 results for each rule. Before a match a pilot brings a new deck with a chance of 2% and returns to an old one with a chance of 2%. Pilots and decks have a fixed strength of their own. The mean Elo of all placed decks after every hundred rounds:

| Rule | 100 | 200 | 300 | 400 | 500 | 600 | 700 | 800 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before (first deck 1,500, every later one 150) | 695 | 493 | 409 | 362 | 332 | 312 | 297 | 286 |
| Since 22.12.2026 | 1756 | 1758 | 1759 | 1759 | 1760 | 1760 | 1760 | 1760 |

The earlier rule drew the whole deck ladder down with every new deck. The present one holds it at the value a new deck starts with, and does not inflate it.

In the deck-revision study a list reached in stages never starts or stands above the same list edited directly, in 71,100 results, and all 2,700 returns kept their Elo and games. Inheriting from the immediate predecessor would keep a median 634 Elo more at a full rebuild.

## New and rebuilt decks as opponents

A test plays 5,000 games between two players, ten an evening, under the production rules, but every game counts in full for the decks. Either one player wins them all or the two win in turns. The winner plays its placed deck. The loser brings a fresh list each time: a new deck, or its placed deck with 38, 45 or 56 of the 75 cards exchanged. The rebuilt lists never lift the placed deck further than the new ones do. From 1,500 it ends at 2,427 at most, where a win against 1,750 rounds to nothing (`a_rebuilt_deck_gives_no_more_than_a_new_one`). The test leaves out that a person's win [counts one point at least](../gateways/ranked.md#what-a-win-counts-for-a-person) since 27 December 2026.

## What the limits on a loss cost

Computed on 25 December 2026 for the [limits on what a loss costs a person](../gateways/ranked.md#what-a-loss-costs-a-person), with the functions Central settles by. **Synthetic** throughout. What a win counts since 27 December is not in these figures but in the [next section](#what-the-least-win-and-the-row-add).

The first table has the mean points a game of an established player who wins this share of their games against ever new opponents, each this far below. It weighs every course the twelve games before can have taken by its chance, the level and the streak of surprises included. Before / since:

| True share of wins | The same Elo | 100 below | 200 below | 300 below | 400 below |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 50% | 0.0 / +3.5 | −3.1 / −1.1 | −5.7 / −2.8 | −7.0 / −4.4 | −7.4 / −5.2 |
| 67% | +4.1 / +6.4 | +1.0 / +3.2 | −1.6 / +1.4 | −2.9 / −0.2 | −3.6 / −1.2 |
| 80% | +7.2 / +8.6 | +4.1 / +5.8 | +1.4 / +3.6 | −0.1 / +1.8 | −1.0 / +0.6 |
| 90% | +9.6 / +10.3 | +6.5 / +7.5 | +3.8 / +5.0 | +1.9 / +2.9 | +0.7 / +1.6 |

Against equals five points a loss and twelve a win break even at 29% of wins. The table is for a player below Diamond. From there on the relief fades, and from Master on the first figure of each pair holds again.

The second has the mean Elo of 200 careers above opponents who all stay at 1,500, if the share of wins stays the same too:

| Share of wins | After 100 games | After 300 | After 1,000 | After 3,000 |
| ---: | ---: | ---: | ---: | ---: |
| 50% | 5 / 73 | −5 / 65 | −5 / 65 | −2 / 69 |
| 67% | 135 / 237 | 135 / 263 | 135 / 267 | 139 / 268 |
| 80% | 245 / 331 | 277 / 407 | 275 / 424 | 279 / 427 |
| 90% | 344 / 391 | 443 / 544 | 469 / 590 | 472 / 591 |
| 95% | 397 / 422 | 561 / 615 | 718 / 754 | 796 / 808 |

Up to 95% of wins there is a height at which a player stops. From 96% on somebody climbs without end however weak the opponents are, because even the most certain win is worth about half a point. That was so before the limits; without the fade over Diamond it would begin at 89%.

A person's deck keeps most of the 1,750 it starts with, because the limit goes by the pilots and not by the decks. Between equal pilots a loss costs it five points however far it stands above the other deck (below Diamond), so one that wins half its games settles about 230 above its opponents. Mean Elo of 1,000 new decks among placed ones at 1,500, before / since:

| Share of wins | After 10 games | After 100 | After 300 |
| ---: | ---: | ---: | ---: |
| 30% | 1,583 / 1,739 | 1,366 / 1,607 | 1,349 / 1,520 |
| 40% | 1,614 / 1,751 | 1,437 / 1,680 | 1,426 / 1,640 |
| 50% | 1,647 / 1,762 | 1,506 / 1,743 | 1,497 / 1,732 |
| 60% | 1,680 / 1,774 | 1,576 / 1,799 | 1,568 / 1,812 |

What rises is the ladder as a whole. Twenty closed ladders of 60 people each, true strengths around 1,500 and spread by 210 Elo, everybody against somebody near; mean Elo of all players, who begin at 1,500:

| Ladder | After 100 games each | After 300 | After 1,000 | After 3,000 |
| --- | ---: | ---: | ---: | ---: |
| People, before | 1,500 | 1,500 | 1,500 | 1,500 |
| People, since | 1,742 | 2,080 | 2,377 | 2,542 |
| People, if the relief did not fade | 1,742 | 2,172 | 3,645 | 7,855 |
| People among as many AI players, since | 1,668 | 1,886 | 2,238 | 2,463 |
| Those AI players, since | 1,586 | 1,796 | 2,213 | 2,453 |
| People among AI players, if the relief did not fade | 1,667 | 1,909 | 2,713 | 4,972 |

The fade turns a steady climb into one that slows down, and it does not hold the average player below Master. Nobody from 2,240 on is spared anything, but every person below still brings new points in, and those above win them. Share of the people who are truly stronger than the average / truly weaker, and stand at or above the bound:

| Ladder and bound, since | After 100 games each | After 300 | After 1,000 | After 3,000 |
| --- | ---: | ---: | ---: | ---: |
| People, Master (2,240) | 0% / 0% | 32% / 0% | 100% / 47% | 100% / 81% |
| People, Champion (2,490) | 0% / 0% | 1% / 0% | 54% / 0% | 97% / 19% |
| People among AI players, Master | 0% / 0% | 7% / 0% | 86% / 6% | 100% / 65% |
| People among AI players, Champion | 0% / 0% | 0% / 0% | 18% / 0% | 85% / 4% |

Before the limits hardly anybody reaches Master in these ladders and nobody Champion. Since then the bound of 2,490 takes real strength for some hundred games each: after 300 those above it have a true strength of about 2,060 in the ladder of people, after 1,000 of 1,743 and after 3,000 of 1,633. AI players rise too, because they win in full what a person no longer loses. A closed ladder in which everybody plays as much is the hard case; newcomers at 1,500 and people who play less are not in these figures.

## What the least win and the row add

Computed on 27 December 2026 for [what a win counts](../gateways/ranked.md#what-a-win-counts-for-a-person), with the functions Central settles by. **Synthetic** throughout, for a person whose opponents are ever other AI players. "Before" is the rule with the limits on a loss alone.

Mean points gained by 200 careers that begin at 1,700, if the opponents all stay at one rating and the share of wins stays the same too. The last row of each kind is somebody who really is that much stronger, and so wins as often as the rating expects. Before / since:

| Opponents | Share of wins | After 100 games | After 300 | After 1,000 | After 3,000 |
| --- | ---: | ---: | ---: | ---: | ---: |
| At 1,300 | 85% | 58 / 153 | 105 / 330 | 132 / 376 | 139 / 381 |
| | 90% | 98 / 214 | 194 / 417 | 296 / 446 | 310 / 447 |
| | 95% | 137 / 276 | 287 / 496 | 463 / 687 | 507 / 1,174 |
| | 87.6%, as expected | 78 / 184 | 148 / 376 | 210 / 409 | 226 / 413 |
| At 1,100 | 85% | −12 / 101 | −38 / 269 | −66 / 370 | −61 / 375 |
| | 90% | 29 / 163 | 67 / 390 | 128 / 441 | 166 / 443 |
| | 95% | 71 / 228 | 176 / 477 | 393 / 675 | 467 / 1,162 |
| | 93.2%, as expected | 56 / 205 | 137 / 447 | 305 / 529 | 368 / 579 |
| At 1,500 | 73.9%, as expected | 116 / 160 | 136 / 218 | 138 / 231 | 141 / 233 |

Who wins as often as expected against opponents 200 or 400 below stops at about 1,930 and 2,110, short of Master (2,240). Against opponents 600 below they get there after some thousand games. The bonus only shortens that way: with the one point alone they stand at about 2,150 after 1,000 games and at 2,265 after 3,000.

The bonus was meant to be one point for the second win, two for the third and three from the fourth on. With these steps the player against opponents 600 below is at 2,190 after 300 games instead of 2,150 and past Master after 1,000, and somebody who wins 85% of those games, fewer than they should, climbs by 370 points in 300 games instead of 270. So the steps are one, one and two. The figures for the one point alone and for the larger steps are from 500 careers each and not in the test below.

A player still stops somewhere up to 93% of wins, and a test holds that. The height at which the points a game turn negative, above opponents at 1,500, in steps of 50:

| Share of wins | 50% | 67% | 80% | 85% | 90% | 93% | 95% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 50 | 300 | 550 | 600 | 650 | 750 | 1,100 |
| Since | 100 | 350 | 600 | 650 | 700 | 750 | none |

From 94% on somebody climbs without end, before from 96% on: the most certain win now counts a whole point instead of about half. In Master and above that is the only change.

The ladders of the last section hardly notice, because there everybody meets somebody near and long rows are rare. Mean Elo of the people, before / since:

| Ladder | After 100 games each | After 300 | After 1,000 | After 3,000 |
| --- | ---: | ---: | ---: | ---: |
| People | 1,742 / 1,757 | 2,080 / 2,099 | 2,377 / 2,381 | 2,542 / 2,544 |
| People among as many AI players | 1,668 / 1,681 | 1,886 / 1,903 | 2,238 / 2,247 | 2,463 / 2,464 |

## Replaying the study

From the Central workspace, invoke the five opt-in tests with the pinned toolchain.

```sh
cargo test --locked -p central-postgres --lib placement_study -- --ignored --nocapture
cargo test --locked -p central-postgres --lib the_price_of_the_rules_for_people -- --ignored --nocapture
```

The tests print the number of placements in every league, the mean public and matchmaking ratings, deck Elo, observed upset caps, the deck revision controls, the deck ladder under both rules and the price of the rules for people, each without them, with the limits on a loss and with what a win counts as well. They use the same settlement and league functions that Central uses for live results.
