//! The manifest: everything a package says about itself.

use crate::{Keys, Refused, is_commit, is_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a manifest says it is.
pub const KIND: &str = "baylee-central-package";
/// The layout this program reads. A field that an older installer may pass
/// over is added without a new number; one it must not pass over gets one, and
/// then every older installer refuses the package.
pub const SCHEMA: u32 = 1;
/// Whose release it is.
pub const REPOSITORY: &str = "AceVik/baylee-central";
/// What the programs run on.
pub const TARGET: &str = "x86_64-unknown-linux-gnu";
/// The processor level they are built for.
pub const CPU: &str = "x86-64-v3";

/// The service.
pub const SERVICE: &str = "central-service";
/// The website.
pub const WEB: &str = "central-web";
/// The picture worker.
pub const WORKER: &str = "central-picture-worker";
/// The installer.
pub const INSTALLER: &str = "central-deploy";
/// The runtime role's rights.
pub const GRANTS: &str = "grants.sql";
/// What takes every right from the runtime again before a release goes back to
/// the one before it. That one cannot know what it has to take.
pub const NO_RIGHTS: &str = "no-rights.sql";
/// The website's files.
pub const SITE: &str = "site";
/// The one of them that names the others.
const SITE_LIST: &str = "site/manifest.json";
/// The programs of a package, each marked to run.
pub const PROGRAMS: [&str; 4] = [SERVICE, WEB, WORKER, INSTALLER];

/// The most bytes of a manifest: a commit takes 43, a file about 200.
pub const MOST_MANIFEST: u64 = 4 << 20;
/// The most bytes of a signature file.
pub const MOST_SIGNATURE: u64 = 256;
/// The most bytes of a payload, and of what is in it.
pub const MOST_BYTES: u64 = 2 << 30;
/// The most files of a package.
const MOST_FILES: usize = 8192;
/// The most parts of a path and the most bytes of one.
const MOST_DEPTH: usize = 8;
const MOST_PART: usize = 128;

/// A whole file by its size and hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blob {
    /// Its name.
    pub name: String,
    /// Its SHA-256 in lowercase hexadecimal digits.
    pub sha256: String,
    /// Its size in bytes.
    pub size: u64,
}

/// One file of the package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// Where it lies in the package.
    pub path: String,
    /// Its SHA-256 in lowercase hexadecimal digits.
    pub sha256: String,
    /// Its size in bytes.
    pub size: u64,
    /// Whether it is a program.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run: bool,
}

/// What a package says about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// [`KIND`].
    pub kind: String,
    /// [`SCHEMA`].
    pub schema: u32,
    /// [`REPOSITORY`].
    pub repository: String,
    /// The release's tag.
    pub tag: String,
    /// The tag's commit.
    pub commit: String,
    /// The workflow run that built it, for a person to look up.
    pub run: String,
    /// The compiler that built it.
    pub rustc: String,
    /// [`TARGET`].
    pub target: String,
    /// [`CPU`].
    pub cpu: String,
    /// The C library of the machine that built it: the newest it can need.
    pub glibc: String,
    /// The payload.
    pub payload: Blob,
    /// The payload's files, in the order they lie in it.
    pub files: Vec<File>,
    /// The migrations the service brings, in their order.
    pub migrations: Vec<String>,
    /// The release this one can be taken back to after its migrations and
    /// rights are in: a commit whose programs were tried on that database.
    /// Absent, there is no way back once a migration ran.
    #[serde(default)]
    pub back_to: Option<String>,
    /// The commit of Baylee whose pictures the website shows, where it has any.
    #[serde(default)]
    pub pictures: Option<String>,
    /// Every commit this one holds, itself first. "Older" and "contains" are
    /// read from here and not from version numbers, which went down once.
    pub contains: Vec<String>,
}

/// How a package stands to what is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// It is what is installed.
    Same,
    /// It holds what is installed, and more.
    Newer,
    /// It does not hold what is installed: older, or from another line.
    NotAfter,
}

/// The file names of a release's package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// The payload.
    pub payload: String,
    /// The manifest.
    pub manifest: String,
    /// The signature.
    pub signature: String,
}

impl Names {
    /// The names of `tag`'s package.
    ///
    /// # Errors
    /// [`Refused::Field`] for text that is no release tag.
    pub fn of(tag: &str) -> Result<Self, Refused> {
        let version = tag.strip_prefix('v').filter(|version| {
            version.len() <= 64
                && version.starts_with(|first: char| first.is_ascii_digit())
                && version
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        });
        let version = version.ok_or_else(|| Refused::Field {
            field: "tag",
            found: tag.chars().take(80).collect(),
            why: "not a release tag".into(),
        })?;
        Ok(Self::named(version))
    }

