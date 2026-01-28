//! Address display commands

use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::chains::ChainId;
use ironkey_core::config::Configuration;
use ironkey_core::wallet::{
    derive_account_for_chain, derive_accounts, keystore::WalletFile, session::Session,
};

#[derive(Args)]
pub struct AddressArgs {
    /// Specific chain to show address for
    #[arg(long)]
    pub chain: Option<String>,

    /// Show addresses for all enabled chains
    #[arg(long)]
    pub all: bool,
}

#[derive(Serialize)]
struct AddressOutput {
    chain: String,
    symbol: String,
    address: String,
    derivation_path: String,
}

#[derive(Serialize)]
struct AddressesOutput {
    addresses: Vec<AddressOutput>,
}

pub async fn run_address(args: AddressArgs, format: OutputFormat) -> Result<()> {
    // Check for active session
    let session_path = Session::session_file_path()?;
    let _session_file = match Session::load_token(&session_path) {
        Ok(s) => s,
        Err(_) => bail!("Wallet is locked. Please run 'ironkey unlock' first."),
    };

    // Load wallet and decrypt seed
    let wallet_path = WalletFile::wallet_file_path()?;
    let wallet = WalletFile::load(&wallet_path)?;

    // Get password from environment (session should have validated already)
    let password = std::env::var("IRONKEY_PASSWORD").unwrap_or_default();
    if password.is_empty() {
        bail!("Session token found but no password available. Please unlock again.");
    }

    let seed = wallet.decrypt_seed(password.as_bytes())?;

    // Load configuration to check enabled chains
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    let addresses = if args.all {
        // Show all enabled chains
        let accounts = derive_accounts(&seed)?;
        let mut outputs: Vec<AddressOutput> = accounts
            .iter()
            .filter(|(chain_id, _)| config.is_chain_enabled(**chain_id))
            .map(|(chain_id, account)| AddressOutput {
                chain: chain_id.name().to_string(),
                symbol: chain_id.symbol().to_string(),
                address: account.address.clone(),
                derivation_path: account.derivation_path.clone(),
            })
            .collect();
        outputs.sort_by(|a, b| a.chain.cmp(&b.chain));
        outputs
    } else if let Some(chain_name) = &args.chain {
        // Show specific chain (even if disabled)
        let chain_id = parse_chain_name(chain_name)?;
        let account = derive_account_for_chain(&seed, chain_id)?;
        vec![AddressOutput {
            chain: chain_id.name().to_string(),
            symbol: chain_id.symbol().to_string(),
            address: account.address,
            derivation_path: account.derivation_path,
        }]
    } else {
        // Default: show common enabled chains (Ethereum, Bitcoin, Solana)
        let common_chains = [ChainId::Ethereum, ChainId::Bitcoin, ChainId::Solana];
        common_chains
            .iter()
            .filter(|&&chain_id| config.is_chain_enabled(chain_id))
            .filter_map(|&chain_id| {
                derive_account_for_chain(&seed, chain_id)
                    .ok()
                    .map(|account| AddressOutput {
                        chain: chain_id.name().to_string(),
                        symbol: chain_id.symbol().to_string(),
                        address: account.address,
                        derivation_path: account.derivation_path,
                    })
            })
            .collect()
    };

    if format.is_json() {
        let output = AddressesOutput { addresses };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("\nWallet Addresses:\n");
        for addr in &addresses {
            println!("{} ({}):", addr.chain, addr.symbol);
            println!("  Address: {}", addr.address);
            println!("  Path:    {}", addr.derivation_path);
            println!();
        }
    }

    Ok(())
}

fn parse_chain_name(name: &str) -> Result<ChainId> {
    match name.to_lowercase().as_str() {
        "ethereum" | "eth" => Ok(ChainId::Ethereum),
        "arbitrum" | "arb" => Ok(ChainId::Arbitrum),
        "optimism" | "op" => Ok(ChainId::Optimism),
        "base" => Ok(ChainId::Base),
        "polygon" | "matic" => Ok(ChainId::Polygon),
        "bitcoin" | "btc" => Ok(ChainId::Bitcoin),
        "solana" | "sol" => Ok(ChainId::Solana),
        "aptos" | "apt" => Ok(ChainId::Aptos),
        "near" => Ok(ChainId::Near),
        _ => bail!(
            "Unknown chain: {}. Use --all to see supported chains.",
            name
        ),
    }
}
