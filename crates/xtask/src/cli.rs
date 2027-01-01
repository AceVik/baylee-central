//! The command line: `cargo xtask <task> [flag]`, nothing else.

use crate::fail::{Fail, Result};
pub use crate::postgres::Scope as PostgresScope;
use crate::{
    cards_ingest, chrono_scope, crypto_scope, deploy_test, dev_site, docs, gate, league_decks,
    package, pgo, pictures, policy, postgres, secrets, security_audio, site, smoke, wasm,
    workspace,
};

/// What to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// fmt, the policy with its compiler probe, the documentation check,
    /// clippy, the tests, the doc tests and the release build.
    Gate {
        /// Only what the Baylee client links (and these tasks): clippy, the
        /// tests and the doc tests, without the release build.
        client: bool,
    },
    /// The exact source and dependency bounds for the bigint advisory.
    CryptoScope,
    /// The bound of the `chrono` advisory's exception: in the lock file
    /// only, in no build.
    ChronoScope,
    /// Whether every page and section that is named exists.
    Docs {
        /// The check's own command line.
        args: Vec<String>,
    },
    /// The code policy.
    Policy {
        /// Also check that rustc rejects unsafe code under the forbid lint.
        compiler_probe: bool,
    },
    /// The `PostgreSQL` integration fixture.
    Postgres {
        /// Fail on purpose once the fixture is up, to prove its cleanup.
        exercise_failure: bool,
        /// All suites, store regressions, or only expedition authority.
        scope: PostgresScope,
    },
    /// The development listener smoke test.
    Smoke {
        /// Fail on purpose once the listener is up, to prove its cleanup.
        exercise_failure: bool,
    },
    /// The secret scan of the tree and its history.
    Secrets,
    /// `central-web-crypto`'s WebAssembly module and glue for the website.
    Wasm {
        /// Compare a fresh build with the committed files instead of writing them.
        check: bool,
    },
    /// The website's assets: the islands' WebAssembly, styles, scripts,
    /// fonts and pictures under hashed names, into `target/site`.
    Site,
    /// Local loopback development runner for Central, the website and the
    /// proxy on `http://127.0.0.1:28794`.
    DevSite,
    /// Imports Scryfall's `all-cards` catalog into the local `dev-site` Postgres.
    CardsIngest {
        /// Optional path to an existing Scryfall `.jsonl` or `.jsonl.gz` bulk file.
        bulk_path: Option<String>,
    },
    /// The upper leagues' decks as plans for `--ai-players-stdin`.
    LeagueDecks {
        /// The directory with the deck lists.
        from: String,
    },
    /// The site's pictures from their originals in a Baylee checkout.
    Pictures {
        /// The pictures to make; none: every one of the list.
        names: Vec<String>,
    },
    /// Synthesizes `/security` narrated `.opus` clips and step-sync `cues.json`
    /// manifests via `ElevenLabs` `eleven_v4`.
    SecurityAudio(security_audio::Options),
    /// The profile-guided `FatLTO` (`x86-64-v3`) build of the production
    /// servers: training, the check that the profile took, and a measurement.
    Pgo(pgo::Options),
    /// The package a server installs a release from, tried and unsigned.
    Package(package::Options),
    /// The staging builder and machine.
    Staging(String),
    /// The installer of releases on a throwaway server with systemd: every
    /// scene, or those whose name holds this.
    DeployTest(String),
    /// Every scene with the programs from this run's release build.
    DeployPrebuilt,
}

/// How to call it.
pub const USAGE: &str = "usage: cargo xtask <task>

