//! Cryptography shared by native clients, browser workers and Central.
//!
//! No HTTP, persistence, sessions or password-reset policy is provided; the
//! one server-side password check, the legacy store's (`legacy`, behind
//! `server`), derives and leaves the comparison and the policy to its caller.
//! TLS, trusted issuer configuration and account ownership remain mandatory.
//! Server key material is behind the opt-in `server` feature. Independent protocol
//! review and published-vector validation are release gates, not completed claims.
#![forbid(unsafe_code)]

pub mod chat;
mod context;
pub mod device;
#[cfg(feature = "jwt")]
pub mod jwt;
#[cfg(feature = "server")]
pub mod legacy;
pub mod opaque;
pub mod pairing;
pub mod proof;
#[cfg(feature = "server")]
pub mod sealed;
pub mod vault;

pub use context::Context;
/// Longest validity of a gateway JWT or its matching ranked seat presentation.
pub const GATEWAY_TOKEN_SECONDS: i64 = 3600;
/// Longest validity of a gateway JWT for one act of an administrator on one game.
pub const GATEWAY_ACT_SECONDS: i64 = 60;

use std::fmt;

/// Deliberately generic diagnostics: no password, proof or key content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CryptoError {
    /// Input is malformed, unsupported or not authenticated.
    Invalid,
    /// Operating-system randomness was unavailable.
    RandomnessUnavailable,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Invalid => "cryptographic operation rejected",
            Self::RandomnessUnavailable => "secure randomness unavailable",
        })
    }
}

impl std::error::Error for CryptoError {}
