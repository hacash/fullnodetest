use crate::testing::*;
use field::Address;
use sys::Account;

const SHARE_LIB: &str = "ShareThresholdCodecallLib";
const ASSET_ACCOUNT: &str = "ShareManagedAssetAccount";
const MANAGER_COUNT: usize = 21;
const TOTAL_SHARES: u64 = 100;
const FUND_ZHU: u64 = 500;
const TRANSFER_ZHU: u64 = 120;
const RECIPIENT: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

fn manager_password(idx: usize) -> String {
    format!("share_manager_{idx:02}")
}

fn manager_configs() -> Vec<(String, u64)> {
    const SHARES: [u64; MANAGER_COUNT] = [
        1, 2, 3, 4, 5, 6, 7, 2, 3, 7, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 5,
    ];
    (1..=MANAGER_COUNT)
        .map(|idx| {
            let acc = Account::create_by_password(&manager_password(idx)).unwrap();
            let addr = Address::from(*acc.address()).to_readable();
            let share = SHARES[idx - 1];
            (addr, share)
        })
        .collect()
}

fn success_call_password() -> String {
    "123457".to_string()
}

fn success_extra_signers() -> Vec<String> {
    (10..=21).map(manager_password).collect()
}

fn failure_call_password() -> String {
    "123457".to_string()
}

fn failure_extra_signers() -> Vec<String> {
    (11..=21).map(manager_password).collect()
}

fn contract_sources() -> Vec<ContractSource> {
    let managers = manager_configs();
    vec![
        make_contract_source(SHARE_LIB, &share_threshold_codecall_lib_contract()),
        make_contract_source(
            ASSET_ACCOUNT,
            &share_managed_asset_account_contract(&managers),
        ),
    ]
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::MintBlockDrain {
            description: "Pre-drain txpool before share-managed account deploy".to_string(),
        },
        TestStep::DeployContract {
            contract_name: SHARE_LIB.to_string(),
            description: "Deploy weighted-share codecall guard library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint guard library deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after guard library deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: ASSET_ACCOUNT.to_string(),
            description: "Deploy 21-manager share-managed asset account".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint asset account deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after asset account deployment".to_string(),
        },
        TestStep::SandboxCall {
            description: "Check manager count = 21".to_string(),
            contract_key: ASSET_ACCOUNT.to_string(),
            function: "manager_count".to_string(),
            params: "".to_string(),
        },
        TestStep::Verify {
            description: "Verify manager count is 21".to_string(),
            assertion: Assertion::ReturnEquals {
                expected: "21".to_string(),
            },
        },
        TestStep::SandboxCall {
            description: "Check total shares".to_string(),
            contract_key: ASSET_ACCOUNT.to_string(),
            function: "total_shares".to_string(),
            params: "".to_string(),
        },
        TestStep::Verify {
            description: "Verify total shares = 100".to_string(),
            assertion: Assertion::ReturnEquals {
                expected: TOTAL_SHARES.to_string(),
            },
        },
    ]
}

fn fund_account_steps() -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitsh {
            description: "Fund share-managed asset account with HAC".to_string(),
            password: "123457".to_string(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Vault".to_string(), ASSET_ACCOUNT.to_string())],
            fit_body: format!(
                "var vault = address_ptr(1)\ntransfer_hac_to(vault, zhu_to_hac({} as u64))\nreturn 0",
                FUND_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Mint funding transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify funding transfer succeeded".to_string(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn success_withdraw_steps() -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitshMultiSig {
            description: "Baseline multisig maincall noop".to_string(),
            password: success_call_password(),
            extra_signers: success_extra_signers(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![],
            fit_body: "return 0".to_string(),
        },
        TestStep::MintBlock {
            description: "Mint baseline multisig noop transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify baseline multisig noop succeeded".to_string(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::CallContractFitshMultiSig {
            description: "Audit weighted-share permit calculation before withdrawal".to_string(),
            password: success_call_password(),
            extra_signers: success_extra_signers(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Vault".to_string(), ASSET_ACCOUNT.to_string())],
            fit_body: format!(
                "var ok = Vault.audit_permit_hac({}, {} as u64)\nassert ok == 0\nreturn 0",
                RECIPIENT, TRANSFER_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Mint weighted-share audit transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify weighted-share audit succeeded".to_string(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::CallContractFitshMultiSig {
            description: "Withdraw HAC to the signed caller with shares > 66%".to_string(),
            password: success_call_password(),
            extra_signers: success_extra_signers(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Vault".to_string(), ASSET_ACCOUNT.to_string())],
            fit_body: format!(
                "var vault = {{{{ShareManagedAssetAccount}}}}\nvar recipient = tx_main_addr()\nvar vault_before = hac_to_zhu(buf_left_drop(12, balance_coin(vault)))\nvar recipient_before = hac_to_zhu(buf_left_drop(12, balance_coin(recipient)))\ntransfer_hac_from(vault, zhu_to_hac({} as u64))\nassert hac_to_zhu(buf_left_drop(12, balance_coin(vault))) == vault_before - ({} as u64)\nassert hac_to_zhu(buf_left_drop(12, balance_coin(recipient))) == recipient_before + ({} as u64)\nreturn 0",
                TRANSFER_ZHU, TRANSFER_ZHU, TRANSFER_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Mint weighted-share withdrawal transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify weighted-share withdrawal succeeded".to_string(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn failure_withdraw_steps() -> Vec<TestStep> {
    vec![
        TestStep::CallContractFitshMultiSig {
            description: "Audit weighted-share permit calculation below threshold".to_string(),
            password: failure_call_password(),
            extra_signers: failure_extra_signers(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Vault".to_string(), ASSET_ACCOUNT.to_string())],
            fit_body: format!(
                "var ok = Vault.audit_permit_hac({}, {} as u64)\nassert ok == 1\nreturn 0",
                RECIPIENT, TRANSFER_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Mint below-threshold audit transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify below-threshold audit succeeded".to_string(),
            assertion: Assertion::TxSuccess,
        },
        TestStep::CallContractFitshMultiSig {
            description: "Attempt withdrawal with signed shares <= 66%".to_string(),
            password: failure_call_password(),
            extra_signers: failure_extra_signers(),
            fee: "".to_string(),
            gas_max: 64,
            lib_bindings: vec![("Vault".to_string(), ASSET_ACCOUNT.to_string())],
            fit_body: format!(
                "var vault = address_ptr(1)\nvar to = {}\ntransfer_hac_from_to(vault, to, zhu_to_hac({} as u64))\nreturn 0",
                RECIPIENT, TRANSFER_ZHU
            ),
        },
        TestStep::MintBlock {
            description: "Mint insufficient-share withdrawal transaction".to_string(),
        },
        TestStep::Verify {
            description: "Verify insufficient-share withdrawal failed".to_string(),
            assertion: Assertion::TxFailure {
                error_contains: Some("PermitHAC return error code 1".to_string()),
            },
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    let mut success_steps = deploy_steps();
    success_steps.extend(fund_account_steps());
    success_steps.extend(success_withdraw_steps());
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.11",
            "Weighted-share account abstraction transfer",
            "A 21-manager asset account allows HAC transfer-out only when signed shares exceed 66%",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: contract_sources(),
        steps: success_steps,
    }));

    let mut failure_steps = deploy_steps();
    failure_steps.extend(fund_account_steps());
    failure_steps.extend(failure_withdraw_steps());
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "3.1.12",
            "Weighted-share account abstraction threshold failure",
            "A 21-manager asset account rejects HAC transfer-out when signed shares do not exceed 66%",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: contract_sources(),
        steps: failure_steps,
    }));
}
