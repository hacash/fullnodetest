use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "4.3.1",
            "Call depth boundary (30 nested calls) succeeds",
            "Sandbox entry consumes one frame; 30 recursive calls are the highest observed permitted depth before the 33-call rejection",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy recursive depth probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deployment".to_string() },
            TestStep::SandboxCall {
                description: "Call recursive depth probe with 30 nested calls".to_string(),
                contract_key: "CallTest".to_string(),
                function: "recurse".to_string(),
                params: "30:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify maximum observed call depth succeeds".to_string(),
                assertion: Assertion::ReturnEquals { expected: "0".to_string() },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "4.3.2",
            "Call depth limit (32)",
            "Test call depth exceeding 32 should fail",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call recursive depth probe with 33 nested calls".to_string(),
                contract_key: "CallTest".to_string(),
                function: "recurse".to_string(),
                params: "33:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify call depth exceeded failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfCallDepth".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "4.3.4",
            "Composite type length limit (128)",
            "Test list/Map length exceeding 128 should fail",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("ContainerTest", &container_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ContainerTest".to_string(),
                description: "Deploy container test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Construct a list with 129 members".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "list_over_limit".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify composite type exceeded limit failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfCompoLen".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "4.3.5",
            "Recursive frame limit",
            "Test recursive frames are bounded by the VM call-depth limit",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source("StackTest", &stack_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StackTest".to_string(),
                description: "Deploy stack test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Recursively build frames beyond the VM stack limit".to_string(),
                contract_key: "StackTest".to_string(),
                function: "stack_over_limit".to_string(),
                params: "257:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify recursive frame limit failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfCallDepth".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "4.1.5",
            "Insufficient Gas failure",
            "Test execution should fail when Gas is insufficient",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().gas().security()),
        contracts: vec![make_contract_source("GasTest", &gas_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "GasTest".to_string(),
                description: "Deploy Gas test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCallHighGas {
                description: "Run complex_op with a deliberately insufficient gas cap".to_string(),
                contract_key: "GasTest".to_string(),
                function: "complex_op".to_string(),
                params: "64:u64".to_string(),
                gas_max: Some(1),
            },
            TestStep::Verify {
                description: "Verify insufficient Gas failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfGas(401)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.2.1",
            "Empty list access failure",
            "Test accessing empty list element should fail",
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
                description: "Access index zero on an empty list".to_string(),
                contract_key: "EdgeCaseTest".to_string(),
                function: "empty_list_access".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify empty list access failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CompoNoFindItem".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "10.2.2",
            "List out of bounds failure",
            "Test list out of bounds access should fail",
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("ContainerTest", &container_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ContainerTest".to_string(),
                description: "Deploy container test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Access index 99 in a five-element list".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_list_index".to_string(),
                params: "99:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify list out of bounds failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CompoNoFindItem".to_string()),
                },
            },
        ],
    }));
}
