use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.1",
            "AND logical AND operation",
            "Test AND opcode: true && false = false",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_and(1, 0)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_and".to_string(),
                params: "1:u64,0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify logical AND: 1 && 0 = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.2",
            "AND evaluates both operands",
            "With false && (5/0==1) the right operand is still evaluated and faults: the VM does not short-circuit AND",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call and_full_eval(1, 2, 0): left false, right divides by zero".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "and_full_eval".to_string(),
                params: "1:u64,2:u64,0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify the right operand evaluated: div fault, not a short-circuited 0".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic div check failed with U64(5) and U64(0)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.3",
            "OR logical OR operation",
            "Test OR opcode: true || false = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_or(1, 0)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_or".to_string(),
                params: "1:u64,0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify logical OR: 1 || 0 = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.4",
            "OR evaluates both operands",
            "With true || (5/0==1) the right operand is still evaluated and faults: the VM does not short-circuit OR",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call or_full_eval(1, 1, 0): left true, right divides by zero".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "or_full_eval".to_string(),
                params: "1:u64,1:u64,0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify the right operand evaluated: div fault, not a short-circuited 1".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic div check failed with U64(5) and U64(0)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.5",
            "EQ equality comparison",
            "Test EQ opcode: 1 == 1 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_eq(5, 5)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_eq".to_string(),
                params: "5:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify equality: 5 == 5 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.7",
            "NEQ inequality comparison",
            "Test NEQ opcode: 1 != 2 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_neq(5, 3)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_neq".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify inequality: 5 != 3 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.8",
            "LT less than comparison",
            "Test LT opcode: 1 < 2 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_lt(3, 5)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_lt".to_string(),
                params: "3:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify less than: 3 < 5 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.9",
            "GT greater than comparison",
            "Test GT opcode: 2 > 1 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_gt(5, 3)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_gt".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify greater than: 5 > 3 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.10",
            "LE less than or equal comparison",
            "Test LE opcode: 1 <= 1 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_le(5, 5)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_le".to_string(),
                params: "5:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify less than or equal: 5 <= 5 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.11",
            "GE greater than or equal comparison",
            "Test GE opcode: 2 >= 2 = true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_ge(5, 5)".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_ge".to_string(),
                params: "5:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify greater than or equal: 5 >= 5 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.9.12",
            "NOT logical NOT operation",
            "Test NOT opcode: !true = false",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("LogicTest", &logic_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LogicTest".to_string(),
                description: "Deploy logic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_not(5) - !(5>0) = false, returns 0".to_string(),
                contract_key: "LogicTest".to_string(),
                function: "test_not".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify logical NOT: !(5 > 0) returns 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
