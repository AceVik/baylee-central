# Read-only tools over MCP

[Documentation](../README.md) › [Website and tools](README.md)

**What this is.** A reference for read-only tools over MCP. **For** tool developers.

**In short.** The Model Context Protocol exposes separate tools for public information, approved account reads and local operations.

Central serves read-only tools over Streamable HTTP. All three endpoints default to off.
The [service configuration](../operations.md) accepts an optional `mcp` object over
stdin in both the development and deployed service modes.

| Setting | Meaning |
| --- | --- |
| `mcp.account` | Register one public client for browser-approved, private `POST /mcp/account` reads. See [private account access](#private-account-access). |
| `mcp.public` | `true` mounts `POST /mcp` on the native account listener. Anonymous tools share the native service's public data sources, address budgets and caches. |
| `mcp.operator.listen` | A separate numeric loopback socket address. Its only MCP endpoint is `POST /mcp/operator`. Keep this port off the public reverse proxy. |
| `mcp.operator.token_sha256` | The 32-byte SHA-256 digest, as an array of integers, of an independently generated 32-byte random capability. Provision it through the protected service configuration. |
| `mcp.operator.expires_at` | Optional exclusive expiry in Unix seconds. With no expiry the capability is valid until a configuration replacement or service restart with the option removed. |

For a public-only instance the entire section is `"mcp":{"public":true}`.
An operator client supplies a single `Authorization` header. The value starts with
`Bearer bcm_` followed by the 64 lowercase hexadecimal digits of the random capability.
The digest is taken over the decoded bytes. Keep the capability in the local
credential manager and inject the header there. Generate a fresh value for each
instance and rotation. A restart picks up the new digest and resets the counters.
The operator port accepts native clients with no Origin, Cookie or proxy-forwarding
headers. Its credential authorizes only the aggregate read below.

### Private account access

Set `mcp.account` to an object containing a registered public client's
`client_id`, `client_name` and exact `redirect_uri`. A website listener must
also be configured. Use an HTTPS callback or an HTTP callback on a numeric
loopback address. Each installation accepts one client with one fixed callback.
For example, a local reader can use `baylee-reader`, `Baylee Reader` and
`http://127.0.0.1:48909/callback`. Dynamic registration is disabled.

The native listener publishes RFC 9728 metadata at
`/.well-known/oauth-protected-resource/mcp/account` and RFC 8414 metadata at
`/.well-known/oauth-authorization-server`. The client requests
`response_type=code`, its exact registered client and callback, scope
`account.self.read`, and the canonical `<native origin>/mcp/account` resource.
Use an independent verifier with PKCE S256 and record the issuer and state.
The website's `GET /api/oauth/authorize` requires a live Central browser
session, names the app and fields and prompts for Allow or Deny. If prompted
to sign in, open the account page, sign in, and reload the original request.
Validate the returned issuer and state. Exchange the code at `POST /oauth/token`
using a form with `grant_type=authorization_code`, the code, verifier,
client ID, redirect URI and resource. The native resource accepts its own
bearer on every MCP request. Neither a browser cookie nor a native session
can authorize an MCP call.

The sole tool, `central_account_self`, takes an empty arguments object and
returns the consenting player's `display_name`, `tag` and
`display_name_set_at` (Unix seconds), each nullable. Both MCP editions use
the same grant and response projection. Access lasts at most ten minutes,
the approval prompt five minutes, and the authorization code one minute.
Each also expires with its parent browser session. The site exposes owner
withdrawal at `/api/oauth/grants`. The client can instead send its client ID
and token to `POST /oauth/revoke`. No refresh tokens are issued.

Grant digests, the client/resource binding and the proof challenge are
durable. A pending prompt stores the bounded client state until consumed.
Refresh of the same browser session carries its grants forward under the
original deadline. Signing out, replacing the session or changing credentials
ends them. A session has at most one pending prompt, code and access token.
A new prompt replaces the previous prompt. A successful exchange replaces
that session's previous token. Reusing the code with its matching PKCE proof
and registration withdraws the token it issued. The current access row stores
one digest binding its source code and proof until replacement or expiry.
The operator's retention sweep removes expired
rows. Roll out migrations 000064 and 000065 and rerun `ops/grants.sql` before restarting
the service. Keep query strings, cookies, form bodies and Authorization
headers out of proxy logs on the consent, callback and token paths.

| Public tool | Result |
| --- | --- |
| `central_gateway_directory` | A native page of approved gateway listings. The optional `after` field takes the final gateway ID from a previous page. |
| `central_gateway_figures` | The enrolled account count and one page of recent activity reported by gateways. A missing gateway has no current report. |
| `central_population` | Enrolled people, AI accounts and currently online AI accounts. |
| `central_ranked_seasons` | Newest seasons first, with optional `before` continuation. |
| `central_ranked_board` | A page for the requested format, track and placed league. Optional season, division, player-kind filter and cursor use the public ranked protocol. AI rows carry the native badge. |

IDs and cursors have the native public JSON shapes shown by `tools/list`. Each
call executes at most one data operation. An incoming credential or cookie on the
public endpoint is refused. No tool takes an arbitrary operation, target URL or SQL.
Gateway-supplied names and public display text are data supplied by third parties.

### Operator statistics

`central_mcp_statistics` returns public, account and operator totals since startup.
Each completed handler request has one outcome, an input and output body byte
count and one elapsed-time bucket. The tool counts use a fixed list of names.
The histogram has inclusive upper bounds, in microseconds, and one overflow bucket.
The statistics call's own observation appears in the next snapshot. Requests
refused by the outer HTTP boundary or cancelled before completion do not enter
these counts. Credential denials are counted with zero consumed body bytes.
Counters contain no account, game, IP, client name, request ID, body, token or URL.

### Transport and limits

Both endpoints support the modern `2026-07-28` per-request metadata and
`server/discover`, and the `2025-11-25` initialize handshake, initialized
notification and JSON replies. Each POST carries a single JSON-RPC object, with
`Accept: application/json, text/event-stream` and `Content-Type: application/json`.
The modern method, version and tool-name headers have to match the body.
GET returns 405. A call may return a tool execution error for invalid arguments,
an exhausted public-read budget or an unavailable backend. No credential grants a
larger shared data budget.

Each MCP endpoint admits 300 requests per minute per address, including discovery
and invalid calls. Requests with no known client address share a budget. Each
handler admits eight simultaneous requests. The outer HTTP boundary
checks Host and browser Origin before dispatch, limits the request body to 16 KiB
and gives it five seconds. The reply limit is 512 KiB. Directory, figures and
population share the native per-address budget of 60 reads per minute. Ranked
reads use the native ranked budget. The identity service also enforces its normal
shared budgets. The local operator listener shares no account routes.

See the [modern Streamable HTTP specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)
and the [legacy transport specification](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports).

### Verification

`cargo test -p central-http --lib mcp::` exercises both revisions, scopes, expiry,
credential replacement, numeric limits, cancellation and synthetic backend responses.
`cargo xtask postgres` exercises the account listener over TCP and PostgreSQL 18.
It compares the native and MCP population results and alternates the two routes
within the same address budget. The full repository gates remain in [xtask](../operations/xtask.md).

Engineering review covered the two separate listeners, the public request constructors,
result allowlist, service cache and budgets, optional configuration and process shutdown.
The public and local operator surfaces use the pre-existing schema and dependency graph.

On 7 December 2026 an independent curl client exercised all five public reads in
both wire revisions against the built development service and an owned PostgreSQL
18.6 database on loopback. Inspector CLI 2.18.0 listed the same five tools.
Browser origins, public requests carrying credentials and unauthorized operator
discovery were refused. The local operator snapshot reported the exact expected
counts. The same operator credential failed immediately after expiry. Restarting
the service on the same database with a different digest accepted only its new
credential. Both service processes exited, their listeners closed and the fixture
verified removal of its database container.

| Wire revision | Local `tools/list` samples | p50 | p95 | p99 |
| --- | ---: | ---: | ---: | ---: |
| 2026-07-28 | 100 | 1.093 ms | 1.812 ms | 2.370 ms |
| 2025-11-25 | 100 | 1.084 ms | 1.370 ms | 1.543 ms |

These are nearest-rank percentiles of curl's total request time on macOS, with a
fresh local TCP connection per request and concurrent workspace builds. The timed
tool-list requests performed no database reads.

An approved model runner can pass its assigned Ranked socket to a worker using
the native control plane. Its worker receives a one-use seat ticket. The
operator telemetry tool also reports four aggregate lifecycle counts for this
handoff. [Model seat handoff](../play/ai-players.md#delegating-an-already-assigned-model-seat)

A separate curl session exercised the private endpoint on the two actual
service listeners and an isolated PostgreSQL 18.6 database. Its fixture seeded
a synthetic browser session and completed the consent and PKCE flow over HTTP.
It checked both discovery documents, consent denial, wrong origin, wrong proof,
wrong resource, second code exchange and immediate denial after owner withdrawal.
The SDK integration suite separately obtained the browser cookie through OPAQUE
registration and sign-in. Every successful response contained exactly the three
approved fields. The service and fixture database exited after the measurement.

| Private self read | Samples | p50 | p95 | p99 | Request / response bodies |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2026-07-28 | 100 | 9.013 ms | 26.510 ms | 39.649 ms | 289 / 365 bytes |
| 2025-11-25 | 100 | 6.791 ms | 30.636 ms | 46.123 ms | 102 / 250 bytes |

Nearest-rank percentiles use curl's `time_total` with a fresh loopback TCP
connection and one PostgreSQL authorization and projection query per call.
Concurrent workspace builds were running. Pacing between requests is excluded.
