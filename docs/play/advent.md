# Advent doors and rewards

[Documentation](../README.md) › [Play and rewards](README.md)

**What this is.** A reference for advent doors and rewards. **For** game integrators.

**In short.** A date opens a door. The account keeps the reward.

Central opens one door at midnight in Europe/Berlin on each day from December 1 through December 24. Every account gets the same board and reward for a given door. Earlier doors remain playable through January 6. The 2026 campaign opens at 23:00 UTC on November 30 and closes at 23:00 UTC on January 6, 2027. Central selects the active campaign or the closest upcoming one for a fresh client, including in early January. It returns an empty discovery result when neither exists.

A player can request either of two free hints and try a released board as often as they wish. Central evaluates the submitted moves against the privately provisioned board. The first winning submission records the solution and grants its permanent inventory item in the same transaction. A lost response or a closing campaign therefore preserves the earned item. A claim retrieves that reward for presentation, including after closing or changing devices. Repeated claims return the same entitlement. [Tactical rules and validation](advent-puzzles.md)

The authenticated official gateway bridge can also attest a locally verified engine puzzle completion on `POST /v1/advent/complete` (`Authorization: Bearer <bridge>`, `Baylee-Central-Protocol: 3`, optional `baylee-mat-framing: 1`) with `{"account_id":[u8;16],"year":u16,"door":u8}`. Central enforces the same release window and active non-AI account checks, inserts the solution and cosmetic entitlement atomically (`ON CONFLICT DO NOTHING`), and returns `{"door_state":"claimed","reward":...}` idempotently while keeping legacy `advent::Request::Submit` working for older clients.

## Acquisition and display

The calendar sends an account's door states and release times. During the campaign it can also return the private calendar mosaic. A winning submission adds the fixed reward to the player's inventory. Claiming reveals its title, finish and artwork metadata on the reward screen. The inventory remains available after the campaign. Account deletion cascades to the player's solutions and entitlements.

Sleeve and playmat selections belong to the individual deck. When a ranked player presents that deck for a match, Central verifies ownership and slot type, then freezes the two selections for that player and match. Only its two authenticated participants, and an administrator of Central who watches the duel where the operator switched that on (`admin_ranked_players`, 29 December 2026), can fetch the metadata or bytes of the displayed slots while it is playing. Central drops the match selections when play ends. Ordinary gateways use the separate table appearance grant and check their admitted seats before delivering a displayed asset.

At a casual table, the wearer's native account requests a five-minute invitation for its game, seat and registered gateway. The host confirms that invitation with the ordinary admission of the person holding that chair. For up to ten minutes, active participants can request an equipped slot through the host, including guests. Central checks the host, wearer, slot, expiry and session on every image page and cache lookup. Renewing the appearance requires fresh owner consent.

Central keeps the last host-confirmed selection for that account, table and seat for up to 24 hours after confirmation. A player returning on another device can use it to request a fresh invitation after signing in at the same gateway. Choosing an empty outfit clears the selection. Ending the game closes local reads immediately and tells Central to retire the grants and recovery record. If the host loses its connection, each permission expires on Central's clock and the retention sweep deletes the expired rows.

The shipping code contains the puzzle evaluator, calendar logic and generic presentation. The operator provisions the campaign boards and original static WebP files privately. The database verifies each image's declared length and SHA-256. It stores the bytes separately from the metadata projections. The runtime account has read access to campaign data and artwork, and insert access for solutions and grants. It cannot publish or replace campaigns.

Each private image transfer authorizes its scope again for every bounded 192 KiB range. Clients can confirm a cache hit using the expected digest. A changed or partial transfer is discarded. The receiving client verifies the final byte count, digest, declared dimensions and supported format before displaying an image.

## The award

An account has one permanent award for complete calendars. Its
count is the number of years in which all 24 doors are recorded for the
account, and it earns Bronze, Silver, Gold, Platinum and Obsidian at 1, 2, 3,
5 and 10 years. Central stores nothing for it: the count is read from
`advent_solutions` with each answer ([awards](../accounts/browser.md#awards)), so
2026 counts from the moment the last door is in.

- A door counts for its campaign's year whenever it was opened while the
  campaign ran, up to January 6.
- A door is recorded once per account, year and number, whether the move was
  submitted here or the official gateway attested it, so opening one again
  adds nothing.
- Only a door its campaign has can be recorded. A year with fewer than 24
  doors would count for nobody; the importer publishes 24 or none.
- A recorded door stays recorded. Correcting a door's puzzle, hints or
  reward, or closing the campaign, takes no year away.
- Deleting the account deletes its doors and with them the award.

The count is shown like a Challenge medal: to the player, and to others where
the player's profile is public. Which doors are open in an unfinished year
is told to nobody but the player, by the calendar alone.

## Individual gifts

Migration 000073 permits one account to own a particular static sleeve or
playmat. The operator records the owner and grant time directly on the art
row. The collection labels it with source type `personal`. Clients predating
that label read it as `Unknown` and can still equip the item. There is no
calendar solution, ranked achievement or report count for a gift. Deleting
the account deletes its personal images and dependent equipment rights.
