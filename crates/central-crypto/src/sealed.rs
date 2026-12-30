//! A small secret Central keeps in its database, sealed under a key derived
//! from the service's own OPAQUE setup: the assistant's provider key
//! (`docs/website/assistant-settings.md` §8, `docs/security/crypto-protocol.md` §"Sealed settings").
//!
//! XChaCha20-Poly1305 with a fresh random 24-byte nonce per seal, under a
//! key HKDF-SHA512 derives from the setup's secret bytes with a salt that
//! names the purpose; the associated data is the version followed by the
//! caller's, which binds a seal to where it may be used. A seal is: version
//! `1`, the nonce, the ciphertext, the tag.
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
/// The one format there is so far.
const VERSION: u8 = 1;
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

/// The associated data a seal is made and opened with: the version, so a
/// later format cannot pass a seal off as this one, then the caller's.
fn bound(aad: &[u8]) -> Vec<u8> {
    let mut bound = Vec::with_capacity(1 + aad.len());
    bound.push(VERSION);
    bound.extend_from_slice(aad);
    bound
}

impl SealKey {
    /// The key for `purpose` (an HKDF salt naming what is sealed, such as
    /// `b"baylee-central/assistant-key/v1"`), derived from the service's
    /// OPAQUE setup. The same setup and purpose always give the same key;
    /// another purpose gives an unrelated one.
    ///
    /// # Errors
    /// An empty purpose, which would be HKDF's default salt and name
    /// nothing.
    pub fn derive(setup: &ServerKeys, purpose: &'static [u8]) -> Result<Self, CryptoError> {
        if purpose.is_empty() {
            return Err(CryptoError::Invalid);
        }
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
        self.sealed_under(nonce, secret, aad)
    }

    /// The seal of `secret` under `nonce`: [`Self::seal`] with the nonce
    /// drawn, and the known-answer test with it fixed.
    fn sealed_under(
        &self,
        nonce: [u8; 24],
        secret: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let cipher =
            XChaCha20Poly1305::new_from_slice(self.0.as_ref()).map_err(|_| CryptoError::Invalid)?;
        let mut body = Zeroizing::new(secret.to_vec());
        let tag = cipher
            .encrypt_inout_detached(
                &XNonce::from(nonce),
                &bound(aad),
                body.as_mut_slice().into(),
            )
            .map_err(|_| CryptoError::Invalid)?;
        let mut wire = Vec::with_capacity(OVERHEAD + secret.len());
        wire.push(VERSION);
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
        if *version != VERSION {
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
            .decrypt_inout_detached(&nonce, &bound(aad), secret.as_mut_slice().into(), &tag)
            .map_err(|_| CryptoError::Invalid)?;
        Ok(secret)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PURPOSE: &[u8] = b"baylee-central/test-seal/v1";
    const HOST: &[u8] = b"api.example.com";

    fn key(setup: &ServerKeys) -> SealKey {
        SealKey::derive(setup, PURPOSE).unwrap()
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }

    /// Fixed setup bytes: version 1, a 64-byte OPRF seed, the private
    /// scalar 1 and the Ristretto255 base point as the dummy key.
    fn fixed() -> Vec<u8> {
        let mut wire = vec![1];
        wire.extend_from_slice(&[0x5a; 64]);
        wire.push(1);
        wire.extend_from_slice(&[0; 31]);
        wire.extend_from_slice(&hex(
            "e2f2ae0a6abc4e71a884a961c500515f58e30b6aa582dd8db6a65945e08d2d76",
        ));
        wire
    }

    /// The values were made by this code when it was reviewed. A change in
    /// HKDF, SHA-512 or XChaCha20-Poly1305 that moves them would otherwise
    /// read in service as a key that is no longer there.
    #[test]
    fn a_fixed_setup_gives_the_known_key_and_seal() {
        let setup = ServerKeys::from_secret_bytes(&fixed()).unwrap();
        assert_eq!(setup.to_secret_bytes().as_slice(), fixed().as_slice());
        let key = key(&setup);
        assert_eq!(
            key.0.as_slice(),
            hex("fe75a2c1b45be99036cbc785516a4cca542763da15ea74365acc498f6b67789d")
        );
        let known = hex(concat!(
            "01",
            "242424242424242424242424242424242424242424242424",
            "eea39f3899bd5353c650d1472e8d0233ea",
            "6a31c947d8400c6233dfbac3a0ae1be1",
        ));
        assert_eq!(
            key.sealed_under([0x24; 24], b"sk-kat-0123456789", HOST)
                .unwrap(),
            known
        );
        assert_eq!(
            key.open(&known, HOST).unwrap().as_slice(),
            b"sk-kat-0123456789"
        );
    }

    #[test]
    fn a_seal_opens_under_its_key_and_data_and_nothing_else() {
        let setup = ServerKeys::generate();
        let sealed = key(&setup).seal(b"sk-test-0123456789abcdef", HOST).unwrap();
        assert_eq!(sealed.len(), OVERHEAD + 24);
        assert_eq!(
            key(&setup).open(&sealed, HOST).unwrap().as_slice(),
            b"sk-test-0123456789abcdef"
        );
        assert!(key(&setup).open(&sealed, b"evil.example.com").is_err());
        assert!(key(&ServerKeys::generate()).open(&sealed, HOST).is_err());
        let other = SealKey::derive(&setup, b"baylee-central/other/v1").unwrap();
        assert!(other.open(&sealed, HOST).is_err());
    }

    #[test]
    fn every_changed_byte_and_every_wrong_length_fails() {
        let setup = ServerKeys::generate();
        let sealed = key(&setup).seal(b"sk-test-0123456789abcdef", HOST).unwrap();
        // The version is refused before the tag is checked.
        for version in [0, 2, 0xff] {
            let mut changed = sealed.clone();
            changed[0] = version;
            assert!(key(&setup).open(&changed, HOST).is_err(), "{version}");
        }
        // Every bit after it fails the tag.
        for at in 1..sealed.len() {
            for bit in 0..8 {
                let mut changed = sealed.clone();
                changed[at] ^= 1 << bit;
                assert!(key(&setup).open(&changed, HOST).is_err(), "{at}.{bit}");
            }
        }
        let mut longer = sealed.clone();
        longer.push(0);
        assert!(key(&setup).open(&longer, HOST).is_err());
        assert!(key(&setup).open(&sealed[..sealed.len() - 1], HOST).is_err());
        assert!(key(&setup).open(&sealed[..OVERHEAD], HOST).is_err());
        assert!(key(&setup).open(&[], b"").is_err());
        let mut longest = key(&setup).seal(&[7; MAX_SEALED_SECRET], HOST).unwrap();
        longest.push(0);
        assert!(key(&setup).open(&longest, HOST).is_err());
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
    fn the_secret_and_the_purpose_are_bounded() {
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
        assert!(SealKey::derive(&setup, b"").is_err());
    }

    #[test]
    fn the_key_never_prints() {
        let setup = ServerKeys::generate();
        assert_eq!(format!("{:?}", key(&setup)), "SealKey(<redacted>)");
    }
}
