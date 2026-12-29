//! Pure response parsing and expectation matching: sandbox/simulation
//! JSON bodies -> `SandboxCallResult`, main-call error-code extraction,
//! scalar JSON normalization, height-delta application, and the
//! look-ahead `is_expected_failure_target` used by `execute.rs` to decide
//! whether a failed step is the intended target of a later
//! `Verify{TxFailure}` (only MintBlock/EnsureMinHeight/Wait steps may sit
//! between the target and its assertion).
//!
//! No HTTP and no context access: everything here is a pure function over
//! strings / JSON values / step slices, unit-testable without a node (see
//! the tests below). A "main call return error code N" failure is surfaced
//! as a successful sandbox call whose output is the code, because
//! caller-contract failure tests assert on the code itself.

use super::*;

pub(super) fn extract_main_call_error_code(input: &str) -> Option<String> {
    let prefix = "main call return error code ";
    let idx = input.find(prefix)?;
    let after = &input[idx + prefix.len()..];
    let num_end = after
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(after.len());
    let num = after[..num_end].trim();
    if num.is_empty() {
        None
    } else {
        Some(num.to_string())
    }
}

pub(super) fn normalize_scalar_json_value(raw: &str) -> String {
    let v = raw.trim();
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

fn quote_json(text: &str) -> String {
    serde_json::to_string(text).expect("serializing a string cannot fail")
}

fn json_bytes_hex(raw: &str, nested: bool) -> Result<String, String> {
    let bytes = hex::decode(raw).map_err(|e| format!("malformed bytes return: {e}"))?;
    if let Some(text) = vmwire::rt::bytes_try_to_readable_string(&bytes) {
        return Ok(if nested { quote_json(&text) } else { text });
    }
    Ok(serde_json::json!({"$bytes_hex": raw}).to_string())
}

fn numeric_json(value: &serde_json::Value, ty: &str) -> Result<String, String> {
    let raw = match value {
        serde_json::Value::String(raw) => raw.as_str(),
        serde_json::Value::Number(number) => return Ok(number.to_string()),
        _ => return Err(format!("expected a decimal {ty} result")),
    };
    let digits = raw.strip_prefix('+').unwrap_or(raw);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("malformed decimal {ty} result"));
    }
    if ty == "u128" && digits.parse::<u128>().is_err() {
        return Err("u128 result is out of range".to_string());
    }
    if ty != "u128" && digits.parse::<u64>().is_err() {
        return Err(format!("{ty} result is out of range"));
    }
    Ok(digits.to_string())
}

