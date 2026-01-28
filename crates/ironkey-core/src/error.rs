//! Error types for ironkey-core

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Wallet error: {0}")]
    Wallet(String),

    #[error("Cryptographic error: {0}")]
    Crypto(String),

    #[error("Chain error: {0}")]
    Chain(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Invalid mnemonic: {0}")]
    InvalidMnemonic(String),

    #[error("Invalid address: {0}")]
    InvalidAddress(String),

    #[error("Wallet is locked")]
    WalletLocked,

    #[error("Wallet not found")]
    WalletNotFound,

    #[error("Wallet already exists")]
    WalletAlreadyExists,

    #[error("Session expired")]
    SessionExpired,

    #[error("Insufficient balance")]
    InsufficientBalance,

    #[error("Transaction error: {0}")]
    Transaction(String),

    #[error("RPC error: {0}")]
    Rpc(String),

    #[error("Network error: {0}")]
    Network(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(String),
}

pub type Result<T> = std::result::Result<T, Error>;
