//! Wallet initialization and import commands

use anyhow::{bail, Result};
use clap::Args;
use dialoguer::{Confirm, Input, Password};
use serde::Serialize;

use crate::output::OutputFormat;
use ironkey_core::wallet::{
    keystore::WalletFile,
    mnemonic::{generate_mnemonic, mnemonic_to_seed, mnemonic_words, validate_mnemonic, WordCount},
};

#[derive(Args)]
pub struct InitArgs {
    /// Mnemonic length (12 or 24 words)
    #[arg(long, default_value = "24")]
    pub words: u8,
}

#[derive(Args)]
pub struct ImportArgs {
    /// Space-separated mnemonic (alternative to interactive)
    #[arg(long)]
    pub mnemonic: Option<String>,

    /// Force overwrite existing wallet
    #[arg(long)]
    pub force: bool,
}

#[derive(Serialize)]
struct InitOutput {
    message: String,
    mnemonic: Vec<String>,
    wallet_path: String,
}

#[derive(Serialize)]
struct ImportOutput {
    message: String,
    wallet_path: String,
}

pub async fn run_init(args: InitArgs, format: OutputFormat) -> Result<()> {
    // Check if wallet already exists
    if WalletFile::exists()? {
        bail!("Wallet already exists. Use 'ironkey import --force' to overwrite.");
    }

    // Validate word count
    let word_count = match args.words {
        12 => WordCount::Words12,
        24 => WordCount::Words24,
        _ => bail!("Invalid word count. Must be 12 or 24."),
    };

    // Generate mnemonic
    let mnemonic = generate_mnemonic(word_count)?;
    let words = mnemonic_words(&mnemonic);

    // Display the mnemonic
    println!("\n=== IMPORTANT: WRITE DOWN YOUR RECOVERY PHRASE ===\n");
    println!("Your {}-word recovery phrase:\n", words.len());

    for (i, word) in words.iter().enumerate() {
        print!("{:2}. {:<12}", i + 1, word);
        if (i + 1) % 4 == 0 {
            println!();
        }
    }
    println!();

    println!("\n=== WARNING ===");
    println!("- Write down these words in order");
    println!("- Store them in a safe, offline location");
    println!("- Never share your recovery phrase with anyone");
    println!("- Anyone with this phrase can access your funds\n");

    // Interactive confirmation
    if !format.is_json() {
        let confirmed = Confirm::new()
            .with_prompt("I have written down my recovery phrase")
            .default(false)
            .interact()?;

        if !confirmed {
            bail!("Wallet creation cancelled. Please write down your recovery phrase first.");
        }

        // Verification step - ask user to enter some words
        println!("\nPlease verify your recovery phrase by entering the following words:");

        let verify_indices = [0, 5, 11.min(words.len() - 1)]; // Words 1, 6, and 12 (or last)
        for &idx in &verify_indices {
            let prompt = format!("Enter word #{}", idx + 1);
            let entered: String = Input::new().with_prompt(&prompt).interact_text()?;

            if entered.trim().to_lowercase() != words[idx] {
                bail!(
                    "Incorrect word. Expected '{}'. Wallet creation cancelled.",
                    words[idx]
                );
            }
        }

        println!("\nRecovery phrase verified successfully!\n");
    }

    // Get password
    let password = if format.is_json() {
        // In JSON mode, read password from stdin or env
        std::env::var("IRONKEY_PASSWORD").unwrap_or_default()
    } else {
        let password = Password::new()
            .with_prompt("Enter wallet password")
            .with_confirmation("Confirm password", "Passwords do not match")
            .interact()?;
        password
    };

    if password.is_empty() {
        bail!("Password cannot be empty");
    }

    // Derive seed from mnemonic
    let seed = mnemonic_to_seed(&mnemonic, "");

    // Create and save wallet
    let wallet = WalletFile::create(seed.as_ref(), password.as_bytes())?;
    let wallet_path = WalletFile::wallet_file_path()?;
    wallet.save(&wallet_path)?;

    // Output result
    if format.is_json() {
        let output = InitOutput {
            message: "Wallet created successfully".to_string(),
            mnemonic: words,
            wallet_path: wallet_path.display().to_string(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Wallet created successfully!");
        println!("Wallet saved to: {}", wallet_path.display());
    }

    Ok(())
}

pub async fn run_import(args: ImportArgs, format: OutputFormat) -> Result<()> {
    // Check if wallet already exists
    if WalletFile::exists()? && !args.force {
        bail!("Wallet already exists. Use --force to overwrite.");
    }

    // Get mnemonic
    let mnemonic_phrase = if let Some(phrase) = args.mnemonic {
        phrase
    } else if format.is_json() {
        bail!("Mnemonic required in JSON mode. Use --mnemonic flag.");
    } else {
        println!("\nEnter your recovery phrase (12 or 24 words, space-separated):\n");
        let phrase: String = Input::new()
            .with_prompt("Recovery phrase")
            .interact_text()?;
        phrase
    };

    // Validate mnemonic
    let mnemonic = validate_mnemonic(&mnemonic_phrase)?;

    // Get password
    let password = if format.is_json() {
        std::env::var("IRONKEY_PASSWORD").unwrap_or_default()
    } else {
        let password = Password::new()
            .with_prompt("Enter wallet password")
            .with_confirmation("Confirm password", "Passwords do not match")
            .interact()?;
        password
    };

    if password.is_empty() {
        bail!("Password cannot be empty");
    }

    // Derive seed from mnemonic
    let seed = mnemonic_to_seed(&mnemonic, "");

    // Create and save wallet
    let wallet = WalletFile::create(seed.as_ref(), password.as_bytes())?;
    let wallet_path = WalletFile::wallet_file_path()?;
    wallet.save(&wallet_path)?;

    // Output result
    if format.is_json() {
        let output = ImportOutput {
            message: "Wallet imported successfully".to_string(),
            wallet_path: wallet_path.display().to_string(),
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("\nWallet imported successfully!");
        println!("Wallet saved to: {}", wallet_path.display());
    }

    Ok(())
}