/// Render the API's recursively tagged values in the VM's prior debug JSON
/// shape. Large integers stay decimal JSON numbers without a f64 round trip.
fn typed_debug_json(ret: &serde_json::Value, nested: bool) -> Result<String, String> {
    let Some(ty) = ret.get("type").and_then(serde_json::Value::as_str) else {
        return Ok(normalize_scalar_json_value(&ret.to_string()));
    };
    let value = ret
        .get("value")
        .ok_or("typed sandbox value missing `value`")?;
    match ty {
        "nil" => Ok("null".to_string()),
        "bool" => value
            .as_bool()
            .map(|v| v.to_string())
            .ok_or_else(|| "expected a boolean result".to_string()),
        "u8" | "u16" | "u32" | "u64" | "u128" => numeric_json(value, ty),
        "bytes" => {
            let raw = value
                .as_str()
                .ok_or("expected a hexadecimal bytes result")?;
            json_bytes_hex(raw, nested)
        }
        "address" => value
            .as_str()
            .map(quote_json)
            .ok_or_else(|| "expected a readable address result".to_string()),
        "tuple" => {
            let items = value
                .as_array()
                .ok_or("expected tuple result array")?
                .iter()
                .map(|item| typed_debug_json(item, true))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!(r#"{{"$tuple":[{}]}}"#, items.join(",")))
        }
        "list" => {
            let items = value
                .as_array()
                .ok_or("expected list result array")?
                .iter()
                .map(|item| typed_debug_json(item, true))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(format!("[{}]", items.join(",")))
        }
        "map" => {
            let entries = value.as_object().ok_or("expected map result object")?;
            let mut decoded = Vec::with_capacity(entries.len());
            for (key_hex, item) in entries {
                let key =
                    hex::decode(key_hex).map_err(|e| format!("malformed map key hex: {e}"))?;
                decoded.push((key, item));
            }
            if decoded
                .iter()
                .all(|(key, _)| vmwire::rt::bytes_try_to_readable_string(key).is_some())
            {
                let pairs = decoded
                    .iter()
                    .map(|(key, item)| {
                        let key = vmwire::rt::bytes_try_to_readable_string(key)
                            .expect("checked readable map key");
                        Ok(format!(
                            "{}:{}",
                            quote_json(&key),
                            typed_debug_json(item, true)?
                        ))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(format!("{{{}}}", pairs.join(",")))
            } else {
                let items = decoded
                    .iter()
                    .map(|(key, item)| {
                        let value = typed_debug_json(item, true)?;
                        let key_hex = hex::encode(key);
                        let key_field = vmwire::rt::bytes_try_to_readable_string(key)
                            .map(|text| {
                                format!(r#""key":{},"key_hex":"{}","#, quote_json(&text), key_hex)
                            })
                            .unwrap_or_else(|| format!(r#""key_hex":"{}","#, key_hex));
                        Ok(format!(
                            r#"{{{}{}}}"#,
                            key_field,
                            format!("\"value\":{}", value)
                        ))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(format!(r#"{{"$map":[{}]}}"#, items.join(",")))
            }
        }
        other => Err(format!("unsupported sandbox return type {other}")),
    }
}

pub(super) fn sandbox_output(ret: &serde_json::Value) -> Result<String, String> {
    typed_debug_json(ret, false)
}

pub(super) fn parse_standard_sandbox_response(body: &str) -> Result<SandboxCallResult, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("sandbox response parse error: {}", e))?;
    if value["ret"].as_i64() != Some(0) {
        let err = value["err"]
            .as_str()
            .unwrap_or("sandbox call returned failure");
        if let Some(code) = extract_main_call_error_code(err) {
            return Ok(SandboxCallResult {
                output: code,
                gas_used: parse_json_gas_stats(&value),
            });
        }
        return Err(format!("Sandbox call failed: {}", err));
    }
    let ret = value
        .get("return_value")
        .or_else(|| value.get("ret_val"))
        .ok_or_else(|| format!("sandbox response missing return value: {body}"))?;
    Ok(SandboxCallResult {
        output: sandbox_output(ret)?,
        gas_used: parse_json_gas_stats(&value),
    })
}

pub(super) fn parse_simulation_response(
    body: &str,
) -> Result<(String, Option<VmGasStats>), String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("simulation response parse error: {}", e))?;
    if value["ret"].as_i64() != Some(0) {
        return Err(value["err"]
            .as_str()
            .or_else(|| value["error"].as_str())
            .unwrap_or("transaction simulation failed")
            .to_string());
    }
    let returned = value
        .get("return_value")
        .or_else(|| value.get("ret_val"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    Ok((sandbox_output(&returned)?, parse_json_gas_stats(&value)))
}

pub(super) fn is_expected_failure_target(steps: &[TestStep], idx: usize) -> bool {
    for step in steps.get(idx + 1..).unwrap_or_default() {
        match step {
            TestStep::MintBlock { .. }
            | TestStep::MintBlockDrain { .. }
            | TestStep::EnsureMinHeight { .. }
            | TestStep::Wait { .. } => continue,
            TestStep::Verify {
                assertion: Assertion::TxFailure { .. },
                ..
            } => return true,
            _ => return false,
        }
    }
    false
}

pub(super) fn apply_height_delta(height: u64, delta: Option<i64>) -> u64 {
    match delta {
        Some(d) if d < 0 => height.saturating_sub(d.saturating_abs() as u64),
        Some(d) => height.saturating_add(d as u64),
        None => height,
    }
}

#[cfg(test)]
mod expected_failure_target_tests {
    use super::*;

    fn mint() -> TestStep {
        TestStep::MintBlock {
            description: "mint".to_string(),
        }
    }

    fn sandbox() -> TestStep {
        TestStep::SandboxCall {
            description: "target".to_string(),
            contract_key: "C".to_string(),
            function: "f".to_string(),
            params: String::new(),
        }
    }

    fn call() -> TestStep {
        TestStep::CallContractFitsh {
            description: "setup".to_string(),
            password: "p".to_string(),
            fee: "1:248".to_string(),
            gas_max: 0,
            lib_bindings: vec![],
            fit_body: "return 0".to_string(),
        }
    }

    fn expect_failure() -> TestStep {
        TestStep::Verify {
            description: "expect rejection".to_string(),
            assertion: Assertion::TxFailure {
                error_contains: Some("boom".to_string()),
            },
        }
    }

    fn expect_other_verify() -> TestStep {
        TestStep::Verify {
            description: "expect success".to_string(),
            assertion: Assertion::TxSuccess,
        }
    }

    #[test]
    fn last_operation_before_the_assertion_is_the_target() {
        let steps = vec![call(), mint(), sandbox(), mint(), expect_failure()];
        assert!(is_expected_failure_target(&steps, 2));
        assert!(!is_expected_failure_target(&steps, 0));
    }

    #[test]
    fn a_setup_failure_is_not_the_target() {
        let steps = vec![call(), mint(), call(), mint(), expect_failure()];
        assert!(!is_expected_failure_target(&steps, 0));
        assert!(is_expected_failure_target(&steps, 2));
    }

    #[test]
    fn a_trailing_non_failure_verify_is_not_a_target() {
        let steps = vec![call(), mint(), expect_other_verify()];
        assert!(!is_expected_failure_target(&steps, 0));
    }

    #[test]
    fn a_case_without_a_tx_failure_assertion_has_no_target() {
        let steps = vec![call(), mint()];
        assert!(!is_expected_failure_target(&steps, 0));
    }
}

#[cfg(test)]
mod next_response_tests {
    use super::*;

    #[test]
    fn typed_bytes_are_unambiguous() {
        let output = |s: &str| sandbox_output(&serde_json::json!({"type":"bytes", "value":s}));
        assert_eq!(output("4142").unwrap(), "AB");
        assert_eq!(output("ff00").unwrap(), r#"{"$bytes_hex":"ff00"}"#);
        assert!(output("not hex").is_err());
    }

    #[test]
    fn typed_integer_strings_render_as_exact_json_numbers() {
        assert_eq!(
            sandbox_output(&serde_json::json!({"type":"u64", "value":"9"})).unwrap(),
            "9"
        );
        assert_eq!(
            sandbox_output(&serde_json::json!({"type":"u128", "value":"340282366920938463463374607431768211455"})).unwrap(),
            "340282366920938463463374607431768211455"
        );
        assert!(sandbox_output(&serde_json::json!({"type":"u128", "value":"340282366920938463463374607431768211456"})).is_err());
    }

    #[test]
    fn typed_list_and_tuple_keep_the_legacy_container_shapes() {
        let values = serde_json::json!([
            {"type":"u64", "value":"9"},
            {"type":"u64", "value":"10000"}
        ]);
        assert_eq!(
            sandbox_output(&serde_json::json!({"type":"list", "value":values.clone()})).unwrap(),
            "[9,10000]"
        );
        assert_eq!(
            sandbox_output(&serde_json::json!({"type":"tuple", "value":values})).unwrap(),
            r#"{"$tuple":[9,10000]}"#
        );
    }

    #[test]
    fn nested_bytes_and_maps_match_debug_json_readability_rules() {
        let readable = serde_json::json!({"type":"bytes", "value":"6869"});
        let binary = serde_json::json!({"type":"bytes", "value":"ff00"});
        let list = serde_json::json!({
            "type":"list",
            "value":[readable, binary]
        });
        assert_eq!(
            sandbox_output(&list).unwrap(),
            r#"["hi",{"$bytes_hex":"ff00"}]"#
        );

        let readable_map = serde_json::json!({
            "type":"map",
            "value":{"61":{"type":"u128","value":"18446744073709551616"}}
        });
        assert_eq!(
            sandbox_output(&readable_map).unwrap(),
            r#"{"a":18446744073709551616}"#
        );

        let binary_map = serde_json::json!({
            "type":"map",
            "value":{"ff":{"type":"u8","value":7}}
        });
        assert_eq!(
            sandbox_output(&binary_map).unwrap(),
            r#"{"$map":[{"key_hex":"ff","value":7}]}"#
        );

        let mixed_map = serde_json::json!({
            "type":"map",
            "value":{
                "61":{"type":"u8","value":1},
                "ff":{"type":"u8","value":2}
            }
        });
        assert_eq!(
            sandbox_output(&mixed_map).unwrap(),
            r#"{"$map":[{"key":"a","key_hex":"61","value":1},{"key_hex":"ff","value":2}]}"#
        );
    }

    #[test]
    fn standard_sandbox_response_renders_typed_fee_rate_list() {
        let body = r#"{"ret":0,"return_value":{"type":"list","value":[{"type":"u64","value":"9"},{"type":"u64","value":"10000"}]}}"#;
        assert_eq!(
            parse_standard_sandbox_response(body).unwrap().output,
            "[9,10000]"
        );
    }
}
