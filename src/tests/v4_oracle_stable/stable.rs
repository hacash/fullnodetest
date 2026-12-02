use crate::testing::*;

use super::{
    OWNER_PASSWORD, SOURCE_B_PASSWORD, SOURCE_C_PASSWORD, SOURCE_FUND_ZHU, TX_FEE, act_asset_to,
    act_hac_to, addr, drain, mint,
};

const ORACLE_KEY: &str = "OracleAggregator";
const STABLE_POOL_KEY: &str = "StableUSD1001_1012Pair";
const STABLE_PAIR: &str = "USD1001_1012";
const STABLE_GAS: u8 = 180;
const STABLE_FEE: &str = "20000:241";
const ASSET_A: u64 = 1001;
const ASSET_B: u64 = 1012;
const LP_PASSWORD: &str = "v4_stable_lp";
const TRADER_PASSWORD: &str = "v4_stable_large_trader";
const ARB_PASSWORD: &str = "v4_stable_arbitrageur";

fn stable_oracle_contracts() -> Vec<ContractSource> {
    vec![
        make_contract_source("StableAssetMathLib", &stable_asset_math_lib_contract()),
        make_contract_source("RentGuardLib", &rent_guard_lib_contract()),
        make_contract_source("StableAssetPoolCore", &stable_asset_pool_core_contract()),
        make_contract_source("StableAssetRentMixin", &stable_asset_rent_mixin_contract()),
        make_contract_source(
            "StableAssetPairTemplate",
            &stable_asset_pair_template_contract(),
        ),
        make_contract_source(STABLE_POOL_KEY, &stable_usd_1001_1012_pair_contract()),
        make_contract_source(
            "StableUSD1001_1020Pair",
            &stable_usd_1001_1020_pair_contract(),
        ),
        make_contract_source(ORACLE_KEY, &oracle_aggregator_contract()),
    ]
}

fn deploy_stable_oracle_steps() -> Vec<TestStep> {
    vec![
        drain("Pre-drain txpool before V4 stable/oracle deploy graph"),
        TestStep::DeployContract {
            contract_name: "StableAssetMathLib".to_string(),
            description: "Deploy stable math library".to_string(),
            gas_max: None,
        },
        mint("Mint StableAssetMathLib deployment"),
        drain("Drain after StableAssetMathLib deployment"),
        TestStep::DeployContract {
            contract_name: "RentGuardLib".to_string(),
            description: "Deploy rent guard library".to_string(),
            gas_max: None,
        },
        mint("Mint RentGuardLib deployment"),
        drain("Drain after RentGuardLib deployment"),
        TestStep::DeployContract {
            contract_name: "StableAssetPoolCore".to_string(),
            description: "Deploy stable pool core".to_string(),
            gas_max: None,
        },
        mint("Mint StableAssetPoolCore deployment"),
        drain("Drain after StableAssetPoolCore deployment"),
        TestStep::DeployContract {
            contract_name: "StableAssetRentMixin".to_string(),
            description: "Deploy stable rent mixin".to_string(),
            gas_max: None,
        },
        mint("Mint StableAssetRentMixin deployment"),
        drain("Drain after StableAssetRentMixin deployment"),
        TestStep::DeployContract {
            contract_name: "StableAssetPairTemplate".to_string(),
            description: "Deploy stable pair template".to_string(),
            gas_max: None,
        },
        mint("Mint StableAssetPairTemplate deployment"),
        drain("Drain after StableAssetPairTemplate deployment"),
        TestStep::DeployContract {
            contract_name: STABLE_POOL_KEY.to_string(),
            description: "Deploy concrete USD1001/USD1012 stable pool".to_string(),
            gas_max: None,
        },
        mint("Mint StableUSD1001_1012Pair deployment"),
        drain("Drain after StableUSD1001_1012Pair deployment"),
        TestStep::DeployContract {
            contract_name: "StableUSD1001_1020Pair".to_string(),
            description: "Deploy secondary concrete stable pool".to_string(),
            gas_max: None,
        },
        mint("Mint StableUSD1001_1020Pair deployment"),
        drain("Drain after StableUSD1001_1020Pair deployment"),
        TestStep::DeployContract {
            contract_name: ORACLE_KEY.to_string(),
            description: "Deploy oracle for stable depeg flow".to_string(),
            gas_max: None,
        },
        mint("Mint stable-flow oracle deployment"),
        drain("Drain after stable-flow oracle deployment"),
    ]
}

