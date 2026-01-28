//! Chain abstraction layer

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::types::Amount;
use crate::Result;

pub mod bitcoin;
pub mod evm;
pub mod rpc;
pub mod solana;

// Future chain adapters
// pub mod aptos;
// pub mod near;

/// Supported blockchain networks
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChainId {
    // EVM chains (secp256k1)
    Ethereum,
    Arbitrum,
    Optimism,
    Base,
    Polygon,
    // Non-EVM (secp256k1)
    Bitcoin,
    // ed25519 chains
    Solana,
    Aptos,
    Near,
}

impl ChainId {
    pub fn all() -> Vec<ChainId> {
        vec![
            ChainId::Ethereum,
            ChainId::Arbitrum,
            ChainId::Optimism,
            ChainId::Base,
            ChainId::Polygon,
            ChainId::Bitcoin,
            ChainId::Solana,
            ChainId::Aptos,
            ChainId::Near,
        ]
    }

    pub fn curve(&self) -> Curve {
        match self {
            ChainId::Ethereum
            | ChainId::Arbitrum
            | ChainId::Optimism
            | ChainId::Base
            | ChainId::Polygon
            | ChainId::Bitcoin => Curve::Secp256k1,
            ChainId::Solana | ChainId::Aptos | ChainId::Near => Curve::Ed25519,
        }
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            ChainId::Ethereum => "ETH",
            ChainId::Arbitrum => "ETH",
            ChainId::Optimism => "ETH",
            ChainId::Base => "ETH",
            ChainId::Polygon => "MATIC",
            ChainId::Bitcoin => "BTC",
            ChainId::Solana => "SOL",
            ChainId::Aptos => "APT",
            ChainId::Near => "NEAR",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            ChainId::Ethereum => "Ethereum Mainnet",
            ChainId::Arbitrum => "Arbitrum One",
            ChainId::Optimism => "Optimism",
            ChainId::Base => "Base",
            ChainId::Polygon => "Polygon",
            ChainId::Bitcoin => "Bitcoin Mainnet",
            ChainId::Solana => "Solana Mainnet",
            ChainId::Aptos => "Aptos Mainnet",
            ChainId::Near => "Near Mainnet",
        }
    }

    pub fn decimals(&self) -> u8 {
        match self {
            ChainId::Ethereum
            | ChainId::Arbitrum
            | ChainId::Optimism
            | ChainId::Base
            | ChainId::Polygon => 18,
            ChainId::Bitcoin => 8,
            ChainId::Solana => 9,
            ChainId::Aptos => 8,
            ChainId::Near => 24,
        }
    }

    pub fn derivation_path(&self) -> &'static str {
        match self {
            ChainId::Ethereum
            | ChainId::Arbitrum
            | ChainId::Optimism
            | ChainId::Base
            | ChainId::Polygon => "m/44'/60'/0'/0/0",
            ChainId::Bitcoin => "m/84'/0'/0'/0/0",
            ChainId::Solana => "m/44'/501'/0'/0'",
            ChainId::Aptos => "m/44'/637'/0'/0'/0'",
            ChainId::Near => "m/44'/397'/0'",
        }
    }
}

impl fmt::Display for ChainId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", format!("{:?}", self).to_lowercase())
    }
}

impl std::str::FromStr for ChainId {
    type Err = crate::Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "ethereum" | "eth" => Ok(ChainId::Ethereum),
            "arbitrum" | "arb" => Ok(ChainId::Arbitrum),
            "optimism" | "op" => Ok(ChainId::Optimism),
            "base" => Ok(ChainId::Base),
            "polygon" | "matic" => Ok(ChainId::Polygon),
            "bitcoin" | "btc" => Ok(ChainId::Bitcoin),
            "solana" | "sol" => Ok(ChainId::Solana),
            "aptos" | "apt" => Ok(ChainId::Aptos),
            "near" => Ok(ChainId::Near),
            _ => Err(crate::Error::Chain(format!("Unknown chain: {}", s))),
        }
    }
}

/// Cryptographic curve types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    Secp256k1,
    Ed25519,
}

/// Transaction status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxStatus {
    Pending,
    Broadcast,
    Confirmed,
    Failed,
}

/// Address format types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFormat {
    EthereumHex,
    Bech32,
    Base58Solana,
    HexAptos,
    NearAccountId,
}

/// Chain configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chain {
    pub id: ChainId,
    pub name: String,
    pub symbol: String,
    pub curve: Curve,
    pub rpc_urls: Vec<String>,
    pub explorer_url: Option<String>,
    pub enabled: bool,
}

impl Chain {
    pub fn default_for(id: ChainId) -> Self {
        Self {
            id,
            name: id.name().to_string(),
            symbol: id.symbol().to_string(),
            curve: id.curve(),
            rpc_urls: Vec::new(),
            explorer_url: None,
            enabled: true,
        }
    }
}

/// Unsigned transaction ready for signing
#[derive(Debug, Clone)]
pub struct UnsignedTx {
    pub chain: ChainId,
    pub data: Vec<u8>,
}

/// Signed transaction ready for broadcast
#[derive(Debug, Clone)]
pub struct SignedTx {
    pub chain: ChainId,
    pub data: Vec<u8>,
}

/// Chain adapter trait - abstraction for all blockchain operations
#[async_trait]
pub trait ChainAdapter: Send + Sync {
    /// Get the chain ID this adapter handles
    fn chain_id(&self) -> ChainId;

    /// Get the curve type for this chain
    fn curve_type(&self) -> Curve;

    /// Derive address from public key bytes
    fn derive_address(&self, pubkey: &[u8]) -> Result<String>;

    /// Validate an address for this chain
    fn validate_address(&self, address: &str) -> bool;

    /// Get balance for an address
    async fn get_balance(&self, address: &str) -> Result<Amount>;

    /// Build an unsigned transfer transaction
    async fn build_transfer(&self, from: &str, to: &str, amount: Amount) -> Result<UnsignedTx>;

    /// Sign a transaction with the provided private key
    fn sign(&self, tx: UnsignedTx, private_key: &[u8]) -> Result<SignedTx>;

    /// Broadcast a signed transaction
    async fn broadcast(&self, tx: SignedTx) -> Result<String>;

    /// Get transaction status by hash
    async fn get_tx_status(&self, tx_hash: &str) -> Result<TxStatus>;

    /// Estimate transaction fee
    async fn estimate_fee(&self, from: &str, to: &str, amount: Amount) -> Result<Amount>;
}
