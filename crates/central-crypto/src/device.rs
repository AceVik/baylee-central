//! Signing in with a device's own key (`docs/security/crypto-protocol.md` §"A
//! device's key"; `docs/accounts/device-sign-in.md`).
//!
//! The device keeps 32 random bytes that only its system's check of a finger or a
//! face releases. Baylee's client derives an Ed25519 key from them and signs
//! [`login_message`]; Central holds the public half and checks it here. The bytes
//! are the client's (`baylee-quick`), and both test the same vectors.
//!
//! The client also wraps the master key for the device, under a key from the
//! device's bytes and the half Central gives ([`DeviceHalf`]). That record is the
//! client's own, so the master key is handed to it and taken back here, and
//! nowhere else in this crate.
use crate::{CryptoError, vault::MasterKey};
use ed25519_dalek::{Signature, VerifyingKey};
use std::fmt;
use zeroize::Zeroizing;

/// What every message starts with: the use and its version, closed by a zero
/// byte.
const LOGIN: &[u8] = b"baylee/quick/login/v1\0";
/// The longest origin a message names, in bytes.
const MAX_ORIGIN: usize = 512;
/// A public key nobody signs with here (RFC 8032 §7.1, test 1), which stands in
/// for a device that is not there, so that both cost the same check.
const NOBODY: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];

/// What a device signs to sign in: the context, the length of Central's origin
/// (two bytes, big endian) and the origin, the account, the device and Central's
/// nonce. Only the origin varies in length, and its length is said, so no two
/// requests share a message.
///
/// # Errors
/// An empty or overlong origin.
pub fn login_message(
    origin: &str,
    account: &[u8; 16],
    device: &[u8; 16],
    nonce: &[u8; 32],
) -> Result<Vec<u8>, CryptoError> {
    if origin.is_empty() || origin.len() > MAX_ORIGIN {
        return Err(CryptoError::Invalid);
    }
    let length = u16::try_from(origin.len()).map_err(|_| CryptoError::Invalid)?;
    let mut message = Vec::with_capacity(LOGIN.len() + 2 + origin.len() + 64);
    message.extend_from_slice(LOGIN);
    message.extend_from_slice(&length.to_be_bytes());
    message.extend_from_slice(origin.as_bytes());
    message.extend_from_slice(account);
    message.extend_from_slice(device);
    message.extend_from_slice(nonce);
    Ok(message)
}

/// Whether `public_key` may be a device's: one point, in its one spelling, whose
/// signatures say who made them. A key of small order would take a signature
/// anybody can write down.
#[must_use]
pub fn public_key_ok(public_key: &[u8; 32]) -> bool {
    VerifyingKey::from_bytes(public_key)
        .is_ok_and(|key| key.to_edwards().compress().to_bytes() == *public_key && !key.is_weak())
}

/// Whether `signature` is this device's over its [`login_message`]. Without a
/// device the same check is made against a key nobody has, and the answer is no.
#[must_use]
pub fn login_ok(
    known: Option<(&[u8; 32], &[u8; 16])>,
    origin: &str,
    device: &[u8; 16],
    nonce: &[u8; 32],
    signature: &[u8; 64],
) -> bool {
    let (public_key, account) = known.unwrap_or((&NOBODY, &[0; 16]));
    let Ok(message) = login_message(origin, account, device, nonce) else {
        return false;
    };
    let signed = VerifyingKey::from_bytes(public_key).is_ok_and(|key| {
        key.verify_strict(&message, &Signature::from_bytes(signature))
            .is_ok()
    });
    signed && known.is_some()
}

/// Central's half of what opens the master key a device keeps: 32 random bytes,
/// given when the device is added and at each of its sign-ins. They say nothing of
/// the key. Not clonable or serializable; Debug is redacted.
pub struct DeviceHalf(Zeroizing<[u8; Self::LEN]>);

impl fmt::Debug for DeviceHalf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceHalf([REDACTED])")
    }
}

impl DeviceHalf {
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
        if bytes.len() != Self::LEN {
            return Err(CryptoError::Invalid);
        }
        half.copy_from_slice(bytes);
        Ok(Self(half))
    }

    /// The bytes, for the client's record or Central's seal. Never log them.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

