use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.1",
            "ADD addition operation",
            "Test ADD opcode basic addition function: 1 + 2 = 3",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_add(1, 2)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_add".to_string(),
                params: "1:u64,2:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify addition result: 1 + 2 = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.2",
            "ADD overflow test",
            "Test u64 max value plus 1 overflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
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
            TestStep::SandboxCall {
                description: "Call overflow_add() to execute the overflowing ADD".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "overflow_add".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify overflow failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("Arithmetic(521): arithmetic add check failed with U64(18446744073709551615) and U64(1)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.3",
            "SUB subtraction operation",
            "Test SUB opcode basic subtraction function: 5 - 3 = 2",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_sub(5, 3)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_sub".to_string(),
                params: "5:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify subtraction result: 5 - 3 = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.4",
            "SUB underflow test",
            "Test 0 - 1 (unsigned) underflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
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
            TestStep::SandboxCall {
                description: "Call underflow_sub() to execute the underflowing SUB".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "underflow_sub".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify underflow failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic sub check failed with U64(0) and U64(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.5",
            "MUL multiplication operation",
            "Test MUL opcode basic multiplication function: 3 * 4 = 12",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_mul(3, 4)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_mul".to_string(),
                params: "3:u64,4:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify multiplication result: 3 * 4 = 12".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "12".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.7",
            "DIV division operation",
            "Test DIV opcode basic division function: 10 / 3 = 3",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_div(10, 3)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_div".to_string(),
                params: "10:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify division result: 10 / 3 = 3 (integer division)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.8",
            "DIV divide by zero test",
            "Test divide by zero error: 10 / 0 should fail",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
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
            TestStep::SandboxCall {
                description: "Call div_zero(10) to execute division by zero".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "div_zero".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify divide by zero failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic div check failed with U64(10) and U64(0)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.9",
            "MOD modulo operation",
            "Test MOD opcode basic modulo function: 10 % 3 = 1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_mod(10, 3)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_mod".to_string(),
                params: "10:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify modulo result: 10 % 3 = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.10",
            "MOD modulo zero test",
            "Test modulo zero error: 10 % 0 should fail",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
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
            TestStep::SandboxCall {
                description: "Call mod_zero(10) to execute modulo by zero".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "mod_zero".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify modulo zero failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic mod check failed with U64(10) and U64(0)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.11",
            "POW exponentiation operation",
            "Test POW opcode exponentiation function: 2 ** 3 = 8",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_pow(2, 3) with u32".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_pow".to_string(),
                params: "2:u32,3:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify exponentiation result: 2 ** 3 = 8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.14",
            "INC increment operation",
            "Test increment operation: x += 1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_inc(5)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_inc".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify increment: 5 += 1 = 6".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "6".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.15",
            "DEC decrement operation",
            "Test decrement operation: x -= 1",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "ArithmeticTest",
            &arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ArithmeticTest".to_string(),
                description: "Deploy arithmetic test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_dec(5)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_dec".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify decrement: 5 -= 1 = 4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.20",
            "Type cast: u8 + u16 = u16",
            "Test auto type promotion when adding different integer types: u8(100) + u16(1000) = u16(1100)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ).with_tags(TestTags::new().edge()),
        contracts: vec![
            make_contract_source("TypeCastArithmeticTest", &type_cast_arithmetic_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call add_u8_u16(100, 1000)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "add_u8_u16".to_string(),
                params: "100:u8,1000:u16".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 + u16 type cast: 100 + 1000 = 1100".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1100".to_string() },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.21",
            "Type cast: u8 + u32 = u32",
            "Test u8 + u32 auto-converts to u32: u8(255) + u32(70000) = u32(70255)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "TypeCastArithmeticTest",
            &type_cast_arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool (ensure deploy tx on-chain if not in first block)"
                    .to_string(),
            },
            TestStep::SandboxCall {
                description: "Call add_u8_u32(255, 70000)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "add_u8_u32".to_string(),
                params: "255:u8,70000:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 + u32: 255 + 70000 = 70255".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "70255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.22",
            "Type cast: u16 + u64 = u64",
            "Test u16 + u64 auto-converts to u64: u16(1000) + u64(100) = u64(1100)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "TypeCastArithmeticTest",
            &type_cast_arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call add_u16_u64(1000, 100)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "add_u16_u64".to_string(),
                params: "1000:u16,100:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify u16 + u64 type cast: 1000 + 100 = 1100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1100".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.23",
            "Type cast: u8 * u16 = u16",
            "Test multiplication type cast: u8(10) * u16(100) = u16(1000)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "TypeCastArithmeticTest",
            &type_cast_arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call mul_u8_u16(10, 100)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "mul_u8_u16".to_string(),
                params: "10:u8,100:u16".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 * u16: 10 * 100 = 1000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.24",
            "Type cast: u16 - u8 = u16",
            "Test subtraction type cast: u16(1000) - u8(100) = u16(900)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "TypeCastArithmeticTest",
            &type_cast_arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call sub_u16_u8(1000, 100)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "sub_u16_u8".to_string(),
                params: "1000:u16,100:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u16 - u8: 1000 - 100 = 900".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "900".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.25",
            "Type cast: u64 / u32 = u64",
            "Test division type cast: u64(1000000) / u32(1000) = u64(1000)",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "TypeCastArithmeticTest",
            &type_cast_arithmetic_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastArithmeticTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call div_u64_u32(1000000, 1000)".to_string(),
                contract_key: "TypeCastArithmeticTest".to_string(),
                function: "div_u64_u32".to_string(),
                params: "1000000:u64,1000:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify u64 / u32: 1000000 / 1000 = 1000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.30",
            "u8 ADD overflow: 255 + 1",
            "Test u8 max value 255 plus 1 overflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_add_overflow(255, 1) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_add_overflow".to_string(),
                params: "255:u8,1:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 addition overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic add check failed with U8(255) and U8(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.31",
            "u8 ADD boundary: 254 + 1 = 255",
            "Test u8 boundary value 254 + 1 = 255 no overflow",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_add_boundary()".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_add_boundary".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 boundary addition success: 254 + 1 = 255".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.32",
            "u8 SUB underflow: 0 - 1",
            "Test u8 type 0 minus 1 underflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_sub_underflow(0, 1) to trigger underflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_sub_underflow".to_string(),
                params: "0:u8,1:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 subtraction underflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic sub check failed with U8(0) and U8(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.33",
            "u8 MUL overflow: 16 * 16 = 256",
            "Test u8 multiplication overflow: 16 * 16 = 256 > 255",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_mul_overflow(16, 16) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_mul_overflow".to_string(),
                params: "16:u8,16:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 multiplication overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic mul check failed with U8(16) and U8(16)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.34",
            "u8 MUL boundary: 15 * 17 = 255",
            "Test u8 multiplication boundary: 15 * 17 = 255 no overflow",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool to ensure deployment is on-chain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_mul_boundary()".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_mul_boundary".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 boundary multiplication success: 15 * 17 = 255".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.35",
            "u16 ADD overflow: 65535 + 1",
            "Test u16 max value 65535 plus 1 overflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u16_add_overflow(65535, 1) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u16_add_overflow".to_string(),
                params: "65535:u16,1:u16".to_string(),
            },
            TestStep::Verify {
                description: "Verify u16 addition overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic add check failed with U16(65535) and U16(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.36",
            "u16 SUB underflow: 0 - 1",
            "Test u16 type 0 minus 1 underflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u16_sub_underflow(0, 1) to trigger underflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u16_sub_underflow".to_string(),
                params: "0:u16,1:u16".to_string(),
            },
            TestStep::Verify {
                description: "Verify u16 subtraction underflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic sub check failed with U16(0) and U16(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.37",
            "u16 MUL overflow: 256 * 257",
            "Test u16 multiplication overflow: 256 * 257 = 65792 > 65535",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u16_mul_overflow(256, 257) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u16_mul_overflow".to_string(),
                params: "256:u16,257:u16".to_string(),
            },
            TestStep::Verify {
                description: "Verify u16 multiplication overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic mul check failed with U16(256) and U16(257)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.38",
            "u32 ADD overflow: 4294967295 + 1",
            "Test u32 max value plus 1 overflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u32_add_overflow(4294967295, 1) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u32_add_overflow".to_string(),
                params: "4294967295:u32,1:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify u32 addition overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("Arithmetic(521): arithmetic add check failed with U32(4294967295) and U32(1)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.39",
            "u32 SUB underflow: 0 - 1",
            "Test u32 type 0 minus 1 underflow behavior",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u32_sub_underflow(0, 1) to trigger underflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u32_sub_underflow".to_string(),
                params: "0:u32,1:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify u32 subtraction underflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic sub check failed with U32(0) and U32(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.40",
            "u32 MUL overflow: 65536 * 65537",
            "Test u32 multiplication overflow: 65536 * 65537 > u32::MAX",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u32_mul_overflow(65536, 65537) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u32_mul_overflow".to_string(),
                params: "65536:u32,65537:u32".to_string(),
            },
            TestStep::Verify {
                description: "Verify u32 multiplication overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("Arithmetic(521): arithmetic mul check failed with U32(65536) and U32(65537)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.41",
            "u8 POW overflow: 2 ** 8 = 256",
            "Test u8 power overflow: 2^8 = 256 > 255",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_pow_overflow(2, 8) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_pow_overflow".to_string(),
                params: "2:u8,8:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 power overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic pow check failed with U8(2) and U8(8)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.42",
            "u8 INC overflow: 255 += 1",
            "Test u8 increment operator overflow",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_inc_overflow(255, 1) to trigger overflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_inc_overflow".to_string(),
                params: "255:u8,1:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 increment overflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic add check failed with U8(255) and U8(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.43",
            "u8 DEC underflow: 0 -= 1",
            "Test u8 decrement operator underflow",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(
            "OverflowBoundaryTest",
            &overflow_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call u8_dec_underflow(0, 1) to trigger underflow".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "u8_dec_underflow".to_string(),
                params: "0:u8,1:u8".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 decrement underflow error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic sub check failed with U8(0) and U8(1)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.44",
            "Mixed type ADD avoids overflow",
            "Test casting u8 to u16 before addition to avoid u8 overflow: u16(u8(200)) + u8(100) = 300",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ).with_tags(TestTags::new().edge()),
        contracts: vec![
            make_contract_source("OverflowBoundaryTest", &overflow_boundary_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call mixed_add_no_overflow()".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "mixed_add_no_overflow".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify mixed type addition success: 200 + 100 = 300".to_string(),
                assertion: Assertion::ReturnEquals { expected: "300".to_string() },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.11.45",
            "Mixed type MUL avoids overflow",
            "Test casting u8 to u16 before multiplication to avoid u8 overflow: u16(u8(100)) * u8(100) = 10000",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ).with_tags(TestTags::new().edge()),
        contracts: vec![
            make_contract_source("OverflowBoundaryTest", &overflow_boundary_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OverflowBoundaryTest".to_string(),
                description: "Deploy overflow boundary test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool to ensure deployment is on-chain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call mixed_mul_no_overflow()".to_string(),
                contract_key: "OverflowBoundaryTest".to_string(),
                function: "mixed_mul_no_overflow".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify mixed type multiplication success: 100 * 100 = 10000".to_string(),
                assertion: Assertion::ReturnEquals { expected: "10000".to_string() },
            },
        ],
    }));

    for (id, name, function, description) in [
        (
            "1.11.46",
            "u8 POW constant is folded wider than u8",
            "u8_pow_folded_constant",
            "u8_pow_folded_constant: (2 as u8) ** (8 as u8) folds to u16 256 and fails the u8 return check",
        ),
        (
            "1.11.47",
            "u8 INC constant is folded wider than u8",
            "u8_inc_folded_constant",
            "u8_inc_folded_constant: (255 as u8) + (1 as u8) folds to u16 256 and fails the u8 return check",
        ),
    ] {
        registry.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                name,
                description,
                TestCategory::Opcode,
                ExpectedOutcome::Failure,
                TestPriority::P1,
            )
            .with_tags(TestTags::new().edge()),
            contracts: vec![make_contract_source(
                "OverflowBoundaryTest",
                &overflow_boundary_contract(),
            )],
            steps: vec![
                TestStep::DeployContract {
                    contract_name: "OverflowBoundaryTest".to_string(),
                    description: "Deploy overflow boundary test contract".to_string(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Package deployment transaction".to_string(),
                },
                TestStep::SandboxCall {
                    description: format!("Call {}()", function),
                    contract_key: "OverflowBoundaryTest".to_string(),
                    function: function.to_string(),
                    params: "".to_string(),
                },
                TestStep::Verify {
                    description: format!("Verify {} reverts on the return type check", function),
                    assertion: Assertion::TxFailure {
                        error_contains: Some("cannot cast".to_string()),
                    },
                },
            ],
        }));
    }
}
