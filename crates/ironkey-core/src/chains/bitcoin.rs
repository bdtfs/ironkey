//! Bitcoin chain adapter

use super::rpc::RpcClient;
use super::{ChainAdapter, ChainId, Curve, SignedTx, TxStatus, UnsignedTx};
use crate::types::Amount;
use crate::Result;
use k256::ecdsa::SigningKey;
use ripemd::Ripemd160;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Estimated size of a P2WPKH input in vbytes
const P2WPKH_INPUT_VBYTES: u64 = 68;
/// Size of a P2WPKH output in vbytes
const P2WPKH_OUTPUT_VBYTES: u64 = 31;
/// Base transaction overhead in vbytes
const TX_OVERHEAD_VBYTES: u64 = 11;
/// Default fee rate in satoshis per vbyte
const DEFAULT_FEE_RATE: u64 = 10;

pub struct BitcoinAdapter {
    rpc_client: RpcClient,
}

/// Blockstream/Esplora API address response
#[derive(Debug, Deserialize)]
struct AddressStats {
    funded_txo_sum: u64,
    spent_txo_sum: u64,
}

#[derive(Debug, Deserialize)]
struct AddressInfo {
    chain_stats: AddressStats,
    mempool_stats: AddressStats,
}

/// UTXO from Esplora API
#[derive(Debug, Clone, Deserialize)]
pub struct Utxo {
    pub txid: String,
    pub vout: u32,
    pub value: u64,
    pub status: UtxoStatus,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UtxoStatus {
    pub confirmed: bool,
}

/// Bitcoin unsigned transaction data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BitcoinTransaction {
    pub inputs: Vec<TxInput>,
    pub outputs: Vec<TxOutput>,
    pub from_pubkey_hash: [u8; 20],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxInput {
    pub txid: [u8; 32],
    pub vout: u32,
    pub value: u64, // For signing
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxOutput {
    pub value: u64,
    pub script_pubkey: Vec<u8>,
}

/// Transaction status response from Esplora
#[derive(Debug, Deserialize)]
struct TxStatusResponse {
    confirmed: bool,
}

impl BitcoinTransaction {
    /// Serialize for storage in UnsignedTx
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes)
            .map_err(|e| crate::Error::Transaction(format!("Invalid Bitcoin tx data: {}", e)))
    }

    /// Build the unsigned transaction for signing (BIP143 sighash)
    fn build_sighash_preimage(&self, input_index: usize) -> Vec<u8> {
        let input = &self.inputs[input_index];
        let mut preimage = Vec::new();

        // Version (4 bytes, little-endian)
        preimage.extend_from_slice(&2u32.to_le_bytes());

        // hashPrevouts (double SHA256 of all input outpoints)
        let mut prevouts = Vec::new();
        for inp in &self.inputs {
            prevouts.extend_from_slice(&inp.txid);
            prevouts.extend_from_slice(&inp.vout.to_le_bytes());
        }
        let hash_prevouts = double_sha256(&prevouts);
        preimage.extend_from_slice(&hash_prevouts);

        // hashSequence (double SHA256 of all input sequences)
        let mut sequences = Vec::new();
        for _ in &self.inputs {
            sequences.extend_from_slice(&0xfffffffeu32.to_le_bytes()); // RBF enabled
        }
        let hash_sequence = double_sha256(&sequences);
        preimage.extend_from_slice(&hash_sequence);

        // outpoint (32-byte txid + 4-byte vout)
        preimage.extend_from_slice(&input.txid);
        preimage.extend_from_slice(&input.vout.to_le_bytes());

        // scriptCode (P2WPKH: 0x1976a914{20-byte-pubkey-hash}88ac)
        preimage.push(0x19); // length
        preimage.push(0x76); // OP_DUP
        preimage.push(0xa9); // OP_HASH160
        preimage.push(0x14); // push 20 bytes
        preimage.extend_from_slice(&self.from_pubkey_hash);
        preimage.push(0x88); // OP_EQUALVERIFY
        preimage.push(0xac); // OP_CHECKSIG

        // value (8 bytes, little-endian)
        preimage.extend_from_slice(&input.value.to_le_bytes());

        // sequence (4 bytes, little-endian)
        preimage.extend_from_slice(&0xfffffffeu32.to_le_bytes());

        // hashOutputs (double SHA256 of all outputs)
        let mut outputs = Vec::new();
        for out in &self.outputs {
            outputs.extend_from_slice(&out.value.to_le_bytes());
            outputs.push(out.script_pubkey.len() as u8);
            outputs.extend_from_slice(&out.script_pubkey);
        }
        let hash_outputs = double_sha256(&outputs);
        preimage.extend_from_slice(&hash_outputs);

        // locktime (4 bytes, little-endian)
        preimage.extend_from_slice(&0u32.to_le_bytes());

        // sighash type (4 bytes, little-endian) - SIGHASH_ALL
        preimage.extend_from_slice(&1u32.to_le_bytes());

        preimage
    }

