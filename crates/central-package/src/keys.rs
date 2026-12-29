//! The trusted keys and the signature over a manifest.
//!
//! Plain Ed25519 over the manifest's bytes, checked with `verify_strict`,
//! which also refuses the weak and the second encodings that a lenient check
//! lets pass. The key signs nothing but Central's packages; the manifest's
//! `kind` says so inside what is signed.

use crate::Refused;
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
pub fn sign(key: &SigningKey, manifest: &[u8]) -> String {
    format!(
        "{}\n",
        Base64::encode_string(&key.sign(manifest).to_bytes())
    )
}
