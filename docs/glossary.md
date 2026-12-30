# Who is calling, and what do they show?

[Documentation](README.md) › Glossary

**What this is.** The roles and credentials used by Central.
**For** anyone reading a request, a log entry or the protocol.

**In short.** Ask who issued a credential, who receives it and what it
permits. A player entering a gateway and the gateway calling Central
travel in opposite directions. They use different tokens.

## People and programs

| Term | Meaning |
| --- | --- |
| **Account** | A Central identity. A private login name signs it in. A display name and tag form its public handle. |
| **Session** | Central’s record of a sign-in. The installed client, account website and Baylee game page have separate kinds of session. |
| **Gateway** | A server where players meet and start games. A directory listing and permission to host Ranked are separate decisions. |
| **Gateway owner** | The account responsible for a registered gateway. It manages that gateway’s credentials and administrators. |
| **Gateway administrator** | Someone allowed to manage one gateway. A particular action may need its own signed pass. |
| **Central administrator** | An account with a service role checked by Central. See [administration](administration.md). |
| **Sign-in device** | One registered client installation for one account. Its signing key is separate from a chat device’s keys. [Device sign-in](accounts/device-sign-in.md) |
| **Telegram destination** | A direct chat or private channel linked to one Central administrator. Each destination has its own event switches. [Notices](operations/telegram.md) |
| **Bridge** | The official gateway’s connection to Central under a dedicated credential. It can submit official results for activities such as [challenges](play/challenges.md). |
| **Runner** | A program that plays for one or more specified AI accounts. A runner can also take over an assigned model seat under a separate grant. |

## In a Ranked match

A **host** runs a copy of the game. A **seat** is one player’s place in it.

| Term | Meaning |
| --- | --- |
| **Primary** or **leader** | The host serving the players now. The relay connects to this host. |
| **Standby** | A second host that independently works out the game and can take the lead. |
| **Vote** | A host’s statement about the result of one exact input. Central compares votes in a replicated match. |
| **Generation** | A particular assignment of authority. A change of leader requires fresh evidence for that generation. |
| **Fence** | The match and generation attached to an operation so it applies to the intended assignment. |
| **Seat alias** | A substitute for the player’s identity specific to the match and host. The same seat has a different alias at the other host. |
| **Origin alias** | Another accepted address for a gateway. It names a server, whereas a seat alias names a participant. |

See [Ranked](gateways/ranked.md) and the [host and seat types](../crates/central-api/src/ranked/replica.rs).

## Three signed token kinds

The **audience** is the intended receiver. A **bearer** credential works
by possession. A signature lets the receiver check who issued it and what
it says. Keep the token itself private.

| Kind in the signed header | Receiver and purpose |
| --- | --- |
| `baylee-central+jwt` | The client presents this token to Central. Central also checks the session behind it. |
| `baylee-gateway+jwt` | One gateway checks the signature, audience and purpose. |
| `baylee-revocation+jwt` | Central tells a gateway which sessions have ended. The gateway uses this to stop accepting their passes. |

The five **purposes** of a gateway pass are `admit` for play, `admin` for
administration, `ranked_seat` for a match, `admin_act` for one game action
and `admin_order` for one order. The last two grant no session.
See [kinds](../crates/central-crypto/src/jwt.rs),
[purposes](../crates/central-crypto/src/jwt/claims.rs) and
[revocations](gateways/gateway-registry.md#revocations).

## Other credentials

| What travels | What it opens |
| --- | --- |
| [Access and refresh cookies](accounts/browser.md#session-cookies) | The first authenticates website calls. The second can be exchanged once for a fresh pair. |
| [Device signature](security/crypto-protocol.md#a-devices-key) | A single challenge response for a native player session. Central’s **half** is a random value the client also needs to open the local account key. |
| [Telegram linking code](operations/telegram.md#setup) | A one-use code connects one administrator’s chat or channel. The **bot token** authenticates the service to Telegram. |
| [Page bearer](accounts/page-sign-in.md) | Baylee’s game page calls the page listener with its own session. |
| [Gateway credentials](gateways/gateway-registry.md) | A registered gateway uses separate sign-in and heartbeat credentials. A named link token (`bgt_`) carries selected sign-in, listing or Ranked scopes. |
| [Play code](accounts/pairing.md#signing-in-at-a-gateway-from-the-browser) | After browser approval the chosen gateway redeems a code for a play session. |
| [Socket ticket](accounts/page-sign-in.md) | A game page exchanges a ticket to open its push connection. A Ranked relay ticket also binds a seat. The [native push socket](website/push-socket.md) uses the session bearer. |
| [Runner token](play/ai-players.md) (`bat_`) | A runner exchanges it for a session of a listed AI account. |
| [Report token](operations/report-tokens.md) (`brt_`) | A tool can file, read, triage or purge reports according to its rights. |
| [Tower grant](play/tower-access.md) | The configured Tower service checks the player’s identity with Central. |
| [Account tool grant](website/mcp.md#private-account-access) | An approved tool can make scoped reads for the account. |

A [reset code](accounts/account-reset.md) allows a new password. A
[recovery code](security/crypto-protocol.md#recovery-code) opens a copy of
the account key on the device. Keep both private.
