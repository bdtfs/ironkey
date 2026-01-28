//! Configuration management commands

use anyhow::{bail, Result};
use clap::{Args, Subcommand};
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::chains::ChainId;
use ironkey_core::config::Configuration;

#[derive(Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub command: ConfigCommand,
}

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Show current configuration
    Show,
    /// Set a configuration value
    Set {
        /// Configuration key (e.g., session_timeout, yubikey_enabled, rpc.eth)
        key: String,
        /// Configuration value
        value: String,
    },
    /// Get a configuration value
    Get {
        /// Configuration key (e.g., session_timeout, yubikey_enabled, rpc.eth)
        key: String,
    },
}

#[derive(Serialize)]
struct ConfigShowOutput {
    session_timeout_secs: u64,
    yubikey_enabled: bool,
    chainstack_api_key: Option<String>,
    rpc_overrides: std::collections::HashMap<String, Vec<String>>,
    config_path: String,
}

#[derive(Serialize)]
struct ConfigValueOutput {
    key: String,
    value: serde_json::Value,
}

#[derive(Serialize)]
struct ConfigSetOutput {
    message: String,
    key: String,
    value: serde_json::Value,
}

pub async fn run_config(args: ConfigArgs, format: OutputFormat) -> Result<()> {
    match args.command {
        ConfigCommand::Show => show_config(format),
        ConfigCommand::Set { key, value } => set_config(&key, &value, format),
        ConfigCommand::Get { key } => get_config(&key, format),
    }
}

fn show_config(format: OutputFormat) -> Result<()> {
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    // Convert rpc_overrides to use string keys for JSON output
    let rpc_overrides: std::collections::HashMap<String, Vec<String>> = config
        .rpc_overrides
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();

    if format.is_json() {
        let output = ConfigShowOutput {
            session_timeout_secs: config.session_timeout_secs,
            yubikey_enabled: config.yubikey_enabled,
            chainstack_api_key: config.chainstack_api_key.clone(),
            rpc_overrides,
            config_path: config_path.display().to_string(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("\nConfiguration:");
        println!("{}", "-".repeat(50));
        println!("Config file: {}", config_path.display());
        println!();
        println!("Session timeout: {} seconds", config.session_timeout_secs);
        println!("YubiKey enabled: {}", config.yubikey_enabled);
        println!(
            "Chainstack API key: {}",
            config.chainstack_api_key.as_deref().unwrap_or("(not set)")
        );

        if rpc_overrides.is_empty() {
            println!("RPC overrides: (none)");
        } else {
            println!("RPC overrides:");
            for (chain, urls) in &rpc_overrides {
                println!("  {}: {}", chain, urls.join(", "));
            }
        }

        println!();
        println!("Use 'ironkey config set <key> <value>' to change settings.");
        println!(
            "Available keys: session_timeout, yubikey_enabled, chainstack_api_key, rpc.<chain>"
        );
    }

    Ok(())
}

fn get_config(key: &str, format: OutputFormat) -> Result<()> {
    let config_path = Configuration::config_file_path()?;
    let config = Configuration::load(&config_path)?;

    let value: serde_json::Value = match key.to_lowercase().as_str() {
        "session_timeout" | "session_timeout_secs" | "timeout" => {
            serde_json::Value::Number(config.session_timeout_secs.into())
        }
        "yubikey_enabled" | "yubikey" => serde_json::Value::Bool(config.yubikey_enabled),
        "chainstack_api_key" | "api_key" => match &config.chainstack_api_key {
            Some(key) => serde_json::Value::String(key.clone()),
            None => serde_json::Value::Null,
        },
        key if key.starts_with("rpc.") => {
            let chain_name = &key[4..];
            let chain_id = parse_chain_name(chain_name)?;
            match config.rpc_overrides.get(&chain_id) {
                Some(urls) => serde_json::json!(urls),
                None => serde_json::Value::Array(vec![]),
            }
        }
        _ => bail!(
            "Unknown config key: '{}'. Available keys: session_timeout, yubikey_enabled, chainstack_api_key, rpc.<chain>",
            key
        ),
    };

    if format.is_json() {
        let output = ConfigValueOutput {
            key: key.to_string(),
            value: value.clone(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        match &value {
            serde_json::Value::Null => println!("{}: (not set)", key),
            serde_json::Value::Array(arr) if arr.is_empty() => println!("{}: (not set)", key),
            serde_json::Value::Array(arr) => {
                let urls: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                println!("{}: {}", key, urls.join(", "));
            }
            _ => println!("{}: {}", key, value),
        }
    }

    Ok(())
}

fn set_config(key: &str, value: &str, format: OutputFormat) -> Result<()> {
    let config_path = Configuration::config_file_path()?;
    let mut config = Configuration::load(&config_path)?;

    let json_value: serde_json::Value = match key.to_lowercase().as_str() {
        "session_timeout" | "session_timeout_secs" | "timeout" => {
            let timeout: u64 = value
                .parse()
                .map_err(|_| anyhow::anyhow!("Invalid timeout value: {}. Must be a positive integer.", value))?;
            config.session_timeout_secs = timeout;
            serde_json::Value::Number(timeout.into())
        }
        "yubikey_enabled" | "yubikey" => {
            let enabled = match value.to_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => true,
                "false" | "0" | "no" | "off" => false,
                _ => bail!("Invalid boolean value: {}. Use true/false, yes/no, or 1/0.", value),
            };
            config.yubikey_enabled = enabled;
            serde_json::Value::Bool(enabled)
        }
        "chainstack_api_key" | "api_key" => {
            if value.is_empty() || value == "null" || value == "none" {
                config.chainstack_api_key = None;
                serde_json::Value::Null
            } else {
                config.chainstack_api_key = Some(value.to_string());
                serde_json::Value::String(value.to_string())
            }
        }
        key if key.starts_with("rpc.") => {
            let chain_name = &key[4..];
            let chain_id = parse_chain_name(chain_name)?;

            if value.is_empty() || value == "null" || value == "none" {
                config.rpc_overrides.remove(&chain_id);
                serde_json::Value::Array(vec![])
            } else {
                // Support comma-separated URLs
                let urls: Vec<String> = value.split(',').map(|s| s.trim().to_string()).collect();
                config.rpc_overrides.insert(chain_id, urls.clone());
                serde_json::json!(urls)
            }
        }
        _ => bail!(
            "Unknown config key: '{}'. Available keys: session_timeout, yubikey_enabled, chainstack_api_key, rpc.<chain>",
            key
        ),
    };

    config.save(&config_path)?;

    if format.is_json() {
        let output = ConfigSetOutput {
            message: format!("Configuration '{}' updated", key),
            key: key.to_string(),
            value: json_value,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Configuration '{}' updated.", key);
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