    /// The names of a release or a quick build. Only a quick build has a
    /// plus in its version. The release lookup still uses [`Self::of`].
    ///
    /// # Errors
    /// When the base is no release tag or the suffix is no commit.
    pub fn package(tag: &str) -> Result<Self, Refused> {
        let Some((base, commit)) = tag.split_once("+quick.") else {
            return Self::of(tag);
        };
        Self::of(base)?;
        if !is_commit(commit) {
            return Err(wrong("tag", tag, "quick needs a full commit"));
        }
        Ok(Self::named(&tag[1..]))
    }

    fn named(version: &str) -> Self {
        let stem = format!("baylee-central-{version}-{TARGET}");
        Self {
            payload: format!("{stem}.payload.gz"),
            manifest: format!("{stem}.manifest.json"),
            signature: format!("{stem}.manifest.json.sig"),
        }
    }
}

/// A manifest whose signature and whose own sense were checked, with the very
/// bytes that were signed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    /// What it says.
    pub manifest: Manifest,
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// Its signature file.
    pub signature: Vec<u8>,
}

impl Signed {
    /// Checks the signature first, then parses the manifest and holds it to
    /// what any package must be.
    ///
    /// # Errors
    /// The first [`Refused`].
    pub fn open(bytes: Vec<u8>, signature: Vec<u8>, keys: &Keys) -> Result<Self, Refused> {
        keys.check(&bytes, &signature)?;
        let manifest: Manifest = serde_json::from_slice(&bytes)
            .map_err(|error| Refused::MalformedManifest(error.to_string()))?;
        manifest.check()?;
        Ok(Self {
            manifest,
            bytes,
            signature,
        })
    }
}

fn field(field: &'static str, found: &str, expected: &str) -> Result<(), Refused> {
    if found == expected {
        return Ok(());
    }
    Err(wrong(field, found, &format!("not {expected:?}")))
}

fn wrong(field: &'static str, found: &str, why: &str) -> Refused {
    Refused::Field {
        field,
        found: found.chars().take(80).collect(),
        why: why.into(),
    }
}

impl Manifest {
    /// Whether it makes sense as a package at all, whatever machine reads it.
    ///
    /// # Errors
    /// The first [`Refused`].
    pub fn check(&self) -> Result<(), Refused> {
        field("kind", &self.kind, KIND)?;
        field("schema", &self.schema.to_string(), &SCHEMA.to_string())?;
        field("repository", &self.repository, REPOSITORY)?;
        field("target", &self.target, TARGET)?;
        field("cpu", &self.cpu, CPU)?;
        let names = Names::package(&self.tag)?;
        if let Some((_, revision)) = self.tag.split_once("+quick.") {
            self.is_at(revision)?;
            if self.back_to.is_some() {
                return Err(wrong(
                    "back_to",
                    "",
                    "a quick build makes no rollback claim",
                ));
            }
        }
        field("payload", &self.payload.name, &names.payload)?;
        if !is_commit(&self.commit) {
            return Err(wrong("commit", &self.commit, "not a full commit id"));
        }
        if glibc(&self.glibc).is_none() {
            return Err(wrong("glibc", &self.glibc, "not a version"));
        }
        self.check_lineage()?;
        self.check_files()
    }

    fn check_lineage(&self) -> Result<(), Refused> {
        if self.contains.first() != Some(&self.commit) {
            let first = self.contains.first().map_or("", String::as_str);
            return Err(wrong("contains", first, "does not begin with the commit"));
        }
        let mut seen = BTreeSet::new();
        for commit in &self.contains {
            if !is_commit(commit) || !seen.insert(commit) {
                return Err(wrong("contains", commit, "not a commit, or there twice"));
            }
        }
        if let Some(back) = &self.back_to
            && (*back == self.commit || !seen.contains(back))
        {
            return Err(wrong("back_to", back, "not an earlier commit of its own"));
        }
        let mut last = "";
        for name in &self.migrations {
            let plain = !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            if !plain || name.as_str() <= last {
                return Err(wrong("migrations", name, "malformed or out of order"));
            }
            last = name;
        }
        Ok(())
    }

