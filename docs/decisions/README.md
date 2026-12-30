# Decisions

[Documentation](../README.md)

**What this is.** The alternatives, accepted scope and evidence behind library and design choices. **For** reviewers of code and dependencies.

**In short.** Each record describes a particular decision. Check the [workspace lockfile](../../Cargo.lock) and [approved package list](../dependency-proposal/approved-packages.json) for the actual pins.

[Proposal index](../proposals/README.md) · [Earlier upgrades](../history/README.md#dependency-reviews) · [Dependency policy](../../deny.toml) · [Audit configuration](../../.cargo/audit.toml)

## Service and storage

- [HTTP and asynchronous requests](http.md) — HTTP libraries and the original review.
- [PostgreSQL and SeaORM](storage.md) — SeaORM and SQLx provide storage through Rustls. The service uses a first-party migration runner. The inventory includes the original migration library.
- [Dependency migration for beta 9c](beta9c.md) — The recorded versions and features describe the scope of this particular migration.
- [The chrono dependency boundary](chrono-advisory.md) — The lockfile records an optional dependency. The scope check keeps it out of the service build.

## Account cryptography

- [Cryptography dependencies](crypto.md) — The client and the service use the reviewed OPAQUE and encryption libraries through safe APIs.
- [Sealing the account key for pairing](hpke.md) — The pairing flow uses the HPKE library in pre-shared key mode to seal the key for the claiming client.
- [Chat compatibility](chat.md) — The native client and website share a message format and use the same Rust implementation.
- [Web Push delivery](push.md) — The push service uses the reviewed encryption and delivery libraries.
- [Bigint advisory scope](bigint-advisory.md) — The exception is tied to the reviewed sources and graph. Run `cargo xtask crypto-scope` after any change.
- [Source and graph reviews](bigint-reviews.md) — The recorded changes to the reviewed sources and their dependency graph.

## Website

- [Rendering the website in Rust](frontend-rewrite.md) — Leptos renders the page on the server. Interactive parts use WebAssembly. This record includes the original choices and alternatives.
- [Leptos on the website](leptos.md) — The server renders the pages. Interactive parts run in the browser as WebAssembly.
- [Website decisions · account pages and chat](website-accounts.md) — Server rendering, the signed-in area and the installable messenger.
- [Website decisions · recovery and presentation](website-recovery.md) — Password changes, mail, keeping a code and the presentation of public pages.
- [Website decisions · moderation](website-moderation.md) — The account controls, feedback pages and separate administration module.
- [Website decisions · public pages](website-discovery.md) — The start page, search engines and download choices.

## Picture conversion

- [Converting profile pictures](profile-picture.md) — A separate worker decodes uploads and produces the approved image formats.
- [Picture formats and codecs](picture-formats.md) — The input formats, encoders and scaler used to produce the two still images.
- [Picture dependencies](picture-packages.md) — The codec packages and their licence review.
- [Isolating picture conversion](picture-worker.md) — The service hands decoding and conversion to a worker.
- [Pictures in motion](picture-animation.md) — Animation formats, client support and the package inventory.
