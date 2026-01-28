//! Ironkey CLI
//!
//! Command-line interface for the Ironkey multi-chain cryptocurrency wallet.

use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};

mod commands;
mod error;
mod output;

/// Long version string with additional build info
const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\nMinimum Rust: ",
    env!("CARGO_PKG_RUST_VERSION"),
);

#[derive(Parser)]
#[command(name = "ironkey")]
#[command(author, version, about = "Multi-chain cryptocurrency wallet", long_about = None)]
#[command(long_version = LONG_VERSION)]
struct Cli {
    /// Output in JSON format
    #[arg(long, global = true)]
    json: bool,

    /// Custom config file path
    #[arg(long, global = true)]
    config: Option<std::path::PathBuf>,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new wallet
    Init(commands::init::InitArgs),
    /// Import wallet from mnemonic
    Import(commands::init::ImportArgs),
    /// Unlock wallet for session
    Unlock(commands::unlock::UnlockArgs),
    /// Lock wallet (end session)
    Lock,
    /// Show wallet addresses
    Address(commands::address::AddressArgs),
    /// Check balances
    Balance(commands::balance::BalanceArgs),
    /// Send cryptocurrency
    Send(commands::send::SendArgs),
    /// Check transaction status
    Tx(commands::send::TxArgs),
    /// Manage blockchain chains
    Chains(commands::chains::ChainsArgs),
    /// Manage configuration
    Config(commands::config::ConfigArgs),
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    if cli.verbose {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .init();
    }

    let output_format = if cli.json {
        output::OutputFormat::Json
    } else {
        output::OutputFormat::Human
    };

    let result = match cli.command {
        Commands::Init(args) => commands::init::run_init(args, output_format).await,
        Commands::Import(args) => commands::init::run_import(args, output_format).await,
        Commands::Unlock(args) => commands::unlock::run_unlock(args, output_format).await,
        Commands::Lock => commands::unlock::run_lock(output_format).await,
        Commands::Address(args) => commands::address::run_address(args, output_format).await,
        Commands::Balance(args) => commands::balance::run_balance(args, output_format).await,
        Commands::Send(args) => commands::send::run_send(args, output_format).await,
        Commands::Tx(args) => commands::send::run_tx(args, output_format).await,
        Commands::Chains(args) => commands::chains::run_chains(args, output_format).await,
        Commands::Config(args) => commands::config::run_config(args, output_format).await,
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "ironkey", &mut std::io::stdout());
            Ok(())
        }
    };

    match result {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            error::handle_error(&e, output_format);
            std::process::exit(error::exit_code(&e));
        }
    }
}
