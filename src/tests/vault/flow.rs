use crate::testing::*;

const VAULT_GAS_MAX: u8 = 128;

const DEPOSIT_ZHU: u64 = 500_000_000;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.1",
            "Vault deployment",
            "Deploy vault and verify initial total_assets, total_shares",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total_assets".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_assets".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_assets = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_shares".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_shares".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_shares = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.2",
            "Vault initial share price",
            "Initial share price should be 10000 (PRECISION)",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query share_price".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_share_price".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "share_price = 10000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.3",
            "Vault deposit",
            "Deposit 5 HAC to vault and verify shares",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 5 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![("Vault".to_string(), "Vault".to_string())],
                fit_body: format!(
                    r#"
var vault = address_ptr(1)
transfer_hac_to(vault, zhu_to_hac({} as u64))
return 0
"#,
                    DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::Verify {
                description: "Deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query total_assets after deposit".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_assets".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_assets = 500000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: DEPOSIT_ZHU.to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.4",
            "Vault query shares",
            "After deposit, query shares for depositor",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 5 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![("Vault".to_string(), "Vault".to_string())],
                fit_body: format!(
                    r#"
var vault = address_ptr(1)
transfer_hac_to(vault, zhu_to_hac({} as u64))
return 0
"#,
                    DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query shares".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_shares".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "shares = 500000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: DEPOSIT_ZHU.to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.5",
            "Vault initial fees",
            "Total fees should be 0 on fresh deploy",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total_fees".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_fees".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_fees = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.6",
            "Withdraw no shares FAILS",
            "Withdraw when no shares exist",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw without shares".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![("Vault".to_string(), "Vault".to_string())],
                fit_body: r#"
Vault.withdraw(100 as u128)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint failed withdraw".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdrawal without shares is rejected".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.7",
            "Vault initial last_harvest",
            "Last harvest should be 0 on fresh deploy",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query last_harvest".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_last_harvest".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "last_harvest = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VLT.8",
            "Vault withdrawal with fee",
            "Withdraw 2/5 of shares; fee 0.5% accrues to total_fees and the payout matches assets minus fee",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Vault", &vault_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Vault".to_string(),
                description: "Deploy vault".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Deposit 5 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![("Vault".to_string(), "Vault".to_string())],
                fit_body: format!(
                    r#"
var vault = address_ptr(1)
transfer_hac_to(vault, zhu_to_hac({} as u64))
return 0
"#,
                    DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Withdraw 200000000 shares (2 HAC at 0.5% fee)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![("Vault".to_string(), "Vault".to_string())],
                fit_body: r#"
var vault = address_ptr(1)
var sh = Vault.get_shares(tx_main_addr())
assert sh == (500000000 as u128)
var r = Vault.withdraw(200000000 as u128)
assert r == (0 as u32)
transfer_hac_from(vault, zhu_to_hac(199000000 as u64))
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint withdrawal".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after withdrawal".to_string(),
            },
            TestStep::Verify {
                description: "Withdrawal succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query remaining shares".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_shares".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "shares = 300000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_shares".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_shares".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_shares = 300000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_assets".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_assets".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_assets = 300000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_fees".to_string(),
                contract_key: "Vault".to_string(),
                function: "get_total_fees".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_fees = 1000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000000".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Vault coin balance equals assets plus retained fees".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: VAULT_GAS_MAX,
                lib_bindings: vec![],
                fit_body: r#"
var vault = {{Vault}}
var real = hac_to_zhu(buf_left_drop(12, balance_coin(vault)))
assert real == (301000000 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint balance invariant probe".to_string(),
            },
            TestStep::Verify {
                description: "Real balance invariant holds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
