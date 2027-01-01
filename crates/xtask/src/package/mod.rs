//! `cargo xtask package`: the package a server installs a release from
//! (`crates/central-package`, `docs/operations.md` §"Updates from signed
//! packages"), out of programs that are built already.
//!
//! The steps, each of which stops the task when it fails:
//!
//! 1. The programs, `ops/grants.sql`, `ops/no-rights.sql` and the website's
//!    assets go into one folder.
//! 2. The release is tried ([`trial`]) on a throwaway PostgreSQL: it has to
//!    migrate and start on the database of the release before, and to answer
//!    as this commit. Whether that release then runs on again is what the
//!    manifest says about the way back; a no is no failure.
//! 3. The commits it holds are read from git, whose history must be whole.
//! 4. Payload and manifest are written, and `summary.md`, whose first line says
//!    whether there is a way back.
//!
//! Nothing is signed here: the job that has the key compiles nothing.

pub(crate) mod quick;
mod trial;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use central_package::manifest::{GRANTS, NO_RIGHTS, PROGRAMS, SITE};
use central_package::pack::{About, pack};
use central_package::{Keys, Manifest, Names, Refused, Signed, is_commit, keys, payload};

use crate::fail::{Fail, OrFail, Result};
use crate::process;

/// Command options for `cargo xtask package`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// The release's tag.
    pub tag: String,
    /// The folder with the four programs.
    pub programs: String,
    /// The website's assets (`cargo xtask site`).
    pub site: String,
    /// The package of the release before: its three files.
    pub before: Option<String>,
    /// The workflow run, for a person to look up.
    pub run: String,
    /// Where payload, manifest and summary go: a new folder.
    pub out: String,
}

pub(super) fn run(root: &Path, options: &Options) -> Result<()> {
    Names::of(&options.tag).map_err(|why| told(&why))?;
    let out = root.join(&options.out);
    fs::create_dir_all(out.parent().or_fail("--out has no parent")?)
        .or_fail("The package's folder could not be made")?;
    fs::create_dir(&out).or_fail("--out must not exist yet")?;
    let files = out.join("files");
    stage(root, options, &files)?;
    let before = match &options.before {
        Some(folder) => {
            let keys = Keys::parse(keys::RECORDED).map_err(|why| told(&why))?;
            let verified = before(&root.join(folder), &out.join("before"), &keys)?;
            if let Err(why) = &verified {
                return Err(Fail::new(format!(
                    "the previous package cannot supply a fixture: {why}"
                )));
            }
            verified
        }
        None => Err("there is no release before with a package".to_owned()),
    };

    let contains = commits(root)?;
    let commit = contains.first().or_fail("git names no commit")?.clone();
    if let Ok(before) = &before
        && !contains.contains(&before.manifest.commit)
    {
        return Err(Fail::new(format!(
            "{} does not hold the release before, {}",
            options.tag, before.manifest.tag
        )));
    }
    let service = files.join("central-service");
    let (migrations, one_way) = migrations(&service)?;
    let back = trial::run(root, &files, &commit, &before, &migrations, &one_way)?;

    let back = back.and_then(|()| before.as_ref().map_err(Clone::clone));
    let summary = summary(&options.tag, &commit, &back);
    fs::write(out.join("summary.md"), &summary).or_fail("The summary could not be written")?;
    let (_, manifest) = pack(
        &files,
        About {
            tag: options.tag.clone(),
            run: options.run.clone(),
            rustc: first_line(Command::new("rustc").arg("--version"))?,
            glibc: first_line(Command::new("getconf").arg("GNU_LIBC_VERSION"))?
                .trim_start_matches("glibc ")
                .to_owned(),
            migrations,
            back_to: back.ok().map(|before| before.manifest.commit.clone()),
            pictures: None,
            contains,
        },
        &out,
    )
    .map_err(|why| told(&why))?;
    for left in [files, out.join("before")] {
        if left.exists() {
            fs::remove_dir_all(left).or_fail("The staged files could not be removed")?;
        }
    }
    println!("{summary}");
    println!(
        "Packed {} files, {} bytes, {} commits.",
        manifest.files.len(),
        manifest.payload.size,
        manifest.contains.len()
    );
    Ok(())
}

fn told(why: &Refused) -> Fail {
    Fail::new(why.to_string())
}

/// The release before this one: its manifest and where its files are.
struct Before {
    manifest: Manifest,
    files: PathBuf,
}

/// Checks the package in `folder` as a server does and unpacks it to `to`. One
/// that fails verification cannot supply a migration fixture.
fn before(folder: &Path, to: &Path, keys: &Keys) -> Result<std::result::Result<Before, String>> {
    let named = |end: &str| -> Result<PathBuf> {
        fs::read_dir(folder)
            .or_fail("The release before is not there")?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .find(|path| path.to_string_lossy().ends_with(end))
            .or_fail("The release before lacks a file of its package")
    };
    let read = |end: &str| fs::read(named(end)?).or_fail("The release before does not read");
    let (manifest, signature) = (read(".manifest.json")?, read(".manifest.json.sig")?);
    let packed = named(".payload.gz")?;
    let opened = Signed::open(manifest, signature, keys).and_then(|signed| {
        Names::of(&signed.manifest.tag)?;
        payload::unpack(&packed, &signed.manifest, to).map(|()| signed)
    });
    Ok(match opened {
        Ok(signed) => Ok(Before {
            manifest: signed.manifest,
            files: to.to_owned(),
        }),
        Err(why) => Err(format!("the release before is refused here ({why})")),
    })
}

