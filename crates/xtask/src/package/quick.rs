//! Builder operations. Neither a release tag nor a profile is needed.
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use super::{About, Options, commits, first_line, migrations, pack, stage, told, trial};
use crate::fail::{Fail, OrFail, Result, after_cleanup};
use crate::{pgo::service::Rig, postgres::Database, site, wasm};
use central_package::{Signed, keys::Staging};

pub(crate) fn public(path: &str) -> Result<()> {
    let key = Staging::read(Path::new(path)).map_err(|why| told(&why))?;
    println!("# the staging key: for staging machines only, never on a live server");
    println!("{}", key.public());
    Ok(())
}

pub(crate) fn build(root: &Path, head: &str, path: &str) -> Result<()> {
    let key = Staging::read(Path::new(path)).map_err(|why| told(&why))?;
    let target = wasm::target_dir(root);
    let at = Instant::now();
    if website(root, &target)? {
        println!("STEP website files {:.1}", at.elapsed().as_secs_f64());
    } else {
        println!("STEP website files (unchanged) 0");
    }
    let at = Instant::now();
    let contains = commits(root)?;
    if contains.first().is_none_or(|commit| commit != head) {
        return Err(Fail::new("the builder has a different commit"));
    }
    clean(root)?;
    let dir = target.join("staging");
    if dir.exists() {
        fs::remove_dir_all(&dir).or_fail("cannot clear the previous staging package")?;
    }
    let out = dir.join("out");
    let files = dir.join("files");
    fs::create_dir_all(&out).or_fail("cannot make the package folder")?;
    let options = Options {
        programs: target
            .join("quick")
            .to_str()
            .or_fail("invalid target")?
            .into(),
        site: target
            .join("site")
            .to_str()
            .or_fail("invalid target")?
            .into(),
        ..Options::default()
    };
    stage(root, &options, &files)?;
    let (migrations, _) = migrations(&files.join("central-service"))?;
    sign_package(&files, &out, &key, head, migrations, contains)?;
    println!("STEP pack and sign {:.1}", at.elapsed().as_secs_f64());
    Ok(())
}

pub(crate) fn sign_package(
    files: &Path,
    out: &Path,
    key: &Staging,
    head: &str,
    migrations: Vec<String>,
    contains: Vec<String>,
) -> Result<central_package::Names> {
    let version = include_str!("../../../central-service/Cargo.toml")
        .lines()
        .find_map(|s| s.strip_prefix("version = \"")?.strip_suffix('"'))
        .or_fail("no central-service version")?;
    let (names, _) = pack(
        files,
        About {
            tag: format!("v{version}+quick.{head}"),
            rustc: first_line(Command::new("rustc").arg("--version"))?,
            glibc: first_line(Command::new("getconf").arg("GNU_LIBC_VERSION"))?
                .trim_start_matches("glibc ")
                .into(),
            migrations,
            contains,
            ..About::default()
        },
        out,
    )
    .map_err(|why| told(&why))?;
    let bytes = fs::read(out.join(&names.manifest)).or_fail("cannot read the manifest")?;
    let signature = key
        .sign(&bytes, head)
        .map_err(|why| told(&why))?
        .into_bytes();
    let keys = central_package::Keys::parse(&key.public()).map_err(|why| told(&why))?;
    let signed = Signed::open(bytes, signature, &keys).map_err(|why| told(&why))?;
    fs::write(out.join(&names.signature), signed.signature)
        .or_fail("cannot write the signature")?;
    Ok(names)
}

fn clean(root: &Path) -> Result<()> {
    let status = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain"])
        .output()
        .or_fail("git status failed")?;
    if !status.status.success() || !status.stdout.is_empty() {
        return Err(Fail::new("the builder's checkout is not clean"));
    }
    Ok(())
}

/// The browser modules depend on the web crate, its API and the legal
/// pages. The asset task also reads the lockfile for the browser notices.
pub(crate) fn inputs(root: &Path) -> Result<String> {
    let output = Command::new("git")
        .current_dir(root)
        .args([
            "ls-tree",
            "-r",
            "-z",
            "HEAD",
            "--",
            "Cargo.toml",
            "Cargo.lock",
            ".cargo/config.toml",
            "rust-toolchain.toml",
            "legal/terms.en.md",
            "legal/terms.de.md",
            "crates/central-api/src",
            "crates/central-api/Cargo.toml",
            "crates/central-api/build.rs",
            "crates/central-web/Cargo.toml",
            "crates/central-web/build.rs",
            "crates/central-web/src",
            "crates/central-web/assets",
            "crates/central-web/crypto",
            "crates/central-web/js",
            "crates/central-web/locales",
            "crates/central-web/static/audio/security",
            "crates/central-web/style",
            "crates/central-web-islands",
            "crates/xtask/src/site.rs",
            "crates/xtask/src/wasm.rs",
        ])
        .output()
        .or_fail("cannot list the website inputs")?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(Fail::new("no website inputs"));
    }
    central_package::payload::digest(output.stdout.as_slice())
        .map(|(hash, _)| hash)
        .or_fail("cannot hash website inputs")
}

pub(crate) fn website(root: &Path, target: &Path) -> Result<bool> {
    let stamp = target.join("staging-site-inputs");
    let tree = inputs(root)?;
    if target.join("site/manifest.json").is_file()
        && fs::read_to_string(&stamp).ok().as_ref() == Some(&tree)
    {
        // The footer still names this commit, even if all assets are unchanged.
        let manifest = target.join("site/manifest.json");
        let failure = "cannot refresh the website manifest";
        let bytes = fs::read(&manifest).or_fail(failure)?;
        let mut data: serde_json::Value = serde_json::from_slice(&bytes).or_fail(failure)?;
        let files = serde_json::from_value(data["files"].take()).or_fail(failure)?;
        let fresh = serde_json::json!({"files": files, "build": site::build(root, &files)});
        let temp = target.join("staging-manifest.new");
        fs::write(&temp, format!("{fresh:#}\n")).or_fail(failure)?;
        fs::rename(temp, manifest).or_fail(failure)?;
        return Ok(false);
    }
    // A cut while rebuilding must invalidate the previous stamp too.
    if stamp.exists() {
        fs::remove_file(&stamp).or_fail("cannot clear the website stamp")?;
    }
    site::run(root)?;
    fs::write(stamp, tree).or_fail("cannot write the website stamp")?;
    Ok(true)
}

pub(crate) fn try_build(root: &Path, head: &str) -> Result<()> {
    let Some(database) = Database::quick()? else {
        println!("SKIPPED: no Docker or local PostgreSQL 18 for the trial");
        return Ok(());
    };
    let target = wasm::target_dir(root);
    let files = target.join("staging/files");
    let service = files.join("central-service");
    let grants = files.join("grants.sql");
    let rig = Rig::with_database(&grants, &service, None, database)?;
    let played = rig
        .adopt(&grants, &service)
        .and_then(|()| {
            trial::evening(
                &target.join("quick/central-load"),
                &rig,
                &service,
                Some(head),
            )
        })
        .map(|_| ());
    after_cleanup(played, rig.clean())?;
    println!("trial passed");
    Ok(())
}
