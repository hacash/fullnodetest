//! Independent post-state checks run as signed transactions on the next block.
//! Wrong expectations must be rejected at submission, before the correct check.
use crate::testing::*;
use serde_json::json;
mod hooks;

fn call(probe: &str, body: impl Into<String>) -> TestStep {
    TestStep::CallContractFitsh {
        description: format!("Check {probe} in a signed MainCall"),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 128,
        lib_bindings: vec![("P".into(), probe.into())],
        fit_body: body.into(),
    }
}
fn reject(step: TestStep, error: &str) -> TestStep {
    TestStep::ExpectStepFailure {
        description: format!("Reject the wrong expectation ({error})"),
        error_contains: Some(error.into()),
        step: Box::new(step),
    }
}
fn confirm(steps: &mut Vec<TestStep>) {
    steps.push(TestStep::Verify {
        description: "Confirm this transaction ID in the block".into(),
        assertion: Assertion::RecentTxsInBlockOrder {
            count: 1,
            block_height: None,
        },
    });
}
fn commit(steps: &mut Vec<TestStep>, step: TestStep) {
    steps.push(step);
    steps.push(TestStep::MintBlock {
        description: "Mine the signed transaction".into(),
    });
    confirm(steps);
}
fn register_probe(
    registry: &mut TestRegistry,
    id: &str,
    probe: &str,
    source: &str,
    label: &str,
    run: impl FnOnce(&mut Vec<TestStep>),
) {
    let mut steps = vec![];
    commit(
        &mut steps,
        TestStep::DeployContract {
            description: format!("Deploy {probe}"),
            contract_name: probe.into(),
            gas_max: None,
        },
    );
    run(&mut steps);
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            label,
            label,
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(probe, source)],
        steps,
    }));
}
fn hac(registry: &mut TestRegistry) {
    let probe = "V4AssertProbe";
    register_probe(
        registry,
        "SELF.HAC.1",
        probe,
        &super::v4_assertion_templates::assertion_probe_contract(),
        "HAC balance and callback accounting across blocks",
        |steps| {
            let deposit = |expected: u64| {
                call(
                    probe,
                    format!(
                        r#"
var probe = {{{{V4AssertProbe}}}}
assert P.get_received_hac() == (0 as u128)
P.prepare_accept_hac()
transfer_hac_to(probe, zhu_to_hac(1000000 as u64))
assert hac_to_zhu(buf_left_drop(12, balance_coin(probe))) == (1000000 as u64)
if P.get_received_hac() != ({expected} as u128) {{ throw 7702 }}
return 0
"#
                    ),
                )
            };
            let balance = |expected: &str| TestStep::Verify {
                description: "Compare exact HAC amount at the node".into(),
                assertion: Assertion::BalanceEquals {
                    address: "{{V4AssertProbe}}".into(),
                    asset: "hac".into(),
                    expected: expected.into(),
                },
            };
            steps.push(balance("0:0"));
            steps.push(reject(deposit(1_000_001), "7702u16"));
            steps.push(balance("0:0"));
            commit(steps, deposit(1_000_000));
            steps.push(balance("1:246"));
            commit(
                steps,
                call(
                    probe,
                    r#"
assert P.get_received_hac() == (1000000 as u128)
assert hac_to_zhu(buf_left_drop(12, balance_coin({{V4AssertProbe}}))) == (1000000 as u64)
return 0
"#,
                ),
            );
            steps.push(balance("1:246"));
        },
    );
}
fn ast(registry: &mut TestRegistry) {
    let probe = "AstProbe";
    register_probe(
        registry,
        "SELF.AST.1",
        probe,
        &ast_action_probe_contract(),
        "Only boolean true reverts a selectable MainCall",
        |steps| {
            // min=0 can swallow a Revert but must never swallow an integer fault.
            for status in [1, 9] {
                let action = ActionData::new(
                    44,
                    "ContractMainCall",
                    json!({"fit_body":format!("return {status}")}),
                );
                let select =
                    ActionData::new(25, "AstSelect", json!({"min":0,"max":1,"actions":[action]}));
                steps.push(reject(
                    TestStep::SubmitTransaction {
                        description: "Nonzero integer faults the entire transaction".into(),
                        password: "123457".into(),
                        fee: "1:248".into(),
                        gas_max: 128,
                        actions: vec![select],
                    },
                    &format!("main call return error code {status}"),
                ));
            }
            steps.push(TestStep::RunComplexNestedScenario {
                description: "Write 111 then revert, skip 222 and commit 333".into(),
                contract_key: probe.into(),
                scenario: ComplexNestedScenario::AstIfSingleElseOnCondFail,
                fee: "24:244".into(),
                gas_max: 255,
            });
            confirm(steps);
            let check = |expected: u64| {
                call(
                    probe,
                    format!(
                        r#"
assert P.get_s1() == (0 as u64)
assert P.get_s2() == (0 as u64)
if P.get_s3() != ({expected} as u64) {{ throw 7703 }}
return 0
"#
                    ),
                )
            };
            steps.push(reject(check(334), "7703u16"));
            commit(steps, check(333));
        },
    );
}
fn ir(registry: &mut TestRegistry) {
    let probe = "LeaveProbe";
    register_probe(
        registry,
        "SELF.IR.1",
        probe,
        r#"
pragma fitsh 1.0.0
contract LeaveProbe {
    function external ircode leave_calc(a: bool) -> u8 {
        var x = 7 as u8
        { { x = 42 as u8 ir_leave(1) } x = 7 as u8 }
        return if a { x } else { 9 as u8 }
    }
    function external ircode set_marker(v: u64) {
        storage_new("leave_mark", v as bytes, 100)
        return 0
    }
    function external ircode get_marker() -> u64 {
        return storage_load("leave_mark") as u64
    }
}
"#,
        "IRLEAVE skips the outer assignment and IRIFR selects the value",
        |steps| {
            let check = |expected: u64| {
                call(
                    probe,
                    format!(
                        r#"
var sum = (1 as u64) + (P.leave_calc(true) as u64)
if sum != ({expected} as u64) {{ throw 7704 }}
P.set_marker(sum)
return 0
"#
                    ),
                )
            };
            steps.push(reject(check(8), "7704u16"));
            commit(steps, check(43));
            commit(
                steps,
                call(
                    probe,
                    r#"
assert P.get_marker() == (43 as u64)
assert P.leave_calc(false) == (9 as u8)
assert (5 as u64) + (P.leave_calc(true) as u64) == (47 as u64)
return 0
"#,
                ),
            );
        },
    );
}
pub fn register(registry: &mut TestRegistry) {
    hac(registry);
    ast(registry);
    ir(registry);
    hooks::register(registry);
}
