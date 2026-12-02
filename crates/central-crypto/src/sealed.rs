//! A small secret Central keeps in its database, sealed under a key derived
//! from the service's own OPAQUE setup: the assistant's provider key
//! (`docs/assistant.md` §8, `docs/crypto-protocol.md` §"Sealed settings").
//!
//! XChaCha20-Poly1305 with a fresh random 24-byte nonce per seal, under a
//! key HKDF-SHA512 derives from the setup's secret bytes with a salt that
//! names the purpose; the caller's associated data binds a seal to where it
//! may be used. A seal is: version `1`, the nonce, the ciphertext, the tag.
//!
//! It keeps the secret from a copy of the database alone. Whoever holds the
//! service's configuration as well (the backup set, root on the host) holds
//! the setup and so the key; that is stated where this is used.
use crate::{CryptoError, opaque::server::ServerKeys};
use chacha20poly1305::{
    Tag, XChaCha20Poly1305, XNonce,
    aead::{AeadInOut, KeyInit},
};
use hkdf::Hkdf;
use sha2::Sha512;
use std::fmt;
use zeroize::Zeroizing;

/// The longest secret a seal holds, in bytes.
pub const MAX_SEALED_SECRET: usize = 512;
/// Version, nonce and tag around the secret.
const OVERHEAD: usize = 1 + 24 + 16;

/// A key that seals and opens one kind of stored secret. Not clonable, not
/// serializable, and redacted in `Debug`.
pub struct SealKey(Zeroizing<[u8; 32]>);

impl fmt::Debug for SealKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SealKey(<redacted>)")
    }
}

impl SealKey {
    /// The key for `purpose` (an HKDF salt naming what is sealed, such as
    /// `b"baylee-central/assistant-key/v1"`), derived from the service's
    /// OPAQUE setup. The same setup and purpose always give the same key;
    /// another purpose gives an unrelated one.
    ///
    /// # Errors
    /// An HKDF output length the hash refuses (never for 32 bytes).
    pub fn derive(setup: &ServerKeys, purpose: &'static [u8]) -> Result<Self, CryptoError> {
        let secret = setup.to_secret_bytes();
        let mut key = Zeroizing::new([0; 32]);
        Hkdf::<Sha512>::new(Some(purpose), &secret)
            .expand(b"seal", key.as_mut())
            .map_err(|_| CryptoError::Invalid)?;
        Ok(Self(key))
    }

    /// Seal `secret` (1 to [`MAX_SEALED_SECRET`] bytes), bound to `aad`.
    ///
    /// # Errors
    /// An empty or oversized secret, or no randomness for the nonce.
    pub fn seal(&self, secret: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if secret.is_empty() || secret.len() > MAX_SEALED_SECRET {
            return Err(CryptoError::Invalid);
        }
        let mut nonce = [0; 24];
        getrandom::fill(&mut nonce).map_err(|_| CryptoError::RandomnessUnavailable)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(self.0.as_ref()).map_err(|_| CryptoError::Invalid)?;
        let mut body = Zeroizing::new(secret.to_vec());
        let tag = cipher
            .encrypt_inout_detached(&XNonce::from(nonce), aad, body.as_mut_slice().into())
            .map_err(|_| CryptoError::Invalid)?;
        let mut wire = Vec::with_capacity(OVERHEAD + secret.len());
        wire.push(1);
        wire.extend_from_slice(&nonce);
        wire.extend_from_slice(&body);
        wire.extend_from_slice(&tag);
        Ok(wire)
    }

    /// Open a seal made under this key with the same `aad`.
    ///
    /// # Errors
    /// Another version, a length out of bounds, another key or `aad`, or a
    /// changed byte: all read alike.
    pub fn open(&self, sealed: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        if sealed.len() <= OVERHEAD || sealed.len() > OVERHEAD + MAX_SEALED_SECRET {
            return Err(CryptoError::Invalid);
        }
        let (version, rest) = sealed.split_first().ok_or(CryptoError::Invalid)?;
        if *version != 1 {
            return Err(CryptoError::Invalid);
        }
        let (nonce, rest) = rest.split_at(24);
        let (body, tag) = rest.split_at(rest.len() - 16);
        let nonce = XNonce::try_from(nonce).map_err(|_| CryptoError::Invalid)?;
        let tag = Tag::try_from(tag).map_err(|_| CryptoError::Invalid)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(self.0.as_ref()).map_err(|_| CryptoError::Invalid)?;
        let mut secret = Zeroizing::new(body.to_vec());
        cipher
            .decrypt_inout_detached(&nonce, aad, secret.as_mut_slice().into(), &tag)
            .map_err(|_| CryptoError::Invalid)?;
        Ok(secret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PURPOSE: &[u8] = b"baylee-central/test-seal/v1";

    fn key(setup: &ServerKeys) -> SealKey {
        SealKey::derive(setup, PURPOSE).unwrap()
    }

    #[test]
    fn a_seal_opens_under_its_key_and_data_and_nothing_else() {
        let setup = ServerKeys::generate();
        let sealed = key(&setup)
            .seal(b"sk-test-0123456789abcdef", b"api.example.com")
            .unwrap();
        assert_eq!(sealed.len(), OVERHEAD + 24);
        assert_eq!(
            key(&setup)
                .open(&sealed, b"api.example.com")
                .unwrap()
                .as_slice(),
            b"sk-test-0123456789abcdef"
        );
        assert!(key(&setup).open(&sealed, b"evil.example.com").is_err());
        assert!(
            key(&ServerKeys::generate())
                .open(&sealed, b"api.example.com")
                .is_err()
        );
        let other = SealKey::derive(&setup, b"baylee-central/other/v1").unwrap();
        assert!(other.open(&sealed, b"api.example.com").is_err());
        for at in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert!(
                key(&setup).open(&changed, b"api.example.com").is_err(),
                "{at}"
            );
        }
        assert!(
            key(&setup)
                .open(&sealed[..sealed.len() - 1], b"api.example.com")
                .is_err()
        );
        assert!(key(&setup).open(&[], b"").is_err());
    }

    #[test]
    fn two_seals_of_one_secret_differ() {
        let setup = ServerKeys::generate();
        let one = key(&setup).seal(b"same secret here", b"host").unwrap();
        let two = key(&setup).seal(b"same secret here", b"host").unwrap();
        assert_ne!(one, two);
        assert_ne!(one[1..25], two[1..25]);
    }

    #[test]
    fn the_secret_is_bounded() {
        let setup = ServerKeys::generate();
        assert!(key(&setup).seal(b"", b"host").is_err());
        assert!(
            key(&setup)
                .seal(&[7; MAX_SEALED_SECRET + 1], b"host")
                .is_err()
        );
        let longest = key(&setup).seal(&[7; MAX_SEALED_SECRET], b"host").unwrap();
        assert_eq!(
            key(&setup).open(&longest, b"host").unwrap().len(),
            MAX_SEALED_SECRET
        );
    }

    #[test]
    fn the_key_never_prints() {
        let setup = ServerKeys::generate();
        assert_eq!(format!("{:?}", key(&setup)), "SealKey(<redacted>)");
    }
}
