//! Assert fixed results in signed MainCalls. Expected VM failures also
//! need a matching node refusal.
use crate::testing::*;

pub(crate) fn bytes_literal(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "\"\"".into();
    }
    format!("0x{}", hex::encode(bytes))
}

pub(crate) fn argument(token: &str) -> Option<String> {
    let (raw, ty) = token.trim().split_once(':')?;
    let raw = raw.trim();
    Some(match ty.trim() {
        "u8" | "u16" | "u32" | "u64" | "u128" => {
            format!("{} as {}", raw.parse::<u128>().ok()?, ty.trim())
        }
        "bytes" => bytes_literal(&hex::decode(raw.strip_prefix("0x").unwrap_or(raw)).ok()?),
        "bool" => raw.parse::<bool>().ok()?.to_string(),
        _ => return None,
    })
}

pub(crate) fn expected_literal(expected: &str) -> Option<String> {
    if let Ok(n) = expected.parse::<u128>() {
        return Some(format!("{n} as u128"));
    }
    match expected {
        "true" | "false" => Some(expected.to_string()),
        s if s.starts_with('{') => {
            let data = serde_json::from_str::<serde_json::Value>(s).ok()?;
            Some(bytes_literal(
                &hex::decode(data["$bytes_hex"].as_str()?).ok()?,
            ))
        }
        s if s.starts_with('[') || s.starts_with('"') || s == "null" => None,
        _ => Some(bytes_literal(expected.as_bytes())),
    }
}

fn signed_call(
    contract: &str,
    function: &str,
    args: &str,
    expectation: &Assertion,
) -> Option<Vec<TestStep>> {
    let invoke = format!("Probe.{function}({args})");
    let call = |body: String| TestStep::CallContractFitsh {
        description: format!("Check {function} in a signed transaction"),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 255,
        lib_bindings: vec![("Probe".into(), contract.into())],
        fit_body: format!("{body}\nreturn 0"),
    };
    match expectation {
        Assertion::ReturnEquals { expected } => {
            // Avoid an extra caller local. The local-slot boundary fixtures
            // deliberately use the callee's entire available stack.
            let literal = expected_literal(expected)?;
            Some(vec![
                call(format!("assert {invoke} == {literal}")),
                TestStep::MintBlock {
                    description: format!("Commit {function} assertion"),
                },
                TestStep::Verify {
                    description: format!("Check {function} transaction inclusion"),
                    assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
                },
            ])
        }
        Assertion::TxFailure {
            error_contains: Some(message),
        } if !message.trim().is_empty() => {
            let encoded = serde_json::json!(message).to_string();
            Some(vec![TestStep::ExpectStepFailure {
                description: format!(
                    "Reject the signed {function} call with the same VM diagnostic"
                ),
                // check_submit_response preserves the JSON response body, while
                // the sandbox runner exposes the decoded diagnostic.
                error_contains: Some(encoded[1..encoded.len() - 1].into()),
                step: Box::new(call(invoke)),
            }])
        }
        _ => None,
    }
}

fn is_sandbox_fixture(case: &SimpleTestCase) -> bool {
    // Restrict this adapter to the static 1.* opcode corpus. Stateful
    // workflows and tests that already submit calls retain their own oracles.
    case.metadata.id.starts_with("1.")
        && case.steps.iter().all(|s| {
            matches!(
                s,
                TestStep::DeployContract { .. }
                    | TestStep::MintBlock { .. }
                    | TestStep::MintBlockDrain { .. }
                    | TestStep::SandboxCall { .. }
                    | TestStep::Verify { .. }
            )
        })
}

pub(super) fn add_signed_calls(case: &mut SimpleTestCase) {
    prepare(case, keep_sandbox());
}

