use crate::testing::*;

const GAS: u8 = 220;
const FEE: &str = "3000:241";
const MAIN_PWD: &str = "123457";
const USER_PWD: &str = "123456";
const LP_A_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const LP_B_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const DEADLINE: u64 = 999_999;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(multiuser_lp_case()));
    registry.register(Box::new(route_hac_sat_asset_case()));
    registry.register(Box::new(route_fail_midway_case()));
    registry.register(Box::new(sandwich_slippage_case()));
}

fn metadata(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Contract,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
}

fn hac_sat_contracts(name: &str) -> Vec<ContractSource> {
    vec![make_contract_source(name, &amm_contract())]
}

fn asset_hac_contracts() -> Vec<ContractSource> {
    vec![
        make_contract_source("AssetCodecLib", &asset_codec_lib_contract()),
        make_contract_source("AmmMathLib", &amm_math_lib_contract()),
        make_contract_source("RentGuardLib", &rent_guard_lib_contract()),
        make_contract_source("AssetHacPoolCore", &asset_hac_pool_core_contract()),
        make_contract_source("AssetHacRentMixin", &asset_hac_rent_mixin_contract()),
        make_contract_source("Asset1001HacPair", &asset_1001_hac_pair_contract()),
    ]
}

fn deploy_hac_sat(name: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: name.to_string(),
            description: format!("Deploy {name} HAC/SAT AMM"),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: format!("Mint {name} deployment"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {name} deployment"),
        },
    ]
}

fn deploy_asset_hac_graph() -> Vec<TestStep> {
    let names = [
        ("AssetCodecLib", "asset codec library"),
        ("AmmMathLib", "AMM math library"),
        ("RentGuardLib", "rent guard library"),
        ("AssetHacPoolCore", "Asset/HAC pool core"),
        ("AssetHacRentMixin", "Asset/HAC rent mixin"),
        ("Asset1001HacPair", "concrete Asset#1012/HAC pair"),
    ];
    let mut steps = vec![TestStep::MintBlockDrain {
        description: "Pre-drain txpool before Asset/HAC deploy graph".to_string(),
    }];
    for (name, desc) in names {
        steps.push(TestStep::DeployContract {
            contract_name: name.to_string(),
            description: format!("Deploy {desc}"),
            gas_max: None,
        });
        steps.push(TestStep::MintBlock {
            description: format!("Mint {name} deployment"),
        });
        steps.push(TestStep::MintBlockDrain {
            description: format!("Drain after {name} deployment"),
        });
    }
    steps
}

fn call_fitsh(
    description: &str,
    password: &str,
    bindings: Vec<(&str, &str)>,
    fit_body: String,
) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: bindings
            .into_iter()
            .map(|(lib, contract)| (lib.to_string(), contract.to_string()))
            .collect(),
        fit_body,
    }
}

fn check_state(description: &str, bindings: Vec<(&str, &str)>, fit_body: String) -> Vec<TestStep> {
    if !keep_sandbox() {
        return super::chain_queries::signed_check(call_fitsh(
            description,
            MAIN_PWD,
            bindings,
            fit_body,
        ));
    }
    vec![TestStep::SimulateContractFitsh {
        description: description.to_string(),
        password: MAIN_PWD.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        lib_bindings: bindings
            .into_iter()
            .map(|(lib, contract)| (lib.to_string(), contract.to_string()))
            .collect(),
        fit_body,
    }]
}

fn expect_step_failure(
    description: &str,
    step: TestStep,
    error_contains: Option<&str>,
) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(|s| s.to_string()),
        step: Box::new(step),
    }
}

fn mint_ok(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: format!("Mint {description}"),
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after {description}"),
        },
        TestStep::Verify {
            description: format!("Verify {description} succeeded"),
            assertion: Assertion::TxSuccess,
        },
    ]
}

fn admission_expected_failure(description: &str) -> Vec<TestStep> {
    vec![
        TestStep::Verify {
            description: format!("Verify {description} failed at submission/call admission"),
            assertion: Assertion::TxFailure {
                error_contains: None,
            },
        },
        TestStep::MintBlockDrain {
            description: format!("Drain after admission failure: {description}"),
        },
    ]
}

