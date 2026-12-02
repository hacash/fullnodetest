use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.2.1",
            "SAT transfer to contract",
            "transfer_sat_to credits the contract with exactly the transferred satoshi",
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
                description: "Transfer 1000 satoshi to the sink".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_sat_to(sink, 1000 as u64)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer 1000 satoshi to the sink".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read the sink's satoshi back".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(2)) == 1000
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Read the sink's satoshi back".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract holds the transferred satoshi".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.2.2",
            "SAT transfer from contract",
            "transfer_sat_from moves satoshi out of the contract under its PermitSAT hook",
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
                description: "Fund the sink with 1000 satoshi".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_sat_to(sink, 1000 as u64)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with 1000 satoshi".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer the satoshi back out".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_sat_from(sink, 1000 as u64)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer the satoshi back out".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink holds no satoshi again".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(2)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The sink holds no satoshi again".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract released the satoshi".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.2.3",
            "SAT cross-address transfer",
            "transfer_sat_from_to moves satoshi from the contract to a named recipient",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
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
                description: "Fund the sink with 1000 satoshi".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
transfer_sat_to(sink, 1000 as u64)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with 1000 satoshi".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Send the satoshi on to the recipient".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
var dest = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
var before = balance_fungible(dest, u64_to_fold64(2))
transfer_sat_from_to(sink, dest, 1000 as u64)
assert balance_fungible(dest, u64_to_fold64(2)) == before + 1000
assert balance_fungible(sink, u64_to_fold64(2)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Send the satoshi on to the recipient".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink stays empty after the hop".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(2)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Check both ends of the hop".to_string(),
            },
            TestStep::Verify {
                description: "Verify the cross-address satoshi hop".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
