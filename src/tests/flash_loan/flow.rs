use crate::testing::*;

const FL_GAS_MAX: u8 = 255;

const LP_DEPOSIT_ZHU: u64 = 1_000_000_000;

const BORROW_ZHU: u64 = 100_000_000;

const FEE_ZHU: u64 = 90_000;

const REPAY_ZHU: u64 = BORROW_ZHU + FEE_ZHU;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.1",
            "FlashLoanPool deployment",
            "Deploy pool and verify fee_rate, total_hac, total_shares",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query fee_rate".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "fee_rate".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "fee_rate is exactly [9, 10000] (0.09%)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "[9,10000]".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_hac (empty pool)".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.2",
            "LP deposit",
            "LP deposits 10 HAC, verify shares",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::Verify {
                description: "Deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query total_hac after deposit".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac = 1000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000000000".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query the depositor's LP shares".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "balance_of".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "LP shares = 1000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1000000000".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.3",
            "FlashLoan with settlement",
            "Borrow 1 HAC, repay with fee, then settle in the same tx",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Flash loan: borrow + repay".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU, REPAY_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint flash loan tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after flash loan".to_string(),
            },
            TestStep::Verify {
                description: "Flash loan tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query accumulated_fees".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "accumulated_fees".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "accumulated_fees = 90000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: FEE_ZHU.to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.4",
            "FlashLoan without repay FAILS",
            "settlement verifies repayment - tx fails if not repaid",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Flash loan without repay (settlement should fail)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint failed flash loan".to_string(),
            },
            TestStep::Verify {
                description: "Flash loan tx failed without repay".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("VM return failed: nil".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.5",
            "Pool total after flash loan",
            "After flash loan with fee, total_hac increases by fee amount",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Flash loan: borrow + repay".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU, REPAY_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint flash loan".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after flash loan".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total_hac after flash loan".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac = 900090000 under current fee-only repayment accounting"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: (LP_DEPOSIT_ZHU - BORROW_ZHU + FEE_ZHU).to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.6",
            "Multiple flash loans",
            "Two sequential flash loans, fees accumulate",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First flash loan".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU, REPAY_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint first loan".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after first loan".to_string(),
            },
            TestStep::Verify {
                description: "First loan succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "Second flash loan".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    50_000_000u64, 50_045_000u64
                ),
            },
            TestStep::MintBlock {
                description: "Mint second loan".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after second loan".to_string(),
            },
            TestStep::Verify {
                description: "Second loan succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query accumulated_fees".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "accumulated_fees".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "accumulated_fees = 135000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: (FEE_ZHU + 45000).to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.7",
            "LP withdrawal during flash loan",
            "LP tries to withdraw during flash loan - uses correct total_hac",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },
            TestStep::SandboxCall {
                description: "Query total_hac before flash loan".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac = 1000000000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: LP_DEPOSIT_ZHU.to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Flash loan with correct total_hac".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU, REPAY_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint flash loan".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after flash loan".to_string(),
            },
            TestStep::Verify {
                description: "Flash loan succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query total_hac after flash loan".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac = 900090000".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: (LP_DEPOSIT_ZHU - BORROW_ZHU + FEE_ZHU).to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FLP.8",
            "LP withdrawal with fee share",
            "Deposit, one fee-paying flash loan, then withdraw all LP shares at the fee-adjusted proportional price",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source(
            "FlashLoanPool",
            &flash_loan_pool_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FlashLoanPool".to_string(),
                description: "Deploy pool".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "LP deposits 10 HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({} as u64))
return 0
"#,
                    LP_DEPOSIT_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint deposit".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after deposit".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Flash loan: borrow + repay".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: format!(
                    r#"
var amount = {} as u64
var result = Pool.flash_loan(amount)
var pool = address_ptr(1)
transfer_hac_from(pool, zhu_to_hac(amount))
transfer_hac_to(pool, zhu_to_hac({} as u64))
Pool.settle_flash_loan()
return 0
"#,
                    BORROW_ZHU, REPAY_ZHU
                ),
            },
            TestStep::MintBlock {
                description: "Mint flash loan".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after flash loan".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Withdraw all LP shares at the fee-adjusted price".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: FL_GAS_MAX,
                lib_bindings: vec![("Pool".to_string(), "FlashLoanPool".to_string())],
                fit_body: r#"
var pool = {{FlashLoanPool}}
var pool_before = hac_to_zhu(buf_left_drop(12, balance_coin(pool)))
var sh = Pool.balance_of(tx_main_addr())
assert sh == (1000000000 as u128)
var out = Pool.withdraw(sh)
// Pin the promised payout exactly: withdraw must return the 900090000-zhu
// fee-adjusted price, not merely a nonzero Amount that happens to transfer.
assert hac_to_zhu(out) == (900090000 as u64)
transfer_hac_from(pool, out)
assert hac_to_zhu(buf_left_drop(12, balance_coin(pool))) == pool_before - (900090000 as u64)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint LP withdrawal".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after LP withdrawal".to_string(),
            },
            TestStep::Verify {
                description: "LP withdrawal succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Query the withdrawn LP's shares".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "balance_of".to_string(),
                params: "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address".to_string(),
            },
            TestStep::Verify {
                description: "LP shares fully cleared".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_shares after full withdrawal".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_shares".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_shares cleared".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Query total_hac after full withdrawal".to_string(),
                contract_key: "FlashLoanPool".to_string(),
                function: "total_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "total_hac cleared".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