tasks:
  crypto-scope                 verify the reviewed Ristretto advisory scope
  chrono-scope                 verify chrono is in Cargo.lock only, in no build
  gate [--client]               fmt, policy, docs, clippy, tests, doc tests, release build;
                                --client: only the client's crates, no release build
  docs <check | fix | known>    every page and section named in documents and code exists;
                                rewrites them after a move (docs --help)
  policy [--compiler-probe]     the code policy: unsafe, native sources, links, dependencies
  postgres [--prebuilt | --exercise-failure | --store-only | --advent-only | --tower-only | --tower-access-only | --tower-awards-only | --web-play-only | --page-only | --devices-only | --ai-only | --replicas-only | --administration-only] the PostgreSQL integration fixture (needs Docker and OpenSSL)
  smoke [--exercise-failure]    the development listener smoke test (build --release first)
  secrets                       the secret scan of the tree and the full history (pinned gitleaks)
  wasm [--check]                the website's WebAssembly crypto and glue (crates/central-web/crypto)
  site                          the website's assets into target/site (BAYLEE_SRC: screenshots)
  dev-site                      run local Central + website stack on http://127.0.0.1:28794
  cards-ingest [bulk-path]      import Scryfall's all-cards catalog into local dev-site PostgreSQL
  league-decks <directory>      write the upper leagues' decks as plans for the operator's command
  pictures [name …]             the site's pictures (AVIF, WebP) from their originals (needs BAYLEE_SRC,
                                ffmpeg and avifenc)
  security-audio [--lang <list>] [--voice-id <id>] [--dry-run] [--force]
                                synthesize /security audio clips + cues.json via ElevenLabs v4 (reads ELEVENLABS_API_KEY from env)
  pgo [--out <dir>] [--target-cpu <cpu>] [--profile-only | --profile-use <file>] [--compare]
                                train the website, the picture worker and central-service (needs Docker
                                and OpenSSL), build all three from the profile (FatLTO), check that
                                the profile took;
                                --compare: measure against a build without a profile
  package --tag <tag> --programs <dir> --site <dir> --out <new dir> [--before <dir>] [--run <text>]
                                the package a server installs a release from, unsigned: tried on a
                                throwaway PostgreSQL (needs Docker and OpenSSL), and back on the
                                release before
  staging push|status|key      deploy committed HEAD, show what runs or print the staging public key
  deploy-test [--prebuilt | part of a name]  the installer of releases (central-deploy) through updates, refusals and
                                accidents, on a throwaway server with systemd (needs Docker)";

fn parse_package(flags: &[String]) -> Result<Task> {
    let usage = || Fail::new(USAGE);
    let mut options = package::Options::default();
    for pair in flags.chunks(2) {
        let [flag, value] = pair else {
            return Err(usage());
        };
        let value = value.clone();
        match flag.as_str() {
            "--tag" => options.tag = value,
            "--programs" => options.programs = value,
            "--site" => options.site = value,
            "--out" => options.out = value,
            "--before" => options.before = Some(value),
            "--run" => options.run = value,
            _ => return Err(usage()),
        }
    }
    let needed = [&options.tag, &options.programs, &options.site, &options.out];
    if needed.iter().any(|value| value.is_empty()) {
        return Err(usage());
    }
    Ok(Task::Package(options))
}

fn parse_pgo(flags: &[String]) -> Result<Task> {
    let usage = || Fail::new(USAGE);
    let mut opts = pgo::Options::default();
    let mut at = 0;
    while at < flags.len() {
        let arg = flags[at].as_str();
        match arg {
            "--profile-only" => {
                opts.profile_only = true;
                at += 1;
            }
            "--compare" => {
                opts.compare = true;
                at += 1;
            }
            "--profile-use" => {
                let raw = flags.get(at + 1).ok_or_else(usage)?;
                if !pgo::valid_out_dir(raw) {
                    return Err(Fail::new("invalid PGO profile path"));
                }
                opts.profile_use = Some(raw.clone());
                at += 2;
            }
            "--out" => {
                let raw = flags.get(at + 1).ok_or_else(usage)?;
                if !pgo::valid_out_dir(raw) {
                    return Err(Fail::new("invalid PGO output directory"));
                }
                opts.out.clone_from(raw);
                at += 2;
            }
            "--target-cpu" => {
                let raw = flags.get(at + 1).ok_or_else(usage)?;
                if !pgo::valid_target_cpu(raw) {
                    return Err(Fail::new("invalid --target-cpu value"));
                }
                opts.target_cpu.clone_from(raw);
                at += 2;
            }
            _ => {
                if let Some(raw) = arg.strip_prefix("--out=") {
                    if !pgo::valid_out_dir(raw) {
                        return Err(Fail::new("invalid PGO output directory"));
                    }
                    raw.clone_into(&mut opts.out);
                    at += 1;
                } else if let Some(raw) = arg.strip_prefix("--target-cpu=") {
                    if !pgo::valid_target_cpu(raw) {
                        return Err(Fail::new("invalid --target-cpu value"));
                    }
                    raw.clone_into(&mut opts.target_cpu);
                    at += 1;
                } else if let Some(raw) = arg.strip_prefix("--profile-use=") {
                    if !pgo::valid_out_dir(raw) {
                        return Err(Fail::new("invalid PGO profile path"));
                    }
                    opts.profile_use = Some(raw.to_owned());
                    at += 1;
                } else {
                    return Err(usage());
                }
            }
        }
    }
    if opts.profile_only && opts.profile_use.is_some() {
        return Err(Fail::new(
            "--profile-only trains a profile and --profile-use builds from one: choose one",
        ));
    }
    Ok(Task::Pgo(opts))
}