impl MasterKey {
    /// Lend the key to `keep`, which wraps it for a device under the device's
    /// secret and Central's half. The one way it leaves this crate unwrapped:
    /// `keep` copies it nowhere else and never logs it. Not there in a browser,
    /// whose page keeps the key from every caller
    /// (`docs/accounts/page-sign-in.md`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn lend_to_device<T>(&self, keep: impl FnOnce(&[u8; 32]) -> T) -> T {
        keep(self.expose())
    }

    /// The key a device's record gave back. The caller wipes its own copy.
    ///
    /// # Errors
    ///
    /// None: the length is right.
    pub fn from_device(bytes: &[u8; 32]) -> Result<Self, CryptoError> {
        Self::from_slice(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;
    use ed25519_dalek::{Signer, SigningKey};
    use std::fmt::Write as _;

    const ACCOUNT: [u8; 16] = [
        0x01, 0x94, 0x16, 0x01, 0x23, 0x45, 0x71, 0x23, 0x80, 0x00, 0x01, 0x23, 0x45, 0x67, 0x89,
        0xab,
    ];
    const DEVICE: [u8; 16] = [
        0x01, 0x94, 0x16, 0x01, 0x23, 0x46, 0x74, 0x56, 0x9a, 0xbc, 0x12, 0x34, 0x56, 0x78, 0x9a,
        0xbc,
    ];

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").unwrap();
            text
        })
    }

    fn bytes<const N: usize>(text: &str) -> [u8; N] {
        let byte = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).unwrap();
        std::array::from_fn(|at| byte(2 * at))
    }

    /// The client's own vectors (`baylee-quick`, `login_vectors`): its origin,
    /// nonce, public key and signature, made there from a device secret.
    #[test]
    fn the_clients_signatures_are_taken_and_nothing_beside_them() {
        for (origin, nonce, message, public_key, signature) in [
            (
                "https://central.example",
                [0xa0; 32],
                "001768747470733a2f2f63656e7472616c2e6578616d706c65",
                "1cb743e83732a5151bbe31c210015fdbfd6bbabd88af9f696fd8ad41ec48a559",
                "de693276e2f79f5b8a147cc5c7daec67fcfc8cb006393c24b860c79e1e4b88a2de8e87670df8876703200b99958a9854716ba003badf1f5ac3fc3ca5e070900a",
            ),
            (
                "https://central.example:8443",
                [0xa1; 32],
                "001c68747470733a2f2f63656e7472616c2e6578616d706c653a38343433",
                "4a2a759dcc46ff042afdbe54aae18601299894dec7f6cb53c9c96d7a8e34c3f1",
                "54026248001c805ed828ccb00ddea6389cd26d59984077c28f011069a502ee75b1ba96fcc190a31f60e309e263fcd9fecc9e9e81b696d4091543fd3acdfc5508",
            ),
        ] {
            assert_eq!(
                hex(&login_message(origin, &ACCOUNT, &DEVICE, &nonce).unwrap()),
                format!(
                    "6261796c65652f717569636b2f6c6f67696e2f763100{message}{}{}{}",
                    hex(&ACCOUNT),
                    hex(&DEVICE),
                    hex(&nonce)
                )
            );
            let (key, signature) = (bytes::<32>(public_key), bytes::<64>(signature));
            assert!(public_key_ok(&key));
            let known = Some((&key, &ACCOUNT));
            assert!(login_ok(known, origin, &DEVICE, &nonce, &signature));
            // each part of what was signed, and each byte of the signature
            let (mut account, mut device, mut other) = (ACCOUNT, DEVICE, nonce);
            account[15] ^= 1;
            device[15] ^= 1;
            other[31] ^= 1;
            assert!(!login_ok(
                Some((&key, &account)),
                origin,
                &DEVICE,
                &nonce,
                &signature
            ));
            assert!(!login_ok(known, origin, &device, &nonce, &signature));
            assert!(!login_ok(known, origin, &DEVICE, &other, &signature));
            for origin in [
                "https://central.example:1",
                "https://play.example",
                "http://central.example",
                "",
            ] {
                assert!(!login_ok(known, origin, &DEVICE, &nonce, &signature));
            }
            for at in 0..64 {
                let mut altered = signature;
                altered[at] ^= 1;
                assert!(
                    !login_ok(known, origin, &DEVICE, &nonce, &altered),
                    "byte {at}"
                );
            }
            assert!(!login_ok(None, origin, &DEVICE, &nonce, &signature));
        }
    }

    /// A signature the stand-in's own holder makes signs in nobody either.
    #[test]
    fn a_device_that_is_not_there_is_never_signed_in() {
        let seed = bytes::<32>("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
        let holder = SigningKey::from_bytes(&seed);
        assert_eq!(holder.verifying_key().to_bytes(), NOBODY);
        let nonce = [9; 32];
        let message = login_message("https://central.example", &[0; 16], &DEVICE, &nonce).unwrap();
        let signature = holder.sign(&message).to_bytes();
        assert!(!login_ok(
            None,
            "https://central.example",
            &DEVICE,
            &nonce,
            &signature
        ));
    }

    /// Keys anybody can sign for: the points of small order, and spellings that
    /// are not a point's own.
    #[test]
    fn a_key_that_proves_nothing_is_refused() {
        let mut identity = [0; 32];
        identity[0] = 1;
        let mut order_two = [0xff; 32];
        order_two[0] = 0xec;
        order_two[31] = 0x7f;
        let order_eight =
            bytes::<32>("26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05");
        // y = 1 written as p + 1
        let mut twice_spelled = [0xff; 32];
        twice_spelled[0] = 0xee;
        twice_spelled[31] = 0x7f;
        for weak in [[0; 32], identity, order_two, order_eight, twice_spelled] {
            assert!(!public_key_ok(&weak), "{}", hex(&weak));
        }
        // and the signature that every message has under such a key
        let mut forged = [0; 64];
        forged[0] = 1;
        for weak in [identity, order_two, order_eight] {
            assert!(!login_ok(
                Some((&weak, &ACCOUNT)),
                "https://central.example",
                &DEVICE,
                &[1; 32],
                &forged
            ));
        }
    }

    #[test]
    fn a_half_is_random_whole_and_not_printed() {
        let (one, two) = (
            DeviceHalf::generate().unwrap(),
            DeviceHalf::generate().unwrap(),
        );
        assert_ne!(one.as_bytes(), two.as_bytes());
        assert_eq!(
            DeviceHalf::from_bytes(one.as_bytes()).unwrap().as_bytes(),
            one.as_bytes()
        );
        for length in [0, 31, 33] {
            assert!(DeviceHalf::from_bytes(&vec![0; length]).is_err());
        }
        assert_eq!(format!("{one:?}"), "DeviceHalf([REDACTED])");
    }

    /// What a device kept opens what the account's key made.
    #[test]
    fn the_key_a_device_gives_back_is_the_accounts() {
        let master = MasterKey::generate().unwrap();
        let kept = master.lend_to_device(|key| Zeroizing::new(*key));
        let back = MasterKey::from_device(&kept).unwrap();
        let context = Context::new([1; 32], ACCOUNT, 1).unwrap();
        assert_eq!(
            back.key_check(context).unwrap().as_bytes(),
            master.key_check(context).unwrap().as_bytes()
        );
    }
}
