use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.3.1",
            "HACD transfer to contract",
            "transfer_hacd_to moves a diamond the sender owns into the contract",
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
                description: "Transfer one owned diamond to the sink".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: r#"var sink = {{TransferSink}}
assert size("XYKKWZ") == 6
transfer_hacd_to(sink, 0x01 ++ "XYKKWZ")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Transfer one owned diamond to the sink".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The contract owns one HACD".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(3)) == 1
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The contract owns one HACD".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract holds the diamond".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.3.2",
            "HACD transfer from contract",
            "transfer_hacd_from moves a diamond out of the contract under its PermitHACD hook",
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
                description: "Fund the sink with one diamond".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert size("ZIYNAW") == 6
transfer_hacd_to(sink, 0x01 ++ "ZIYNAW")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with one diamond".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Take the sink's diamond back out".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
var held = hacd_name_list(sink, "\x00\x00\x00", "\x00\x00\x01")
assert size(held) == 6
transfer_hacd_from(sink, 0x01 ++ held)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Take the sink's diamond back out".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The sink owns no diamond again".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(3)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The sink owns no diamond again".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract released the diamond".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.3.3",
            "HACD cross-address transfer",
            "transfer_hacd_from_to hands the contract's diamond to a named recipient",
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
                description: "Fund the sink with one diamond".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: r#"var sink = {{TransferSink}}
assert size("IAINSB") == 6
transfer_hacd_to(sink, 0x01 ++ "IAINSB")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Fund the sink with one diamond".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Hand the diamond straight on to the recipient".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
var held = hacd_name_list(sink, "\x00\x00\x00", "\x00\x00\x01")
assert size(held) == 6
transfer_hacd_from_to(sink, {1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9}, 0x01 ++ held)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: Hand the diamond straight on to the recipient".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The diamond left the sink".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var sink = {{TransferSink}}
assert balance_fungible(sink, u64_to_fold64(3)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint: The diamond left the sink".to_string(),
            },
            TestStep::Verify {
                description: "Verify the cross-address diamond hop".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.3.5",
            "Transfer non-owned diamonds failure",
            "Test transferring diamonds not owned by self should fail",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Attempt to transfer a diamond from an unsigned address".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                actions: vec![ActionData::new(
                    6,
                    "DiaFromToTrs",
                    serde_json::json!({
                        "from": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "to": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "diamonds": "AAAAAA",
                    }),
                )],
            },
            TestStep::Verify {
                description: "Verify transfer non-owned diamonds failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "Type3 SignW2 length 1 != deterministic signer count 2".to_string(),
                    ),
                },
            },
        ],
    }));
}
