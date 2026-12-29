//! Assertion evaluation: `verify_assertion` over the `Assertion` enum plus
//! the two custom-assertion spellings — the `assert:<kind>:...` colon
//! syntax and the `{...}` JSON object form — both whitelisted and
//! fail-closed for anything else.
//!
//! Read-only by design: assertions never mutate the chain or the context;
//! they compare context state (last_return / last_error / last_vm_gas_used
//! / submitted_tx_ids / variables) against expectations, going through
//! `query.rs` for balances, storage values and receipts. Block-order
//! assertions infer the block height from the receipts unless one is given
//! explicitly, then require strictly increasing positions in the block's
//! tx list.

use super::*;

pub(super) fn parse_custom_bool(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        other => Err(format!(
            "invalid custom assertion bool '{}', expected true/false",
            other
        )),
    }
}

impl TestRunner {
    pub(super) fn verify_assertion(
        &self,
        assertion: &Assertion,
        context: &TestContext,
    ) -> Result<String, String> {
        match assertion {
            Assertion::ReturnEquals { expected } => {
                let actual = context.last_return.as_ref().ok_or("No return value")?;
                if actual == expected {
                    Ok(format!("Return value matches: {}", expected))
                } else {
                    Err(format!(
                        "Return value mismatch: expected {}, actual {}",
                        expected, actual
                    ))
                }
            }
            Assertion::ReturnContains { substring } => {
                let actual = context.last_return.as_ref().ok_or("No return value")?;
                if actual.contains(substring) {
                    Ok(format!("Return value contains: {}", substring))
                } else {
                    Err(format!("Return value does not contain: {}", substring))
                }
            }
            Assertion::TxSuccess => {
                if context.last_error.is_none() {
                    Ok("Transaction succeeded".to_string())
                } else {
                    Err(format!("Transaction failed: {:?}", context.last_error))
                }
            }
            Assertion::TxFailure { error_contains } => {
                if let Some(err) = &context.last_error {
                    if let Some(expected) = error_contains {
                        if err.contains(expected) {
                            Ok(format!("Transaction failed and contains: {}", expected))
                        } else {
                            Err(format!(
                                "Error message mismatch: expected to contain {}, actual {}",
                                expected, err
                            ))
                        }
                    } else {
                        Ok("Transaction failed".to_string())
                    }
                } else {
                    Err("Expected failure but transaction succeeded".to_string())
                }
            }
            Assertion::BalanceEquals {
                address,
                asset,
                expected,
            } => {
                let resolved_addr = self.resolve_contract_address(address, context);
                let actual = self.query_balance_value(&resolved_addr, asset)?;
                if actual == *expected {
                    Ok(format!(
                        "Balance matches: {} {} = {}",
                        resolved_addr, asset, expected
                    ))
                } else {
                    Err(format!(
                        "Balance mismatch: {} {} expected {}, actual {}",
                        resolved_addr, asset, expected, actual
                    ))
                }
            }
            Assertion::GasUsedGreaterThanVar { variable } => {
                let current = context
                    .last_vm_gas_used
                    .ok_or("No vm_gas_used available in context")?;
                let baseline = context
                    .get_variable(variable)
                    .ok_or_else(|| format!("Gas baseline variable '{}' not found", variable))?
                    .parse::<u64>()
                    .map_err(|e| format!("Invalid gas baseline variable '{}': {}", variable, e))?;
                if current > baseline {
                    Ok(format!(
                        "Gas comparison matched: current {} > baseline {} ({})",
                        current, baseline, variable
                    ))
                } else {
                    Err(format!(
                        "Gas comparison failed: current {} <= baseline {} ({})",
                        current, baseline, variable
                    ))
                }
            }
            Assertion::GasUsedAtLeast { min } => {
                let current = context
                    .last_vm_gas_used
                    .ok_or("No vm_gas_used available in context")?;
                if current >= *min {
                    Ok(format!("Gas check matched: {} >= {}", current, min))
                } else {
                    Err(format!("Gas check failed: {} < {}", current, min))
                }
            }
            Assertion::StorageEquals {
                contract,
                key,
                expected,
            } => {
                let resolved_addr = self.resolve_contract_address(contract, context);
                let actual =
                    self.query_debug_contract_storage_value(&resolved_addr, key, context)?;
                if actual == *expected {
                    Ok(format!(
                        "Storage matches: {}[{}] = {}",
                        resolved_addr, key, expected
                    ))
                } else {
                    Err(format!(
                        "Storage mismatch: {}[{}] expected {}, actual {}",
                        resolved_addr, key, expected, actual
                    ))
                }
            }
            Assertion::SubmittedTxsInBlockOrder {
                offsets_from_end,
                block_height,
            } => {
                if offsets_from_end.is_empty() {
                    return Err("SubmittedTxsInBlockOrder requires at least one offset".to_string());
                }

                let mut ids = Vec::with_capacity(offsets_from_end.len());
                for offset in offsets_from_end {
                    ids.push(self.submitted_id_from_end(context, *offset)?.to_string());
                }

                let inferred_height = if let Some(height) = block_height {
                    *height
                } else {
                    let mut height: Option<u64> = None;
                    for tx_id in &ids {
                        let receipt = self.query_debug_transaction_receipt(tx_id)?;
                        if receipt.pending || receipt.status != "mined" {
                            return Err(format!(
                                "Transaction {} is not mined: status={}, pending={}",
                                tx_id, receipt.status, receipt.pending
                            ));
                        }
                        let tx_height = receipt.block_height.ok_or_else(|| {
                            format!("Mined receipt for {} missing block_height", tx_id)
                        })?;
                        match height {
                            Some(prev) if prev != tx_height => {
                                return Err(format!(
                                    "Submitted txs are not in the same block: {} at {}, expected {}",
                                    tx_id, tx_height, prev
                                ));
                            }
                            Some(_) => {}
                            None => height = Some(tx_height),
                        }
                    }
                    height
                        .ok_or("No mined block height inferred for submitted tx order assertion")?
                };

                let block_tx_ids = self.query_debug_block_tx_ids(inferred_height)?;
                let mut positions = Vec::with_capacity(ids.len());
                let mut last_pos: Option<usize> = None;
                for tx_id in &ids {
                    let pos = block_tx_ids
                        .iter()
                        .position(|h| h == tx_id)
                        .ok_or_else(|| {
                            format!(
                                "Transaction {} not found in debug block tx list at height {}",
                                tx_id, inferred_height
                            )
                        })?;
                    if let Some(prev) = last_pos
                        && pos <= prev
                    {
                        return Err(format!(
                            "Submitted tx order mismatch at height {}: offsets {:?}, ids {:?}, positions {:?}",
                            inferred_height, offsets_from_end, ids, positions
                        ));
                    }
                    positions.push(pos);
                    last_pos = Some(pos);
                }

                Ok(format!(
                    "Submitted tx offsets {:?} appear in block {} order positions {:?}",
                    offsets_from_end, inferred_height, positions
                ))
            }
            Assertion::SubmittedTxMined { offset_from_end } => {
                let tx_id = self.submitted_id_from_end(context, *offset_from_end)?;
                let receipt = self
                    .query_debug_transaction_receipt_optional(tx_id)?
                    .ok_or_else(|| format!("Submitted tx {} has no debug receipt", tx_id))?;
                if receipt.pending || receipt.status != "mined" {
                    return Err(format!(
                        "Submitted tx {} is not mined: status={}, pending={}",
                        tx_id, receipt.status, receipt.pending
                    ));
                }
                Ok(format!(
                    "Submitted tx {} mined at height {:?} index {:?}",
                    tx_id, receipt.block_height, receipt.index
                ))
            }
            Assertion::SubmittedTxNotMined { offset_from_end } => {
                let tx_id = self.submitted_id_from_end(context, *offset_from_end)?;
                match self.query_debug_transaction_receipt_optional(tx_id)? {
                    None => Ok(format!("Submitted tx {} has no mined receipt", tx_id)),
                    Some(receipt) if receipt.pending || receipt.status != "mined" => Ok(format!(
                        "Submitted tx {} is not mined: status={}, pending={}",
                        tx_id, receipt.status, receipt.pending
                    )),
                    Some(receipt) => Err(format!(
                        "Submitted tx {} unexpectedly mined at height {:?} index {:?}",
                        tx_id, receipt.block_height, receipt.index
                    )),
                }
            }
            Assertion::RecentTxsMined { count, same_block } => {
                let ids = self.recent_submitted_ids(context, *count)?;
                let mut heights = Vec::with_capacity(ids.len());
                let mut indexes = Vec::with_capacity(ids.len());
                for tx_id in ids {
                    let receipt = self.query_debug_transaction_receipt(tx_id)?;
                    if receipt.pending || receipt.status != "mined" {
                        return Err(format!(
                            "Transaction {} is not mined: status={}, pending={}",
                            tx_id, receipt.status, receipt.pending
                        ));
                    }
                    let height = receipt.block_height.ok_or_else(|| {
                        format!("Mined receipt for {} missing block_height", tx_id)
                    })?;
                    heights.push(height);
                    indexes.push(receipt.index.unwrap_or(usize::MAX));
                }
                if *same_block
                    && heights
                        .windows(2)
                        .any(|pair| pair.first().copied() != pair.get(1).copied())
                {
                    return Err(format!(
                        "Recent {} txs were not mined in one block: {:?}",
                        count, heights
                    ));
                }
                Ok(format!(
                    "Recent {} submitted txs mined at heights {:?} with indexes {:?}",
                    count, heights, indexes
                ))
            }
            Assertion::RecentTxsInBlockOrder {
                count,
                block_height,
            } => {
                let ids = self.recent_submitted_ids(context, *count)?;
                let inferred_height = if let Some(height) = block_height {
                    *height
                } else {
                    let mut height: Option<u64> = None;
                    for tx_id in ids {
                        let receipt = self.query_debug_transaction_receipt(tx_id)?;
                        if receipt.pending || receipt.status != "mined" {
                            return Err(format!(
                                "Transaction {} is not mined: status={}, pending={}",
                                tx_id, receipt.status, receipt.pending
                            ));
                        }
                        let tx_height = receipt.block_height.ok_or_else(|| {
                            format!("Mined receipt for {} missing block_height", tx_id)
                        })?;
                        match height {
                            Some(prev) if prev != tx_height => {
                                return Err(format!(
                                    "Recent txs are not in the same block: {} at {}, expected {}",
                                    tx_id, tx_height, prev
                                ));
                            }
                            Some(_) => {}
                            None => height = Some(tx_height),
                        }
                    }
                    height.ok_or("No mined block height inferred for block order assertion")?
                };

                let block_tx_ids = self.query_debug_block_tx_ids(inferred_height)?;
                let mut last_pos: Option<usize> = None;
                let mut positions = Vec::with_capacity(ids.len());
                for tx_id in ids {
                    let pos = block_tx_ids
                        .iter()
                        .position(|h| h == tx_id)
                        .ok_or_else(|| {
                            format!(
                                "Transaction {} not found in debug block tx list at height {}",
                                tx_id, inferred_height
                            )
                        })?;
                    if let Some(prev) = last_pos
                        && pos <= prev
                    {
                        return Err(format!(
                            "Transaction order mismatch at height {}: {:?} positions {:?}",
                            inferred_height, ids, positions
                        ));
                    }
                    last_pos = Some(pos);
                    positions.push(pos);
                }
                Ok(format!(
                    "Recent {} submitted txs appear in block {} order positions {:?}",
                    count, inferred_height, positions
                ))
            }
            // Single Custom arm: delegates to verify_custom_assertion, which
            // accepts only whitelisted assert:<kind>:... / JSON predicates and
            // fails closed for everything else (e.g. RUNNER_API_REQUIRED
            // runner-gap placeholders). A prior unconditional fail-closed arm
            // earlier in this match shadowed this one and made it unreachable;
            // it was removed because whitelisted predicates must execute
            // (V5.HARNESS.CUSTOM_ASSERT.1) while runner-gap placeholders still
            // fail closed through the whitelist guard.
            Assertion::Custom { code } => self.verify_custom_assertion(code, context),
        }
    }

