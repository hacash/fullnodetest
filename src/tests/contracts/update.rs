use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.2.1",
            "Change update contract",
            "Test ContractUpdate Change operation",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("LibV1", &versioned_lib_source("LibV1", 11)),
            make_contract_source("LibV2", &versioned_lib_source("LibV2", 22)),
            make_contract_source("UpdatableContract", &updatable_contract_source()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LibV1".to_string(),
                description: "Deploy library revision 1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibV1 deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "LibV2".to_string(),
                description: "Deploy library revision 2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibV2 deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "UpdatableContract".to_string(),
                description: "Deploy the updatable contract linked to LibV1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint updatable deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "read() resolves through LibV1".to_string(),
                contract_key: "UpdatableContract".to_string(),
                function: "read".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the pre-update value comes from LibV1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
            TestStep::SubmitTransaction {
                description: "Submit ContractUpdate replacing library entry 0 with LibV2"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    41,
                    "ContractUpdate",
                    serde_json::json!({
                        "address": "{{UpdatableContract}}",
                        "edit": {
                            "new_revision": 1,
                            "library_replace_at": [
                                { "idx": 0, "address": "{{LibV2}}" }
                            ]
                        }
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint the library replacement".to_string(),
            },
            TestStep::SandboxCall {
                description: "read() now resolves through LibV2".to_string(),
                contract_key: "UpdatableContract".to_string(),
                function: "read".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the post-update value comes from LibV2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "22".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.2.2",
            "Append contract",
            "Test ContractUpdate Append operation",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("LibV1", &versioned_lib_source("LibV1", 11)),
            make_contract_source("LibV2", &versioned_lib_source("LibV2", 22)),
            make_contract_source("LibV3", &versioned_lib_source("LibV3", 33)),
            make_contract_source("UpdatableContract", &updatable_contract_source()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LibV1".to_string(),
                description: "Deploy the initial library".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibV1 deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "LibV2".to_string(),
                description: "Deploy the library to append".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibV2 deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "LibV3".to_string(),
                description: "Deploy the replacement target library".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibV3 deployment".to_string(),
            },
            TestStep::DeployContract {
                contract_name: "UpdatableContract".to_string(),
                description: "Deploy the updatable contract linked to LibV1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint updatable deployment".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Submit ContractUpdate appending LibV2 to the library table"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    41,
                    "ContractUpdate",
                    serde_json::json!({
                        "address": "{{UpdatableContract}}",
                        "edit": {
                            "new_revision": 1,
                            "library_add": ["{{LibV2}}"]
                        }
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint the library append".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Submit ContractUpdate replacing entry 1 (proves the append)"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    41,
                    "ContractUpdate",
                    serde_json::json!({
                        "address": "{{UpdatableContract}}",
                        "edit": {
                            "new_revision": 2,
                            "library_replace_at": [
                                { "idx": 1, "address": "{{LibV3}}" }
                            ]
                        }
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint the second update".to_string(),
            },
            TestStep::SandboxCall {
                description: "read() still resolves entry 0 through LibV1".to_string(),
                contract_key: "UpdatableContract".to_string(),
                function: "read".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify entry 0 is untouched by the append".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.2.3",
            "Update non-existent contract failure",
            "Test updating non-existent contract should fail",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Submit ContractUpdate for an address with no contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                actions: vec![ActionData::new(
                    41,
                    "ContractUpdate",
                    serde_json::json!({ "address": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" }),
                )],
            },
            TestStep::Verify {
                description: "Verify update non-existent contract failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("address version 0 is not CONTRACT".to_string()),
                },
            },
        ],
    }));
}

fn versioned_lib_source(name: &str, value: u64) -> String {
    simple_contract(
        name,
        &format!("function external v() -> u64 {{ return {} }}", value),
    )
}

fn updatable_contract_source() -> String {
    r#"
use pragma 0.1.0

contract UpdatableContract {
    library [
        V: {{LibV1}}
    ]

    abstract Change() {
        return 0
    }

    abstract Append() {
        return 0
    }

    function external read() -> u64 {
        return V.v()
    }
}
"#
    .to_string()
}