fn balance(address: &str, asset: &str, expected: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {address} {asset} balance = {expected}"),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn fund_secondary_user() -> TestStep {
    call_fitsh(
        "Fund LP B/trader account with HAC, SAT, and Asset#1012",
        MAIN_PWD,
        vec![],
        format!(
            r#"
var user = {LP_B_ADDR}
transfer_hac_to(user, zhu_to_hac(500000000 as u64))
transfer_sat_to(user, 5000 as u64)
transfer_asset_to(user, pack_asset(1012 as u64, 1000000000 as u64))
return 0
"#
        ),
    )
}

fn hac_sat_add_liquidity_body(sat: u64, max_zhu: u64, expected_zhu: u64) -> String {
    format!(
        r#"
var sat = {sat} as u64
var max_zhu = {max_zhu} as u128
var zhu = HacSwap.prepare(sat, max_zhu, {DEADLINE} as u64)
assert zhu == ({expected_zhu} as u128)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(zhu as u64))
transfer_sat_to(pool, sat)
return 0
"#
    )
}

fn hac_sat_buy_body(sat_out: u64, max_zhu: u64, expected_zhu: u64) -> String {
    format!(
        r#"
var pool = address_ptr(1)
var zhu = HacSwap.buy({sat_out} as u64, {max_zhu} as u64, {DEADLINE} as u64)
assert zhu == ({expected_zhu} as u64)
transfer_hac_to(pool, zhu_to_hac(zhu))
transfer_sat_from(pool, {sat_out} as u64)
return 0
"#
    )
}

fn hac_sat_sell_body(sat_in: u64, min_zhu: u64, expected_zhu: u64) -> String {
    format!(
        r#"
var pool = address_ptr(1)
var zhu = HacSwap.sell({sat_in} as u64, {min_zhu} as u64, {DEADLINE} as u64)
assert zhu == ({expected_zhu} as u64)
transfer_sat_to(pool, {sat_in} as u64)
transfer_hac_from(pool, zhu_to_hac(zhu))
return 0
"#
    )
}

fn hac_sat_state_body(
    shares: u64,
    sat: u64,
    zhu: u64,
    lp_a_shares: u64,
    lp_b_shares: u64,
) -> String {
    format!(
        r#"
var t = HacSwap.total()
assert (t[0] as u64) == ({shares} as u64)
assert (t[1] as u64) == ({sat} as u64)
assert (t[2] as u128) == ({zhu} as u128)
assert HacSwap.shares({LP_A_ADDR}) == ({lp_a_shares} as u128)
assert HacSwap.shares({LP_B_ADDR}) == ({lp_b_shares} as u128)
return 0
"#
    )
}

fn check_hac_sat_state(
    contract: &str,
    description: &str,
    shares: u64,
    sat: u64,
    zhu: u64,
    lp_a_shares: u64,
    lp_b_shares: u64,
) -> Vec<TestStep> {
    check_state(
        description,
        vec![("HacSwap", contract)],
        hac_sat_state_body(shares, sat, zhu, lp_a_shares, lp_b_shares),
    )
}

fn asset_hac_seed_body() -> String {
    format!(
        r#"
var iid = Pair.open_intent("v4_asset_seed")
intent_use(iid)
var asset_amt = 500000000 as u64
var max_zhu = 100000000 as u64
var need_zhu = Pair.prepare_add_liquidity(asset_amt, max_zhu, {DEADLINE} as u64)
assert need_zhu == (100000000 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pair.pack_asset_amount(asset_amt))
transfer_hac_to(pool, zhu_to_hac(need_zhu))
intent_pop()
return 0
"#
    )
}

fn asset_pair_state_body(asset: u64, zhu: u64, lp: u64) -> String {
    format!(
        r#"
var st = Pair.pair_status()
assert (st[0] as u64) == (1012 as u64)
assert (st[1] as u64) == ({asset} as u64)
assert (st[2] as u64) == ({zhu} as u64)
assert (st[3] as u64) == ({lp} as u64)
assert Pair.lp_of({LP_A_ADDR}) == ({lp} as u64)
return 0
"#
    )
}

fn check_asset_pair_state(description: &str, asset: u64, zhu: u64, lp: u64) -> Vec<TestStep> {
    check_state(
        description,
        vec![("Pair", "Asset1001HacPair")],
        asset_pair_state_body(asset, zhu, lp),
    )
}