fn fund_stable_roles_steps() -> Vec<TestStep> {
    let lp = addr(LP_PASSWORD);
    let trader = addr(TRADER_PASSWORD);
    let arb = addr(ARB_PASSWORD);
    let source_b = addr(SOURCE_B_PASSWORD);
    let source_c = addr(SOURCE_C_PASSWORD);

    vec![
        TestStep::SubmitTransaction {
            description: "Fund V4 stable LP/trader/arbitrageur and oracle sources".to_string(),
            password: OWNER_PASSWORD.to_string(),
            fee: TX_FEE.to_string(),
            gas_max: 0,
            actions: vec![
                act_hac_to(&lp, SOURCE_FUND_ZHU),
                act_hac_to(&trader, SOURCE_FUND_ZHU),
                act_hac_to(&arb, SOURCE_FUND_ZHU),
                act_hac_to(&source_b, SOURCE_FUND_ZHU),
                act_hac_to(&source_c, SOURCE_FUND_ZHU),
                act_asset_to(&lp, ASSET_A, 150_000_000),
                act_asset_to(&lp, ASSET_B, 150_000_000),
                act_asset_to(&trader, ASSET_A, 20_000_000),
                act_asset_to(&trader, ASSET_B, 20_000_000),
                act_asset_to(&arb, ASSET_A, 20_000_000),
                act_asset_to(&arb, ASSET_B, 20_000_000),
            ],
        },
        mint("Mint V4 stable actor funding tx"),
        drain("Drain after V4 stable actor funding"),
    ]
}

fn oracle_call(password: &str, description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: TX_FEE.to_string(),
        gas_max: STABLE_GAS,
        lib_bindings: vec![("Oracle".to_string(), ORACLE_KEY.to_string())],
        fit_body,
    }
}

fn stable_call(password: &str, description: &str, fit_body: String) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: STABLE_FEE.to_string(),
        gas_max: STABLE_GAS,
        lib_bindings: vec![("Pool".to_string(), STABLE_POOL_KEY.to_string())],
        fit_body,
    }
}

fn push_call_and_mint(steps: &mut Vec<TestStep>, step: TestStep, description: &str) {
    steps.push(step);
    steps.push(mint(&format!("Mint {description}")));
    steps.push(drain(&format!("Drain after {description}")));
}

fn init_oracle_sources_steps() -> Vec<TestStep> {
    let source_b = addr(SOURCE_B_PASSWORD);
    let source_c = addr(SOURCE_C_PASSWORD);
    vec![
        oracle_call(
            OWNER_PASSWORD,
            "Initialize stable-flow oracle with three sources",
            format!(
                r#"
Oracle.init()
Oracle.add_source(tx_main_addr())
Oracle.add_source({})
Oracle.add_source({})
return 0
"#,
                source_b, source_c
            ),
        ),
        mint("Mint stable-flow oracle source initialization"),
        drain("Drain after stable-flow oracle source initialization"),
    ]
}

