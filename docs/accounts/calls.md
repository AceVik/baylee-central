# Calls between two contacts

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** How Central helps two contacts' programs begin a call.
**For** developers of the account service and the game client.

**In short.** The two programs send each other small sealed signals: it rings,
I take it, this is where you reach me, I hang up. Central checks who may signal
whom, hands the signals on and forgets them. The voices and pictures of a call
do not pass through these requests.

## A signal

A signal has the same form as a private message
([Private chat](central-chat.md)): one signed header, one ciphertext, and a
key for each device that may open it. Its header's kind is `call`, so a signal
is never taken for a message, nor a message for a signal. Central cannot read
it. What stands in it is the two programs' own affair
(`baylee:crates/baylee-call/src/ring.rs`).

`Request::Call` (`crates/central-api/src/call.rs`), on the native listener
only:

| operation | what it does |
| --- | --- |
| `send` | hands one signal to some or all devices of one friend |
| `take` | reads what waits for one device of the own account, after the number of the last signal it has |

Central hands a signal on only if all of this holds, asked of the store for
every signal:

- the session stands, and its account is a person's and not suspended;
- the two accounts are friends, and neither has blocked the other;
- the signature is that of a current device of the sender, and its clock is at
  most ten minutes off;
- every key is for a current device of the friend. Unlike a message, a signal
  may name only some of them, because most of a call concerns one device.

The sender hears only that the signal was taken. Whether the friend is there,
only the friend's own program says, if it wants to.

## How it arrives

The friend's [live connection](../website/push-socket.md) says
`{"event":"call"}`, and the client then takes what waits. An answer that got
lost is asked for again with the same number, so no signal is missed while the
connection changes.

## What is kept

Nothing is stored or logged. A signal waits in memory until its device says
that it has it, for 45 seconds at most. A restart of Central loses the signals
on their way; the two programs send theirs again or give the call up. When a
friendship ends, by a block or otherwise, what waits between the two is dropped.

| limit | value |
| --- | --- |
| a signal waits | 45 seconds |
| signals for one device | 32, of which one sender's take half; that sender's oldest gives way |
| signals for everybody | 4,096; whoever has the most waiting loses their oldest |
| signals an account sends | 120 a minute |

Code: `crates/central-identity/src/calls.rs` (what waits) and
`crates/central-postgres/src/accounts/social/chat/signal.rs` (who may).
