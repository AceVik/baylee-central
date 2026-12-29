//! Which commit is running: `GET /health/release` on both listeners.
//!
//! The release pipeline builds with `CENTRAL_COMMIT` set to the tag's commit,
//! and the answer is that commit. The installer on the server holds it to the
//! package it just installed, and Baylee's release waits until the live
//! Central has the revision it links (`docs/operations.md` §"Updates from
//! signed packages"). A build without the variable says `unreleased`: nobody
//! then takes it for a release.

/// The commit this build was made of, where its builder said so.
pub const COMMIT: Option<&str> = option_env!("CENTRAL_COMMIT");

/// A builder that names something other than a full commit stops the build.
const _: () = assert!(
    match COMMIT {
        Some(commit) => full(commit),
        None => true,
    },
    "CENTRAL_COMMIT is not 40 lowercase hexadecimal digits"
);

/// 40 lowercase hexadecimal digits.
const fn full(commit: &str) -> bool {
    let bytes = commit.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !matches!(bytes[at], b'0'..=b'9' | b'a'..=b'f') {
            return false;
        }
        at += 1;
    }
    bytes.len() == 40
}

/// `GET /health/release`: the commit alone, one line. No version, since the tag
/// names the version and the commit names the tag.
pub(crate) async fn release() -> String {
    format!("{}\n", COMMIT.unwrap_or("unreleased"))
}

#[cfg(test)]
mod tests {
    use super::full;

    #[test]
    fn only_a_full_lowercase_commit_is_one() {
        assert!(full("0123456789abcdef0123456789abcdef01234567"));
        for wrong in [
            "",
            "0123456",
            "0123456789ABCDEF0123456789abcdef01234567",
            "0123456789abcdef0123456789abcdef0123456",
            "0123456789abcdef0123456789abcdef012345678",
            "g123456789abcdef0123456789abcdef01234567",
        ] {
            assert!(!full(wrong), "{wrong}");
        }
    }
}
