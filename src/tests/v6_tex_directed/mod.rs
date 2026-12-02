use crate::testing::diamonds;
use crate::testing::*;
use field::Address;
use sys::Account;

const MAIN_PWD: &str = "123457";
const FEE: &str = "1:248";
const HAC_ZHU: u64 = 100_000_000;

const FEE_BUFFER_ZHU: u64 = 10_000_000_000;

const GAS_SLACK_ZHU: u64 = 1_000_000_000;
const ASSET_SERIAL: u64 = 1001;

fn settlement_addr_readable() -> String {
    Address::from([
        0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
    ])
    .to_readable()
}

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

fn submit(description: &str, password: &str, fee: &str, actions: Vec<ActionData>) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: password.to_string(),
        fee: fee.to_string(),
        gas_max: 0,
        actions,
    }
}

fn submit_multi(
    description: &str,
    password: &str,
    extra_signers: Vec<String>,
    fee: &str,
    actions: Vec<ActionData>,
) -> TestStep {
    TestStep::SubmitTransactionMultiSig {
        description: description.to_string(),
        password: password.to_string(),
        extra_signers,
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

fn funding_steps(actions: Vec<ActionData>, description: &str) -> Vec<TestStep> {
    vec![
        drain(&format!("Pre-drain before {}", description)),
        submit(description, MAIN_PWD, FEE, actions),
        mint(&format!("Mint {}", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn assert_hac_zhu_steps(description: &str, checks: Vec<(&str, u64)>) -> Vec<TestStep> {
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

fn assert_hac_zhu_window_steps(
    description: &str,
    password: &str,
    low: u64,
    high: u64,
) -> Vec<TestStep> {
    vec![
        submit(
            description,
            MAIN_PWD,
            FEE,
            vec![act_tex(
                password,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_zhu_at_least(low),
                    cell_cond_zhu_at_most(high),
                ],
            )],
        ),
        mint(&format!("Mint {}", description)),
        drain(&format!("Drain after {}", description)),
    ]
}

fn cell_cond_height_at_least(height: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 24, "height": height })
}

fn cell_cond_zhu_at_most(zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 11, "haczhu": zhu })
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

fn cell_trs_asset_pay(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 7, "serial": serial, "amount": amount })
}

fn cell_trs_asset_get(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 8, "serial": serial, "amount": amount })
}

fn cell_dir_zhu_pay_to_addr(to: &str, zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 29, "to": to, "haczhu": zhu })
}

fn cell_dir_zhu_pay_to_ptr(ptr: u64, zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 29, "to": ptr, "haczhu": zhu })
}

fn cell_dir_zhu_get_from_addr(from: &str, zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 30, "from": from, "haczhu": zhu })
}

fn cell_dir_zhu_get_from_ptr(ptr: u64, zhu: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 30, "from": ptr, "haczhu": zhu })
}

fn cell_dir_dia_pay_to_addr(to: &str, diamonds: &str) -> serde_json::Value {
    serde_json::json!({ "cellid": 33, "to": to, "diamonds": diamonds })
}

fn cell_dir_dia_get_from_ptr(ptr: u64, diamonds: &str) -> serde_json::Value {
    serde_json::json!({ "cellid": 34, "from": ptr, "diamonds": diamonds })
}

fn cell_dir_asset_pay_to_ptr(ptr: u64, serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 35, "to": ptr, "serial": serial, "amount": amount })
}

