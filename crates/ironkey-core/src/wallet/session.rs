//! Session management for wallet unlock state

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use zeroize::{Zeroize, Zeroizing};

use crate::Result;

/// Session token file stored temporarily
#[derive(Debug, Serialize, Deserialize)]
pub struct SessionFile {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// Active session with decrypted seed
pub struct Session {
    /// Random session token
    token: String,
    /// Decrypted seed (zeroized on drop)
    seed: Zeroizing<Vec<u8>>,
    /// Session expiration time
    expires_at: DateTime<Utc>,
}

impl Session {
    /// Create a new session with the decrypted seed
    pub fn new(seed: Vec<u8>, timeout_secs: u64) -> Self {
        use rand::Rng;

        let token: String = rand::thread_rng()
            .sample_iter(&rand::distributions::Alphanumeric)
            .take(32)
            .map(char::from)
            .collect();

        let expires_at = Utc::now() + Duration::seconds(timeout_secs as i64);

        Self {
            token,
            seed: Zeroizing::new(seed),
            expires_at,
        }
    }

    /// Check if the session has expired
    pub fn is_expired(&self) -> bool {
        Utc::now() > self.expires_at
    }

    /// Get the decrypted seed
    pub fn seed(&self) -> &[u8] {
        &self.seed
    }

    /// Get the session token
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Get the expiration time
    pub fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }

    /// Save session token to file (not the seed!)
    pub fn save_token(&self, path: &PathBuf) -> Result<()> {
        let session_file = SessionFile {
            token: self.token.clone(),
            expires_at: self.expires_at,
        };

        let content = serde_json::to_string(&session_file).map_err(|e| {
            crate::Error::Serialization(format!("Failed to serialize session: {}", e))
        })?;

        std::fs::write(path, content)?;
        Ok(())
    }

    /// Load session token from file
    pub fn load_token(path: &PathBuf) -> Result<SessionFile> {
        if !path.exists() {
            return Err(crate::Error::SessionExpired);
        }

        let content = std::fs::read_to_string(path)?;
        let session: SessionFile = serde_json::from_str(&content)
            .map_err(|e| crate::Error::Serialization(format!("Failed to parse session: {}", e)))?;

        // Check if expired
        if Utc::now() > session.expires_at {
            // Clean up expired session file
            let _ = std::fs::remove_file(path);
            return Err(crate::Error::SessionExpired);
        }

        Ok(session)
    }

    /// Delete session file
    pub fn delete_token(path: &PathBuf) -> Result<()> {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Get the default session file path
    pub fn session_file_path() -> Result<PathBuf> {
        // Check for custom config dir (useful for testing)
        if let Ok(custom_dir) = std::env::var("IRONKEY_CONFIG_DIR") {
            return Ok(PathBuf::from(custom_dir).join("ironkey").join("session"));
        }

        // Use a temporary directory for session files
        let temp_dir = std::env::temp_dir();
        Ok(temp_dir.join("ironkey-session"))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Zeroizing handles the seed, but also zeroize the token
        self.token.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_session_creation() {
        let seed = vec![1u8; 64];
        let session = Session::new(seed.clone(), 900);

        assert!(!session.is_expired());
        assert_eq!(session.seed(), &seed);
        assert!(!session.token().is_empty());
    }

    #[test]
    fn test_session_expiration() {
        let seed = vec![1u8; 64];
        // Create a session that expires immediately
        let session = Session::new(seed, 0);

        // Wait a tiny bit
        std::thread::sleep(std::time::Duration::from_millis(10));

        assert!(session.is_expired());
    }

    #[test]
    fn test_session_token_save_load() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session");

        let seed = vec![1u8; 64];
        let session = Session::new(seed, 900);

        session.save_token(&path).unwrap();

        let loaded = Session::load_token(&path).unwrap();
        assert_eq!(loaded.token, session.token());
    }

    #[test]
    fn test_session_token_delete() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session");

        let seed = vec![1u8; 64];
        let session = Session::new(seed, 900);

        session.save_token(&path).unwrap();
        assert!(path.exists());

        Session::delete_token(&path).unwrap();
        assert!(!path.exists());
    }
}