    fn check_files(&self) -> Result<(), Refused> {
        if self.files.len() > MOST_FILES {
            let count = self.files.len().to_string();
            return Err(wrong("files", &count, "too many"));
        }
        if !is_hex(&self.payload.sha256, 64) || self.payload.size > MOST_BYTES {
            return Err(wrong(
                "payload",
                &self.payload.name,
                "no hash, or too large",
            ));
        }
        let mut paths = BTreeSet::new();
        let mut total = 0_u64;
        for file in &self.files {
            if !plain_path(&file.path) || !paths.insert(file.path.as_str()) {
                return Err(Refused::Path(file.path.clone()));
            }
            if !is_hex(&file.sha256, 64) {
                return Err(wrong("files", &file.path, "no hash"));
            }
            total = total.saturating_add(file.size);
        }
        if total > MOST_BYTES {
            return Err(wrong("files", &total.to_string(), "too large together"));
        }
        // No file may lie where another one's directory has to be.
        for file in &self.files {
            let mut rest = file.path.as_str();
            while let Some((parent, _)) = rest.rsplit_once('/') {
                if paths.contains(parent) {
                    return Err(Refused::Path(file.path.clone()));
                }
                rest = parent;
            }
        }
        for program in PROGRAMS {
            if !self.files.iter().any(|f| f.path == program && f.run) {
                return Err(Refused::Missing(program));
            }
        }
        for needed in [GRANTS, NO_RIGHTS, SITE_LIST] {
            if !paths.contains(needed) {
                return Err(Refused::Missing(needed));
            }
        }
        Ok(())
    }

    /// Whether this checked manifest is a staging build.
    #[must_use]
    pub fn quick(&self) -> bool {
        self.tag.contains("+quick.")
    }

    /// Whether it is this tag's package.
    ///
    /// # Errors
    /// [`Refused::Field`] when it names another tag.
    pub fn is_of(&self, tag: &str) -> Result<(), Refused> {
        field("tag", &self.tag, tag)
    }

    /// Whether it was built from this commit.
    ///
    /// # Errors
    /// [`Refused::Field`] when it names another one.
    pub fn is_at(&self, commit: &str) -> Result<(), Refused> {
        field("commit", &self.commit, commit)
    }

    /// Whether its programs run here: on a C library `has` and a processor
    /// with these `flags` (`/proc/cpuinfo`).
    ///
    /// # Errors
    /// [`Refused::Field`] naming what this machine lacks.
    pub fn runs_on(&self, has: &str, flags: &str) -> Result<(), Refused> {
        if glibc(&self.glibc) > glibc(has) {
            let why = format!("this machine has {}", has.trim());
            return Err(wrong("glibc", &self.glibc, &why));
        }
        if let Some(lacks) = lacks(flags) {
            let why = format!("this processor lacks {lacks}");
            return Err(wrong("cpu", &self.cpu, &why));
        }
        Ok(())
    }

    /// How it stands to the installed commit.
    #[must_use]
    pub fn step_from(&self, installed: &str) -> Step {
        if self.commit == installed {
            Step::Same
        } else if self.holds(installed) {
            Step::Newer
        } else {
            Step::NotAfter
        }
    }

    /// Whether `commit` is in it.
    #[must_use]
    pub fn holds(&self, commit: &str) -> bool {
        self.contains.iter().any(|held| held == commit)
    }

    /// The file at `path`.
    #[must_use]
    pub fn file(&self, path: &str) -> Option<&File> {
        self.files.iter().find(|file| file.path == path)
    }

    /// What its files weigh together.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }
}

/// The first flag of x86-64-v3 that `flags`, a processor's in
/// `/proc/cpuinfo`, does not have: AVX, AVX2, BMI1, BMI2, F16C, FMA, LZCNT
/// (`abm` there), MOVBE and XSAVE. A program built for more than the processor
/// has dies on its first such instruction.
#[must_use]
pub fn lacks(flags: &str) -> Option<&'static str> {
    let has: BTreeSet<&str> = flags.split_ascii_whitespace().collect();
    [
        "avx", "avx2", "bmi1", "bmi2", "f16c", "fma", "abm", "movbe", "xsave",
    ]
    .into_iter()
    .find(|flag| !has.contains(flag))
}

/// `2.43` or `glibc 2.43` (`getconf GNU_LIBC_VERSION`) as numbers.
#[must_use]
pub fn glibc(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let text = text.strip_prefix("glibc ").unwrap_or(text);
    let (major, minor) = text.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// A path that may be written below a directory: relative, at most
/// [`MOST_DEPTH`] parts, each of letters, digits, `.`, `_` and `-` and none
/// beginning with a dot, so no `..`, no hidden file and nothing absolute.
#[must_use]
pub fn plain_path(path: &str) -> bool {
    path.split('/').count() <= MOST_DEPTH
        && path.split('/').all(|part| {
            !part.is_empty()
                && part.len() <= MOST_PART
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        })
}
