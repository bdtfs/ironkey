//! Wallet unlock and lock commands

use anyhow::{bail, Result};
use clap::Args;
use dialoguer::Password;
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::wallet::{keystore::WalletFile, session::Session};

/// Default session timeout in seconds (15 minutes per spec)
const DEFAULT_SESSION_TIMEOUT: u64 = 900;

#[derive(Args)]
pub struct UnlockArgs {
    /// Session duration in seconds (default: 900 = 15 minutes)
    #[arg(long, default_value_t = DEFAULT_SESSION_TIMEOUT)]
    pub timeout: u64,
}

#[derive(Serialize)]
struct UnlockOutput {
    message: String,
    expires_at: String,
}

#[derive(Serialize)]
struct LockOutput {
    message: String,
}

pub async fn run_unlock(args: UnlockArgs, format: OutputFormat) -> Result<()> {
    // Check if wallet exists
    let wallet_path = WalletFile::wallet_file_path()?;
    if !wallet_path.exists() {
        bail!("No wallet found. Create one with 'ironkey init' or import with 'ironkey import'.");
    }

    // Check if already unlocked
    let session_path = Session::session_file_path()?;
    if let Ok(session) = Session::load_token(&session_path) {
        if format.is_json() {
            let output = UnlockOutput {
                message: "Wallet already unlocked".to_string(),
                expires_at: session.expires_at.to_rfc3339(),
            };
            println!("{}", serde_json::to_string_pretty(&output)?);
        } else {
            println!("Wallet is already unlocked.");
            println!(
                "Session expires at: {}",
                session.expires_at.format("%Y-%m-%d %H:%M:%S UTC")
            );
        }
        return Ok(());
    }

    // Get password
    let password = if format.is_json() {
        std::env::var("IRONKEY_PASSWORD").unwrap_or_default()
    } else {
        Password::new()
            .with_prompt("Enter wallet password")
            .interact()?
    };

    if password.is_empty() {
        bail!("Password cannot be empty");
    }

    // Load and decrypt wallet to verify password
    let wallet = WalletFile::load(&wallet_path)?;
    let seed = wallet.decrypt_seed(password.as_bytes())?;

    // Create session
    let session = Session::new(seed.to_vec(), args.timeout);
    session.save_token(&session_path)?;

    // Output result
    if format.is_json() {
        let output = UnlockOutput {
            message: "Wallet unlocked successfully".to_string(),
            expires_at: session.expires_at().to_rfc3339(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Wallet unlocked successfully!");
        println!(
            "Session expires at: {}",
            session.expires_at().format("%Y-%m-%d %H:%M:%S UTC")
        );
        println!("\nYou can now run commands like:");
        println!("  ironkey address --all");
        println!("  ironkey balance --chain eth");
    }

    Ok(())
}

pub async fn run_lock(format: OutputFormat) -> Result<()> {
    let session_path = Session::session_file_path()?;

    // Delete session if it exists
    let was_locked = if session_path.exists() {
        Session::delete_token(&session_path)?;
        false
    } else {
        true
    };

    if format.is_json() {
        let output = LockOutput {
            message: if was_locked {
                "Wallet was already locked".to_string()
            } else {
                "Wallet locked successfully".to_string()
            },
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else if was_locked {
        println!("Wallet was already locked.");
    } else {
        println!("Wallet locked successfully.");
    }

    Ok(())
}
