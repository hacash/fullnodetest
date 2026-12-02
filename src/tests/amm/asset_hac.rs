use crate::testing::*;

fn asset_hac_contract_sources() -> Vec<ContractSource> {
    vec![
        make_contract_source("AssetCodecLib", &asset_codec_lib_contract()),
        make_contract_source("AmmMathLib", &amm_math_lib_contract()),
        make_contract_source("RentGuardLib", &rent_guard_lib_contract()),
        make_contract_source("AssetHacPoolCore", &asset_hac_pool_core_contract()),
        make_contract_source("AssetHacRentMixin", &asset_hac_rent_mixin_contract()),
        make_contract_source("AssetHacPairTemplate", &asset_hac_pair_template_contract()),
        make_contract_source("Asset1001HacPair", &asset_1001_hac_pair_contract()),
    ]
}

fn deploy_asset_hac_graph_steps() -> Vec<TestStep> {
    vec![
        TestStep::MintBlockDrain {
            description: "Pre-drain txpool before AMM deploy graph".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "AssetCodecLib".to_string(),
            description: "Deploy asset codec library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint AssetCodecLib deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after AssetCodecLib deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "AmmMathLib".to_string(),
            description: "Deploy AMM math library".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint AmmMathLib deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after AmmMathLib deployment".to_string(),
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
            contract_name: "AssetHacPoolCore".to_string(),
            description: "Deploy core Asset/HAC pool base contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint AssetHacPoolCore deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after AssetHacPoolCore deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "AssetHacRentMixin".to_string(),
            description: "Deploy pool rent mixin contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint AssetHacRentMixin deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after AssetHacRentMixin deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "AssetHacPairTemplate".to_string(),
            description: "Deploy derivable pair template (standalone)".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint AssetHacPairTemplate deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after AssetHacPairTemplate deployment".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "Asset1001HacPair".to_string(),
            description: "Deploy concrete Asset#1001/HAC pair (template-derived)".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint Asset1001HacPair deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain after Asset1001HacPair deployment".to_string(),
        },
    ]
}

fn first_add_liquidity_fit_body() -> String {
    r#"
var iid = Pair.open_intent("asset_hac_add")
intent_use(iid)
var asset_amt = 500000000 as u64
var max_zhu = 100000000 as u64
var need_zhu = Pair.prepare_add_liquidity(asset_amt, max_zhu, 999999 as u64)
assert need_zhu == (100000000 as u64)
var pool = address_ptr(1)
var asset_blob = Pair.pack_asset_amount(asset_amt)
transfer_asset_to(pool, asset_blob)
transfer_hac_to(pool, zhu_to_hac(need_zhu))
intent_pop()
return 0
"#
    .into()
}

fn check_bootstrap_status_fit_body() -> String {
    r#"
var _ = Pair.open_pair(999999 as u64)
var st = Pair.pair_status()
assert (st[0] as u64) == 1012
assert (st[1] as u64) > 0
assert (st[2] as u64) > 0
assert (st[3] as u64) > 0
return 0
"#
    .into()
}

fn buy_asset_fit_body() -> String {
    r#"
var iid = Pair.open_intent("asset_hac_buy")
intent_use(iid)
var out_asset = 100000000 as u64
var in_zhu = Pair.quote_buy_asset(out_asset, 26000000 as u64, 999999 as u64)
// Reserves 500000000 asset / 100000000 zhu: in_zhu = floor(1e8*1e8*1000/((5e8-1e8)*997)) + 1 = 25075226.
assert in_zhu == (25075226 as u64)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac(in_zhu))
var out_blob = Pair.pack_asset_amount(out_asset)
transfer_asset_from(pool, out_blob)
intent_pop()
return 0
"#
    .into()
}

fn sell_asset_fit_body() -> String {
    r#"
var iid = Pair.open_intent("asset_hac_sell")
intent_use(iid)
var in_asset = 50000000 as u64
var out_zhu = Pair.quote_sell_asset(in_asset, 1000 as u64, 999999 as u64)
// Reserves after the buy (400000000 asset / 125075226 zhu):
// out_zhu = floor(125075226*5e7*997/((4e8+5e7)*1000)) = 13855555.
assert out_zhu == (13855555 as u64)
var pool = address_ptr(1)
var asset_blob = Pair.pack_asset_amount(in_asset)
transfer_asset_to(pool, asset_blob)
transfer_hac_from(pool, zhu_to_hac(out_zhu))
intent_pop()
return 0
"#
    .into()
}