fn seed_two_pools() -> Vec<TestStep> {
    let mut steps = deploy_hac_sat("HacSatAMM");
    steps.extend(deploy_asset_hac_graph());

    steps.push(call_fitsh(
        "Seed HAC/SAT route pool with 1000 SAT + 1 HAC",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_add_liquidity_body(1_000, 100_000_000, 100_000_000),
    ));
    steps.extend(mint_ok("HAC/SAT seed liquidity"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after HAC/SAT seed",
        100_000_000,
        1_000,
        100_000_000,
        100_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1000"));

    steps.push(call_fitsh(
        "Seed Asset#1012/HAC route pool with 5.0 asset + 1 HAC",
        MAIN_PWD,
        vec![("Pair", "Asset1001HacPair")],
        asset_hac_seed_body(),
    ));
    steps.extend(mint_ok("Asset/HAC seed liquidity"));
    steps.extend(check_asset_pair_state(
        "State after Asset/HAC seed",
        500_000_000,
        100_000_000,
        100_000_000,
    ));
    steps.push(balance("{{Asset1001HacPair}}", "asset:1012", "500000000"));
    steps
}

fn multiuser_lp_case() -> SimpleTestCase {
    let mut steps = deploy_hac_sat("HacSatAMM");
    steps.push(fund_secondary_user());
    steps.extend(mint_ok("secondary user funding"));

    steps.push(call_fitsh(
        "LP A initializes HAC/SAT pool",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_add_liquidity_body(1_000, 100_000_000, 100_000_000),
    ));
    steps.extend(mint_ok("LP A initial liquidity"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after LP A initial liquidity",
        100_000_000,
        1_000,
        100_000_000,
        100_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1000"));

    steps.push(call_fitsh(
        "LP B adds equal-ratio liquidity",
        USER_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_add_liquidity_body(1_000, 100_000_000, 100_000_000),
    ));
    steps.extend(mint_ok("LP B equal-ratio liquidity"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after LP B equal-ratio liquidity",
        200_000_000,
        2_000,
        200_000_000,
        100_000_000,
        100_000_000,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "2000"));

    steps.push(call_fitsh(
        "Trader buys 100 SAT",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_buy_body(100, 11_000_000, 10_494_736),
    ));
    steps.extend(mint_ok("trader buy 100 SAT"));
    steps.push(call_fitsh(
        "Trader sells 50 SAT",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_sell_body(50, 5_000_000, 5_381_109),
    ));
    steps.extend(mint_ok("trader sell 50 SAT"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after buy+sell fee accrual",
        200_000_000,
        1_950,
        205_113_627,
        100_000_000,
        100_000_000,
    ));

    steps.push(expect_step_failure(
        "Direct HAC donation probe is rejected before state checks",
        call_fitsh(
            "Direct HAC donation probe should fail and rollback",
            MAIN_PWD,
            vec![("HacSwap", "HacSatAMM")],
            r#"
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(1000000 as u64))
return 0
"#
            .to_string(),
        ),
        None,
    ));
    steps.extend(admission_expected_failure(
        "direct donation without prepare",
    ));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "Rollback state after rejected direct donation",
        200_000_000,
        1_950,
        205_113_627,
        100_000_000,
        100_000_000,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1950"));

    steps.push(call_fitsh(
        "LP A withdraws 50M shares",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        r#"
var pool = address_ptr(1)
var res = HacSwap.withdraw(tx_main_addr(), 50000000 as u128)
assert (res[0] as u64) == (487 as u64)
assert (res[1] as u64) == (51278406 as u64)
transfer_sat_from(pool, res[0] as u64)
transfer_hac_from(pool, zhu_to_hac(res[1] as u64))
return 0
"#
        .to_string(),
    ));
    steps.extend(mint_ok("LP A partial withdraw"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after LP A partial withdraw",
        150_000_000,
        1_463,
        153_835_221,
        50_000_000,
        100_000_000,
    ));

    steps.push(call_fitsh(
        "LP B withdraws all 100M shares",
        USER_PWD,
        vec![("HacSwap", "HacSatAMM")],
        r#"
var pool = address_ptr(1)
var res = HacSwap.withdraw(tx_main_addr(), 100000000 as u128)
assert (res[0] as u64) == (974 as u64)
assert (res[1] as u64) == (102454257 as u64)
transfer_sat_from(pool, res[0] as u64)
transfer_hac_from(pool, zhu_to_hac(res[1] as u64))
return 0
"#
        .to_string(),
    ));
    steps.extend(mint_ok("LP B full withdraw"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after LP B full withdraw",
        50_000_000,
        489,
        51_380_964,
        50_000_000,
        0,
    ));

    steps.push(call_fitsh(
        "Remaining small pool still swaps without panic",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_buy_body(1, 200_000, 104_972),
    ));
    steps.extend(mint_ok("post-withdraw small-reserve swap"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "Final state after small-reserve swap",
        50_000_000,
        488,
        51_485_936,
        50_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "488"));

    SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.AMM.LP.MULTIUSER",
            "AMM multi-user LP state machine",
            "LP A/B add, trader buy/sell, direct donation rollback probe, partial/full withdraw, and small-reserve swap with reserve/share/balance assertions",
            ExpectedOutcome::Success,
        ),
        contracts: hac_sat_contracts("HacSatAMM"),
        steps,
    }
}

fn route_hac_sat_asset_case() -> SimpleTestCase {
    let mut contracts = hac_sat_contracts("HacSatAMM");
    contracts.extend(asset_hac_contracts());
    let mut steps = seed_two_pools();

    steps.push(call_fitsh(
        "Route SAT -> HAC -> Asset#1012",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM"), ("Pair", "Asset1001HacPair")],
        format!(
            r#"
var sat_pool = address_ptr(1)
var asset_pool = address_ptr(2)
var hac_out = HacSwap.sell(130 as u64, 11000000 as u64, {DEADLINE} as u64)
assert hac_out == (11469911 as u64)
transfer_sat_to(sat_pool, 130 as u64)
transfer_hac_from(sat_pool, zhu_to_hac(hac_out))
var iid = Pair.open_intent("v4_route_success")
intent_use(iid)
var hac_in = Pair.quote_buy_asset(50000000 as u64, hac_out, {DEADLINE} as u64)
assert hac_in == (11144545 as u64)
assert hac_out > hac_in
transfer_hac_to(asset_pool, zhu_to_hac(hac_in))
transfer_asset_from(asset_pool, Pair.pack_asset_amount(50000000 as u64))
intent_pop()
return 0
"#
        ),
    ));
    steps.extend(mint_ok("SAT-HAC-Asset route"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "HAC/SAT state after successful route",
        100_000_000,
        1_130,
        88_530_089,
        100_000_000,
        0,
    ));
    steps.extend(check_asset_pair_state(
        "Asset/HAC state after successful route",
        450_000_000,
        111_144_545,
        100_000_000,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1130"));
    steps.push(balance("{{Asset1001HacPair}}", "asset:1012", "450000000"));

    steps.push(expect_step_failure(
        "Route rollback probe is rejected before state checks",
        call_fitsh(
            "Route rollback probe: overbuy Asset#1012 with too-low max HAC",
            MAIN_PWD,
            vec![("HacSwap", "HacSatAMM"), ("Pair", "Asset1001HacPair")],
            format!(
                r#"
var sat_pool = address_ptr(1)
var asset_pool = address_ptr(2)
var hac_out = HacSwap.sell(100 as u64, 1 as u64, {DEADLINE} as u64)
transfer_sat_to(sat_pool, 100 as u64)
transfer_hac_from(sat_pool, zhu_to_hac(hac_out))
var iid = Pair.open_intent("v4_route_rollback")
intent_use(iid)
var too_low = hac_out - (1 as u64)
var hac_in = Pair.quote_buy_asset(50000000 as u64, too_low, {DEADLINE} as u64)
transfer_hac_to(asset_pool, zhu_to_hac(hac_in))
transfer_asset_from(asset_pool, Pair.pack_asset_amount(50000000 as u64))
intent_pop()
return 0
"#
            ),
        ),
        None,
    ));
    steps.extend(admission_expected_failure(
        "route rollback probe after successful route",
    ));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "HAC/SAT state unchanged after rollback probe",
        100_000_000,
        1_130,
        88_530_089,
        100_000_000,
        0,
    ));
    steps.extend(check_asset_pair_state(
        "Asset/HAC state unchanged after rollback probe",
        450_000_000,
        111_144_545,
        100_000_000,
    ));

    SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.AMM.ROUTE.HAC_SAT_ASSET",
            "AMM SAT-HAC-Asset route",
            "Routes SAT through HAC into Asset#1012, then probes a slippage failure to assert both pools roll back",
            ExpectedOutcome::Success,
        ),
        contracts,
        steps,
    }
}

