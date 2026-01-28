//! EVM chain adapter (Ethereum, Arbitrum, etc.)

use super::rpc::RpcClient;
use super::{ChainAdapter, ChainId, Curve, SignedTx, TxStatus, UnsignedTx};
use crate::types::Amount;
use crate::Result;
use k256::ecdsa::SigningKey;
use rlp::RlpStream;
use serde::Deserialize;
use sha3::{Digest, Keccak256};

/// Gas limit for a simple ETH transfer
const TRANSFER_GAS_LIMIT: u64 = 21000;

/// EVM unsigned transaction data
#[derive(Debug, Clone)]
pub struct EvmTransaction {
    pub nonce: u64,
    pub gas_price: u128,
    pub gas_limit: u64,
    pub to: [u8; 20],
    pub value: u128,
    pub data: Vec<u8>,
    pub chain_id: u64,
}

impl EvmTransaction {
    /// RLP encode for signing (EIP-155)
    fn rlp_encode_for_signing(&self) -> Vec<u8> {
        let mut stream = RlpStream::new_list(9);
        stream.append(&self.nonce);
        stream.append(&self.gas_price);
        stream.append(&self.gas_limit);
        stream.append(&self.to.as_slice());
        stream.append(&self.value);
        stream.append(&self.data);
        stream.append(&self.chain_id);
        stream.append(&0u8);
        stream.append(&0u8);
        stream.out().to_vec()
    }

    /// RLP encode signed transaction
    fn rlp_encode_signed(&self, v: u64, r: &[u8; 32], s: &[u8; 32]) -> Vec<u8> {
        let mut stream = RlpStream::new_list(9);
        stream.append(&self.nonce);
        stream.append(&self.gas_price);
        stream.append(&self.gas_limit);
        stream.append(&self.to.as_slice());
        stream.append(&self.value);
        stream.append(&self.data);
        stream.append(&v);
        // Strip leading zeros for r and s
        stream.append(&strip_leading_zeros(r));
        stream.append(&strip_leading_zeros(s));
        stream.out().to_vec()
    }

    /// Serialize transaction data for storage in UnsignedTx
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&self.nonce.to_be_bytes());
        bytes.extend_from_slice(&self.gas_price.to_be_bytes());
        bytes.extend_from_slice(&self.gas_limit.to_be_bytes());
        bytes.extend_from_slice(&self.to);
        bytes.extend_from_slice(&self.value.to_be_bytes());
        bytes.extend_from_slice(&self.chain_id.to_be_bytes());
        bytes.extend_from_slice(&(self.data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&self.data);
        bytes
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 8 + 16 + 8 + 20 + 16 + 8 + 4 {
            return Err(crate::Error::Transaction(
                "Invalid transaction data length".to_string(),
            ));
        }

        let mut offset = 0;
        let nonce = u64::from_be_bytes(bytes[offset..offset + 8].try_into().unwrap());
        offset += 8;
        let gas_price = u128::from_be_bytes(bytes[offset..offset + 16].try_into().unwrap());
        offset += 16;
        let gas_limit = u64::from_be_bytes(bytes[offset..offset + 8].try_into().unwrap());
        offset += 8;
        let to: [u8; 20] = bytes[offset..offset + 20].try_into().unwrap();
        offset += 20;
        let value = u128::from_be_bytes(bytes[offset..offset + 16].try_into().unwrap());
        offset += 16;
        let chain_id = u64::from_be_bytes(bytes[offset..offset + 8].try_into().unwrap());
        offset += 8;
        let data_len = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        let data = bytes[offset..offset + data_len].to_vec();

        Ok(Self {
            nonce,
            gas_price,
            gas_limit,
            to,
            value,
            data,
            chain_id,
        })
    }
}

/// Strip leading zeros from a byte slice
fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < bytes.len() - 1 && bytes[i] == 0 {
        i += 1;
    }
    &bytes[i..]
}

pub struct EvmAdapter {
    chain_id: ChainId,
    rpc_client: RpcClient,
}

/// RPC response structures
#[derive(Debug, Deserialize)]
struct TransactionReceipt {
    #[serde(rename = "blockNumber")]
    block_number: Option<String>,
    status: Option<String>,
}