fn parse_security_audio(flags: &[String]) -> Result<Task> {
    let usage = || Fail::new(USAGE);
    let mut opts = security_audio::Options::default();
    let mut at = 0;
    while at < flags.len() {
        let arg = flags[at].as_str();
        match arg {
            "--dry-run" => {
                opts.dry_run = true;
                at += 1;
            }
            "--force" => {
                opts.force = true;
                at += 1;
            }
            "--lang" => {
                let raw = flags.get(at + 1).ok_or_else(usage)?;
                security_audio::push_langs(&mut opts.langs, raw)?;
                at += 2;
            }
            "--voice-id" => {
                let raw = flags.get(at + 1).ok_or_else(usage)?;
                if !security_audio::valid_voice_id(raw) {
                    return Err(Fail::new("invalid ElevenLabs voice ID"));
                }
                opts.voice_id = Some(raw.to_owned());
                at += 2;
            }
            _ => {
                if let Some(raw) = arg.strip_prefix("--lang=") {
                    security_audio::push_langs(&mut opts.langs, raw)?;
                    at += 1;
                } else if let Some(raw) = arg.strip_prefix("--voice-id=") {
                    if !security_audio::valid_voice_id(raw) {
                        return Err(Fail::new("invalid ElevenLabs voice ID"));
                    }
                    opts.voice_id = Some(raw.to_owned());
                    at += 1;
                } else {
                    return Err(usage());
                }
            }
        }
    }
    Ok(Task::SecurityAudio(opts))
}

/// The PostgreSQL fixture and how much of it `flag` names.
fn parse_postgres(flag: Option<&str>) -> Result<Task> {
    let scope = match flag {
        None | Some("--exercise-failure") => postgres::Scope::All,
        Some("--prebuilt") => postgres::Scope::Prebuilt,
        Some("--advent-only") => postgres::Scope::Advent,
        Some("--tower-only") => postgres::Scope::Tower,
        Some("--tower-access-only") => postgres::Scope::TowerAccess,
        Some("--tower-awards-only") => postgres::Scope::TowerAwards,
        Some("--web-play-only") => postgres::Scope::WebPlay,
        Some("--page-only") => postgres::Scope::Page,
        Some("--devices-only") => postgres::Scope::Devices,
        Some("--ai-only") => postgres::Scope::AiPlayers,
        Some("--replicas-only") => postgres::Scope::Replicas,
        Some("--administration-only") => postgres::Scope::Administration,
        Some("--store-only") => postgres::Scope::Store,
        Some(_) => return Err(Fail::new(USAGE)),
    };
    Ok(Task::Postgres {
        exercise_failure: flag == Some("--exercise-failure"),
        scope,
    })
}

/// The task `args` name.
///
/// # Errors
/// An unknown task, an unknown flag, or more than one flag: the usage.
pub fn parse(args: &[String]) -> Result<Task> {
    let usage = || Fail::new(USAGE);
    let (task, flags) = args.split_first().ok_or_else(usage)?;
    if task == "security-audio" {
        return parse_security_audio(flags);
    }
    if task == "pgo" {
        return parse_pgo(flags);
    }
    if task == "package" {
        return parse_package(flags);
    }
    if task == "docs" {
        return Ok(Task::Docs {
            args: flags.to_vec(),
        });
    }
    if task == "pictures" && !flags.iter().any(|flag| flag.starts_with('-')) {
        return Ok(Task::Pictures {
            names: flags.to_vec(),
        });
    }
    let flag = match flags {
        [] => None,
        [one] => Some(one.as_str()),
        _ => return Err(usage()),
    };
    match (task.as_str(), flag) {
        ("gate", None) => Ok(Task::Gate { client: false }),
        ("gate", Some("--client")) => Ok(Task::Gate { client: true }),
        ("crypto-scope", None) => Ok(Task::CryptoScope),
        ("staging", Some(which @ ("push" | "status" | "key"))) => Ok(Task::Staging(which.into())),
        ("deploy-test", Some("--prebuilt")) => Ok(Task::DeployPrebuilt),
        ("deploy-test", part) if !part.is_some_and(|part| part.starts_with('-')) => {
            Ok(Task::DeployTest(part.unwrap_or_default().to_owned()))
        }
        ("chrono-scope", None) => Ok(Task::ChronoScope),
        ("policy", None) => Ok(Task::Policy {
            compiler_probe: false,
        }),
        ("policy", Some("--compiler-probe")) => Ok(Task::Policy {
            compiler_probe: true,
        }),
        ("postgres", flag) => parse_postgres(flag),
        ("smoke", None) => Ok(Task::Smoke {
            exercise_failure: false,
        }),
        ("smoke", Some("--exercise-failure")) => Ok(Task::Smoke {
            exercise_failure: true,
        }),
        ("secrets", None) => Ok(Task::Secrets),
        ("wasm", None) => Ok(Task::Wasm { check: false }),
        ("wasm", Some("--check")) => Ok(Task::Wasm { check: true }),
        ("site", None) => Ok(Task::Site),
        ("dev-site", None) => Ok(Task::DevSite),
        ("cards-ingest", None) => Ok(Task::CardsIngest { bulk_path: None }),
        ("league-decks", Some(from)) => Ok(Task::LeagueDecks {
            from: from.to_owned(),
        }),
        ("cards-ingest", Some(path)) => Ok(Task::CardsIngest {
            bulk_path: Some(path.to_owned()),
        }),
        _ => Err(usage()),
    }
}

