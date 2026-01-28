//! Elliptic curve operations (secp256k1, ed25519)

use crate::Result;

/// Derive a secp256k1 public key from a private key
pub fn secp256k1_derive_pubkey(private_key: &[u8]) -> Result<Vec<u8>> {
    use k256::elliptic_curve::sec1::ToEncodedPoint;
    use k256::SecretKey;

    if private_key.len() != 32 {
        return Err(crate::Error::Crypto(
            "Invalid secp256k1 private key length (expected 32 bytes)".to_string(),
        ));
    }

    let secret_key = SecretKey::from_slice(private_key)
        .map_err(|e| crate::Error::Crypto(format!("Invalid secp256k1 private key: {}", e)))?;

    let public_key = secret_key.public_key();

    // Return uncompressed public key (65 bytes: 0x04 || x || y)
    Ok(public_key.to_encoded_point(false).as_bytes().to_vec())
}

/// Derive a compressed secp256k1 public key from a private key
pub fn secp256k1_derive_pubkey_compressed(private_key: &[u8]) -> Result<Vec<u8>> {
    use k256::elliptic_curve::sec1::ToEncodedPoint;
    use k256::SecretKey;

    if private_key.len() != 32 {
        return Err(crate::Error::Crypto(
            "Invalid secp256k1 private key length (expected 32 bytes)".to_string(),
        ));
    }

    let secret_key = SecretKey::from_slice(private_key)
        .map_err(|e| crate::Error::Crypto(format!("Invalid secp256k1 private key: {}", e)))?;

    let public_key = secret_key.public_key();

    // Return compressed public key (33 bytes)
    Ok(public_key.to_encoded_point(true).as_bytes().to_vec())
}

/// Sign a message with secp256k1
pub fn secp256k1_sign(private_key: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    use k256::ecdsa::{signature::Signer, Signature, SigningKey};

    let signing_key = SigningKey::from_slice(private_key)
        .map_err(|e| crate::Error::Crypto(format!("Invalid signing key: {}", e)))?;

    let signature: Signature = signing_key.sign(message);
    Ok(signature.to_bytes().to_vec())
}

/// Derive an ed25519 public key from a private key (seed)
pub fn ed25519_derive_pubkey(seed: &[u8]) -> Result<Vec<u8>> {
    use ed25519_dalek::SigningKey;

    if seed.len() != 32 {
        return Err(crate::Error::Crypto(
            "Invalid ed25519 seed length (expected 32 bytes)".to_string(),
        ));
    }

    let mut seed_array = [0u8; 32];
    seed_array.copy_from_slice(seed);

    let signing_key = SigningKey::from_bytes(&seed_array);
    let public_key = signing_key.verifying_key();

    Ok(public_key.to_bytes().to_vec())
}

/// Sign a message with ed25519
pub fn ed25519_sign(seed: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    use ed25519_dalek::{Signer, SigningKey};

    if seed.len() != 32 {
        return Err(crate::Error::Crypto(
            "Invalid ed25519 seed length (expected 32 bytes)".to_string(),
        ));
    }

    let mut seed_array = [0u8; 32];
    seed_array.copy_from_slice(seed);

    let signing_key = SigningKey::from_bytes(&seed_array);
    let signature = signing_key.sign(message);

    Ok(signature.to_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secp256k1_derive_pubkey() {
        // Test vector from Bitcoin wiki
        let private_key =
            hex::decode("0000000000000000000000000000000000000000000000000000000000000001")
                .unwrap();

        let pubkey = secp256k1_derive_pubkey(&private_key).unwrap();

        // Uncompressed public key should be 65 bytes
        assert_eq!(pubkey.len(), 65);
        assert_eq!(pubkey[0], 0x04);
    }

    #[test]
    fn test_secp256k1_derive_pubkey_compressed() {
        let private_key =
            hex::decode("0000000000000000000000000000000000000000000000000000000000000001")
                .unwrap();

        let pubkey = secp256k1_derive_pubkey_compressed(&private_key).unwrap();

        // Compressed public key should be 33 bytes
        assert_eq!(pubkey.len(), 33);
    }

    #[test]
    fn test_ed25519_derive_pubkey() {
        let seed = [1u8; 32];

        let pubkey = ed25519_derive_pubkey(&seed).unwrap();

        // ed25519 public key should be 32 bytes
        assert_eq!(pubkey.len(), 32);
    }

    #[test]
    fn test_secp256k1_sign() {
        let private_key = [1u8; 32];
        let message = b"Hello, World!";

        let signature = secp256k1_sign(&private_key, message).unwrap();

        // ECDSA signature should be 64 bytes (r || s)
        assert_eq!(signature.len(), 64);
    }

    #[test]
    fn test_ed25519_sign() {
        let seed = [1u8; 32];
        let message = b"Hello, World!";

        let signature = ed25519_sign(&seed, message).unwrap();

        // ed25519 signature should be 64 bytes
        assert_eq!(signature.len(), 64);
    }
}
