//! Keeps the documentation of Baylee and Baylee Central whole: every link,
//! every anchor, and every page and section a document or a comment names must
//! exist, and when a page or section moves, everything that names it is
//! rewritten.
//!
//! Development only: Central calls it as `cargo xtask docs`, Baylee as
//! `cargo tools docs` through the revision of this repository it is pinned
//! to. How it is used is in `docs/docs-check.md`.
//!
//! What a repository is like stands in its own `docs/check.toml`, where its
//! pages went in `docs/moved.toml`, and what was wrong when the check came in
//! `docs/check-known.txt`, so that none of that needs a change here.
#![forbid(unsafe_code)]

mod check;
mod cli;
mod finding;
mod fix;
mod flat;
mod known;
mod near;
mod page;
mod path;
mod reference;
mod repository;
mod rules;
mod section;
mod toml;

use std::fmt;
use std::path::{Path, PathBuf};

pub use cli::{Call, run};

/// Why the check stopped, in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault(String);

impl Fault {
    pub(crate) fn new(says: impl Into<String>) -> Self {
        Self(says.into())
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fault {}

type Outcome<T> = Result<T, Fault>;

/// The checkout of Central this crate was built from. For a program of Baylee
/// that is the pinned revision, as cargo keeps it, so its pages are the ones
/// Baylee's references mean.
#[must_use]
pub fn central() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.join(repository::CONFIG)
        .is_file()
        .then(|| root.canonicalize().unwrap_or(root))
}