/// Everything the package holds, in one folder.
fn stage(root: &Path, options: &Options, files: &Path) -> Result<()> {
    let failure = "The package's files could not be put together";
    fs::create_dir(files).or_fail(failure)?;
    for program in PROGRAMS {
        let from = root.join(&options.programs).join(program);
        if !from.is_file() {
            return Err(Fail::new(format!("{program} is not built")));
        }
        fs::copy(from, files.join(program)).or_fail(failure)?;
    }
    for sql in [GRANTS, NO_RIGHTS] {
        fs::copy(root.join("ops").join(sql), files.join(sql)).or_fail(failure)?;
    }
    copy_tree(&root.join(&options.site), &files.join(SITE))
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let failure = "The website's assets could not be copied";
    fs::create_dir(to).or_fail(failure)?;
    for entry in fs::read_dir(from).or_fail("The website's assets are not built")? {
        let entry = entry.or_fail(failure)?;
        let to = to.join(entry.file_name());
        if entry.file_type().or_fail(failure)?.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to).or_fail(failure)?;
        }
    }
    Ok(())
}

/// Every commit the checkout's holds, its own first. A shallow clone would
/// leave out the ones a server has installed.
fn commits(root: &Path) -> Result<Vec<String>> {
    let git = |args: &[&str]| -> Result<String> {
        let mut command = Command::new("git");
        command.arg("-C").arg(root).args(args);
        let output = process::capture(&mut command, "git could not be asked")?;
        if !output.status.success() {
            return Err(Fail::new("git could not name the commits"));
        }
        String::from_utf8(output.stdout).or_fail("git's answer does not read")
    };
    if git(&["rev-parse", "--is-shallow-repository"])?.trim() != "false" {
        return Err(Fail::new(
            "The checkout is shallow: the package must name every commit it holds",
        ));
    }
    let commits: Vec<String> = git(&["--no-replace-objects", "rev-list", "HEAD"])?
        .lines()
        .map(str::to_owned)
        .collect();
    if commits.iter().all(|commit| is_commit(commit)) {
        Ok(commits)
    } else {
        Err(Fail::new("git's commits do not read"))
    }
}

/// The service's migrations, and those without a way back, as it names them.
fn migrations(service: &Path) -> Result<(Vec<String>, Vec<String>)> {
    let failure = "central-service does not name its migrations";
    let said = process::capture(Command::new(service).arg("--migrations"), failure)?;
    let said: serde_json::Value = serde_json::from_slice(&said.stdout).or_fail(failure)?;
    let names = |key: &str| -> Result<Vec<String>> {
        said[key]
            .as_array()
            .or_fail(failure)?
            .iter()
            .map(|name| name.as_str().map(str::to_owned).or_fail(failure))
            .collect()
    };
    Ok((names("migrations")?, names("one_way")?))
}

fn first_line(command: &mut Command) -> Result<String> {
    let failure = "The build machine does not name its tools";
    let said = process::capture(command, failure)?;
    let said = String::from_utf8(said.stdout).or_fail(failure)?;
    Ok(said.lines().next().or_fail(failure)?.trim().to_owned())
}

/// The release job's summary. Its first line is what the owner has to see
/// before approving the signature.
fn summary(tag: &str, commit: &str, back: &std::result::Result<&Before, String>) -> String {
    let first = match back {
        Ok(before) => format!(
            "**Way back: yes**, to {}. If {tag} does not start, the server goes back to it by itself.",
            before.manifest.tag
        ),
        Err(why) => format!(
            "**No way back**: {why}. If {tag} does not start after its migrations, Central stands \
             still until a person restores the dump or publishes a corrected release."
        ),
    };
    format!("{first}\n\nCommit `{commit}`.\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::owned::OwnedDir;

    #[test]
    fn the_first_line_says_whether_there_is_a_way_back() {
        let said = summary("v1", "c", &Err("a migration drops a table".into()));
        assert!(said.starts_with("**No way back**: a migration drops a table."));
    }

    /// Signed with a key that is recorded no more: no fault of the release that
    /// is packed, which may be the one that replaces it.
    #[test]
    fn a_release_before_that_is_refused_is_no_way_back() {
        let folder = OwnedDir::new("central-package-before-").unwrap();
        let write = |name: &str, text: &[u8]| fs::write(folder.path().join(name), text).unwrap();
        let to = folder.path().join("to");
        // Two keys made up for this test.
        let new = keys::signing_key("AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=").unwrap();
        let recorded = Keys::parse(&keys::public_text(&new)).unwrap();
        write("a.manifest.json", b"{}");
        assert!(before(folder.path(), &to, &recorded).is_err());
        write(
            "a.manifest.json.sig",
            keys::sign_fixture(1, b"{}").as_bytes(),
        );
        write("a.payload.gz", b"");
        let refused = before(folder.path(), &to, &recorded).unwrap();
        let why = refused.err().unwrap();
        assert!(why.contains("no trusted key signed"), "{why}");
        assert!(!to.exists());
        folder.remove().unwrap();
    }
}
