use crate::testing::*;
use field::Address;
use sys::Account;

const STABLE_ROUTE_USER: &str = "stable_asset_cpmm_route_user";

fn stable_route_user_address() -> String {
    let account = Account::create_by_password(STABLE_ROUTE_USER).expect("stable route signer");
    Address::from(*account.address()).to_readable()
}

fn stable_route_cpmm_source() -> String {
    asset_pair_cpmm_base_contract()
        .replacen(
            "1 as u64,                       // serial0 = HAC (serial 1 is a convention, not an on-chain asset lookup)",
            "1012 as u64,                    // stable route input asset",
            1,
        )
        .replacen(
            "1001 as u64,                    // serial1 = HUSD (placeholder reference; replace with the real on-chain serial before deploy)",
            "1 as u64,                       // native HAC output",
            1,
        )
        .replacen(
            "1025 as u64,                    // LP serial (the one created with this pool address as issuer)",
            "1201 as u64,                    // stable route LP",
            1,
        )
        .replacen(
            "100_00000000_00000000 as u64,   // LP fixed supply, must = AssetCreate supply",
            "1000000000000 as u64,           // stable route LP cap",
            1,
        )
}

fn stable_asset_contract_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("StableAssetMathLib", &stable_asset_math_lib_contract()),
        make_contract_source("RentGuardLib", &rent_guard_lib_contract()),
        make_contract_source("StableAssetPoolCore", &stable_asset_pool_core_contract()),
        make_contract_source("StableAssetRentMixin", &stable_asset_rent_mixin_contract()),
        make_contract_source(
            "StableAssetPairTemplate",
            &stable_asset_pair_template_contract(),
        ),
        make_contract_source(
            "StableUSD1001_1012Pair",
            &stable_usd_1001_1012_pair_contract(),
        ),
        make_contract_source(
            "StableUSD1001_1020Pair",
            &stable_usd_1001_1020_pair_contract(),
        ),
    ]
}

fn deploy_stable_graph_steps() -> Vec<TestStep> {
    vec![
        TestStep::MintBlockDrain {
            description: "Pre-drain txpool before stable pool deploy graph".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableAssetMathLib".to_string(),
            description: "Deploy stable swap math library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableAssetMathLib deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableAssetMathLib deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "RentGuardLib".to_string(),
            description: "Deploy rent guard library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint RentGuardLib deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after RentGuardLib deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableAssetPoolCore".to_string(),
            description: "Deploy stable Asset/Asset core pool base".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableAssetPoolCore deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableAssetPoolCore deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableAssetRentMixin".to_string(),
            description: "Deploy stable pool rent mixin".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableAssetRentMixin deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableAssetRentMixin deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableAssetPairTemplate".to_string(),
            description: "Deploy stable pair template (standalone)".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableAssetPairTemplate deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableAssetPairTemplate deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableUSD1001_1012Pair".to_string(),
            description: "Deploy concrete USD1001/USD1012 stable pool (template-derived)"
                .to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableUSD1001_1012Pair deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableUSD1001_1012Pair deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "StableUSD1001_1020Pair".to_string(),
            description: "Deploy concrete USD1001/USD1020 stable sub-pool (template-derived)"
                .to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint StableUSD1001_1020Pair deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after StableUSD1001_1020Pair deployment".to_string(),
        },
    ]
}

fn add_liquidity_fit_body() -> String {
    r#"
var iid = Pool.open_intent("stable_add")
intent_use(iid)
var a_in = 100000000 as u64
var max_b = 101000000 as u64
var need_b = Pool.prepare_add_liquidity(a_in, max_b, 999999 as u64)
assert need_b >= (99000000 as u64) && need_b <= (101000000 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_a(a_in))
transfer_asset_to(pool, Pool.pack_asset_b(need_b))
intent_pop()
return 0
"#
    .into()
}

fn fund_trader_assets_fit_body() -> String {
    r#"
var trader = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
transfer_asset_to(trader, pack_asset(1001 as u64, 500000000 as u64))
transfer_asset_to(trader, pack_asset(1012 as u64, 500000000 as u64))
return 0
"#
    .into()
}

fn swap_a_to_b_fit_body() -> String {
    r#"
var iid = Pool.open_intent("stable_swap_ab")
intent_use(iid)
var a_in = 300000 as u64
var out_b = Pool.quote_swap_a_to_b(a_in, 1 as u64, 999999 as u64)
assert out_b > (0 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_a(a_in))
transfer_asset_from(pool, Pool.pack_asset_b(out_b))
intent_pop()
return 0
"#
    .into()
}

