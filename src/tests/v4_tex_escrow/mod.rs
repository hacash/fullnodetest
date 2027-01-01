use crate::testing::diamonds;
use crate::testing::*;
use field::Address;
use sys::Account;

const MAIN_PWD: &str = "123457";
const FEE: &str = "1:248";
const HIGH_FEE: &str = "4:248";
const GAS: u8 = 96;
const ASSET_SERIAL: u64 = 1001;
const FEE_BUFFER_ZHU: u64 = 200_000_000_000;

fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).unwrap();
    Address::from(*acc.address()).to_readable()
}

fn metadata(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Transfer,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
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

fn cell_cond_sat_eq(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 16, "satoshi": sat })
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

fn submit(description: &str, password: &str, fee: &str, actions: Vec<ActionData>) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: password.to_string(),
        fee: fee.to_string(),
        gas_max: 0,
        actions,
    }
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
            .map(|(lib, key)| (lib.to_string(), key.to_string()))
            .collect(),
        fit_body,
    }
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn drain(description: &str) -> TestStep {
    TestStep::MintBlockDrain {
        description: description.to_string(),
    }
}

fn verify_tx_success(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxSuccess,
    }
}

fn verify_tx_failure(description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::TxFailure {
            error_contains: None,
        },
    }
}

fn verify_return(description: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    }
}

fn sandbox(contract_key: &str, function: &str, params: &str, description: &str) -> TestStep {
    TestStep::SandboxCall {
        description: description.to_string(),
        contract_key: contract_key.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    }
}

