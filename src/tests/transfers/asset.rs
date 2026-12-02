use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.4.1",
            "Asset transfer to contract",
            "transfer_asset_to credits the contract with exactly the transferred units",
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
                description: "Transfer 200 units of asset 1012 to the sink".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_asset_to(sink, pack_asset(1012 as u64, 200 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer 200 units of asset 1012 to the sink".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read the sink's asset balance back".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_asset(sink, u64_to_fold64(1012)) == 200
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Read the sink's asset balance back".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract holds the asset units".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.4.2",
            "Asset transfer from contract",
            "transfer_asset_from moves asset units out of the contract under its PermitAsset hook",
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
                description: "Fund the sink with 200 units".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_asset_to(sink, pack_asset(1012 as u64, 200 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with 200 units".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Move the units back out".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_asset_from(sink, pack_asset(1012 as u64, 200 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Move the units back out".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink holds none of that serial".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_asset(sink, u64_to_fold64(1012)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The sink holds none of that serial".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract released the asset units".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.4.3",
            "Asset cross-address transfer",
            "transfer_asset_from_to moves asset units from the contract to a named recipient",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("TransferSink", &transfer_sink_contract())],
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
                description: "Fund the sink with 200 units".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_asset_to(sink, pack_asset(1012 as u64, 200 as u64))
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with 200 units".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Send the units on to the recipient".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
var to = {1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9}
var before = balance_asset(to, u64_to_fold64(1012))
transfer_asset_from_to(sink, {1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9}, pack_asset(1012 as u64, 200 as u64))
assert balance_asset(to, u64_to_fold64(1012)) == before + 200
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Send the units on to the recipient".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink holds none of that serial".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_asset(sink, u64_to_fold64(1012)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The sink holds none of that serial".to_string(),
            },
            TestStep::Verify {
                description: "Verify the cross-address asset hop".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
