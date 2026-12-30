# What Central does when you play

[Documentation](README.md) › Overview

**What this is.** A map of the programs that talk to Baylee Central.
**For** anyone following a sign-in or a game for the first time.

**In short.** Central keeps your account across gateways. A gateway is the
server you choose to play on. Its game host runs the game. You can play
offline without calling Central.

```mermaid
flowchart TD
    Web(Website in your browser) -->|Account cookie| C(Baylee Central)
    App(Installed client) -->|Password proof or device signature| C
    App -->|Pass for the lobby| G(Gateway)
    G -->|Heartbeat and results| C
    C -->|Ranked relay| G
    C -->|Accounts and ratings| DB[(PostgreSQL)]
    C -->|Optional notices| T(Telegram Bot API)
```

Arrows start at the program that opens the connection. The client calls
Central to sign in and the gateway to enter the lobby. A gateway can also
call Central itself. An administrator can opt in to [Telegram notices](operations/telegram.md).
Central contacts Telegram to collect linking requests and send selected events.

## One account, two trips

1. **Enter a lobby.** The client proves your password to Central or
   signs a challenge with a [registered device key](accounts/device-sign-in.md).
   It asks for a signed pass for the gateway you chose. The gateway checks
   that pass with Central’s public key. Your Central session stays with you.
2. **Play Ranked.** Central pairs players and assigns hosts. Each host
   sees a different name for your seat in that match. For the native
   Ranked relay, your client gives Central a one-use ticket. Central
   connects to the leading host and passes the game traffic along.
   The hosts report what happened. Central records the result and ratings.

The [glossary](glossary.md) explains the passes. Follow [a gateway sign-in](gateways/gateway-registry.md#session-tokens)
or [a ranked match](gateways/ranked.md) for the full exchange.

<details>
<summary>Where to check this</summary>

- [Listeners](../crates/central-service/src/listeners.rs) and [browser cookies](../crates/central-http/src/browser.rs) separate the website from native sign-in.
- [Token issuance](../crates/central-identity/src/tokens.rs) and [token purposes](../crates/central-crypto/src/jwt/claims.rs) distinguish a session from admission.
- [Seat aliases and roles](../crates/central-api/src/ranked/replica.rs), [the relay](../crates/central-http/src/ranked_socket.rs) and [host votes](../crates/central-postgres/src/accounts/ranked/replication/evidence.rs) define the Ranked path.

</details>