    pub(super) fn verify_custom_assertion(
        &self,
        code: &str,
        context: &TestContext,
    ) -> Result<String, String> {
        if code.trim_start().starts_with('{') {
            return self.verify_custom_assertion_json(code, context);
        }

        let parts = code.split(':').collect::<Vec<_>>();
        if parts.first().copied() != Some("assert") {
            return Err(format!(
                "Custom assertion must use a whitelisted JSON predicate or assert:<kind>:... expression: {}",
                code
            ));
        }
        let kind = parts
            .get(1)
            .copied()
            .ok_or_else(|| format!("Custom assertion missing kind: {}", code))?;

        let assertion = match kind {
            "return_equals" => {
                if parts.len() < 3 {
                    return Err("assert:return_equals requires expected value".to_string());
                }
                Assertion::ReturnEquals {
                    expected: parts[2..].join(":"),
                }
            }
            "return_contains" => {
                if parts.len() < 3 {
                    return Err("assert:return_contains requires substring".to_string());
                }
                Assertion::ReturnContains {
                    substring: parts[2..].join(":"),
                }
            }
            "tx_success" => {
                if parts.len() != 2 {
                    return Err("assert:tx_success takes no arguments".to_string());
                }
                Assertion::TxSuccess
            }
            "tx_failure" => {
                let error_contains = if parts.len() > 2 {
                    Some(parts[2..].join(":"))
                } else {
                    None
                };
                Assertion::TxFailure { error_contains }
            }
            "balance_equals" => {
                if parts.len() != 5 {
                    return Err("assert:balance_equals requires address:asset:expected".to_string());
                }
                Assertion::BalanceEquals {
                    address: parts[2].to_string(),
                    asset: parts[3].to_string(),
                    expected: parts[4].to_string(),
                }
            }
            "storage_equals" => {
                if parts.len() < 5 {
                    return Err("assert:storage_equals requires contract:key:expected".to_string());
                }
                Assertion::StorageEquals {
                    contract: parts[2].to_string(),
                    key: parts[3].to_string(),
                    expected: parts[4..].join(":"),
                }
            }
            "gas_used_at_least" => {
                if parts.len() != 3 {
                    return Err("assert:gas_used_at_least requires min".to_string());
                }
                Assertion::GasUsedAtLeast {
                    min: parts[2]
                        .parse::<u64>()
                        .map_err(|e| format!("invalid gas min '{}': {}", parts[2], e))?,
                }
            }
            "recent_txs_mined" => {
                if parts.len() != 4 {
                    return Err("assert:recent_txs_mined requires count:same_block".to_string());
                }
                Assertion::RecentTxsMined {
                    count: parts[2]
                        .parse::<usize>()
                        .map_err(|e| format!("invalid recent tx count '{}': {}", parts[2], e))?,
                    same_block: parse_custom_bool(parts[3])?,
                }
            }
            "recent_txs_in_block_order" => {
                if parts.len() != 3 {
                    return Err("assert:recent_txs_in_block_order requires count".to_string());
                }
                Assertion::RecentTxsInBlockOrder {
                    count: parts[2]
                        .parse::<usize>()
                        .map_err(|e| format!("invalid recent tx count '{}': {}", parts[2], e))?,
                    block_height: None,
                }
            }
            "submitted_tx_mined" => {
                if parts.len() != 3 {
                    return Err("assert:submitted_tx_mined requires offset_from_end".to_string());
                }
                Assertion::SubmittedTxMined {
                    offset_from_end: parts[2]
                        .parse::<usize>()
                        .map_err(|e| format!("invalid tx offset '{}': {}", parts[2], e))?,
                }
            }
            "submitted_tx_not_mined" => {
                if parts.len() != 3 {
                    return Err(
                        "assert:submitted_tx_not_mined requires offset_from_end".to_string()
                    );
                }
                Assertion::SubmittedTxNotMined {
                    offset_from_end: parts[2]
                        .parse::<usize>()
                        .map_err(|e| format!("invalid tx offset '{}': {}", parts[2], e))?,
                }
            }
            other => {
                return Err(format!(
                    "Unsupported custom assertion kind '{}': {}",
                    other, code
                ));
            }
        };

        self.verify_assertion(&assertion, context)
            .map(|msg| format!("Custom assertion {} passed: {}", kind, msg))
    }

