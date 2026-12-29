# Ranked replication assurance

## Design review

A ranked duel has two independently authenticated players. Each stays connected to their home lobby. Central holds the authority to assign gateway roles, order accepted decisions, change the active host and settle Elo. A verified host receives private game evidence only for its own assigned match and current verification grant.

| Asset or boundary | Required invariant |
| --- | --- |
| Host selection | Prefer two verified gateways under different registered owners with matching compatibility and capacity. Single-host fallback is a choice made at initial assignment. |
| Player intent | Central authenticates the submitting seat independently. The primary cannot submit a decision as the other player. |
| Accepted decision | The match's durable head advances once, for the expected position and a stable command ID. An exact retransmission identifies the original acceptance. |
| Handover | Promotion requires a caught-up assigned standby. The old generation cannot append, report a result or void the promoted match. Revoking and regranting host verification cannot revive a stale assignment. |
| Terminal position | A replicated result uses the committed position and independently reported terminal evidence. Disagreement or a missing required report leaves Elo unchanged. |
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

## Verification on 23 November 2026

On Linux, `cargo xtask postgres` passed against a newly migrated PostgreSQL 18.6 instance using separate migrator and restricted runtime roles. The native HTTP suite took 133.73 seconds, the full store suite 69.79 seconds and the two additional native suites 2.13 and 2.18 seconds. The fixture removed its container and listener. A separate macOS run of `cargo xtask postgres --store-only` passed in 87.03 seconds.

The store suite checked selection across incompatible builds and shared owners, participant-only handles, two-seat operator consent, stale and foreign proofs, an independently ordered clock outcome, exact retries and atomic rollback. Recovery cases included an uncertified standby, promotion with a pending decision, a new operator's changed terms, consent refusal, old verification epochs, divergent evidence, and terminal private-data erasure. After erasure, both seat receipts and the certified terminal position remained readable. The HTTP tests checked the actual issuer and signature, pseudonyms across operators and successive matches, claim retries, and refusal of public credential export.

## A host that comes back updated (27 December 2026)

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

### The bounds of a vote and of a lost game (28 December 2026)

Design pass. Three waits had no bound of their own. A host pulses for a match that awaits the players' approval before it has an engine, so that pulse says nothing about an engine; in the second place, which another host may be able to fill, the build it offers or an approval that stands has to come with it. The lead goes to nobody without both players' approval of both hosts, so a leader that waits for it is bounded by the pause. A vote is a reason to wait for a host as long as the pause lasts, but not to seat it anew each time its lease ends, for each new seat gives the leader a new generation. So the place stays with it in one generation. That is no more than a longer lease: nobody else had the place in between, nothing was certified without it, and it still needs a lease to vote. And a single-host match depends on the host telling Central how it ended, which a host that no longer knows the game never does.

For the last, no message says during play that a single host still has the game, and Central must not end a long game for that. Neither a player's claim nor their absence is evidence: a losing player could produce both. The host's own answer is. A gateway refuses a returning player's seat with 403 and one fixed sentence when it has no such seat in the game Central named, and passes on Central's refusal of a claim as 401. Central counts that sentence and no other 403, which may come from something in front of the gateway, and only while the session, the route, both players' consent and the seat's proof stand. A gateway that words it differently is not counted, and then the twelve hours apply. A seat given later, to either player, takes it back. A dishonest host gains nothing, since it can void its match at any time.

Implementation pass. `routing::pulse` extends the second host's lease if `offers::offered` or `privacy::approves` holds. The latter asks for this host alone: it keeps its place while the leader waits for approval. When the second host's lease ends, `leases::maintain` asks `offers::replacement` for a host that offers the build, and for one with an old vote only if the second host is not around. Without one it leaves the generation as it is, or starts a single new one if the second host has voted in the current one, because its running engine would not vote again. `SECOND_WAITS` lets that host see its work, read the journal and pulse in the pause. `Attest` keeps the strict check of the lease. The grant is checked with the credential on every call, so a withdrawn one ends the wait at once. `AccountStore::ranked_seat_answered` shortens `lease_until` to five minutes at most, or gives a shortened one its twelve hours from the match's creation back, for a playing match without a second host. The relay calls it, and the existing poll and the hosts' offers end the match. No message, column, grant or migration changes.

Adversarial pass. In the store suite a returned second host whose terms changed pulses without gaining time, is seated when both players approve it long after its lease, and makes way for a host that offers the build. A leader whose terms changed keeps the lead, and the match ends with the pause. A host without its engine costs the leader two generations in a pause, one for the takeover and one for the place, however often its lease ends, and another host with an old vote does not take the place from it while it is around. A second host that was down for longer than its lease reads the match, is refused a vote before its first pulse, and then votes; the match goes on and ends with its result. One that waits and loses its verification can neither read nor pulse. A host that has the place by its offer and has not voted gets no such time: if it keeps offering the build and never starts the game, it is asked again as before, a new generation each time. When both leases end, the old leader stays out, and the second host leads only after a vote of its own in the current generation: it could have taken the lead with that same vote before its lease ended, and the pause it returns in has certified nothing. A host with a new verification comes back by its old vote only as a new host: its old term is refused, it sees nothing before both players approve it for the new epoch, and the match then ends with its result. A refusal reported for a stranger's session or for a seat whose proof has run out changes nothing, nor does one in a match with two hosts; a second one does not put the end off, a seat for the other player does, and a result that arrives in the five minutes is rated. The native client's suite sends the refusal, and one that is not the gateway's own, through the real relay.

These passes are by the implementing agent and are not an independent audit.