fn swap_b_to_a_fit_body() -> String {
    r#"
var iid = Pool.open_intent("stable_swap_ba")
intent_use(iid)
var b_in = 250000 as u64
var out_a = Pool.quote_swap_b_to_a(b_in, 1 as u64, 999999 as u64)
assert out_a > (0 as u64)
var pool = address_ptr(1)
transfer_asset_to(pool, Pool.pack_asset_b(b_in))
transfer_asset_from(pool, Pool.pack_asset_a(out_a))
intent_pop()
return 0
"#
    .into()
}

fn remove_lp_fit_body() -> String {
    r#"
var iid = Pool.open_intent("stable_remove_lp")
intent_use(iid)
var res = Pool.remove_liquidity(10000000 as u64, 1 as u64, 1 as u64, 999999 as u64)
var out_a = res[0] as u64
var out_b = res[1] as u64
assert out_a > (0 as u64) && out_b > (0 as u64)
var pool = address_ptr(1)
transfer_asset_from(pool, Pool.pack_asset_a(out_a))
transfer_asset_from(pool, Pool.pack_asset_b(out_b))
intent_pop()
return 0
"#
    .into()
}

fn rent_extend_fit_body() -> String {
    r#"
var me = tx_main_addr()
var touched = Pool.extend_all_rent(me, 20 as u64, 200 as u64, 200 as u64)
assert touched >= (0 as u64)
var hs = Pool.storage_health(me, 20 as u64)
assert length(hs) == (4 as u64)
return 0
"#
    .into()
}

fn price_band_check_fit_body() -> String {
    r#"
var st = Pool.pair_status()
var reserve_a = st[2] as u64
var reserve_b = st[3] as u64
var lp = st[4] as u64
var price = st[5] as u64
var pmin = st[6] as u64
var pmax = st[7] as u64
assert reserve_a > (0 as u64) && reserve_b > (0 as u64) && lp > (0 as u64)
assert price >= pmin && price <= pmax
return 0
"#
    .into()
}

fn second_pool_policy_fit_body() -> String {
    r#"
var p = Pool.pool_policy()
assert length(p) == 8
var asset_a = p[0] as u64
var asset_b = p[1] as u64
var min_a = p[2] as u64
var min_b = p[3] as u64
var fee = p[4] as u64
var amp = p[5] as u64
var center = p[6] as u64
var band = p[7] as u64
assert asset_a == (1001 as u64)
assert asset_b == (1020 as u64)
assert min_a == (100000 as u64)
assert min_b == (100000 as u64)
assert fee == (3 as u64)
assert amp == (50 as u64)
assert center == (10000 as u64)
assert band == (80 as u64)

var label = Pool.market_label()
assert size(label) > (0 as u16)
return 0
"#
    .into()
}

fn first_pool_this_self_probe_fit_body() -> String {
    r#"
var d = Pool.this_self_cfg_probe()
assert length(d) == (4 as u64)
assert (d[0] as u64) == (1001 as u64)
assert (d[1] as u64) == 1012
assert (d[2] as u64) == (1001 as u64)
assert (d[3] as u64) == 1012
return 0
"#
    .into()
}

fn first_pool_deploy_probe_fit_body() -> String {
    r#"
var p = Pool.pool_policy()
assert length(p) == 8
assert (p[0] as u64) == (1001 as u64)
assert (p[1] as u64) == (1012 as u64)
assert (p[2] as u64) == (100000 as u64)
assert (p[3] as u64) == (100000 as u64)
assert (p[4] as u64) == (3 as u64)
assert (p[5] as u64) == (40 as u64)
assert (p[6] as u64) == (10000 as u64)
assert (p[7] as u64) == (100 as u64)

var st = Pool.pair_status()
assert (st[0] as u64) == (1001 as u64)
assert (st[1] as u64) == (1012 as u64)
assert (st[2] as u64) == (0 as u64)
assert (st[3] as u64) == (0 as u64)
assert (st[4] as u64) == (0 as u64)
// Empty pool: price is the configured center (10000) and the band is center +/- 100.
assert (st[5] as u64) == (10000 as u64)
assert (st[6] as u64) == (9900 as u64)
assert (st[7] as u64) == (10100 as u64)

var label = Pool.market_label()
assert label == "USD1001/USD1012 Stable Pool"
assert Pool.lp_of(tx_main_addr()) == (0 as u64)
return 0
"#
    .into()
}

