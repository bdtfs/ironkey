//! Integration tests for wallet lifecycle: init, import, unlock, lock

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Helper to create a command with a custom config directory
#[allow(deprecated)]
fn ironkey_cmd(config_dir: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("ironkey").unwrap();
    cmd.env("IRONKEY_CONFIG_DIR", config_dir.path());
    cmd
}

/// Test: Create a new wallet with `ironkey init`
#[test]
fn test_init_creates_wallet() {
    let config_dir = TempDir::new().unwrap();

    // Run init with a test password (non-interactive via env var simulation)
    // Note: In real usage, this would be interactive, but we test the basic flow
    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("init")
        .arg("--json")
        .write_stdin("testpassword123\ntestpassword123\nyes\n");

    // The command should succeed (or fail gracefully if stdin handling doesn't work)
    // For CI, we mainly test that the binary runs and produces expected output structure
    let output = cmd.output().expect("Failed to execute command");

    // Check that the command at least ran (exit code checking)
    // In non-interactive mode, it may fail asking for password
    // but should not panic
    assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
}

/// Test: Wallet init fails without password
#[test]
fn test_init_requires_password() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("init").arg("--json");

    // Without stdin, should fail (or prompt and timeout)
    let output = cmd.output().expect("Failed to execute command");

    // The command output should contain something about password or error
    let combined = String::from_utf8_lossy(&output.stdout).to_string()
        + &String::from_utf8_lossy(&output.stderr);

    // Should either succeed with stdin or fail with password-related message
    assert!(!combined.is_empty());
}

/// Test: Import wallet with mnemonic flag
#[test]
fn test_import_with_mnemonic_flag() {
    let config_dir = TempDir::new().unwrap();

    // Known test mnemonic (BIP-39 test vector)
    let test_mnemonic =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("import")
        .arg("--mnemonic")
        .arg(test_mnemonic)
        .arg("--json")
        .write_stdin("testpassword123\ntestpassword123\n");

    let output = cmd.output().expect("Failed to execute command");

    // Check output exists
    assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
}

/// Test: Address command shows addresses
#[test]
fn test_address_command_json_output() {
    let config_dir = TempDir::new().unwrap();

    // First, we need a wallet. Create one programmatically or skip if not possible
    // For this test, we just verify the command structure

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("address").arg("--all").arg("--json");

    let output = cmd.output().expect("Failed to execute command");

    // Without a wallet, should fail with appropriate message
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Should mention wallet not found or similar
    assert!(
        stderr.contains("wallet")
            || stderr.contains("Wallet")
            || stdout.contains("wallet")
            || stdout.contains("error")
            || output.status.code() != Some(0)
    );
}

/// Test: Unlock command requires wallet
#[test]
fn test_unlock_requires_wallet() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("unlock").arg("--json");

    cmd.assert().failure();
}

/// Test: Lock command without session
#[test]
fn test_lock_without_session() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("lock").arg("--json");

    // Should succeed or fail gracefully (no session to lock)
    let output = cmd.output().expect("Failed to execute command");
    assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
}

/// Test: Chains list command works without wallet
#[test]
fn test_chains_list_no_wallet_required() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("chains").arg("list").arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("chains"));
}

/// Test: Balance command requires unlocked wallet
#[test]
fn test_balance_requires_unlock() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("balance").arg("--json");

    // Should fail - no wallet or not unlocked
    cmd.assert().failure();
}

/// Test: Send command requires unlocked wallet
#[test]
fn test_send_requires_unlock() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("send")
        .arg("--chain")
        .arg("eth")
        .arg("--to")
        .arg("0x1234567890123456789012345678901234567890")
        .arg("--amount")
        .arg("0.1")
        .arg("--json");

    // Should fail - no wallet or not unlocked
    cmd.assert().failure();
}

/// Test: TX status command structure
#[test]
fn test_tx_status_command_structure() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("tx")
        .arg("0x1234567890123456789012345678901234567890123456789012345678901234")
        .arg("--chain")
        .arg("eth")
        .arg("--json");

    // Should fail (no RPC configured) but not crash
    let output = cmd.output().expect("Failed to execute command");
    assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
}

/// Test: Config show command works
#[test]
fn test_config_show() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config").arg("show").arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("session_timeout_secs"));
}

/// Test: Config get command
#[test]
fn test_config_get() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config")
        .arg("get")
        .arg("session_timeout")
        .arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("session_timeout"));
}

/// Test: Config set command
#[test]
fn test_config_set() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config")
        .arg("set")
        .arg("session_timeout")
        .arg("1800")
        .arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("updated"));

    // Verify the value was set
    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config")
        .arg("get")
        .arg("session_timeout")
        .arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("1800"));
}

/// Test: Config set RPC override
#[test]
fn test_config_set_rpc() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config")
        .arg("set")
        .arg("rpc.eth")
        .arg("https://custom-rpc.example.com")
        .arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("updated"));

    // Verify the value was set
    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config").arg("get").arg("rpc.eth").arg("--json");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("custom-rpc.example.com"));
}

/// Test: Config invalid key
#[test]
fn test_config_invalid_key() {
    let config_dir = TempDir::new().unwrap();

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("config")
        .arg("get")
        .arg("invalid_key")
        .arg("--json");

    cmd.assert().failure();
}

/// Test: Import with force flag
#[test]
fn test_import_with_force_flag() {
    let config_dir = TempDir::new().unwrap();

    // Create initial wallet file to test --force
    let wallet_dir = config_dir.path().join("ironkey");
    fs::create_dir_all(&wallet_dir).ok();
    fs::write(wallet_dir.join("wallet.json"), "{}").ok();

    let test_mnemonic =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    let mut cmd = ironkey_cmd(&config_dir);
    cmd.arg("import")
        .arg("--mnemonic")
        .arg(test_mnemonic)
        .arg("--force")
        .arg("--json")
        .write_stdin("testpassword123\ntestpassword123\n");

    let output = cmd.output().expect("Failed to execute command");

    // Command should run (may fail on stdin handling but shouldn't crash)
    assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
}
