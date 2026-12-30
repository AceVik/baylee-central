# Mail delivery and client behaviour

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** A reference for mail delivery and client behaviour. **For** account developers.

**In short.** How the mailer handles a delivery and how a client asks for another message.

## As built

- **Mail first.** `set` and `resend` hand the mail to the mailer before the
  store keeps anything. Everything the store would refuse is checked before
  the mail goes out, and the store, which decides, is asked again
  afterwards. A mail the mailer did not take leaves nothing behind.
- **An attempt counts.** The account's 5 an hour and 10 a day count the
  mails Central hands over, also those the mailer refuses.
- **Whose reset code.** A mailed code's digest is stored a second time,
  beside the address it went to. A code whose digest is not there is an
  administrator's. The accounts table and the statements of the previous
  binary are as they were.
- **A changed address ends a mailed code.** Confirming another address and
  removing the address end a reset code that was mailed to the old one. An
  administrator's code stays.
- **One worker.** The reset codes and the notices are mailed by one worker,
  one piece at a time. On a stop it finishes the piece in hand: a code that
  was made is mailed or taken back. What still waits is dropped.
- **Notices are tried once.** A notice the mailer does not take, or one
  that finds the queue full, is not sent. The change it tells of is done.
  The same notice to the same address of an account waits once.
- **Logs.** The service logs one line when a mail was not handed over:
  no address, no name, not which mail. `Mail`, `Token`, `Client` and the
  store's types print nothing of what they hold.

## Which address receives a message?

A confirmed mailbox is an optional way to reset the login. A reset code
authorizes a new password. To keep encrypted data the device also needs
the old key. See [reset choices](account-reset.md#what-a-reset-changes).

- A new mailed code replaces the previous mailed code. The service
  counts mails handed to the mailer. See [delivery limits](email.md#the-numbers).
- Adding an address needs a password sign-in within five minutes and a
  confirmation code. Reading, withdrawing and removing an address are
  possible before accepting new terms. A [device session](device-sign-in.md)
  can read it. Withdrawal and removal require a password proof of any age.
- A login notice uses the address held at the time of the change. It
  omits the account name. An administrator who needs a reset must leave
  the role first.

## Where a client starts

The website has an [address form](../../crates/central-web/src/islands/email.rs)
and a [reset page](../../crates/central-web/src/islands/reset.rs).
In the [client library](../../crates/central-client/src/email.rs), `email`
uses a session. `reset_mail` takes a sign-in name and a language.
