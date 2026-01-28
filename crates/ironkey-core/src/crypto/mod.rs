//! Cryptographic operations

pub mod curves;
pub mod encryption;
pub mod kdf;

use serde::{Deserialize, Serialize};

/// Encrypted data with associated metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedData {
    /// The encrypted ciphertext
    pub ciphertext: Vec<u8>,
    /// AES-GCM nonce (12 bytes)
    pub nonce: [u8; 12],
    /// Argon2id salt (32 bytes)
    pub salt: [u8; 32],
}

impl EncryptedData {
    pub fn new(ciphertext: Vec<u8>, nonce: [u8; 12], salt: [u8; 32]) -> Self {
        Self {
            ciphertext,
            nonce,
            salt,
        }
    }
}
