# Baylee Central

The account service and the website behind
[Baylee](https://github.com/AceVik/baylee), a free, unofficial fan client for
Magic: The Gathering. One Rust workspace, two things that run:

- **`central.baylee.app`**, the service that Baylee's client and its gateways
  (the servers that host tables) talk to: accounts, friends, chat, Ranked.
- **[baylee.app](https://baylee.app/)**, the website: downloads, guides, the
  account pages, leaderboards and the chat in the browser.

You do not need this repository to play. The game and its servers live in
[AceVik/baylee](https://github.com/AceVik/baylee), and playing offline needs
no account. Central's source is public so that anyone can read exactly how it
handles their data.

[Website](https://baylee.app/) ·
[Download the game](https://baylee.app/en/download) ·
[Discord](https://discord.gg/4pP3uAwgY) ·
[Documentation](docs/README.md)

## What it does

| | |
| --- | --- |
| **Accounts** | Sign-in uses OPAQUE (RFC 9807): the device proves that it knows the password without sending it. An e-mail address is optional. [Crypto protocol](docs/security/crypto-protocol.md), [native login](docs/accounts/native-login.md) |
| **Encrypted storage** | Settings, the gateway list, deck backups and chat history, encrypted on the device. [Private objects](docs/accounts/private-objects.md) |
| **Friends and chat** | Friends, presence and end-to-end encrypted messages, in the client and on the website. [Chat](docs/accounts/central-chat.md) |
| **The gateway directory** | Which gateways exist, and the short-lived signed tokens a player shows them. [Gateway registry](docs/gateways/gateway-registry.md) |
| **Ranked** | Elo for players and decks, leagues, seasons, leaderboards. The assigned hosts run the games. [Ranked](docs/gateways/ranked.md) |
| **Challenges, Tower, Advent** | Progress, rankings and rewards. [Challenges](docs/play/challenges.md), [Tower](docs/play/tower.md), [Advent](docs/play/advent.md) |
| **The website** | Rendered on the server in Rust with Leptos, in eleven languages. No tracker and no advertising. [Website design](docs/website/website-design.md) |
| **Administration** | Scoped roles, bug reports and moderation. [Administration](docs/administration.md), [reports](docs/operations/reports.md) |

## What it holds

An account needs a username and password. OPAQUE sign-in sends a proof.
The [legacy login](docs/accounts/native-login.md#legacy-login) has a separate password check. Central keeps what it takes to run the account: the username, a
display name with its tag, the sign-in record, sessions, friends, and the
results of Ranked and the challenges. An e-mail address, a profile picture and
the rest of the profile are up to the person.

Settings, deck backups and chat history reach Central encrypted, with keys it
does not have. It still sees that they exist, how large they are and when they
changed.

The complete list, with purposes and storage times, is the
[privacy policy](https://baylee.app/en/privacy); its text is in
[legal/](legal/README.md). People can export their data and delete their
account themselves ([account deletion](docs/accounts/account-deletion.md)).

## The code

| Path | What |
| --- | --- |
| `crates/central-service` | the executable, for local development and for deployed operation |
| `crates/central-http`, `central-identity`, `central-policy` | the HTTP boundary, authentication, the fail-closed policy |
| `crates/central-postgres`, `central-migration` | PostgreSQL 18 storage and its versioned migrations |
| `crates/central-api`, `central-client`, `central-crypto` | the protocol and the libraries that Baylee's client links (`MIT OR Apache-2.0`) |
| `crates/central-web`, `central-web-server`, `central-web-islands`, `central-web-crypto` | the website: pages, server, and the parts that run in the browser as WebAssembly |
| `crates/central-mail`, `central-push`, `central-picture`, `central-picture-codec`, `central-assistant`, `central-funding`, `central-outbound` | mail, Web Push, profile pictures, the assistant, donations, bounded outbound HTTP |
| `crates/central-package`, `central-deploy` | the signed package of a release, and the program that installs it on the server |
| `crates/central-load`, `central-stage`, `crates/xtask` | synthetic load for measurements, the throwaway server the installer is tested on, and the checks and build tasks |

The priorities, in this order: security, quality assurance, performance, clean
code. Our own crates contain no `unsafe` Rust and no assembly, and there is no
cryptography of our own making.

## Building and testing

You need [rustup](https://rustup.rs), which installs the Rust version that
`rust-toolchain.toml` names, and Docker for the tests against PostgreSQL 18.
Every check is a Rust task:

```bash
cargo xtask gate       # format, policy, clippy, tests, release build
cargo xtask postgres   # the store and the client libraries against a real PostgreSQL
cargo xtask smoke      # the development listener's HTTP boundary (after cargo build --release)
cargo xtask secrets    # looks for secrets in the tree and its history
```

`cargo xtask dev-site` runs Central and the website locally on
`http://127.0.0.1:28794`, and `cargo xtask site` builds only the website's assets
into `target/site/`.

What each task does is in [docs/operations/xtask.md](docs/operations/xtask.md), and how the
development mode is kept apart from real operation in
[docs/operations/dev-mode.md](docs/operations/dev-mode.md). To run Central together with a gateway
and the game, use `cargo dev stack up --central <this checkout>` in a sibling
checkout of [AceVik/baylee](https://github.com/AceVik/baylee).

## Reading on

Start with the [documentation by reader](docs/README.md) or [Central from outside](docs/overview.md).

| Topic | Document |
| --- | --- |
| Working rules, for people and coding agents | [AGENTS.md](AGENTS.md) |
| Architecture | [docs/architecture.md](docs/architecture.md) |
| Threat model and security assurance | [docs/security/threat-model.md](docs/security/threat-model.md), [docs/assurance/README.md](docs/assurance/README.md) |
| Database | [docs/operations/postgresql.md](docs/operations/postgresql.md) |
| Operation | [docs/operations.md](docs/operations.md) |
| Training data and consent | [docs/security/privacy-training.md](docs/security/privacy-training.md) |

Keep security reports private. See the [security policy](SECURITY.md).

## Licence

Central is *source-available*, not open source. Under the
[Baylee Central Source-Available License](LICENSE.md) you may read it, build
and run it unmodified to check its claims or to test software against the
official service, and propose changes. Copying, changing, distributing or
operating it needs the owner's written permission. `crates/central-api`,
`crates/central-client` and `crates/central-crypto` are under
`MIT OR Apache-2.0`; the texts are in each crate's directory. Versions
published before the licence changes remain available under the AGPL.

No Wizards assets, user data, replay corpus, production secrets or
credentials belong in this repository.

## Fan content and responsibility

Baylee is unofficial Fan Content permitted under the
[Fan Content Policy](https://company.wizards.com/en/legal/fancontentpolicy).
Not approved/endorsed by Wizards. Portions of the materials used are property of
Wizards of the Coast. ©Wizards of the Coast LLC. It is a non-commercial
project.

The owner runs only the official services (baylee.app, central.baylee.app and
the official gateway) and publishes only the releases of this repository and of
[AceVik/baylee](https://github.com/AceVik/baylee); only these can the owner
change or take offline. Anyone who runs a copy or a modified version, within
the licence or beyond it, does so on their own responsibility, also towards
Wizards of the Coast and other rights holders. The Software comes without
warranty and with limited liability ([licence](LICENSE.md) § 7). A rights
holder who objects to something in the official services reaches the owner
through the contact in the [legal notice](https://baylee.app/impressum) and the
procedure on [baylee.app/fan-content](https://baylee.app/fan-content); what a
comprehensible notice objects to goes offline promptly.
