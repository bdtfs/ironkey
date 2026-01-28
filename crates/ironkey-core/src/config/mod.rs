//! Configuration management

pub mod chains;

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::chains::ChainId;
use crate::Result;

/// Application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Configuration {
    /// Chainstack API key (optional)
    #[serde(default)]
    pub chainstack_api_key: Option<String>,

    /// Session timeout in seconds (default: 900 = 15 minutes)
    #[serde(default = "default_session_timeout")]
    pub session_timeout_secs: u64,

    /// Set of enabled chain IDs
    #[serde(default = "default_enabled_chains")]
    pub enabled_chains: HashSet<ChainId>,

    /// Custom RPC URL overrides per chain
    #[serde(default)]
    pub rpc_overrides: HashMap<ChainId, Vec<String>>,

    /// Whether YubiKey is enabled
    #[serde(default)]
    pub yubikey_enabled: bool,
}

fn default_session_timeout() -> u64 {
    900 // 15 minutes
}

fn default_enabled_chains() -> HashSet<ChainId> {
    let mut chains = HashSet::new();
    chains.insert(ChainId::Ethereum);
    chains.insert(ChainId::Solana);
    chains.insert(ChainId::Bitcoin);
    chains.insert(ChainId::Arbitrum);
    chains.insert(ChainId::Aptos);
    chains
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            chainstack_api_key: None,
            session_timeout_secs: default_session_timeout(),
            enabled_chains: default_enabled_chains(),
            rpc_overrides: HashMap::new(),
            yubikey_enabled: false,
        }
    }
}

impl Configuration {
    /// Load configuration from file
    pub fn load(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(path)?;
        let config: Configuration = toml::from_str(&content)
            .map_err(|e| crate::Error::Config(format!("Failed to parse config: {}", e)))?;

        Ok(config)
    }

    /// Save configuration to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| crate::Error::Config(format!("Failed to serialize config: {}", e)))?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::write(path, content)?;
        Ok(())
    }

    /// Enable a chain
    pub fn enable_chain(&mut self, chain: ChainId) {
        self.enabled_chains.insert(chain);
    }

    /// Disable a chain
    pub fn disable_chain(&mut self, chain: ChainId) {
        self.enabled_chains.remove(&chain);
    }

    /// Check if a chain is enabled
    pub fn is_chain_enabled(&self, chain: ChainId) -> bool {
        self.enabled_chains.contains(&chain)
    }

    /// Get the configuration directory path
    /// Checks IRONKEY_CONFIG_DIR environment variable first, then falls back to system default
    pub fn config_dir() -> Result<PathBuf> {
        // Check for environment variable override (useful for testing)
        if let Ok(custom_dir) = std::env::var("IRONKEY_CONFIG_DIR") {
            return Ok(PathBuf::from(custom_dir).join("ironkey"));
        }

        dirs::config_dir()
            .map(|p| p.join("ironkey"))
            .ok_or_else(|| crate::Error::Config("Could not determine config directory".to_string()))
    }

    /// Get the default config file path
    pub fn config_file_path() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Configuration::default();

        assert_eq!(config.session_timeout_secs, 900);
        assert!(config.enabled_chains.contains(&ChainId::Ethereum));
        assert!(config.enabled_chains.contains(&ChainId::Solana));
        assert!(config.enabled_chains.contains(&ChainId::Bitcoin));
        assert!(!config.yubikey_enabled);
    }

    #[test]
    fn test_enable_disable_chain() {
        let mut config = Configuration::default();

        // Disable Ethereum
        config.disable_chain(ChainId::Ethereum);
        assert!(!config.is_chain_enabled(ChainId::Ethereum));

        // Enable it again
        config.enable_chain(ChainId::Ethereum);
        assert!(config.is_chain_enabled(ChainId::Ethereum));
    }

    #[test]
    fn test_config_serialization() {
        let config = Configuration::default();
        let toml_str = toml::to_string_pretty(&config).unwrap();

        let parsed: Configuration = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.session_timeout_secs, config.session_timeout_secs);
    }
}
