//! One program at a time through the operator's ssh. Tests run the same
//! commands on local folders, without opening a connection.
use std::io::Write as _;
use std::process::{Command, Stdio};

use crate::fail::{Fail, OrFail, Result};

#[derive(Debug)]
pub(super) struct Host {
    role: &'static str,
    address: String,
    /// What puts every command under root on a machine whose login is not.
    sudo: bool,
}

impl Host {
    pub fn new(role: &'static str, address: &str) -> Result<Self> {
        let word = |s: &str, extra: &[u8]| {
            s.as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
        };
        if !address
            .split_once('@')
            .is_some_and(|(user, host)| word(user, b"._-") && word(host, b".:-"))
        {
            return Err(Fail::new(format!("{role} must be user@host")));
        }
        Ok(Self {
            role,
            address: address.into(),
            sudo: false,
        })
    }

    /// The same machine with every command run as root: by `sudo` without a
    /// question when the login is another user's.
    pub fn rooted(self) -> Self {
        let sudo = !self.address.starts_with("root@");
        Self { sudo, ..self }
    }

    fn words<'a>(&self, words: &[&'a str]) -> Vec<&'a str> {
        let before: &[&str] = if self.sudo {
            &["sudo", "-n", "--"]
        } else {
            &[]
        };
        before.iter().chain(words).copied().collect()
    }

    #[cfg(all(test, unix))]
    pub fn here() -> Self {
        Self {
            role: "fixture",
            address: String::new(),
            sudo: false,
        }
    }

    pub fn command(&self, words: &[&str]) -> Command {
        #[cfg(test)]
        if self.address.is_empty() {
            let mut command = Command::new(words[0]);
            command.args(&words[1..]);
            return command;
        }
        let mut ssh = Command::new("ssh");
        ssh.args([
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=10",
            "-o",
            "ServerAliveInterval=15",
            "-o",
            "ForwardAgent=no",
        ])
        .arg(&self.address)
        .arg(quoted(&self.words(words)));
        ssh
    }

    pub fn ask(&self, words: &[&str]) -> Result<Option<String>> {
        let output = self
            .command(words)
            .stdin(Stdio::null())
            .output()
            .or_fail("cannot run ssh")?;
        if output.status.code() == Some(255) {
            return Err(Fail::new(format!("ssh does not reach the {}", self.role)));
        }
        Ok(output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned()))
    }

    pub fn need(&self, words: &[&str], what: &str) -> Result<String> {
        self.ask(words)?.or_fail(what)
    }

    pub fn run(&self, words: &[&str], what: &str) -> Result<()> {
        crate::process::succeed(&mut self.command(words), what)
    }

    /// One rename publishes a whole ticket or completed push.
    pub fn note(&self, path: &str, text: &str) -> Result<()> {
        let temp = format!("{path}.{}", crate::random::hex(8)?);
        let err = "cannot write the builder's note";
        let mut child = self
            .command(&["tee", &temp])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .or_fail(err)?;
        let written = child
            .stdin
            .take()
            .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
        if !child.wait().or_fail(err)?.success() || !written {
            return Err(Fail::new(err));
        }
        self.run(&["mv", "-fT", "--", &temp, path], err)
    }
}

/// ssh gives the remote shell one string. Quote each argument separately.
fn quoted(words: &[&str]) -> String {
    words
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', r"'\''")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A short read and a failed sender are errors even if the receiver succeeded.
pub(super) fn pipe(mut from: Command, mut to: Command, what: &str) -> Result<()> {
    let mut child = from
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .or_fail(what)?;
    let bytes = child.stdout.take().or_fail(what)?;
    let receipt = to.stdin(bytes).stdout(Stdio::null()).status();
    drop(to);
    if child.wait().or_fail(what)?.success() && receipt.or_fail(what)?.success() {
        Ok(())
    } else {
        Err(Fail::new(what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_argument_stays_one_argument() {
        assert_eq!(
            quoted(&["abc", "it's", "$word", "a b"]),
            r"'abc' 'it'\''s' '$word' 'a b'"
        );
        for bad in ["-oX@host", "host", "a@-o", "a@b c", "a@b;c", "a@b@c"] {
            assert!(Host::new("machine", bad).is_err());
        }
    }

    #[test]
    fn only_another_users_login_needs_sudo() {
        let root = Host::new("machine", "root@host").unwrap().rooted();
        assert_eq!(root.words(&["id", "-u"]), ["id", "-u"]);
        let other = Host::new("machine", "user@host").unwrap().rooted();
        assert_eq!(other.words(&["id"]), ["sudo", "-n", "--", "id"]);
    }

    #[test]
    #[cfg(unix)]
    fn both_ends_of_a_pipe_must_pass() {
        let here = Host::here();
        for (a, b) in [("false", "true"), ("true", "false")] {
            assert!(pipe(here.command(&[a]), here.command(&[b]), "sending").is_err());
        }
    }
}
