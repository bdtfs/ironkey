//! Solana chain adapter

use super::rpc::RpcClient;
use super::{ChainAdapter, ChainId, Curve, SignedTx, TxStatus, UnsignedTx};
use crate::types::Amount;
use crate::Result;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};

/// Base fee for a transaction (per signature)
const BASE_FEE_LAMPORTS: u64 = 5000;

pub struct SolanaAdapter {
    rpc_client: RpcClient,
}

/// Solana getBalance response structure
#[derive(Debug, Deserialize)]
struct SolanaBalanceResponse {
    value: u64,
}

/// Solana blockhash response
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct BlockhashResponse {
    blockhash: String,
    #[serde(rename = "lastValidBlockHeight")]
    last_valid_block_height: u64,
}

/// Solana blockhash context wrapper
#[derive(Debug, Deserialize)]
struct BlockhashContextResponse {
    value: BlockhashResponse,
}

/// Solana transaction status
#[derive(Debug, Deserialize)]
struct TransactionStatusResponse {
    value: Option<TransactionStatusValue>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct TransactionStatusValue {
    confirmations: Option<u64>,
    err: Option<serde_json::Value>,
    slot: u64,
}

/// Solana unsigned transaction data
#[derive(Debug, Clone)]
pub struct SolanaTransaction {
    pub from: [u8; 32],
    pub to: [u8; 32],
    pub lamports: u64,
    pub recent_blockhash: [u8; 32],
}

impl SolanaTransaction {
    /// Build a native SOL transfer instruction
    pub fn build_transfer_message(&self) -> Vec<u8> {
        // Solana transaction message format:
        // - Header: num_required_signatures, num_readonly_signed_accounts, num_readonly_unsigned_accounts
        // - Account keys: array of pubkeys
        // - Recent blockhash
        // - Instructions: array of compiled instructions

        let mut message = Vec::new();

        // Header
        message.push(1); // num_required_signatures (just the sender)
        message.push(0); // num_readonly_signed_accounts
        message.push(1); // num_readonly_unsigned_accounts (system program)

        // Account keys (3 accounts: from, to, system program)
        // Order: signers first, then writable, then readonly
        message.extend_from_slice(&self.from); // signer + writable
        message.extend_from_slice(&self.to); // writable (non-signer)

        // System Program ID: 11111111111111111111111111111111
        message.extend_from_slice(&[0u8; 32]); // System program is all zeros

        // Recent blockhash
        message.extend_from_slice(&self.recent_blockhash);

        // Number of instructions: 1 (transfer)
        message.push(1);

        // Instruction: SystemProgram::Transfer
        // - program_id_index: index of system program in account keys = 2
        message.push(2);

        // - accounts: indices of accounts [from, to] = [0, 1]
        message.push(2); // number of accounts
        message.push(0); // from index
        message.push(1); // to index

        // - data: instruction data (transfer = 2, followed by u64 lamports)
        let mut instruction_data = Vec::new();
        instruction_data.extend_from_slice(&2u32.to_le_bytes()); // Transfer instruction = 2
        instruction_data.extend_from_slice(&self.lamports.to_le_bytes());

        message.push(instruction_data.len() as u8);
        message.extend_from_slice(&instruction_data);

        message
    }

    /// Serialize for storage
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(32 + 32 + 8 + 32);
        bytes.extend_from_slice(&self.from);
        bytes.extend_from_slice(&self.to);
        bytes.extend_from_slice(&self.lamports.to_le_bytes());
        bytes.extend_from_slice(&self.recent_blockhash);
        bytes
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != 32 + 32 + 8 + 32 {
            return Err(crate::Error::Transaction(
                "Invalid Solana transaction data length".to_string(),
            ));
        }

        let from: [u8; 32] = bytes[0..32].try_into().unwrap();
        let to: [u8; 32] = bytes[32..64].try_into().unwrap();
        let lamports = u64::from_le_bytes(bytes[64..72].try_into().unwrap());
        let recent_blockhash: [u8; 32] = bytes[72..104].try_into().unwrap();

        Ok(Self {
            from,
            to,
            lamports,
            recent_blockhash,
        })
    }
}

impl SolanaAdapter {
    pub fn new(rpc_urls: Vec<String>) -> Self {
        Self {
            rpc_client: RpcClient::new(rpc_urls),
        }
    }

    /// Derive Solana address from ed25519 public key
    pub fn pubkey_to_address(pubkey: &[u8]) -> Result<String> {
        if pubkey.len() != 32 {
            return Err(crate::Error::Crypto(
                "Invalid public key length for Solana address derivation (expected 32 bytes)"
                    .to_string(),
            ));
        }

        // Solana addresses are just base58-encoded public keys
        Ok(bs58::encode(pubkey).into_string())
    }

    /// Parse a Solana address to bytes
    fn parse_address(address: &str) -> Result<[u8; 32]> {
        let bytes = bs58::decode(address)
            .into_vec()
            .map_err(|e| crate::Error::Transaction(format!("Invalid Solana address: {}", e)))?;

        if bytes.len() != 32 {
            return Err(crate::Error::Transaction(
                "Solana address must decode to 32 bytes".to_string(),
            ));
        }

        let mut result = [0u8; 32];
        result.copy_from_slice(&bytes);
        Ok(result)
    }

