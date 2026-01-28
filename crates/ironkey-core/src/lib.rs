//! Ironkey Core Library
//!
//! Core functionality for the Ironkey multi-chain cryptocurrency wallet.
//! This library provides wallet management, cryptographic operations,
//! and chain abstraction for multiple blockchain networks.

pub mod chains;
pub mod config;
pub mod crypto;
pub mod error;
pub mod types;
pub mod wallet;

#[cfg(feature = "yubikey")]
pub mod yubikey;

pub use error::{Error, Result};
pub use types::Amount;
