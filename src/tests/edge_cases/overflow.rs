use crate::testing::*;

const U64_MAX: u64 = u64::MAX;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.1.1",
            "u8 maximum value handling",
            "Test u8 maximum value 255 handled correctly",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u8(255) to get u8 max value".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u8".to_string(),
                params: "255:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify u8 maximum value handling".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.1.2",
            "u8 overflow behavior",
            "Test overflow behavior when converting 256 to u8 (expect CastFail)",
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ).with_tags(TestTags::new().edge()),
        contracts: vec![
            make_contract_source("TypeCastTest", &type_cast_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u8(256) - expect CastFail(501) (verified by cast_fail_u8_overflow unit test)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u8".to_string(),
                params: "256:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify narrowing conversion reports CastFail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CastFail(501): cannot cast U64(256)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.1.3",
            "u64 maximum value handling",
            "Test u64 maximum value handled correctly",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Call test_add(U64_MAX, 0)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_add".to_string(),
                params: format!("{}:u64,0:u64", U64_MAX),
            },
            TestStep::Verify {
                description: "Verify U64_MAX + 0 stays U64_MAX (no truncation)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: U64_MAX.to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call test_inc(U64_MAX - 1)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_inc".to_string(),
                params: format!("{}:u64", U64_MAX - 1),
            },
            TestStep::Verify {
                description: "Verify U64_MAX - 1 + 1 == U64_MAX".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: U64_MAX.to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call test_sub(U64_MAX, U64_MAX)".to_string(),
                contract_key: "ArithmeticTest".to_string(),
                function: "test_sub".to_string(),
                params: format!("{0}:u64,{0}:u64", U64_MAX),
            },
            TestStep::Verify {
                description: "Verify U64_MAX - U64_MAX == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.1.5",
            "Division by zero error",
            "Test division by zero should fail",
            TestCategory::EdgeCase,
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call div_zero(10)".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "div_zero".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify division by zero failed".to_string(),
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
            "10.1.6",
            "Modulo by zero error",
            "Test modulo by zero should fail",
            TestCategory::EdgeCase,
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call mod_zero(10)".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "mod_zero".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify modulo by zero failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Arithmetic(521): arithmetic mod check failed with U64(10) and U64(0)"
                            .to_string(),
                    ),
                },
            },
        ],
    }));
}