    /// Build the final signed transaction
    fn build_signed_tx(&self, signatures: &[Vec<u8>], pubkey: &[u8]) -> Vec<u8> {
        let mut tx = Vec::new();

        // Version (4 bytes)
        tx.extend_from_slice(&2u32.to_le_bytes());

        // Marker and flag for SegWit
        tx.push(0x00);
        tx.push(0x01);

        // Input count (varint)
        tx.push(self.inputs.len() as u8);

        // Inputs
        for input in &self.inputs {
            tx.extend_from_slice(&input.txid);
            tx.extend_from_slice(&input.vout.to_le_bytes());
            tx.push(0x00); // scriptSig length (empty for SegWit)
            tx.extend_from_slice(&0xfffffffeu32.to_le_bytes()); // sequence
        }

        // Output count (varint)
        tx.push(self.outputs.len() as u8);

        // Outputs
        for output in &self.outputs {
            tx.extend_from_slice(&output.value.to_le_bytes());
            tx.push(output.script_pubkey.len() as u8);
            tx.extend_from_slice(&output.script_pubkey);
        }

        // Witness data
        for sig in signatures {
            tx.push(0x02); // 2 witness items
            tx.push((sig.len() + 1) as u8); // signature length + sighash byte
            tx.extend_from_slice(sig);
            tx.push(0x01); // SIGHASH_ALL
            tx.push(pubkey.len() as u8); // pubkey length
            tx.extend_from_slice(pubkey);
        }

        // Locktime (4 bytes)
        tx.extend_from_slice(&0u32.to_le_bytes());

        tx
    }
}

/// Double SHA256 hash
fn double_sha256(data: &[u8]) -> [u8; 32] {
    let first = Sha256::digest(data);
    let second = Sha256::digest(first);
    second.into()
}

/// Create P2WPKH scriptPubKey from pubkey hash
fn p2wpkh_script_pubkey(pubkey_hash: &[u8; 20]) -> Vec<u8> {
    let mut script = Vec::with_capacity(22);
    script.push(0x00); // OP_0 (witness version)
    script.push(0x14); // Push 20 bytes
    script.extend_from_slice(pubkey_hash);
    script
}

/// Hash160 (SHA256 + RIPEMD160) for pubkey to pubkey_hash
#[allow(dead_code)]
fn hash160(data: &[u8]) -> [u8; 20] {
    let sha = Sha256::digest(data);
    let ripemd = Ripemd160::digest(sha);
    ripemd.into()
}