    pub(super) fn verify_custom_assertion_json(
        &self,
        code: &str,
        context: &TestContext,
    ) -> Result<String, String> {
        let value = serde_json::from_str::<serde_json::Value>(code)
            .map_err(|e| format!("invalid custom assertion JSON: {}", e))?;
        let obj = value
            .as_object()
            .ok_or_else(|| "custom assertion JSON must be an object".to_string())?;
        let kind = obj
            .get("kind")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "custom assertion JSON missing string field 'kind'".to_string())?;
        let str_field = |name: &str| -> Result<String, String> {
            obj.get(name)
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .ok_or_else(|| {
                    format!(
                        "custom assertion JSON kind '{}' missing string field '{}'",
                        kind, name
                    )
                })
        };
        let usize_field = |name: &str| -> Result<usize, String> {
            obj.get(name)
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .ok_or_else(|| {
                    format!(
                        "custom assertion JSON kind '{}' missing integer field '{}'",
                        kind, name
                    )
                })
        };

        let assertion = match kind {
            "return_equals" => Assertion::ReturnEquals {
                expected: str_field("expected")?,
            },
            "return_contains" => Assertion::ReturnContains {
                substring: str_field("substring")?,
            },
            "tx_success" => Assertion::TxSuccess,
            "tx_failure" => Assertion::TxFailure {
                error_contains: obj
                    .get("error_contains")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
            },
            "balance_equals" => Assertion::BalanceEquals {
                address: str_field("address")?,
                asset: str_field("asset")?,
                expected: str_field("expected")?,
            },
            "storage_equals" => Assertion::StorageEquals {
                contract: str_field("contract")?,
                key: str_field("key")?,
                expected: str_field("expected")?,
            },
            "gas_used_at_least" => Assertion::GasUsedAtLeast {
                min: obj.get("min").and_then(|v| v.as_u64()).ok_or_else(|| {
                    "custom assertion JSON kind 'gas_used_at_least' missing integer field 'min'"
                        .to_string()
                })?,
            },
            "recent_txs_mined" => Assertion::RecentTxsMined {
                count: usize_field("count")?,
                same_block: obj
                    .get("same_block")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| {
                        "custom assertion JSON kind 'recent_txs_mined' missing bool field 'same_block'"
                            .to_string()
                    })?,
            },
            "recent_txs_in_block_order" => Assertion::RecentTxsInBlockOrder {
                count: usize_field("count")?,
                block_height: None,
            },
            "submitted_tx_mined" => Assertion::SubmittedTxMined {
                offset_from_end: usize_field("offset_from_end")?,
            },
            "submitted_tx_not_mined" => Assertion::SubmittedTxNotMined {
                offset_from_end: usize_field("offset_from_end")?,
            },
            other => {
                return Err(format!(
                    "Unsupported custom assertion JSON kind '{}': {}",
                    other, code
                ));
            }
        };

        self.verify_assertion(&assertion, context)
            .map(|msg| format!("Custom assertion {} passed: {}", kind, msg))
    }
}
