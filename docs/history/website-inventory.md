# Website · original inventory

[History](README.md) · Historical record. For current behaviour see the [documentation](../README.md).

## 1. What exists today (inventory at `4f5e471`)

The site is a React 19 + Vite single-page app under `web/` (about 15,000
lines of TypeScript, 1,300 of CSS, 1,319 Fluent messages in English and
German), built at deploy time by `ops/deploy-hook` (`npm ci && npm run content
&& npm run build`) and served by Caddy as static files from
`/opt/baylee-app/web`, with `/api/*` passed to Central's browser listener
(`127.0.0.1:28791`) and `/site/impressum*` to Baylee's feedback service. The
Caddy site block exists only as documentation (the old `web/README.md` §"Serving it", removed 12.11.2026).

### 1.1 Pages

| Path | What it shows | Data |
| --- | --- | --- |
| `/` | status strip (release, CI, commit, gateways online), hero with the painting and a WebGL 2 cloud simulation, download button, screenshots, gateways, about and the AI opponents, contact form, source | GitHub API, Central directory |
| `/download` | the newest release's files per platform, install notes, checksums and signatures | GitHub API |
| `/cards` | card status: totals, eras of four years, finished and next sets, every set, a set's cards with Scryfall images | `raw.githubusercontent.com` at the release tag, `cards.scryfall.io` |
| `/gateways` | Central's public directory, official first, search, copy address, how to host one | Central `gateway_directory` |
| `/contact` | contact form, how to report a bug | feedback service, cross-origin |
| `/impressum` | operator details behind a proof of work, drawn scrambled and `aria-hidden` | feedback service |
| `/privacy`, `/terms` | privacy notice (draft for the owner's lawyer); Central's terms from `legal/terms.*.md` | build time |
| `/register`, `/signin` | registration with beta key and recovery code; sign-in (OPAQUE in a Worker) | Central |
| `/account` | handle, session, recovery code, display name, notification settings | Central |
| `/account/security` | sessions (website, client with its gateways), end the client session, sign out | Central `owner` |
| `/account/gateways` | registered gateways, tokens (create once-shown, revoke) | Central `owner` |
| `/account/chat`, `/account/contacts` | messenger: conversations, groups, contacts | Central `social` |
| `/admin…` | overview, users, user, gateways, audit, legacy migration, feedback triage (about 5,000 lines alone) | Central `admin` |

No canonical URLs, hreflang, sitemap, JSON-LD or per-page descriptions; one
static OpenGraph image; every extensionless path answers 200 with the shell
(soft 404); page titles are set by script only. Without JavaScript only a
stale `<noscript>` text is shown.

### 1.2 Requests to third parties today

The visitor's browser talks to `api.github.com` (releases, CI, commit, repo)
on every home and download visit, to `raw.githubusercontent.com` for the card
status, to `cards.scryfall.io` when a set is opened, and to
`feedback.baylee.app` for the contact form. The owner's new rule (no request
to any third party) removes all four from the browser (§4.3).

### 1.3 Central API used by the browser

All calls are `POST /api/v1` on the same origin with `Content-Type:
application/json`, `X-Baylee-Central: 1`, `credentials: same-origin` (the
directory `omit`), `redirect: error`, no `Authorization`; byte strings are
JSON number arrays; every answer is checked against its exact shape; a
refusal is read by status only (401 rejected, 403 forbidden or terms, 409
conflict, 429 busy, 5xx unavailable). Shapes are central-api's
(`wire.rs`, `owner.rs`, `social.rs`, `chat.rs`, `groups.rs`,
`notifications.rs`, `admin.rs`).

| Area | Operations with a UI today |
| --- | --- |
| Accounts | `register`, `enrollment_start`, `enrollment_finish`, `discover`, `login_start`, `login_finish`, `renew_session`, `account_summary`, `set_recovery`, `set_display_name`, `logout`, `terms`, `terms_status`, `accept_terms` |
| Owner | `sessions`, `end_client_session`, `gateways`, `add_gateway`, `create_token`, `revoke_token` |
| Social | `contacts`, `lookup`, `contact` (request, accept, remove, block, unblock) |
| Chat | `register`, `keys`, `send`, `inbox` |
| Groups | `list`, `create`, `change` (rename, invite, join, withdraw, remove, transfer, delete) |
| Notifications | `read`, `set`, `subscribe`, `unsubscribe` |
| Admin | every `AdminRequest`, and the raw report-part route |
| Public | `gateway_directory` |

**Offered by the browser listener (`central-identity` `browser_operation`)
but without any UI or browser crypto:** `change_password_start/finish`,
`reset_start/finish`, `account_export`, `delete_account_start/finish`,
`key_check_status`, `set_key_check`, `pair_start/status/approve/cancel`,
`session_status` (client exists, no caller). Their native implementations
are in `central-client` (`password.rs`, `reset.rs`, `export.rs`,
`deletion.rs`, `pairing.rs`). (This was the state before the rewrite; the
new site has the password change and the reset since 12.11.2026, §16.)

### 1.4 Browser crypto and the chat

- `central-web-crypto` (Rust, `#![forbid(unsafe_code)]`) is committed as
  WebAssembly with its wasm-bindgen glue in `crates/central-web/crypto/`, checked
  byte for byte by CI (`cargo xtask wasm --check`, canonical x86-64 Linux
  build). Exports: `enrollment_start/finish`, `login_start/finish`,
  `login_confirm`, `recovery_create`, `chat_unlock`, `chat_resume`, and the
  `Chat` object (`device`, `registration`, `observe`, `confirm`, `seal`,
  `open`, `save_trust`, `restore_trust`, `keep`). The live issuer is
  compiled in.
