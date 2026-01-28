//! Balance checking commands

use anyhow::{bail, Result};
use clap::Args;
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::chains::{
    bitcoin::BitcoinAdapter, evm::EvmAdapter, solana::SolanaAdapter, ChainAdapter, ChainId,
};
use ironkey_core::config::chains::get_default_chains;
use ironkey_core::config::Configuration;
use ironkey_core::wallet::{derive_account_for_chain, keystore::WalletFile, session::Session};

#[derive(Args)]
pub struct BalanceArgs {
    /// Specific chain to check balance for (e.g., eth, btc, sol)
    #[arg(long)]
    pub chain: Option<String>,

    /// Show all enabled chains
    #[arg(long)]
    pub all: bool,
}

#[derive(Serialize)]
struct BalanceOutput {
    chain: String,
    symbol: String,
    address: String,
    balance: String,
    balance_raw: String,
}

#[derive(Serialize)]
struct BalancesOutput {
    balances: Vec<BalanceOutput>,
    total_errors: usize,
}

pub async fn run_balance(args: BalanceArgs, format: OutputFormat) -> Result<()> {
    // Check for active session
    let session_path = Session::session_file_path()?;
    let _session_file = match Session::load_token(&session_path) {
        Ok(s) => s,
        Err(_) => bail!("Wallet is locked. Please run 'ironkey unlock' first."),
    };

    // Load wallet and decrypt seed
    let wallet_path = WalletFile::wallet_file_path()?;
    let wallet = WalletFile::load(&wallet_path)?;

    let password = std::env::var("IRONKEY_PASSWORD").unwrap_or_default();
    if password.is_empty() {
        bail!("Session token found but no password available. Please unlock again.");
    }

    let seed = wallet.decrypt_seed(password.as_bytes())?;

    // Load configuration to check enabled chains
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    // Determine which chains to query
    let chains_to_query: Vec<ChainId> = if args.all {
        // All enabled chains (filter by config)
        [
            ChainId::Ethereum,
            ChainId::Arbitrum,
            ChainId::Optimism,
            ChainId::Base,
            ChainId::Polygon,
            ChainId::Bitcoin,
            ChainId::Solana,
        ]
        .into_iter()
        .filter(|&chain_id| config.is_chain_enabled(chain_id))
        .collect()
    } else if let Some(chain_name) = &args.chain {
        // Specific chain (query even if disabled)
        vec![parse_chain_name(chain_name)?]
    } else {
        // Default: main enabled chains
        [ChainId::Ethereum, ChainId::Bitcoin, ChainId::Solana]
            .into_iter()
            .filter(|&chain_id| config.is_chain_enabled(chain_id))
            .collect()
    };

    let chains_config = get_default_chains();
    let mut balances = Vec::new();
    let mut errors = 0;

    if !format.is_json() {
        println!("\nFetching balances...\n");
    }

    for chain_id in chains_to_query {
        // Derive address for this chain
        let account = match derive_account_for_chain(&seed, chain_id) {
            Ok(acc) => acc,
            Err(e) => {
                if !format.is_json() {
                    eprintln!("Error deriving address for {}: {}", chain_id.name(), e);
                }
                errors += 1;
                continue;
            }
        };

        // Get RPC URLs for the chain (prefer config overrides, fallback to defaults)
        let rpc_urls = config
            .rpc_overrides
            .get(&chain_id)
            .cloned()
            .unwrap_or_else(|| {
                chains_config
                    .get(&chain_id)
                    .map(|c| c.rpc_urls.clone())
                    .unwrap_or_default()
            });

        if rpc_urls.is_empty() {
            if !format.is_json() {
                eprintln!("No RPC URLs configured for {}", chain_id.name());
            }
            errors += 1;
            continue;
        }

        // Query balance
        let balance_result = match chain_id {
            ChainId::Ethereum
            | ChainId::Arbitrum
            | ChainId::Optimism
            | ChainId::Base
            | ChainId::Polygon => {
                let adapter = EvmAdapter::new(chain_id, rpc_urls);
                adapter.get_balance(&account.address).await
            }
            ChainId::Bitcoin => {
                let adapter = BitcoinAdapter::new(rpc_urls);
                adapter.get_balance(&account.address).await
            }
            ChainId::Solana => {
                let adapter = SolanaAdapter::new(rpc_urls);
                adapter.get_balance(&account.address).await
            }
            _ => {
                if !format.is_json() {
                    eprintln!("Balance query not implemented for {}", chain_id.name());
                }
                errors += 1;
                continue;
            }
        };

        match balance_result {
            Ok(amount) => {
                balances.push(BalanceOutput {
                    chain: chain_id.name().to_string(),
                    symbol: chain_id.symbol().to_string(),
                    address: account.address.clone(),
                    balance: amount.to_human(chain_id.decimals()),
                    balance_raw: amount.raw().to_string(),
                });
            }
            Err(e) => {
                if !format.is_json() {
                    eprintln!("Error fetching balance for {}: {}", chain_id.name(), e);
                }
                errors += 1;
            }
        }
    }

    // Output results
    if format.is_json() {
        let output = BalancesOutput {
            balances,
            total_errors: errors,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        if balances.is_empty() {
            println!("No balances fetched. Check your network connection.");
        } else {
            println!("{:<20} {:<15} {:<50}", "Chain", "Balance", "Address");
            println!("{}", "-".repeat(85));
            for b in &balances {
                println!(
                    "{:<20} {:>10} {:<3} {}",
                    b.chain,
                    b.balance,
                    b.symbol,
                    truncate_address(&b.address, 20)
                );
            }
        }

        if errors > 0 {
            println!("\n{} chain(s) had errors fetching balance.", errors);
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
            "Unknown chain: {}. Supported: eth, btc, sol, arb, op, base, polygon",
            name
        ),
    }
}

fn truncate_address(address: &str, max_len: usize) -> String {
    if address.len() <= max_len {
        address.to_string()
    } else {
        let half = (max_len - 3) / 2;
        format!(
            "{}...{}",
            &address[..half],
            &address[address.len() - half..]
        )
    }
}
