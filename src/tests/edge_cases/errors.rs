use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.5.1",
            "assert failure abort",
            "Test that assert aborts execution when condition is false",
            TestCategory::EdgeCase,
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call assert_fail()".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "assert_fail".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify assert failure abort".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.5.2",
            "throw error code",
            "Test that throw throws specified error code",
            TestCategory::EdgeCase,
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call throw_error()".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "throw_error".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify throw 123".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: 123".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.5.3",
            "abort execution",
            "Test that abort directly aborts execution",
            TestCategory::EdgeCase,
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
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call abort_exec()".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "abort_exec".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify abort".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.5.4",
            "type error failure",
            "Test that execution fails when types don't match",
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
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
                description: "Call test_u8(256) to trigger the narrowing cast failure".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u8".to_string(),
                params: "256:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify type error failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CastFail(501): cannot cast U64(256)".to_string()),
                },
            },
        ],
    }));
}
