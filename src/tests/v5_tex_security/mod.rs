use crate::testing::diamonds;
use crate::testing::*;
use field::Address;
use sys::Account;

const MAIN_PWD: &str = "123457";
const FEE: &str = "1:248";
const HIGH_FEE: &str = "4:248";
const ASSET_SERIAL: u64 = 1001;
const FEE_BUFFER_ZHU: u64 = 10_000_000_000;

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
        35,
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

fn cell_cond_zhu_eq(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 13, "haczhu": zhu })
}

fn cell_cond_sat_at_least(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 15, "satoshi": sat })
}

fn cell_cond_sat_eq(sat: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 16, "satoshi": sat })
}

fn cell_cond_dia_at_least(dia: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 18, "diamond": dia })
}

fn cell_cond_asset_at_least(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 21, "serial": serial, "amount": amount })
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

fn expect_step_failure(
    description: &str,
    step: TestStep,
    error_contains: Option<&str>,
) -> TestStep {
    TestStep::ExpectStepFailure {
        description: description.to_string(),
        error_contains: error_contains.map(str::to_string),
        step: Box::new(step),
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

fn submitted_tx_mined(offset_from_end: usize, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::SubmittedTxMined { offset_from_end },
    }
}

fn submitted_tx_not_mined(offset_from_end: usize, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::SubmittedTxNotMined { offset_from_end },
    }
}

fn recent_txs_mined(count: usize, same_block: bool, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::RecentTxsMined { count, same_block },
    }
}

fn recent_txs_in_block_order(count: usize, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::RecentTxsInBlockOrder {
            count,
            block_height: None,
        },
    }
}

