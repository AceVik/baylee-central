# About you

[Documentation](../README.md) › [Accounts](README.md)

An account holder can leave every answer blank. The website puts the optional
section after the registration button. Select a choice again to clear it.
On the profile page, save the changed fields or remove all the answers.
The [service switch](../operations.md#about-you) controls this feature.

## Boundaries

| Data | Source | Lifetime |
| --- | --- | --- |
| Registration country and last password country | Two letters from the listener’s country lookup. A device sign-in leaves the password country alone. | Account, latest password value replaces the preceding one |
| Registration method, page language, first requested language | Website and first tag of Accept-Language, at most 16 ASCII characters | Account |
| Referring host and campaign | DNS name without port, credentials, path or query. The first page carries a campaign matching `[a-z0-9-]{1,32}` and the host in same-site links. | Account |
| Sign-in method and first observed sign-in | Successful website, game page or installed client session | Account, latest method replaces the preceding one |
| Game language, system, device class and version | Installed client’s own report | Latest report until account deletion |
| How the player heard about Baylee, own words and birth date | Voluntary, each can be removed independently | Until replaced, removed or account deleted |
| Active dates | Registration, sign-in or use of the account, at most once per UTC day | Current day and 399 preceding days, or earlier account deletion |

The closed choices are YouTube, Twitch, search, Reddit, Discord, TikTok,
Instagram, X, friend, forum or website, news article, GitHub, event and other.
The service rejects control characters and line separators before trimming,
drops direction marks and other invisible characters and limits the result
to 120 characters. A date must exist, start in 1900
or later and be no later than today in UTC. Someone turning 13 today qualifies.
The service checks the date after the registration proof and before reserving
a name or claiming an invite. A refusal stores no new answer. An existing
account keeps its previous answers. The age rule also applies without a date.

## Requests

| Request | Who can use it | Result |
| --- | --- | --- |
| `AboutOffered {}` | Website and native client | Whether the service offers these fields |
| `RegisterAbout` | Website only | Same proof, limits, invitation and enrollment as [Register](browser.md#registration-requests), with a visit and answers |
| `AboutYou {}` | Website or installed client, own live session | Current answers |
| `SaveAbout` | Same | Replace all three answers in one transaction. Empty answers remove them. |
| `ClientInfo` | Installed client, own live session | Replace the platform report |
| `DownloadAbout {}` | Website or installed client with password proof under 30 minutes old | Supplement to the [account download](account-deletion.md), including own words, birth date and active dates |

A malformed answer returns `InvalidAnswer`. A date under the minimum age
returns `TooYoung`. Neither response echoes the date. Older services refuse
new operations with `Rejected`. The client library treats this as unavailable.
No existing request gains fields. Registration without the new operation
remains available. No answer is inferred for an earlier registration.
The private profile date is separate and never supplies an administrator’s
age statistics. Each date is in its owner’s own download and in no other.

[Account administration](../administration.md#account-details) describes
access to one account and the narrower list and statistics projections.
