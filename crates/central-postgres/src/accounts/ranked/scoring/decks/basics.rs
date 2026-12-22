//! The basic lands, which a comparison of two lists leaves out. Two mono-red
//! decks share their Mountains and are still two decks.

use sea_orm::prelude::Uuid;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

/// The Oracle identities of every card with the supertype basic: the five,
/// Wastes, and the snow-covered six. A nonbasic land is a card like any other.
const ORACLE: [u128; 12] = [
    0xbc71_ebf6_2056_41f7_be35_b2e5_c34a_fa99, // Plains
    0xb2c6_aa39_2d2a_459c_a555_fb48_ba99_3373, // Island
    0x5671_9f6a_1a6c_4c0a_8d21_18f7_d735_0b68, // Swamp
    0xa3fb_7228_e76b_4e96_a40e_20b5_fed7_5685, // Mountain
    0xb34b_b2dc_c1af_4d77_b0b3_a0fb_342a_5fc6, // Forest
    0x05d2_4b0c_904a_46b6_b42a_96a4_d91a_0dd4, // Wastes
    0xac8c_c74d_e43b_4118_bba0_dfa8_b9c0_4d45, // Snow-Covered Plains
    0x5b24_60a5_6ae5_4cad_ba94_1a9e_98e6_e4c0, // Snow-Covered Island
    0xd823_9a86_7184_4005_ba1e_2ddd_cd75_6c47, // Snow-Covered Swamp
    0xca9f_660b_e07d_4f42_a46e_abd0_ca72_510c, // Snow-Covered Mountain
    0x5f0d_3be8_e63e_4ade_ae58_6b0c_14f2_ce6d, // Snow-Covered Forest
    0x46a0_7b53_ff58_4bd6_80dd_ded2_eb0e_29a3, // Snow-Covered Wastes
];

/// Their keys in a stored pool: the digest the client and the gateway give a
/// library card (Baylee's `ranked::rating_pool`), in lower-case hex.
static KEYS: LazyLock<Vec<String>> = LazyLock::new(|| {
    ORACLE
        .iter()
        .map(|oracle| {
            let mut digest = Sha256::new();
            digest.update(b"baylee-ranked-pool-card-v1\0");
            digest.update(Uuid::from_u128(*oracle).as_bytes());
            digest.update([0]);
            super::hex(&digest.finalize())
        })
        .collect()
});

pub(super) fn keys() -> &'static [String] {
    &KEYS
}

#[test]
fn the_keys_are_the_ones_a_gateway_sends() {
    // Forest, digested apart from this code.
    assert_eq!(
        keys()[4],
        "01bac6a8c354548a126a9ee0dc73f03cbfa8a95a3ab81498c10c13169cc2788b"
    );
    let distinct: std::collections::BTreeSet<_> = keys().iter().collect();
    assert_eq!(distinct.len(), 12);
}