    /// Get the recent blockhash for transaction building
    async fn get_recent_blockhash(&self) -> Result<[u8; 32]> {
        #[derive(Serialize)]
        struct GetBlockhashConfig {
            commitment: &'static str,
        }

        let response: BlockhashContextResponse = self
            .rpc_client
            .call(
                "getLatestBlockhash",
                [GetBlockhashConfig {
                    commitment: "confirmed",
                }],
            )
            .await?;

        // Decode base58 blockhash
        let bytes = bs58::decode(&response.value.blockhash)
            .into_vec()
            .map_err(|e| crate::Error::Network(format!("Invalid blockhash: {}", e)))?;

        if bytes.len() != 32 {
            return Err(crate::Error::Network(
                "Blockhash must be 32 bytes".to_string(),
            ));
        }

        let mut result = [0u8; 32];
        result.copy_from_slice(&bytes);
        Ok(result)
    }
}

#[async_trait::async_trait]
impl ChainAdapter for SolanaAdapter {
    fn chain_id(&self) -> ChainId {
        ChainId::Solana
    }

    fn curve_type(&self) -> Curve {
        Curve::Ed25519
    }

    fn derive_address(&self, pubkey: &[u8]) -> Result<String> {
        Self::pubkey_to_address(pubkey)
    }

    fn validate_address(&self, address: &str) -> bool {
        // Solana addresses are base58-encoded 32-byte public keys
        match bs58::decode(address).into_vec() {
            Ok(bytes) => bytes.len() == 32,
            Err(_) => false,
        }
    }

    async fn get_balance(&self, address: &str) -> Result<Amount> {
        // Solana getBalance returns { value: lamports }
        let response: SolanaBalanceResponse =
            self.rpc_client.call("getBalance", vec![address]).await?;

        // Solana uses 9 decimals (lamports)
        Ok(Amount::from_raw(response.value as u128, 9))
    }

    async fn build_transfer(&self, from: &str, to: &str, amount: Amount) -> Result<UnsignedTx> {
        // Validate addresses
        if !self.validate_address(from) {
            return Err(crate::Error::Transaction(format!(
                "Invalid from address: {}",
                from
            )));
        }
        if !self.validate_address(to) {
            return Err(crate::Error::Transaction(format!(
                "Invalid to address: {}",
                to
            )));
        }

        // Get recent blockhash
        let recent_blockhash = self.get_recent_blockhash().await?;

        // Build transaction
        let tx = SolanaTransaction {
            from: Self::parse_address(from)?,
            to: Self::parse_address(to)?,
            lamports: amount.raw() as u64, // Solana uses u64 for lamports
            recent_blockhash,
        };

        Ok(UnsignedTx {
            chain: ChainId::Solana,
            data: tx.to_bytes(),
        })
    }

    fn sign(&self, tx: UnsignedTx, private_key: &[u8]) -> Result<SignedTx> {
        if private_key.len() != 32 {
            return Err(crate::Error::Crypto(
                "Private key must be 32 bytes for Solana".to_string(),
            ));
        }

        // Deserialize transaction
        let sol_tx = SolanaTransaction::from_bytes(&tx.data)?;

        // Build the message to sign
        let message = sol_tx.build_transfer_message();

        // Sign with ed25519
        let signing_key = SigningKey::from_bytes(private_key.try_into().unwrap());
        let signature = signing_key.sign(&message);

        // Build the full signed transaction
        // Format: [num_signatures, signature(s), message]
        let mut signed_tx = Vec::new();

        // Compact array format for signatures
        signed_tx.push(1); // Number of signatures

        // Add the 64-byte signature
        signed_tx.extend_from_slice(&signature.to_bytes());

        // Add the message
        signed_tx.extend_from_slice(&message);

        Ok(SignedTx {
            chain: ChainId::Solana,
            data: signed_tx,
        })
    }

    async fn broadcast(&self, tx: SignedTx) -> Result<String> {
        // Encode as base64 (Solana's preferred encoding for RPC)
        use base64::{engine::general_purpose::STANDARD, Engine};
        let tx_base64 = STANDARD.encode(&tx.data);

        #[derive(Serialize)]
        struct SendTxConfig {
            encoding: &'static str,
        }

        // Send via sendTransaction
        let signature: String = self
            .rpc_client
            .call(
                "sendTransaction",
                (tx_base64, SendTxConfig { encoding: "base64" }),
            )
            .await?;

        Ok(signature)
    }

