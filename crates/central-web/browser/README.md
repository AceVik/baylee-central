# The browser test suites (`crates/central-web/browser/`)

The site at https://baylee.app is rendered by the server, in the `central-web`
crate (`..`, `../../../docs/decisions/frontend-rewrite.md`), with
its administration. The old React app that lived in `web/` was removed on
12.11.2026. Nothing here builds or serves the site: this folder holds only the
Playwright suites that test it in a real browser, and the TypeScript and lint
checks for them. It was `web/` until 13.11.2026.

| path | what |
| --- | --- |
| `e2e-site/` | the site in Chromium at a desktop's width (every spec) and at a phone's (only the specs whose subject depends on the layout: `site`, `languages`, `strip`, `dialogs`, `theme`, `chat`, `recovery`, `pwa`, `security`, `ranked`, `authorize`, `authorize-page`, `awards`, `games`), against the development server of `central-web` and synthetic data; every page, both colour schemes, axe-core, targets, keyboard paths, the islands, and no request to another origin |
| `e2e-real/` | the same site's account, reset, password and chat steps against a real Central, run by hand (its `README.md`) |
| `e2e-real/front.ts` | the TLS stand-in for baylee.app's Caddy site block, for `e2e-real` only |
| `e2e-real/mailer.ts` | the stand-in for `baylee-mailer`, for `e2e-real` only |
| `e2e-real/site.ts` | the steps the `e2e-real` specs share; loads the committed WebAssembly crypto from `../crypto` |
| `tsconfig.json`, `.oxlintrc.json` | the typecheck and lint settings of both suites |

## Commands

Node 22.18 or newer (CI uses 26.15.1), in this folder:

```bash
npm ci
```

```bash
npm run check
```

`check` is the typecheck and the lint (`oxlint --deny-warnings`) of both suites.

The browser suite needs Chromium once, and the site built from the repository
root, because its `webServer` runs `target/debug/central-web`:

```bash
npx playwright install chromium
```

```bash
cd ../../.. && cargo build -p central-web-server && cargo xtask site && cd crates/central-web/browser
```

```bash
npm run e2e:site
```

runs every spec in `e2e-site/` in the desktop project and, of them, the thirteen whose subject depends on the layout (`PHONE_SPECS` in `playwright.config.ts`) also in the phone project, on port 28792. A test that sets its own window sizes runs in the desktop project only (`onlyDesktop` in `check.ts`). A single spec runs
with `npx playwright test -c e2e-site/playwright.config.ts e2e-site/site.spec.ts`.
If the port is in use, wait for the other run to finish; do not kill a process
you did not start.

CI sets `CENTRAL_WEB_SHARD` to 1, 2, 3 or 4. With it unset the suite
runs in full. The weights in `e2e-site/shards.ts` are seconds per file and
project. To refresh them, run the full suite with `--reporter=json`, sum
the result durations per file and project, and divide by 1000. Long files
go first to the lightest shard. A new file runs on the first shard until
measured. CI compares the sorted test lists, including project names and
duplicates, before running Chromium.

Failures keep a screenshot. For a trace run the same command with
`--trace retain-on-failure`. The suite never retries a failure.

The screenshots in `site.spec.ts` come from a Baylee checkout (`BAYLEE_SRC` for
`cargo xtask site`); without one, that test is skipped.

`e2e-real` is not run by `npm run`: see `e2e-real/README.md`.
