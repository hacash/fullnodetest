use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.1",
            "DUP duplicate stack top",
            "Test DUP duplicates stack top element",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_dup()".to_string(),
                contract_key: "StackTest".to_string(),
                function: "test_dup".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify duplication: a=10, b=a, a+b=20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.7",
            "SWAP swap stack top elements",
            "Test swapping top two stack elements",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_swap()".to_string(),
                contract_key: "StackTest".to_string(),
                function: "test_swap".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify swap: a=1,b=2 after swap a*10+b=21".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "21".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.7.3",
            "ALLOC local variable allocation",
            "Test local variable allocation and usage",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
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
                description: "Call test_local_vars(1, 2, 3)".to_string(),
                contract_key: "StackTest".to_string(),
                function: "test_local_vars".to_string(),
                params: "1:u64,2:u64,3:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify local variable calculation".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify locals: x=1+2=3, y=2+3=5, z=x+y=8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
        ],
    }));
}
