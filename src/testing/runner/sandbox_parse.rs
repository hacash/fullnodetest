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
    let ret = value.get("ret_val").unwrap_or(&serde_json::Value::Null);
    Ok(SandboxCallResult {
        output: normalize_scalar_json_value(&ret.to_string()),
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
    Ok((
        normalize_scalar_json_value(&returned.to_string()),
        parse_json_gas_stats(&value),
    ))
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
