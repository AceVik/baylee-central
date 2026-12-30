# Security policy

Keep vulnerability reports private. Please leave sensitive details out of
public issues, discussions and pull requests.

GitHub private vulnerability reporting is enabled.
[Report a vulnerability](https://github.com/AceVik/baylee-central/security/advisories/new).
Describe the affected component, the behaviour you expected, what happened
and how to reproduce it with synthetic data.
Omit credentials, session tokens, recovery codes and private replays.

## Review and release

The maintainer records the scope, evidence and outcome of each review.
The [review method](docs/assurance/README.md) covers design, implementation
and adversarial tests. Release requires independent review of the integrated
authentication, encrypted storage, authorization and migration paths.
Unresolved severe findings block release.