    async fn get_tx_status(&self, tx_hash: &str) -> Result<TxStatus> {
        #[derive(Serialize)]
        struct GetSigStatusConfig {
            #[serde(rename = "searchTransactionHistory")]
            search_transaction_history: bool,
        }

        let response: TransactionStatusResponse = self
            .rpc_client
            .call(
                "getSignatureStatuses",
                (
                    [tx_hash],
                    GetSigStatusConfig {
                        search_transaction_history: true,
                    },
                ),
            )
            .await?;

        match response.value {
            None => Ok(TxStatus::Pending),
            Some(status) => {
                if status.err.is_some() {
                    return Ok(TxStatus::Failed);
                }
                match status.confirmations {
                    None => Ok(TxStatus::Confirmed), // finalized
                    Some(0) => Ok(TxStatus::Broadcast),
                    Some(_) => Ok(TxStatus::Confirmed),
                }
            }
        }
    }

    async fn estimate_fee(&self, _from: &str, _to: &str, _amount: Amount) -> Result<Amount> {
        // Solana has a fixed base fee per signature (5000 lamports)
        // For a simple transfer with 1 signature
        Ok(Amount::from_raw(BASE_FEE_LAMPORTS as u128, 9))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_validation() {
        let adapter = SolanaAdapter::new(vec![]);

        // Valid Solana address (32 bytes base58)
        assert!(adapter.validate_address("11111111111111111111111111111111"));
        // Invalid - too short
        assert!(!adapter.validate_address("1111111111"));
        // Invalid - contains invalid characters
        assert!(!adapter.validate_address("0x1234567890123456789012345678901234567890"));
    }

    #[test]
    fn test_parse_address() {
        // System program address (all zeros = "1111...1")
        let addr = SolanaAdapter::parse_address("11111111111111111111111111111111").unwrap();
        assert_eq!(addr, [0u8; 32]);

        // Invalid address
        assert!(SolanaAdapter::parse_address("invalid").is_err());
    }

    #[test]
    fn test_solana_transaction_serialization() {
        let tx = SolanaTransaction {
            from: [1u8; 32],
            to: [2u8; 32],
            lamports: 1_000_000_000, // 1 SOL
            recent_blockhash: [3u8; 32],
        };

        let bytes = tx.to_bytes();
        let restored = SolanaTransaction::from_bytes(&bytes).unwrap();

        assert_eq!(tx.from, restored.from);
        assert_eq!(tx.to, restored.to);
        assert_eq!(tx.lamports, restored.lamports);
        assert_eq!(tx.recent_blockhash, restored.recent_blockhash);
    }

    #[test]
    fn test_transaction_message_format() {
        let tx = SolanaTransaction {
            from: [1u8; 32],
            to: [2u8; 32],
            lamports: 1_000_000_000,
            recent_blockhash: [3u8; 32],
        };

        let message = tx.build_transfer_message();

        // Header: 3 bytes
        assert_eq!(message[0], 1); // num_required_signatures
        assert_eq!(message[1], 0); // num_readonly_signed_accounts
        assert_eq!(message[2], 1); // num_readonly_unsigned_accounts

        // Account keys should follow (3 x 32 bytes = 96 bytes)
        assert_eq!(&message[3..35], &[1u8; 32]); // from
        assert_eq!(&message[35..67], &[2u8; 32]); // to
        assert_eq!(&message[67..99], &[0u8; 32]); // system program

        // Recent blockhash (32 bytes)
        assert_eq!(&message[99..131], &[3u8; 32]);
    }

    #[test]
    fn test_transaction_signing() {
        // Generate a test keypair
        let private_key = [42u8; 32];

        let tx = SolanaTransaction {
            from: [1u8; 32],
            to: [2u8; 32],
            lamports: 1_000_000_000,
            recent_blockhash: [3u8; 32],
        };

        let unsigned_tx = UnsignedTx {
            chain: ChainId::Solana,
            data: tx.to_bytes(),
        };

        let adapter = SolanaAdapter::new(vec![]);
        let signed = adapter.sign(unsigned_tx, &private_key).unwrap();

        // Verify structure: [1 byte num_sigs, 64 byte signature, message...]
        assert_eq!(signed.data[0], 1); // 1 signature
        assert!(signed.data.len() > 65); // At least signature + some message
    }

    #[test]
    fn test_transaction_signing_invalid_key() {
        let adapter = SolanaAdapter::new(vec![]);

        let tx = SolanaTransaction {
            from: [1u8; 32],
            to: [2u8; 32],
            lamports: 1_000_000_000,
            recent_blockhash: [3u8; 32],
        };

        let unsigned_tx = UnsignedTx {
            chain: ChainId::Solana,
            data: tx.to_bytes(),
        };

        // Wrong key length
        assert!(adapter.sign(unsigned_tx.clone(), &[0u8; 16]).is_err());
        assert!(adapter.sign(unsigned_tx, &[0u8; 64]).is_err());
    }

    #[test]
    fn test_pubkey_to_address() {
        // Known test vector - all zeros
        let pubkey = [0u8; 32];
        let address = SolanaAdapter::pubkey_to_address(&pubkey).unwrap();
        assert_eq!(address, "11111111111111111111111111111111");

        // Invalid length
        assert!(SolanaAdapter::pubkey_to_address(&[0u8; 31]).is_err());
        assert!(SolanaAdapter::pubkey_to_address(&[0u8; 33]).is_err());
    }
}