impl EvmAdapter {
    pub fn new(chain_id: ChainId, rpc_urls: Vec<String>) -> Self {
        Self {
            chain_id,
            rpc_client: RpcClient::new(rpc_urls),
        }
    }

    /// Get the EVM network chain ID (different from our internal ChainId)
    pub fn network_chain_id(&self) -> u64 {
        match self.chain_id {
            ChainId::Ethereum => 1,
            ChainId::Arbitrum => 42161,
            ChainId::Optimism => 10,
            ChainId::Base => 8453,
            ChainId::Polygon => 137,
            _ => 1, // Default to mainnet
        }
    }

    /// Get the current nonce for an address
    async fn get_nonce(&self, address: &str) -> Result<u64> {
        let result: String = self
            .rpc_client
            .call("eth_getTransactionCount", vec![address, "pending"])
            .await?;
        Self::parse_hex_u64(&result)
    }

    /// Get the current gas price
    async fn get_gas_price(&self) -> Result<u128> {
        let result: String = self.rpc_client.call("eth_gasPrice", ()).await?;
        Self::parse_hex_u128(&result)
    }

    /// Parse hex string to u64
    fn parse_hex_u64(hex_str: &str) -> Result<u64> {
        let hex_str = hex_str.trim_start_matches("0x");
        if hex_str.is_empty() {
            return Ok(0);
        }
        u64::from_str_radix(hex_str, 16)
            .map_err(|e| crate::Error::Network(format!("Failed to parse hex: {}", e)))
    }

    /// Parse hex string to u128
    fn parse_hex_u128(hex_str: &str) -> Result<u128> {
        let hex_str = hex_str.trim_start_matches("0x");
        if hex_str.is_empty() {
            return Ok(0);
        }
        u128::from_str_radix(hex_str, 16)
            .map_err(|e| crate::Error::Network(format!("Failed to parse hex: {}", e)))
    }

    /// Parse address string to bytes
    fn parse_address(address: &str) -> Result<[u8; 20]> {
        let hex_str = address.trim_start_matches("0x");
        let bytes = hex::decode(hex_str)
            .map_err(|e| crate::Error::Transaction(format!("Invalid address: {}", e)))?;
        if bytes.len() != 20 {
            return Err(crate::Error::Transaction(
                "Address must be 20 bytes".to_string(),
            ));
        }
        let mut result = [0u8; 20];
        result.copy_from_slice(&bytes);
        Ok(result)
    }

    /// Derive Ethereum address from secp256k1 public key
    pub fn pubkey_to_address(pubkey: &[u8]) -> Result<String> {
        use sha3::{Digest, Keccak256};

        // Ensure we have the uncompressed public key (65 bytes) or just the x,y coords (64 bytes)
        let key_bytes = if pubkey.len() == 65 && pubkey[0] == 0x04 {
            &pubkey[1..] // Skip the 0x04 prefix
        } else if pubkey.len() == 64 {
            pubkey
        } else {
            return Err(crate::Error::Crypto(
                "Invalid public key length for EVM address derivation".to_string(),
            ));
        };

        // Keccak256 hash of the public key
        let hash = Keccak256::digest(key_bytes);

        // Take last 20 bytes
        let address_bytes = &hash[12..];

        // Convert to checksummed hex address
        let address_hex = hex::encode(address_bytes);
        let checksum_address = Self::to_checksum_address(&address_hex);

        Ok(format!("0x{}", checksum_address))
    }

    fn to_checksum_address(address: &str) -> String {
        use sha3::{Digest, Keccak256};

        let address_lower = address.to_lowercase();
        let hash = Keccak256::digest(address_lower.as_bytes());
        let hash_hex = hex::encode(hash);

        address_lower
            .chars()
            .enumerate()
            .map(|(i, c)| {
                if c.is_ascii_alphabetic() {
                    let hash_char = hash_hex.chars().nth(i).unwrap_or('0');
                    if hash_char >= '8' {
                        c.to_ascii_uppercase()
                    } else {
                        c
                    }
                } else {
                    c
                }
            })
            .collect()
    }

