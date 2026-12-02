//! Read-only node API surface: contract sandbox calls (normal and
//! high-gas variants), contract log query/delete, debug storage values,
//! transaction receipts, block tx-hash lists and balance lookups.
//!
//! Invariants: every response is checked for `ret == 0` before use; a
//! receipt's `block.height` accepts both bare JSON numbers and legacy
//! quoted strings; the block tx list comes from `query/block/intro` with
//! `tx_hash_list=true` (there is no dedicated debug route) and preserves
//! submitted-tx block order; storage keys without an explicit `:type`
//! suffix default to `bytes`; the balance asset selector understands
//! hacash / satoshi / diamond / `asset:<serial>` (unknown serials report
//! 0). Address templates (`{{key}}`) are resolved through the test context
//! before querying. Response bodies are parsed by `sandbox_parse.rs`.

use super::*;

#[derive(Clone, Debug)]
pub(super) struct DebugTxReceipt {
    pub(super) status: String,
    pub(super) pending: bool,
    pub(super) block_height: Option<u64>,
    pub(super) index: Option<usize>,
}

impl TestRunner {
    pub(super) fn sandbox_query(&self, _bytecode: &[u8]) -> Result<String, String> {
        Err("fullnode exposes contract sandbox calls, not arbitrary bytecode queries".to_string())
    }

    pub(super) fn sandbox_call(
        &self,
        contract_addr: &str,
        function: &str,
        params: &str,
        block_height: u64,
    ) -> Result<SandboxCallResult, String> {
        let url = format!(
            "{}query/contract/sandboxcall?contract={}&function={}&params={}&height={}",
            self.api_base,
            urlencoding::encode(contract_addr),
            urlencoding::encode(function),
            urlencoding::encode(params),
            block_height,
        );
        let response = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("Failed to read response: {}", e))?;

