# Security

[Documentation](../README.md)

**What this is.** How to trace a public claim to a requirement and a test. **For** security readers and contributors.

**In short.** Read the model first. The protocol explains the keys. The threat model names the checks to make for each operation.

[Three-pass method and monthly reviews](../assurance/README.md) · [Security policy](../../SECURITY.md)

## Check a claim

- [Who can read or change what?](model.md) — Follow one encrypted deck from backup to play.
- [How sign-in protects the account key](crypto-protocol.md) — OPAQUE lets a device prove it knows the password. A separate key that only the device derives opens the account’s master key.
- [Device sign-in](../accounts/device-sign-in.md) — Which operations still need a password and how to revoke a device.
- [Telegram notices](../operations/telegram.md#events-and-boundaries) — Which events cross the provider boundary and what recipients see.
- [Checking the website’s security diagrams](security-page.md) — Each row ties a statement to its source. Check both the words and the arrows before changing a flow.
- [Threat model and review questions](threat-model.md) — For each operation identify the trusted caller, what the service checks and how a test can show that a wrong request fails.
- [Data classes and rules for training](privacy-training.md) — A saved replay and a candidate for training serve different purposes. Processing human records requires a separate decision.