fn second_pool_this_self_probe_fit_body() -> String {
    r#"
var d = Pool.this_self_cfg_probe()
assert length(d) == (4 as u64)
// Flattened concrete pair: this.cfg() and self.cfg() now resolve to the same concrete config.
assert (d[0] as u64) == (1001 as u64)
assert (d[1] as u64) == (1020 as u64)
assert (d[2] as u64) == (1001 as u64)
assert (d[3] as u64) == (1020 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.12",
            "Stable Asset/Asset pool deploy graph",
            "Deploy StableAsset base/template + multiple concrete sub-pools for inheritance-driven multi-stable-pair extension",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: stable_asset_contract_sources(),
        steps: {
            let mut steps = deploy_stable_graph_steps();
            steps.push(TestStep::CallContractFitsh {
                description: "Call the deployed USD1001/USD1012 pool and read its derived policy".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: first_pool_deploy_probe_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint USD1001/USD1012 deploy probe".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify stable pool deploy graph succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.13",
            "Stable Asset/Asset pool end-to-end",
            "Run add/swap/remove/rent flow with account abstraction hooks under <=1% price band policy",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: stable_asset_contract_sources(),
        steps: {
            let mut steps = deploy_stable_graph_steps();

            steps.push(TestStep::CallContractFitsh {
                description: "Fund stable-pool operator account with Asset#1001 and Asset#1012".to_string(),
                password: "123457".into(),
                fee: "2000:241".into(),
                gas_max: 128,
                lib_bindings: vec![],
                fit_body: fund_trader_assets_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint operator funding tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after operator funding".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Add first liquidity around peg (<=1% price gap)".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: add_liquidity_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint add-liquidity tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after add-liquidity".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Probe this/self dispatch on USD1001/USD1012 pair (smoke)".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: first_pool_this_self_probe_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint first-pool this/self probe".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after first-pool this/self probe".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Swap A -> B within tight price band".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: swap_a_to_b_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint swap A->B tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after swap A->B".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Swap B -> A within tight price band".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: swap_b_to_a_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint swap B->A tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after swap B->A".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Remove partial liquidity and settle via PermitAsset".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: remove_lp_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint remove-liquidity tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after remove-liquidity".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Use user-friendly storage-rent extension interface".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: rent_extend_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint rent extension tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after rent extension".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Verify reserves and current price still within configured band".to_string(),
                password: "123456".into(),
                fee: "2000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                fit_body: price_band_check_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint final status check".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after final status check".to_string(),
            });

            steps.push(TestStep::Verify {
                description: "Verify stable Asset/Asset end-to-end flow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.14",
            "Stable sub-pool policy check (USD1001/USD1020)",
            "Verify second concrete stable sub-pool policy and runtime price range from inherited template",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: stable_asset_contract_sources(),
        steps: {
            let mut steps = deploy_stable_graph_steps();

            steps.push(TestStep::CallContractFitsh {
                description: "Check USD1001/USD1020 sub-pool policy and price range".to_string(),
                password: "123456".into(),
                fee: "3000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1020Pair".into())],
                fit_body: second_pool_policy_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint USD1001/USD1020 policy check tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after USD1001/USD1020 policy check".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Probe this/self dispatch on USD1001/USD1020 pair".to_string(),
                password: "123456".into(),
                fee: "3000:241".into(),
                gas_max: 180,
                lib_bindings: vec![("Pool".into(), "StableUSD1001_1020Pair".into())],
                fit_body: second_pool_this_self_probe_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint USD1001/USD1020 this/self probe tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after USD1001/USD1020 this/self probe".to_string(),
            });

            steps.push(TestStep::Verify {
                description: "Verify second stable sub-pool policy check succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.15",
            "Stable pool to CPMM composed route",
            "Routes stable Asset#1001 through the USD1001/USD1012 stable pool directly into an Asset#1012/HAC CPMM and pins reserve settlement without crediting the intermediate asset to the user.",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ).with_tags(TestTags::new().security()),
        contracts: {
            let mut sources = stable_asset_contract_sources();
            sources.push(make_contract_source("Cpm", &stable_route_cpmm_source()));
            sources
        },
        steps: {
            let route_user = stable_route_user_address();
            let mut steps = vec![TestStep::EnsureMinHeight {
                description: "Reach the serial-1201 AssetCreate eligibility window".into(),
                min_height: 1196,
                password: "123457".into(),
                fee: "1:248".into(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
            },
                TestStep::SubmitTransaction {
                    description: "Fund the isolated stable-to-CPMM route signer".into(),
                    password: "123457".into(), fee: "1:248".into(), gas_max: 0,
                    actions: vec![ActionData::new(1, "HacToTrs", serde_json::json!({ "to": route_user, "zhu": 100_000_000_000u64 }))],
                },
                TestStep::MintBlock { description: "Confirm stable route signer funding".into() },
            ];
            steps.extend(deploy_stable_graph_steps());
            steps.extend([
                TestStep::DeployContractWithAsset {
                    contract_name: "Cpm".into(),
                    description: "Atomically issue CPMM LP and deploy Asset#1012/HAC pool".into(),
                    serial: 1201,
                    supply: 1_000_000_000_000,
                    decimal: 6,
                    ticket: "STLP".into(),
                    name: "Stable route LP".into(),
                    asset_protocol_cost: "1:248".into(),
                    fee: "1:248".into(),
                    gas_max: 255,
                },
                TestStep::MintBlock { description: "Confirm atomic stable route LP issuance and CPMM deployment".into() },
                TestStep::CallContractFitsh {
                    description: "Fund route signer with the two stable-pool assets".into(),
                    password: "123457".into(), fee: "1:248".into(), gas_max: 160,
                    lib_bindings: vec![],
                    fit_body: format!(r#"
var trader = {route_user}
transfer_asset_to(trader, pack_asset(1001 as u64, 500000000 as u64))
transfer_asset_to(trader, pack_asset(1012 as u64, 500000000 as u64))
return 0
"#),
                },
                TestStep::MintBlock { description: "Confirm stable route asset funding".into() },
                TestStep::CallContractFitsh {
                    description: "Seed USD1001/USD1012 stable pool".into(),
                    password: STABLE_ROUTE_USER.into(), fee: "1:248".into(), gas_max: 180,
                    lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into())],
                    fit_body: add_liquidity_fit_body(),
                },
                TestStep::MintBlock { description: "Confirm stable route pool liquidity".into() },
                TestStep::CallContractFitsh {
                    description: "Seed the downstream Asset#1012/HAC CPMM".into(),
                    password: STABLE_ROUTE_USER.into(), fee: "1:248".into(), gas_max: 180,
                    lib_bindings: vec![("Cpm".into(), "Cpm".into())],
                    fit_body: r#"
var c = {{Cpm}}
var q = Cpm.quote_add(0, 100000000 as u64, 100000000 as u64)
Cpm.prepare_add(0, 100000000 as u64, q[0] as u64, q[1] as u64, tx_main_addr(), block_height() + 100)
transfer_asset_to(c, Cpm.pack_amount(0, 100000000 as u64))
transfer_hac_to(c, zhu_to_hac(q[0] as u64))
transfer_asset_from(c, Cpm.pack_amount(2, q[1] as u64))
return 0
"#.into(),
                },
                TestStep::MintBlock { description: "Confirm downstream CPMM liquidity".into() },
                TestStep::SnapshotBalances {
                    description: "Snapshot user intermediate asset before the composed route".into(),
                    snapshot: "stable-route-user-intermediate".into(),
                    balances: vec![BalanceTarget { address: route_user.clone(), asset: "asset:1012".into() }],
                },
                TestStep::CallContractFitsh {
                    description: "Route stable output directly to CPMM and settle HAC to the signer".into(),
                    password: STABLE_ROUTE_USER.into(), fee: "1:248".into(), gas_max: 255,
                    lib_bindings: vec![("Pool".into(), "StableUSD1001_1012Pair".into()), ("Cpm".into(), "Cpm".into())],
                    fit_body: r#"
var stable = {{StableUSD1001_1012Pair}}
var c = {{Cpm}}
var iid = Pool.open_intent("stable_swap_ab")
intent_use(iid)
var input_a = 300000 as u64
var output_b = Pool.quote_swap_a_to_b(input_a, 1 as u64, block_height() + 100)
var output_hac = Cpm.quote_swap(0, output_b)
var user_before = hac_to_zhu(buf_left_drop(12, balance_coin(tx_main_addr())))
Cpm.prepare_swap(0, output_b, output_hac, tx_main_addr(), block_height() + 100)
transfer_asset_to(stable, Pool.pack_asset_a(input_a))
transfer_asset_from_to(stable, c, Pool.pack_asset_b(output_b))
transfer_hac_from(c, zhu_to_hac(output_hac))
intent_pop()
var stable_state = Pool.pair_status()
var cpm_state = Cpm.pair_status()
assert (stable_state[2] as u64) == (100300000 as u64)
assert (stable_state[3] as u64) == ((100000000 as u64) - output_b)
assert (cpm_state[0] as u64) == ((100000000 as u64) + output_b)
assert (cpm_state[1] as u64) == ((100000000 as u64) - output_hac)
assert hac_to_zhu(buf_left_drop(12, balance_coin(tx_main_addr()))) == user_before + output_hac
assert balance_asset(tx_main_addr(), u64_to_fold64(1012 as u64)) == (300000000 as u64)
return 0
"#.into(),
                },
                TestStep::MintBlock { description: "Confirm atomic stable-to-CPMM composed route".into() },
                TestStep::Verify { description: "Stable-to-CPMM maincall succeeded".into(), assertion: Assertion::TxSuccess },
                TestStep::VerifyBalancesUnchanged { description: "User never held stable output Asset#1012 between pools".into(), snapshot: "stable-route-user-intermediate".into() },
            ]);
            steps
        },
    }));
}