    /// Parse hex balance response to Amount
    fn parse_hex_balance(hex_str: &str) -> Result<Amount> {
        let hex_str = hex_str.trim_start_matches("0x");
        if hex_str.is_empty() || hex_str == "0" {
            return Ok(Amount::zero());
        }

        // Parse hex string to u128
        let value = u128::from_str_radix(hex_str, 16)
            .map_err(|e| crate::Error::Network(format!("Failed to parse balance: {}", e)))?;

        Ok(Amount::from_raw(value, 18)) // EVM chains use 18 decimals
    }
}

#[async_trait::async_trait]
impl ChainAdapter for EvmAdapter {
    fn chain_id(&self) -> ChainId {
        self.chain_id
    }

    fn curve_type(&self) -> Curve {
        Curve::Secp256k1
    }

    fn derive_address(&self, pubkey: &[u8]) -> Result<String> {
        Self::pubkey_to_address(pubkey)
    }

    fn validate_address(&self, address: &str) -> bool {
        if !address.starts_with("0x") {
            return false;
        }
        let hex_part = &address[2..];
        hex_part.len() == 40 && hex_part.chars().all(|c| c.is_ascii_hexdigit())
    }

    async fn get_balance(&self, address: &str) -> Result<Amount> {
        // Call eth_getBalance with address and "latest" block
        let result: String = self
            .rpc_client
            .call("eth_getBalance", vec![address, "latest"])
            .await?;

        Self::parse_hex_balance(&result)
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

        // Get nonce and gas price
        let nonce = self.get_nonce(from).await?;
        let gas_price = self.get_gas_price().await?;

        // Build transaction
        let tx = EvmTransaction {
            nonce,
            gas_price,
            gas_limit: TRANSFER_GAS_LIMIT,
            to: Self::parse_address(to)?,
            value: amount.raw(),
            data: Vec::new(),
            chain_id: self.network_chain_id(),
        };

        Ok(UnsignedTx {
            chain: self.chain_id,
            data: tx.to_bytes(),
        })
    }

    fn sign(&self, tx: UnsignedTx, private_key: &[u8]) -> Result<SignedTx> {
        if private_key.len() != 32 {
            return Err(crate::Error::Crypto(
                "Private key must be 32 bytes".to_string(),
            ));
        }

        // Deserialize transaction
        let evm_tx = EvmTransaction::from_bytes(&tx.data)?;

        // RLP encode for signing
        let signing_data = evm_tx.rlp_encode_for_signing();

        // Keccak256 hash
        let hash = Keccak256::digest(&signing_data);

        // Sign with secp256k1
        let signing_key = SigningKey::from_bytes(private_key.into())
            .map_err(|e| crate::Error::Crypto(format!("Invalid private key: {}", e)))?;

        let (signature, recovery_id) = signing_key
            .sign_prehash_recoverable(&hash)
            .map_err(|e| crate::Error::Crypto(format!("Signing failed: {}", e)))?;

        let signature_bytes = signature.to_bytes();
        let r: [u8; 32] = signature_bytes[..32].try_into().unwrap();
        let s: [u8; 32] = signature_bytes[32..].try_into().unwrap();

        // EIP-155: v = chain_id * 2 + 35 + recovery_id
        let v = evm_tx.chain_id * 2 + 35 + recovery_id.to_byte() as u64;

        // RLP encode the signed transaction
        let signed_data = evm_tx.rlp_encode_signed(v, &r, &s);

        Ok(SignedTx {
            chain: self.chain_id,
            data: signed_data,
        })
    }

    async fn broadcast(&self, tx: SignedTx) -> Result<String> {
        // Convert to hex
        let tx_hex = format!("0x{}", hex::encode(&tx.data));

        // Send via eth_sendRawTransaction
        let tx_hash: String = self
            .rpc_client
            .call("eth_sendRawTransaction", vec![tx_hex])
            .await?;

        Ok(tx_hash)
    }

