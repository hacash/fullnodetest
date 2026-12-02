use crate::testing::*;

const OA_GAS_MAX: u8 = 128;

fn oracle_source_three_address() -> String {
    use field::Address;
    use sys::Account;
    let acc = Account::create_by_password("oracle_source_three").expect("source 3 account");
    Address::from(*acc.address()).to_readable()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.1",
            "OracleAggregator deployment",
            "Deploy, init, verify owner",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init owner".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.init()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint init".to_string(),
            },
            TestStep::Verify {
                description: "Init succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query owner".to_string(),
                contract_key: "OracleAggregator".to_string(),
                function: "get_owner".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Owner is the account that ran init".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.2",
            "Oracle empty source count",
            "Source count should be 0 on fresh deploy",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query source_count".to_string(),
                contract_key: "OracleAggregator".to_string(),
                function: "source_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "source_count = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.3",
            "Oracle add source",
            "Init owner and add oracle source",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init and add source".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.init()
Oracle.add_source(tx_main_addr())
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint add source".to_string(),
            },
            TestStep::Verify {
                description: "Add source succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query source_count after add".to_string(),
                contract_key: "OracleAggregator".to_string(),
                function: "source_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "source_count = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.4",
            "Add source non-owner FAILS",
            "Non-owner cannot add oracle source",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Add source without owner".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.add_source(tx_main_addr())
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed add source".to_string(),
            },
            TestStep::Verify {
                description: "Verify non-owner source addition is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.5",
            "Submit price unauthorized FAILS",
            "Unauthorized source cannot submit price",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init owner".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.init()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint init".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Submit price unauthorized".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.submit_price("HAC_USD", 1000000 as u128)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed submit".to_string(),
            },
            TestStep::Verify {
                description: "Verify unauthorized price submission is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.6",
            "Price invalid with few sources",
            "is_price_valid returns 0 with < 3 sources",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check price validity (no sources)".to_string(),
                contract_key: "OracleAggregator".to_string(),
                function: "is_price_valid".to_string(),
                params: "0x4841435f555344:bytes".to_string(),
            },
            TestStep::Verify {
                description: "is_price_valid = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.7",
            "Init twice FAILS",
            "Cannot init owner twice",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First init".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.init()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint first init".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Second init fails".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.source_count()
Oracle.init()
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed second init".to_string(),
            },
            TestStep::Verify {
                description: "Verify the contract rejects re-initialization".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.8",
            "Remove non-existent source FAILS",
            "Cannot remove source that doesn't exist",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "OracleAggregator".to_string(),
                description: "Deploy oracle".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Init and remove non-existent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: OA_GAS_MAX,
                lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                fit_body: r#"
Oracle.init()
Oracle.remove_source(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed remove".to_string(),
            },
            TestStep::Verify {
                description: "Verify removal of a missing source is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "OA.9",
            "Three sources report and median",
            "Owner registers three funded sources; each reports HAC_USD from its own tx; median of 100/300/200 is 200",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "OracleAggregator",
            &oracle_aggregator_contract(),
        )],
        steps: {
            let source_three = oracle_source_three_address();
            vec![
                TestStep::DeployContract {
                    contract_name: "OracleAggregator".to_string(),
                    description: "Deploy oracle".to_string(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "Mint deploy".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after deploy".to_string(),
                },
                TestStep::SubmitTransaction {
                    description: "Fund the third oracle source for its fees".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: 0,
                    actions: vec![ActionData::new(
                        1,
                        "HacToTrs",

                        serde_json::json!({ "to": source_three, "zhu": 1_000_000_000_000u64 }),
                    )],
                },
                TestStep::MintBlock {
                    description: "Mint source funding".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after source funding".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Init and register all three sources".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: format!(
                        r#"
Oracle.init()
Oracle.add_source(18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K)
Oracle.add_source(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)
Oracle.add_source({})
return 0
"#,
                        source_three
                    ),
                },
                TestStep::MintBlock {
                    description: "Mint source registration".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after source registration".to_string(),
                },
                TestStep::SandboxCall {
                    description: "Query source_count".to_string(),
                    contract_key: "OracleAggregator".to_string(),
                    function: "source_count".to_string(),
                    params: "".to_string(),
                },
                TestStep::Verify {
                    description: "source_count = 3".to_string(),
                    assertion: Assertion::ReturnEquals {
                        expected: "3".to_string(),
                    },
                },
                TestStep::CallContractFitsh {
                    description: "Source 1 reports HAC_USD = 100".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: r#"
Oracle.submit_price("HAC_USD", 100 as u128)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint source 1 report".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after source 1 report".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Source 2 reports HAC_USD = 300".to_string(),
                    password: "123456".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: r#"
Oracle.submit_price("HAC_USD", 300 as u128)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint source 2 report".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after source 2 report".to_string(),
                },
                TestStep::CallContractFitsh {
                    description: "Source 3 reports HAC_USD = 200".to_string(),
                    password: "oracle_source_three".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: r#"
Oracle.submit_price("HAC_USD", 200 as u128)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint source 3 report".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain after source 3 report".to_string(),
                },

                TestStep::CallContractFitsh {
                    description: "Query the aggregated median".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: r#"
var median = Oracle.get_price("HAC_USD")
assert median == (200 as u128)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint median read-back".to_string(),
                },
                TestStep::Verify {
                    description: "median of 100/300/200 = 200".to_string(),
                    assertion: Assertion::TxSuccess,
                },
                TestStep::CallContractFitsh {
                    description: "Query price validity".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: OA_GAS_MAX,
                    lib_bindings: vec![("Oracle".to_string(), "OracleAggregator".to_string())],
                    fit_body: r#"
var valid = Oracle.is_price_valid("HAC_USD")
assert valid == (1 as u32)
return 0
"#
                    .to_string(),
                },
                TestStep::MintBlock {
                    description: "Mint validity read-back".to_string(),
                },
                TestStep::Verify {
                    description: "HAC_USD is valid with 3 fresh sources".to_string(),
                    assertion: Assertion::TxSuccess,
                },
            ]
        },
    }));
}
