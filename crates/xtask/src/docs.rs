//! `cargo xtask docs`: whether everything the documentation and the code name
//! exists, and the rewriting after a move (`docs/docs-check.md`).

use std::path::Path;

use central_docs_check::{Call, run as run_docs};

use crate::fail::{Fail, Result};

/// Runs the documentation check. What it says names files, lines and titles of
/// this repository, so it is printed as it is.
pub(crate) fn run(root: &Path, args: &[String]) -> Result<()> {
    run_docs(&Call {
        command: "cargo xtask docs",
        root,
        other: None,
        args,
    })
    .map_err(|fault| {
        eprintln!("{fault}");
        Fail::new("The documentation check failed")
    })
}
