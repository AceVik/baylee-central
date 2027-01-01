//! The trusted keys and the signature over a manifest.
//!
//! Plain Ed25519 over the manifest's bytes, checked with `verify_strict`,
//! which also refuses the weak and the second encodings that a lenient check
//! lets pass. The key signs nothing but Central's packages; the manifest's
//! `kind` says so inside what is signed.

use crate::{Manifest, Refused};
use base64ct::{Base64, Encoding};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

/// The public keys as the repository records them, which the pipeline's
/// signer holds its secret to. A server never reads this copy: it trusts the
/// file its operator installed.
pub const RECORDED: &str = include_str!("../../../ops/central-release-keys");

/// More keys than a rotation needs are a mistake.
const MOST: usize = 8;

/// The keys a package may be signed with.
#[derive(Clone, Debug)]
pub struct Keys(Vec<VerifyingKey>);

impl Keys {
    /// Reads a key file: one public key in base64 a line. Blank lines and
    /// lines that begin with `#` are skipped; any other line refuses the file.
    ///
    /// # Errors
    /// [`Refused::KeyLine`] for a line that is no key, for a key of small order
    /// and for one key too many; [`Refused::NoKeys`] when there is none.
    pub fn parse(text: &str) -> Result<Self, Refused> {
        let mut keys = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let key = public(line).filter(|_| keys.len() < MOST);
            keys.push(key.ok_or(Refused::KeyLine(at + 1))?);
        }
        if keys.is_empty() {
            return Err(Refused::NoKeys);
        }
        Ok(Self(keys))
    }

    /// The one key a signing key belongs to.
    #[must_use]
    pub fn of(key: &SigningKey) -> Self {
        Self(vec![key.verifying_key()])
    }

    /// Checks a signature file over `manifest`.
    ///
    /// # Errors
    /// [`Refused::MalformedSignature`] or [`Refused::BadSignature`].
    pub fn check(&self, manifest: &[u8], signature: &[u8]) -> Result<(), Refused> {
        let mut bytes = [0; 64];
        let text = std::str::from_utf8(signature).map_err(|_| Refused::MalformedSignature)?;
        let read = Base64::decode(text.trim_end_matches('\n'), &mut bytes)
            .map_err(|_| Refused::MalformedSignature)?;
        if read.len() != 64 {
            return Err(Refused::MalformedSignature);
        }
        let signature = Signature::from_bytes(&bytes);
        if self
            .0
            .iter()
            .any(|key| key.verify_strict(manifest, &signature).is_ok())
        {
            Ok(())
        } else {
            Err(Refused::BadSignature)
        }
    }
}

/// A public key from base64, unless it is of small order.
fn public(text: &str) -> Option<VerifyingKey> {
    let mut bytes = [0; 32];
    let read = Base64::decode(text, &mut bytes).ok()?.len();
    let key = VerifyingKey::from_bytes(&bytes).ok()?;
    (read == 32 && !key.is_weak()).then_some(key)
}

/// A public key as a key file holds it.
#[must_use]
pub fn public_text(key: &SigningKey) -> String {
    Base64::encode_string(key.verifying_key().as_bytes())
}

/// A new secret from the system's randomness, in base64.
///
/// # Errors
/// When the system has none to give.
pub fn new_secret() -> Result<Zeroizing<String>, Refused> {
    let mut seed = Zeroizing::new([0; 32]);
    getrandom::fill(seed.as_mut()).map_err(|_| Refused::Io("no randomness".into()))?;
    Ok(Zeroizing::new(Base64::encode_string(seed.as_ref())))
}

/// The signing key a secret's text holds; `None` for anything else.
#[must_use]
pub fn signing_key(secret: &str) -> Option<SigningKey> {
    let mut seed = Zeroizing::new([0; 32]);
    let read = Base64::decode(secret.trim(), seed.as_mut()).ok()?.len();
    (read == 32).then(|| SigningKey::from_bytes(&seed))
}