fn route_fail_midway_case() -> SimpleTestCase {
    let mut contracts = hac_sat_contracts("HacSatAMM");
    contracts.extend(asset_hac_contracts());
    let mut steps = seed_two_pools();

    steps.push(expect_step_failure(
        "Mid-route second-hop slippage is rejected before state checks",
        call_fitsh(
            "First hop succeeds then second-hop slippage fails",
            MAIN_PWD,
            vec![("HacSwap", "HacSatAMM"), ("Pair", "Asset1001HacPair")],
            format!(
                r#"
var sat_pool = address_ptr(1)
var asset_pool = address_ptr(2)
var hac_out = HacSwap.sell(100 as u64, 9000000 as u64, {DEADLINE} as u64)
assert hac_out == (9063636 as u64)
transfer_sat_to(sat_pool, 100 as u64)
transfer_hac_from(sat_pool, zhu_to_hac(hac_out))
var iid = Pair.open_intent("v4_route_midfail")
intent_use(iid)
var hac_in = Pair.quote_buy_asset(50000000 as u64, hac_out, {DEADLINE} as u64)
transfer_hac_to(asset_pool, zhu_to_hac(hac_in))
transfer_asset_from(asset_pool, Pair.pack_asset_amount(50000000 as u64))
intent_pop()
return 0
"#
            ),
        ),
        None,
    ));
    steps.extend(admission_expected_failure("mid-route second-hop slippage"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "HAC/SAT state rolled back after failed route",
        100_000_000,
        1_000,
        100_000_000,
        100_000_000,
        0,
    ));
    steps.extend(check_asset_pair_state(
        "Asset/HAC state rolled back after failed route",
        500_000_000,
        100_000_000,
        100_000_000,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1000"));
    steps.push(balance("{{Asset1001HacPair}}", "asset:1012", "500000000"));

    SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.AMM.ROUTE.FAIL_MIDWAY",
            "AMM multi-hop failure rollback",
            "Executes SAT->HAC first hop then intentionally fails Asset second hop; first hop balances and reserves must roll back",
            ExpectedOutcome::Success,
        ),
        contracts,
        steps,
    }
}