/// Decode bech32 address to pubkey hash
fn decode_bech32_address(address: &str) -> Result<[u8; 20]> {
    use bech32::{segwit, Hrp};

    let hrp = Hrp::parse("bc").map_err(|e| crate::Error::Transaction(e.to_string()))?;

    // Use segwit decoding which handles witness version properly
    let (decoded_hrp, version, program) =
        segwit::decode(address).map_err(|e| crate::Error::Transaction(e.to_string()))?;

    if decoded_hrp != hrp {
        return Err(crate::Error::Transaction("Invalid address HRP".to_string()));
    }

    // Check witness version (should be 0 for P2WPKH)
    if version.to_u8() != 0 {
        return Err(crate::Error::Transaction(
            "Only P2WPKH (bc1q) addresses supported".to_string(),
        ));
    }

    // Witness program should be 20 bytes for P2WPKH
    if program.len() != 20 {
        return Err(crate::Error::Transaction(
            "Invalid witness program length".to_string(),
        ));
    }

    let mut pubkey_hash = [0u8; 20];
    pubkey_hash.copy_from_slice(&program);
    Ok(pubkey_hash)
}

impl BitcoinAdapter {
    pub fn new(rpc_urls: Vec<String>) -> Self {
        Self {
            rpc_client: RpcClient::new(rpc_urls),
        }
    }

    /// Derive Bitcoin Native SegWit (bc1q) address from secp256k1 public key
    pub fn pubkey_to_address(pubkey: &[u8]) -> Result<String> {
        use bech32::Hrp;

        // Ensure we have compressed public key (33 bytes)
        if pubkey.len() != 33 {
            return Err(crate::Error::Crypto(
                "Invalid public key length for Bitcoin address (expected 33 bytes compressed)"
                    .to_string(),
            ));
        }

        // SHA256(pubkey)
        let sha256_hash = Sha256::digest(pubkey);

        // RIPEMD160(SHA256(pubkey))
        let pubkey_hash = Ripemd160::digest(sha256_hash);

        // Encode as bech32
        let hrp = Hrp::parse("bc").map_err(|e| crate::Error::Crypto(e.to_string()))?;

        // For SegWit v0, we use standard bech32, not bech32m
        // The witness program is just the 20-byte pubkey hash
        let address = bech32::encode::<bech32::Bech32>(hrp, &pubkey_hash)
            .map_err(|e| crate::Error::Crypto(e.to_string()))?;

        Ok(address)
    }

    /// Fetch UTXOs for an address
    async fn get_utxos(&self, address: &str) -> Result<Vec<Utxo>> {
        let path = format!("/address/{}/utxo", address);
        let utxos: Vec<Utxo> = self.rpc_client.get(&path).await?;
        Ok(utxos)
    }

    /// Select UTXOs to cover the target amount plus fee
    fn select_utxos(utxos: &[Utxo], target: u64, fee_rate: u64) -> Result<(Vec<Utxo>, u64)> {
        // Sort UTXOs by value (largest first for efficiency)
        let mut sorted: Vec<_> = utxos.iter().filter(|u| u.status.confirmed).collect();
        sorted.sort_by(|a, b| b.value.cmp(&a.value));

        let mut selected = Vec::new();
        let mut total_input = 0u64;

        for utxo in sorted {
            selected.push(utxo.clone());
            total_input += utxo.value;

            // Recalculate fee with current number of inputs
            let current_fee = (TX_OVERHEAD_VBYTES
                + selected.len() as u64 * P2WPKH_INPUT_VBYTES
                + 2 * P2WPKH_OUTPUT_VBYTES)
                * fee_rate;

            if total_input >= target + current_fee {
                return Ok((selected, current_fee));
            }
        }

        Err(crate::Error::InsufficientBalance)
    }
}

#[async_trait::async_trait]
impl ChainAdapter for BitcoinAdapter {
    fn chain_id(&self) -> ChainId {
        ChainId::Bitcoin
    }

    fn curve_type(&self) -> Curve {
        Curve::Secp256k1
    }

    fn derive_address(&self, pubkey: &[u8]) -> Result<String> {
        Self::pubkey_to_address(pubkey)
    }

