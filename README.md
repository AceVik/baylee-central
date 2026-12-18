# Baylee Central

The account service and website behind [Baylee](https://github.com/AceVik/baylee),
a free, unofficial fan client for Magic: The Gathering with its own rules
engine, played at a 3D table with friends or against the AI on Windows, macOS
and Linux. Central runs the website [baylee.app](https://baylee.app/) and the
service at `https://central.baylee.app`, both live since the open beta.

<p>
  <a href="https://baylee.app/"><b>Website</b></a> ·
  <a href="https://github.com/AceVik/baylee"><b>The game, its client and gateways (AceVik/baylee, AGPL-3.0)</b></a> ·
  <a href="https://baylee.app/en/download"><b>Download</b></a> ·
  <a href="https://discord.gg/4pP3uAwgY"><b>Discord</b></a> ·
  <a href="SECURITY.md"><b>Security</b></a>
</p>

You do not need this repository to play: the game and its servers live in
[AceVik/baylee](https://github.com/AceVik/baylee), and playing offline needs
no account. Central is public so that anyone can read exactly how it handles
their data.

## What Central does

- **Accounts without the password on the server.** Sign-in uses OPAQUE
  (RFC 9807): the device proves it knows the password without sending it.
  Recovery codes, an optional e-mail address for password resets.
  ([crypto protocol](docs/crypto-protocol.md), [native login](docs/native-login.md))
- **Encrypted personal storage.** Private data and chat history are
  encrypted on the device before they reach Central.
  ([private objects](docs/private-objects.md))
- **Friends, presence and end-to-end encrypted chat**, in the desktop client
  and on the website, with a push socket for the client.
  ([chat](docs/central-chat.md), [push socket](docs/push-socket.md))
- **The gateway directory.** Gateways are the community servers that host
  online tables; Central lists those an administrator approved and signs the
  short-lived tokens they check players with.
  ([gateway registry](docs/gateway-registry.md))
- **Ranked play**: Elo for players and decks, placement games, leagues,
  seasons and public leaderboards; the games themselves run on a gateway.
  ([ranked](docs/ranked.md))
- **Daily and Weekly challenges, the Tower and the Advent calendar**: their
  progress, rankings and rewards. ([challenges](docs/challenges.md),
  [Tower](docs/tower.md), [Advent](docs/advent.md))
- **The website** at baylee.app: rendered on the server in Rust (Leptos),
  in eleven languages, with the account area, the messenger, the gateway
  directory, the leaderboards and the guides. No tracker, no advertising,
  no font or script from another host; the public pages load nothing from
  elsewhere, and the signed-in chat may show card pictures from Scryfall
  where the person has not turned that off.
  ([website design](docs/website-design.md))
- **Scoped administration** and the moderation of bug reports.
  ([administration](docs/administration.md), [reports](docs/reports.md))

Status and what is deployed: [docs/status.md](docs/status.md).
Privacy: [privacy and training](docs/privacy-training.md), and the
[privacy notice](https://baylee.app/en/privacy) on the website.

## Repository

| Path | What |
| --- | --- |
| `crates/central-service` | the executable: local development and deployed operation |
| `crates/central-http`, `central-identity`, `central-policy` | the HTTP boundary, authentication and fail-closed policy |
| `crates/central-postgres`, `central-migration` | PostgreSQL 18 storage and its versioned migrations |
| `crates/central-api`, `central-client`, `central-crypto` | the protocol and the SDK the Baylee client links (`MIT OR Apache-2.0`) |
| `crates/central-web`, `central-web-server`, `central-web-islands` | baylee.app: pages, server and the WebAssembly islands |
| `crates/central-mail`, `central-push`, `central-picture*`, `central-assistant`, `central-funding`, `central-outbound` | mail, Web Push, profile pictures, the assistant, donations, bounded outbound HTTP |
| `crates/xtask` | the checks and build tasks (`cargo xtask`) |
| `docs/` | architecture, threat model, protocols, operations and every design decision |

## Building and checking

Rust is pinned in `rust-toolchain.toml`; the integration tests need
PostgreSQL 18 (Docker). Every check is a Rust task
([docs/xtask.md](docs/xtask.md)):

```bash
cargo xtask gate       # format, policy, clippy, tests, release build
cargo xtask site       # the website's assets into target/site/
cargo xtask dev-site   # Central and the website locally on http://127.0.0.1:28794
```

Development mode and its isolation: [docs/dev-mode.md](docs/dev-mode.md).
The binding rules for people and coding agents are in [AGENTS.md](AGENTS.md).

**Priorities: security > QA > performance > clean code.** First-party
`unsafe` Rust and assembly are forbidden in every crate, no custom
cryptography, every dependency pinned and reviewed
([threat model](docs/threat-model.md),
[security assurance](docs/security-assurance.md)). Report a vulnerability as
[SECURITY.md](SECURITY.md) describes, not in a public issue.

## Licence

The source is public so that anyone can read exactly how Baylee Central
handles their data. It is *source-available*, not open source: under the
[Baylee Central Source-Available License](LICENSE.md) you may read it, build
and run it unmodified to check its claims or to test software against the
official service, and propose changes; copying, changing, distributing or
operating it needs the owner's written permission. `crates/central-api`,
`crates/central-client` and `crates/central-crypto`, which the Baylee client
links, are under `MIT OR Apache-2.0` (the texts are in each crate's
directory). Versions published before the licence changes remain available
under the AGPL.

No Wizards assets, user data, replay corpus, production secrets or
credentials belong in this repository.

## Fan content, and responsible only for its own services

Baylee is unofficial Fan Content permitted under the Fan Content Policy. Not
approved/endorsed by Wizards. Portions of the materials used are property of
Wizards of the Coast. ©Wizards of the Coast LLC. It is a non-commercial
project. The owner runs only the official services (baylee.app,
central.baylee.app and the official gateway) and publishes only the releases
of this repository and of [AceVik/baylee](https://github.com/AceVik/baylee);
only these can the owner change or take offline. Anyone who runs a copy or a
modified version, within the licence or beyond it, does so on their own
responsibility, also towards Wizards of the Coast and other rights holders.
The Software comes without warranty and with limited liability
([licence](LICENSE.md) § 7). A rights holder who objects to something in the
official services reaches the owner through the contact in the
[legal notice](https://baylee.app/impressum) and the procedure on
[baylee.app/fan-content](https://baylee.app/fan-content); what a
comprehensible notice objects to goes offline promptly.

Initial operator: one official central deployment; federation is deferred.
Repository visibility: public, authorized by the owner on 2026-10-19.
