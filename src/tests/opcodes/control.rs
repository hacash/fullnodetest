use crate::testing::*;

fn assert_success_contract() -> String {
    r#"
use pragma 0.1.0

contract AssertSuccessTest {
    function external ircode assert_true_then_compute(a: u64) -> u64 {
        assert a > 0
        var b = a + 1
        assert b == a + 1
        return b * 2
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.4",
            "IF true branch",
            "Test if condition executes corresponding branch when true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_if_true(5)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_if_true".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify condition is true: if 5 > 0 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.5",
            "IF-ELSE branch",
            "Test if-else complete branch logic",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_if_else(5)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_if_else".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify if-else: 5 > 10 is false, take else branch returns 1"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.6",
            "IF expression return value",
            "Test if as expression return value",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_if_expr(5)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_if_expr".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify if expression: condition is true returns 100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.7",
            "WHILE loop",
            "Test while loop calculates 0+1+2+...+9 = 45",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_while_loop(10)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_while_loop".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify loop sum: 0+1+...+9 = 45".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "45".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.8",
            "Nested IF branch",
            "Test nested if condition judgment",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_nested_if(1, 1)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_nested_if".to_string(),
                params: "1:u64,1:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify nested if: a>0 and b>0 returns 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.9",
            "ASSERT success",
            "Test assertion continues execution when condition is true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "AssertSuccessTest",
            &assert_success_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "AssertSuccessTest".to_string(),
                description: "Deploy assert success test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call assert_true_then_compute(5)".to_string(),
                contract_key: "AssertSuccessTest".to_string(),
                function: "assert_true_then_compute".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify assertion success continues execution".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify execution passed both true asserts: (5 + 1) * 2 = 12"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "12".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.10",
            "ASSERT failure",
            "Test assertion aborts execution when condition is false",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("EdgeCaseTest", &edge_case_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EdgeCaseTest".to_string(),
                description: "Deploy edge case test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call assert_fail()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Edge".to_string(), "EdgeCaseTest".to_string())],
                fit_body: "Edge.assert_fail()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify assertion failure aborts".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.11",
            "THROW error",
            "Test throw throws error code",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("EdgeCaseTest", &edge_case_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EdgeCaseTest".to_string(),
                description: "Deploy edge case test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call throw_error()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Edge".to_string(), "EdgeCaseTest".to_string())],
                fit_body: "Edge.throw_error()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify throw 123 error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: 123".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.12",
            "ABORT execution",
            "Test abort aborts execution",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("EdgeCaseTest", &edge_case_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "EdgeCaseTest".to_string(),
                description: "Deploy edge case test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call abort_exec()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Edge".to_string(), "EdgeCaseTest".to_string())],
                fit_body: "Edge.abort_exec()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify abort aborts".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.12.13",
            "RETURN early return",
            "Test return early returns function",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ControlFlowTest",
            &control_flow_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ControlFlowTest".to_string(),
                description: "Deploy control flow test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_early_return(1)".to_string(),
                contract_key: "ControlFlowTest".to_string(),
                function: "test_early_return".to_string(),
                params: "1:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify early return: when a=1 directly returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