        parse_standard_sandbox_response(&response)
    }

    pub(super) fn sandbox_call_high_gas(
        &self,
        contract_addr: &str,
        function: &str,
        params: &str,
        block_height: u64,
        gas_max: Option<u8>,
    ) -> Result<SandboxCallResult, String> {
        let mut url = format!(
            "{}query/contract/sandboxcall?contract={}&function={}&params={}&height={}",
            self.api_base,
            urlencoding::encode(contract_addr),
            urlencoding::encode(function),
            urlencoding::encode(params),
            block_height,
        );
        if let Some(limit) = gas_max {
            url.push_str(&format!("&gas_max={}", limit));
        }
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("Failed to read response: {}", e))?;
        parse_standard_sandbox_response(&body)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn query_contract_logs(
        &self,
        height: u64,
        index: usize,
        address: Option<&str>,
        topic0: Option<&str>,
        topic1: Option<&str>,
        topic2: Option<&str>,
        topic3: Option<&str>,
    ) -> Result<String, String> {
        let mut params = vec![format!("height={}", height), format!("index={}", index)];
        if let Some(addr) = address {
            params.push(format!("address={}", urlencoding::encode(addr)));
        }
        if let Some(v) = topic0 {
            params.push(format!("topic0={}", urlencoding::encode(v)));
        }
        if let Some(v) = topic1 {
            params.push(format!("topic1={}", urlencoding::encode(v)));
        }
        if let Some(v) = topic2 {
            params.push(format!("topic2={}", urlencoding::encode(v)));
        }
        if let Some(v) = topic3 {
            params.push(format!("topic3={}", urlencoding::encode(v)));
        }

        let url = format!("{}query/contract/logs?{}", self.api_base, params.join("&"));
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("contract log query HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("contract log query read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("contract log query parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            return Err(format!("contract log query failed: {}", body));
        }
        Ok(body)
    }

    pub(super) fn delete_contract_logs(&self, height: u64) -> Result<String, String> {
        let url = format!(
            "{}operate/contract/logs/delete?height={}",
            self.api_base, height
        );
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("contract log delete HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("contract log delete read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("contract log delete parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            return Err(format!("contract log delete failed: {}", body));
        }
        if !v["deleted"].as_bool().unwrap_or(false) && !v["ok"].as_bool().unwrap_or(false) {
            return Err(format!("contract log delete unexpected response: {}", body));
        }
        Ok(body)
    }

    pub(super) fn normalize_storage_key_param(key: &str) -> String {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if trimmed.contains(':') {
            trimmed.to_string()
        } else {
            format!("{}:bytes", trimmed)
        }
    }

    pub(super) fn query_debug_contract_storage_value(
        &self,
        contract: &str,
        key: &str,
        context: &TestContext,
    ) -> Result<String, String> {
        let contract_addr = self.resolve_contract_address(contract, context);
        let key_param = Self::normalize_storage_key_param(key);
        if key_param.is_empty() {
            return Err("StorageEquals key cannot be empty".to_string());
        }
        let url = format!(
            "{}debug/contract/storage?contract={}&key={}",
            self.api_base,
            urlencoding::encode(&contract_addr),
            urlencoding::encode(&key_param)
        );
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("debug storage query HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("debug storage query read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("debug storage query parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            return Err(format!("debug storage query failed: {}", body));
        }
        let value = v
            .get("value")
            .ok_or_else(|| format!("debug storage query missing value: {}", body))?;
        Ok(normalize_scalar_json_value(&value.to_string()))
    }

    pub(super) fn query_debug_transaction_receipt(
        &self,
        tx_hash: &str,
    ) -> Result<DebugTxReceipt, String> {
        self.query_debug_transaction_receipt_optional(tx_hash)?
            .ok_or_else(|| format!("debug receipt query did not find {}", tx_hash))
    }

    pub(super) fn query_debug_transaction_receipt_optional(
        &self,
        tx_hash: &str,
    ) -> Result<Option<DebugTxReceipt>, String> {
        let url = format!(
            "{}query/transaction?hash={}",
            self.api_base,
            urlencoding::encode(tx_hash)
        );
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("debug receipt query HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("debug receipt query read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("debug receipt query parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            if v["err"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .contains("transaction not found")
            {
                return Ok(None);
            }
            return Err(format!(
                "debug receipt query failed for {}: {}",
                tx_hash, body
            ));
        }
        match v.get("block") {
            Some(block) => Ok(Some(DebugTxReceipt {
                status: "mined".to_string(),
                pending: false,
                // The API serializes block.height as a bare JSON number
                // (`json_member` writes the value verbatim); accept both
                // number and legacy quoted forms.
                block_height: block["height"]
                    .as_u64()
                    .or_else(|| block["height"].as_str().and_then(|s| s.parse().ok())),
                index: None,
            })),
            None => Ok(Some(DebugTxReceipt {
                status: "pending".to_string(),
                pending: true,
                block_height: None,
                index: None,
            })),
        }
    }

    pub(super) fn query_debug_block_tx_hashes(&self, height: u64) -> Result<Vec<String>, String> {
        // The node has no /debug/block/txs route; /query/block/intro with
        // tx_hash_list=true returns the same ordering (prelude tx skipped,
        // submitted txs keep their relative block order).
        let url = format!(
            "{}query/block/intro?height={}&tx_hash_list=true",
            self.api_base, height
        );
        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("block tx hashes query HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("block tx hashes query read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("block tx hashes parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            return Err(format!(
                "block tx hashes query failed for height {}: {}",
                height, body
            ));
        }
        let txs = v["tx_hash_list"]
            .as_array()
            .ok_or_else(|| format!("block intro missing tx_hash_list: {}", body))?;
        Ok(txs
            .iter()
            .filter_map(|h| h.as_str().map(|s| s.to_string()))
            .collect())
    }

    pub(super) fn recent_submitted_hashes<'a>(
        &'a self,
        context: &'a TestContext,
        count: usize,
    ) -> Result<&'a [String], String> {
        if count == 0 {
            return Err("recent transaction assertion count must be positive".to_string());
        }
        let total = context.submitted_tx_hashes.len();
        if total < count {
            return Err(format!(
                "only {} submitted tx hash(es) available, cannot check {}",
                total, count
            ));
        }
        Ok(&context.submitted_tx_hashes[total - count..])
    }

    pub(super) fn submitted_hash_from_end<'a>(
        &'a self,
        context: &'a TestContext,
        offset_from_end: usize,
    ) -> Result<&'a str, String> {
        let total = context.submitted_tx_hashes.len();
        if offset_from_end >= total {
            return Err(format!(
                "only {} submitted tx hash(es) available, cannot read offset {} from end",
                total, offset_from_end
            ));
        }
        Ok(context.submitted_tx_hashes[total - 1 - offset_from_end].as_str())
    }

    pub(super) fn query_balance_value(&self, address: &str, asset: &str) -> Result<String, String> {
        let mut url = format!(
            "{}query/balance?address={}",
            self.api_base,
            urlencoding::encode(address)
        );

        let asset_norm = asset.trim().to_lowercase();
        let maybe_serial = asset_norm
            .strip_prefix("asset:")
            .and_then(|s| s.trim().parse::<u64>().ok());
        if let Some(serial) = maybe_serial {
            url.push_str(&format!("&asset={}", serial));
        }

        let body = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("balance query HTTP request failed: {}", e))?
            .text()
            .map_err(|e| format!("balance query read response failed: {}", e))?;

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("balance query parse error: {} body={}", e, body))?;
        if v["ret"].as_i64().unwrap_or(-1) != 0 {
            return Err(format!("balance query failed: {}", body));
        }

        let first = v["list"]
            .as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| format!("balance query missing list[0]: {}", body))?;

        match asset_norm.as_str() {
            "hac" | "hacash" => {
                let val = first
                    .get("hacash")
                    .ok_or_else(|| format!("balance response missing hacash field: {}", body))?;
                Ok(normalize_scalar_json_value(&val.to_string()))
            }
            "sat" | "satoshi" => {
                let val = first
                    .get("satoshi")
                    .ok_or_else(|| format!("balance response missing satoshi field: {}", body))?;
                Ok(normalize_scalar_json_value(&val.to_string()))
            }
            "diamond" | "hacd" => {
                let val = first
                    .get("diamond")
                    .ok_or_else(|| format!("balance response missing diamond field: {}", body))?;
                Ok(normalize_scalar_json_value(&val.to_string()))
            }
            _ if maybe_serial.is_some() => {
                let serial = maybe_serial.unwrap_or_default();
                let arr = first
                    .get("assets")
                    .and_then(|a| a.as_array())
                    .ok_or_else(|| format!("balance response missing assets array: {}", body))?;
                for item in arr {
                    if item["serial"].as_u64().unwrap_or_default() == serial {
                        return Ok(normalize_scalar_json_value(&item["amount"].to_string()));
                    }
                }
                Ok("0".to_string())
            }
            _ => Err(format!(
                "Unsupported balance asset selector '{}', expected hacash/satoshi/diamond/asset:<serial>",
                asset
            )),
        }
    }
}
