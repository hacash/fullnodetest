//! Translate the static HTTP query fixtures to signed MainCall assertions.
//! Queries about the sandbox's own isolation must still run against that API.
use super::opcodes::chain_checks::{argument, bytes_literal, expected_literal};
use crate::testing::*;

fn is_query(step: &TestStep) -> bool {
    match step {
        TestStep::SandboxCall { .. } | TestStep::SandboxCallHighGas { .. } => true,
        TestStep::ExpectStepFailure { step, .. } => is_query(step),
        _ => false,
    }
}

fn escaped(message: &str) -> String {
    let json = serde_json::json!(message).to_string();
    json[1..json.len() - 1].into()
}

fn expression(id: &str, step: &TestStep) -> (String, String, u8) {
    let (key, function, params, gas) = match step {
        TestStep::SandboxCall {
            contract_key,
            function,
            params,
            ..
        } => (contract_key, function, params, 255),
        TestStep::SandboxCallHighGas {
            contract_key,
            function,
            params,
            gas_max,
            ..
        } => (contract_key, function, params, gas_max.unwrap_or(255)),
        _ => unreachable!(),
    };
    assert!(
        function
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    );
    let args = params
        .split(',')
        .filter(|t| !t.trim().is_empty())
        .map(|t| {
            if let Some(addr) = t.trim().strip_suffix(":address") {
                let address = field::Address::from_readable(
                    addr,
                    mainnet::params::address_policy().context(),
                )
                .unwrap();
                // The short zero address is parsed as an integer by Fitsh.
                if addr.len() < 32 {
                    return format!("(0x{} as address)", hex::encode(address.as_bytes()));
                }
                return addr.to_string();
            }
            argument(t).unwrap_or_else(|| panic!("{id}: unsupported query argument {t}"))
        })
        .collect::<Vec<_>>()
        .join(", ");
    (key.clone(), format!("Probe.{function}({args})"), gas)
}

fn signed(key: String, gas: u8, body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("Signed check on {key}"),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: gas,
        lib_bindings: vec![("Probe".into(), key)],
        fit_body: format!("{body}\nreturn 0"),
    }
}

fn check(id: &str, invoke: &str, value: &str) -> String {
    let literal = match (id, value) {
        ("FLP.1", "[9,10000]") => {
            return format!(
                "var rates = {invoke}\nassert length(rates) == 2\nassert rates[0] == 9\nassert rates[1] == 10000"
            );
        }
        ("V4.FL.CROSS.2", "1000") => {
            return format!(
                "var reserves = {invoke}\nassert reserves[1] == 1000\nassert reserves[2] == 100000000"
            );
        }
        ("V4.FLOW.FLASH.CROSS.PROTOCOL", "950") => {
            return format!("var reserves = {invoke}\nassert reserves[1] == 950");
        }
        ("V5.UPDATE.STORAGE.MIGRATION.1", "migrated") => bytes_literal(b"v1-reserve|migrated"),
        ("FN.CALL.2", "0521") => "0x000000000000000521".into(),
        ("OA.1" | "ESC.2", addr) if addr.len() >= 30 => addr.into(),
        ("5.1.4", "true") | ("FN.CONC.1" | "CONC.1", "20") | ("V5.DEFER.MULTI.ORDER.1", "1") => {
            bytes_literal(value.as_bytes())
        }
        (
            "MAINCALL.1" | "MAINCALL.15" | "DEFER.DESTROY.ORDER" | "V5.INTENT.DESTROY_DEFER.1",
            "1",
        ) => "0x0000000000000001".into(),
        _ => expected_literal(value).unwrap_or_else(|| panic!("{id}: unsupported oracle {value}")),
    };
    format!("assert {invoke} == {literal}")
}

// In these workflows a sandbox read observes the next execution height.
// Fold audited read-only checks into the next call on the same contract,
// before it mutates state. A standalone check can occupy a padding block.
fn height_sensitive(id: &str) -> bool {
    matches!(
        id,
        "TKL.2"
            | "PF.2"
            | "V4.STAKE.REWARD.1"
            | "V4.STAKE.COMPOUND.1"
            | "V4.FLOW.GOV.UPGRADE.DEFI"
            | "V4.FLOW.LEND.LIQ.CYCLE"
            | "V4.FLOW.PERP.MARGIN.LIQ"
    )
}

