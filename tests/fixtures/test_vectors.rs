//! Test vectors for mnemonic and key derivation

/// Standard BIP-39 test mnemonic (12 words)
pub const TEST_MNEMONIC_12: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Standard BIP-39 test mnemonic (24 words)
pub const TEST_MNEMONIC_24: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";

/// Seed derived from TEST_MNEMONIC_12 with empty passphrase
pub const TEST_SEED_12: &str = "5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc19a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4";

/// Expected Ethereum address from TEST_MNEMONIC_12 at m/44'/60'/0'/0/0
pub const EXPECTED_ETH_ADDRESS: &str = "0x9858EfFD232B4033E47d90003D41EC34EcaEda94";

/// Expected Bitcoin address from TEST_MNEMONIC_12 at m/84'/0'/0'/0/0 (Native SegWit)
pub const EXPECTED_BTC_ADDRESS_PREFIX: &str = "bc1q";

/// Helper function to get test seed as bytes
pub fn test_seed_bytes() -> Vec<u8> {
    hex::decode(TEST_SEED_12).unwrap()
}
