use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.4",
            "PermitHAC allow transfer out",
            "Test PermitHAC returns 0 allows HAC transfer out from contract",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PermitTest", &permit_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PermitTest".to_string(),
                description: "Deploy permission test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund PermitHAC contract".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "PermitTest".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_to(vault, zhu_to_hac(10 as u64))\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint HAC funding".to_string() },
            TestStep::CallContractFitsh {
                description: "Withdraw HAC through allowing PermitHAC".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "PermitTest".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_from(vault, zhu_to_hac(1 as u64))\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint permitted HAC withdrawal".to_string() },
            TestStep::Verify {
                description: "Verify the contract released exactly the permitted 1 zhu".to_string(),

                assertion: Assertion::BalanceEquals {
                    address: "{{PermitTest}}".to_string(),
                    asset: "hacash".to_string(),
                    expected: "9:240".to_string(),
                },
            },
            TestStep::Verify {
                description: "Verify PermitHAC returns 0 actually allows transfer out".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.5",
            "PermitHAC reject transfer out",
            "Test PermitHAC returns non-zero rejects HAC transfer out from contract",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("DenyPermitTest", &deny_permit_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DenyPermitTest".to_string(),
                description: "Deploy rejecting permission test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund rejecting contract with HAC".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "DenyPermitTest".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_to(vault, zhu_to_hac(1000 as u64))\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint HAC funding".to_string() },
            TestStep::CallContractFitsh {
                description: "Attempt HAC withdrawal rejected by PermitHAC".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "DenyPermitTest".to_string())],
                fit_body: "var vault = address_ptr(1)\ntransfer_hac_from(vault, zhu_to_hac(1 as u64))\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Verify PermitHAC returns non-zero rejects transfer out".to_string(),
                assertion: Assertion::TxFailure { error_contains: Some("PermitHAC return error code 1".to_string()) },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.6",
            "PermitSAT transfer out control",
            "Test PermitSAT controls SAT transfer out from contract",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "DenyPermitTest",
            &deny_permit_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "DenyPermitTest".to_string(),
                description: "Deploy rejecting permission test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund rejecting contract with SAT".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "DenyPermitTest".to_string())],
                fit_body:
                    "var vault = address_ptr(1)\ntransfer_sat_to(vault, 100 as u64)\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint SAT funding".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Attempt SAT withdrawal rejected by PermitSAT".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Vault".to_string(), "DenyPermitTest".to_string())],
                fit_body:
                    "var vault = address_ptr(1)\ntransfer_sat_from(vault, 1 as u64)\nreturn 0"
                        .to_string(),
            },
            TestStep::Verify {
                description: "Verify PermitSAT rejects transfer out".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("PermitSAT return error code 1".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.7",
            "PermitHACD conditional transfer out",
            "Test PermitHACD condition judgment allows specific address transfer out",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PermitTest", &permit_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PermitTest".to_string(),
                description: "Deploy permission test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool so the permit contract is deployed".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Fund the contract with one HACD".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: r#"var vault = {{PermitTest}}
assert size("ZSWIAV") == 6
transfer_hacd_to(vault, 0x01 ++ "ZSWIAV")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the HACD funding".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain txpool after the HACD funding".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer the HACD out to the only permitted address".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],

                fit_body: r#"var vault = {{PermitTest}}
var held = hacd_name_list(vault, "\x00\x00\x00", "\x00\x00\x01")
assert size(held) == 6
transfer_hacd_from_to(vault, 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, 0x01 ++ held)
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the permitted HACD transfer".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The contract no longer owns the diamond".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var vault = {{PermitTest}}
assert balance_fungible(vault, u64_to_fold64(3)) == 0
return 0"#
                    .to_string(),
            },
            TestStep::CallContractFitsh {
                description: "The permitted address is the one that received it".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![],
                fit_body: r#"var got = balance_fungible(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, u64_to_fold64(3))
assert got >= 1
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the post-transfer observations".to_string(),
            },
            TestStep::Verify {
                description: "Verify PermitHACD condition allows the permitted address".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.9",
            "PayableHAC payment callback",
            "Test PayableHAC callback triggered when transferring HAC to contract",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PayableTest", &payable_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PayableTest".to_string(),
                description: "Deploy payment test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer HAC into PayableHAC contract".to_string(), password: "123457".to_string(), fee: "1:248".to_string(), gas_max: 64,
                lib_bindings: vec![("Payable".to_string(), "PayableTest".to_string())],
                fit_body: "var payable = address_ptr(1)\ntransfer_hac_to(payable, zhu_to_hac(2 as u64))\nreturn 0".to_string(),
            },
            TestStep::MintBlock { description: "Mint HAC callback transfer".to_string() },
            TestStep::SandboxCall {
                description: "Read PayableHAC callback counter".to_string(), contract_key: "PayableTest".to_string(),
                function: "hac_callback_count".to_string(), params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify PayableHAC callback executed exactly once".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1".to_string() },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.10",
            "PayableSAT payment callback",
            "Test PayableSAT callback triggered when transferring SAT to contract",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("PayableTest", &payable_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "PayableTest".to_string(),
                description: "Deploy payment test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Package deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Transfer SAT into PayableSAT contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Payable".to_string(), "PayableTest".to_string())],
                fit_body:
                    "var payable = address_ptr(1)\ntransfer_sat_to(payable, 2 as u64)\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint SAT callback transfer".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read PayableSAT callback counter".to_string(),
                contract_key: "PayableTest".to_string(),
                function: "sat_callback_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify PayableSAT callback executed exactly once".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