// Restrict view calls to the audited accessors. Even a read-only contract
// may use a normal internal call which the VM rejects in a view context.
fn can_view(step: &TestStep) -> bool {
    matches!(step,TestStep::SandboxCall{contract_key,function,..}
        if (contract_key=="AstProbe" && (function.starts_with("get_s") || function=="cb_count"))
        || (matches!(contract_key.as_str(),"FlashLoanPool"|"FlashLoanPoolA")
            && matches!(function.as_str(),"total_hac"|"accumulated_fees")))
}

pub(super) fn signed_check(call: TestStep) -> Vec<TestStep> {
    vec![
        call,
        TestStep::MintBlock {
            description: "Commit signed check".into(),
        },
        TestStep::Verify {
            description: "Check assertion transaction inclusion".into(),
            assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
        },
    ]
}

pub(super) fn on_chain(id: &str, steps: Vec<TestStep>) -> Option<Vec<TestStep>> {
    if !steps.iter().any(is_query) {
        return None;
    }
    let mut out = Vec::new();
    let mut it = steps.into_iter().peekable();
    while let Some(step) = it.next() {
        if !is_query(&step) {
            out.push(step);
            continue;
        }
        if let TestStep::ExpectStepFailure {
            description,
            error_contains,
            step,
        } = step
        {
            let (key, invoke, gas) = expression(id, &step);
            out.push(TestStep::ExpectStepFailure {
                description,
                error_contains: error_contains.as_deref().map(escaped),
                step: Box::new(signed(key, gas, invoke)),
            });
            continue;
        }
        let (key, invoke, gas) = expression(id, &step);
        if (id == "SYS.9" && invoke.starts_with("Probe.heavy_storage_puts("))
            || id == "EFF.18"
            || (id == "FN.ISO.2" && invoke.starts_with("Probe.write_and_read("))
        {
            out.push(step);
            continue;
        }
        // The very next signed transaction already checks the marker.
        if id == "CALL.ABST.NESTED" && invoke == "Probe.read_marker()" {
            continue;
        }
        let next = match it.peek() {
            Some(TestStep::Verify { assertion, .. }) => Some(assertion),
            _ => None,
        };
        let body = match next {
            Some(Assertion::ReturnEquals { expected }) => check(id, &invoke, expected),
            Some(Assertion::ReturnContains { substring }) => check(id, &invoke, substring),
            Some(Assertion::TxFailure {
                error_contains: Some(message),
            }) => {
                out.push(signed(key, gas, invoke));
                out.push(TestStep::Verify {
                    description: "Check signed call rejection".into(),
                    assertion: Assertion::TxFailure {
                        error_contains: Some(escaped(message)),
                    },
                });
                it.next();
                continue;
            }
            Some(Assertion::TxSuccess) => invoke,
            Some(Assertion::Custom { code }) if code.starts_with("assert:return_equals:") => check(
                id,
                &invoke,
                code.strip_prefix("assert:return_equals:").unwrap(),
            ),
            None if id.starts_with("5.4.") => check(id, &invoke, "0"),
            None if id == "CUPD.3" => check(id, &invoke, "100"),
            _ => panic!("{id}: missing signed oracle for {invoke}"),
        };
        if next.is_some() {
            it.next();
        }
        if id == "V4.FL.CROSS.2" && body.starts_with("var reserves") {
            assert!(
                matches!(it.next(),Some(TestStep::Verify{assertion:Assertion::ReturnContains{substring},..}) if substring=="100000000")
            );
        }
        let mut body = body;
        let timed = height_sensitive(id);
        let view = can_view(&step);
        if timed || view {
            assert!(
                body.starts_with("assert Probe."),
                "{id}: expected getter assertion"
            );
            while matches!(it.peek(),Some(TestStep::SandboxCall{contract_key,..}) if contract_key==&key)
                && (!view || it.peek().is_some_and(can_view))
            {
                let (_, call, _) = expression(id, &it.next().unwrap());
                let Some(TestStep::Verify {
                    assertion: Assertion::ReturnEquals { expected },
                    ..
                }) = it.next()
                else {
                    panic!("{id}: expected adjacent getter equality")
                };
                body.push('\n');
                body.push_str(&check(id, &call, &expected));
            }
            if view {
                body = body.replace("assert Probe.", "assert Probe:");
            }
            if timed {
                match it.peek_mut() {
                    Some(TestStep::CallContractFitsh {
                        lib_bindings,
                        fit_body,
                        ..
                    }) => {
                        if let Some((alias, _)) = lib_bindings.iter().find(|(_, k)| k == &key) {
                            fit_body.insert_str(
                                0,
                                &format!("{}\n", body.replace("Probe.", &format!("{alias}."))),
                            );
                            continue;
                        }
                    }
                    Some(TestStep::EnsureHeightAdvance {
                        blocks,
                        description,
                        ..
                    }) if *blocks > 0 => {
                        *blocks -= 1;
                        if *blocks == 0 {
                            it.next();
                        } else {
                            *description =
                                format!("Advance {} more block(s) after the signed check", *blocks);
                        }
                    }
                    _ => {}
                }
            }
        }
        out.extend(signed_check(signed(key, gas, body)));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_isolation_writes_stay_in_the_sandbox() {
        let registry = crate::tests::create_registry();
        let mut remaining = Vec::new();
        for case in registry.all_tests() {
            let id = case.metadata().id;
            let steps = case.steps();
            if !keep_sandbox() {
                assert!(
                    !steps.iter().any(|s| matches!(
                        s,
                        TestStep::SimulateContractFitsh { .. } | TestStep::SandboxQuery { .. }
                    )),
                    "{id}: unsigned state check"
                );
            }
            for (index, step) in steps.iter().enumerate().filter(|(_, step)| is_query(step)) {
                if keep_sandbox() {
                    remaining.push(id.clone());
                    continue;
                }
                let (TestStep::SandboxCall { function, .. }
                | TestStep::SandboxCallHighGas { function, .. }) = step
                else {
                    panic!("{id}: nested sandbox call");
                };
                let read = match (id.as_str(), function.as_str()) {
                    ("FN.ISO.2", "write_and_read") => ".read_val(",
                    ("EFF.18", "sb_write") => ".sb_read(",
                    ("SYS.9", "heavy_storage_puts") => ".get_storage_count(",
                    _ => panic!("{id}: unexpected sandbox call {function}"),
                };
                assert!(
                    steps[index + 1..].iter().any(|s| matches!(s,
                    TestStep::CallContractFitsh { fit_body,.. }
                    if fit_body.contains(read) && fit_body.contains("assert "))),
                    "{id}: missing signed isolation check"
                );
                remaining.push(id.clone());
            }
        }
        if keep_sandbox() {
            assert!(remaining.len() >= 1962);
        } else {
            remaining.sort();
            assert_eq!(remaining, ["EFF.18", "FN.ISO.2", "SYS.9"]);
        }
    }

    #[test]
    fn signed_queries_preserve_height_and_failure_labels() {
        let registry = crate::tests::create_registry();
        let steps = |id| registry.get(id).unwrap().steps();
        let price = steps("PF.2");
        let padded: u64 = price
            .iter()
            .filter_map(|s| match s {
                TestStep::EnsureHeightAdvance { blocks, .. } => Some(*blocks),
                _ => None,
            })
            .sum();
        if keep_sandbox() {
            assert_eq!(padded, 2);
            return;
        }
        assert_eq!(padded, 1);
        assert!(price.iter().any(|s| matches!(s,TestStep::CallContractFitsh{fit_body,..}
            if fit_body.contains("get_last() == 150") && fit_body.contains("get_cumulative() == 100"))));
        let claim = steps("V4.STAKE.REWARD.1");
        assert!(
            claim
                .iter()
                .any(|s| matches!(s,TestStep::CallContractFitsh{fit_body,..}
            if fit_body.split_once("Stk.claim_rewards()").is_some_and(|(before,_)|
                before.contains("assert Stk.get_pending_reward(") && before.contains("== 30000"))))
        );
        assert!(steps("4.1.5").windows(2).any(|pair| matches!(pair, [
            TestStep::CallContractFitsh { gas_max:1, .. },
            TestStep::Verify {assertion: Assertion::TxFailure{error_contains:Some(label)},..}
        ] if label=="OutOfGas(401)")));
        assert!(steps("DATA.7").iter().any(|s| matches!(s,
            TestStep::ExpectStepFailure {error_contains:Some(label),step,..}
            if label.contains("CastBeValueFail") && matches!(step.as_ref(),TestStep::CallContractFitsh{..}))));
    }
}
