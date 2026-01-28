//! Transaction sending and status commands

use anyhow::{bail, Result};
use clap::Args;
use dialoguer::Confirm;
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::chains::{
    bitcoin::BitcoinAdapter, evm::EvmAdapter, solana::SolanaAdapter, ChainAdapter, ChainId,
};
use ironkey_core::config::chains::get_default_chains;
use ironkey_core::config::Configuration;
use ironkey_core::types::Amount;
use ironkey_core::wallet::{derive_account_for_chain, keystore::WalletFile, session::Session};

#[derive(Args)]
pub struct SendArgs {
    /// Target chain
    #[arg(long)]
    pub chain: String,

    /// Recipient address
    #[arg(long)]
    pub to: String,

    /// Amount to send (in human-readable format, e.g., "0.1" for 0.1 ETH)
    #[arg(long)]
    pub amount: String,

    /// Token symbol for non-native transfers
    #[arg(long)]
    pub token: Option<String>,

    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    pub yes: bool,
}

#[derive(Args)]
pub struct TxArgs {
    /// Transaction hash to check
    pub tx_hash: String,

    /// Chain the transaction was sent on
    #[arg(long)]
    pub chain: String,
}

#[derive(Serialize)]
struct SendOutput {
    chain: String,
    from: String,
    to: String,
    amount: String,
    tx_hash: String,
    status: String,
}

#[derive(Serialize)]
struct TxStatusOutput {
    tx_hash: String,
    chain: String,
    status: String,
}

pub async fn run_send(args: SendArgs, format: OutputFormat) -> Result<()> {
    // Token transfers not yet supported
    if args.token.is_some() {
        bail!(
            "Token transfers are not yet supported. Only native currency transfers are available."
        );
    }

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

    // Parse chain
    let chain_id = parse_chain_name(&args.chain)?;

    // Derive account for the chain
    let account = derive_account_for_chain(&seed, chain_id)?;

    // Parse amount
    let amount = Amount::from_human(&args.amount, chain_id.decimals())
        .ok_or_else(|| anyhow::anyhow!("Invalid amount: {}", args.amount))?;

    // Load configuration for RPC overrides
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    // Get RPC URLs (prefer config overrides, fallback to defaults)
    let chains_config = get_default_chains();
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
        bail!("No RPC URLs configured for {}", chain_id.name());
    }

    // Estimate fee and get balance
    let (fee, balance, adapter): (Amount, Amount, Box<dyn ChainAdapter>) = match chain_id {
        ChainId::Ethereum
        | ChainId::Arbitrum
        | ChainId::Optimism
        | ChainId::Base
        | ChainId::Polygon => {
            let adapter = EvmAdapter::new(chain_id, rpc_urls);
            let fee = adapter
                .estimate_fee(&account.address, &args.to, amount)
                .await?;
            let balance = adapter.get_balance(&account.address).await?;
            (fee, balance, Box::new(adapter))
        }
        ChainId::Bitcoin => {
            let adapter = BitcoinAdapter::new(rpc_urls);
            let fee = adapter
                .estimate_fee(&account.address, &args.to, amount)
                .await?;
            let balance = adapter.get_balance(&account.address).await?;
            (fee, balance, Box::new(adapter))
        }
        ChainId::Solana => {
            let adapter = SolanaAdapter::new(rpc_urls);
            let fee = adapter
                .estimate_fee(&account.address, &args.to, amount)
                .await?;
            let balance = adapter.get_balance(&account.address).await?;
            (fee, balance, Box::new(adapter))
        }
        _ => bail!("Chain {} is not yet supported for sending", chain_id.name()),
    };

    // Check sufficient balance
    let total_needed = amount.raw() + fee.raw();
    if balance.raw() < total_needed {
        bail!(
            "Insufficient balance. Need {} {} (including fee), but have {} {}",
            Amount::from_raw(total_needed, chain_id.decimals()).to_human(chain_id.decimals()),
            chain_id.symbol(),
            balance.to_human(chain_id.decimals()),
            chain_id.symbol()
        );
    }

    // Confirmation prompt
    if !format.is_json() && !args.yes {
        println!("\nTransaction Summary:");
        println!("  Chain:    {}", chain_id.name());
        println!("  From:     {}", account.address);
        println!("  To:       {}", args.to);
        println!(
            "  Amount:   {} {}",
            amount.to_human(chain_id.decimals()),
            chain_id.symbol()
        );
        println!(
            "  Fee:      ~{} {}",
            fee.to_human(chain_id.decimals()),
            chain_id.symbol()
        );
        println!(
            "  Total:    {} {}",
            Amount::from_raw(total_needed, chain_id.decimals()).to_human(chain_id.decimals()),
            chain_id.symbol()
        );
        println!();

        if !Confirm::new()
            .with_prompt("Do you want to proceed?")
            .default(false)
            .interact()?
        {
            bail!("Transaction cancelled by user");
        }
    }

    // Build transaction
    let unsigned_tx = adapter
        .build_transfer(&account.address, &args.to, amount)
        .await?;

    // Sign transaction
    let signed_tx = adapter.sign(unsigned_tx, &*account.private_key)?;

    // Broadcast transaction
    if !format.is_json() {
        println!("Broadcasting transaction...");
    }

    let tx_hash = adapter.broadcast(signed_tx).await?;

    // Output result
    if format.is_json() {
        let output = SendOutput {
            chain: chain_id.name().to_string(),
            from: account.address,
            to: args.to,
            amount: amount.to_human(chain_id.decimals()),
            tx_hash: tx_hash.clone(),
            status: "broadcast".to_string(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("\nTransaction broadcast successfully!");
        println!("  TX Hash: {}", tx_hash);
        println!(
            "\nUse 'ironkey tx {} --chain {}' to check status",
            tx_hash, args.chain
        );
    }

    Ok(())
}

pub async fn run_tx(args: TxArgs, format: OutputFormat) -> Result<()> {
    // Parse chain
    let chain_id = parse_chain_name(&args.chain)?;

    // Load configuration for RPC overrides
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    // Get RPC URLs (prefer config overrides, fallback to defaults)
    let chains_config = get_default_chains();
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
        bail!("No RPC URLs configured for {}", chain_id.name());
    }

    // Get transaction status
    let status = match chain_id {
        ChainId::Ethereum
        | ChainId::Arbitrum
        | ChainId::Optimism
        | ChainId::Base
        | ChainId::Polygon => {
            let adapter = EvmAdapter::new(chain_id, rpc_urls);
            adapter.get_tx_status(&args.tx_hash).await?
        }
        ChainId::Bitcoin => {
            let adapter = BitcoinAdapter::new(rpc_urls);
            adapter.get_tx_status(&args.tx_hash).await?
        }
        ChainId::Solana => {
            let adapter = SolanaAdapter::new(rpc_urls);
            adapter.get_tx_status(&args.tx_hash).await?
        }
        _ => bail!("Transaction status not supported for {}", chain_id.name()),
    };

    let status_str = match status {
        ironkey_core::chains::TxStatus::Pending => "pending",
        ironkey_core::chains::TxStatus::Broadcast => "broadcast",
        ironkey_core::chains::TxStatus::Confirmed => "confirmed",
        ironkey_core::chains::TxStatus::Failed => "failed",
    };

    if format.is_json() {
        let output = TxStatusOutput {
            tx_hash: args.tx_hash,
            chain: chain_id.name().to_string(),
            status: status_str.to_string(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Transaction: {}", args.tx_hash);
        println!("Chain:       {}", chain_id.name());
        println!("Status:      {}", status_str);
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
