use crate::testing::*;

const GOV_GAS_MAX: u8 = 128;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.1",
            "Governance deployment",
            "Deploy governance and verify initial proposal_count",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query proposal_count".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_proposal_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "proposal_count = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.2",
            "Governance query locked",
            "Query locked HACD for address with no locks",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query locked".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_locked".to_string(),
                params: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9:address".to_string(),
            },
            TestStep::Verify {
                description: "locked = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.3",
            "Proposal without stake FAILS",
            "Cannot create proposal without locked HACD",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Create proposal without locked".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.create_proposal("Test proposal", 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, "")
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed proposal".to_string(),
            },
            TestStep::Verify {
                description: "Verify proposal without locked HACD is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.4",
            "Vote non-existent FAILS",
            "Cannot vote on non-existent proposal",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Vote on proposal 0 (non-existent)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.vote(0 as u64, 1 as u32)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed vote".to_string(),
            },
            TestStep::Verify {
                description: "Verify vote for a missing proposal is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.5",
            "Execute non-existent FAILS",
            "Cannot execute non-existent proposal",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Execute proposal 0 (non-existent)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.execute(0 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed execute".to_string(),
            },
            TestStep::Verify {
                description: "Verify execution of a missing proposal is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.6",
            "Query vote empty",
            "Query vote for non-existent proposal returns 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query vote".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_vote_of".to_string(),
                params: "0:u64,1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9:address".to_string(),
            },
            TestStep::Verify {
                description: "vote = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.7",
            "Query proposal status empty",
            "Query status for non-existent proposal returns 0",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query proposal status".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_proposal_status".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "status = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "GOV.8",
            "Governance full proposal lifecycle",
            "Lock 1 HACD on-chain, create proposal 0, vote for it, execute, finalize, then unlock and return the diamond",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Governance", &governance_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Governance".to_string(),
                description: "Deploy governance".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Lock 1 HACD into Governance and create proposal 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
var gov = {{Governance}}
transfer_hacd_to(gov, 0x01 ++ "TBNZTM")
Gov.create_proposal("GOV.8 fund proposal", 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, "")
var me = tx_main_addr()
assert Gov.get_locked(me) == (1 as u64)
assert Gov.get_proposal_status(0 as u64) == (1 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint lock+create tx".to_string(),
            },
            TestStep::Verify {
                description: "lock+create tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },

            TestStep::SandboxCall {
                description: "proposal count after create".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_proposal_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "proposal_count == 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "locked voting power".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_locked".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "locked == 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Vote for proposal 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.vote(0 as u64, 1 as u32)
var me = tx_main_addr()
assert Gov.get_vote_of(0 as u64, me) == (2 as u64)
assert Gov.get_for_votes(0 as u64) == (1 as u128)
assert Gov.get_total_votes(0 as u64) == (1 as u128)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint vote tx".to_string(),
            },
            TestStep::Verify {
                description: "vote tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "against votes stay zero".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_against_votes".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "against_votes == 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Execute proposal 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.execute(0 as u64)
assert Gov.get_proposal_status(0 as u64) == (2 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint execute tx".to_string(),
            },
            TestStep::Verify {
                description: "execute tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },

            TestStep::CallContractFitsh {
                description: "Finalize proposal 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
Gov.finalize(0 as u64)
assert Gov.get_proposal_status(0 as u64) == (3 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint finalize tx".to_string(),
            },
            TestStep::Verify {
                description: "finalize tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "final proposal status".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_proposal_status".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "status == 3 (finalized)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Unlock HACD and return the diamond".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: GOV_GAS_MAX,
                lib_bindings: vec![("Gov".to_string(), "Governance".to_string())],
                fit_body: r#"
var gov = {{Governance}}
Gov.unlock()
var held = hacd_name_list(gov, 0x000000, 0x000001)
assert size(held) == 6
transfer_hacd_from(gov, 0x01 ++ held)
var me = tx_main_addr()
assert Gov.get_locked(me) == (0 as u64)
assert hacd_owner_addrs(0x01 ++ held) == me
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint unlock tx".to_string(),
            },
            TestStep::Verify {
                description: "unlock tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "locked after unlock".to_string(),
                contract_key: "Governance".to_string(),
                function: "get_locked".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "locked == 0 after unlock".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
