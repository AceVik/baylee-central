# The browser crypto, built

Generated: do not edit. `central-web-crypto` (`crates/central-web-crypto`,
`docs/accounts/browser-crypto.md` §"Browser crypto (central-web-crypto)") built to WebAssembly and wrapped by
wasm-bindgen 0.2.131, the version of the crate's own `wasm-bindgen`
dependency. It is committed so that the site's build (`cargo xtask site`)
and the browser tests take the exact module CI checked. It lived in
`web/src/central-wasm/` until the React build of `web/` was removed
(12.11.2026); the bytes did not change.

| file | what |
| --- | --- |
| `central_web_crypto_bg.wasm` | the module |
| `central_web_crypto.js` | wasm-bindgen's glue (`--target web`) |
| `central_web_crypto.d.ts`, `central_web_crypto_bg.wasm.d.ts` | its types |
| `SHA256SUMS` | the SHA-256 of each of the four |
| `package.json` | kept by hand: tells Node that the glue is an ES module, for `crates/central-web/browser/e2e-real/site.ts`, which imports it |

Only the account and chat crypto workers import it: the module runs in module
workers, never on the page's thread.

## Rebuilding

On x86-64 Linux (CI's host), from the repository root, with the pinned Rust
(`rust-toolchain.toml`) and its WebAssembly target:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo xtask wasm
```

builds the crate (profile `wasm`, target `wasm32-unknown-unknown`, the
repository and Cargo's home remapped out of the module), installs the
wasm-bindgen CLI at 0.2.131 on first use, and writes the four files and
`SHA256SUMS` here. Commit them together with the Rust change that caused
them.

Only that host builds these bytes: cargo folds the build host into every
crate's symbols, so a build on macOS or Windows is a different (equally
working) module, and the task refuses to run there. From any other machine,
run it in the pinned image (`docs/operations/xtask.md` §"The website's WebAssembly (wasm)"):

```bash
docker run --rm --platform linux/amd64 -v "$PWD":/work -w /work -e CARGO_TARGET_DIR=target/linux-amd64 rust:1.101.0-bookworm@sha256:2c873f08f668851095c2df73442a1a3097ba696d5a3ad46b05b52b69cf6b2e19 bash -c 'rustup target add wasm32-unknown-unknown && cargo xtask wasm'
```

`cargo xtask wasm --check` builds into a temporary directory and fails
unless every file here equals that build byte for byte; CI runs it, so what
is committed is what the source builds. `cargo xtask site` checks the sums
before it puts the module into the site, and the site's browser tests run it
in its Worker (`crates/central-web/browser/e2e-site`, the sign-in, registration, reset and chat
specs); `crates/central-web/browser/e2e-real/site.ts` runs it in Node against a real Central.
