# Central MCP

Central serves read-only tools over Streamable HTTP. Both endpoints default to off.
The [service configuration](operations.md) accepts an optional `mcp` object over
stdin in both the development and deployed service modes.

| Setting | Meaning |
| --- | --- |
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
headers. Its credential authorizes only the aggregate read below. Generic OAuth
discovery, user authorization, runner enrollment and gameplay continue to use
their respective project milestones and established interfaces.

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

`central_mcp_statistics` returns the public and operator totals since startup.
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
within the same address budget. The full repository gates remain in [xtask](xtask.md).

Engineering review covered the two separate listeners, the public request constructors,
result allowlist, service cache and budgets, optional configuration and process shutdown.
No new migration, third-party crate or enabled dependency feature was introduced.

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
handoff. Private account access over MCP still requires a purpose-bound issuer,
explicit consent, resource discovery and revocation. [Model seat handoff](ai-players.md#delegating-an-already-assigned-model-seat)
