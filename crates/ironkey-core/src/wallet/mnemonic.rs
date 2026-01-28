//! BIP-39 mnemonic generation and validation

use bip39::{Language, Mnemonic};
use rand::RngCore;
use zeroize::Zeroizing;

use crate::Result;

/// Word count options for mnemonic
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordCount {
    Words12,
    Words24,
}

impl WordCount {
    /// Get the entropy size in bytes for this word count
    fn entropy_bytes(&self) -> usize {
        match self {
            WordCount::Words12 => 16, // 128 bits
            WordCount::Words24 => 32, // 256 bits
        }
    }
}

impl From<u8> for WordCount {
    fn from(count: u8) -> Self {
        match count {
            12 => WordCount::Words12,
            _ => WordCount::Words24, // Default to 24
        }
    }
}

/// Generate a new mnemonic phrase
pub fn generate_mnemonic(word_count: WordCount) -> Result<Mnemonic> {
    let mut entropy = vec![0u8; word_count.entropy_bytes()];
    rand::thread_rng().fill_bytes(&mut entropy);

    let mnemonic = Mnemonic::from_entropy(&entropy)
        .map_err(|e| crate::Error::Crypto(format!("Failed to generate mnemonic: {}", e)))?;

    Ok(mnemonic)
}

/// Validate and parse a mnemonic phrase
pub fn validate_mnemonic(phrase: &str) -> Result<Mnemonic> {
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, phrase)
        .map_err(|e| crate::Error::InvalidMnemonic(format!("{}", e)))?;

    Ok(mnemonic)
}

/// Derive seed from mnemonic (with optional passphrase)
pub fn mnemonic_to_seed(mnemonic: &Mnemonic, passphrase: &str) -> Zeroizing<[u8; 64]> {
    let seed = mnemonic.to_seed(passphrase);
    Zeroizing::new(seed)
}

/// Get the words from a mnemonic
pub fn mnemonic_words(mnemonic: &Mnemonic) -> Vec<String> {
    mnemonic.words().map(|w| w.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_mnemonic_12() {
        let mnemonic = generate_mnemonic(WordCount::Words12).unwrap();
        let words: Vec<_> = mnemonic.words().collect();
        assert_eq!(words.len(), 12);
    }

    #[test]
    fn test_generate_mnemonic_24() {
        let mnemonic = generate_mnemonic(WordCount::Words24).unwrap();
        let words: Vec<_> = mnemonic.words().collect();
        assert_eq!(words.len(), 24);
    }

    #[test]
    fn test_validate_valid_mnemonic() {
        // Standard test vector mnemonic
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let result = validate_mnemonic(phrase);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_invalid_mnemonic() {
        let phrase = "invalid mnemonic words that should fail validation completely";
        let result = validate_mnemonic(phrase);
        assert!(result.is_err());
    }

    #[test]
    fn test_mnemonic_to_seed_deterministic() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let mnemonic = validate_mnemonic(phrase).unwrap();

        let seed1 = mnemonic_to_seed(&mnemonic, "");
        let seed2 = mnemonic_to_seed(&mnemonic, "");

        assert_eq!(seed1.as_ref(), seed2.as_ref());
    }

    #[test]
    fn test_mnemonic_to_seed_different_passphrases() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let mnemonic = validate_mnemonic(phrase).unwrap();

        let seed1 = mnemonic_to_seed(&mnemonic, "");
        let seed2 = mnemonic_to_seed(&mnemonic, "password");

        assert_ne!(seed1.as_ref(), seed2.as_ref());
    }

    #[test]
    fn test_mnemonic_words() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let mnemonic = validate_mnemonic(phrase).unwrap();
        let words = mnemonic_words(&mnemonic);

        assert_eq!(words.len(), 12);
        assert_eq!(words[0], "abandon");
        assert_eq!(words[11], "about");
    }
}
