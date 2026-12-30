//! The wrapper of the master key that Baylee's own page keeps in the browser
//! across a reload (`docs/accounts/page-sign-in.md` §"What the browser keeps").
//!
//! It is one half of two. The page seals the wrapper under a key of the
//! browser's that scripts can use and not read; the wrapper itself opens only
//! with 32 random bytes Central keeps with the page session and gives to that
//! session while it lives. Once the session ended, what is left in the browser
//! opens nothing. The bytes are drawn at random and say nothing of the key.

use super::{MasterKey, WrappedMasterKey, open, random_nonce, seal};
use crate::{Context, CryptoError};
use hkdf::Hkdf;
use sha2::Sha512;
use std::fmt;
use zeroize::Zeroizing;

const SALT: &[u8] = b"baylee-central/page-half/v1";

/// Central's half for one page session. Not clonable or serializable; Debug is
/// redacted.
pub struct PageHalf(Zeroizing<[u8; Self::LEN]>);

impl fmt::Debug for PageHalf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageHalf([REDACTED])")
    }
}

impl PageHalf {
    /// Its length in bytes.
    pub const LEN: usize = 32;

    /// A new half from operating-system randomness.
    ///
    /// # Errors
    ///
    /// Fails rather than falling back to deterministic randomness.
    pub fn generate() -> Result<Self, CryptoError> {
        let mut half = Zeroizing::new([0; Self::LEN]);
        getrandom::fill(half.as_mut()).map_err(|_| CryptoError::RandomnessUnavailable)?;
        Ok(Self(half))
    }

    /// The half Central gave.
    ///
    /// # Errors
    ///
    /// Another length than [`Self::LEN`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        let mut half = Zeroizing::new([0; Self::LEN]);
        if bytes.len() != half.len() {
            return Err(CryptoError::Invalid);
        }
        half.copy_from_slice(bytes);
        Ok(Self(half))
    }

    /// Its bytes, for Central to keep and to give to the one live session.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }

    /// Wrap the account's master key under this half for `context`: the same
    /// 73-byte format as the password wrapper, under its own domain.
    ///
    /// # Errors
    ///
    /// Fails on randomness failure or encryption failure.
    pub fn wrap(
        &self,
        context: Context,
        master: &MasterKey,
    ) -> Result<WrappedMasterKey, CryptoError> {
        let key = self.key(context)?;
        seal(&key, &context.aad(), master, random_nonce()?)
    }

    /// Authenticate and decrypt what [`Self::wrap`] gave.
    ///
    /// # Errors
    ///
    /// Rejects another session's half, changed context, corruption and
    /// unsupported versions.
    pub fn unwrap(
        &self,
        context: Context,
        wrapped: &WrappedMasterKey,
    ) -> Result<MasterKey, CryptoError> {
        let key = self.key(context)?;
        open(&key, &context.aad(), wrapped)
    }

    fn key(&self, context: Context) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        let mut key = Zeroizing::new([0; 32]);
        Hkdf::<Sha512>::new(Some(SALT), self.0.as_ref())
            .expand(&context.aad(), key.as_mut())
            .map_err(|_| CryptoError::Invalid)?;
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::super::WrappingKey;
    use super::*;

    fn context(epoch: u64) -> Context {
        let mut account = [2; 16];
        account[6] = 0x70;
        account[8] = 0x80;
        Context::new([1; 32], account, epoch).unwrap()
    }

    #[test]
    fn only_its_own_half_and_account_open_what_the_browser_keeps() {
        let master = MasterKey::generate().unwrap();
        let half = PageHalf::generate().unwrap();
        let wrapped = half.wrap(context(1), &master).unwrap();
        let again = PageHalf::from_bytes(half.as_bytes()).unwrap();
        assert_eq!(
            again.unwrap(context(1), &wrapped).unwrap().expose(),
            master.expose()
        );
        assert!(again.unwrap(context(2), &wrapped).is_err());
        assert!(
            PageHalf::generate()
                .unwrap()
                .unwrap(context(1), &wrapped)
                .is_err()
        );
        // Neither the key nor the half stands in what is kept.
        for secret in [master.expose(), half.as_bytes()] {
            assert!(
                !wrapped
                    .as_bytes()
                    .windows(8)
                    .any(|part| secret.windows(8).any(|other| other == part))
            );
        }
        assert_eq!(format!("{half:?}"), "PageHalf([REDACTED])");
    }

    #[test]
    fn every_byte_is_authenticated_and_no_other_wrapper_passes_for_it() {
        let master = MasterKey::generate().unwrap();
        let half = PageHalf::from_bytes(&[42; 32]).unwrap();
        let wrapped = half.wrap(context(1), &master).unwrap();
        for at in 0..wrapped.as_bytes().len() {
            let mut changed = *wrapped.as_bytes();
            changed[at] ^= 1;
            if let Ok(parsed) = WrappedMasterKey::from_bytes(&changed) {
                assert!(half.unwrap(context(1), &parsed).is_err(), "byte {at}");
            }
        }
        // The password wrapper under the same bytes is another domain's.
        let password = WrappingKey::from_export(&[42; 32], context(1)).unwrap();
        assert!(password.unwrap(&wrapped).is_err());
        assert!(
            half.unwrap(context(1), &password.wrap(&master).unwrap())
                .is_err()
        );
        for wrong in [0, 31, 33] {
            assert!(PageHalf::from_bytes(&vec![1; wrong]).is_err());
        }
    }
}
