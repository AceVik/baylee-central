# Registration checks

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** A reference for registration checks. **For** account developers.

**In short.** The browser solves a challenge before the service reserves an account.

## Hardened

Before creating an account the service checks a short-lived proof of work.
The browser completes it in a worker. Central sets the cost when issuing
the challenge and consumes the challenge on submission. An [active invite](browser.md#registration-requests) can authorize a
registration while public sign-up is closed. Request budgets still apply.

### A request that looks automated

Central never refuses a request for how it looks: no person is ever locked
out (the owner's rule for the Impressum, 13.10.2026). It asks for more work,
up to four bits (16 times), counted as the Impressum's service counts:

| What Central sees | Bits |
| --- | --- |
| No `Accept-Language`, which every browser sends | 1 |
| No `Sec-Fetch-Site`, which every current browser sends (one that is not `same-origin` was refused already) | 1 |
| No `User-Agent`, or one that names a tool, a crawler or a headless browser | 2 |
| The page reports `navigator.webdriver`: a program drives the browser | 2 |
| The page reports no `navigator.languages` | 1 |
| More than 5, 10, 15 challenges from the address this hour (its budget ends at 20) | 1, 2, 3 |
| More than 20, 60, 200 challenges this hour from the block around it (an IPv6 /48, an IPv4 /24); the larger of the two counts | 1, 2, 3 |

A person's browser scores nothing. The browser listener reads the headers
and hands the identity service plain facts (`central_identity::Seen`: two
yes/no, one of three for the user agent, a number from 0 to 3), never a
header's text and never the address; of them only the challenge's
difficulty is kept, until the challenge ends. Nothing is logged. The
counts are the ones the budgets keep already, in memory for an hour, and
one more table for the blocks with the same bound of 4,096.

The page's report comes with a new request, `RegisterChallengeFor {
signals }` (bit 1 `webdriver`, bit 2 no languages, as the Impressum's page
sends them; other bits are ignored, so a later page may say more). Its
answer is the challenge as before. `RegisterChallenge` is unchanged on the
wire and is weighed by the same headers and counts, so asking the old way
saves nothing. Both spend the one budget of 20 an hour. A page that meets a
Central from before this asks the old way.

These signs cost a careless robot time and a careful one nothing: the
headers and the report are whatever the sender says. The counts are not.

Checked against a real Central behind the proxy's stand-in (11.11.2026,
`crates/central-web/browser/e2e-real`): Chromium's own requests score nothing, and Chromium driven
by a test tool reports `webdriver` and is asked for 18 bits, so the
project's browser tests pay four times the base and no more.

### A flood

One bit for each doubling of the last hour's registrations: from 60, 120,
240, 480, 960 and 1,920 an hour, six bits at most (it was three). The hour
takes it back as before.

## A proof that costs memory

### The function

One Rust function, `central_crypto::proof`, compiled natively into Central
and to WebAssembly into the page's crypto Worker (`central-web-crypto`:
`work_start`, `Work.search`). Nothing in JavaScript computes it. For a part
`p` and a counter `c` it is Argon2id (RFC 9106, version 0x13, one lane, 32
bytes of output) through the safe interface of the `argon2` release that
stretches the passwords here already, with nothing built around it:

- salt: the label `baylee-central/registration-proof/argon2id/v1`;
- password: the nonce's 64 hexadecimal digits as Central sent them, the
  part's index (one byte) and the counter (eight bytes, big-endian), 73
  bytes;
- memory and passes: the challenge's.

A counter solves its part when the output begins with `difficulty` zero
bits. The page finds the smallest; Central takes any that holds. The
[crypto protocol](../security/crypto-protocol.md) §"Registration's proof of work" has
the owner's acceptance, why this is the vetted primitive and nothing of our
own, and the pinned vector that holds the two builds together: one nonce,
price and set of counters is checked natively, through the function the
Worker calls, and in Chromium with the committed module
(`crates/central-web/browser/e2e-site/account.spec.ts`), and OpenSSL's Argon2id gives the vector's
bytes too.

### The numbers in force

| | |
| --- | --- |
| Memory for one evaluation | 16 MiB (16,384 KiB) |
| Passes | 1 |
| Parts | 8 |
| Difficulty while registrations are few | 4 bits a part: 128 evaluations on average |
| Difficulty at the most (flood and look together, six bits, as before) | 10 bits a part: 8,192 evaluations on average |
| Lifetime | 5 minutes up to 8 bits, 10 minutes at 9, 20 minutes at 10 |
| Soonest | 3 seconds after the challenge |
| Table | 50,000 challenges |

Central sets the price. Memory, passes, parts and difficulty are kept with
the nonce and are the only ones a solution is checked against. They travel
in the answer; `Register` carries nonce and counters only, as before. The
page refuses a price above compile-time ceilings before it works on it
(`central_api::register`): each field (8 KiB to 64 MiB, 4 passes, 16 parts,
16 bits) and the whole, `WORK_MAX_COST`, which is memory × passes × parts ×
2^difficulty at exactly the most Central asks. So the page never works on
what it could not hand in or what a phone could not hold. Asserts at
compile time hold Central's constants to that ceiling, the field ceilings
of `central-api` and `central-crypto` equal, and the table and the
lifetimes to the shared budget as before.

Why these:

- **16 MiB.** A Worker of the page takes 64 MiB for the password right
  afterwards, on every device that can register at all, so a quarter of
  that is known to fit. The proof runs in a Worker of its own that is
  ended before the password's is started: a Worker's WebAssembly memory
  does not shrink, and one Worker for both would have held about 80 MiB.
  So the page never holds more than it did before this change. Central
  holds four checks at once at the most:
  64 MiB. More would cost Central more for each check and make the page's
  steps coarser; less buys less against hardware that runs many
  evaluations side by side.
- **One pass.** A second doubles everyone's time, Central's too, and
  changes nothing about who is faster.
- **Eight parts.** The time to solve is the sum of eight chances and
  spreads far less than one chance would, and Central is done with a wrong
  answer after one evaluation.
- **Four bits** cost the laptop below about a second, what sixteen bits of
  SHA-256 cost it. **Ten bits** cost it about a minute, what 22 bits of
  SHA-256 cost it.

The numbers are a price and protect no password, so what RFC 9106
recommends for passwords is not their measure.

### On the wire

The [registration requests](browser.md#registration-requests) include a
separate challenge for a friend invite. Both forms use `RegisterWork`.
The older `RegisterChallenge` gets `RegistrationClosed` on this listener.
The compatibility tests in `crates/central-client/tests/support/registration.rs`
check that a solution to the older SHA-256 puzzle cannot reserve a name.

### What Central does with `Register`

1. The listener, as before: the address's budget (5 an hour, 10 a day) and
   the budgets all callers share.
2. A worker of the service's four, the ones sign-in uses. Without one the
   answer is `Busy` and the challenge stays in the table: the solution is
   not lost, and the page sends it once more a second and a half later.
3. The challenge leaves the table under the table's lock, one use. An
   unknown, expired or too early one is refused here, before anything is
   computed.
4. The counters are checked off the executor (`spawn_blocking`), part by
   part, ending at the first that does not hold. Then the name.

The order is one function without the store (`challenge::prove`), so a unit
test shows it: with every worker taken the answer is `Busy`, and the same
solution is taken afterwards.

**What this bounds.** At once: four checks, 64 MiB. One address: five
checks an hour and ten a day, one evaluation for a wrong answer and eight
for a right one, so 80 evaluations a day at the most, about half a second of
one core of the laptop below; and each right answer cost its sender 128 to
8,192 evaluations. Everybody together: the 32 requests a second that all
callers without a session share and, since 12.11.2026, the 8 kept beside
them for addresses that asked little. Were every one of the 40 a wrong
answer to a living challenge, that is 40 evaluations a second, a quarter
of one core of that laptop (it was 32 and a fifth before that date); and
each needs a challenge of its own (20 an hour per
address) and a unit of its address's five an hour. Central computes only
for an answer that names a living challenge after its three seconds.

### Measured (11.11.2026, Apple M1 Max)

One evaluation at 16 MiB and one pass:

| Where | One evaluation |
| --- | --- |
| Native: the Rust crate as Central runs it, release build, one core | 6.0 ms (median of 400; 5.6 the least, 6.1 the mean) |
| The page: the committed WebAssembly module in its Worker, Chromium | 7.9 ms (median of 9 runs of 40 evaluations; the runs 7.8 to 8.1) |
| The same Worker with a quarter of the processor's time | 34 ms (5 runs of 24; 32 to 35) |
| OpenSSL 4.1.0's Argon2id (portable C), native | 7.9 ms (200 in 1.58 s) |

**The page is 1.3 times as slow as native code on the same core. For
SHA-256 it was thirteen times.** That ratio is the point of the change.
The two stay as close at other sizes (native and page, in ms: 8 MiB 2.8 and 3.9, 19 MiB 7.2 and 9.5, 32 MiB 12.9 and 16.7, 64 MiB 27.6 and 35.4). Central's whole check, with taking and giving back its 16 MiB:
48 ms for a right answer (eight evaluations), 6.3 ms for a wrong one, 0.3 ms of it the memory (medians of 40).

A whole challenge in the Worker, as the page solves it (each part in turns
of eight counters):

| Bits a part | Evaluations expected | Evaluations taken: mean (least to most) | Seconds: median (least to most) | Runs |
| --- | --- | --- | --- | --- |
| 4 | 128 | 122 (59 to 230) | 0.88 (0.48 to 1.84) | 25 |
| 6 | 512 | 531 (301 to 919) | 4.11 (2.42 to 7.38) | 9 |
| 8 | 2,048 | 2,095 (1,437 to 2,692) | 16.95 (11.70 to 21.86) | 5 |
| 10 | 8,192 | 6,766 (1,664 to 10,970) | 45.42 (13.65 to 91.06) | 5 |
| 4, with a quarter of the time | 128 | 130 (62 to 198) | 4.66 (2.22 to 6.65) | 9 |
| 10, with a quarter of the time | 8,192 | 8,770 (3,868 to 11,499) | 373.88 (132.54 to 388.30) | 3 |

Through the page itself (the form, the page's code, the Worker; a stand-in
for Central at Central's price), from the challenge's arrival to the
`Register` that carries its solution, which is never sooner than three
seconds:

| Bits a part | Seconds: median (least to most) | Runs |
| --- | --- | --- |
| 4 | 3.21 (all three: the three seconds) | 3 |
| 6 | 5.66 (3.46 to 6.52) | 5 |
| 8 | 11.33 (9.93 to 22.39) | 3 |
| 10 | 60.91 and 73.32 | 2 |
| 4, with a quarter of the time | 4.40 (3.22 to 4.65) | 3 |
| 10, with a quarter of the time | 466.96 | 1 |

The spread is the puzzle's own: eight parts, each found by chance, so the
evaluations taken scatter around their mean by about a third of it (one
over the root of eight), and one challenge in a thousand takes more than
two and a half times the mean. The runs above fit that but for one: a ten-bit challenge solved in 1,664 evaluations, a fifth of the mean, which this reckoning expects once in about 3,400 challenges. So the module and the native function were set side by side past the output's first byte: at ten bits and 64 KiB, for 24 fixed nonces, the module in Chromium and the native build found the same 192 counters, and 120 native challenges at ten bits took 8,045 evaluations on average (2,299 to 18,948). It was luck. A ten-bit challenge lives twenty
minutes, eighteen times what the laptop needs on average; the runs with a quarter of the time used between a ninth and two fifths of it.

**How the quarter was made, and where this leaves the brief.** The brief
was Chromium's own throttle (`Emulation.setCPUThrottlingRate`, rate 4) as
the stand-in for a mid-range phone. It does not reach a Worker: sent to the
page it left the Worker's evaluation as it was (a factor of 1.04,
measured), and a Worker's own session refuses it ("Operation is only
supported for pages, not workers"). So the browser's renderer was stopped
and continued in turns from outside (20 ms running, 60 ms stopped), which
is what that throttle does to a thread; one evaluation then took 4.16
times as long. It stands for a slower processor and not for a phone, whose
memory is slower too. No phone was measured.

### Tests ask little

`IdentityService::with_registration_challenge(base, memory, minimum)` only
lowers: each value is capped at Central's own, and neither a setting nor a
request reaches it (the launch never calls it; `the_knob_only_lowers`). The
PostgreSQL fixture runs at one bit and 64 KiB, the unit tests at 64 KiB;
the site's suite checks the pinned vector at 64 KiB in the real module and
plays Central for the rest. `crates/central-web/browser/e2e-real` meets the real service at the
real price: against a throwaway Central of this tree (release build,
11.11.2026) Chromium under Playwright was asked 6 bits, two over the base
for the `navigator.webdriver` it reports, at 16 MiB, one pass and eight
parts, with five minutes to live. Six timed registrations in three runs,
each run a fresh Central: the solution was handed in 3.2 seconds after the
challenge four times (the three seconds' floor) and after 4.4 and 6.4
seconds (six bits take four seconds on average); Central answered
`Register` in 67 to 95 ms, its eight evaluations and the store's work
together; the recovery code was on the page 3.9 to 6.9 seconds after the
click. `site-chat.spec.ts` passed in each run with two more registrations
(29 seconds). So the project's driven registrations pay four times the
base, as before, and do not crawl. The first run was before the proof got
a Worker of its own, the other two after.

## Related pages

- [Registration · earlier designs](../history/registration.md)