fn prepare(case: &mut SimpleTestCase, keep: bool) {
    if !is_sandbox_fixture(case) {
        return;
    }
    let mut checks = Vec::new();
    for (index, step) in case.steps.iter().enumerate() {
        let TestStep::SandboxCall {
            function,
            params,
            contract_key,
            ..
        } = step
        else {
            continue;
        };
        let mut following = case.steps[index + 1..].iter().skip_while(|s| {
            matches!(
                s,
                TestStep::Verify {
                    assertion: Assertion::TxSuccess,
                    ..
                }
            )
        });
        let Some(TestStep::Verify { assertion, .. }) = following.next() else {
            continue;
        };
        if !function
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            continue;
        }
        let Some(args) = params
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(argument)
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if let Some(calls) = signed_call(contract_key, function, &args.join(", "), assertion) {
            checks.extend(calls);
        }
    }
    if keep {
        case.steps.extend(checks);
        return;
    }
    let count = case
        .steps
        .iter()
        .filter(|s| matches!(s, TestStep::SandboxCall { .. }))
        .count();
    assert_eq!(
        count,
        checks
            .iter()
            .filter(|s| matches!(
                s,
                TestStep::CallContractFitsh { .. } | TestStep::ExpectStepFailure { .. }
            ))
            .count(),
        "unhandled opcode oracle for {}",
        case.metadata.id
    );
    case.steps.retain(|s| {
        !matches!(
            s,
            TestStep::SandboxCall { .. }
                | TestStep::Verify {
                    assertion: Assertion::ReturnEquals { .. }
                        | Assertion::TxFailure { .. }
                        | Assertion::TxSuccess,
                    ..
                }
        )
    });
    for check in checks {
        match check {
            TestStep::ExpectStepFailure {
                description,
                step,
                error_contains,
            } => {
                case.steps.push(*step);
                case.steps.push(TestStep::Verify {
                    description,
                    assertion: Assertion::TxFailure { error_contains },
                });
            }
            other => case.steps.push(other),
        }
    }
}

#[test]
fn every_opcode_sandbox_fixture_has_a_signed_oracle() {
    let mut registry = TestRegistry::new();
    super::register_cases(&mut registry);
    let mut committed = 0;
    let mut rejected = 0;
    for original in registry.all_tests() {
        let mut case = SimpleTestCase {
            metadata: original.metadata(),
            contracts: original.contracts(),
            steps: original.steps(),
        };
        if !is_sandbox_fixture(&case) {
            continue;
        }
        let n = case
            .steps
            .iter()
            .filter(|s| matches!(s, TestStep::SandboxCall { .. }))
            .count();
        let start = case.steps.len();
        prepare(&mut case, true);
        let extra = &case.steps[start..];
        let id = &case.metadata.id;
        match case.metadata.expected {
            ExpectedOutcome::Success => {
                assert_eq!(extra.len(), n * 3, "{id}");
                for group in extra.chunks_exact(3) {
                    let [
                        TestStep::CallContractFitsh { fit_body, .. },
                        TestStep::MintBlock { .. },
                        TestStep::Verify {
                            assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
                            ..
                        },
                    ] = group
                    else {
                        panic!("{id}: missing committed assertion")
                    };
                    assert!(fit_body.starts_with("assert Probe."), "{id}");
                }
                committed += n;
            }
            ExpectedOutcome::Failure => {
                assert_eq!(extra.len(), n, "{id}");
                for step in extra {
                    let TestStep::ExpectStepFailure {
                        step,
                        error_contains: Some(error),
                        ..
                    } = step
                    else {
                        panic!("{id}: missing signed refusal")
                    };
                    assert!(!error.is_empty(), "{id}");
                    assert!(
                        matches!(step.as_ref(), TestStep::CallContractFitsh { .. }),
                        "{id}"
                    );
                }
                rejected += n;
            }
        }
    }
    assert!(committed > 0 && rejected > 0);
    eprintln!(
        "Opcode signed calls: {committed} expected to commit and {rejected} expected to be rejected"
    );
}
