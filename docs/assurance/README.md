# How Central reviews changes

[Documentation](../README.md) › Assurance

**What this is.** The review method and its monthly record. **For** contributors
planning a change and readers checking its evidence.

**In short.** Write down who can do what, check the implementation against
that rule, then try to break the rule with synthetic data. Record what you
ran and what it showed. An engineering review does not authorize a release.

## Three-pass method for every security milestone

1. **Design.** List the assets, the callers and what each caller may do.
   Name the rule that must hold even when a request fails halfway through.
2. **Implementation.** Follow the request from the listener to the commit.
   Check denial by default, ownership, budgets, cancellation, dependencies
   and what appears in logs and errors.
3. **Adversarial validation.** Try the wrong caller, a repeat request and an
   interrupted operation. Exercise the real transport and inject failures.
   Correct the cause and rerun the affected checks.

For example, consider a reset. A code can authorize a new password. Can it
open the old account document? Check which device holds the key, then try
the same reset twice and try it for another account.

Security takes priority, followed by quality assurance, performance and
maintainability. The review target is [OWASP ASVS 5.0.0 Level 3](https://github.com/OWASP/ASVS/tree/v5.0.0).
Map applicable controls to evidence before release and record a reason for
each exclusion. This target implies no certification. Record independent
review separately. The [release gates](../history/implementation-plan.md) still apply.

## How to read the record

Each month starts with its earliest review. The last number in a file name
is the part within that month. Each part lists its reviews by title. For current
behaviour start with the [security model](../security/model.md). The records
also refer to the [Advent checks](../play/advent-assurance.md), [challenges](../play/challenge-assurance.md)
and [replicated matches](../gateways/ranked-replication-assurance.md).

## December 2026

- [The assistant and Ranked administration](2026-12-01.md)
- [Deck titles, match records and dependencies](2026-12-02.md)
- [Signed installers and card help](2026-12-03.md)
- [Gateway consent, device sign-in, Telegram, the update rehearsal and player profiles](2026-12-04.md)

## November 2026

- [Dependencies and the website home page](2026-11-01.md)
- [Connection limits, error handling and gateway statistics](2026-11-02.md)
- [Registration and the website figures](2026-11-03.md)
- [Password attempts and registration proofs](2026-11-04.md)
- [Gateway counts and session budgets](2026-11-05.md)
- [Session checks and review decisions](2026-11-06.md)
- [Website origins and password changes](2026-11-07.md)
- [Seven checks across sessions, reports, chat and deployment](2026-11-08.md)
- [Reset mail and login notifications](2026-11-09.md)
- [Reset codes, recovery codes and registration](2026-11-10.md)
- [Mail links and account administration](2026-11-11.md)
- [Report moderation and administration modules](2026-11-12.md)
- [Session tokens and the account overview](2026-11-13.md)
- [Donations and the native push socket](2026-11-14.md)
- [Presence and profile-guided builds](2026-11-15.md)
- [Dependency review](2026-11-16.md)

## October 2026

- [Foundations and key recovery](2026-10-01.md)
- [Registration, browser sign-in and migrated accounts](2026-10-02.md)
- [Public handles and login resets](2026-10-03.md)
- [Export, deletion and browser controls](2026-10-04.md)
- [Reports and feedback administration](2026-10-05.md)