/// The signature file for `manifest`.
#[must_use]
pub(crate) fn sign(key: &SigningKey, manifest: &[u8]) -> String {
    format!(
        "{}\n",
        Base64::encode_string(&key.sign(manifest).to_bytes())
    )
}

/// A signature for the throwaway server. The only possible seeds here
/// are a single byte repeated 32 times.
#[must_use]
pub fn sign_fixture(byte: u8, bytes: &[u8]) -> String {
    sign(&SigningKey::from_bytes(&[byte; 32]), bytes)
}

fn checked(bytes: &[u8], commit: &str) -> Result<Manifest, Refused> {
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|error| Refused::MalformedManifest(error.to_string()))?;
    manifest.check()?;
    manifest.is_at(commit)?;
    Ok(manifest)
}

/// Signs only a release of the requested tag and commit, with a recorded key.
///
/// # Errors
/// A different key, a quick build or a manifest that does not match.
pub fn sign_release(
    key: &SigningKey,
    bytes: &[u8],
    tag: &str,
    commit: &str,
) -> Result<String, Refused> {
    crate::Names::of(tag)?;
    checked(bytes, commit)?.is_of(tag)?;
    if !Keys::parse(RECORDED)?.0.contains(&key.verifying_key()) {
        return Err(Refused::Io(
            "only a recorded release key signs a release".into(),
        ));
    }
    Ok(sign(key, bytes))
}

/// Baylee's staging seed. Only the public half and signatures on checked
/// quick builds can leave this type.
pub struct Staging(SigningKey);

impl Staging {
    /// Reads the builder's existing private file. Never creates a second key.
    ///
    /// # Errors
    /// If missing, shared, malformed or listed among Central's release keys.
    pub fn read(path: &std::path::Path) -> Result<Self, Refused> {
        use std::io::Read as _;
        let missing =
            || Refused::Io("cannot read Baylee's staging key (cargo dev staging key)".into());
        let meta = path.symlink_metadata().map_err(|_| missing())?;
        if !meta.is_file() || meta.len() > 256 {
            return Err(missing());
        }
        let file = std::fs::File::open(path).map_err(|_| missing())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            let opened = file.metadata().map_err(|_| missing())?;
            if (opened.dev(), opened.ino()) != (meta.dev(), meta.ino())
                || opened.mode() & 0o7777 != 0o600
                || opened.nlink() != 1
            {
                return Err(Refused::Io(
                    "the staging key needs a private file (0600)".into(),
                ));
            }
            #[cfg(target_os = "linux")]
            if opened.uid()
                != std::fs::metadata("/proc/self")
                    .map_err(|_| missing())?
                    .uid()
            {
                return Err(missing());
            }
        }
        let mut secret = Zeroizing::new(String::new());
        file.take(256)
            .read_to_string(&mut secret)
            .map_err(|_| missing())?;
        Self::new(
            signing_key(&secret).ok_or_else(missing)?,
            &Keys::parse(RECORDED)?,
        )
    }

    fn new(key: SigningKey, release: &Keys) -> Result<Self, Refused> {
        if release.0.contains(&key.verifying_key()) {
            return Err(Refused::Io("a release key signs no quick build".into()));
        }
        Ok(Self(key))
    }

    /// The line for the staging machine's file of trusted public keys.
    #[must_use]
    pub fn public(&self) -> String {
        public_text(&self.0)
    }

    /// Signs a quick build for this exact checkout.
    ///
    /// # Errors
    /// When the manifest is invalid, names another commit or is a release.
    pub fn sign(&self, bytes: &[u8], commit: &str) -> Result<String, Refused> {
        if !checked(bytes, commit)?.quick() {
            return Err(Refused::Io(
                "the staging key signs only a quick build".into(),
            ));
        }
        Ok(sign(&self.0, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_recorded_key_can_be_the_staging_key() {
        let key = SigningKey::from_bytes(&[3; 32]);
        let release = Keys::of(&key);
        assert!(Staging::new(key, &release).is_err());
    }
}
