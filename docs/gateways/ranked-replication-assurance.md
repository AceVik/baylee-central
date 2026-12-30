# Checking a match on two hosts

[Documentation](../README.md) › [Gateways and Ranked](README.md)

**What this is.** A reference for checking a match on two hosts. **For** testers.

**In short.** Review both hosts’ evidence, then try a disagreement, a lost connection and a change of leader.

## Design review

A ranked duel has two independently authenticated players. Each stays connected to their home lobby. Central holds the authority to assign gateway roles, order accepted decisions, change the active host and settle Elo. A verified host receives private game evidence only for its own assigned match and current verification grant.

| Asset or boundary | Required invariant |
| --- | --- |
| Host selection | Prefer two verified gateways under different registered owners with matching compatibility and capacity. Single-host fallback is a choice made at initial assignment. |
| Player intent | Central authenticates the submitting seat independently. The primary cannot submit a decision as the other player. |
| Accepted decision | The match's durable head advances once, for the expected position and a stable command ID. An exact retransmission identifies the original acceptance. |
| Handover | Promotion requires a caught-up assigned standby. The old generation cannot append, report a result or void the promoted match. Revoking and regranting host verification cannot revive a stale assignment. |
| Terminal position | A replicated result uses the committed position and independently reported terminal evidence. Disagreement or a missing required report leaves Elo unchanged. While Central has the match [on one host](#a-match-that-goes-on-with-one-host), that host's report is the only one required. |
| One host left | Central alone decides that a match is on one host, for one generation and one host at a time, and only for a host that both players approved and that voted for the last agreed position in that generation. |
| Updated host | The offered build pairs new matches. In a running one a host keeps or regains its place by the build it offers or by its own vote in this match, never by the game alone. A vote keeps its place in a pause, but a lease, and with it a new vote, needs the build or both players' approval. |
| Privacy | Private setup and decisions stay out of the public board, player profile, queue status and diagnostics. The host journal is accessible only to eligible assigned hosts. |

Central presents the primary and any standby by canonical origin. Each participant
approves disclosure to that operator for this match, explicitly covering both
verification and later hosting. Independently, Central checks both acceptances
of each operator's current published terms. A changed document, verification
epoch, or replacement operator requires fresh approval. A participant can decline
an outstanding operator without rating changes. These checks apply to single-host
assignments too. Only the two participants may read each other's published names.

The title at the table ([ranked](ranked.md#a-deck-at-the-table)) is untrusted
player text for one live match, behind a switch that is off until the
operator sets it. The authenticated session fixes the chair, and the first
title stands. Readers cannot query a third account or select another pool, and
read the opponent's title only once the game has started, when leaving is no
longer free. Both records come from the assigned host's registered pools; that
registration is still the trust boundary. The read holds a shared lock on the
match until the records have been read, and a title is written under the same
lock, so none can arrive after the match ended. Residual: a title can mislead,
insult, or name a player or a strategy, and the record's figures point to the
deck's row on the public board. Clients must render the title as plain text
and keep it within the table.

The host-facing ranked JWT uses the distinct signed purpose `ranked_seat` and
the host's origin as audience. Its subject is a database-generated UUID scoped
to this match and host. Its revocable session is separate from ordinary gateway
admission. Claims omit names, tags, migration IDs and terms. Host work and seat
claims use the same two aliases, in seat order, including during recovery.
To activate a seat the gateway also presents the ranked SID from the JWT the
player handed it. Central checks the exact live native session and account, the
host, match, generation, token expiry and revocation. The alias and registered
deck commitment alone cannot activate a seat.
Prior identity-bearing ranked JWTs cannot enter this admission path. Gameplay
itself, especially distinctive decks and timings, can still permit recognition.

The operator identity is the registered gateway owner. Distinct owner IDs help separate failure domains but cannot prove physical separation or rule out collusion. Matching engine builds can reproduce the same rules bug. The Central storage tests exercise authority and atomic accounting; the gateway and client integration checks exercise deterministic replay, private seat projection and the order in which players see effects.

## Implementation review

The transaction locks the match and its current role assignment before accepting private activity. The expected generation, authenticated host, verification epoch, capacity advertisement, compatibility, deadline and per-seat permission are checked at the corresponding authority boundaries. A takeover creates a new generation. Independently recorded votes bind a specific host, generation, position and history digest.

The command journal accepts at most 4,096 positions and 16 MiB of aggregate command bodies per game. An individual command is limited to 32 KiB, the opening to 192 KiB, and an ordered read to eight entries. The frozen opening binds Central's seed, both normalized pools, game and compatibility. Runtime grants limit writable columns. The terminal transaction applies both scores and both receipts together with certification. The host, the participant and the public reader use distinct response types.

The PostgreSQL fixture uses migrated synthetic accounts under the deployed runtime grants. It advances fixture deadlines with its operator role and submits protocol operations through authenticated store entry points. A constraint scoped to one synthetic match interrupts settlement at the receipt write, so rollback and idempotent redelivery can be observed. The SDK fixture signs in two native accounts over HTTP and verifies the issuer's signed host-scoped subject, seat proof, audience, match and generation. The public listener refuses direct token export and internal routing requests. A separate gateway process test exercises the relay and engine replay.

## Verification on

On Linux, `cargo xtask postgres` passed against a newly migrated PostgreSQL 18.6 instance using separate migrator and restricted runtime roles. The native HTTP suite took 133.73 seconds, the full store suite 69.79 seconds and the two additional native suites 2.13 and 2.18 seconds. The fixture removed its container and listener. A separate macOS run of `cargo xtask postgres --store-only` passed in 87.03 seconds.

The store suite checked selection across incompatible builds and shared owners, participant-only handles, two-seat operator consent, stale and foreign proofs, an independently ordered clock outcome, exact retries and atomic rollback. Recovery cases included an uncertified standby, promotion with a pending decision, a new operator's changed terms, consent refusal, old verification epochs, divergent evidence, and terminal private-data erasure. After erasure, both seat receipts and the certified terminal position remained readable. The HTTP tests checked the actual issuer and signature, pseudonyms across operators and successive matches, claim retries, and refusal of public credential export.

## A host that comes back updated

Design pass. A host's advertised build is its own word, and so is its pulse; Central sees no engine. The advertised build therefore guards against a mistake, never against a dishonest host, which could go on offering the old one. It stays the only thing that pairs new matches. For a match under way it gives way to what the host did in it. What must hold ([ranked](ranked.md#a-host-that-comes-back-updated)):

- no host votes in a match unless it offered the match's build when it cast its first vote there;
- both places always belong to two owners, a returning host's too;
- a returning host brings no authority with it: the generation it led is over, so its reads, pulses, votes, results and voids of that term are refused, and it comes back as the standby, with both players' consent for its present terms;
- a replicated match whose host lost the engine goes as after a crash: without pulses in 45 seconds the place is empty, and no return, refusal or replacement moves the pause's five-minute deadline. Only an agreed position clears it;
- a single-host match rests on its one host's word, as it always did: the host voids what it cannot carry on;
- a new verification epoch and five minutes of silence still end every role and every single-host match;
- a host that holds a place by its vote alone cannot keep it from a host that offers the build, and cannot make the leader start its term again and again.

Implementation pass. `KEEPS_PLACE` is the one condition: the build offered now equals the match's, or a row in `ranked_witnesses` names this host for this match. The role check, the lease health, the work list and a seat's admission use it. That a match has its game is not enough: a host that awaits consent pulses to hold its reservation before it has an engine, and could keep a place that it cannot fill. A vote needs consent, the opening and the build, so it is the stronger sign and costs no more to read. The rows live as long as the match does. `replacement` keeps its owner, exclusion, capacity, verification and freshness conditions for both kinds of candidate, orders those that offer the build first, and asks again under the host's lock. `Ready` resets a host's continuity for a new epoch or silence alone. No message, column, grant or migration changes.

Adversarial pass. The store suite runs against PostgreSQL 18 under the runtime role. Both hosts of a running match offer no engine and then another build, keep their roles, admit both seats and settle with two receipts. A leader that lost its lease is refused everything in its old term, is let in again as the standby on another build, and has to agree on the opening afresh. A host of the leader's owner is not let in even with a vote on record, nor is one that offers another build and never voted. A host without the engine loses the place, cannot pulse itself back and leaves the deadline where it was; one that offers the build goes before it, and loses the place at once when it changes its build before its first vote. A match without a game loses a host that changes its build. A single-host match survives both offers and takes its result, and ends after five minutes of silence.

### The bounds of a vote and of a lost game

Design pass. Three waits had no bound of their own. A host pulses for a match that awaits the players' approval before it has an engine, so that pulse says nothing about an engine; in the second place, which another host may be able to fill, the build it offers or an approval that stands has to come with it. The lead goes to nobody without both players' approval of both hosts, so a leader that waits for it is bounded by the pause. A vote is a reason to wait for a host as long as the pause lasts, but not to seat it anew each time its lease ends, for each new seat gives the leader a new generation. So the place stays with it in one generation. That is no more than a longer lease: nobody else had the place in between, nothing was certified without it, and it still needs a lease to vote. And a single-host match depends on the host telling Central how it ended, which a host that no longer knows the game never does.

For the last, no message says during play that a single host still has the game, and Central must not end a long game for that. Neither a player's claim nor their absence is evidence: a losing player could produce both. The host's own answer is. A gateway refuses a returning player's seat with 403 and one fixed sentence when it has no such seat in the game Central named, and passes on Central's refusal of a claim as 401. Central counts that sentence and no other 403, which may come from something in front of the gateway, and only while the session, the route, both players' consent and the seat's proof stand. A gateway that words it differently is not counted, and then the twelve hours apply. A seat given later, to either player, takes it back. A dishonest host gains nothing, since it can void its match at any time.

Implementation pass. `routing::pulse` extends the second host's lease if `offers::offered` or `privacy::approves` holds. The latter asks for this host alone: it keeps its place while the leader waits for approval. When the second host's lease ends, `leases::maintain` asks `offers::replacement` for a host that offers the build, and for one with an old vote only if the second host is not around. Without one it leaves the generation as it is, or starts a single new one if the second host has voted in the current one, because its running engine would not vote again. `SECOND_WAITS` lets that host see its work, read the journal and pulse in the pause. `Attest` keeps the strict check of the lease. The grant is checked with the credential on every call, so a withdrawn one ends the wait at once. `AccountStore::ranked_seat_answered` shortens `lease_until` to five minutes at most, or gives a shortened one its twelve hours from the match's creation back, for a playing match without a second host. The relay calls it, and the existing poll and the hosts' offers end the match. No message, column, grant or migration changes.

Adversarial pass. In the store suite a returned second host whose terms changed pulses without gaining time, is seated when both players approve it long after its lease, and makes way for a host that offers the build. A leader whose terms changed keeps the lead, and the match ends with the pause. A host without its engine costs the leader two generations in a pause, one for the takeover and one for the place, however often its lease ends, and another host with an old vote does not take the place from it while it is around. A second host that was down for longer than its lease reads the match, is refused a vote before its first pulse, and then votes; the match goes on and ends with its result. One that waits and loses its verification can neither read nor pulse. A host that has the place by its offer and has not voted gets no such time: if it keeps offering the build and never starts the game, it is asked again as before, a new generation each time. When both leases end, the old leader stays out, and the second host leads only after a vote of its own in the current generation: it could have taken the lead with that same vote before its lease ended, and the pause it returns in has certified nothing. A host with a new verification comes back by its old vote only as a new host: its old term is refused, it sees nothing before both players approve it for the new epoch, and the match then ends with its result. A refusal reported for a stranger's session or for a seat whose proof has run out changes nothing, nor does one in a match with two hosts; a second one does not put the end off, a seat for the other player does, and a result that arrives in the five minutes is rated. The native client's suite sends the refusal, and one that is not the gateway's own, through the real relay.

## A match that goes on with one host

Design pass. Until now a match whose second host stayed away paused for five minutes and ended unrated: a player who was winning lost the game to somebody else's outage. The owner decided that the match goes on with the host that is left ([ranked](ranked.md#when-one-host-stays-away)). That gives up, for the rest of such a match, the protection of a second verifier. What remains is what a single-host match has had from the beginning: a verified host whose word is taken for the course of the game, while Central authenticates every input at its player, orders it and keeps the clocks. So the question is never whether one host may be trusted, but whether anybody gains by bringing the state about, and whether more than one host could ever be in it. What must hold:

- **One judge.** Which host leads, whether its lease runs and whether it may certify alone are rows that Central writes under the match's lock. No message says "I am alone" and no host is asked. Two hosts that cannot reach each other and both believe they are left are two callers of one lock: one of them is the leader, and only its vote can count alone.
- **A partner that is gone.** The hosts do not talk to each other, and only Central's own record of a host's pulses says that it is gone. The one that is left certifies alone only if it belongs to neither player. What the lost host said still counts: a position on which it had voted differently, in whatever generation, is not settled alone and ends in a dispute, unless the lost host belonged to a player and the one that is left is Central's own.
- **A host that belongs to a player** certifies nothing by itself. The players approved it beside another host, and without one the match waits and ends unrated. Every way into the state asks the same question (`alone::may`): for the leader, for the second host after a takeover, and for a host that returns or is newly placed. Central's own gateway is neutral: it is the one row of `gateways` without an owner, by a constraint of the table, and whoever runs it runs Central.
- **Two different votes.** To go on alone beside nobody is one thing, to be believed against another host is a second one. The first asks that the host belongs to neither player; the second that it is Central's own gateway, run by those who run Central and so decide the match in any case. Beside it a player's own host that votes differently is dropped, and the match goes on. Between any other two nobody is believed, and the match is disputed and ends unrated: a registered owner who is neither player is no evidence of who is right. It makes no difference that one of them contradicts a certified position, for a single host may have certified it; nor is anybody dropped for a contradiction by Central's own. Every such decision is on record with both hosts, because it does not show which of them was right.
- **A vote that does not come.** While an input is open no clock runs, so the wait for its certificate is bounded: 45 seconds of play, then a new generation in which both hosts vote afresh. That is not held against a host once or twice, because a replay in the middle of play can take so long. The third stop in a match ends the host's part in it, whatever the reasons were, so the stops of one host are bounded as well. A stop for both at once is no evidence against either, because Central's own absence looks the same; it counts only as long as the match has not moved on from that position.
- **The leader's own proof.** It must have voted for the agreed position in the current generation. The takeover and the loss of the second host both begin a new one, so its engine has replayed the match and its digest has been compared with the one that two hosts agreed on before.
- **The old term is over.** A generation is still the fence: reads, pulses, votes, results and voids of the lost host's term are refused, as is the way of a host whose match never had a second one. The right to certify alone is bound to one generation and ends with it, whatever the record says.
- **A partner that returns** has no authority until it agrees. It votes for what it has replayed; an equal vote for the newest position makes two hosts, a different one is a disagreement, and one for an earlier position decides nothing. Until then it cannot take the lead either, because the leader's lease runs.
- **No return moves a deadline.** The five minutes run from the beginning of the pause. They end by an agreed position, or by one that a host may certify alone, and by nothing else.
- **No player can bring it about or prevent it.** A question about a new operator could be left unanswered until the pause ran out, or refused, and either would leave a losing player without the loss. So from the thirtieth second on nobody new is asked for, and a question that is still open lapses at the sixtieth, where the match can go on with the host that is left. Beside a player's own host the question stands until the pause ends. While the match is on one host only hosts that both players have already approved are seated.
- **Terms and grants** are checked as before at every disclosure and vote. A host whose approval lapses because its terms changed does not certify alone.

Where it is not defensible, the match ends as before: with a host that belongs to a player; when two hosts disagree, except a player's and Central's own; without an opening that two hosts agreed on, for a single host could have chosen what is played; without a host that both players approved; and when both hosts are gone for five minutes.

Why 75 seconds: the lease has to end first (45 seconds), because until then the lost host could vote. The rest covers a host that restarts on the edge of its lease; it reads the match, starts its engine and votes in that time. A host that is there but not ready gets twice as long, since its return is more likely than a stranger's.

A host of an earlier release takes all of this without knowing it. A leader sees a new generation, starts its engine, votes, and is told that the match is playing. It never asked whether a second host was there. A returning second host finds an assignment as after any lost lease, now in a match that is playing; it catches up and votes as it does in a pause.

### Who is missing, and what happens

The seconds count from the last sign of life of a host that is gone, from the receipt of an input that waits, or from the beginning of the pause, as the row says. "Void" is the end without a score, five minutes after the pause began. The tests of the store suite carry the names in the last column.

Measured 29 December 2026 in joint runs of Central and its hosts, from the loss: with the second host gone, paused at 45 s and alone at 81 to 87 s; with the leader gone, alone at 75 to 77 s.

| Missing | Left | What happens | After | Test |
| --- | --- | --- | --- | --- |
| The second host is gone | The leader, neither player's | It goes on alone | 75 s | `second_gone_neutral_leader` |
| The second host is gone | The leader, Central's own gateway | It goes on alone, whoever plays | 75 s | `second_gone_official_leader` |
| The second host is gone | The leader, a player's | Paused; another host is asked for until the end, then void | paused at 45 s, void at 345 s | `second_gone_players_leader` |
| The leader is gone | The second host, neither player's | It leads, then goes on alone | 45 s, 75 s | `leader_gone_and_two_takeovers` |
| The leader is gone | The second host, Central's own gateway | It leads, then goes on alone, whoever plays | 45 s, 75 s | `leader_gone_official_second` |
| The leader is gone | The second host, a player's | It leads and waits for another host, then void | 45 s, void at 345 s | `leader_gone_players_second` |
| The second host is there and not ready | The leader has voted, neither player's | It goes on alone; an approved second host catches up beside it | 60 s of the pause | `second_not_ready_neutral_leader` |
| The second host is there and not ready | The leader has voted, a player's | It waits for the second host as long as the pause lasts, then void | 300 s of the pause | `second_gone_players_leader` |
| The leader is there and not ready | The second host has voted | The second host leads, the first gets the second place | 60 s of the pause and 45 s after the vote | `leader_not_ready` |
| The second host's vote for an open input | Both are there | Paused, a new generation, both vote afresh | 45 s from the receipt | `vote_missing_of_the_second` |
| The leader's vote for an open input | Both are there | The same | 45 s from the receipt | `vote_missing_of_the_leader` |
| Both votes for an open input | Both are there | The same; it counts for neither once the match has moved on, and three times at one position end the match | 45 s from the receipt; void 300 s after the third | `vote_missing_of_both`, `stopped_together` |
| A host for which the match stops the third time | The other | As if that host were gone; nothing it does brings it back into this match | a second host takes over at once, a leader goes on after 30 s of the pause | `third_stop`, `vote_missing_of_the_leader` |
| The leader of a match on one host, gone or without its vote | Nobody, or an approved host that knows the match | Paused; either votes afresh and goes on alone, else void | 45 s, then 30 s of the pause; void after 300 s of it | `leader_gone_and_two_takeovers`, `vote_missing_of_a_lone_leader` |
| Both hosts are gone | Nobody | Paused, then void | 45 s, void at 345 s | `both_gone` |
| Both at once, and both are back, as after an absence of Central | Both | Paused; the second host leads with its vote, the first gets the second place; it counts for neither | as soon as both have voted | `stopped_together`, `leases_end_together` |
| Nobody, but the votes differ | Any two but Central's own and a player's | Disputed, then void | at once, void after 300 s | `votes_differ_after_a_return`, `votes_differ_with_a_lost_host`, `votes_differ_of_both_players`, and the other pairs in each of the next rows |
| Nobody, but the votes differ | Central's own leads, the second host is a player's | The second host is out; the leader has the input anew and goes on alone | paused at once, 30 s of the pause | `votes_differ_players_second` |
| Nobody, but the votes differ | The leader is a player's, the second host Central's own | The leader is out; the second host leads, then goes on alone | at once, 30 s of the pause | `votes_differ_players_leader` |
| Nobody, but a host contradicts what is settled | A player's and Central's own | The player's is out if it is the one that did, else disputed | as above | `contradicts_what_is_settled` |
| Nobody, but a player's host beside a match on one host votes differently, or did before it was lost | The leader, Central's own | The player's host is out, the game is not touched | at once | `votes_differ_beside_a_lone_leader`, `votes_differ_with_a_lost_players_host` |
| The second host, before two agreed on the opening | The leader | Paused; another host is asked for, then void | 45 s, void at 345 s | `no_agreed_opening` |

A host that comes back beside a running game is one of two again with its first equal vote (`host_returns_beside_a_lone_leader`). No row's time is moved by anybody's return.

### Passes of the one-host rules

Implementation pass. An open row in `ranked_alone` whose generation is the match's own is the right to certify alone (`ALONE`); an open row of an earlier one says that the match was on one host and is interrupted (`STRETCH`). A partial unique index allows one open row per match. `alone::begin` reads the leader's vote and ends the pause in one transaction. `leases::maintain` calls it through `go_on`, with the leader's lease and the players' approval established under the same locks. `evidence::attest` first compares the two votes of a term, then asks whether both places are filled by live, approved hosts, and only then whether the match is on its leader. A leader's lone vote that cannot be certified at this moment is refused rather than kept, because a host votes once and nobody else would complete it. `clock_availability` and the clock's last common heartbeat use the leader alone in that state.

Two older rules changed with it. A takeover asks for the players' approval of the host that takes over, no longer of the one that is gone: a leader whose verification or terms had changed would otherwise have held the match back from a sound second host. And the time since the lost leader's last pulse is given back before its lease is replaced by the new leader's; it was counted from the wrong lease until now.

The decision clocks also stand still from the receipt of an input to its certificate, with one host or two. Before, a player who had moved saw their time run on while a host was slow or lost. Nothing could be ruled in that time, but a question that both engines kept open had been charged for it. A player gains nothing from it: the wait begins with an input of theirs or their opponent's and ends with the certificate or, after 45 seconds, with a pause. Time away is counted as before. The refund after an outage takes back only what had been charged.

`State::held_since` in the clock's checkpoint says since when the match has been played with an input open; every pause and every new generation takes it back. `clock::late` compares it with the time now, at each player's poll and each pulse of either host, so it needs no timer. `leases::maintain` notes in `ranked_stops` for whom the match stops before it decides anything else, and `KEEPS_PLACE` and `offers::replacement` count those rows, so a host with three has neither a lease nor a place. `ranked_witnesses.voted_at` says how long a second host has waited for the leader's vote: a takeover lets both start afresh, and without that wait two slow hosts could take the lead from each other until the pause is over.

`evidence::disagree` decides on two different votes. It asks `alone::may` for both hosts and `alone::central` for the one that would stay, writes the one that is dropped and the one that is kept to `ranked_stops`, and leaves the rest to `leases::without`, which pauses the match and maintains it as if that host were gone. `welcome!` refuses a host with such a row. A lone leader looks at the votes of every generation (`alone::contradicted`) and, if it is Central's own, passes over those of players' hosts. `offers::allocate` orders the hosts of a build by whose they are, Central's own, neither player's, a player's, so that the first two are the pair and the first one leads; and the builds by their leader and then by their second host.

A client may send a choice again that was refused only because the generation had changed. It cannot be carried out twice: before anything else but the fence, Central looks for the command ID among the match's inputs of every generation. The same player, parent and body get the receipt of the first attempt, whether it is certified by then or not; anything else under that ID is a conflict. It cannot answer another question either, because its parent is a position and the chain up to it, which is the match's whole history. A new command is taken at the match's present head only, and at that head the engine asks what the player saw, whichever host runs it.

Adversarial pass. The store suite (`cargo xtask postgres --replicas-only`) runs these cases under the runtime role:

- a second host is lost: no certificate before the leader's vote however long the pause lasts, none at 25 seconds, then the same generation goes on; votes of the lost host in the old and the current generation and a single-host result are refused, and the result settles with two receipts;
- the lost host returns on another build: it is seated without a pause or a question, its votes for earlier positions change nothing, its first equal vote for the newest position closes the record, and the result then needs both;
- it returns with another result for a position that was certified alone: disputed, then void;
- the lost host had voted differently on an input before it was lost: the leader's lone result for that input is disputed;
- a returned host votes ahead of the leader: nothing is certified and it cannot promote itself, and the position is certified by both when the leader votes;
- a returned host falls away again beside the running game: its place is empty, and the game is not touched;
- the leader is lost, the second goes on alone and is lost too: it returns in the pause, may read before its lease and vote only with it, and the deadline stays; it is lost again, and the first host proves the position, leads and goes on alone. Three stretches are on record, and every earlier generation is refused;
- both are lost: void after five minutes, and a returning host is refused;
- a second host whose approval nobody answers loses the place after a minute, a refusal after that is refused itself, and an operator who is there all along is not asked for while the match is on one host;
- the leader's verification is withdrawn: the second host takes over and goes on; the old leader under a new grant is not seated without a new approval;
- the leader's terms change while the match is on it: it pauses, asks, and ends unrated without an answer;
- a match without an agreed opening waits out its pause;
- the host that is left belongs to the first player, or to the second: nothing goes on, a third host is asked for and its question does not lapse, both players see the same, void. The same for a second host that takes over, and it goes on when the first is back. Central's own gateway goes on;
- an input without the second host's vote, the leader's, or either's: nothing at 44 seconds, a new generation at 45, the whole time again after the pause. The third time that host cannot pulse, read or be seated. Stops for both at once cost neither its place, however many, except three at one position. A lone leader has the pause to vote afresh;
- both are there and only the second has voted: it leads after its wait and not before, and the old leader does not get the lead back by voting first;
- the match is on one host, on two and on one again in the same generation: two rows, and a rated result;
- a player's host and Central's own disagree: whoever votes first, whichever leads, beside a running game on one host and after the player's host is gone, on an open input, a certified position or its own earlier vote. The match ends rated each time and the player's host cannot pulse or be seated. The same cases with a third party's host in the place of Central's or of the player's: disputed, and nobody is dropped. Central's own contradicts a certified position or itself: disputed. Both are players': disputed;
- which pair a new match gets: Central's own leads wherever there is a second host for it, before two of neither player on another build; two of neither player before a mixed pair, on one build and between two; the leader of a mixed pair is not a player's; two of the players' own where there is nothing else;
- truly concurrent transactions, each order made certain by a lock that a third one holds until both wait: a takeover against the leader's late vote, a takeover against new terms of the host that takes over, and two players' polls at the end of a lease. One host leads, one generation begins, and no position is certified twice;
- the clocks give back the time since the last pulse of either host and stand still in the pause; they also stand still from a receipt to its certificate, with one host and with two;
- a choice is taken, its receipt is lost and so is the leader: refused for the old generation, the same command gets the first receipt before its certificate and after it, and the journal has it once. Under the same ID another parent or the other player is refused, as is a new command for a head that has passed.

Residual. A match on one host has the trust of a single-host match whose host belongs to neither player, and the players learn of it from the number of operators `Hosts` names. Where a player's host and Central's own disagree, Central's is believed, and the record of both is what shows if it is the one that is wrong. A host that is alone and stays away for five minutes ends the match unrated, as any single host does.

The rules on whose host may decide alone, on the 45 seconds, on repeated stops and on disagreement come from a review by another model of the first version. These passes are by the implementing agent and are not an independent audit.
