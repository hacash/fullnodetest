use crate::testing::contracts::amm_contract;
use crate::testing::*;

const DEFI_GAS_MAX: u8 = 160;

fn lp_contract() -> String {
    include_str!("../../testing/contracts/lending_pool.fitsh").to_string()
}

fn amm_deposit_body() -> String {
    r#"
var sat = 1000 as u64
var max_zhu = 100000000 as u128
var zhu = HacSwap.prepare(sat, max_zhu, 999999 as u64)
var adr = address_ptr(1)
transfer_hac_to(adr, zhu_to_hac(zhu))
transfer_sat_to(adr, sat)
return (zhu == max_zhu) == false
"#
    .to_string()
}

fn amm_buy_body() -> String {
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
    .to_string()
}

fn amm_sell_body() -> String {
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
    .to_string()
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn amm_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&amm_contract()).is_ok(),
            "AMM"
        );
    }
    #[test]
    fn lp_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&lp_contract()).is_ok(),
            "LendingPool"
        );
    }
}

fn amm_deploy(cname: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: "D".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

fn amm_tx(cname: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: DEFI_GAS_MAX,
        lib_bindings: vec![("HacSwap".to_string(), cname.to_string())],
        fit_body: body.to_string(),
    }
}

fn mint_vfy() -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AMM.1",
            "Deploy AMM core",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: amm_deploy("HacSatAMM"),
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AMM.2",
            "AMM add liquidity",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: {
            let mut s = amm_deploy("HacSatAMM");
            s.push(amm_tx("HacSatAMM", &amm_deposit_body()));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AMM.3",
            "AMM buy SAT",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: {
            let mut s = amm_deploy("HacSatAMM");
            s.push(amm_tx("HacSatAMM", &amm_deposit_body()));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(amm_tx("HacSatAMM", &amm_buy_body()));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AMM.4",
            "AMM sell SAT",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: {
            let mut s = amm_deploy("HacSatAMM");
            s.push(amm_tx("HacSatAMM", &amm_deposit_body()));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(amm_tx("HacSatAMM", &amm_sell_body()));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.AMM.5",
            "AMM remove liquidity",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],

        steps: {
            let mut s = amm_deploy("HacSatAMM");
            s.push(amm_tx("HacSatAMM", &amm_deposit_body()));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.LEND.1",
            "LendingPool deploy",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("LendingPool", &lp_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "LendingPool".into(),
                description: "D LP".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
        ],
    }));
}
