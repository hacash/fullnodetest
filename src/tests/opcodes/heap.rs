use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.6",
            "Heap operations",
            "Test heap_grow, heap_write, heap_read",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("HeapTest", &heap_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HeapTest".to_string(),
                description: "Deploy heap test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_heap_basic() after grow/write/read".to_string(),
                contract_key: "HeapTest".to_string(),
                function: "test_heap_basic".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify heap read returns 4 bytes".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify heap_read returns the 4 written bytes: size == 4 returns 1"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
