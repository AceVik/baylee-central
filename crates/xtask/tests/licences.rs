//! The repository's licence split (`LICENSE.md` § 6): the three crates the
//! Baylee client links are `MIT OR Apache-2.0`, each with both licence texts
//! in its own directory, everything else takes the workspace's
//! source-available licence, and `LICENSE.md` is the only licence file at
//! the root.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

/// Linked by the Baylee client, so permissive: `LICENSE.md` § 6 names them.
const SDK_CRATES: [&str; 3] = ["central-api", "central-client", "central-crypto"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn the_workspace_licence_is_the_source_available_one() {
    let manifest = read(&root().join("Cargo.toml"));
    assert!(
        manifest.contains("license = \"LicenseRef-Baylee-Central-Source-Available-1.2\"\n"),
        "workspace licence"
    );
    assert!(root().join("LICENSE.md").is_file(), "LICENSE.md");
    let licences: Vec<String> = fs::read_dir(root())
        .expect("the root")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.to_ascii_uppercase().starts_with("LICEN"))
        .collect();
    assert_eq!(licences, ["LICENSE.md"], "one licence file at the root");
    let licence = read(&root().join("LICENSE.md"));
    for name in SDK_CRATES {
        assert!(
            licence.contains(&format!("`crates/{name}`")),
            "§ 6 names {name}"
        );
        for file in ["LICENSE-MIT", "LICENSE-APACHE"] {
            let path = root().join("crates").join(name).join(file);
            assert!(path.is_file(), "{name}/{file}");
        }
        let apache = read(&root().join("crates").join(name).join("LICENSE-APACHE"));
        assert!(apache.contains("Apache License") && apache.contains("Version 2.0, January 2004"));
        let mit = read(&root().join("crates").join(name).join("LICENSE-MIT"));
        assert!(mit.starts_with("MIT License\n\nCopyright (c) 2026 AceVik\n"));
    }
}

#[test]
fn only_the_crates_the_client_links_are_permissive() {
    let crates = fs::read_dir(root().join("crates")).expect("crates/");
    let mut seen = 0;
    for entry in crates {
        let dir = entry.expect("an entry").path();
        let manifest = dir.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a crate directory name");
        let text = read(&manifest);
        if SDK_CRATES.contains(&name) {
            seen += 1;
            assert!(
                text.contains("\nlicense = \"MIT OR Apache-2.0\"\n"),
                "{name} is MIT OR Apache-2.0"
            );
        } else {
            assert!(
                text.contains("\nlicense.workspace = true\n"),
                "{name} inherits"
            );
        }
    }
    assert_eq!(seen, SDK_CRATES.len(), "every SDK crate exists");
}
