use crate::testing::*;

const AMM_CALL_GAS_MAX: u8 = 160;

fn first_deposit_fit_body() -> String {
    r#"
var sat = 1000 as u64
var max_zhu = 100000000 as u128
var zhu = HacSwap.prepare(sat, max_zhu, 999999 as u64)
var adr = address_ptr(1)
transfer_hac_to(adr, zhu_to_hac(zhu))
transfer_sat_to(adr, sat)
return 0
"#
    .into()
}

fn buy_fit_body() -> String {
    r#"
var sat = 100 as u64
var max_zhu = 100000000 as u64
var zhu = HacSwap.buy(sat, max_zhu, 999999 as u64)
assert zhu == (11077777 as u64)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(zhu))
transfer_sat_from(pool, sat)
return 0
"#
    .into()
}

fn sell_fit_body() -> String {
    r#"
var sat = 50 as u64
var min_zhu = 1000 as u64
var zhu = HacSwap.sell(sat, min_zhu, 999999 as u64)
assert zhu == (4747619 as u64)
var pool = address_ptr(1)
transfer_sat_to(pool, sat)
transfer_hac_from(pool, zhu_to_hac(zhu))
return 0
"#
    .into()
}

fn withdraw_fit_body(shares: u64) -> String {
    format!(
        r#"
var shares = {} as u128
var adr = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
var coins = HacSwap.withdraw(adr, shares)
assert length(coins) == (2 as u64)
var sat = coins[0] as u64
var zhu = coins[1] as u64
var pool = address_ptr(1)
transfer_sat_from(pool, sat)
transfer_hac_from(pool, zhu_to_hac(zhu))
return 0
"#,
        shares
    )
}

fn rent_extend_fit_body(amount: u64) -> String {
    format!(
        r#"
var adr = 18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K
var amt = {} as u64
var ret = HacSwap.rent_extend(adr, amt)
assert ret == (0 as u32)
var mine = HacSwap.shares(adr) as u64
assert mine == (100000000 as u64)
return 0
"#,
        amount
    )
}

fn rent_pool_fit_body(amount: u64) -> String {
    format!(
        r#"
var amt = {} as u64
var ret = HacSwap.rent_pool(amt)
assert ret == (0 as u32)
var tot = HacSwap.total()
assert (tot[0] as u64) == (100000000 as u64)
return 0
"#,
        amount
    )
}

fn first_deposit_readback_fit_body() -> String {
    r#"
var tot = HacSwap.total()
assert (tot[0] as u64) == (100000000 as u64)
assert (tot[1] as u64) == (1000 as u64)
assert (tot[2] as u64) == (100000000 as u64)
var mine = HacSwap.shares(tx_main_addr()) as u64
assert mine == (100000000 as u64)
return 0
"#
    .into()
}

fn second_deposit_fit_body() -> String {
    r#"
var sat = 1000 as u64
var max_zhu = 100000000 as u128
var zhu = HacSwap.prepare(sat, max_zhu, 999999 as u64)
assert zhu == (100000000 as u128)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(zhu))
transfer_sat_to(pool, sat)
return 0
"#
    .into()
}

fn second_deposit_readback_fit_body() -> String {
    r#"
var tot = HacSwap.total()
assert (tot[0] as u64) == (200000000 as u64)
assert (tot[1] as u64) == (2000 as u64)
assert (tot[2] as u64) == (200000000 as u64)
var mine = HacSwap.shares(tx_main_addr()) as u64
assert mine == (200000000 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.2",
            "AMM first deposit",
            "First liquidity deposit: prepare -> transfer_sat_to -> transfer_hac_to",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit: 1000 sat + 1 HAC".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back pool reserves and the depositor's LP shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_readback_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint read-back block".to_string(),
            },
            TestStep::Verify {
                description: "Verify deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.3",
            "AMM buy SAT",
            "Buy 100 sat with HAC, 0.3% fee",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Buy 100 sat".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: buy_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint buy block".to_string(),
            },
            TestStep::Verify {
                description: "Verify buy succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.4",
            "AMM sell SAT",
            "Sell 50 sat for HAC, 0.3% fee",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Sell 50 sat".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: sell_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint sell block".to_string(),
            },
            TestStep::Verify {
                description: "Verify sell succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.5",
            "AMM withdraw liquidity",
            "Withdraw half of LP shares",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit 1000 sat + 1 HAC (100000000 zhu shares)".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw 50000000 shares (half)".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: withdraw_fit_body(50_000_000),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back the halved reserves and shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: r#"
var tot = HacSwap.total()
assert (tot[0] as u64) == (50000000 as u64)
assert (tot[1] as u64) == (500 as u64)
assert (tot[2] as u64) == (50000000 as u64)
var mine = HacSwap.shares(tx_main_addr()) as u64
assert mine == (50000000 as u64)
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint withdraw read-back block".to_string(),
            },
            TestStep::Verify {
                description: "Verify withdraw succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.6",
            "AMM rent_extend",
            "Extend user shares storage rent",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Rent extend user shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: rent_extend_fit_body(100),
            },
            TestStep::MintBlock {
                description: "Mint rent block".to_string(),
            },
            TestStep::Verify {
                description: "Verify rent_extend succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.7",
            "AMM rent_pool",
            "Extend pool total_shares storage rent",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Rent pool total_shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: rent_pool_fit_body(100),
            },
            TestStep::MintBlock {
                description: "Mint rent block".to_string(),
            },
            TestStep::Verify {
                description: "Verify rent_pool succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.8",
            "AMM second deposit",
            "Add liquidity when pool already has reserves",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint first deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Second deposit: add 1000 sat + 1 HAC at the existing ratio"
                    .to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: second_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint second deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back doubled reserves and shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: second_deposit_readback_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint second read-back block".to_string(),
            },
            TestStep::Verify {
                description: "Verify second deposit succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.9",
            "AMM full cycle",
            "Deposit, buy, sell, partial withdraw in one test",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy AMM".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "First deposit".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: first_deposit_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint deposit block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Buy 50 sat: exact quote, pay HAC, receive SAT".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],

                fit_body: r#"
var sat = 50 as u64
var max_zhu = 50000000 as u64
var zhu = HacSwap.buy(sat, max_zhu, 999999 as u64)
assert zhu == (5247368 as u64)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(zhu))
transfer_sat_from(pool, sat)
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint buy block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Sell 25 sat: exact quote on post-buy reserves, pay SAT, receive HAC"
                    .to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],

                fit_body: r#"
var sat = 25 as u64
var min_zhu = 100 as u64
var zhu = HacSwap.sell(sat, min_zhu, 999999 as u64)
assert zhu == (2690554 as u64)
var pool = address_ptr(1)
transfer_sat_to(pool, sat)
transfer_hac_from(pool, zhu_to_hac(zhu))
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint sell block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Withdraw 25000000 shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: withdraw_fit_body(25_000_000),
            },
            TestStep::MintBlock {
                description: "Mint withdraw block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Read back post-withdrawal reserves and shares".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: AMM_CALL_GAS_MAX,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: r#"
var tot = HacSwap.total()
assert (tot[0] as u64) == (75000000 as u64)
assert (tot[1] as u64) == (732 as u64)
assert (tot[2] as u64) == (76917611 as u64)
var mine = HacSwap.shares(tx_main_addr()) as u64
assert mine == (75000000 as u64)
return 0
"#
                .into(),
            },
            TestStep::MintBlock {
                description: "Mint withdraw read-back block".to_string(),
            },
            TestStep::Verify {
                description: "Verify full cycle succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
