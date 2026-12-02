use crate::testing::*;

const LP_CALL_GAS_MAX: u8 = 255;

fn lending_pool_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn deposit_fit_body(zhu: u64) -> String {
    format!(
        r#"
var adr = address_ptr(1)
transfer_hac_to(adr, zhu_to_hac({}))
return 0
"#,
        zhu
    )
}

fn prepare_borrow_fit_body(zhu: u64) -> String {
    format!(
        r#"
var pool = {{{{LendingPool}}}}
var borrower = tx_main_addr()
var pool_before = hac_to_zhu(buf_left_drop(12, balance_coin(pool)))
var user_before = hac_to_zhu(buf_left_drop(12, balance_coin(borrower)))
LendingPool.prepare_borrow({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
assert hac_to_zhu(buf_left_drop(12, balance_coin(pool))) == pool_before - ({} as u64)
assert hac_to_zhu(buf_left_drop(12, balance_coin(borrower))) == user_before + ({} as u64)
return 0
"#,
        zhu, zhu, zhu, zhu
    )
}

fn ledger_borrow_fit_body(zhu: u64) -> String {
    format!(
        r#"
LendingPool.prepare_borrow({} as u64)
return 0
"#,
        zhu
    )
}

fn prepare_repay_fit_body(zhu: u64) -> String {
    format!(
        r#"
var pool = {{{{LendingPool}}}}
var payer = tx_main_addr()
var pool_before = hac_to_zhu(buf_left_drop(12, balance_coin(pool)))
var user_before = hac_to_zhu(buf_left_drop(12, balance_coin(payer)))
LendingPool.prepare_repay({} as u64)
transfer_hac_to(pool, zhu_to_hac({} as u64))
assert hac_to_zhu(buf_left_drop(12, balance_coin(pool))) == pool_before + ({} as u64)
assert hac_to_zhu(buf_left_drop(12, balance_coin(payer))) == user_before - ({} as u64)
return 0
"#,
        zhu, zhu, zhu, zhu
    )
}

fn prepare_withdraw_fit_body(zhu: u64) -> String {
    format!(
        r#"
var pool = {{{{LendingPool}}}}
var user = tx_main_addr()
var pool_before = hac_to_zhu(buf_left_drop(12, balance_coin(pool)))
var user_before = hac_to_zhu(buf_left_drop(12, balance_coin(user)))
LendingPool.prepare_withdraw({} as u64)
transfer_hac_from(pool, zhu_to_hac({} as u64))
assert hac_to_zhu(buf_left_drop(12, balance_coin(pool))) == pool_before - ({} as u64)
assert hac_to_zhu(buf_left_drop(12, balance_coin(user))) == user_before + ({} as u64)
return 0
"#,
        zhu, zhu, zhu, zhu
    )
}

fn ledger_withdraw_fit_body(zhu: u64) -> String {
    format!(
        r#"
LendingPool.prepare_withdraw({} as u64)
return 0
"#,
        zhu
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.1",
            "LendingPool contract deployment",
            "Deploy LendingPool with PayableHAC/PermitHAC hooks, dynamic interest rate",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total deposited".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_deposited".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify total_deposited = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total borrowed".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_borrowed".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify total_borrowed = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_collateral".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify total_collateral = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query borrow rate".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrow_rate".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify borrow rate = 200 (2%)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query supply rate".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_supply_rate".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify supply rate = 0 (no utilization)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.2",
            "LendingPool fresh user state",
            "Query user deposit, borrowed, collateral on fresh contract",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query user deposit".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_deposit".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User deposit should be 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query user borrowed".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrowed".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User borrowed should be 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query user collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User collateral should be 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.3",
            "LendingPool fresh utilization",
            "Query utilization on fresh contract (should be 0)",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query utilization".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_utilization".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Utilization should be 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query collateral ratio for user".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral_ratio".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "Collateral ratio should be 0 (no borrow)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.4",
            "LendingPool deposit HAC",
            "Deposit 100 HAC (10000000000 zhu) to lending pool",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::Verify {
                description: "Verify deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user deposit".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_deposit".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User deposit should be 10000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total deposited".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_deposited".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total deposited should be 10000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000000000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.5",
            "LendingPool deposit collateral",
            "Deposit 1 HACD as collateral",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD AHEBIS to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "AHEBIS".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint transfer block".to_string(),
            },
            TestStep::Verify {
                description: "Verify collateral deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User collateral should be 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_collateral".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total collateral should be 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.6",
            "LendingPool borrow HAC",
            "Deposit 100 HAC, collateralize 1 HACD, borrow 5 HAC",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD VVMTBM to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "VVMTBM".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Prepare borrow 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool to ensure borrow tx is packed".to_string(),
            },
            TestStep::Verify {
                description: "Verify borrow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user borrowed".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrowed".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User borrowed should be 500000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "500000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total borrowed".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_borrowed".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total borrowed should be 500000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "500000000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.7",
            "LendingPool repay HAC",
            "Deposit, collateralize, borrow, then repay 2 HAC",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD YYVNVW to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "YYVNVW".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Borrow 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Prepare repay 2 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_repay_fit_body(200_000_000),
            },
            TestStep::MintBlock {
                description: "Mint repay block".to_string(),
            },
            TestStep::Verify {
                description: "Verify repay succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user borrowed after repay".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrowed".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User borrowed should be 300000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300000000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.8",
            "LendingPool interest rates",
            "Query borrow and supply rates after deposit and borrow",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD IZAEET to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "IZAEET".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after collateral".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Borrow 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after borrow".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query borrow rate".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrow_rate".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Borrow rate should be 290".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "290".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query supply rate".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_supply_rate".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Supply rate should be 12".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "12".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.9",
            "LendingPool full cycle",
            "Complete lending cycle: deposit, collateralize, borrow, repay, withdraw",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },

            TestStep::TransferHACD {
                description: "Transfer HACD YTYNHW to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "YTYNHW".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after HACD transfer".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after collateral".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Borrow 6 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(600_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after borrow".to_string(),
            },
            TestStep::Verify {
                description: "Verify borrow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },

            TestStep::CallContractFitsh {
                description: "Repay 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_repay_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint repay block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after repay".to_string(),
            },
            TestStep::Verify {
                description: "Verify repay succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user borrowed after repay".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_borrowed".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User borrowed should be 100000000 (6 borrowed, 5 repaid)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100000000".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Withdraw 3 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_withdraw_fit_body(300_000_000),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after withdraw".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },

            TestStep::SandboxCall {
                description: "Query user deposit".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_deposit".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User deposit should be 9700000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9700000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total deposited".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_deposited".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total deposited should be 10200000001 (10000 deposit + 5000 repay credit - 3000 withdraw + 1 zhu accrued supply interest)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10200000001".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query user collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User collateral should be 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.10",
            "LendingPool borrow exceeds collateral",
            "Try to borrow more than collateral allows (should fail)",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD YSTAUB to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "YSTAUB".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Try to borrow 10 HAC (exceeds limit)".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: ledger_borrow_fit_body(1_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::Verify {
                description: "Verify borrow failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.11",
            "LendingPool withdraw exceeds available",
            "Try to withdraw more than available liquidity (should fail)",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD MZTEME to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "MZTEME".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Borrow 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: ledger_borrow_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Try to withdraw 100 HAC (exceeds available)".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: ledger_withdraw_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw failed".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.12",
            "LendingPool state consistency",
            "Verify state consistency after multiple operations",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::TransferHACD {
                description: "Transfer HACD ANMIHA to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                contract_address: "{{LendingPool}}".to_string(),
                diamond_name: "ANMIHA".to_string(),
                amount: 1,
            },
            TestStep::MintBlock {
                description: "Mint HACD transfer block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Borrow 6 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(600_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total deposited".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_deposited".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total deposited should be 10000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10000000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total borrowed".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_borrowed".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total borrowed should be 600000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "600000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_collateral".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Total collateral should be 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query utilization".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_utilization".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Utilization should be 600 (6% in basis points)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "600".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query collateral ratio".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral_ratio".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "Collateral ratio should be 16666".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "16666".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LP.13",
            "LendingPool withdraw collateral",
            "Deposit 100 HAC, collateralize a HACD, borrow 5 HAC, repay in full, withdraw the collateral",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "LendingPool",
            &lending_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".to_string(),
                description: "Deploy LendingPool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Deposit 100 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: deposit_fit_body(10_000_000_000),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Collateralize one HACD".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: r#"
var pool = {{LendingPool}}
var names = hacd_name_list(tx_main_addr(), 0x000000, 0x000001)
assert size(names) == (6 as u64)
transfer_hacd_to(pool, 0x01 ++ names)
assert LendingPool.get_collateral(tx_main_addr()) == (1 as u64)
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint collateral block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after collateral".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Borrow 5 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_borrow_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint borrow block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after borrow".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Repay 5 HAC in full".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: prepare_repay_fit_body(500_000_000),
            },
            TestStep::MintBlock {
                description: "Mint repay block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after repay".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Withdraw the collateral diamond".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: LP_CALL_GAS_MAX,
                lib_bindings: vec![("LendingPool".into(), "LendingPool".into())],
                fit_body: r#"
var pool = {{LendingPool}}
var r = LendingPool.prepare_withdraw_collateral(1 as u32)
assert r == (0 as u32)
var names = hacd_name_list(pool, 0x000000, 0x000001)
assert size(names) == (6 as u64)
transfer_hacd_from(pool, 0x01 ++ names)
assert hacd_owner_addrs(0x01 ++ names) == tx_main_addr()
assert LendingPool.get_collateral(tx_main_addr()) == (0 as u64)
assert LendingPool.get_total_collateral() == (0 as u64)
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint collateral withdrawal block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after collateral withdrawal".to_string(),
            },
            TestStep::Verify {
                description: "Collateral withdrawal succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query user collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_collateral".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "User collateral fully released".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total collateral".to_string(),
                contract_key: "LendingPool".to_string(),
                function: "get_total_collateral".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Pool holds no collateral".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