- One module Worker per sign-in or registration runs Argon2 (64 MiB) and
  OPAQUE; the page never holds the master key. After a sign-in of an account
  with a tag, the same Worker keeps the chat identity (`chat_unlock`) and
  seals it into IndexedDB `baylee-chat`/`kept` under a fresh non-extractable
  AES-GCM key (owner decision 03.11.2026: the chat never needs unlocking
  while signed in); a reload resumes it (`chat_resume`). A password is only a
  fallback when the kept identity cannot be opened.
- Peer trust (TOFU) is stored encrypted under the vault key in localStorage
  `baylee-chat-trust:v1:<account hex>`; a changed key set blocks sending
  until the exact snapshot is confirmed (safety number in groups of five).
- The inbox is polled every 2 s while visible (0 s while `more`, doubling to
  30 s on errors), 50 deliveries a page, cursor in memory only (each session
  replays retained history), newest 5,000 kept; groups every 5 s, contacts
  every 10 s. Unread counts are in memory, not persisted. Conversation ids
  `dm:<lo>:<hi>` and `grp:<uuid>`. No attachments, presence, typing or
  receipts exist in the protocol. Messages are rendered as text only.
- Compatibility with the game client (Baylee `baylee:docs/central-chat-sync.md`):
  same identity derivation, device registration (`label`), header and body
  JSON, wraps, conversation ids, tag formatting (`{:04x}`), inbox cursor
  semantics, and the account document's exact bytes at registration (the
  client's structs are `deny_unknown_fields`).

### 1.5 PWA and notifications

Manifest `id "/"`, `start_url "/account"`, scope `/`; `/sw.js` is generated
with a content-hashed cache name `baylee-public-<hash>`, caches only the
public build, keeps one previous build, never caches `/api/` or `/site/`;
navigation is network first with the cached shell as fallback. Push payloads
are `{v:1, kind, nonce, lang}` with fixed texts; category bits chat 1,
contacts 2, updates 4, feedback 8, gateways 16; the installation nonce is in
localStorage `baylee-push-installation-v1` and IndexedDB `baylee-push`. The
install offer (`InstallNotice`) and the update prompt (`ACTIVATE_UPDATE`) exist
in code but are not wired.

### 1.6 Words, theme, storage

Fluent (`@fluent/bundle`), English and German, a subset of Fluent only
(messages, `$variables`, 41 plural selectors, markup tags, no terms or
attributes). Language: `?lang`, then localStorage `baylee-site-lang`, then the
browser. Theme: device, light or dark (`baylee-site-theme`), applied before
the first paint by `public/boot.js`. Storage keys in use:
`baylee-site-lang`, `baylee-site-theme`, `baylee-central-session` (session
end only), `baylee-push-installation-v1`, `baylee-chat-trust:v1:<acct>`,
`baylee-feedback-keys`, `baylee-clouds`; sessionStorage
`baylee-site:{releases,ci,commit,repo}`; IndexedDB `baylee-chat`,
`baylee-push`.

### 1.7 Drift and gaps found

- The privacy notice does not name the theme key, the push nonce, the chat
  trust store, both IndexedDB stores, the Web Push providers, the card
  status host, or that the home page reads the directory on every visit.
- `web/package.json` says `AGPL-3.0-only`, contrary to `LICENSE.md` § 6.
- Hard-coded English on the home page (`About.tsx`), a stale `<noscript>`,
  dead components (`Online.tsx`, `Opponents.tsx`, `InstallNotice`), an
  unreachable branch in `LegalText.tsx`.
- The download page has no way to the `-v2` fallback archives for CPUs
  without AVX2, which Baylee's `baylee:docs/releasing.md` leaves to the site.
- The Impressum's scrambled, `aria-hidden` drawing is not WCAG AA.

## 8. Phases on this branch

1. **This proposal** and the dependency proposal. *Stop:* the owner accepts
   or refuses the graph and the three exceptions (§2.2) and takes the
   decisions in §10.
2. **Server and content pages:** the crates, `cargo xtask site`, the design
   system, all public pages with SEO, the legal texts, the browser tests with
   axe-core, Lighthouse.
3. **Sign-in and the signed-in area:** register, sign-in, terms, recovery
   code, display name, profile, security, sessions, gateways and tokens,
   notifications, privacy (export, deletion); then the new crypto exports
   (password change, reset) in their own reviewed commit.
4. **Chat and PWA.**
5. **Administration** at parity, including feedback triage. Until then
   `web/` stays and Caddy serves `/admin*` from its build; `web/` (and its CI
   job, the deploy hook's npm step and `cargo xtask wasm`'s output path) is
   removed only when nothing needs it.

Each phase keeps `cargo xtask gate`, the policy, `crypto-scope`, audit and
deny green and is one or more commits. A wasm32 clippy and test step joins the
gate (it builds only natively today). Merging and deploying stay with the
owner; the deploy hook, a systemd unit for `central-web` and the Caddy block
are changed in the branch and documented in [operations](../operations.md).

## 9. APIs a useful feature lacks

Not changed here; listed for the owner:

- **Presence** ("online") for contacts: no API (the gateway owns game
  presence).
- **Read state across devices:** unread counts exist only per device.
- **Renaming the display name** after it is set (`set_display_name` sets it
  once).
- **E-mail and two-factor authentication:** none in Central; OPAQUE plus the
  recovery code are the only factors. A second factor needs a design first.
- **A list of the account's devices** (Central keeps no device registry;
  sessions only) and signing out every session at once from the website (the
  password change ends them all; there is no separate operation).
- **The language preference** of an account (the account document is
  end-to-end encrypted, so the server cannot read it).
- **Gateway terms** on the website (`gateway_terms` is refused by the browser
  listener).
- **Attachments** in the chat.
