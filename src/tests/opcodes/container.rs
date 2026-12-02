use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.1",
            "NEWLIST create empty list",
            "Test creating empty list []",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_list_empty()".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_list_empty".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify create empty list".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.2",
            "NEWMAP create empty Map",
            "Test creating empty Map map{}",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_map_empty()".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_map_empty".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify create empty Map".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.3",
            "PACKLIST pack list",
            "Test list literal [1, 2, 3]",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_list_create()".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_list_create".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify list creation".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.4",
            "PACKMAP pack Map",
            "Test Map literal map{k:v}",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_map_create()".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_map_create".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify Map creation".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.11",
            "ITEMGET list index access",
            "Test list[index] access",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_list_index(0)".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_list_index".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify li[0] = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.12",
            "ITEMGET Map key access",
            "Test map[key] access",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_map_access()".to_string(),
                contract_key: "ContainerTest".to_string(),
                function: "test_map_access".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify map[name] == test returns 0 (success)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
