use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.1.1",
            "HAC transfer to contract",
            "transfer_hac_to credits the contract with exactly the transferred zhu",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "TransferSink",
            &transfer_sink_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TransferSink".to_string(),
                description: "Deploy the transfer sink".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the sink deployment".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer 1 HAC to the sink".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_hac_to(sink, zhu_to_hac(100000000 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer 1 HAC to the sink".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read the sink's HAC back".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert hac_to_zhu(buf_left_drop(12, balance_coin(sink))) == 100000000
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Read the sink's HAC back".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract holds the transferred HAC".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.1.2",
            "HAC transfer from contract",
            "transfer_hac_from moves HAC out of the contract under its PermitHAC hook",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "TransferSink",
            &transfer_sink_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TransferSink".to_string(),
                description: "Deploy the transfer sink".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint the sink deployment".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund the sink with 1 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_hac_to(sink, zhu_to_hac(100000000 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with 1 HAC".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer the HAC back out".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_hac_from(sink, zhu_to_hac(100000000 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer the HAC back out".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink is empty again".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert hac_to_zhu(buf_left_drop(12, balance_coin(sink))) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The sink is empty again".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract released the HAC".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.1.3",
            "HAC transfer from contract (without Permit) failure",
            "Test transfer_hac_from should fail when PermitHAC is not available",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("NoPermitVault", &payable_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NoPermitVault".to_string(),
                description: "Deploy a HAC-receiving contract without PermitHAC".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deployment".to_string() },
            TestStep::CallContractFitsh {
                description: "Fund the no-permit contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "NoPermitVault".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_to(vault, zhu_to_hac(1000 as u64))\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint funding".to_string() },
            TestStep::CallContractFitsh {
                description: "Attempt HAC withdrawal without PermitHAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "NoPermitVault".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_from(vault, zhu_to_hac(1 as u64))\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify transfer without Permit failed".to_string(),
                assertion: Assertion::TxFailure { error_contains: Some("CallNotExist(321): abst call PermitHAC not found".to_string()) },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.1.5",
            "HAC insufficient balance failure",
            "Test transferring excess HAC should fail",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Transfer more HAC than the test account owns".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                actions: vec![ActionData::new(
                    1,
                    "HacToTrs",
                    serde_json::json!({
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "zhu": u64::MAX,
                    }),
                )],
            },
            TestStep::Verify {
                description: "Verify insufficient balance failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("is insufficient".to_string()),
                },
            },
        ],
    }));
}
