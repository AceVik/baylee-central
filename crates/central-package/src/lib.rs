//! The package a Central release is installed from (`docs/operations.md`
//! §"Updates from signed packages").
//!
//! A `v*` tag's workflow builds the service, the website, the picture worker
//! and the installer, and publishes three files:
//!
//! - `<stem>.payload.gz`: every file of the package, one after the other, in
//!   the order the manifest names them, compressed as one gzip member. It has
//!   no names, links or modes of its own: all of that is the manifest's.
//! - `<stem>.manifest.json`: [`Manifest`], what each file is called, weighs and
//!   hashes to, which commit it is, what it needs, and every commit it holds.
//! - `<stem>.manifest.json.sig`: an Ed25519 signature over the manifest's
//!   exact bytes, one line of base64.
//!
//! The server trusts the keys in a file of root's own and nothing else. The
//! checks follow one order, and none looks at what an earlier one has not
//! passed: the signature before a byte of the manifest is parsed
//! ([`Signed::open`]), the manifest's own sense before anything is fetched for
//! it, the payload's size and hash before it is unpacked, and every file's
//! size and hash as it is written ([`payload::unpack`]).
#![forbid(unsafe_code)]

pub mod keys;
pub mod manifest;
pub mod pack;
pub mod payload;
#[cfg(test)]
mod tests;

pub use keys::Keys;
pub use manifest::{Manifest, Names, Signed, Step};

/// Why a package, or the file of trusted keys, was refused. The words are for
/// an operator's log: they name what did not fit, never a secret.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The file of trusted keys holds none.
    #[error("no key is trusted here")]
    NoKeys,
    /// The file of trusted keys has a line that is no key.
    #[error("line {0} of the trusted keys is not an Ed25519 public key in base64")]
    KeyLine(usize),
    /// The signature is not one line of base64 of 64 bytes.
    #[error("the signature is malformed")]
    MalformedSignature,
    /// None of the trusted keys signed this manifest.
    #[error("no trusted key signed this manifest")]
    BadSignature,
    /// The signed text is not a manifest this program reads.
    #[error("the manifest does not parse: {0}")]
    MalformedManifest(String),
    /// A field says something a package may not say, or not here.
    #[error("the manifest's {field} is {found:?}: {why}")]
    Field {
        /// Which field.
        field: &'static str,
        /// What it says.
        found: String,
        /// What is wrong with it.
        why: String,
    },
    /// A path that must not be written.
    #[error("the package may not hold the path {0:?}")]
    Path(String),
    /// A file every package has is missing, or a program is not marked as one.
    #[error("the package lacks {0}")]
    Missing(&'static str),
    /// The payload is not as large as the manifest says.
    #[error("the payload has {found} bytes, the manifest names {named}")]
    PayloadSize {
        /// Its size.
        found: u64,
        /// The manifest's.
        named: u64,
    },
    /// The payload is not the file the manifest names.
    #[error("the payload is not the one the manifest names")]
    PayloadDigest,
    /// The payload ends before the files do, or is no gzip stream.
    #[error("the payload breaks off at {0}")]
    Short(String),
    /// The payload goes on after the last file.
    #[error("the payload goes on after its last file")]
    Trailing,
    /// A file is not the one the manifest names.
    #[error("{0} is not the file the manifest names")]
    FileDigest(String),
    /// Reading or writing failed, for example on a full disk.
    #[error("{0}")]
    Io(String),
}

impl Refused {
    /// A failed read or write while doing `what`.
    pub(crate) fn io(what: &str) -> impl Fn(std::io::Error) -> Self + '_ {
        move |error| Self::Io(format!("{what}: {error}"))
    }
}

/// Lowercase hexadecimal digits.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|byte| {
            [
                DIGITS[usize::from(byte >> 4)],
                DIGITS[usize::from(byte & 15)],
            ]
        })
        .map(char::from)
        .collect()
}

/// Whether `text` is `digits` lowercase hexadecimal digits.
#[must_use]
pub fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `text` is a full commit id.
#[must_use]
pub fn is_commit(text: &str) -> bool {
    is_hex(text, 40)
}
