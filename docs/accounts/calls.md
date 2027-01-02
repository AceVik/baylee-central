# Calls between two contacts

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** How Central helps two contacts' programs begin a call, and
carries it when they cannot reach each other. **For** developers of the account
service and the game client.

**In short.** The two programs send each other small sealed signals: it rings,
I take it, this is where you reach me, I hang up. Central checks who may signal
whom, hands the signals on and forgets them. The voices and pictures go from
one program to the other directly. Where that is impossible they pass through
[the relay](#the-relay), which cannot read them.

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
| `relay` | asks for this side's place at [the relay](#the-relay), for one call |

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

## The relay

On some networks two programs cannot reach each other. Then both send their
call's datagrams to Central, which passes them on. The call is encrypted
between the two programs (DTLS-SRTP), so the relay sees sealed datagrams,
their size and their time, and the addresses they come from.

It is not a general relay such as TURN. A place is for one side of one call
between two friends, it reaches nobody but the other side, and no client names
an address. Central has it only if the operator set it up
([the call relay](../operations.md#the-call-relay)).

### A place

`relay` names the conversation and the call, a UUIDv7 that both sides know
from their signals. Central asks the store the same questions as for a signal:
the session stands, its account is a person's and not suspended, the two are
friends, and neither has blocked the other. The answer's `place` is `null`
where there is no relay, and else holds

| field | meaning |
| --- | --- |
| `udp` | the relay's UDP addresses, one for each IP version it has |
| `socket` | the path of the same relay's WebSocket at Central's own address |
| `number` | this side's session number; it stands in every frame and is no secret |
| `secret` | 32 random bytes that prove this side's hellos; for nobody else, not even the friend |
| `join_seconds` | the place is given up unless the side joins within so many seconds |

To ask again for the same call gives a new place and ends the earlier one. A
client does so when its hellos stay unanswered for some time. An older
Central refuses the operation as one it does not know.

### The frames

A frame is one UDP datagram or one binary WebSocket message. All numbers are
big-endian. The first byte is above all that STUN, DTLS and RTP begin with, so
a client may use one UDP socket for the relay and for the direct way.

| frame | bytes |
| --- | --- |
| hello, to the relay | `c1`, number 8, counter 8, echo 8, 19 zeros, MAC 16: 60 in all |
| answer, to the client | `c2`, number 8, counter 8, echo 8, state 1, address 16, port 2, MAC 16: 60 in all |
| packet, both ways | `c3`, number 8, then at most 1,491 bytes of the call |

The MAC is the first 16 bytes of HMAC-SHA256 under the side's secret over all
that stands before it. The counter rises with every hello, and the answer
repeats it. The answer's address is the client's own as the relay sees it
(an IPv4 address in its IPv6 form, port 0 over the WebSocket), which tells a
client how it looks from outside. Bit 0 of the state says that the side has joined.

Joining takes two hellos. The first has no echo yet, and its answer says "once
more" and holds one. The second repeats it, and its answer says "joined". From
then on packets are taken from where that hello came from, and only from
there, and the other side's go there. An echo belongs to one address, and only
who reads what is sent there learns it. It holds for 30 to 60 seconds, and
each answer brings a newer one.

Packets are passed on unread. Only the number changes: each side gets
packets with its own number.

The client's half is `Side` in `crates/central-api/src/call/relay.rs`, which
Central's own half stands next to. A client says hello

- every 250 ms until it has joined,
- every 5 seconds from then on, which keeps the way through its router open,
- at once after an answer that says "once more", when its network changed, and
  when nothing came for a second.

A client that changed networks says hello from there and goes on. So does one
that changes from UDP to the WebSocket or back, and the two sides need not use
the same way.

### The WebSocket

`GET /v1/call/relay` on the native listener, without `Authorization`, cookies or
a query. Whoever said no hello that holds within three seconds is let go (1008).
It counts among its address's sockets and dials as
[every socket](../website/push-socket.md) does. It is closed
with 1000 when its side went elsewhere, was silent or is over, and with 1001
when Central stops. A message in pieces, a text or one that is too long
closes it.

TCP delays what it must send again, so a call is better on UDP. A reader that
is too slow loses the oldest packets. The other side does not notice, and
nothing that waited for more than 0.3 seconds is sent.

### Limits

| limit | value |
| --- | --- |
| calls through the relay at once | 50; a further one is refused as busy |
| calls one account has a place in | 2; a further one ends its oldest place |
| what one side sends | 750,000 bytes a second (6 Mbit/s), and 1,000,000 at once; what is more is dropped |
| longest frame | 1,500 bytes |
| a side without a valid hello | gets nothing more after 30 seconds, and loses its place after 60 |
| packets that wait for one WebSocket | 192, each for 0.3 seconds at most |
| requests for a place | among the 120 signals an account sends a minute |
| length of a call | unlimited |

### How it ends

A side's place ends when it has been silent for a minute, and when its session
does: at once when Central ends the session, and within about a minute when it
expired. With a new session the client asks for a new place, and the other side
keeps its own. Both places end at once when the friendship does, by a block or
otherwise, and when one of the accounts is deleted. A restart of Central ends
them all, and the clients ask anew.

If the store does not answer, calls that are there go on.

Nothing of a call is stored, logged or counted: not that it took place, not
between whom, and not from where.

### What it cannot be used for

- **Against somebody else.** Who has no secret gets no answer at all. An answer
  is never longer than the hello. Packets go only to an address that
  has echoed what was sent there, so nobody can aim a call at a stranger by
  forging an address.
- **To take a call over.** A copied hello moves nothing, also if it arrives
  before the real one: its sender cannot sign the echo for their own
  address. Who can hold back a side's packets can end its call, as on every way
  the call could take.
- **To listen or to speak.** Somebody on the way who also forges a side's
  address can add packets. The other program drops them, since they do not open.

### Measured

`cargo test --release -p central-http --lib call_relay::tests::load -- --ignored --nocapture`
measures the relay on the machine it runs on. On 2 January 2027, over the
loopback of a 12-core desktop computer that was busy with other work, both
sides of each call sent 625 datagrams of 1,200 bytes a second, as many as
the limit allows:

| calls | straight, half below / 99 of 100 below | through the relay | the thread's work for one datagram |
| --- | --- | --- | --- |
| 1 | 0.05 / 1.0 ms | 0.12 / 1.7 ms | 15.1 µs |
| 10 | 0.02 / 0.9 ms | 0.05 / 1.0 ms | 10.6 µs |
| 50 | 0.01 / 0.5 ms | 0.37 / 6.5 ms | 9.3 µs |

So one core passes on about 100,000 datagrams a second, and 50 full calls are
62,500. None was lost. Of the ten seconds with 50 calls the thread worked 5.8
and waited 2.3 for a core that other programs had, which is where most of
the 6.5 ms come from. While the same computer had ten times as many programs
ready as cores, 50 calls lost 5 of 100 datagrams and the others took 38 ms,
so the machine needs a core to spare. From UDP to a WebSocket, one call took
0.42 / 2.5 ms.

One system call takes one datagram. Taking several at once would need
`unsafe` code or another package, and there is no need for it at these numbers.

Code: `crates/central-api/src/call/relay.rs` (the frames, both halves),
`crates/central-identity/src/calls/relay.rs` (places and limits),
`calls/outbox.rs` beside it (what waits for a WebSocket) and
`crates/central-http/src/call_relay.rs` (the sockets).