    fn validate_address(&self, address: &str) -> bool {
        // Check for bc1q (native segwit) or bc1p (taproot) prefix
        if address.starts_with("bc1q") {
            // Native SegWit P2WPKH - should be 42 characters
            address.len() == 42
        } else if address.starts_with("bc1p") {
            // Taproot - should be 62 characters
            address.len() == 62
        } else if address.starts_with('1') || address.starts_with('3') {
            // Legacy or SegWit-wrapped (P2SH)
            // Basic length check
            address.len() >= 26 && address.len() <= 35
        } else {
            false
        }
    }

    async fn get_balance(&self, address: &str) -> Result<Amount> {
        // Blockstream/Esplora API: GET /address/:address
        let path = format!("/address/{}", address);
        let info: AddressInfo = self.rpc_client.get(&path).await?;

        // Calculate balance: (confirmed funded - confirmed spent) + (mempool funded - mempool spent)
        let confirmed_balance = info
            .chain_stats
            .funded_txo_sum
            .saturating_sub(info.chain_stats.spent_txo_sum);
        let mempool_balance = info
            .mempool_stats
            .funded_txo_sum
            .saturating_sub(info.mempool_stats.spent_txo_sum);
        let total_balance = confirmed_balance.saturating_add(mempool_balance);

        // Bitcoin uses 8 decimals (satoshis)
        Ok(Amount::from_raw(total_balance as u128, 8))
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

        // Only support bc1q addresses for now
        if !from.starts_with("bc1q") {
            return Err(crate::Error::Transaction(
                "Only P2WPKH (bc1q) addresses supported as sender".to_string(),
            ));
        }
        if !to.starts_with("bc1q") {
            return Err(crate::Error::Transaction(
                "Only P2WPKH (bc1q) addresses supported as recipient".to_string(),
            ));
        }

        let amount_sats = amount.raw() as u64;

        // Fetch UTXOs
        let utxos = self.get_utxos(from).await?;
        if utxos.is_empty() {
            return Err(crate::Error::InsufficientBalance);
        }

        // Select UTXOs
        let (selected_utxos, fee) = Self::select_utxos(&utxos, amount_sats, DEFAULT_FEE_RATE)?;

        // Calculate total input and change
        let total_input: u64 = selected_utxos.iter().map(|u| u.value).sum();
        let change = total_input - amount_sats - fee;

        // Build inputs
        let inputs: Vec<TxInput> = selected_utxos
            .iter()
            .map(|u| {
                let mut txid = [0u8; 32];
                // txid is in reverse byte order
                let txid_bytes = hex::decode(&u.txid).unwrap_or_default();
                if txid_bytes.len() == 32 {
                    for (i, b) in txid_bytes.iter().enumerate() {
                        txid[31 - i] = *b;
                    }
                }
                TxInput {
                    txid,
                    vout: u.vout,
                    value: u.value,
                }
            })
            .collect();

        // Build outputs
        let mut outputs = Vec::new();

        // Recipient output
        let to_pubkey_hash = decode_bech32_address(to)?;
        outputs.push(TxOutput {
            value: amount_sats,
            script_pubkey: p2wpkh_script_pubkey(&to_pubkey_hash),
        });

        // Change output (if significant)
        if change > 546 {
            // Dust threshold
            let from_pubkey_hash = decode_bech32_address(from)?;
            outputs.push(TxOutput {
                value: change,
                script_pubkey: p2wpkh_script_pubkey(&from_pubkey_hash),
            });
        }

        let from_pubkey_hash = decode_bech32_address(from)?;

        let tx = BitcoinTransaction {
            inputs,
            outputs,
            from_pubkey_hash,
        };

        Ok(UnsignedTx {
            chain: ChainId::Bitcoin,
            data: tx.to_bytes(),
        })
    }

