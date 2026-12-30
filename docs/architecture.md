# Following a request through Central

[Documentation](README.md) › Architecture

**What this is.** The programs, libraries and storage behind the
[caller diagram](overview.md). **For** developers looking for the code
that owns a decision.

**In short.** The website renders pages. The account service decides
what a caller can do. A PostgreSQL transaction checks the records the
operation depends on and commits the change.

## Start with the caller

The installed client and the gateways use the native interface. The
website uses a browser interface with cookies. Baylee’s own game page
uses a third interface with its own bearer. The service can run the
[three listeners](../crates/central-service/src/listeners.rs) together.

| Follow a request | Start here |
| --- | --- |
| What can a client send? | [central-api](../crates/central-api/src/wire.rs) defines the requests and replies. [central-client](../crates/central-client/src/) implements the client side. |
| Which connection accepts it? | [central-http](../crates/central-http/src/) checks the request, its origin and its size. The native interface also checks the protocol header. |
| Who may do it? | [central-identity](../crates/central-identity/src/dispatch.rs) selects the operation by interface and caller. [central-policy](../crates/central-policy/src/) supplies shared policy rules. |
| What changes together? | [central-postgres](../crates/central-postgres/src/accounts/) owns the transactions. [central-migration](../crates/central-migration/src/lib.rs) applies schema changes separately. |
| What starts it all? | [central-service](../crates/central-service/src/main.rs) reads the selected mode and wires the components together. |

For example, follow a password change through the [request](../crates/central-api/src/wire.rs),
[proof](../crates/central-identity/src/password.rs) and [account store](../crates/central-postgres/src/accounts/).
The client wraps the same account key for the new password. The service
commits the changed credential and wrapper together and replaces the session.

## What runs on each side

- **On the device**, [central-crypto](../crates/central-crypto/src/) handles
  password proofs, keys and encrypted content. Baylee links this library,
  the protocol and the client library. Those three stand apart from the
  service executable and storage.
- **On the website**, [central-web-server](../crates/central-web-server/src/)
  serves the [pages](../crates/central-web/src/site/). Interactive components
  run in the browser as WebAssembly. A worker runs the
  [browser cryptography](accounts/browser-crypto.md).
- **At Central**, the [directory](gateways/gateway-registry.md) identifies
  gateways. The [Ranked service](gateways/ranked.md) assigns hosts, relays
  seat traffic and evaluates the results the hosts submit.
- **At a gateway**, a signed pass grants one purpose. A gateway can check
  a pass locally and fetch [revocations](gateways/gateway-registry.md#revocations).
  A game host computes the game state.

A [device challenge](../crates/central-identity/src/device.rs) goes to the
native listener. [The store](../crates/central-postgres/src/accounts/devices.rs)
checks the registered key under the account lock before creating a session.
For [Telegram notices](operations/telegram.md), event producers enqueue
jobs with the change. The [worker](../crates/central-service/src/telegram.rs)
uses [central-telegram](../crates/central-telegram/src/lib.rs) for outbound
requests outside the transaction.

## Where to make a change

[Account flows](accounts/README.md) connect each operation to its stored
data. [Website and tools](website/README.md) covers the pages and outbound
calls. For a database change read the [identifier and transaction rules](operations/postgresql.md)
and [migration runner](operations/migrations.md). Use [development mode](operations/dev-mode.md)
and the [review method](assurance/README.md) to check the change.
