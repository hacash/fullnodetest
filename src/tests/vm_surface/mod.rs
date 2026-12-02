pub mod amount;
pub mod crypto;
pub mod fungible_view;
pub mod guards;
pub mod hash_buf;
pub mod intent_flat;
pub mod intent_ops;
pub mod ir_ops;
pub mod recent;
pub mod tx_meta;
pub mod volatile;

use crate::testing::*;

pub const FEE: &str = "1:248";

pub fn deploy_steps(contract_name: &str, description: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: description.to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {} deploy tx", contract_name),
        },
    ]
}

pub fn sandbox_step(contract: &str, function: &str, description: &str) -> TestStep {
    TestStep::SandboxCall {
        description: description.to_string(),
        contract_key: contract.to_string(),
        function: function.to_string(),
        params: String::new(),
    }
}

pub fn assert_returns_one(contract: &str, function: &str, description: &str) -> Vec<TestStep> {
    vec![
        sandbox_step(contract, function, description),
        TestStep::Verify {
            description: format!("{} returned 1", function),
            assertion: Assertion::ReturnEquals {
                expected: "1".to_string(),
            },
        },
    ]
}

pub fn register_success(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    contracts: Vec<ContractSource>,
    steps: Vec<TestStep>,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts,
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    amount::register(registry);
    volatile::register(registry);
    ir_ops::register(registry);
    tx_meta::register(registry);
    recent::register(registry);
    hash_buf::register(registry);
    guards::register(registry);
    fungible_view::register(registry);
    intent_flat::register(registry);
    intent_ops::register(registry);
    crypto::register(registry);
}

pub fn register_revert(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    contracts: Vec<ContractSource>,
    mut steps: Vec<TestStep>,
    expected_error: &str,
) {
    steps.push(TestStep::Verify {
        description: format!("Verify {} rejects the invalid operation", id),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected_error.to_string()),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts,
        steps,
    }));
}