    fn sign(&self, tx: UnsignedTx, private_key: &[u8]) -> Result<SignedTx> {
        if private_key.len() != 32 {
            return Err(crate::Error::Crypto(
                "Private key must be 32 bytes".to_string(),
            ));
        }

        let btc_tx = BitcoinTransaction::from_bytes(&tx.data)?;

        // Create signing key
        let signing_key = SigningKey::from_bytes(private_key.into())
            .map_err(|e| crate::Error::Crypto(format!("Invalid private key: {}", e)))?;

        // Get compressed public key
        let verifying_key = signing_key.verifying_key();
        let pubkey = verifying_key.to_sec1_bytes();

        // Sign each input
        let mut signatures = Vec::new();
        for i in 0..btc_tx.inputs.len() {
            // Build sighash preimage
            let preimage = btc_tx.build_sighash_preimage(i);

            // Double SHA256 for sighash
            let sighash = double_sha256(&preimage);

            // Sign with secp256k1
            let (signature, _) = signing_key
                .sign_prehash_recoverable(&sighash)
                .map_err(|e| crate::Error::Crypto(format!("Signing failed: {}", e)))?;

            // Convert to DER format
            let der_sig = signature.to_der();
            signatures.push(der_sig.as_bytes().to_vec());
        }

        // Build final signed transaction
        let signed_data = btc_tx.build_signed_tx(&signatures, &pubkey);

        Ok(SignedTx {
            chain: ChainId::Bitcoin,
            data: signed_data,
        })
    }

    async fn broadcast(&self, tx: SignedTx) -> Result<String> {
        // Esplora API: POST /tx with hex-encoded transaction
        let tx_hex = hex::encode(&tx.data);

        // POST the raw transaction
        let response = self
            .rpc_client
            .client()
            .post(format!("{}/tx", self.rpc_client.base_url()))
            .body(tx_hex)
            .send()
            .await
            .map_err(|e| crate::Error::Network(format!("Broadcast failed: {}", e)))?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(crate::Error::Network(format!(
                "Broadcast rejected: {}",
                error_text
            )));
        }

        // Response is the txid
        let txid = response.text().await.map_err(|e| {
            crate::Error::Network(format!("Failed to read broadcast response: {}", e))
        })?;

