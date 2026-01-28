# Ironkey Development Guidelines

Auto-generated from all feature plans. Last updated: 2026-01-28

## Active Technologies

- Rust 1.75+ (stable) (001-multi-chain-wallet)
- Crypto: bip39, bip32, secp256k1, ed25519-dalek, aes-gcm, argon2, zeroize
- Blockchain: alloy (EVM), solana-sdk, bitcoin, aptos-sdk, near-primitives
- CLI: clap, tokio, serde, toml

## Project Structure

```text
crates/
├── ironkey-core/           # Core library (library-first architecture)
│   └── src/
│       ├── wallet/         # HD wallet, mnemonic, keystore, session
│       ├── crypto/         # Encryption, KDF, curves
│       ├── chains/         # ChainAdapter trait + implementations
│       ├── config/         # Configuration management
│       └── yubikey/        # Optional YubiKey integration
├── ironkey-cli/            # CLI binary (thin wrapper over core)
│   └── src/commands/       # Command handlers
└── ironkey-ui/             # Future: Tauri desktop app

config/
└── chains.toml             # Default chain definitions

tests/
├── integration/            # Integration tests (mocked RPCs)
└── fixtures/               # Test data
```

## Commands

```bash
# Build
cargo build --release

# Test (TDD required - constitution mandate)
cargo test

# Lint (no warnings allowed)
cargo clippy -- -D warnings

# Format
cargo fmt

# Security audit
cargo audit
cargo deny check
```

## Code Style

- **Rust 1.75+**: Follow standard conventions
- **No comments** except Rustdoc (`///`) for public APIs and `// SAFETY:` for unsafe
- **Self-documenting code**: Refactor before adding explanatory comments
- **Zeroize all secrets**: Use `zeroize` crate on sensitive data
- **Error handling**: `thiserror` for library, `anyhow` for CLI

## Constitution Requirements

1. **Security-First**: No plaintext keys, Argon2id + AES-256-GCM, zeroize secrets
2. **Library-First**: Core functionality in `ironkey-core`, CLI is thin wrapper
3. **Chain Abstraction**: All chains implement `ChainAdapter` trait
4. **Test-First (NON-NEGOTIABLE)**: TDD workflow, 80%+ coverage target
5. **CLI as First-Class**: All features via CLI before UI, JSON + human output

## Recent Changes

- 001-multi-chain-wallet: Initial multi-chain wallet implementation

<!-- MANUAL ADDITIONS START -->
<!-- MANUAL ADDITIONS END -->
