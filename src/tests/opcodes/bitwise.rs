use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.10.1",
            "BSHR right shift operation",
            "Test right shift opcode: 8 >> 2 = 2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BitwiseTest", &bitwise_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BitwiseTest".to_string(),
                description: "Deploy bitwise test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_shr(8, 2)".to_string(),
                contract_key: "BitwiseTest".to_string(),
                function: "test_shr".to_string(),
                params: "8:u64,2:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify right shift: 8 >> 2 = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.10.2",
            "BSHL left shift operation",
            "Test left shift opcode: 2 << 2 = 8",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BitwiseTest", &bitwise_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BitwiseTest".to_string(),
                description: "Deploy bitwise test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_shl(2, 2)".to_string(),
                contract_key: "BitwiseTest".to_string(),
                function: "test_shl".to_string(),
                params: "2:u64,2:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify left shift: 2 << 2 = 8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.10.3",
            "BXOR XOR operation",
            "Test XOR opcode: 5 ^ 3 = 6 (0101 ^ 0011 = 0110)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BitwiseTest", &bitwise_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BitwiseTest".to_string(),
                description: "Deploy bitwise test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_bxor(5, 3)".to_string(),
                contract_key: "BitwiseTest".to_string(),
                function: "test_bxor".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify XOR: 5 ^ 3 = 6".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "6".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.10.4",
            "BOR bitwise OR operation",
            "Test bitwise OR opcode: 5 | 3 = 7 (0101 | 0011 = 0111)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BitwiseTest", &bitwise_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BitwiseTest".to_string(),
                description: "Deploy bitwise test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_bor(5, 3)".to_string(),
                contract_key: "BitwiseTest".to_string(),
                function: "test_bor".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify bitwise OR: 5 | 3 = 7".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "7".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.10.5",
            "BAND bitwise AND operation",
            "Test bitwise AND opcode: 5 & 3 = 1 (0101 & 0011 = 0001)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BitwiseTest", &bitwise_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BitwiseTest".to_string(),
                description: "Deploy bitwise test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool (ensure deploy tx on-chain if not in first block)"
                    .to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_band(5, 3)".to_string(),
                contract_key: "BitwiseTest".to_string(),
                function: "test_band".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify bitwise AND: 5 & 3 = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
