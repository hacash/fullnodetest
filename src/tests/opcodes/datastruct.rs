use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.5",
            "length(list)",
            "Test length() returns list size",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy data structure test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_length()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_length".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify length([1,2,3,4,5])=5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.6",
            "head(list)",
            "Test head() returns first element",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_head()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_head".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify head([10,20,30])=10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.7",
            "take_last(list)",
            "Test take_last() returns last element",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_back()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_back".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify take_last([10,20,30])=30".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.8",
            "append(list, item)",
            "Test append() adds element",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_append()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_append".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify append([1,2,3], 4) length=4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.23",
            "item_get(tuple, index)",
            "Test item_get() reads a Tuple item by index",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_tuple_item_get()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_tuple_item_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify item_get(tuple(11,22,33), 1)=22".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "22".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.9",
            "has_key(map, key)",
            "Test has_key() checks map key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_has_key() on map {a:1, b:2}".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_has_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify has_key returns 1".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify has_key finds the existing key a: returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.10",
            "keys(map)",
            "Test keys() returns map keys",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_keys_count() on map {x:1, y:2, z:3}".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_keys_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify keys count=3".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify keys() yields one key per entry: length = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.6.13",
            "clone(list)",
            "Test clone() copies list",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "DataStructureTest",
            &data_structure_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DataStructureTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_clone()".to_string(),
                contract_key: "DataStructureTest".to_string(),
                function: "test_clone".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify clone length match".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
