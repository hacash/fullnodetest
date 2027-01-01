use crate::testing::*;

fn main_mode_probe_contract() -> String {
    r#"
use pragma 0.1.0

contract MainModeProbe {
    function external ircode call_entry() -> u64 { return 11 }
    function external ircode view_entry() -> u64 { return 22 }
    function external ircode pure_entry() -> u64 { return 33 }

    function sentinel_helper() -> u64 { return 44 }

    function code_entry() -> u64 {
        var v = self.sentinel_helper()
        assert v == 44
        return 0
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.1",
            "Main mode basic call",
            "Test Main mode allows CALL/CALLVIEW/CALLPURE/CALLCODE",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "MainModeProbe",
            &main_mode_probe_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "MainModeProbe".to_string(),
                description: "Deploy main-mode probe contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool so the probe is deployed".to_string(),
            },
            TestStep::CallContractFitsh {
                description:
                    "Drive CALL, CALLVIEW, CALLPURE and CALLCODE from the main call".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Probe".to_string(), "MainModeProbe".to_string())],

                fit_body: "var a = Probe.call_entry()\nassert a == 11\nvar b = Probe:view_entry()\nassert b == 22\nvar c = Probe::pure_entry()\nassert c == 33\ncodecall Probe.code_entry\nend"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the main-mode call transaction".to_string(),
            },
            TestStep::Verify {
                description: "Verify all four Main mode call kinds returned their sentinel"
                    .to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.2",
            "Main mode write state",
            "Test Main mode allows storage_save to write state",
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
                description: "Write a storage slot from the main call".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body:
                    "var r = Storage.set_value(\"main_write\", \"main-ok\")\nassert r == 0\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the storage write".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read the slot back in a second main call".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],

                fit_body: "var v = Storage.get_value(\"main_write\")\nassert v == \"main-ok\"\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the storage read-back".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read the committed slot through the sandbox".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "get_value".to_string(),

                params: "6d61696e5f7772697465:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify the written value is what the contract stores".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "main-ok".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify write state succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.3",
            "Main mode read state",
            "Test Main mode allows storage_load to read state",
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
                description: "Seed the slot the read case loads".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body:
                    "var r = Storage.set_value(\"main_read\", \"read-ok\")\nassert r == 0\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the seed write".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Load the seeded slot from the main call".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],

                fit_body:
                    "var v = Storage.get_value(\"main_read\")\nassert v == \"read-ok\"\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the storage load".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read the same slot through the sandbox".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "get_value".to_string(),

                params: "6d61696e5f72656164:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify the slot holds the seeded value".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "read-ok".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify read state succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.6",
            "View mode prohibit write state",
            "Test View mode prohibits storage_save to write state",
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
                description: "Attempt storage write through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage:set_value(\"view_write\", \"x\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify View mode write state failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.7",
            "View mode allow read state",
            "Test View mode allows storage_load to read state",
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
                description: "Seed the slot the view call reads".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body:
                    "var r = Storage.set_value(\"view_read\", \"read-ok\")\nassert r == 0\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the seed write".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read the seeded slot through CALLVIEW".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],

                fit_body:
                    "var v = Storage:get_value(\"view_read\")\nassert v == \"read-ok\"\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the CALLVIEW read".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read the same slot through the sandbox".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "get_value".to_string(),

                params: "766965775f72656164:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify the view read observed the seeded value".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "read-ok".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify View mode read state succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.1.8",
            "Pure mode prohibit read state",
            "Test Pure mode prohibits storage_load to read state",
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
                description: "Attempt storage read through CALLPURE".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Storage".to_string(), "StorageTest".to_string())],
                fit_body: "Storage::get_value(\"pure_read\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify Pure mode read state failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("InstDisabled(222)".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "2.4.3",
            "Call depth exceeded",
            "Test call depth exceeding 32 should fail",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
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
            TestStep::CallContractFitsh {
                description: "Call recursive function beyond VM call-depth limit".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                lib_bindings: vec![("Call".to_string(), "CallTest".to_string())],
                fit_body: "Call.recurse(33 as u64)\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify depth exceeded failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfCallDepth".to_string()),
                },
            },
        ],
    }));
}
