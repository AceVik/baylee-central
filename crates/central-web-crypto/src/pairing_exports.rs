//! Browser→client pairing exports (`docs/accounts/pairing.md` §"Pairing"): a thin
//! shell over [`crate::flow`]. The master key never leaves WebAssembly memory;
//! the state is consumed on approval (or freed on cancel), wiping every secret.

use crate::exports::{LoginKey, refused};
use crate::flow::{self, PairApproved, PairingFlow};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

/// A pairing under way in the crypto Worker. Holds the master key and one-time
/// secret `S` until consumed by [`pair_approve`] or freed on cancel.
#[wasm_bindgen]
pub struct Pairing {
    state: PairingFlow,
    key_check: Vec<u8>,
    secret: Vec<u8>,
}

#[wasm_bindgen]
impl Pairing {
    /// The account's 32-byte one-way key check (for `SetKeyCheck` if unset).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn key_check(&self) -> Vec<u8> {
        self.key_check.clone()
    }

    /// The 32-byte one-time secret `S` carried in `baylee://pair`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn secret(&self) -> Vec<u8> {
        self.secret.clone()
    }

    /// Verify a client's pairing claim MAC under `S` and return the `XXX-XXX`
    /// comparison code.
    ///
    /// # Errors
    ///
    /// `rejected` if the claim MAC does not verify or any field has the wrong
    /// length.
    pub fn verify_claim(
        &self,
        handle: &[u8],
        public_key: &[u8],
        challenge: &[u8],
        mac: &[u8],
    ) -> Result<String, JsError> {
        flow::pair_verify_claim(&self.state, handle, public_key, challenge, mac).map_err(refused)
    }
}

/// A finished pairing approval: what `PairApprove` sends.
#[wasm_bindgen]
pub struct PairApproval(PairApproved);

#[wasm_bindgen]
impl PairApproval {
    /// The 80-byte HPKE-sealed master key.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn sealed(&self) -> Vec<u8> {
        self.0.sealed.to_vec()
    }

    /// The 32-byte approval proof under the account's key check.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn proof(&self) -> Vec<u8> {
        self.0.proof.to_vec()
    }
}

/// Unwrap `BrowserSession`'s `wrapped_master` inside the Worker to begin a
/// browser→client pairing.
///
/// # Errors
///
/// `rejected` if the wrapper is malformed or does not open; `unavailable`
/// without randomness.
#[wasm_bindgen]
pub fn pair_unlock(state: LoginKey, wrapped_master: &[u8]) -> Result<Pairing, JsError> {
    let (state, key_check, secret) =
        flow::pair_unlock(state.state, wrapped_master).map_err(refused)?;
    Ok(Pairing {
        state,
        key_check: key_check.to_vec(),
        secret: secret.to_vec(),
    })
}

/// Seal the master key to the claimed client's key and produce the approval
/// proof, consuming and wiping the pairing state.
///
/// # Errors
///
/// `rejected` for malformed inputs or an invalid client public key.
#[wasm_bindgen]
pub fn pair_approve(
    state: Pairing,
    handle: &[u8],
    expires_at: i64,
    public_key: &[u8],
    challenge: &[u8],
) -> Result<PairApproval, JsError> {
    flow::pair_approve(state.state, handle, expires_at, public_key, challenge)
        .map(PairApproval)
        .map_err(refused)
}