fn funding_steps(actions: Vec<ActionData>, description: &str) -> Vec<TestStep> {
    vec![
        drain(&format!("Pre-drain before {}", description)),
        submit(description, MAIN_PWD, FEE, actions),
        mint(&format!("Mint {}", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn bad_tex_steps(description: &str, actions: Vec<ActionData>) -> Vec<TestStep> {
    vec![
        expect_step_failure(
            description,
            submit(description, MAIN_PWD, FEE, actions),
            None,
        ),
        drain(&format!("Drain after {}", description)),
    ]
}

fn hac_condition_check_steps(description: &str, checks: Vec<(&'static str, u64)>) -> Vec<TestStep> {
    let actions = checks
        .into_iter()
        .map(|(password, zhu)| {
            act_tex(
                password,
                vec![cell_cond_height_at_least(1), cell_cond_zhu_eq(zhu)],
            )
        })
        .collect();
    vec![
        submit(description, MAIN_PWD, FEE, actions),
        mint(&format!("Mint {}", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn register_atomic_last_cell_failure(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v5_tex_atomic_last_payer";
    const RECEIVER_PWD: &str = "v5_tex_atomic_last_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&payer, FEE_BUFFER_ZHU),
            act_sat_to(&payer, 100),
            act_asset_to(&payer, ASSET_SERIAL, 20),
        ],
        "Fund V5 TEX last-cell atomic accounts",
    );
    steps.extend(bad_tex_steps(
        "Submit TEX whose final cell fails after SAT and Asset pay cells",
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
    ));
    steps.push(balance(&payer, "sat", 100));
    steps.push(balance(&payer, "asset:1001", 20));
    steps.push(balance(&receiver, "sat", 0));
    steps.push(balance(&receiver, "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ATOMIC.CELL_LAST_FAIL.1",
            "TEX final-cell failure rolls back earlier cells",
            "A final impossible SAT condition follows successful SAT/Asset pay cells; no partial settlement may survive",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_atomic_middle_failure(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v5_tex_atomic_middle_payer";
    const RECEIVER_PWD: &str = "v5_tex_atomic_middle_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&payer, FEE_BUFFER_ZHU),
            act_sat_to(&payer, 100),
            act_asset_to(&payer, ASSET_SERIAL, 20),
        ],
        "Fund V5 TEX middle-cell atomic accounts",
    );
    steps.extend(bad_tex_steps(
        "Submit TEX whose middle cell fails before a later Asset pay cell",
        vec![
            act_tex(
                PAYER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(10),
                    cell_trs_sat_pay(10),
                    cell_cond_sat_eq(999),
                    cell_trs_asset_pay(ASSET_SERIAL, 10),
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
    ));
    steps.push(balance(&payer, "sat", 100));
    steps.push(balance(&payer, "asset:1001", 20));
    steps.push(balance(&receiver, "sat", 0));
    steps.push(balance(&receiver, "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ATOMIC.MIDDLE_FAIL.1",
            "TEX middle-cell failure stops later effects",
            "A middle impossible condition follows a SAT pay and precedes an Asset pay; neither early nor later effects may persist",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_duplicate_hacd_input(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const OWNER_PWD: &str = "v5_tex_dup_hacd_owner";
    const RECEIVER_PWD: &str = "v5_tex_dup_hacd_receiver";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![act_hac_to(&owner, FEE_BUFFER_ZHU), act_dia_to(&owner, dia)],
        "Fund V5 TEX duplicate-HACD owner",
    );
    steps.extend(bad_tex_steps(
        "Submit two TEX pay actions that both reference the same diamond name",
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
    ));
    steps.push(balance(&owner, "hacd", 1));
    steps.push(balance(&receiver, "hacd", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.DUP.INPUT.HACD.1",
            "TEX rejects duplicate HACD input",
            "Two pay cells reference the same explicit diamond name and a receiver asks for two diamonds; owner must retain the diamond",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_duplicate_asset_input(registry: &mut TestRegistry) {
    const OWNER_PWD: &str = "v5_tex_dup_asset_owner";
    const RECEIVER_PWD: &str = "v5_tex_dup_asset_receiver";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_asset_to(&owner, ASSET_SERIAL, 100),
        ],
        "Fund V5 TEX duplicate-Asset owner",
    );
    steps.extend(bad_tex_steps(
        "Submit aggregate Asset pays that exceed the owner's balance",
        vec![
            act_tex(
                OWNER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_asset_at_least(ASSET_SERIAL, 60),
                    cell_trs_asset_pay(ASSET_SERIAL, 60),
                    cell_trs_asset_pay(ASSET_SERIAL, 60),
                ],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_asset_get(ASSET_SERIAL, 120),
                ],
            ),
        ],
    ));
    steps.push(balance(&owner, "asset:1001", 100));
    steps.push(balance(&receiver, "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.DUP.INPUT.ASSET.1",
            "TEX rejects aggregate duplicate Asset consumption",
            "Asset pay cells pass an initial balance check but the aggregate spend exceeds available balance; no underflow or partial credit may remain",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_hac_get_mismatch(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v5_tex_hac_mismatch_payer";
    const RECEIVER_PWD: &str = "v5_tex_hac_mismatch_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let init_zhu = 1_000_000u64;
    let pay_zhu = 100_000u64;
    let wrong_get_zhu = 99_999u64;

    let mut steps = funding_steps(
        vec![act_hac_to(&payer, init_zhu)],
        "Fund V5 TEX HAC mismatch payer",
    );
    steps.extend(bad_tex_steps(
        "Submit HAC pay/get mismatch with one zhu missing on the get side",
        vec![
            act_tex(
                PAYER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_zhu_at_least(pay_zhu),
                    cell_trs_zhu_pay(pay_zhu),
                ],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_zhu_get(wrong_get_zhu),
                ],
            ),
        ],
    ));
    steps.extend(hac_condition_check_steps(
        "Check payer HAC is unchanged after mismatch",
        vec![(PAYER_PWD, init_zhu)],
    ));
    steps.push(balance(&receiver, "hac", "0:0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.COND.GET.MISMATCH.1",
            "TEX rejects unbalanced HAC pay/get",
            "HAC pay and get differ by one zhu; settlement must fail without dust residue",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_type_mix_mismatch(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v5_tex_type_mix_payer";
    const RECEIVER_PWD: &str = "v5_tex_type_mix_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let init_zhu = 1_000_000u64;
    let amount = 50_000u64;

    let mut steps = funding_steps(
        vec![act_hac_to(&payer, init_zhu)],
        "Fund V5 TEX type-mix payer",
    );
    steps.extend(bad_tex_steps(
        "Submit TEX that pays HAC but gets same numeric amount as SAT",
        vec![
            act_tex(
                PAYER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_zhu_at_least(amount),
                    cell_trs_zhu_pay(amount),
                ],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(amount)],
            ),
        ],
    ));
    steps.extend(hac_condition_check_steps(
        "Check HAC payer is unchanged after type mismatch",
        vec![(PAYER_PWD, init_zhu)],
    ));
    steps.push(balance(&receiver, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.COND.TYPE_MIX.1",
            "TEX does not cross-settle HAC and SAT",
            "A HAC pay and same-number SAT get must not net out across asset classes",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_zero_amount_rejection(registry: &mut TestRegistry) {
    const A_PWD: &str = "v5_tex_zero_a";
    const B_PWD: &str = "v5_tex_zero_b";

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ZERO.CELL.1",
            "TEX rejects zero amount transfer cells",
            "SAT/HAC/Asset zero pay/get cells should be rejected during build or execution rather than creating no-op authority",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            expect_step_failure(
                "Submit zero SAT/HAC/Asset TEX cells",
                submit(
                    "Submit zero SAT/HAC/Asset TEX cells",
                    MAIN_PWD,
                    FEE,
                    vec![
                        act_tex(
                            A_PWD,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_trs_zhu_pay(0),
                                cell_trs_sat_pay(0),
                                cell_trs_asset_pay(ASSET_SERIAL, 0),
                            ],
                        ),
                        act_tex(
                            B_PWD,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_trs_zhu_get(0),
                                cell_trs_sat_get(0),
                                cell_trs_asset_get(ASSET_SERIAL, 0),
                            ],
                        ),
                    ],
                ),
                None,
            ),
            drain("Drain after zero-cell TEX rejection probe"),
        ],
    }));
}

fn register_max_amount_rejection(registry: &mut TestRegistry) {
    const A_PWD: &str = "v5_tex_max_a";
    const B_PWD: &str = "v5_tex_max_b";

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.MAX.AMOUNT.1",
            "TEX rejects max amount overflow probes safely",
            "u64::MAX SAT and Asset transfer cells should fail safely without panic, underflow, or wraparound",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            expect_step_failure(
                "Submit max SAT/Asset TEX amount probe",
                submit(
                    "Submit max SAT/Asset TEX amount probe",
                    MAIN_PWD,
                    FEE,
                    vec![
                        act_tex(
                            A_PWD,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_trs_sat_pay(u64::MAX),
                                cell_trs_asset_pay(ASSET_SERIAL, u64::MAX),
                            ],
                        ),
                        act_tex(
                            B_PWD,
                            vec![
                                cell_cond_height_at_least(1),
                                cell_trs_sat_get(u64::MAX),
                                cell_trs_asset_get(ASSET_SERIAL, u64::MAX),
                            ],
                        ),
                    ],
                ),
                None,
            ),
            drain("Drain after max-amount TEX rejection probe"),
        ],
    }));
}

fn register_duplicate_signer(registry: &mut TestRegistry) {
    const OWNER_PWD: &str = "v5_tex_signer_dup_owner";
    const RECEIVER_PWD: &str = "v5_tex_signer_dup_receiver";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![act_hac_to(&owner, FEE_BUFFER_ZHU), act_sat_to(&owner, 50)],
        "Fund V5 TEX duplicate-signer accounts",
    );
    steps.push(submit(
        "Submit balanced TEX with a duplicate condition-only signer action",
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
    steps.push(mint("Mint duplicate-signer TEX probe"));
    steps.push(drain("Drain after duplicate-signer TEX probe"));
    steps.push(balance(&owner, "sat", 25));
    steps.push(balance(&receiver, "sat", 25));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.SIGNER.DUP.1",
            "Duplicate TEX signer has no extra settlement weight",
            "Repeating the same signer as a condition-only TEX action must not create extra pay/get credit",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_wrong_owner(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const OWNER_PWD: &str = "v5_tex_wrong_owner_true_owner";
    const WRONG_PWD: &str = "v5_tex_wrong_owner_wrong_signer";
    const RECEIVER_PWD: &str = "v5_tex_wrong_owner_receiver";
    let owner = addr(OWNER_PWD);
    let wrong = addr(WRONG_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_hac_to(&wrong, FEE_BUFFER_ZHU),
            act_sat_to(&owner, 80),
            act_asset_to(&owner, ASSET_SERIAL, 40),
            act_dia_to(&owner, dia),
        ],
        "Fund V5 TEX wrong-owner accounts",
    );
    steps.extend(bad_tex_steps(
        "Submit TEX signed by a wrong owner for another account's diamond name",
        vec![
            act_tex(
                WRONG_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_dia_pay(dia)],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_dia_get(1)],
            ),
        ],
    ));
    steps.extend(bad_tex_steps(
        "Submit TEX signed by a wrong owner for SAT/Asset balances held by another account",
        vec![
            act_tex(
                WRONG_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(80),
                    cell_cond_asset_at_least(ASSET_SERIAL, 40),
                    cell_trs_sat_pay(80),
                    cell_trs_asset_pay(ASSET_SERIAL, 40),
                ],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_sat_get(80),
                    cell_trs_asset_get(ASSET_SERIAL, 40),
                ],
            ),
        ],
    ));
    steps.push(balance(&owner, "sat", 80));
    steps.push(balance(&owner, "asset:1001", 40));
    steps.push(balance(&owner, "hacd", 1));
    steps.push(balance(&wrong, "hacd", 0));
    steps.push(balance(&receiver, "hacd", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.SIGNER.WRONG_OWNER.1",
            "Wrong TEX signer cannot spend another owner's HACD",
            "A signer that does not own the explicit diamond name cannot move it, and the true owner's SAT/Asset/HACD balances remain unchanged",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_same_block_conflict(registry: &mut TestRegistry) {
    const OWNER_PWD: &str = "v5_tex_order_owner";
    const FIRST_PWD: &str = "v5_tex_order_first_receiver";
    const SECOND_PWD: &str = "v5_tex_order_second_receiver";
    let owner = addr(OWNER_PWD);
    let first = addr(FIRST_PWD);
    let second = addr(SECOND_PWD);

    let mut steps = funding_steps(
        vec![act_hac_to(&owner, FEE_BUFFER_ZHU), act_sat_to(&owner, 100)],
        "Fund V5 TEX same-block conflict owner",
    );
    steps.push(submit(
        "Submit higher-fee TEX spender for same-block conflict",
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
        "Submit lower-fee TEX spender competing for the same SAT balance",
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
    steps.push(mint("Mint same-block TEX conflict"));
    steps.push(submitted_tx_mined(
        1,
        "Verify high-fee same-block TEX conflict winner mined",
    ));
    steps.push(submitted_tx_not_mined(
        0,
        "Verify low-fee same-block TEX conflict loser did not mine",
    ));
    steps.push(drain("Drain after same-block TEX conflict"));
    steps.push(balance(&owner, "sat", 40));
    steps.push(balance(&first, "sat", 60));
    steps.push(balance(&second, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ORDER.CONFLICT.1",
            "Same-block competing TEX spends do not dirty-write",
            "Two TEX txs compete for the same SAT; the first accepted high-fee spend wins and the loser leaves no receiver credit",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_same_block_order_success(registry: &mut TestRegistry) {
    const OWNER_A_PWD: &str = "v5_tex_order_success_owner_a";
    const OWNER_B_PWD: &str = "v5_tex_order_success_owner_b";
    const RECEIVER_A_PWD: &str = "v5_tex_order_success_receiver_a";
    const RECEIVER_B_PWD: &str = "v5_tex_order_success_receiver_b";
    let owner_a = addr(OWNER_A_PWD);
    let owner_b = addr(OWNER_B_PWD);
    let receiver_a = addr(RECEIVER_A_PWD);
    let receiver_b = addr(RECEIVER_B_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner_a, FEE_BUFFER_ZHU),
            act_hac_to(&owner_b, FEE_BUFFER_ZHU),
            act_sat_to(&owner_a, 70),
            act_sat_to(&owner_b, 90),
        ],
        "Fund V5 TEX same-block order success accounts",
    );
    steps.push(submit(
        "Submit first independent TEX same-block transfer",
        MAIN_PWD,
        HIGH_FEE,
        vec![
            act_tex(
                OWNER_A_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(25),
                    cell_trs_sat_pay(25),
                ],
            ),
            act_tex(
                RECEIVER_A_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(25)],
            ),
        ],
    ));
    steps.push(submit(
        "Submit second independent TEX same-block transfer",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                OWNER_B_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(35),
                    cell_trs_sat_pay(35),
                ],
            ),
            act_tex(
                RECEIVER_B_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(35)],
            ),
        ],
    ));
    steps.push(mint("Mint independent same-block TEX order pair"));
    steps.push(recent_txs_mined(
        2,
        true,
        "Verify independent TEX txs both mined in one block",
    ));
    steps.push(recent_txs_in_block_order(
        2,
        "Verify independent TEX txs appear in block order",
    ));
    steps.push(drain("Drain after independent same-block TEX order pair"));
    steps.push(balance(&owner_a, "sat", 45));
    steps.push(balance(&owner_b, "sat", 55));
    steps.push(balance(&receiver_a, "sat", 25));
    steps.push(balance(&receiver_b, "sat", 35));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ORDER.SAMEBLOCK.1",
            "Independent same-block TEX txs expose mined order",
            "Two independent TEX txs submitted before one mint must both mine in the same block and be observable through debug receipt/block-order assertions",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_escrow_release_refund(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const ESCROW_PWD: &str = "v5_tex_escrow_account";
    const SELLER_PWD: &str = "v5_tex_escrow_seller_release";
    const BUYER_PWD: &str = "v5_tex_escrow_buyer_refund";
    let escrow = addr(ESCROW_PWD);
    let seller = addr(SELLER_PWD);
    let buyer = addr(BUYER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&escrow, FEE_BUFFER_ZHU),
            act_sat_to(&escrow, 100),
            act_asset_to(&escrow, ASSET_SERIAL, 100),
            act_dia_to(&escrow, dia),
        ],
        "Fund V5 TEX escrow release/refund account",
    );
    steps.push(submit(
        "Submit higher-fee escrow release TEX",
        MAIN_PWD,
        HIGH_FEE,
        vec![
            act_tex(
                ESCROW_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(60),
                    cell_cond_asset_at_least(ASSET_SERIAL, 70),
                    cell_cond_dia_at_least(1),
                    cell_trs_sat_pay(60),
                    cell_trs_asset_pay(ASSET_SERIAL, 70),
                    cell_trs_dia_pay(dia),
                ],
            ),
            act_tex(
                SELLER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_sat_get(60),
                    cell_trs_asset_get(ASSET_SERIAL, 70),
                    cell_trs_dia_get(1),
                ],
            ),
        ],
    ));
    steps.push(submit(
        "Submit lower-fee competing escrow refund TEX",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                ESCROW_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(60),
                    cell_cond_asset_at_least(ASSET_SERIAL, 70),
                    cell_cond_dia_at_least(1),
                    cell_trs_sat_pay(60),
                    cell_trs_asset_pay(ASSET_SERIAL, 70),
                    cell_trs_dia_pay(dia),
                ],
            ),
            act_tex(
                BUYER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_sat_get(60),
                    cell_trs_asset_get(ASSET_SERIAL, 70),
                    cell_trs_dia_get(1),
                ],
            ),
        ],
    ));
    steps.push(mint("Mint competing escrow release/refund TEX txs"));
    steps.push(submitted_tx_mined(1, "Verify escrow release winner mined"));
    steps.push(submitted_tx_not_mined(
        0,
        "Verify competing escrow refund loser did not mine",
    ));
    steps.push(drain("Drain after escrow release/refund competition"));
    steps.push(balance(&escrow, "sat", 40));
    steps.push(balance(&escrow, "asset:1001", 30));
    steps.push(balance(&escrow, "hacd", 0));
    steps.push(balance(&seller, "sat", 60));
    steps.push(balance(&seller, "asset:1001", 70));
    steps.push(balance(&seller, "hacd", 1));
    steps.push(balance(&buyer, "sat", 0));
    steps.push(balance(&buyer, "asset:1001", 0));
    steps.push(balance(&buyer, "hacd", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ESCROW.RELEASE_REFUND.1",
            "Competing TEX escrow release/refund cannot double-spend",
            "Release and refund txs spend the same escrow SAT/Asset/HACD in one block; only the first accepted path may receive funds",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_escrow_arbiter(registry: &mut TestRegistry) {
    const ESCROW_PWD: &str = "v5_tex_arbiter_escrow";
    const RECIPIENT_PWD: &str = "v5_tex_arbiter_recipient";
    const ARBITER_PWD: &str = "v5_tex_arbiter";
    let escrow = addr(ESCROW_PWD);
    let recipient = addr(RECIPIENT_PWD);
    let arbiter = addr(ARBITER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&escrow, FEE_BUFFER_ZHU),
            act_hac_to(&arbiter, FEE_BUFFER_ZHU),
            act_sat_to(&escrow, 40),
        ],
        "Fund V5 TEX arbiter signer accounts",
    );
    steps.push(submit(
        "Submit arbiter-observed TEX release with duplicated arbiter condition action",
        MAIN_PWD,
        FEE,
        vec![
            act_tex(
                ESCROW_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(40),
                    cell_trs_sat_pay(40),
                ],
            ),
            act_tex(
                ARBITER_PWD,
                vec![cell_cond_height_at_least(1), cell_cond_zhu_at_least(1)],
            ),
            act_tex(
                ARBITER_PWD,
                vec![cell_cond_height_at_least(1), cell_cond_zhu_at_least(1)],
            ),
            act_tex(
                RECIPIENT_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(40)],
            ),
        ],
    ));
    steps.push(mint("Mint duplicate-arbiter TEX release"));
    steps.push(drain("Drain after duplicate-arbiter TEX release"));
    steps.push(balance(&escrow, "sat", 0));
    steps.push(balance(&recipient, "sat", 40));
    steps.push(balance(&arbiter, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.ESCROW.ARBITER.1",
            "Duplicate arbiter TEX action adds no settlement weight",
            "A duplicated condition-only arbiter action must not mint or amplify escrow settlement; missing/wrong arbiter binding is noted in REPORT.md",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_hacd_identity(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const OWNER_PWD: &str = "v5_tex_hacd_identity_owner";
    const RECEIVER_PWD: &str = "v5_tex_hacd_identity_receiver";
    const CHECKER_PWD: &str = "v5_tex_hacd_identity_checker";
    let owner = addr(OWNER_PWD);
    let receiver = addr(RECEIVER_PWD);
    let checker = addr(CHECKER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&owner, FEE_BUFFER_ZHU),
            act_hac_to(&receiver, FEE_BUFFER_ZHU),
            act_dia_to(&owner, dia),
        ],
        "Fund V5 TEX HACD identity owner",
    );
    steps.push(submit(
        "Move explicit diamond name through TEX quantity-get settlement",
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
                RECEIVER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_dia_get(1)],
            ),
        ],
    ));
    steps.push(mint("Mint HACD identity TEX transfer"));
    steps.push(drain("Drain after HACD identity TEX transfer"));
    steps.push(submit(
        "Transfer the same explicit diamond name from receiver to checker",
        RECEIVER_PWD,
        FEE,
        vec![act_dia_to(&checker, dia)],
    ));
    steps.push(mint("Mint explicit HACD identity follow-up transfer"));
    steps.push(drain("Drain after explicit HACD identity follow-up"));
    steps.push(balance(&owner, "hacd", 0));
    steps.push(balance(&receiver, "hacd", 0));
    steps.push(balance(&checker, "hacd", 1));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.HACD.IDENTITY.1",
            "TEX preserves explicit HACD identity after quantity get",
            "A named diamond paid into TEX must become spendable by the quantity-get receiver for that same explicit name",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_failure_log_boundary(registry: &mut TestRegistry) {
    const PAYER_PWD: &str = "v5_tex_failure_log_payer";
    const RECEIVER_PWD: &str = "v5_tex_failure_log_receiver";
    let payer = addr(PAYER_PWD);
    let receiver = addr(RECEIVER_PWD);

    let mut steps = funding_steps(
        vec![act_hac_to(&payer, FEE_BUFFER_ZHU), act_sat_to(&payer, 30)],
        "Fund V5 TEX failure-log rollback accounts",
    );
    steps.extend(bad_tex_steps(
        "Submit failing TEX that would be success-like if logs/receipts ignored failure",
        vec![
            act_tex(
                PAYER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(10),
                    cell_trs_sat_pay(10),
                    cell_cond_sat_eq(999),
                ],
            ),
            act_tex(
                RECEIVER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_sat_get(10)],
            ),
        ],
    ));
    steps.push(balance(&payer, "sat", 30));
    steps.push(balance(&receiver, "sat", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V5.TEX.LOG.FAILURE.1",
            "Failed TEX leaves no success-like balance fact",
            "The impossible SAT equality condition must fail with a TEX condition error; REPORT.md records the missing receipt/log proof surface",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_atomic_last_cell_failure(registry);
    register_atomic_middle_failure(registry);
    register_duplicate_hacd_input(registry);
    register_duplicate_asset_input(registry);
    register_hac_get_mismatch(registry);
    register_type_mix_mismatch(registry);
    register_zero_amount_rejection(registry);
    register_max_amount_rejection(registry);
    register_duplicate_signer(registry);
    register_wrong_owner(registry);
    register_same_block_conflict(registry);
    register_same_block_order_success(registry);
    register_escrow_release_refund(registry);
    register_escrow_arbiter(registry);
    register_hacd_identity(registry);
    register_failure_log_boundary(registry);
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 16] = [
        "V5.TEX.ATOMIC.CELL_LAST_FAIL.1",
        "V5.TEX.ATOMIC.MIDDLE_FAIL.1",
        "V5.TEX.DUP.INPUT.HACD.1",
        "V5.TEX.DUP.INPUT.ASSET.1",
        "V5.TEX.COND.GET.MISMATCH.1",
        "V5.TEX.COND.TYPE_MIX.1",
        "V5.TEX.ZERO.CELL.1",
        "V5.TEX.MAX.AMOUNT.1",
        "V5.TEX.SIGNER.DUP.1",
        "V5.TEX.SIGNER.WRONG_OWNER.1",
        "V5.TEX.ORDER.CONFLICT.1",
        "V5.TEX.ORDER.SAMEBLOCK.1",
        "V5.TEX.ESCROW.RELEASE_REFUND.1",
        "V5.TEX.ESCROW.ARBITER.1",
        "V5.TEX.HACD.IDENTITY.1",
        "V5.TEX.LOG.FAILURE.1",
    ];

    #[test]
    fn registers_expected_v5_tex_security_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }
}
