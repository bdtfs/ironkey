//! Wallet management

pub mod keystore;
pub mod mnemonic;
pub mod session;

use std::collections::HashMap;

use crate::chains::ChainId;
use crate::Result;
use zeroize::Zeroizing;

/// Derived account for a specific chain
#[derive(Clone)]
pub struct Account {
    pub chain_id: ChainId,
    pub derivation_path: String,
    pub public_key: Vec<u8>,
    pub private_key: Zeroizing<[u8; 32]>,
    pub address: String,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("chain_id", &self.chain_id)
            .field("derivation_path", &self.derivation_path)
            .field("public_key", &self.public_key)
            .field("private_key", &"[REDACTED]")
            .field("address", &self.address)
            .finish()
    }
}

/// Derive accounts for all supported chains from a seed
pub fn derive_accounts(seed: &[u8]) -> Result<HashMap<ChainId, Account>> {
    let mut accounts = HashMap::new();

    for chain_id in ChainId::all() {
        let account = derive_account_for_chain(seed, chain_id)?;
        accounts.insert(chain_id, account);
    }

    Ok(accounts)
}

/// Derive account for a specific chain from seed
pub fn derive_account_for_chain(seed: &[u8], chain_id: ChainId) -> Result<Account> {
    use crate::chains::{bitcoin::BitcoinAdapter, evm::EvmAdapter, solana::SolanaAdapter, Curve};
    use crate::crypto::curves::{
        ed25519_derive_pubkey, secp256k1_derive_pubkey, secp256k1_derive_pubkey_compressed,
    };
    use coins_bip32::path::DerivationPath;
    use coins_bip32::xkeys::XPriv;
    use k256::ecdsa::SigningKey;

    let derivation_path = chain_id.derivation_path();

    // Derive the key using BIP-32
    let xpriv = XPriv::root_from_seed(seed, None)
        .map_err(|e| crate::Error::Crypto(format!("Failed to derive root key: {}", e)))?;

    let path: DerivationPath = derivation_path
        .parse()
        .map_err(|e| crate::Error::Crypto(format!("Invalid derivation path: {}", e)))?;

    let derived = xpriv
        .derive_path(&path)
        .map_err(|e| crate::Error::Crypto(format!("Key derivation failed: {}", e)))?;

    // Get the private key bytes from the derived key via AsRef<SigningKey>
    let signing_key: &SigningKey = derived.as_ref();
    let private_key_bytes: [u8; 32] = signing_key.to_bytes().into();

    // Derive public key and address based on curve type
    let (public_key, address) = match chain_id.curve() {
        Curve::Secp256k1 => {
            match chain_id {
                ChainId::Bitcoin => {
                    // Bitcoin uses compressed public key
                    let pubkey = secp256k1_derive_pubkey_compressed(&private_key_bytes)?;
                    let address = BitcoinAdapter::pubkey_to_address(&pubkey)?;
                    (pubkey, address)
                }
                _ => {
                    // EVM chains use uncompressed public key
                    let pubkey = secp256k1_derive_pubkey(&private_key_bytes)?;
                    let address = EvmAdapter::pubkey_to_address(&pubkey)?;
                    (pubkey, address)
                }
            }
        }
        Curve::Ed25519 => {
            // For ed25519, the private key IS the seed
            let pubkey = ed25519_derive_pubkey(&private_key_bytes)?;
            let address = match chain_id {
                ChainId::Solana => SolanaAdapter::pubkey_to_address(&pubkey)?,
                ChainId::Aptos => {
                    // Aptos uses hex encoding with 0x prefix
                    format!("0x{}", hex::encode(&pubkey))
                }
                ChainId::Near => {
                    // Near uses base58 encoding
                    bs58::encode(&pubkey).into_string()
                }
                _ => unreachable!(),
            };
            (pubkey, address)
        }
    };

    Ok(Account {
        chain_id,
        derivation_path: derivation_path.to_string(),
        public_key,
        private_key: Zeroizing::new(private_key_bytes),
        address,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // BIP-39 test vector seed
    fn test_seed() -> Vec<u8> {
        // "abandon" x 11 + "about" mnemonic seed
        hex::decode("5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc19a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4").unwrap()
    }

    #[test]
    fn test_derive_ethereum_address() {
        let seed = test_seed();
        let account = derive_account_for_chain(&seed, ChainId::Ethereum).unwrap();

        // Verify the address starts with 0x
        assert!(account.address.starts_with("0x"));
        assert_eq!(account.address.len(), 42); // 0x + 40 hex chars
    }

    #[test]
    fn test_derive_bitcoin_address() {
        let seed = test_seed();
        let account = derive_account_for_chain(&seed, ChainId::Bitcoin).unwrap();

        // Verify the address is a bech32 address
        assert!(account.address.starts_with("bc1"));
    }

    #[test]
    fn test_derive_solana_address() {
        let seed = test_seed();
        let account = derive_account_for_chain(&seed, ChainId::Solana).unwrap();

        // Solana addresses are base58 encoded
        assert!(bs58::decode(&account.address).into_vec().is_ok());
    }

    #[test]
    fn test_derive_all_accounts() {
        let seed = test_seed();
        let accounts = derive_accounts(&seed).unwrap();

        // Should have all chains
        assert_eq!(accounts.len(), ChainId::all().len());

        // Each account should have a valid address
        for (chain_id, account) in &accounts {
            assert_eq!(account.chain_id, *chain_id);
            assert!(!account.address.is_empty());
        }
    }
}
