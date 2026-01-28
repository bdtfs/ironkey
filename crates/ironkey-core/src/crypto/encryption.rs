//! AES-256-GCM encryption

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use zeroize::Zeroizing;

use super::EncryptedData;
use crate::Result;

/// Generate a random nonce for AES-GCM
pub fn generate_nonce() -> [u8; 12] {
    use rand::RngCore;
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce);
    nonce
}

/// Encrypt data using AES-256-GCM
pub fn encrypt(key: &[u8; 32], plaintext: &[u8], salt: [u8; 32]) -> Result<EncryptedData> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| crate::Error::Crypto(format!("Failed to create cipher: {}", e)))?;

    let nonce_bytes = generate_nonce();
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| crate::Error::Crypto(format!("Encryption failed: {}", e)))?;

    Ok(EncryptedData::new(ciphertext, nonce_bytes, salt))
}

/// Decrypt data using AES-256-GCM
pub fn decrypt(key: &[u8; 32], encrypted: &EncryptedData) -> Result<Zeroizing<Vec<u8>>> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| crate::Error::Crypto(format!("Failed to create cipher: {}", e)))?;

    let nonce = Nonce::from_slice(&encrypted.nonce);

    let plaintext = cipher
        .decrypt(nonce, encrypted.ciphertext.as_ref())
        .map_err(|_| crate::Error::Crypto("Decryption failed (wrong password?)".to_string()))?;

    Ok(Zeroizing::new(plaintext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = [1u8; 32];
        let salt = [2u8; 32];
        let plaintext = b"Hello, World!";

        let encrypted = encrypt(&key, plaintext, salt).unwrap();
        let decrypted = decrypt(&key, &encrypted).unwrap();

        assert_eq!(decrypted.as_slice(), plaintext);
    }

    #[test]
    fn test_decrypt_wrong_key() {
        let key1 = [1u8; 32];
        let key2 = [2u8; 32];
        let salt = [3u8; 32];
        let plaintext = b"Hello, World!";

        let encrypted = encrypt(&key1, plaintext, salt).unwrap();
        let result = decrypt(&key2, &encrypted);

        assert!(result.is_err());
    }

    #[test]
    fn test_different_nonces_different_ciphertext() {
        let key = [1u8; 32];
        let salt = [2u8; 32];
        let plaintext = b"Hello, World!";

        let encrypted1 = encrypt(&key, plaintext, salt).unwrap();
        let encrypted2 = encrypt(&key, plaintext, salt).unwrap();

        // Same plaintext should produce different ciphertexts due to random nonces
        assert_ne!(encrypted1.ciphertext, encrypted2.ciphertext);
        assert_ne!(encrypted1.nonce, encrypted2.nonce);
    }
}
