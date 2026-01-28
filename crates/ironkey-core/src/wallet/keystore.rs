//! Encrypted wallet storage

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{encryption, kdf, EncryptedData};
use crate::Result;

/// Wallet file format version
const WALLET_VERSION: u32 = 1;

/// Wallet data stored on disk
#[derive(Debug, Serialize, Deserialize)]
pub struct WalletFile {
    pub version: u32,
    pub id: Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub encrypted_seed: EncryptedData,
}

impl WalletFile {
    /// Create a new wallet with the given seed
    pub fn create(seed: &[u8], password: &[u8]) -> Result<Self> {
        let salt = kdf::generate_salt();
        let key = kdf::derive_key(password, &salt)?;

        let encrypted_seed = encryption::encrypt(&key, seed, salt)?;

        Ok(Self {
            version: WALLET_VERSION,
            id: Uuid::new_v4(),
            created_at: chrono::Utc::now(),
            encrypted_seed,
        })
    }

    /// Decrypt and return the seed
    pub fn decrypt_seed(&self, password: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let key = kdf::derive_key(password, &self.encrypted_seed.salt)?;
        encryption::decrypt(&key, &self.encrypted_seed)
    }

    /// Load wallet from file
    pub fn load(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(crate::Error::WalletNotFound);
        }

        let content = std::fs::read_to_string(path)?;
        let wallet: WalletFile = serde_json::from_str(&content)
            .map_err(|e| crate::Error::Serialization(format!("Failed to parse wallet: {}", e)))?;

        Ok(wallet)
    }

    /// Save wallet to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let content = serde_json::to_string_pretty(self).map_err(|e| {
            crate::Error::Serialization(format!("Failed to serialize wallet: {}", e))
        })?;

        std::fs::write(path, content)?;
        Ok(())
    }

    /// Get the default wallet file path
    pub fn wallet_file_path() -> Result<PathBuf> {
        crate::config::Configuration::config_dir().map(|p| p.join("wallet.json"))
    }

    /// Check if a wallet exists at the default path
    pub fn exists() -> Result<bool> {
        Ok(Self::wallet_file_path()?.exists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_create_and_decrypt_wallet() {
        let seed = [1u8; 64];
        let password = b"test_password";

        let wallet = WalletFile::create(&seed, password).unwrap();
        let decrypted = wallet.decrypt_seed(password).unwrap();

        assert_eq!(decrypted.as_slice(), &seed);
    }

    #[test]
    fn test_decrypt_wrong_password() {
        let seed = [1u8; 64];
        let password = b"correct_password";
        let wrong_password = b"wrong_password";

        let wallet = WalletFile::create(&seed, password).unwrap();
        let result = wallet.decrypt_seed(wrong_password);

        assert!(result.is_err());
    }

    #[test]
    fn test_save_and_load_wallet() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("wallet.json");

        let seed = [1u8; 64];
        let password = b"test_password";

        let wallet = WalletFile::create(&seed, password).unwrap();
        wallet.save(&path).unwrap();

        let loaded = WalletFile::load(&path).unwrap();
        assert_eq!(loaded.id, wallet.id);

        let decrypted = loaded.decrypt_seed(password).unwrap();
        assert_eq!(decrypted.as_slice(), &seed);
    }

    #[test]
    fn test_wallet_version() {
        let seed = [1u8; 64];
        let password = b"test_password";

        let wallet = WalletFile::create(&seed, password).unwrap();
        assert_eq!(wallet.version, WALLET_VERSION);
    }
}
