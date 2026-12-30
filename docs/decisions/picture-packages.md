# Picture dependencies

[Documentation](../README.md) › [Decisions](../decisions/README.md)

**What this is.** The decision and its supporting evidence. **For** reviewers.

**In short.** The codec packages and their licence review.

**Status.** Accepted by the maintainer. The versions below belong to this review.

## 5. The packages, at their newest releases

### 5.1 What enters

**The placeholder's manifest:**

```toml
png = "=0.18.1"
ravif = { version = "=0.13.0", default-features = false }   # no asm, no threading
```

**What resolves against the lock at `5529fe4`:**
- **46 new packages.** 42 are compiled on every target checked:
  x86_64 and aarch64 Linux, both macOS targets, and Windows MSVC.
- **Four packages sit in the lock only**: `arbitrary`, `interpolate_name`
  and `libfuzzer-sys` (all under `rav1e`'s `cfg(fuzzing)`), and `zlib-rs`
  (`flate2`'s weak dependency).
- **Approved packages that gain features:**
  - `arrayvec` 0.7.8: `default`;
  - `crossbeam-utils` 0.8.23: `default`;
  - `num-traits` 0.2.19: `default`;
  - `syn` 2.0.119: `fold`;
  - `rand` 0.9.5: `default`, `os_rng`, `small_rng`, `std_rng`,
    `thread_rng`;
  - `rand_chacha` 0.9.0: `default`;
  - `rand_core` 0.9.5: `os_rng`.

  The three `rand` packages are `cfg(fuzzing)` only and never built.
- **`rav1e`'s `wasm` and `wasm-bindgen` features** appear because `ravif`
  asks for them on `wasm32-unknown-unknown` only.

**The lock** gains exactly these 46 entries, plus the new workspace member.
`rand` 0.9.5, `rand_core` 0.9.5, `getrandom` 0.3.4 and `r-efi` 5.3.0 were
in it already; `cargo deny` counts them as duplicates once `rav1e` names
them, hence the skips of §5.4.

**The full table**, with licence, compiled or not, build script, unsafe
sites in source and native files, is in Appendix A.

**Unsafe in the compiled packages:**
- `rav1e`: 319 sites in source, of which about 78 are compiled without
  `asm`. 173 belong to the assembly wrappers, 47 to the C API, and 10 to
  tests.
- About 1,100 in source across all compiled new packages. At most about
  870 of them are compiled: that subtracts only `rav1e`'s uncompiled
  sites, while per-architecture SIMD paths and test code are still counted.
  Most are in:
  - `crossbeam-epoch` (192), `rayon-core` (87) and `rayon` (67), compiled
    although `threading` is off;
  - `rgb` (77), `aligned-vec` (56), `av-scenechange` (48), `equator` (46)
    and `flate2` (37);
  - the checksum crates.
- `png`, `fdeflate`, `miniz_oxide`, `adler2` and `bitstream-io` forbid
  unsafe.

**Build scripts.**
- `rav1e`'s runs `built::write_built_file()` (build facts, without git,
  since the `git2` feature is off) and compiles assembly only with `asm`.
- `av-scenechange`'s and `rayon-core`'s are similar.
- `crc32fast`'s runs `$RUSTC --version`.
- No package compiles C or assembly with `asm` off.

### 5.2 Newest versions, and the one exception worth discussing

- `cargo update --dry-run --verbose` in the scratch copy would change none
  of the new packages, so each is at its newest compatible release.
- **`flate2` 1.1.11 and `crc32fast` 1.5.5 are now recommended**, where the
  first version pinned 1.1.9 and 1.5.0. The owner asked for newest
  releases, and the encoder's gate changes are needed anyway, so the older
  `flate2` no longer avoids an exception.
- `crc32fast` 1.5.5 still has a concrete counter-reason, which I report
  rather than act on:
  - five releases since August 2026 tripled its SIMD code (6 → 23 sites);
  - 1.5.5 is two days old;
  - the new code runs only inside the sandboxed process (§6.2).

  Q2 offers the older pair.

### 5.3 Advisories, maintenance, provenance

**Advisories.** RustSec (database of 12.11.2026):
- nothing for `rav1e`, `ravif`, `av1-grain`, `v_frame`, `av-scenechange`,
  `avif-serialize`, `aligned-vec`, `equator`, `imgref`, `loop9`,
  `bitstream-io`, `rayon`, `rayon-core`, `nom`, `built`, `pastey`,
  `profiling` or `y4m`;
- old advisories are fixed in the resolved versions:
  - `rgb` RUSTSEC-2020-0029 (before 0.5.4);
  - `crossbeam-deque` RUSTSEC-2021-0093;
  - `crossbeam-epoch` RUSTSEC-2026-0204 (fixed in 0.9.20; we resolve
    0.9.21).

`cargo audit --deny warnings` exits 0 with the repository's
`.cargo/audit.toml`.

**`paste` 1.0.15** (RUSTSEC-2024-0436, unmaintained) comes in through
`rav1e` 0.8.1.
- The existing ignore was accepted for Leptos only ("remove when Leptos
  drops it").
- `rav1e` has moved to `pastey` upstream, but has not released it.

**Maintenance:**

| Package | Releases | Repository activity | Owners on crates.io |
| --- | --- | --- | --- |
| `rav1e` | 0.8.1, 16.06.2025 | xiph/rav1e, last commit 31.08.2026 | lu-zero alone |
| `ravif` | 0.13.0, 19.01.2026 | cavif-rs, last commit 05.09.2026 | kornelski alone, who also owns `avif-serialize`, `imgref` and `loop9` |

- **Unreleased in `rav1e`:** `rand` 0.10 (which would end the `rand`
  duplicates), MSRV 1.85, `pastey`, assembly for scene detection, lint
  fixes.
- **Unreleased in `ravif`:** a commit titled "Moxcms" (a future release may
  add the colour-management crate), dependency bumps, an EXIF setter.

Read from the repositories' commit feeds.

**Fuzzing.** OSS-Fuzz has no project for `rav1e` or `ravif`. It has one for
dav1d, which only design B would use. `rav1e` keeps fuzz targets of its own
(its `cfg(fuzzing)` dependencies).

**Provenance.** Every packaged source file, build script and
`Cargo.toml.orig` was compared with upstream at the commit
`.cargo_vcs_info.json` names:

| Package | Files equal |
| --- | --- |
| `rav1e` 0.8.1 (`38806721f718`) | 121 |
| `ravif` 0.13.0 (`760314e5100e`) | 5 |
| `avif-serialize` 0.8.9 | 5 |
| `av1-grain` 0.2.5 | 11 |
| `v_frame` 0.3.9 | 6 |
| `av-scenechange` 0.14.1 | 34 |
| `crc32fast` 1.5.5 | 9 |
| `jpeg-encoder` 0.7.1 | 13 |
| `png` 0.18.1 (`2a3f980245e3`) | 22 |
| `fdeflate` 0.3.7 (`c365c7e6ffa8`, tag `v0.3.7`) | 7 |
| `flate2` 1.1.11 (`cd06529164c5`) | 22 |
| `miniz_oxide` 0.8.9 (`44e43c7786e3`) | 15 |
| `miniz_oxide` 0.9.1 (`4e582392df3a`) | 15 |
| `adler2` 2.0.1 (`89a031a0f42e`) | 3 |
| `simd-adler32` 0.3.10 (`d93164f98d7f`) | 11 |

The other, smaller helpers were not compared.

### 5.4 What the gate needs, exactly

Tested in the scratch copy: with these lines, `cargo deny check` reports
`advisories ok, bans ok, licenses ok, sources ok`.

```toml
# deny.toml [bans] skip, beside the existing entries
{ name = "miniz_oxide", version = "=0.8.9", reason = "png 0.18.1 declares it and calls nothing of it; flate2 1.1.11 uses 0.9" },
{ name = "nom", version = "=7.1.3", reason = "bindgen's cexpr (push) vs av1-grain's nom 8 (rav1e)" },
{ name = "rand", version = "=0.9.5", reason = "rav1e's cfg(fuzzing) dependency; in the lock, built by no target" },
{ name = "rand_core", version = "=0.9.5", reason = "rav1e's cfg(fuzzing) dependency; in the lock, built by no target" },
{ name = "getrandom", version = "=0.3.4", reason = "rand_core 0.9 under rav1e's cfg(fuzzing); built by no target" },
{ name = "r-efi", version = "=5.3.0", reason = "getrandom 0.3 under rav1e's cfg(fuzzing); built by no target" },

# deny.toml, beside the existing licence exceptions
[[licenses.exceptions]]
name = "rav1e"
version = "=0.8.1"
allow = ["BSD-2-Clause"]

[[licenses.exceptions]]
name = "av1-grain"
version = "=0.2.5"
allow = ["BSD-2-Clause"]

[[licenses.exceptions]]
name = "v_frame"
version = "=0.3.9"
allow = ["BSD-2-Clause"]

[[licenses.exceptions]]    # rav1e's cfg(fuzzing) dependency; never built
name = "libfuzzer-sys"
version = "=0.4.13"
allow = ["NCSA"]
```

**The `paste` ignore** in `deny.toml` and `.cargo/audit.toml` keeps its id.
Its reason becomes: "compile-time proc macro of Leptos and of `rav1e` 0.8.1;
remove when both drop it".

**`approved-packages.json`** gains the 46 packages with the features of
Appendix A, and the feature additions of §5.1. With exactly these,
`cargo xtask policy` passed in the scratch copy.

Each line is a gate exception that only the owner can accept (Q2).
- **BSD-2-Clause** is an OSI-approved permissive licence; per-crate
  exceptions keep it off the global allow list.
- **NCSA** belongs to LLVM's libFuzzer C++ sources, which no build here
  compiles.

## 6. Recommendation

### 6.1 Packages

**Design A, with:**
- `png` 0.18.1;
- `ravif` 0.13.0 with `default-features = false` (no `asm`, no
  `threading`);
- every transitive package at its newest release, as resolved;
- the six web-sys features: `CanvasRenderingContext2d`, `File`,
  `FileList`, `ImageBitmap`, `ImageBitmapOptions`, `ImageOrientation`;
- `blob:` in `img-src` of the site's CSP, on the profile page only, used
  only for SVG.

**Not used:** `image`, `fast_image_resize`, `jpeg-encoder`, `image-webp`.

### 6.2 Containment: a fresh, sandboxed process per upload

**Why it is now needed.** The encoder is 68,000 lines with about 78
compiled unsafe sites, plus helpers with several hundred more, all running
on pixel values the uploader chose. The service holds the database
password: systemd hands it the configuration on standard input. Running
the conversion inside the service would put that password within reach of
any memory-corruption bug. A process of its own, holding nothing, does not.
It needs **no new crate**.

**The worker** is a new binary, `central-picture-worker` (crate
`central-picture`, source-available, `#![forbid(unsafe_code)]`).
- **Protocol:** one length-prefixed request on standard input, the PNG of
  at most 2 MiB. One answer on standard output: the AVIF and the PNG
  master, or a closed `Refusal` code. Then it exits.
- **Threads:** the worker needs one. `rav1e` takes `rayon` as `maybe-rayon`
  without threads, so it runs on the calling thread. `av-scenechange` links
  the real `rayon` but did not start it for a still picture: sampled every
  50 ms through 18 encodes at speed 4, the probe never had more than one
  thread.
- **It holds:** no configuration, no network code, no database code.

**In production on Linux**, through systemd socket activation (designed,
not run):
- `central-picture.socket`:
  - `ListenStream=/run/baylee-central/picture.sock`;
  - `Accept=yes`, `MaxConnections=2`;
  - `SocketUser=central`, `SocketMode=0600`.
- `central-picture@.service`:
  - `StandardInput=socket`, `StandardOutput=socket`;
  - `DynamicUser=yes`;
  - `PrivateNetwork=yes`, `RestrictAddressFamilies=none`, `IPAddressDeny=any`;
  - `ProtectSystem=strict`, `ProtectHome=yes`, `PrivateTmp=yes`,
    `PrivateDevices=yes`;
  - `NoNewPrivileges=yes`, `CapabilityBoundingSet=`;
  - `SystemCallFilter=@system-service`, `MemoryDenyWriteExecute=yes`;
  - `InaccessiblePaths=/etc/baylee-central`;
  - `LimitCORE=0`;
  - `MemoryMax`, `TasksMax` and `RuntimeMaxSec`, starting from 64 MiB, 4
    and 10 s. These are to be set from measurement on the server: the probe
    peaked at 15 MB, one thread and 0.4 s of CPU on Apple Silicon, and
    x86-64 was not measured.

  Each upload gets a fresh process with no user of its own and nothing to
  read, which systemd ends when it runs too long or too large.
- The service connects with `std::os::unix::net::UnixStream` with read and
  write timeouts. Its unit already allows `AF_UNIX`.

**In development, tests and CI** on macOS, Windows and Linux, the service
starts the same binary as a child: `std::process::Command`, environment
cleared, standard input and output piped, killed after 10 s. Same protocol,
same refusals.

**What this gives:**
- a memory-corruption bug in the encoder, the checksum crates or the
  decoder reaches no secret;
- a hang or a runaway allocation ends with the process;
- the service checks the answer's framing and bounds (sizes, the PNG
  master's signature and IHDR, the AVIF's top-level boxes), **computes the
  master's SHA-256 itself**, and stores the answer. A worker therefore
  cannot choose the digest that reports and blocks key on.

**What it cannot stop.** A worker that an exploit took over still chooses
the bytes Central serves. The checks above validate structure, not content,
so such bytes would reach every signed-in browser. They reach it as
`image/avif` or `image/png` with `nosniff`, a sandbox CSP and CORP, where
only the browser's own image decoders read them. In-process conversion has
the same exposure, and the database password besides (Q5).

**What it costs:** a unit pair and its operations notes, the protocol and
its tests, and about a millisecond to start a process per upload.

**What it does not do:** on Windows and macOS it is only a process
boundary, without the systemd sandbox. That is acceptable, since production
is Linux.

### 6.3 What the owner accepts with this

- the packages of §5.1;
- the gate changes of §5.4;
- the web-sys features and the CSP change of §6.1;
- the worker units of §6.2.
