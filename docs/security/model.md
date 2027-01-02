# Who can read or change what?

[Documentation](../README.md) › [Security](README.md)

**What this is.** The trust boundaries of a Central account.
**For** readers checking a feature or a claim about privacy.

**In short.** A sign-in starts a session. Each service accepts a
credential for its own job. For encrypted content, a device also needs the
key that opens the content.

## Follow one deck

1. **Save a backup.** Your device encrypts the deck. Central stores the
   encrypted object and can see its owner, size and revision. The device
   binds the account, object and revision to the ciphertext.
2. **Sign in elsewhere.** The new device proves it knows the password
   using OPAQUE. It derives a key to open the wrapped master key, then
   reads the account manifest and the objects it names.
3. **Play the deck.** The host needs the cards to run the game. In a
   replicated Ranked match both approved hosts need the opening and the
   decisions to replay it. An alias identifies a seat on each host.

See [private objects](../accounts/private-objects.md),
[passwords and keys](crypto-protocol.md) and [Ranked](../gateways/ranked.md).

## What a device trusts

The website loads its code from the website operator. The installed client
uses signed updates. Both rely on the device to protect the unlocked key.
In chat, Central supplies the first public key for a contact and records
group membership. The devices use those keys to prepare deliveries.
For [private chat files](../accounts/chat-media.md), devices also hold the
file key. Central checks the caller’s relationship to the sender and a
separate access secret. A reporter may disclose an opened copy.
A [relayed call](../accounts/calls.md#the-relay) is sealed between the two
devices. Central passes it on and sees addresses, sizes and times.
See [chat identities and messages](../accounts/central-chat.md) and
[the browser worker](../accounts/browser-crypto.md).

## Roles, trust boundaries and assets

**Player and operating system.** The installed client can register a
[device key](../accounts/device-sign-in.md) after recent password proof.
The operating system protects the device secret. Central verifies a
signature and keeps the public key and a sealed random half. Opening
the local record needs both the secret and that half. A device session
has player rights even on an administrator’s account. Proving the
password replaces the bearer before privileged actions.

**Gateway and website.** The gateway requests access. The website binds
[consent](../accounts/pairing.md#which-request-the-gateway-consent-page-accepts)
to the navigation and rechecks the displayed request. The gateway needs
its own credential and the verifier to redeem the code. Keep the website
cookie and the account key on the user’s side of this boundary.

**Administrator and Telegram.** An administrator uses the website to
select their own [notices](../operations/telegram.md#events-and-boundaries). Protect
the bot token, one-use code and link between account and chat. Telegram
and the chosen readers receive selected metadata, which can include a
display name. Chat bodies and report text stay out of these notices.
The operator manages the installer’s failure channel separately.

**Operator and updater.** The [signed updater](../operations.md#updates-from-signed-packages)
uses a private database copy with fresh logins in a separate network.
Treat the archive and scratch database as private account data. Discard
both before the live step. The rollback dump has a separate lifetime.

## Check the boundary that matters

| Question | What decides it |
| --- | --- |
| Can a password reset recover a backup? | A reset code authorizes a new password. A recovery code or a device that still holds the account key can preserve access to the old data. [Reset](../accounts/account-reset.md) |
| What does Central see in chat? | Devices encrypt the message. Central checks membership and delivery, so it sees contacts, recipients and timing. [Chat](../accounts/central-chat.md) |
| Can a gateway act for my account? | It receives a signed pass for one audience and purpose. Its own credentials cover operations such as a heartbeat. [Token kinds](../glossary.md) |
| Who can change a role? | Central checks the authority for the particular change. A gateway role applies at that gateway. [Administration](../administration.md) |

The [threat model](threat-model.md) pairs each requirement with a way to
test it. The [website claim ledger](security-page.md) connects the public
explanation to the implementation.
