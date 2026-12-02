use crate::testing::*;
use field::Address;
use sys::Account;

const TX_FEE: &str = "1:248";
const ASSET_SERIAL: u64 = 1001;
const TEX_HAC_FEE_BUFFER_ZHU: u64 = 10_000_000_000;

fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).unwrap();
    Address::from(*acc.address()).to_readable()
}

fn act_hac_to(to: &str, zhu: u64) -> ActionData {
    ActionData::new(1, "HacToTrs", serde_json::json!({ "to": to, "zhu": zhu }))
}

fn act_sat_to(to: &str, satoshi: u64) -> ActionData {
    ActionData::new(
        10,
        "SatToTrs",
        serde_json::json!({ "to": to, "satoshi": satoshi }),
    )
}

fn act_dia_to(to: &str, diamonds: &str) -> ActionData {
    ActionData::new(
        7,
        "DiaToTrs",
        serde_json::json!({ "to": to, "diamonds": diamonds }),
    )
}

fn act_asset_to(to: &str, serial: u64, amount: u64) -> ActionData {
    ActionData::new(
        17,
        "AssetToTrs",
        serde_json::json!({ "to": to, "serial": serial, "amount": amount }),
    )
}

fn act_tex(addr_password: &str, cells: Vec<serde_json::Value>) -> ActionData {
    ActionData::new(
        22,
        "TexCellAct",
        serde_json::json!({
            "addr_password": addr_password,
            "cells": cells,
        }),
    )
}

fn cell_cond_height_at_least(height: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 24, "height": height })
}

fn cell_cond_zhu_at_least(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 12, "haczhu": zhu })
}

fn cell_cond_sat_at_least(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 15, "satoshi": sat })
}

fn cell_cond_dia_at_least(dia: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 18, "diamond": dia })
}

fn cell_cond_asset_at_least(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 21, "serial": serial, "amount": amount })
}

fn cell_cond_zhu_eq(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 13, "haczhu": zhu })
}

fn cell_cond_sat_eq(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 16, "satoshi": sat })
}

fn cell_cond_dia_eq(dia: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 19, "diamond": dia })
}

fn cell_cond_asset_eq(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 22, "serial": serial, "amount": amount })
}

fn cell_trs_zhu_pay(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 1, "haczhu": zhu })
}

fn cell_trs_zhu_get(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 2, "haczhu": zhu })
}

fn cell_trs_sat_pay(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 3, "satnum": sat })
}

fn cell_trs_sat_get(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 4, "satnum": sat })
}

fn cell_trs_dia_pay(diamonds: &str) -> serde_json::Value {
    serde_json::json!({ "cellid": 5, "diamonds": diamonds })
}

fn cell_trs_dia_get(dianum: u32) -> serde_json::Value {
    serde_json::json!({ "cellid": 6, "dianum": dianum })
}

fn cell_trs_asset_pay(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 7, "serial": serial, "amount": amount })
}

fn cell_trs_asset_get(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 8, "serial": serial, "amount": amount })
}

fn make_balance_assert(address: &str, asset: &str, expected: u64) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {} {} balance = {}", address, asset, expected),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