fn submit_oracle_prices_steps(pair: &str, prices: [u128; 3], description: &str) -> Vec<TestStep> {
    vec![
        oracle_call(
            OWNER_PASSWORD,
            &format!("{description}: owner oracle price"),
            format!(
                r#"
Oracle.submit_price("{}", {} as u128)
return 0
"#,
                pair, prices[0]
            ),
        ),
        oracle_call(
            SOURCE_B_PASSWORD,
            &format!("{description}: source B oracle price"),
            format!(
                r#"
Oracle.submit_price("{}", {} as u128)
return 0
"#,
                pair, prices[1]
            ),
        ),
        oracle_call(
            SOURCE_C_PASSWORD,
            &format!("{description}: source C oracle price"),
            format!(
                r#"
Oracle.submit_price("{}", {} as u128)
return 0
"#,
                pair, prices[2]
            ),
        ),
        mint(&format!("Mint {description} oracle price reports")),
        drain(&format!("Drain after {description} oracle price reports")),
    ]
}

fn assert_oracle_median_step(pair: &str, median: u128, description: &str) -> TestStep {
    oracle_call(
        OWNER_PASSWORD,
        description,
        format!(
            r#"
var price = Oracle.get_price_scalar3("{}")
assert price == ({} as u128)
assert Oracle.is_price_valid("{}") == (1 as u32)
return 0
"#,
            pair, median, pair
        ),
    )
}

fn add_liquidity_body() -> String {
    r#"
var iid = Pool.open_intent("v4_stable_add")
intent_use(iid)
var a_in = 100000000 as u64
var max_b = 101000000 as u64
var need_b = Pool.prepare_add_liquidity(a_in, max_b, 999999 as u64)
assert need_b >= (99000000 as u64) && need_b <= (101000000 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_a(a_in))
transfer_asset_to(pool, Pool.pack_asset_b(need_b))
intent_pop()

var st = Pool.pair_status()
assert (st[2] as u64) == a_in
assert (st[3] as u64) == need_b
assert (st[4] as u64) > (0 as u64)
assert (st[5] as u64) >= (st[6] as u64)
assert (st[5] as u64) <= (st[7] as u64)
return 0
"#
    .to_string()
}

fn depeg_swap_body() -> String {
    r#"
var iid = Pool.open_intent("v4_stable_depeg_ab")
intent_use(iid)
var a_in = 500000 as u64
var out_b = Pool.quote_swap_a_to_b(a_in, 1 as u64, 999999 as u64)
assert out_b > (0 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_a(a_in))
transfer_asset_from(pool, Pool.pack_asset_b(out_b))
intent_pop()

var st = Pool.pair_status()
var reserve_a = st[2] as u64
var reserve_b = st[3] as u64
var price = st[5] as u64
assert reserve_a > (0 as u64) && reserve_b > (0 as u64)
assert price >= (9900 as u64) && price < (10000 as u64)
return 0
"#
    .to_string()
}

fn lp_withdraw_during_depeg_body() -> String {
    r#"
var lp_before = Pool.lp_of(tx_main_addr())
assert lp_before > (0 as u64)
var remove_lp = lp_before / 4
assert remove_lp > (0 as u64)

var iid = Pool.open_intent("v4_stable_depeg_lp_withdraw")
intent_use(iid)
var res = Pool.remove_liquidity(remove_lp, 1 as u64, 1 as u64, 999999 as u64)
var out_a = res[0] as u64
var out_b = res[1] as u64
assert out_a > (0 as u64) && out_b > (0 as u64)
var pool = address_ptr(1)
transfer_asset_from(pool, Pool.pack_asset_a(out_a))
transfer_asset_from(pool, Pool.pack_asset_b(out_b))
intent_pop()

var lp_after = Pool.lp_of(tx_main_addr())
var st = Pool.pair_status()
assert lp_after < lp_before
assert lp_after > (0 as u64)
assert (st[2] as u64) > (0 as u64)
assert (st[3] as u64) > (0 as u64)
assert (st[5] as u64) >= (st[6] as u64)
assert (st[5] as u64) <= (st[7] as u64)
return 0
"#
    .to_string()
}

