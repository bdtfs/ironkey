//! Chain management commands

use anyhow::{bail, Result};
use clap::{Args, Subcommand};
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::chains::ChainId;
use ironkey_core::config::chains::get_default_chains;
use ironkey_core::config::Configuration;

#[derive(Args)]
pub struct ChainsArgs {
    #[command(subcommand)]
    pub command: ChainsCommand,
}

#[derive(Subcommand)]
pub enum ChainsCommand {
    /// List available chains
    List,
    /// Enable a chain
    Enable {
        /// Chain to enable (e.g., eth, btc, sol)
        chain: String,
    },
    /// Disable a chain
    Disable {
        /// Chain to disable
        chain: String,
    },
}

#[derive(Serialize)]
struct ChainInfo {
    id: String,
    name: String,
    symbol: String,
    curve: String,
    enabled: bool,
    rpc_urls: Vec<String>,
}

#[derive(Serialize)]
struct ChainsListOutput {
    chains: Vec<ChainInfo>,
}

#[derive(Serialize)]
struct ChainActionOutput {
    message: String,
    chain: String,
    enabled: bool,
}

pub async fn run_chains(args: ChainsArgs, format: OutputFormat) -> Result<()> {
    match args.command {
        ChainsCommand::List => list_chains(format),
        ChainsCommand::Enable { chain } => enable_chain(&chain, format),
        ChainsCommand::Disable { chain } => disable_chain(&chain, format),
    }
}

fn list_chains(format: OutputFormat) -> Result<()> {
    // Load current config to get enabled chains
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    let chains = get_default_chains();

    let mut chain_infos: Vec<ChainInfo> = chains
        .values()
        .map(|c| ChainInfo {
            id: c.id.to_string(),
            name: c.name.clone(),
            symbol: c.symbol.clone(),
            curve: format!("{:?}", c.curve),
            enabled: config.is_chain_enabled(c.id),
            rpc_urls: c.rpc_urls.clone(),
        })
        .collect();

    // Sort by name
    chain_infos.sort_by(|a, b| a.name.cmp(&b.name));

    if format.is_json() {
        let output = ChainsListOutput {
            chains: chain_infos,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("\nSupported Chains:\n");
        println!(
            "{:<20} {:<8} {:<12} {:<10}",
            "Name", "Symbol", "Curve", "Enabled"
        );
        println!("{}", "-".repeat(50));
        for c in &chain_infos {
            let status = if c.enabled { "Yes" } else { "No" };
            println!(
                "{:<20} {:<8} {:<12} {:<10}",
                c.name, c.symbol, c.curve, status
            );
        }
        println!("\nUse 'ironkey chains enable <chain>' to enable a chain.");
        println!("Use 'ironkey chains disable <chain>' to disable a chain.");
    }

    Ok(())
}

fn enable_chain(chain_name: &str, format: OutputFormat) -> Result<()> {
    let chain_id = parse_chain_name(chain_name)?;

    // Load config, modify, and save
    let config_path = Configuration::config_file_path()?;
    let mut config = Configuration::load(&config_path)?;

    config.enable_chain(chain_id);
    config.save(&config_path)?;

    if format.is_json() {
        let output = ChainActionOutput {
            message: format!("Chain {} enabled", chain_id.name()),
            chain: chain_id.to_string(),
            enabled: true,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Chain '{}' enabled.", chain_id.name());
    }

    Ok(())
}

fn disable_chain(chain_name: &str, format: OutputFormat) -> Result<()> {
    let chain_id = parse_chain_name(chain_name)?;

    // Load config, modify, and save
    let config_path = Configuration::config_file_path()?;
    let mut config = Configuration::load(&config_path)?;

    config.disable_chain(chain_id);
    config.save(&config_path)?;

    if format.is_json() {
        let output = ChainActionOutput {
            message: format!("Chain {} disabled", chain_id.name()),
            chain: chain_id.to_string(),
            enabled: false,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Chain '{}' disabled.", chain_id.name());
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
            "Unknown chain: '{}'. Use 'ironkey chains list' to see available chains.",
            name
        ),
    }
}
