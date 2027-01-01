pub mod amount;
mod chain;
pub mod crypto;
pub mod fungible_view;
pub mod guards;
pub mod hash_buf;
pub mod intent_flat;
pub mod intent_ops;
pub mod ir_ops;
mod native;
pub mod recent;
mod semantics;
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
    native::register(registry);
    semantics::register(registry);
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
    steps.push(rejection_check(id, expected_error));
    register_failure(registry, id, name, description, contracts, steps);
}

fn rejection_check(id: &str, expected_error: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {id} rejects the invalid operation"),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected_error.into()),
        },
    }
}

fn register_failure(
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
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts,
        steps,
    }));
}

#[test]
fn vm_surface_runs_signed_calls_in_both_modes() {
    let mut registry = TestRegistry::new();
    register(&mut registry);
    let mut queries = 0;
    for case in registry.all_tests() {
        let steps = case.steps();
        let meta = case.metadata();
        assert!(
            steps.iter().any(|step| matches!(
                step,
                TestStep::CallContractFitsh { .. } | TestStep::CallContractFitshTxActions { .. }
            )),
            "{} has no signed VM call",
            meta.id
        );
        for (index, step) in steps.iter().enumerate() {
            if matches!(
                step,
                TestStep::SandboxCall { .. } | TestStep::SandboxCallHighGas { .. }
            ) {
                queries += 1;
                assert!(keep_sandbox(), "unexpected query for {}", meta.id);
                assert!(matches!(
                    steps.get(index + 1),
                    Some(TestStep::Verify { .. })
                ));
            }
        }
    }
    // The compatibility suite retains every original HTTP query.
    assert_eq!(queries, if keep_sandbox() { 172 } else { 0 });
}
