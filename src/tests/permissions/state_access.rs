use crate::testing::*;
use field::Address;
use sys::Account;

fn extaction_recipient() -> String {
    let acc = Account::create_by_password("extaction_depth0_recipient").expect("account");
    Address::from(*acc.address()).to_readable()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.4.1",
            "View mode storage_load",
            "Test View mode allows storage_load",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool so the storage contract is deployed".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Seed the slot the view call loads".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body:
                    "var r = Storage.set_value(\"view_load\", \"loaded-ok\")\nassert r == 0\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the seed write".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Load the seeded slot through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],

                fit_body:
                    "var v = Storage:get_value(\"view_load\")\nassert v == \"loaded-ok\"\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the CALLVIEW load".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read the same slot through the sandbox".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "get_value".to_string(),

                params: "766965775f6c6f6164:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify the stored value is the seeded one".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "loaded-ok".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify View mode read succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.4.2",
            "View mode prohibits storage_save",
            "Test View mode prohibits storage_save",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write storage through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage:set_value(\"view_write\", \"x\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify View mode write failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.4.3",
            "View mode prohibits storage_del",
            "Test View mode prohibits storage_del",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Delete storage through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage:del_value(\"view_delete\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify View mode delete failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.4.4",
            "Pure mode prohibits global_get",
            "Test Pure mode prohibits global_get",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read storage through CALLPURE".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage::get_value(\"pure_read\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify Pure mode read global failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.4.5",
            "Pure mode prohibits global_put",
            "Test Pure mode prohibits global_put",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write storage through CALLPURE".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage::set_value(\"pure_write\", \"x\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify Pure mode write global failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.3.1",
            "EXTACTION Main mode depth=0",
            "Test EXTACTION allowed in Main mode when depth=0",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool so the call contract is deployed".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Emit a HAC transfer from the depth-0 main call".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Call".to_string(), "CallTest".to_string())],

                fit_body: format!(
                    "var probe = Call.call_this_test()\nassert probe == 42\nvar to = {}\ntransfer_hac_to(to, zhu_to_hac(500000000 as u64))\nreturn 0",
                    extaction_recipient()
                ),
            },
            TestStep::MintBlock {
                description: "Mint the depth-0 EXTACTION".to_string(),
            },
            TestStep::Verify {
                description: "Verify the depth-0 EXTACTION actually paid the recipient"
                    .to_string(),
                assertion: Assertion::BalanceEquals {
                    address: extaction_recipient(),
                    asset: "hacash".to_string(),

                    expected: "5:248".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify EXTACTION allowed".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.3.2",
            "EXTACTION Main mode depth>0 prohibited",
            "Test EXTACTION prohibited in Main mode when depth>0",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "NestedBoundary",
            &nested_boundary_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NestedBoundary".to_string(),
                description: "Deploy nested boundary contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::RunComplexNestedScenario {
                description: "Attempt EXTACTION after entering a nested contract call".to_string(),
                contract_key: "NestedBoundary".to_string(),
                scenario: ComplexNestedScenario::AstNestedExtActionFail,
                fee: "24:244".to_string(),
                gas_max: 255,
            },
            TestStep::Verify {
                description: "Verify EXTACTION prohibited".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(
                        "action not supported in current call context".to_string(),
                    ),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.3.3",
            "View mode state write prohibited",
            "Test a CALLVIEW invocation cannot write contract storage",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Callee", &call_perm_callee_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Callee".to_string(),
                description: "Deploy call-permission contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Attempt state write through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Callee".to_string(), "Callee".to_string())],
                fit_body: "Callee:write_marker()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify View mode storage write is prohibited".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));
}