/// Runs the task `args` name, printing what passed.
///
/// # Errors
/// The first step that fails, as a fixed sentence.
pub fn run(args: &[String]) -> Result<()> {
    let root = workspace::root()?;
    // Private commands of the builder's copy, with no machine selection.
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["staging-public", path] => return package::quick::public(path),
        ["staging-pack", head, path] => return package::quick::build(&root, head, path),
        ["staging-trial", head] => return package::quick::try_build(&root, head),
        _ => {}
    }
    let task = parse(args)?;
    match task {
        Task::Gate { client } => gate::run(&root, client),
        Task::CryptoScope => crypto_scope::check(&root),
        Task::ChronoScope => chrono_scope::check(&root),
        Task::Docs { args } => docs::run(&root, &args),
        Task::Policy { compiler_probe } => {
            policy::check(&root, compiler_probe)?;
            println!("{}", policy::PASSED);
            Ok(())
        }
        Task::Postgres {
            exercise_failure,
            scope,
        } => postgres::run(&root, exercise_failure, scope),
        Task::Smoke { exercise_failure } => smoke::run(&root, exercise_failure),
        Task::Secrets => secrets::run(&root),
        Task::Wasm { check } => wasm::run(&root, check),
        Task::Site => site::run(&root),
        Task::DevSite => dev_site::run(&root),
        Task::LeagueDecks { from } => league_decks::run(&root, &from),
        Task::Pictures { names } => pictures::run(&root, &names),
        Task::CardsIngest { bulk_path } => cards_ingest::run(&root, bulk_path.as_deref()),
        Task::SecurityAudio(options) => security_audio::run(&root, &options),
        Task::Pgo(options) => pgo::run(&root, &options),
        Task::Package(options) => package::run(&root, &options),
        Task::Staging(which) => crate::staging::run(&root, &which),
        Task::DeployTest(part) => deploy_test::run(&root, Some(&part)),
        Task::DeployPrebuilt => deploy_test::run(&root, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_security_audio_flags() {
        let parsed = parse(&vec_args(&[
            "security-audio",
            "--lang",
            "en,de",
            "--voice-id=nPczCjzI2devNBz1zQrb",
            "--dry-run",
            "--force",
        ]))
        .expect("valid security-audio args");
        assert_eq!(
            parsed,
            Task::SecurityAudio(security_audio::Options {
                langs: vec!["en".to_owned(), "de".to_owned()],
                voice_id: Some("nPczCjzI2devNBz1zQrb".to_owned()),
                dry_run: true,
                force: true,
            })
        );
        assert!(parse(&vec_args(&["security-audio", "--api-key", "secret"])).is_err());
        assert!(parse(&vec_args(&["security-audio", "--lang", "xx"])).is_err());
        assert!(parse(&vec_args(&["security-audio", "--voice-id", "../bad"])).is_err());
    }

    #[test]
    fn parses_pgo_flags() {
        let parsed = parse(&vec_args(&[
            "pgo",
            "--out",
            "target/pgo-custom",
            "--target-cpu=x86-64-v3",
            "--profile-only",
        ]))
        .expect("valid pgo args");
        assert_eq!(
            parsed,
            Task::Pgo(pgo::Options {
                out: "target/pgo-custom".to_owned(),
                target_cpu: "x86-64-v3".to_owned(),
                profile_only: true,
                profile_use: None,
                compare: false,
            })
        );
        assert_eq!(
            parse(&vec_args(&[
                "pgo",
                "--profile-use",
                "target/pgo-release/central.profdata",
                "--compare",
            ]))
            .expect("valid pgo args"),
            Task::Pgo(pgo::Options {
                profile_use: Some("target/pgo-release/central.profdata".to_owned()),
                compare: true,
                ..pgo::Options::default()
            })
        );
        assert_eq!(
            parse(&vec_args(&["pgo", "--profile-use=p.profdata"])).expect("valid pgo args"),
            Task::Pgo(pgo::Options {
                profile_use: Some("p.profdata".to_owned()),
                ..pgo::Options::default()
            })
        );
        assert!(parse(&vec_args(&["pgo", "--target-cpu", "bad cpu"])).is_err());
        assert!(parse(&vec_args(&["pgo", "--profile-use"])).is_err());
        assert!(
            parse(&vec_args(&[
                "pgo",
                "--profile-only",
                "--profile-use",
                "p.profdata"
            ]))
            .is_err()
        );
    }
}