    async fn get_tx_status(&self, tx_hash: &str) -> Result<TxStatus> {
        // Get transaction receipt
        let receipt: Option<TransactionReceipt> = self
            .rpc_client
            .call("eth_getTransactionReceipt", vec![tx_hash])
            .await?;

        match receipt {
            None => Ok(TxStatus::Pending),
            Some(r) => {
                if r.block_number.is_none() {
                    return Ok(TxStatus::Broadcast);
                }
                match r.status.as_deref() {
                    Some("0x1") => Ok(TxStatus::Confirmed),
                    Some("0x0") => Ok(TxStatus::Failed),
                    _ => Ok(TxStatus::Broadcast),
                }
            }
        }
    }

    async fn estimate_fee(&self, from: &str, to: &str, amount: Amount) -> Result<Amount> {
        // For simple transfers, we use a fixed gas limit of 21000
        // For contract calls, we'd use eth_estimateGas
        let _ = (from, to, amount); // Silence unused warnings

        let gas_price = self.get_gas_price().await?;
        let fee = gas_price * TRANSFER_GAS_LIMIT as u128;

        Ok(Amount::from_raw(fee, 18))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_validation() {
        let adapter = EvmAdapter::new(ChainId::Ethereum, vec![]);

        assert!(adapter.validate_address("0x1234567890123456789012345678901234567890"));
        assert!(adapter.validate_address("0xABCDEF1234567890123456789012345678901234"));
        assert!(!adapter.validate_address("1234567890123456789012345678901234567890"));
        assert!(!adapter.validate_address("0x12345")); // Too short
        assert!(!adapter.validate_address("0xGGGG567890123456789012345678901234567890"));
        // Invalid hex
    }

    #[test]
    fn test_parse_hex_balance() {
        // Test zero balance
        let zero = EvmAdapter::parse_hex_balance("0x0").unwrap();
        assert_eq!(zero.raw(), 0);

        // Test non-zero balance (1 ETH = 10^18 wei)
        let one_eth = EvmAdapter::parse_hex_balance("0xde0b6b3a7640000").unwrap();
        assert_eq!(one_eth.raw(), 1_000_000_000_000_000_000);

        // Test empty string
        let empty = EvmAdapter::parse_hex_balance("0x").unwrap();
        assert_eq!(empty.raw(), 0);
    }

    #[test]
    fn test_network_chain_id() {
        assert_eq!(
            EvmAdapter::new(ChainId::Ethereum, vec![]).network_chain_id(),
            1
        );
        assert_eq!(
            EvmAdapter::new(ChainId::Arbitrum, vec![]).network_chain_id(),
            42161
        );
        assert_eq!(
            EvmAdapter::new(ChainId::Optimism, vec![]).network_chain_id(),
            10
        );
        assert_eq!(
            EvmAdapter::new(ChainId::Base, vec![]).network_chain_id(),
            8453
        );
        assert_eq!(
            EvmAdapter::new(ChainId::Polygon, vec![]).network_chain_id(),
            137
        );
    }

    #[test]
    fn test_parse_address() {
        let addr = EvmAdapter::parse_address("0x1234567890123456789012345678901234567890").unwrap();
        assert_eq!(
            addr,
            [
                0x12, 0x34, 0x56, 0x78, 0x90, 0x12, 0x34, 0x56, 0x78, 0x90, 0x12, 0x34, 0x56, 0x78,
                0x90, 0x12, 0x34, 0x56, 0x78, 0x90
            ]
        );

        // Without 0x prefix
        let addr2 = EvmAdapter::parse_address("1234567890123456789012345678901234567890").unwrap();
        assert_eq!(addr, addr2);

        // Invalid length
        assert!(EvmAdapter::parse_address("0x1234").is_err());
    }

    #[test]
    fn test_evm_transaction_serialization() {
        let tx = EvmTransaction {
            nonce: 42,
            gas_price: 20_000_000_000, // 20 gwei
            gas_limit: 21000,
            to: [0u8; 20],
            value: 1_000_000_000_000_000_000, // 1 ETH
            data: vec![],
            chain_id: 1,
        };

        let bytes = tx.to_bytes();
        let restored = EvmTransaction::from_bytes(&bytes).unwrap();

        assert_eq!(tx.nonce, restored.nonce);
        assert_eq!(tx.gas_price, restored.gas_price);
        assert_eq!(tx.gas_limit, restored.gas_limit);
        assert_eq!(tx.to, restored.to);
        assert_eq!(tx.value, restored.value);
        assert_eq!(tx.data, restored.data);
        assert_eq!(tx.chain_id, restored.chain_id);
    }

    #[test]
    fn test_transaction_signing() {
        // Test vector - known private key
        let private_key =
            hex::decode("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
                .unwrap();

        let tx = EvmTransaction {
            nonce: 0,
            gas_price: 20_000_000_000,
            gas_limit: 21000,
            to: [0x12; 20],
            value: 1_000_000_000_000_000_000,
            data: vec![],
            chain_id: 1,
        };

        let unsigned_tx = UnsignedTx {
            chain: ChainId::Ethereum,
            data: tx.to_bytes(),
        };

        let adapter = EvmAdapter::new(ChainId::Ethereum, vec![]);
        let signed = adapter.sign(unsigned_tx, &private_key).unwrap();

        // Verify the signed transaction is non-empty and has valid structure
        assert!(!signed.data.is_empty());

        // The signed transaction should be RLP encoded
        // We can verify it starts with the RLP list prefix
        assert!(signed.data[0] >= 0xc0); // RLP list prefix
    }

    #[test]
    fn test_transaction_signing_invalid_key() {
        let adapter = EvmAdapter::new(ChainId::Ethereum, vec![]);

        let tx = EvmTransaction {
            nonce: 0,
            gas_price: 20_000_000_000,
            gas_limit: 21000,
            to: [0x12; 20],
            value: 1_000_000_000_000_000_000,
            data: vec![],
            chain_id: 1,
        };

        let unsigned_tx = UnsignedTx {
            chain: ChainId::Ethereum,
            data: tx.to_bytes(),
        };

        // Too short private key
        let result = adapter.sign(unsigned_tx.clone(), &[0u8; 16]);
        assert!(result.is_err());

        // Too long private key
        let result = adapter.sign(unsigned_tx, &[0u8; 64]);
        assert!(result.is_err());
    }

    #[test]
    fn test_rlp_encoding_for_signing() {
        // Test that RLP encoding produces expected output for EIP-155
        let tx = EvmTransaction {
            nonce: 9,
            gas_price: 20_000_000_000,
            gas_limit: 21000,
            to: [
                0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35, 0x35,
                0x35, 0x35, 0x35, 0x35, 0x35, 0x35,
            ],
            value: 1_000_000_000_000_000_000,
            data: vec![],
            chain_id: 1,
        };

        let rlp = tx.rlp_encode_for_signing();

        // Should be a valid RLP encoded list
        assert!(!rlp.is_empty());
        assert!(rlp[0] >= 0xc0); // RLP list prefix
    }

    #[test]
    fn test_strip_leading_zeros() {
        assert_eq!(strip_leading_zeros(&[0u8, 0, 0, 1, 2, 3]), &[1u8, 2, 3][..]);
        assert_eq!(strip_leading_zeros(&[0u8, 0, 0, 0]), &[0u8][..]);
        assert_eq!(strip_leading_zeros(&[1u8, 2, 3]), &[1u8, 2, 3][..]);
        assert_eq!(strip_leading_zeros(&[0u8]), &[0u8][..]);
    }

    #[test]
    fn test_parse_hex_u64() {
        assert_eq!(EvmAdapter::parse_hex_u64("0x0").unwrap(), 0);
        assert_eq!(EvmAdapter::parse_hex_u64("0xa").unwrap(), 10);
        assert_eq!(EvmAdapter::parse_hex_u64("0xff").unwrap(), 255);
        assert_eq!(EvmAdapter::parse_hex_u64("0x").unwrap(), 0);
    }

    #[test]
    fn test_parse_hex_u128() {
        assert_eq!(EvmAdapter::parse_hex_u128("0x0").unwrap(), 0);
        assert_eq!(
            EvmAdapter::parse_hex_u128("0xde0b6b3a7640000").unwrap(),
            1_000_000_000_000_000_000
        );
    }
}