fn repeg_swap_body() -> String {
    r#"
var iid = Pool.open_intent("v4_stable_repeg_ba")
intent_use(iid)
var b_in = 375000 as u64
var out_a = Pool.quote_swap_b_to_a(b_in, 1 as u64, 999999 as u64)
assert out_a > (0 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_b(b_in))
transfer_asset_from(pool, Pool.pack_asset_a(out_a))
intent_pop()

var st = Pool.pair_status()
var price = st[5] as u64
assert price >= (9980 as u64) && price <= (10020 as u64)
assert price >= (st[6] as u64)
assert price <= (st[7] as u64)
return 0
"#
    .to_string()
}

fn withdraw_all_body() -> String {
    r#"
var lp = Pool.lp_of(tx_main_addr())
assert lp > (0 as u64)
var iid = Pool.open_intent("v4_stable_withdraw_all")
intent_use(iid)
var res = Pool.remove_liquidity(lp, 1 as u64, 1 as u64, 999999 as u64)
var out_a = res[0] as u64
var out_b = res[1] as u64
assert out_a > (0 as u64) && out_b > (0 as u64)
var pool = address_ptr(1)
transfer_asset_from(pool, Pool.pack_asset_a(out_a))
transfer_asset_from(pool, Pool.pack_asset_b(out_b))
intent_pop()

var st = Pool.pair_status()
assert (st[2] as u64) == (0 as u64)
assert (st[3] as u64) == (0 as u64)
assert (st[4] as u64) == (0 as u64)
assert Pool.lp_of(tx_main_addr()) == (0 as u64)
return 0
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "V4.FLOW.STABLE.DEPEG.REPEG",
            "Stable pool depeg/repeg state machine",
            "LP initializes a stable pool, a trader pushes price to the lower band, oracle sources report depeg, LP withdraws safely, arbitrage restores peg, oracle reports repeg, and LP withdraws all.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: stable_oracle_contracts(),
        steps: {
            let mut steps = deploy_stable_oracle_steps();
            steps.extend(fund_stable_roles_steps());
            steps.extend(init_oracle_sources_steps());

            push_call_and_mint(
                &mut steps,
                stable_call(LP_PASSWORD, "Add initial stable liquidity near 1:1", add_liquidity_body()),
                "initial stable liquidity add",
            );

            push_call_and_mint(
                &mut steps,
                stable_call(
                    TRADER_PASSWORD,
                    "Large trader pushes stable pool toward lower band",
                    depeg_swap_body(),
                ),
                "stable depeg swap",
            );

            steps.extend(submit_oracle_prices_steps(
                STABLE_PAIR,
                [9_900, 9_901, 9_902],
                "stable depeg",
            ));
            push_call_and_mint(
                &mut steps,
                assert_oracle_median_step(
                    STABLE_PAIR,
                    9_901,
                    "Assert oracle median reflects stable depeg price",
                ),
                "stable depeg oracle median assertion",
            );

            push_call_and_mint(
                &mut steps,
                stable_call(
                    LP_PASSWORD,
                    "LP withdraws partial liquidity while pool is depegged",
                    lp_withdraw_during_depeg_body(),
                ),
                "LP partial withdraw during depeg",
            );

            push_call_and_mint(
                &mut steps,
                stable_call(
                    ARB_PASSWORD,
                    "Arbitrageur trades opposite direction to restore peg",
                    repeg_swap_body(),
                ),
                "stable repeg arbitrage swap",
            );

            steps.extend(submit_oracle_prices_steps(
                STABLE_PAIR,
                [9_999, 10_000, 10_001],
                "stable repeg",
            ));
            push_call_and_mint(
                &mut steps,
                assert_oracle_median_step(
                    STABLE_PAIR,
                    10_000,
                    "Assert oracle median reflects stable repeg price",
                ),
                "stable repeg oracle median assertion",
            );

            push_call_and_mint(
                &mut steps,
                stable_call(
                    LP_PASSWORD,
                    "LP withdraws all remaining liquidity after repeg",
                    withdraw_all_body(),
                ),
                "LP full withdraw after repeg",
            );

            steps.push(TestStep::Verify {
                description: "Verify V4 stable depeg/repeg flow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));
}
