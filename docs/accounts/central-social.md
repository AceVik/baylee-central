# Contacts and public tags

[Documentation](../README.md) › [Accounts](README.md)

**What this is.** A reference for contacts and public tags. **For** client developers.

**In short.** A handle identifies the person you mean. Central checks the tag again when it changes a relationship.

## Design invariants

Central owns account relationships independently of gameplay gateways. The browser
uses its existing same-origin HttpOnly session; the native SDK uses its existing
native bearer. Neither credential is forwarded to a gateway. Both surfaces address
the same account graph through `Social` operations. Exact public tags resolve public
display names only; login names, account UUIDs and credentials are never returned.

Contact changes lock the affected account rows in ascending UUID order, then
revalidate the addressed tag and session under that lock. Group actions and
direct messages use the same check, so a change during lock acquisition
rejects the stale write. A canonical pair stores one request or
friendship. Crossed requests accept once; accepting one's own request is rejected.
Blocks remove pending/accepted relationships atomically, and only their owner can
remove them. Unblocking never resurrects an old relationship. Account deletion
cascades through graph and budget rows.

Contacts can be read before chat device registration and after a rejected
device signature. An administrator changing a tag before chat enrollment
preserves these UUID relationships. After commit, both sides of any pending
requests and group members who can see the changed tag can refresh their
snapshots. This sends no chat message or presence data to pending contacts.

Limits: 300 friends, 50 outgoing requests, 300 incoming requests, 1,000 owned blocks.
New requests consume an account budget of 60 per hour; exact lookups 120 per hour.
Budgets survive process restarts and use one fixed row per account. Repeated completed
transitions do not consume capacity. Snapshots are bounded and sorted by public tag.

Migration 000019 and `ops/grants.sql` provision the graph with the runtime's exact
privileges. Browser and native transports keep
their existing origin, body, connection and session boundaries.

## Validation

The real PostgreSQL fixture covers caller isolation, crossed concurrent requests,
block/request races, own-request refusal, independent blocks, browser/native session
separation, shared account state, revocation and request-churn budgets.
`tests/support/accounts/social/tags.rs` exercises pre-enrollment retagging,
notification scope, a stale device signature and a pending acceptance that
waits on the account lock while a tag changes.

See [account chat](central-chat.md) for the formats the two clients share.
