//! Chain definitions and default RPC configuration

use std::collections::HashMap;

use crate::chains::{Chain, ChainId};

/// Get default chain configuration
pub fn default_chains() -> HashMap<ChainId, Chain> {
    let mut chains = HashMap::new();

    // EVM chains
    chains.insert(
        ChainId::Ethereum,
        Chain {
            id: ChainId::Ethereum,
            name: "Ethereum Mainnet".to_string(),
            symbol: "ETH".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec![
                "https://eth.llamarpc.com".to_string(),
                "https://rpc.ankr.com/eth".to_string(),
            ],
            explorer_url: Some("https://etherscan.io".to_string()),
            enabled: true,
        },
    );

    chains.insert(
        ChainId::Arbitrum,
        Chain {
            id: ChainId::Arbitrum,
            name: "Arbitrum One".to_string(),
            symbol: "ETH".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec![
                "https://arb1.arbitrum.io/rpc".to_string(),
                "https://rpc.ankr.com/arbitrum".to_string(),
            ],
            explorer_url: Some("https://arbiscan.io".to_string()),
            enabled: true,
        },
    );

    chains.insert(
        ChainId::Optimism,
        Chain {
            id: ChainId::Optimism,
            name: "Optimism".to_string(),
            symbol: "ETH".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec![
                "https://mainnet.optimism.io".to_string(),
                "https://rpc.ankr.com/optimism".to_string(),
            ],
            explorer_url: Some("https://optimistic.etherscan.io".to_string()),
            enabled: false,
        },
    );

    chains.insert(
        ChainId::Base,
        Chain {
            id: ChainId::Base,
            name: "Base".to_string(),
            symbol: "ETH".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec![
                "https://mainnet.base.org".to_string(),
                "https://rpc.ankr.com/base".to_string(),
            ],
            explorer_url: Some("https://basescan.org".to_string()),
            enabled: false,
        },
    );

    chains.insert(
        ChainId::Polygon,
        Chain {
            id: ChainId::Polygon,
            name: "Polygon".to_string(),
            symbol: "MATIC".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec![
                "https://polygon-rpc.com".to_string(),
                "https://rpc.ankr.com/polygon".to_string(),
            ],
            explorer_url: Some("https://polygonscan.com".to_string()),
            enabled: false,
        },
    );

    // Bitcoin
    chains.insert(
        ChainId::Bitcoin,
        Chain {
            id: ChainId::Bitcoin,
            name: "Bitcoin Mainnet".to_string(),
            symbol: "BTC".to_string(),
            curve: crate::chains::Curve::Secp256k1,
            rpc_urls: vec!["https://blockstream.info/api".to_string()],
            explorer_url: Some("https://blockstream.info".to_string()),
            enabled: true,
        },
    );

    // Solana
    chains.insert(
        ChainId::Solana,
        Chain {
            id: ChainId::Solana,
            name: "Solana Mainnet".to_string(),
            symbol: "SOL".to_string(),
            curve: crate::chains::Curve::Ed25519,
            rpc_urls: vec!["https://api.mainnet-beta.solana.com".to_string()],
            explorer_url: Some("https://solscan.io".to_string()),
            enabled: true,
        },
    );

    // Aptos
    chains.insert(
        ChainId::Aptos,
        Chain {
            id: ChainId::Aptos,
            name: "Aptos Mainnet".to_string(),
            symbol: "APT".to_string(),
            curve: crate::chains::Curve::Ed25519,
            rpc_urls: vec!["https://fullnode.mainnet.aptoslabs.com".to_string()],
            explorer_url: Some("https://explorer.aptoslabs.com".to_string()),
            enabled: true,
        },
    );

    // Near
    chains.insert(
        ChainId::Near,
        Chain {
            id: ChainId::Near,
            name: "Near Mainnet".to_string(),
            symbol: "NEAR".to_string(),
            curve: crate::chains::Curve::Ed25519,
            rpc_urls: vec!["https://rpc.mainnet.near.org".to_string()],
            explorer_url: Some("https://nearblocks.io".to_string()),
            enabled: false,
        },
    );

    chains
}

/// Load chains from TOML file or use defaults
pub fn load_chains(_path: &std::path::Path) -> HashMap<ChainId, Chain> {
    // For now, just return defaults
    // TODO: Load from chains.toml and merge with defaults
    default_chains()
}

/// Get default chains (alias for default_chains)
pub fn get_default_chains() -> HashMap<ChainId, Chain> {
    default_chains()
}
