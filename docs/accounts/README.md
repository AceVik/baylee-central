# Accounts

[Documentation](../README.md)

**What this is.** How a person signs in, keeps data and leaves. **For** website and native client developers.

**In short.** Start with the sign-in flow for your client. The account key and the session do different jobs.

## Sign in

- [Creating an account and signing in](web-accounts.md) — From registration to the first successful login.
- [Browser requests and sessions](browser.md) — The website uses its own listener. The browser sends the cookies and the service checks the session behind them.
- [Native sign-in and migration](native-login.md) — The installed client proves the password to Central, opens its account document and asks for a separate pass for each gateway.
- [Device sign-in](device-sign-in.md) — A registered installation signs a challenge. Its session has no password proof.
- [Signing in from the website](pairing.md) — A person can approve another sign-in without giving the other program a website cookie.
- [Signing in from Baylee’s own page](page-sign-in.md) — The website approves the request. The game page gets its own session.
- [Keys in the browser](browser-crypto.md) — A worker runs the cryptography for registration, sign-in and chat.

## Keep or recover access

- [Registration checks](registration-abuse.md) — The browser solves a challenge before the service reserves an account.
- [Sign-in attempts and request limits](sign-in-limits.md) — Central counts sign-in attempts separately from requests under a session.
- [Resetting a login](account-reset.md) — A code from an administrator or a confirmed mailbox authorizes a new password. To keep encrypted data you also need the old master key, for example through a recovery code.
- [Adding an email address](email.md) — Email is optional. A confirmed address can receive a reset code and notices of account changes.
- [Mail delivery and client behaviour](mail-delivery.md) — How the mailer handles a delivery and how a client asks for another message.

## Manage the account

- [About you](about-you.md) — Optional answers, registration details and active days.
- [Terms and acceptance](terms.md) — Central records acceptance by document and version. A gateway publishes its own terms. The privacy notice is information.
- [Encrypted account storage](private-objects.md) — The client encrypts each revision before sending it. A restore starts with the account manifest.
- [Contacts and public tags](central-social.md) — A handle identifies the person you mean. Central checks the tag again when it changes a relationship.
- [Private chat files](chat-media.md) — Upload, download, expiry, withdrawal and reporting.
- [Calls between two contacts](calls.md) — Who may signal whom, what is kept of it, and the relay for calls that find no direct way.
- [Account chat and groups](central-chat.md) — Central checks the sender and recipients. The devices encrypt and read the message.
- [Profile pictures](profile-pictures.md) — A separate worker turns uploaded pixels into the images Central serves.
- [Exporting and deleting an account](account-deletion.md) — Export reads the signed-in person’s records. Deletion requires a fresh password proof.