fn balance(address: &str, asset: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!(
            "Verify {} {} balance = {}",
            address,
            asset,
            expected.to_string()
        ),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn deploy_escrow_steps() -> Vec<TestStep> {
    vec![
        drain("Pre-drain before Escrow deploy"),
        TestStep::DeployContract {
            contract_name: "Escrow".to_string(),
            description: "Deploy Escrow contract".to_string(),
            gas_max: None,
        },
        mint("Mint Escrow deployment"),
        drain("Drain after Escrow deployment"),
    ]
}

fn funding_steps(actions: Vec<ActionData>, description: &str) -> Vec<TestStep> {
    submit_mint_steps(MAIN_PWD, actions, description)
}

fn submit_mint_steps(password: &str, actions: Vec<ActionData>, description: &str) -> Vec<TestStep> {
    vec![
        drain(&format!("Pre-drain before {}", description)),
        submit(description, password, FEE, actions),
        mint(&format!("Mint {}", description)),
        verify_tx_success(&format!("{} succeeded", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn register_flow_tex_escrow_settle(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const BUYER_PWD: &str = "v4_tex_escrow_flow_buyer";
    const SELLER_PWD: &str = "v4_tex_escrow_flow_seller";
    const ESCROW_PWD: &str = "v4_tex_escrow_flow_account";
    const ARBITER_PWD: &str = "v4_tex_escrow_flow_arbiter";
    const COUNTER_PWD: &str = "v4_tex_escrow_flow_counterparty";

    let buyer = addr(BUYER_PWD);
    let seller = addr(SELLER_PWD);
    let escrow = addr(ESCROW_PWD);
    let arbiter = addr(ARBITER_PWD);
    let counterparty = addr(COUNTER_PWD);

    let contract_zhu = 6_000_000u64;
    let escrow_hac_lock = 50_000_000u64;
    let release_zhu = 20_000_000u64;
    let counter_sat = 250u64;
    let escrow_asset_lock = 900u64;
    let asset_release = 500u64;

    let mut steps = deploy_escrow_steps();
    steps.extend(funding_steps(
        vec![
            act_hac_to(&buyer, FEE_BUFFER_ZHU + contract_zhu + escrow_hac_lock),
            act_hac_to(&seller, FEE_BUFFER_ZHU),
            act_hac_to(&arbiter, FEE_BUFFER_ZHU),
            act_hac_to(&counterparty, FEE_BUFFER_ZHU),
            act_sat_to(&counterparty, counter_sat),
            act_dia_to(&seller, dia),
            act_asset_to(&seller, ASSET_SERIAL, escrow_asset_lock),
        ],
        "Fund V4 TEX escrow participants",
    ));

    steps.push(call_fitsh(
        "Buyer creates HAC-backed Escrow contract record",
        BUYER_PWD,
        vec![("E", "Escrow")],
        format!(
            r#"
E.create({seller}, 10 as u64, {contract_zhu} as u64)
var pool = address_ptr(1)
transfer_hac_to(pool, zhu_to_hac({contract_zhu} as u64))
return 0
"#
        ),
    ));
    steps.push(mint("Mint Escrow create"));
    steps.push(verify_tx_success("Escrow create tx succeeded"));
    steps.push(drain("Drain after Escrow create"));
    steps.push(sandbox(
        "Escrow",
        "get_escrow_count",
        "",
        "Escrow count after buyer lock",
    ));
    steps.push(verify_return("Escrow count is 1", 1));
    steps.push(sandbox(
        "Escrow",
        "get_escrow_status",
        "0:u64",
        "Escrow status after buyer lock",
    ));
    steps.push(verify_return("Escrow status is Created", 1));
    steps.push(sandbox(
        "Escrow",
        "get_escrow_amount",
        "0:u64",
        "Escrow HAC amount after buyer lock",
    ));
    steps.push(verify_return("Escrow amount is recorded", contract_zhu));
    steps.push(balance("{{Escrow}}", "hac", "6:246"));

    steps.extend(submit_mint_steps(
        BUYER_PWD,
        vec![act_hac_to(&escrow, escrow_hac_lock)],
        "Buyer locks release HAC into TEX escrow account",
    ));
    steps.extend(submit_mint_steps(
        SELLER_PWD,
        vec![
            act_dia_to(&escrow, dia),
            act_asset_to(&escrow, ASSET_SERIAL, escrow_asset_lock),
        ],
        "Seller locks HACD and Asset into TEX escrow account",
    ));
    steps.push(balance(&escrow, "hac", "5:247"));
    steps.push(balance(&escrow, "hacd", 1));
    steps.push(balance(&escrow, "asset:1001", escrow_asset_lock));
    steps.push(balance(&counterparty, "sat", counter_sat));

    steps.push(expect_step_failure(
        "Unbalanced TEX release is rejected before any balance changes commit",
        submit(
            "Submit unbalanced release: seller gets one satoshi too much",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    ESCROW_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_zhu_at_least(release_zhu),
                        cell_cond_dia_at_least(1),
                        cell_cond_asset_at_least(ASSET_SERIAL, asset_release),
                        cell_trs_zhu_pay(release_zhu),
                        cell_trs_dia_pay(dia),
                        cell_trs_asset_pay(ASSET_SERIAL, asset_release),
                    ],
                ),
                act_tex(
                    SELLER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_trs_zhu_get(release_zhu),
                        cell_trs_sat_get(counter_sat + 1),
                    ],
                ),
                act_tex(
                    BUYER_PWD,
                    vec![cell_cond_height_at_least(1), cell_trs_dia_get(1)],
                ),
                act_tex(
                    COUNTER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_sat_at_least(counter_sat),
                        cell_trs_sat_pay(counter_sat),
                        cell_trs_asset_get(ASSET_SERIAL, asset_release),
                    ],
                ),
                act_tex(
                    ARBITER_PWD,
                    vec![cell_cond_height_at_least(1), cell_cond_zhu_at_least(1)],
                ),
            ],
        ),
        Some("coin settlement check failed"),
    ));
    steps.push(drain("Drain after failed unbalanced TEX release"));
    steps.push(balance(&escrow, "hacd", 1));
    steps.push(balance(&escrow, "asset:1001", escrow_asset_lock));
    steps.push(balance(&seller, "sat", 0));
    steps.push(balance(&counterparty, "sat", counter_sat));

    steps.push(submit(
        "Submit corrected arbiter co-signed multi-asset TEX release",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                ESCROW_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_zhu_at_least(release_zhu),
                    cell_cond_dia_at_least(1),
                    cell_cond_asset_at_least(ASSET_SERIAL, asset_release),
                    cell_trs_zhu_pay(release_zhu),
                    cell_trs_dia_pay(dia),
                    cell_trs_asset_pay(ASSET_SERIAL, asset_release),
                ],
            ),
            act_tex(
                SELLER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_zhu_get(release_zhu),
                    cell_trs_sat_get(counter_sat),
                ],
            ),
            act_tex(
                BUYER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_dia_get(1)],
            ),
            act_tex(
                COUNTER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(counter_sat),
                    cell_trs_sat_pay(counter_sat),
                    cell_trs_asset_get(ASSET_SERIAL, asset_release),
                ],
            ),
            act_tex(
                ARBITER_PWD,
                vec![cell_cond_height_at_least(1), cell_cond_zhu_at_least(1)],
            ),
        ],
    ));
    steps.push(mint("Mint corrected TEX release"));
    steps.push(drain("Drain after corrected TEX release"));
    steps.push(balance(&escrow, "hac", "3:247"));
    steps.push(balance(&escrow, "hacd", 0));
    steps.push(balance(
        &escrow,
        "asset:1001",
        escrow_asset_lock - asset_release,
    ));
    steps.push(balance(&buyer, "hacd", 1));
    steps.push(balance(&seller, "sat", counter_sat));
    steps.push(balance(&counterparty, "sat", 0));
    steps.push(balance(&counterparty, "asset:1001", asset_release));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.FLOW.TEX.ESCROW.SETTLE",
            "TEX escrow multi-asset settlement",
            "Buyer locks HAC, seller locks HACD/Asset, an unbalanced arbiter co-signed TEX release rolls back, then the corrected HAC/HACD/SAT/Asset settlement releases atomically",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source("Escrow", &escrow_contract())],
        steps,
    }));
}