fn register_directed_pay_basic(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_basic_maker";
    const TAKER_PWD: &str = "v6_dir_basic_taker";
    const FEE_RECV_PWD: &str = "v6_dir_basic_fee";
    let maker = addr(MAKER_PWD);
    let fee_recv = addr(FEE_RECV_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&maker, 2 * HAC_ZHU),
            act_sat_to(&maker, 100),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.PAY.BASIC accounts",
    );
    steps.push(submit(
        "Submit ledger swap plus directed fee leg (maker act + taker act)",
        TAKER_PWD,
        FEE,
        vec![
            act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_sat_at_least(50),
                    cell_trs_sat_pay(50),
                    cell_trs_zhu_get(500),
                    cell_dir_zhu_pay_to_addr(&fee_recv, 100),
                ],
            ),
            act_tex(
                TAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_zhu_pay(500),
                    cell_trs_sat_get(50),
                ],
            ),
        ],
    ));
    steps.push(mint("Mint directed fee swap"));
    steps.push(submitted_tx_mined(0, "Verify directed fee swap tx mined"));
    steps.push(drain("Drain after directed fee swap"));

    steps.extend(assert_hac_zhu_steps(
        "Verify exact HAC balances after directed fee swap",
        vec![
            (MAKER_PWD, 200_000_400),
            (TAKER_PWD, 9_899_999_500),
            (FEE_RECV_PWD, 100),
        ],
    ));
    steps.push(balance(&maker, "sat", 50));
    steps.push(balance(&addr(TAKER_PWD), "sat", 50));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.PAY.BASIC.1",
            "DirectedZhuPay fee leg beside ledger swap legs",
            "Maker ledger-pays SAT and ledger-gets HAC while paying the trade fee DIRECTLY to a third party via DirectedZhuPay; settlement stays zero and the fee never touches the ledger",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_get_main(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_main_maker";
    const TAKER_PWD: &str = "v6_dir_main_taker";
    const FEE_RECV_PWD: &str = "v6_dir_main_fee";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), HAC_ZHU),
            act_asset_to(&addr(MAKER_PWD), ASSET_SERIAL, 10),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.GET.MAIN accounts",
    );
    steps.push(submit(
        "Submit single maker-act ledger-free swap (taker signs only the tx)",
        TAKER_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![
                cell_cond_height_at_least(1),
                cell_cond_asset_at_least(ASSET_SERIAL, 10),
                cell_dir_zhu_get_from_ptr(0, 500_000_000),
                cell_dir_asset_pay_to_ptr(0, ASSET_SERIAL, 10),
                cell_dir_zhu_pay_to_addr(&addr(FEE_RECV_PWD), 20_000),
            ],
        )],
    ));
    steps.push(mint("Mint single-act ledger-free swap"));
    steps.push(submitted_tx_mined(
        0,
        "Verify ledger-free swap tx mined with no taker-side TEX authorization",
    ));
    steps.push(drain("Drain after ledger-free swap"));

    steps.extend(assert_hac_zhu_steps(
        "Verify exact HAC balances after ledger-free swap",
        vec![(MAKER_PWD, 599_980_000), (FEE_RECV_PWD, 20_000)],
    ));

    steps.extend(assert_hac_zhu_window_steps(
        "Verify taker debited the directed price (gas-slack window)",
        TAKER_PWD,
        FEE_BUFFER_ZHU - HAC_ZHU - 500_000_000 - GAS_SLACK_ZHU,
        FEE_BUFFER_ZHU - HAC_ZHU - 500_000_000,
    ));
    steps.push(balance(&addr(TAKER_PWD), "asset:1001", 10));
    steps.push(balance(&addr(MAKER_PWD), "asset:1001", 0));

    steps.push(balance(&settlement_addr_readable(), "hac", "0:0"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.GET.MAIN.1",
            "Ledger-free swap via one DirectedGet/DirectedPay maker act",
            "One maker-signed act runs DirectedZhuGet{from:0}+DirectedAssetPay{to:0}+DirectedZhuPay{to:R}; the taker only signs the transaction itself, price and base move directly, and the TEX settlement passes with zero ledger residual",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_get_consent(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_consent_maker";
    const TAKER_PWD: &str = "v6_dir_consent_taker";
    const SOURCE_PWD: &str = "v6_dir_consent_source";
    let source = addr(SOURCE_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&source, HAC_ZHU),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.GET.CONSENT accounts",
    );
    steps.push(expect_step_failure(
        "Submit DirectedZhuGet from a static non-signer address (expected reject)",
        submit(
            "Submit DirectedZhuGet from a static non-signer address",
            TAKER_PWD,
            FEE,
            vec![act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_dir_zhu_get_from_addr(&source, 1_000),
                ],
            )],
        ),
        Some("must be the transaction main"),
    ));
    steps.push(drain("Drain after consent rejection probe"));
    steps.extend(assert_hac_zhu_steps(
        "Verify no funds moved after consent rejection",
        vec![
            (SOURCE_PWD, HAC_ZHU),
            (MAKER_PWD, 0),
            (TAKER_PWD, FEE_BUFFER_ZHU),
        ],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.GET.CONSENT.1",
            "DirectedGet rejects a static non-signer debit source",
            "A DirectedZhuGet naming a funded static address fails the exec-time form guard (the get source is pinned to the transaction main, ptr 0) before any balance moves, and the source keeps its funds",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_get_cosigner(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_cosign_maker";
    const TAKER_PWD: &str = "v6_dir_cosign_taker";
    const COSIGN_PWD: &str = "v6_dir_cosign_cosigner";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(COSIGN_PWD), 5 * HAC_ZHU),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.GET.COSIGNER accounts",
    );
    steps.push(expect_step_failure(
        "Submit two-signer tx: DirectedZhuGet from co-signer Ptr(1) (expected reject)",
        submit_multi(
            "Submit two-signer tx: DirectedZhuGet from co-signer Ptr(1)",
            TAKER_PWD,
            vec![COSIGN_PWD.to_string()],
            FEE,
            vec![
                ActionData::new(
                    0x0414,
                    "RequiredSigners",
                    serde_json::json!({ "signers": [addr(COSIGN_PWD)] }),
                ),
                act_tex(
                    MAKER_PWD,
                    vec![
                        cell_cond_height_at_least(1),
                        cell_dir_zhu_get_from_ptr(1, 300_000_000),
                    ],
                ),
            ],
        ),
        Some("must be the transaction main"),
    ));
    steps.push(drain("Drain after co-signer Ptr(1) rejection"));

    steps.extend(assert_hac_zhu_steps(
        "Verify no funds moved after the Ptr(1) rejection",
        vec![
            (COSIGN_PWD, 5 * HAC_ZHU),
            (MAKER_PWD, 0),
            (TAKER_PWD, FEE_BUFFER_ZHU),
        ],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.GET.COSIGNER.1",
            "DirectedGet rejects a co-signer Ptr(1) source even when it signed the tx",
            "A two-signer Type3 tx whose maker act runs DirectedZhuGet{from:1} is rejected by the exec-time form guard (the get source is pinned to the transaction main, ptr 0): the co-signer's transaction signature is not a substitute, and no balance moves",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_pay_settle_addr(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_settle_maker";
    const TAKER_PWD: &str = "v6_dir_settle_taker";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), HAC_ZHU),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.PAY.SETTLE_ADDR accounts",
    );
    steps.push(expect_step_failure(
        "Submit DirectedZhuPay to the settlement address (expected reject)",
        submit(
            "Submit DirectedZhuPay to the settlement address",
            TAKER_PWD,
            FEE,
            vec![act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_dir_zhu_pay_to_addr(&settlement_addr_readable(), 1_000),
                ],
            )],
        ),
        Some("settlement address"),
    ));
    steps.push(drain("Drain after settlement-address rejection probe"));
    steps.extend(assert_hac_zhu_steps(
        "Verify balances unchanged after settlement-address rejection",
        vec![(MAKER_PWD, HAC_ZHU), (TAKER_PWD, FEE_BUFFER_ZHU)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.PAY.SETTLE_ADDR.1",
            "DirectedPay rejects the settlement address as target",
            "DirectedZhuPay naming the TEX settlement escrow (system address, private key unknown) must be rejected by the direct-endpoint guard and leave the maker's balance untouched",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_mixed_ledger(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_mixed_maker";
    const TAKER_PWD: &str = "v6_dir_mixed_taker";
    const FEE_RECV_PWD: &str = "v6_dir_mixed_fee";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), HAC_ZHU),
            act_asset_to(&addr(MAKER_PWD), ASSET_SERIAL, 8),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.MIXED.LEDGER accounts",
    );
    steps.push(submit(
        "Submit tx mixing directed fee leg with ledger asset legs",
        TAKER_PWD,
        FEE,
        vec![
            act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_cond_asset_at_least(ASSET_SERIAL, 8),
                    cell_dir_zhu_pay_to_addr(&addr(FEE_RECV_PWD), 700),
                    cell_trs_asset_pay(ASSET_SERIAL, 8),
                ],
            ),
            act_tex(
                TAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_asset_get(ASSET_SERIAL, 8),
                ],
            ),
        ],
    ));
    steps.push(mint("Mint mixed directed/ledger tx"));
    steps.push(submitted_tx_mined(
        0,
        "Verify mixed directed/ledger tx mined (settlement zero-check passed)",
    ));
    steps.push(drain("Drain after mixed directed/ledger tx"));

    steps.extend(assert_hac_zhu_steps(
        "Verify exact HAC balances after mixed tx",
        vec![(MAKER_PWD, 99_999_300), (FEE_RECV_PWD, 700)],
    ));

    steps.extend(assert_hac_zhu_window_steps(
        "Verify taker paid only fee plus extra9 gas (window probe)",
        TAKER_PWD,
        FEE_BUFFER_ZHU - HAC_ZHU - GAS_SLACK_ZHU,
        FEE_BUFFER_ZHU - HAC_ZHU,
    ));
    steps.push(balance(&addr(TAKER_PWD), "asset:1001", 8));
    steps.push(balance(&addr(MAKER_PWD), "asset:1001", 0));

    steps.push(balance(&settlement_addr_readable(), "hac", "0:0"));
    steps.push(balance(&settlement_addr_readable(), "asset:1001", 0));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.MIXED.LEDGER.1",
            "Directed legs coexist with ledger legs without residue",
            "One tx runs a directed HAC fee and ledger Asset pay/get legs; the asset ledger nets to zero, the directed fee leaves no ledger entry, and the settlement address stays empty",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_dia_pay(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const MAKER_PWD: &str = "v6_dir_diapay_maker";
    const TAKER_PWD: &str = "v6_dir_diapay_taker";
    let taker = addr(TAKER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), HAC_ZHU),
            act_dia_to(&addr(MAKER_PWD), &dia),
            act_hac_to(&taker, FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.DIA.PAY accounts",
    );
    steps.push(submit(
        "Submit DirectedDiaPay moving a named diamond maker -> taker",
        MAIN_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![
                cell_cond_height_at_least(1),
                cell_cond_dia_at_least(1),
                cell_dir_dia_pay_to_addr(&taker, &dia),
            ],
        )],
    ));
    steps.push(mint("Mint directed diamond pay"));
    steps.push(submitted_tx_mined(
        0,
        "Verify directed diamond pay tx mined",
    ));
    steps.push(drain("Drain after directed diamond pay"));
    steps.push(balance(&addr(MAKER_PWD), "hacd", 0));
    steps.push(balance(&taker, "hacd", 1));

    steps.push(balance(&settlement_addr_readable(), "hacd", 0));

    steps.extend(assert_hac_zhu_steps(
        "Verify HAC balances unchanged by directed diamond pay",
        vec![(MAKER_PWD, HAC_ZHU), (TAKER_PWD, FEE_BUFFER_ZHU)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.DIA.PAY.1",
            "DirectedDiaPay moves named diamonds directly",
            "DirectedDiaPay{to: taker} transfers the named diamond straight from the maker to the taker under the maker's action signature alone; the settlement address never holds it",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_dia_get(registry: &mut TestRegistry) {
    let dia = diamonds::next();
    const MAKER_PWD: &str = "v6_dir_diaget_maker";
    const TAKER_PWD: &str = "v6_dir_diaget_taker";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
            act_dia_to(&addr(TAKER_PWD), &dia),
        ],
        "Fund V6.DIRECTED.DIA.GET taker",
    );
    steps.push(submit(
        "Submit DirectedDiaGet{from:0} pulling the main signer's named diamond",
        TAKER_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![
                cell_cond_height_at_least(1),
                cell_dir_dia_get_from_ptr(0, &dia),
            ],
        )],
    ));
    steps.push(mint("Mint directed diamond get"));
    steps.push(submitted_tx_mined(
        0,
        "Verify directed diamond get tx mined",
    ));
    steps.push(drain("Drain after directed diamond get"));
    steps.push(balance(&addr(TAKER_PWD), "hacd", 0));
    steps.push(balance(&addr(MAKER_PWD), "hacd", 1));
    steps.push(balance(&settlement_addr_readable(), "hacd", 0));

    steps.extend(assert_hac_zhu_window_steps(
        "Verify taker paid only fee plus extra9 gas for directed diamond get",
        TAKER_PWD,
        FEE_BUFFER_ZHU - HAC_ZHU - GAS_SLACK_ZHU,
        FEE_BUFFER_ZHU - HAC_ZHU,
    ));
    steps.extend(assert_hac_zhu_steps(
        "Verify maker balance unchanged by directed diamond get",
        vec![(MAKER_PWD, 0)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.DIA.GET.1",
            "DirectedDiaGet pulls the tx main signer's named diamond",
            "DirectedDiaGet{from:0} moves the taker's (main signer's) named diamond straight to the maker under the taker's transaction-signature consent; the settlement address is bypassed",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_replay_fee(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_replay_maker";
    const TAKER_A_PWD: &str = "v6_dir_replay_ta";
    const TAKER_B_PWD: &str = "v6_dir_replay_tb";
    const TAKER_C_PWD: &str = "v6_dir_replay_tc";
    const FEE_RECV_PWD: &str = "v6_dir_replay_fee";
    let fee_cell = cell_dir_zhu_pay_to_addr(&addr(FEE_RECV_PWD), 50_000);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), 120_000),
            act_hac_to(&addr(TAKER_A_PWD), FEE_BUFFER_ZHU),
            act_hac_to(&addr(TAKER_B_PWD), FEE_BUFFER_ZHU),
            act_hac_to(&addr(TAKER_C_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.REPLAY.FEE accounts",
    );

    steps.push(submit(
        "First execution of the directed fee cell by taker A",
        TAKER_A_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![cell_cond_height_at_least(1), fee_cell.clone()],
        )],
    ));
    steps.push(mint("Mint first replay execution"));
    steps.push(submitted_tx_mined(0, "Verify first replay execution mined"));
    steps.push(drain("Drain after first replay execution"));

    steps.push(submit(
        "Second execution of the same directed fee cell by taker B",
        TAKER_B_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![cell_cond_height_at_least(1), fee_cell.clone()],
        )],
    ));
    steps.push(mint("Mint second replay execution"));
    steps.push(submitted_tx_mined(
        0,
        "Verify second replay execution mined",
    ));
    steps.push(drain("Drain after second replay execution"));

    steps.push(expect_step_failure(
        "Third replay execution fails once maker inventory is exhausted",
        submit(
            "Third execution of the same directed fee cell by taker C",
            TAKER_C_PWD,
            FEE,
            vec![act_tex(
                MAKER_PWD,
                vec![cell_cond_height_at_least(1), fee_cell],
            )],
        ),
        Some("insufficient"),
    ));
    steps.push(drain("Drain after third replay execution"));

    steps.extend(assert_hac_zhu_steps(
        "Verify directed fee collected twice and inventory bound",
        vec![
            (MAKER_PWD, 20_000),
            (FEE_RECV_PWD, 100_000),
            (TAKER_A_PWD, 9_900_000_000),
            (TAKER_B_PWD, 9_900_000_000),
            (TAKER_C_PWD, FEE_BUFFER_ZHU),
        ],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.REPLAY.FEE.1",
            "Directed fee cell replays across txs until inventory is exhausted",
            "The identical maker-signed DirectedZhuPay cell executes in two blocks by two different takers, collecting the fee from the maker twice; a third execution fails on insufficient maker balance",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_atomic(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_atomic_maker";
    const TAKER_PWD: &str = "v6_dir_atomic_taker";
    const FEE_RECV_PWD: &str = "v6_dir_atomic_fee";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), 100_000),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.ATOMIC accounts",
    );
    steps.push(expect_step_failure(
        "Submit tx where an impossible condition follows successful directed cells",
        submit(
            "Submit directed get+fee followed by an impossible condition",
            TAKER_PWD,
            FEE,
            vec![act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_dir_zhu_get_from_ptr(0, 60_000),
                    cell_dir_zhu_pay_to_addr(&addr(FEE_RECV_PWD), 10_000),
                    cell_cond_zhu_eq(999),
                ],
            )],
        ),
        Some("condition zhu check failed"),
    ));
    steps.push(drain("Drain after atomic rollback probe"));

    steps.extend(assert_hac_zhu_steps(
        "Verify full revert of directed cells on later failure",
        vec![
            (MAKER_PWD, 100_000),
            (TAKER_PWD, FEE_BUFFER_ZHU),
            (FEE_RECV_PWD, 0),
        ],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.ATOMIC.1",
            "Directed cells roll back atomically on later cell failure",
            "DirectedZhuGet and DirectedZhuPay succeed before an impossible zhu-equality condition fails the act; the whole transaction reverts leaving maker, taker and fee receiver untouched",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_ptr_main(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_ptr_maker";
    const TAKER_PWD: &str = "v6_dir_ptr_taker";

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(MAKER_PWD), 100_000),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.PTR.MAIN accounts",
    );
    steps.push(submit(
        "Submit DirectedZhuPay{\"to\": 0} resolving to the tx main",
        TAKER_PWD,
        FEE,
        vec![act_tex(
            MAKER_PWD,
            vec![
                cell_cond_height_at_least(1),
                cell_dir_zhu_pay_to_ptr(0, 40_000),
            ],
        )],
    ));
    steps.push(mint("Mint bare-integer ptr target tx"));
    steps.push(submitted_tx_mined(
        0,
        "Verify bare-integer ptr target tx mined",
    ));
    steps.push(drain("Drain after bare-integer ptr target tx"));

    steps.extend(assert_hac_zhu_steps(
        "Verify bare-integer \"to\":0 resolved to the tx main",
        vec![(TAKER_PWD, 9_900_040_000), (MAKER_PWD, 60_000)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.PTR.MAIN.1",
            "Bare-integer AddrOrPtr JSON resolves to the tx main",
            "DirectedZhuPay with \"to\": 0 (Ptr(0)) pays the tx main signer directly, proving the integer JSON form parses and resolves through the tx addrlist",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_directed_self(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "v6_dir_self_maker";
    const TAKER_PWD: &str = "v6_dir_self_taker";
    let maker = addr(MAKER_PWD);

    let mut steps = funding_steps(
        vec![
            act_hac_to(&maker, 100_000),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund V6.DIRECTED.SELF accounts",
    );
    steps.push(expect_step_failure(
        "Submit DirectedZhuPay to the authorizer's own address (expected reject)",
        submit(
            "Submit DirectedZhuPay to the authorizer's own address",
            TAKER_PWD,
            FEE,
            vec![act_tex(
                MAKER_PWD,
                vec![
                    cell_cond_height_at_least(1),
                    cell_dir_zhu_pay_to_addr(&maker, 40_000),
                ],
            )],
        ),
        Some("cannot be the authorizer"),
    ));
    steps.push(drain("Drain after self-directed pay rejection"));

    steps.extend(assert_hac_zhu_steps(
        "Verify self-payment is rejected without moving funds",
        vec![(MAKER_PWD, 100_000), (TAKER_PWD, FEE_BUFFER_ZHU)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "V6.DIRECTED.SELF.1",
            "DirectedZhuPay to self is rejected by the endpoint guard",
            "DirectedPay to the authorizer's own address is refused by the exec-time endpoint guard (no silent net-zero self-transfer); the maker balance is unchanged (documented actual behavior)",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_directed_pay_basic(registry);
    register_directed_get_main(registry);
    register_directed_get_consent(registry);
    register_directed_get_cosigner(registry);
    register_directed_pay_settle_addr(registry);
    register_directed_mixed_ledger(registry);
    register_directed_dia_pay(registry);
    register_directed_dia_get(registry);
    register_directed_replay_fee(registry);
    register_directed_atomic(registry);
    register_directed_ptr_main(registry);
    register_directed_self(registry);
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 12] = [
        "V6.DIRECTED.PAY.BASIC.1",
        "V6.DIRECTED.GET.MAIN.1",
        "V6.DIRECTED.GET.CONSENT.1",
        "V6.DIRECTED.GET.COSIGNER.1",
        "V6.DIRECTED.PAY.SETTLE_ADDR.1",
        "V6.DIRECTED.MIXED.LEDGER.1",
        "V6.DIRECTED.DIA.PAY.1",
        "V6.DIRECTED.DIA.GET.1",
        "V6.DIRECTED.REPLAY.FEE.1",
        "V6.DIRECTED.ATOMIC.1",
        "V6.DIRECTED.PTR.MAIN.1",
        "V6.DIRECTED.SELF.1",
    ];

    #[test]
    fn registers_expected_v6_tex_directed_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }
}
