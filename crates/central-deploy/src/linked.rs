//! Which revision of Central a commit of the gateway links.

use crate::command::{Input, run};
use crate::fail::{Fail, Result};
use crate::settings::Settings;
use central_package::is_commit;
use std::time::Duration;

/// The revision in the gateway's `Cargo.toml` at `baylee`. git runs as the user
/// the sources belong to, never as root on somebody else's configuration, and
/// prints the blob as it is stored.
///
/// # Errors
/// When the commit is not there, or its `Cargo.toml` names no revision where
/// this looks for it: whether Central has it cannot be said then.
pub fn linked(settings: &Settings, baylee: &str) -> Result<String> {
    if !is_commit(baylee) {
        return Err(Fail::new("not a commit of the gateway"));
    }
    let blob = format!("{baylee}:Cargo.toml");
    let sources = settings.baylee.to_string_lossy();
    let args = [
        "-u",
        &settings.baylee_user,
        "--",
        "git",
        "--no-replace-objects",
        "-C",
        &sources,
        "cat-file",
        "blob",
        &blob,
    ];
    let text = run("runuser", &args, Input::Nothing, Duration::from_mins(1))?;
    revision(&text).ok_or_else(|| {
        let line = "a line \"central-api = {\" with a full \"rev\"";
        Fail::new(format!("the gateway's Cargo.toml has not {line}"))
    })
}

/// `rev` of the line that begins with `central-api = {`.
fn revision(cargo: &str) -> Option<String> {
    let line = cargo
        .lines()
        .find(|line| line.starts_with("central-api = {"))?;
    let (_, rest) = line.split_once("rev = \"")?;
    let (commit, _) = rest.split_once('"')?;
    is_commit(commit).then(|| commit.to_owned())
}

#[cfg(test)]
mod tests {
    use super::revision;

    #[test]
    fn the_linked_revision_is_the_api_crates() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let line = format!(
            "central-api = {{ git = \"https://github.com/AceVik/baylee-central\", rev = \"{commit}\", features = [] }}"
        );
        assert_eq!(revision(&format!("a = 1\n{line}\n")), Some(commit.into()));
        assert_eq!(revision(&line.replace("0123", "main")), None);
        assert_eq!(revision("central-api = { path = \"x\" }"), None);
        assert_eq!(revision(&format!("# {line}")), None);
    }
}