fn sandwich_slippage_case() -> SimpleTestCase {
    let mut steps = deploy_hac_sat("HacSatAMM");
    steps.push(call_fitsh(
        "Seed HAC/SAT pool for sandwich test",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_add_liquidity_body(1_000, 100_000_000, 100_000_000),
    ));
    steps.extend(mint_ok("sandwich seed liquidity"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State before attacker front-run",
        100_000_000,
        1_000,
        100_000_000,
        100_000_000,
        0,
    ));

    steps.push(call_fitsh(
        "Attacker front-runs by buying 200 SAT",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_buy_body(200, 25_000_000, 24_925_000),
    ));
    steps.extend(mint_ok("attacker front-run buy"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "State after attacker front-run",
        100_000_000,
        800,
        124_925_000,
        100_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "800"));

    steps.push(expect_step_failure(
        "Victim stale-quote buy is rejected before state checks",
        call_fitsh(
            "Victim buy uses stale clean quote max and must fail slippage",
            USER_PWD,
            vec![("HacSwap", "HacSatAMM")],
            format!(
                r#"
var pool = address_ptr(1)
var zhu = HacSwap.buy(300 as u64, 42728571 as u64, {DEADLINE} as u64)
transfer_hac_to(pool, zhu_to_hac(zhu))
transfer_sat_from(pool, 300 as u64)
return 0
"#
            ),
        ),
        None,
    ));
    steps.extend(admission_expected_failure("victim slippage guard"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "Victim failure leaves front-run state unchanged",
        100_000_000,
        800,
        124_925_000,
        100_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "800"));

    steps.push(call_fitsh(
        "Attacker back-runs sell; victim remained protected",
        MAIN_PWD,
        vec![("HacSwap", "HacSatAMM")],
        hac_sat_sell_body(200, 1, 24_910_045),
    ));
    steps.extend(mint_ok("attacker back-run sell"));
    steps.extend(check_hac_sat_state(
        "HacSatAMM",
        "Final sandwich state keeps fee in pool",
        100_000_000,
        1_000,
        100_014_955,
        100_000_000,
        0,
    ));
    steps.push(balance("{{HacSatAMM}}", "sat", "1000"));

    SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.AMM.SANDWICH.SLIPPAGE",
            "AMM sandwich slippage guard",
            "Attacker front-runs, victim stale max_in fails and rolls back, then attacker unwind leaves only fee impact",
            ExpectedOutcome::Success,
        ),
        contracts: hac_sat_contracts("HacSatAMM"),
        steps,
    }
}

#[cfg(test)]
mod harness_check;

#[cfg(test)]
mod state_machine;
