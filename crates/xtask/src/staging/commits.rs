//! Only the builder needs a checkout. A bundle carries HEAD's history
//! from the last common commit, including the first time, offline.
use crate::fail::{Fail, OrFail, Result};
use central_package::is_commit;
use std::path::Path;
use std::process::Command;

use super::remote::{Host, pipe};

fn git(root: &Path) -> Command {
    let mut git = Command::new("git");
    git.arg("--no-replace-objects").arg("-C").arg(root);
    git
}

fn read(root: &Path, args: &[&str]) -> Option<String> {
    let output = git(root).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub(super) fn head(root: &Path) -> Result<String> {
    if read(root, &["rev-parse", "--is-shallow-repository"]).as_deref() != Some("false") {
        return Err(Fail::new("staging needs a full checkout"));
    }
    let head = read(root, &["rev-parse", "HEAD"])
        .filter(|s| is_commit(s))
        .or_fail("git names no HEAD")?;
    if !read(root, &["status", "--porcelain"])
        .or_fail("git status failed")?
        .is_empty()
    {
        eprintln!(
            "staging: uncommitted changes stay here; this is {}",
            &head[..10]
        );
    }
    Ok(head)
}

pub(super) fn bring(root: &Path, host: &Host, src: &str, head: &str) -> Result<()> {
    if host
        .ask(&["git", "-C", src, "rev-parse", "--resolve-git-dir", ".git"])?
        .is_none()
    {
        host.run(
            &["git", "init", "-q", src],
            "cannot make the builder's checkout",
        )?;
    }
    let has = || {
        host.ask(&[
            "git",
            "-C",
            src,
            "cat-file",
            "-e",
            &format!("{head}^{{commit}}"),
        ])
    };
    if has()?.is_some() {
        return Ok(());
    }
    let base = host
        .ask(&["git", "-C", src, "rev-parse", "--verify", "HEAD"])?
        .filter(|s| is_commit(s))
        .and_then(|at| read(root, &["merge-base", head, &at]))
        .filter(|s| is_commit(s));
    let range = base.map_or_else(|| "HEAD".into(), |base| format!("{base}..HEAD"));
    let mut bundle = git(root);
    bundle.args(["bundle", "create", "-q", "-", &range]);
    pipe(
        bundle,
        host.command(&["git", "-C", src, "bundle", "unbundle", "/dev/stdin"]),
        "sending the commits failed",
    )?;
    has()?.or_fail("the commit did not arrive; did HEAD move meanwhile?")?;
    Ok(())
}

#[cfg(all(test, unix))]
#[test]
fn an_empty_builder_then_another_branch_and_an_older_push() {
    let temp = crate::owned::OwnedDir::new("central-commits-").unwrap();
    let local = temp.path().join("local");
    let remote = temp.path().join("remote");
    let src = remote.to_str().unwrap();
    let host = Host::here();
    std::fs::create_dir(&local).unwrap();
    let run = |args: &[&str]| read(&local, args).unwrap();
    run(&["init", "-q"]);
    let commit = |text| {
        std::fs::write(local.join("file"), text).unwrap();
        run(&["add", "file"]);
        run(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            text,
        ]);
        head(&local).unwrap()
    };
    std::fs::write(local.join("Cargo.toml"), "one").unwrap();
    run(&["add", "Cargo.toml"]);
    let root = commit("first");
    let website = || crate::package::quick::inputs(&local).unwrap();
    let stamp = website();
    let push = |revision: &str| {
        bring(&local, &host, src, revision).unwrap();
        read(&remote, &["checkout", "-qf", "--detach", revision]).unwrap();
        assert_eq!(head(&remote).unwrap(), revision);
    };
    push(&root);
    let next = commit("second");
    std::fs::write(local.join("file"), "not committed").unwrap();
    push(&next);
    assert_eq!(website(), stamp);
    let target = temp.path().join("target");
    let manifest = target.join("site/manifest.json");
    std::fs::create_dir_all(target.join("site")).unwrap();
    std::fs::write(target.join("staging-site-inputs"), &stamp).unwrap();
    std::fs::write(&manifest, r#"{"files":{"page":{"url":"same"}}}"#).unwrap();
    assert!(!crate::package::quick::website(&local, &target).unwrap());
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(manifest).unwrap()).unwrap();
    assert_eq!(saved["build"]["commit"], next);
    assert_eq!(saved["files"]["page"]["url"], "same");
    assert_eq!(
        std::fs::read_to_string(remote.join("file")).unwrap(),
        "second"
    );
    run(&["checkout", "-qf", "--detach", &root]);
    let assets = local.join("crates/central-web/style");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::write(assets.join("page.css"), "body{}").unwrap();
    run(&["add", "crates"]);
    push(&commit("other branch"));
    assert_ne!(website(), stamp);
    run(&["checkout", "-qf", "--detach", &root]);
    push(&root);
}