fn remove_lp_fit_body() -> String {
    r#"
var iid = Pair.open_intent("asset_hac_remove_lp")
intent_use(iid)
var res = Pair.remove_liquidity(30000000 as u64, 100000000 as u64, 30000000 as u64, 999999 as u64)
var out_asset = res[0] as u64
var out_zhu = res[1] as u64
// Reserves after the sell (450000000 asset / 111219671 zhu) behind
// 100000000 shares: a 30% withdrawal pays exactly mul_div(30000000, reserve,
// shares) = 135000000 asset and 33365901 zhu (half-up).
assert out_asset == (135000000 as u64)
assert out_zhu == (33365901 as u64)
var pool = address_ptr(1)
var out_blob = Pair.pack_asset_amount(out_asset)
transfer_asset_from(pool, out_blob)
transfer_hac_from(pool, zhu_to_hac(out_zhu))
intent_pop()
return 0
"#
    .into()
}

fn rent_extend_fit_body() -> String {
    r#"
var user = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
var ret = Pair.extend_all_rent(user, 20 as u64, 200 as u64, 200 as u64)
assert ret == (0 as u64)
return 0
"#
    .into()
}

fn check_final_status_fit_body() -> String {
    r#"
var st = Pair.pair_status()
var asset = st[1] as u64
var zhu = st[2] as u64
var lp = st[3] as u64
assert asset > 0 && zhu > 0 && lp > 0
return 0
"#
    .into()
}

fn fresh_pair_probe_fit_body() -> String {
    r#"
var st = Pair.pair_status()
assert (st[0] as u64) == (1012 as u64)
assert (st[1] as u64) == (0 as u64)
assert (st[2] as u64) == (0 as u64)
assert (st[3] as u64) == (0 as u64)
var label = Pair.market_label()
assert label == "AST1012/HAC"
assert Pair.lp_of(tx_main_addr()) == (0 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.10",
            "Asset/HAC AMM deploy graph",
            "Deploy Asset/HAC AMM contract family with 3 libs + core + mixin + template + concrete pair",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: asset_hac_contract_sources(),
        steps: {
            let mut steps = deploy_asset_hac_graph_steps();
            steps.push(TestStep::CallContractFitsh {
                description: "Call the deployed Asset#1012/HAC pair and read its derived config".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: fresh_pair_probe_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint pair probe block".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify full Asset/HAC deploy graph succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.11",
            "Asset/HAC AMM end-to-end",
            "Run add/buy/sell/remove/rent in tx+mint simulation with maincall assertions and account abstraction hooks",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: asset_hac_contract_sources(),
        steps: {
            let mut steps = deploy_asset_hac_graph_steps();

            steps.push(TestStep::CallContractFitsh {
                description: "Fund trader account with Asset#1012 for AMM flow".to_string(),
                password: "123457".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![],
                fit_body: r#"
var trader = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9
transfer_asset_to(trader, pack_asset(1012 as u64, 2000000000 as u64))
return 0
"#
                .into(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint trader funding tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after trader funding".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "First add liquidity: 5.0 asset + 1.0 HAC".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: first_add_liquidity_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint first add-liquidity tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after first add-liquidity".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Check bootstrap status via super call path".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: check_bootstrap_status_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint bootstrap status check".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after bootstrap status check".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Buy exact 1.0 asset using HAC".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: buy_asset_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint buy tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after buy tx".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Sell 0.5 asset for HAC".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: sell_asset_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint sell tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after sell tx".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Remove 30% LP and auto-transfer funds via Permit hooks".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: remove_lp_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint remove-liquidity tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after remove-liquidity tx".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Read back exact post-remove reserves and LP supply".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: r#"
var st = Pair.pair_status()
assert (st[0] as u64) == (1012 as u64)
assert (st[1] as u64) == (315000000 as u64)
assert (st[2] as u64) == (77853770 as u64)
assert (st[3] as u64) == (70000000 as u64)
return 0
"#
                .into(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint post-remove status check".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after post-remove status check".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Extend pool/user rent through template helper".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: rent_extend_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint rent extension tx".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after rent extension tx".to_string(),
            });

            steps.push(TestStep::CallContractFitsh {
                description: "Check final pool reserves/LP status".to_string(),
                password: "123456".into(),
                fee: "2200:241".into(),
                gas_max: 128,
                lib_bindings: vec![("Pair".into(), "Asset1001HacPair".into())],
                fit_body: check_final_status_fit_body(),
            });
            steps.push(TestStep::MintBlock {
                description: "Mint final status check".to_string(),
            });
            steps.push(TestStep::MintBlockDrain {
                description: "Drain after final status check".to_string(),
            });

            steps.push(TestStep::Verify {
                description: "Verify Asset/HAC AMM end-to-end flow succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps
        },
    }));
}