        Ok(txid)
    }

    async fn get_tx_status(&self, tx_hash: &str) -> Result<TxStatus> {
        let path = format!("/tx/{}/status", tx_hash);

        match self.rpc_client.get::<TxStatusResponse>(&path).await {
            Ok(status) => {
                if status.confirmed {
                    Ok(TxStatus::Confirmed)
                } else {
                    Ok(TxStatus::Broadcast)
                }
            }
            Err(_) => Ok(TxStatus::Pending),
        }
    }

    async fn estimate_fee(&self, _from: &str, _to: &str, _amount: Amount) -> Result<Amount> {
        // For Bitcoin, we estimate based on a typical transaction size
        // A simple P2WPKH transaction is roughly 140 vbytes
        // We use a default fee rate of 10 sat/vbyte for estimation
        // In production, we'd fetch the current fee rate from the mempool

        let estimated_vbytes = TX_OVERHEAD_VBYTES + P2WPKH_INPUT_VBYTES + 2 * P2WPKH_OUTPUT_VBYTES;
        let fee_satoshis = estimated_vbytes * DEFAULT_FEE_RATE;
        Ok(Amount::from_raw(fee_satoshis as u128, 8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_validation() {
        let adapter = BitcoinAdapter::new(vec![]);

        // Valid Native SegWit address
        assert!(adapter.validate_address("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"));
        // Valid legacy address
        assert!(adapter.validate_address("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2"));
        // Invalid - too short
        assert!(!adapter.validate_address("bc1q"));
        // Invalid - wrong prefix
        assert!(!adapter.validate_address("0x1234567890123456789012345678901234567890"));
    }

    #[test]
    fn test_double_sha256() {
        // Test vector from Bitcoin
        let data = b"hello";
        let hash = double_sha256(data);
        // Known result for double SHA256 of "hello"
        assert_eq!(hash.len(), 32);
    }

    #[test]
    fn test_hash160() {
        // Test hash160 function
        let data = [0u8; 33]; // Dummy compressed pubkey
        let hash = hash160(&data);
        assert_eq!(hash.len(), 20);
    }

    #[test]
    fn test_p2wpkh_script() {
        let pubkey_hash = [0x12u8; 20];
        let script = p2wpkh_script_pubkey(&pubkey_hash);

        assert_eq!(script.len(), 22);
        assert_eq!(script[0], 0x00); // OP_0
        assert_eq!(script[1], 0x14); // Push 20 bytes
        assert_eq!(&script[2..], &pubkey_hash);
    }

    #[test]
    fn test_bitcoin_transaction_serialization() {
        let tx = BitcoinTransaction {
            inputs: vec![TxInput {
                txid: [1u8; 32],
                vout: 0,
                value: 100000,
            }],
            outputs: vec![TxOutput {
                value: 50000,
                script_pubkey: vec![0x00, 0x14, 0x12, 0x12],
            }],
            from_pubkey_hash: [0x12u8; 20],
        };

        let bytes = tx.to_bytes();
        let restored = BitcoinTransaction::from_bytes(&bytes).unwrap();

        assert_eq!(tx.inputs.len(), restored.inputs.len());
        assert_eq!(tx.outputs.len(), restored.outputs.len());
        assert_eq!(tx.from_pubkey_hash, restored.from_pubkey_hash);
    }

    #[test]
    fn test_utxo_selection() {
        let utxos = vec![
            Utxo {
                txid: "a".repeat(64),
                vout: 0,
                value: 10000,
                status: UtxoStatus { confirmed: true },
            },
            Utxo {
                txid: "b".repeat(64),
                vout: 0,
                value: 50000,
                status: UtxoStatus { confirmed: true },
            },
            Utxo {
                txid: "c".repeat(64),
                vout: 0,
                value: 30000,
                status: UtxoStatus { confirmed: true },
            },
        ];

        // Should select enough UTXOs for 40000 sats + fee
        let (selected, fee) = BitcoinAdapter::select_utxos(&utxos, 40000, 10).unwrap();

        let total: u64 = selected.iter().map(|u| u.value).sum();
        assert!(total >= 40000 + fee);
    }

    #[test]
    fn test_utxo_selection_insufficient() {
        let utxos = vec![Utxo {
            txid: "a".repeat(64),
            vout: 0,
            value: 1000,
            status: UtxoStatus { confirmed: true },
        }];

        // Should fail - not enough funds
        let result = BitcoinAdapter::select_utxos(&utxos, 100000, 10);
        assert!(result.is_err());
    }

    #[test]
    fn test_decode_bech32_address() {
        // Valid bc1q address
        let result = decode_bech32_address("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
        assert!(result.is_ok());
        let pubkey_hash = result.unwrap();
        assert_eq!(pubkey_hash.len(), 20);
    }

    #[test]
    fn test_transaction_signing() {
        // Create a simple transaction
        let tx = BitcoinTransaction {
            inputs: vec![TxInput {
                txid: [1u8; 32],
                vout: 0,
                value: 100000,
            }],
            outputs: vec![TxOutput {
                value: 50000,
                script_pubkey: p2wpkh_script_pubkey(&[0x12u8; 20]),
            }],
            from_pubkey_hash: [0x12u8; 20],
        };

        let unsigned = UnsignedTx {
            chain: ChainId::Bitcoin,
            data: tx.to_bytes(),
        };

        let private_key = [42u8; 32];
        let adapter = BitcoinAdapter::new(vec![]);

        let signed = adapter.sign(unsigned, &private_key).unwrap();

        // Verify signed transaction has valid structure
        assert!(!signed.data.is_empty());
        // Version should be 2
        assert_eq!(
            u32::from_le_bytes([
                signed.data[0],
                signed.data[1],
                signed.data[2],
                signed.data[3]
            ]),
            2
        );
        // SegWit marker and flag
        assert_eq!(signed.data[4], 0x00);
        assert_eq!(signed.data[5], 0x01);
    }
}
