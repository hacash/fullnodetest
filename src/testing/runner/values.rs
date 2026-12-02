//! Step/action parameter decoding: JSON field extraction (required and
//! optional, numeric strings accepted) and HAC / satoshi / diamond / asset
//! amount parsing into protocol field types.
//!
//! Pure translation, no I/O: HAC amounts prefer `zhu` and fall back to
//! `hacash` / `amount` readable strings; diamond names resolve from
//! `diamonds` / `number` / `numbers` through the `diamonds.rs` genesis
//! pool (unknown numbers fall back to "AAAAAA"); asset params accept a
//! `[serial, amount]` array or named fields and are range-checked into a
//! valid `AssetAmt`. The rest of the runner calls these helpers instead of
//! touching `serde_json` directly.

use super::*;

pub(super) fn json_i64(value: &serde_json::Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|n| i64::try_from(n).ok()))
}

pub(super) fn nonneg_i64_to_u64(value: i64) -> Option<u64> {
    if value < 0 { None } else { Some(value as u64) }
}

impl TestRunner {
    pub(super) fn json_required_str(
        params: &serde_json::Value,
        key: &str,
    ) -> Result<String, String> {
        params
            .get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("missing or invalid '{}' in action params", key))
    }

    pub(super) fn json_optional_u64(
        params: &serde_json::Value,
        key: &str,
    ) -> Result<Option<u64>, String> {
        let Some(v) = params.get(key) else {
            return Ok(None);
        };
        if let Some(n) = v.as_u64() {
            return Ok(Some(n));
        }
        if let Some(s) = v.as_str() {
            return s
                .parse::<u64>()
                .map(Some)
                .map_err(|_| format!("invalid '{}' in action params: {}", key, s));
        }
        Err(format!("missing or invalid '{}' in action params", key))
    }

    pub(super) fn json_required_u64(params: &serde_json::Value, key: &str) -> Result<u64, String> {
        Self::json_optional_u64(params, key)?
            .ok_or_else(|| format!("missing or invalid '{}' in action params", key))
    }

    pub(super) fn parse_hac_amount(
        params: &serde_json::Value,
        action_name: &str,
    ) -> Result<Amount, String> {
        if let Some(v) = params.get("zhu") {
            if let Some(n) = v.as_u64() {
                return Ok(Amount::zhu(n));
            }
            if let Some(s) = v.as_str() {
                return s
                    .parse::<u64>()
                    .map(Amount::zhu)
                    .or_else(|_| Amount::from(s))
                    .map_err(|e| format!("invalid {}.zhu '{}': {}", action_name, s, e));
            }
            return Err(format!("missing or invalid 'zhu' in action params"));
        }
        if let Some(hacash_str) = params.get("hacash").and_then(|v| v.as_str()) {
            return Amount::from(hacash_str)
                .map_err(|e| format!("invalid {}.hacash '{}': {}", action_name, hacash_str, e));
        }
        let amount = Self::json_required_str(params, "amount")?;
        Amount::from(&amount)
            .map_err(|e| format!("invalid {}.amount '{}': {}", action_name, amount, e))
    }

    pub(super) fn parse_satoshi_amount(params: &serde_json::Value) -> Result<u64, String> {
        if let Some(v) = Self::json_optional_u64(params, "satoshi")? {
            return Ok(v);
        }
        Self::json_required_u64(params, "amount")
    }

    pub(super) fn diamond_from_number(n: u64) -> &'static str {
        diamonds::by_number(n).unwrap_or("AAAAAA")
    }

    pub(super) fn parse_diamond_name(params: &serde_json::Value) -> Result<String, String> {
        if let Some(s) = params.get("diamond").and_then(|v| v.as_str()) {
            return Ok(s.to_string());
        }
        if let Some(n) = Self::json_optional_u64(params, "number")? {
            return Ok(Self::diamond_from_number(n).to_string());
        }
        Err("missing or invalid 'diamond' in action params".to_string())
    }

    pub(super) fn parse_diamond_list(params: &serde_json::Value) -> Result<String, String> {
        if let Some(s) = params.get("diamonds").and_then(|v| v.as_str()) {
            return Ok(s.to_string());
        }
        if let Some(n) = Self::json_optional_u64(params, "number")? {
            return Ok(Self::diamond_from_number(n).to_string());
        }
        if let Some(items) = params.get("numbers").and_then(|v| v.as_array()) {
            let mut names = Vec::with_capacity(items.len());
            for item in items {
                let n = item
                    .as_u64()
                    .ok_or_else(|| "numbers entries must be u64".to_string())?;
                names.push(Self::diamond_from_number(n).to_string());
            }
            return Ok(names.join(","));
        }
        Err("missing or invalid 'diamonds' in action params".to_string())
    }

    pub(super) fn parse_asset_serial_amount(
        params: &serde_json::Value,
    ) -> Result<(u64, u64), String> {
        if let Some(asset) = params.get("asset") {
            if let Some(items) = asset.as_array() {
                if items.len() != 2 {
                    return Err("asset array must be [serial, amount]".to_string());
                }
                let serial = items[0]
                    .as_u64()
                    .ok_or_else(|| "asset[0] serial must be u64".to_string())?;
                let amount = items[1]
                    .as_u64()
                    .ok_or_else(|| "asset[1] amount must be u64".to_string())?;
                return Ok((serial, amount));
            }
            let serial = Self::json_required_u64(asset, "serial")?;
            let amount = Self::json_required_u64(asset, "amount")?;
            return Ok((serial, amount));
        }
        let serial = Self::json_required_u64(params, "serial")?;
        let amount = Self::json_required_u64(params, "amount")?;
        Ok((serial, amount))
    }

    pub(super) fn asset_amount(serial: u64, amount: u64) -> Result<AssetAmt, String> {
        AssetAmt {
            serial: Fold64::from(serial).map_err(|e| format!("invalid asset serial: {e}"))?,
            amount: Fold64::from(amount).map_err(|e| format!("invalid asset amount: {e}"))?,
        }
        .checked()
        .map_err(|e| format!("invalid asset serial/amount: {e}"))
    }
}
