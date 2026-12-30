# Early integration handoff

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## Integration on 19 October 2026

[Baylee PR #390](https://github.com/AceVik/baylee/pull/390) paired the
client with Central for native sign-in, migration from the old gateway,
gateway administration, sessions and chat restoration.

The handoff separated local fixtures from service configuration and
required a staging restore before migration. The [runbook](../operations.md)
covers the launcher. See [native sign-in](../accounts/native-login.md),
[PostgreSQL](../operations/postgresql.md), [gateway registration](../gateways/gateway-registry.md)
and [private storage](../accounts/private-objects.md) for the corresponding
interfaces. The initial workflow covered an encrypted snapshot and
a separate enrollment step. The [website account flow](../accounts/web-accounts.md)
uses the browser listener.

## Historical planning context

Baylee’s `baylee:docs/account-e2e-sync.md` and `baylee:docs/password-vault.md`
recorded the original local vault. The account design moved personal
storage to Central.

Important source areas to inspect again before edits:

- `crates/baylee-client/src/lobby/http.rs`: legacy password transport.
- `crates/baylee-gateway/src/routes/signin.rs` and moderation/password handlers.
- `crates/baylee-gateway/src/admin.rs`: loopback administration trust boundary.
- `crates/baylee-db/src/entity/`: existing persistent account/deck schema.
- Baylee dev-control skill for isolated client testing and owned-process cleanup.

The repository was initially private; the owner subsequently authorized public
source on 2026-10-19. Other accepted decisions remain: central personal storage and website,
gateway-scoped administrators, optional recovery code, real-account migration,
one final bounded legacy HTTPS password login, separate training copies, discoverable
privacy settings, persistent opt-out, unchecked one-game contribution action that
never re-enables global sharing. Default-on human training remains conditional
on reviewed anonymity/legal basis; until then it is disabled.

Binding new rule: security > QA > performance > clean code; no first-party unsafe
or assembly. Do not copy the sibling engine's contrary optimization rule.