fn register_atomic_last_cell_failure(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v4_tex_atomic_payer";
    const RECEIVER_PWD: &str = "v4_tex_atomic_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&payer, FEE_BUFFER_ZHU),
            act_hac_to(&receiver, FEE_BUFFER_ZHU),
            act_sat_to(&payer, 100),
            act_asset_to(&payer, ASSET_SERIAL, 20),
        ],
        "Fund V4 TEX atomic accounts",
    );
    steps.push(expect_step_failure(
        "Last-cell TEX failure is rejected before balance checks",
        submit(
            "Submit TEX where the last cell fails after prior pay cells",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    PAYER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_sat_at_least(10),
                        cell_cond_asset_at_least(ASSET_SERIAL, 10),
                        cell_trs_sat_pay(10),
                        cell_trs_asset_pay(ASSET_SERIAL, 10),
                        cell_cond_sat_eq(999),
                    ],
                ),
                act_tex(
                    RECEIVER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_trs_sat_get(10),
                        cell_trs_asset_get(ASSET_SERIAL, 10),
                    ],
                ),
            ],
        ),
        None,
    ));
    steps.push(verify_tx_failure("Last TEX cell failure rejected whole tx"));
    steps.push(drain("Drain after atomic rollback probe"));
    steps.push(balance(&payer, "sat", 100));
    steps.push(balance(&payer, "asset:1001", 20));
    steps.push(balance(&receiver, "sat", 0));
    steps.push(balance(&receiver, "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.ATOMIC.1",
            "TEX last-cell failure is atomic",
            "Multiple prior pay cells execute before a final impossible condition; all SAT/Asset movement must roll back",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_duplicate_input_failure(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const OWNER_PWD: &str = "v4_tex_dup_owner";
    const RECEIVER_PWD: &str = "v4_tex_dup_receiver";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_hac_to(&receiver, FEE_BUFFER_ZHU),
            act_dia_to(&owner, dia),
        ],
        "Fund V4 TEX duplicate diamond accounts",
    );
    steps.push(expect_step_failure(
        "Duplicate HACD input TEX is rejected before balance checks",
        submit(
            "Submit duplicate TEX actions that both spend the same diamond",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    OWNER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_dia_at_least(1),
                        cell_trs_dia_pay(dia),
                    ],
                ),
                act_tex(
                    OWNER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_dia_at_least(1),
                        cell_trs_dia_pay(dia),
                    ],
                ),
                act_tex(
                    RECEIVER_PWD,
                    vec![cell_cond_height_at_least(1), cell_trs_dia_get(2)],
                ),
            ],
        ),
        None,
    ));
    steps.push(verify_tx_failure(
        "Duplicate diamond spend failed atomically",
    ));
    steps.push(drain("Drain after duplicate diamond failure"));
    steps.push(balance(&owner, "hacd", 1));
    steps.push(balance(&receiver, "hacd", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.DUP.1",
            "TEX duplicate input is rejected",
            "Two TEX actions signed by the same owner both reference one HACD; duplicate signature/action must not double-spend",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_mismatch_failure(registry: &mut TestRegistry) {
    const A_PWD: &str = "v4_tex_mismatch_a";
    const B_PWD: &str = "v4_tex_mismatch_b";
    let a = addr(A_PWD);
    let b = addr(B_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&a, FEE_BUFFER_ZHU + 2_000_000),
            act_hac_to(&b, FEE_BUFFER_ZHU),
            act_sat_to(&a, 40),
            act_asset_to(&a, ASSET_SERIAL, 30),
        ],
        "Fund V4 TEX mismatch accounts",
    );
    steps.push(expect_step_failure(
        "Mixed-asset mismatch TEX is rejected before balance checks",
        submit(
            "Submit mixed HAC/SAT/HACD/Asset mismatch TEX tx",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    A_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_zhu_at_least(2_000_000),
                        cell_cond_sat_at_least(20),
                        cell_cond_asset_at_least(ASSET_SERIAL, 10),
                        cell_trs_zhu_pay(2_000_000),
                        cell_trs_sat_pay(20),
                        cell_trs_asset_pay(ASSET_SERIAL, 10),
                    ],
                ),
                act_tex(
                    B_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_trs_zhu_get(2_000_000),
                        cell_trs_sat_get(20),
                        cell_trs_asset_get(ASSET_SERIAL, 10),
                        cell_trs_dia_get(1),
                    ],
                ),
            ],
        ),
        None,
    ));
    steps.push(verify_tx_failure("Mixed asset mismatch failed atomically"));
    steps.push(drain("Drain after mixed mismatch failure"));
    steps.push(balance(&a, "sat", 40));
    steps.push(balance(&a, "asset:1001", 30));
    steps.push(balance(&b, "sat", 0));
    steps.push(balance(&b, "asset:1001", 0));
    steps.push(balance(&b, "hacd", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.MISMATCH.1",
            "TEX mixed-asset imbalance is rejected",
            "HAC/SAT/Asset pay cells are balanced, but the receiver mints an unmatched HACD get cell; whole tx rolls back",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_zero_amount_rejection(registry: &mut TestRegistry) {
    const A_PWD: &str = "v4_tex_zero_a";
    const B_PWD: &str = "v4_tex_zero_b";
    let a = addr(A_PWD);
    let b = addr(B_PWD);

    let mut steps = funding_steps(
        vec![act_hac_to(&a, FEE_BUFFER_ZHU), act_sat_to(&a, 25)],
        "Fund TEX zero sender so rejection reason is the zero cell",
    );
    steps.push(balance(&a, "sat", 25));
    steps.push(balance(&b, "sat", 0));
    steps.push(expect_step_failure(
        "Zero-amount TEX SAT cell is rejected",
        submit(
            "Submit zero-amount TEX SAT cell",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    A_PWD,
                    vec![cell_cond_height_at_least(1), cell_trs_sat_pay(0)],
                ),
                act_tex(
                    B_PWD,
                    vec![cell_cond_height_at_least(1), cell_trs_sat_get(0)],
                ),
            ],
        ),
        None,
    ));
    steps.push(drain("Drain after zero-amount TEX rejection"));
    steps.push(balance(&a, "sat", 25));
    steps.push(balance(&b, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.ZERO.1",
            "TEX zero-amount cell is rejected",
            "Current fullnodedev Fold64/AssetAmt rules should reject a zero amount cell at admission",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_same_block_order_competition(registry: &mut TestRegistry) {
    const OWNER_PWD: &str = "v4_tex_order_owner";
    const FIRST_PWD: &str = "v4_tex_order_first";
    const SECOND_PWD: &str = "v4_tex_order_second";
    let owner = addr(OWNER_PWD);
    let first = addr(FIRST_PWD);
    let second = addr(SECOND_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_hac_to(&first, FEE_BUFFER_ZHU),
            act_hac_to(&second, FEE_BUFFER_ZHU),
            act_sat_to(&owner, 100),
        ],
        "Fund V4 TEX order competition accounts",
    );
    steps.push(submit(
        "Submit higher-fee TEX spender for same-block competition",
        MAIN_PWD,
        HIGH_FEE,
        vec![
            act_tex(
                OWNER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(60),
                    cell_trs_sat_pay(60),
                ],
            ),
            act_tex(
                FIRST_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(60)],
            ),
        ],
    ));
    steps.push(submit(
        "Submit lower-fee TEX spender competing for the same SAT",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                OWNER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(60),
                    cell_trs_sat_pay(60),
                ],
            ),
            act_tex(
                SECOND_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(60)],
            ),
        ],
    ));
    steps.push(mint("Mint same-block TEX competition"));
    steps.push(drain("Drain after same-block TEX competition"));
    steps.push(TestStep::Verify {
        description: "The higher fee transaction won the shared balance".into(),
        assertion: Assertion::SubmittedTxMined { offset_from_end: 1 },
    });
    steps.push(TestStep::Verify {
        description: "The competing spend must be absent from the chain".into(),
        assertion: Assertion::SubmittedTxNotMined { offset_from_end: 0 },
    });
    steps.push(balance(&owner, "sat", 40));
    steps.push(balance(&first, "sat", 60));
    steps.push(balance(&second, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.ORDER.1",
            "Same-block TEX competition is deterministic",
            "Two same-block TEX txs compete for the same SAT balance; higher-fee first spender wins and the loser leaves no dirty write",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_signer_failure(registry: &mut TestRegistry) {
    const OWNER_PWD: &str = "v4_tex_signer_owner";
    const RECEIVER_PWD: &str = "v4_tex_signer_receiver";
    const WRONG_PWD: &str = "v4_tex_signer_wrong";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);
    let wrong = addr(WRONG_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_hac_to(&receiver, FEE_BUFFER_ZHU),
            act_hac_to(&wrong, FEE_BUFFER_ZHU),
            act_sat_to(&owner, 100),
        ],
        "Fund V4 TEX signer accounts",
    );
    steps.push(submit(
        "Submit duplicate signer action that should not add signing weight",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                OWNER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(25),
                    cell_trs_sat_pay(25),
                ],
            ),
            act_tex(OWNER_PWD, vec![cell_cond_height_at_least(1)]),
            act_tex(
                RECEIVER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(25)],
            ),
        ],
    ));
    steps.push(mint("Mint duplicate signer TEX tx"));
    steps.push(verify_tx_success(
        "Duplicate signer condition-only action did not change settlement weight",
    ));
    steps.push(drain("Drain after duplicate signer TEX tx"));
    steps.push(balance(&owner, "sat", 75));
    steps.push(balance(&receiver, "sat", 25));
    steps.push(expect_step_failure(
        "Wrong-signer TEX spend is rejected before final balance checks",
        submit(
            "Submit TEX action signed by the wrong asset owner",
            MAIN_PWD,
            FEE,
            vec![
                act_tex(
                    WRONG_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_cond_sat_at_least(1),
                        cell_trs_sat_pay(1),
                    ],
                ),
                act_tex(
                    RECEIVER_PWD,
                    vec![cell_cond_height_at_least(1), cell_trs_sat_get(1)],
                ),
            ],
        ),
        None,
    ));
    steps.push(verify_tx_failure(
        "Wrong signer cannot spend missing SAT owner balance",
    ));
    steps.push(drain("Drain after wrong-signer TEX tx"));
    steps.push(balance(&owner, "sat", 75));
    steps.push(balance(&receiver, "sat", 25));
    steps.push(balance(&wrong, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V4.TEX.SIGNER.1",
            "TEX signer rules are strict",
            "Duplicate signer action succeeds without extra authority, then a wrong signer cannot spend assets owned by another address",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_flow_tex_escrow_settle(registry);
    register_atomic_last_cell_failure(registry);
    register_duplicate_input_failure(registry);
    register_mismatch_failure(registry);
    register_zero_amount_rejection(registry);
    register_same_block_order_competition(registry);
    register_signer_failure(registry);
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 7] = [
        "V4.FLOW.TEX.ESCROW.SETTLE",
        "V4.TEX.ATOMIC.1",
        "V4.TEX.DUP.1",
        "V4.TEX.MISMATCH.1",
        "V4.TEX.ZERO.1",
        "V4.TEX.ORDER.1",
        "V4.TEX.SIGNER.1",
    ];

    #[test]
    fn registers_expected_v4_tex_escrow_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }

    #[test]
    fn escrow_fitsh_source_compiles() {
        if let Err(err) = crate::testing::compile_fitsh_contract(&escrow_contract()) {
            panic!("escrow contract should compile: {:?}", err);
        }
    }
}