pub fn register(registry: &mut TestRegistry) {
    let addr_main = addr("123457");

    const PWD_A: &str = "tex_settle_mix_a_651";
    const PWD_B: &str = "tex_settle_mix_b_651";
    let addr_a = addr(PWD_A);
    let addr_b = addr(PWD_B);

    let a_init_zhu = TEX_HAC_FEE_BUFFER_ZHU + 100_000_000u64;
    let a_init_sat = 50_000u64;
    let a_init_dia = 2u64;
    let a_init_asset = 3_000u64;
    let b_init_zhu = TEX_HAC_FEE_BUFFER_ZHU + 50_000_000u64;
    let b_init_sat = 1_000u64;
    let b_init_dia = 0u64;
    let b_init_asset = 100u64;

    let trs_zhu = 12_345_678u64;
    let trs_sat = 543u64;
    let trs_dia = 2u64;
    let trs_asset = 777u64;

    let a_final_zhu = a_init_zhu - trs_zhu;
    let a_final_sat = a_init_sat - trs_sat;
    let a_final_dia = a_init_dia - trs_dia;
    let a_final_asset = a_init_asset - trs_asset;
    let b_final_zhu = b_init_zhu + trs_zhu;
    let b_final_sat = b_init_sat + trs_sat;
    let b_final_dia = b_init_dia + trs_dia;
    let b_final_asset = b_init_asset + trs_asset;

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.5.1",
            "TexCellAct mixed settlement (HAC/HACD/BTC/ASSET)",
            "Fund isolated accounts, settle mixed TEX cells in one tx, assert final balances by TEX conditions and query checks",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::MintBlockDrain {
                description: "Pre-drain txpool before TEX mixed settlement test".to_string(),
            },

            TestStep::SubmitTransaction {
                description: "Fund isolated TEX accounts for deterministic mixed settlement".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_hac_to(&addr_a, a_init_zhu),
                    act_hac_to(&addr_b, b_init_zhu),
                    act_sat_to(&addr_a, a_init_sat),
                    act_sat_to(&addr_b, b_init_sat),
                    act_dia_to(&addr_a, "WNHZTK,HTWKNN"),
                    act_asset_to(&addr_a, ASSET_SERIAL, a_init_asset),
                    act_asset_to(&addr_b, ASSET_SERIAL, b_init_asset),
                ],
            },
            TestStep::MintBlock {
                description: "Mint account funding tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after account funding".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Submit mixed TEX settlement tx with multiple balance/height conditions".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_tex(
                        PWD_A,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_at_least(trs_zhu),
                            cell_cond_sat_at_least(trs_sat),
                            cell_cond_dia_at_least(trs_dia),
                            cell_cond_asset_at_least(ASSET_SERIAL, trs_asset),
                            cell_trs_zhu_pay(trs_zhu),
                            cell_trs_sat_pay(trs_sat),
                            cell_trs_dia_pay("WNHZTK,HTWKNN"),
                            cell_trs_asset_pay(ASSET_SERIAL, trs_asset),
                        ],
                    ),
                    act_tex(
                        PWD_B,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_at_least(1),
                            cell_cond_sat_at_least(1),
                            cell_trs_zhu_get(trs_zhu),
                            cell_trs_sat_get(trs_sat),
                            cell_trs_dia_get(trs_dia as u32),
                            cell_trs_asset_get(ASSET_SERIAL, trs_asset),
                        ],
                    ),
                ],
            },
            TestStep::MintBlock {
                description: "Mint mixed TEX settlement tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after mixed TEX settlement tx".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Run TEX condition-only tx to auto-check exact final balances".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_tex(
                        PWD_A,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_eq(a_final_zhu),
                            cell_cond_sat_eq(a_final_sat),
                            cell_cond_dia_eq(a_final_dia),
                            cell_cond_asset_eq(ASSET_SERIAL, a_final_asset),
                        ],
                    ),
                    act_tex(
                        PWD_B,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_eq(b_final_zhu),
                            cell_cond_sat_eq(b_final_sat),
                            cell_cond_dia_eq(b_final_dia),
                            cell_cond_asset_eq(ASSET_SERIAL, b_final_asset),
                        ],
                    ),
                ],
            },
            TestStep::MintBlock {
                description: "Mint final TEX condition-check tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after final TEX condition-check tx".to_string(),
            },
            make_balance_assert(&addr_a, "sat", a_final_sat),
            make_balance_assert(&addr_b, "sat", b_final_sat),
            make_balance_assert(&addr_a, "hacd", a_final_dia),
            make_balance_assert(&addr_b, "hacd", b_final_dia),
            make_balance_assert(&addr_a, "asset:1001", a_final_asset),
            make_balance_assert(&addr_b, "asset:1001", b_final_asset),
            TestStep::SubmitTransaction {
                description: "Fund cleanup fee for account B".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_hac_to(&addr_b, TEX_HAC_FEE_BUFFER_ZHU)],
            },
            TestStep::MintBlock {
                description: "Mint cleanup-fee funding tx for 6.5.1".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after cleanup-fee funding for 6.5.1".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Cleanup: both settlement diamonds back to the main account".to_string(),
                password: PWD_B.to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_dia_to(&addr_main, "WNHZTK,HTWKNN")],
            },
            TestStep::MintBlock {
                description: "Mint HACD cleanup tx for 6.5.1".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after HACD cleanup for 6.5.1".to_string(),
            },
        ],
    }));

    const PWD_C: &str = "tex_settle_mix_c_652";
    const PWD_D: &str = "tex_settle_mix_d_652";
    let addr_c = addr(PWD_C);
    let addr_d = addr(PWD_D);

    let c_init_zhu = TEX_HAC_FEE_BUFFER_ZHU + 30_000_000u64;
    let c_init_sat = 900u64;
    let c_init_dia = 2u64;
    let c_init_asset = 600u64;
    let d_init_zhu = TEX_HAC_FEE_BUFFER_ZHU + 40_000_000u64;
    let d_init_sat = 1_200u64;
    let d_init_dia = 0u64;
    let d_init_asset = 500u64;

    let trs2_zhu = 5_000_000u64;
    let trs2_sat = 200u64;
    let trs2_dia = 1u64;
    let trs2_asset = 120u64;

    let c_final_zhu = c_init_zhu - trs2_zhu;
    let c_final_sat = c_init_sat + trs2_sat;
    let c_final_dia = c_init_dia - trs2_dia;
    let c_final_asset = c_init_asset + trs2_asset;
    let d_final_zhu = d_init_zhu + trs2_zhu;
    let d_final_sat = d_init_sat - trs2_sat;
    let d_final_dia = d_init_dia + trs2_dia;
    let d_final_asset = d_init_asset - trs2_asset;

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.5.2",
            "TexCellAct bidirectional mixed settlement",
            "Settle mixed assets in opposite directions within one TEX tx and verify final result automatically",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![],
        steps: vec![
            TestStep::MintBlockDrain {
                description: "Pre-drain txpool before TEX bidirectional test".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Fund isolated TEX accounts for bidirectional mixed settlement".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_hac_to(&addr_c, c_init_zhu),
                    act_hac_to(&addr_d, d_init_zhu),
                    act_sat_to(&addr_c, c_init_sat),
                    act_sat_to(&addr_d, d_init_sat),
                    act_dia_to(&addr_c, "NXNUNV,EMZNEA"),
                    act_asset_to(&addr_c, ASSET_SERIAL, c_init_asset),
                    act_asset_to(&addr_d, ASSET_SERIAL, d_init_asset),
                ],
            },
            TestStep::MintBlock {
                description: "Mint bidirectional account funding tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after bidirectional account funding".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Submit bidirectional TEX settlement tx (cross asset directions)".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_tex(
                        PWD_C,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_at_least(trs2_zhu),
                            cell_cond_dia_at_least(trs2_dia),
                            cell_trs_zhu_pay(trs2_zhu),
                            cell_trs_sat_get(trs2_sat),
                            cell_trs_dia_pay("NXNUNV"),
                            cell_trs_asset_get(ASSET_SERIAL, trs2_asset),
                        ],
                    ),
                    act_tex(
                        PWD_D,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_sat_at_least(trs2_sat),
                            cell_cond_asset_at_least(ASSET_SERIAL, trs2_asset),
                            cell_trs_zhu_get(trs2_zhu),
                            cell_trs_sat_pay(trs2_sat),
                            cell_trs_dia_get(trs2_dia as u32),
                            cell_trs_asset_pay(ASSET_SERIAL, trs2_asset),
                        ],
                    ),
                ],
            },
            TestStep::MintBlock {
                description: "Mint bidirectional TEX settlement tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after bidirectional TEX settlement tx".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Run TEX condition-only tx to auto-check exact bidirectional final balances".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_tex(
                        PWD_C,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_eq(c_final_zhu),
                            cell_cond_sat_eq(c_final_sat),
                            cell_cond_dia_eq(c_final_dia),
                            cell_cond_asset_eq(ASSET_SERIAL, c_final_asset),
                        ],
                    ),
                    act_tex(
                        PWD_D,
                        vec![
                            cell_cond_height_at_least(1),
                            cell_cond_zhu_eq(d_final_zhu),
                            cell_cond_sat_eq(d_final_sat),
                            cell_cond_dia_eq(d_final_dia),
                            cell_cond_asset_eq(ASSET_SERIAL, d_final_asset),
                        ],
                    ),
                ],
            },
            TestStep::MintBlock {
                description: "Mint final bidirectional TEX condition-check tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after final bidirectional TEX condition-check tx".to_string(),
            },
            make_balance_assert(&addr_c, "sat", c_final_sat),
            make_balance_assert(&addr_d, "sat", d_final_sat),
            make_balance_assert(&addr_c, "hacd", c_final_dia),
            make_balance_assert(&addr_d, "hacd", d_final_dia),
            make_balance_assert(&addr_c, "asset:1001", c_final_asset),
            make_balance_assert(&addr_d, "asset:1001", d_final_asset),
            TestStep::SubmitTransaction {
                description: "Fund cleanup fee for accounts C and D".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_hac_to(&addr_c, TEX_HAC_FEE_BUFFER_ZHU),
                    act_hac_to(&addr_d, TEX_HAC_FEE_BUFFER_ZHU),
                ],
            },
            TestStep::MintBlock {
                description: "Mint cleanup-fee funding tx for 6.5.2".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after cleanup-fee funding for 6.5.2".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Cleanup: return NXNUNV to main test account".to_string(),
                password: PWD_D.to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_dia_to(&addr_main, "NXNUNV")],
            },
            TestStep::MintBlock {
                description: "Mint HACD cleanup tx for NXNUNV".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after HACD cleanup for NXNUNV".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Cleanup: return EMZNEA to main test account".to_string(),
                password: PWD_C.to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_dia_to(&addr_main, "EMZNEA")],
            },
            TestStep::MintBlock {
                description: "Mint HACD cleanup tx for EMZNEA".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after HACD cleanup for EMZNEA".to_string(),
            },
        ],
    }));

    const PWD_E: &str = "tex_settle_mismatch_e_653";
    const PWD_F: &str = "tex_settle_mismatch_f_653";
    let addr_e = addr(PWD_E);
    let addr_f = addr(PWD_F);

    let e_init_zhu = TEX_HAC_FEE_BUFFER_ZHU + 10_000_000u64;
    let e_init_sat = 300u64;
    let e_init_asset = 200u64;
    let f_init_zhu = 5_000_000u64;
    let f_init_sat = 100u64;
    let f_init_asset = 50u64;

    let bad_trs_zhu = 1_000_000u64;
    let bad_trs_sat = 20u64;
    let bad_trs_asset = 30u64;

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.5.3",
            "TexCellAct settlement mismatch fails",
            "TEX ledger coin/asset must net to zero in one tx; missing one side of HACD settlement should fail",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![],
        steps: vec![
            TestStep::MintBlockDrain {
                description: "Pre-drain txpool before TEX mismatch test".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Fund mismatch test accounts".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_hac_to(&addr_e, e_init_zhu),
                    act_hac_to(&addr_f, f_init_zhu),
                    act_sat_to(&addr_e, e_init_sat),
                    act_sat_to(&addr_f, f_init_sat),
                    act_dia_to(&addr_e, "ZBKXZK"),
                    act_asset_to(&addr_e, ASSET_SERIAL, e_init_asset),
                    act_asset_to(&addr_f, ASSET_SERIAL, f_init_asset),
                ],
            },
            TestStep::MintBlock {
                description: "Mint mismatch funding tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after mismatch funding".to_string(),
            },
            TestStep::ExpectStepFailure {
                description: "Submit mismatch TEX tx (missing opposite HACD get cell, expected fail)".to_string(),
                error_contains: None,
                step: Box::new(TestStep::SubmitTransaction {
                    description: "Submit mismatch TEX tx (missing opposite HACD get cell, expected fail)".to_string(),
                    password: "123457".to_string(),
                    fee: TX_FEE.to_string(),
                    gas_max: 0,
                    actions: vec![
                        act_tex(
                            PWD_E,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_cond_zhu_at_least(bad_trs_zhu),
                                cell_cond_sat_at_least(bad_trs_sat),
                                cell_cond_dia_at_least(1),
                                cell_cond_asset_at_least(ASSET_SERIAL, bad_trs_asset),
                                cell_trs_zhu_pay(bad_trs_zhu),
                                cell_trs_sat_pay(bad_trs_sat),
                                cell_trs_dia_pay("ZBKXZK"),
                                cell_trs_asset_pay(ASSET_SERIAL, bad_trs_asset),
                            ],
                        ),
                        act_tex(
                            PWD_F,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_trs_zhu_get(bad_trs_zhu),
                                cell_trs_sat_get(bad_trs_sat),
                                cell_trs_asset_get(ASSET_SERIAL, bad_trs_asset),
                            ],
                        ),
                    ],
                }),
            },
            make_balance_assert(&addr_e, "hacd", 1),
            make_balance_assert(&addr_f, "hacd", 0),
            TestStep::SubmitTransaction {
                description: "Cleanup: return ZBKXZK after mismatch rollback check".to_string(),
                password: PWD_E.to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_dia_to(&addr_main, "ZBKXZK")],
            },
            TestStep::MintBlock {
                description: "Mint HACD cleanup tx for 6.5.3".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after HACD cleanup for 6.5.3".to_string(),
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "6.5.4",
            "TexCellAct cleanup returns VNTMXX",
            "Return VNTMXX from an isolated account back to main account to keep later suites isolated",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::MintBlockDrain {
                description: "Pre-drain txpool before 6.5.4 cleanup".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Fund independent cleanup account with VNTMXX".to_string(),
                password: "123457".to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![
                    act_hac_to(&addr_e, TEX_HAC_FEE_BUFFER_ZHU),
                    act_dia_to(&addr_e, "VNTMXX"),
                ],
            },
            TestStep::MintBlock {
                description: "Mint cleanup funding tx for 6.5.4".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after cleanup funding for 6.5.4".to_string(),
            },
            TestStep::SubmitTransaction {
                description: "Return VNTMXX to main test account".to_string(),
                password: PWD_E.to_string(),
                fee: TX_FEE.to_string(),
                gas_max: 0,
                actions: vec![act_dia_to(&addr_main, "VNTMXX")],
            },
            TestStep::MintBlock {
                description: "Mint cleanup tx for VNTMXX".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after cleanup tx for VNTMXX".to_string(),
            },
            make_balance_assert(&addr_e, "diamond", 0),
        ],
    }));
}
