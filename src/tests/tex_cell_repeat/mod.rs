mod matrix;
use crate::testing::diamonds;
use crate::testing::*;
use field::Address;
use sys::Account;

const MAIN_PWD: &str = "123457";
const FEE: &str = "1:248";
const HAC_ZHU: u64 = 100_000_000;

const FEE_BUFFER_ZHU: u64 = 10_000_000_000;

const GAS_SLACK_ZHU: u64 = 1_000_000_000;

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

fn act_tex_repeat(addr_password: &str, times: u64, cells: Vec<serde_json::Value>) -> ActionData {
    ActionData::new(
        23,
        "TexCellRepeat",
        serde_json::json!({
            "addr_password": addr_password,
            "times": times,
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

fn cell_dia_pay(diamonds: &str) -> serde_json::Value {
    serde_json::json!({ "cellid": 5, "diamonds": diamonds })
}

fn cell_dia_get_num(dianum: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 6, "dianum": dianum })
}

fn register_repeat_basic(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_basic_maker";
    const TAKER_PWD: &str = "texrep_basic_taker";
    let maker = addr(MAKER_PWD);

    let mut steps = funding_steps(
        vec![
            act_sat_to(&maker, 50),
            act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund TEXREPEAT.BASIC accounts",
    );

    steps.push(submit(
        "Submit times=5 maker repeat beside kind-22 counterparty legs",
        TAKER_PWD,
        FEE,
        vec![
            act_tex_repeat(
                MAKER_PWD,
                5,
                vec![
                    cell_cond_height_at_least(1),
                    cell_trs_sat_pay(10),
                    cell_trs_zhu_get(20),
                ],
            ),
            act_tex(TAKER_PWD, vec![cell_trs_zhu_pay(100), cell_trs_sat_get(50)]),
        ],
    ));
    steps.push(mint("Mint times=5 repeat swap"));
    steps.push(submitted_tx_mined(0, "Verify times=5 repeat swap tx mined"));
    steps.push(drain("Drain after times=5 repeat swap"));

    steps.extend(assert_hac_zhu_steps(
        "Verify maker received 5 × 20 zhu from the repeated bundle",
        vec![(MAKER_PWD, 100)],
    ));
    steps.extend(assert_hac_zhu_window_steps(
        "Verify taker paid fee, escrow feed and bounded repeat gas",
        TAKER_PWD,
        FEE_BUFFER_ZHU - HAC_ZHU - GAS_SLACK_ZHU,
        FEE_BUFFER_ZHU - HAC_ZHU,
    ));
    steps.push(balance(&maker, "sat", 0));
    steps.push(balance(&addr(TAKER_PWD), "sat", 50));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.BASIC.1",
            "times=5 repeat executes a maker bundle five times",
            "TexCellRepeat with times=5 replays the maker's signed sell bundle five times (50 SAT out, 100 zhu in) beside kind-22 counterparty legs; the escrow nets to zero and every final balance matches the amplification arithmetic",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_repeat_bearer_digest(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_bearer_maker";
    const TAKER_PWD: &str = "texrep_bearer_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.BEARER.DIGEST accounts",
    );
    steps.push(submit(
        "Submit one maker bundle as both kind-22 (1x) and kind-23 (2x)",
        TAKER_PWD,
        FEE,
        vec![
            act_tex(
                MAKER_PWD,
                vec![cell_cond_height_at_least(1), cell_trs_zhu_get(10)],
            ),
            act_tex_repeat(
                MAKER_PWD,
                2,
                vec![cell_cond_height_at_least(1), cell_trs_zhu_get(10)],
            ),
            act_tex(TAKER_PWD, vec![cell_trs_zhu_pay(30)]),
        ],
    ));
    steps.push(mint("Mint shared-digest dual-kind execution"));
    steps.push(submitted_tx_mined(
        0,
        "Verify shared-digest dual-kind execution tx mined",
    ));
    steps.push(drain("Drain after shared-digest dual-kind execution"));

    steps.extend(assert_hac_zhu_steps(
        "Verify maker drew 3 × 10 zhu across both action kinds",
        vec![(MAKER_PWD, 30)],
    ));
    steps.extend(assert_hac_zhu_window_steps(
        "Verify taker paid fee, escrow feed and bounded repeat gas",
        TAKER_PWD,
        FEE_BUFFER_ZHU - HAC_ZHU - GAS_SLACK_ZHU,
        FEE_BUFFER_ZHU - HAC_ZHU,
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.BEARER.DIGEST.1",
            "One maker signature validates under both kind 22 and kind 23",
            "The same maker-signed bundle (digest covers addr+cells only) executes once via TexCellExecute and twice via TexCellRepeat in one transaction, proving kind 23 wraps without re-signing and that the taker chooses the count",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_reject_times_one(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_t1_maker";
    const TAKER_PWD: &str = "texrep_t1_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REJECT.TIMES1 accounts",
    );
    steps.push(expect_step_failure(
        "Submit kind-23 act with times=1 (expected reject)",
        submit(
            "Submit kind-23 act with times=1",
            TAKER_PWD,
            FEE,
            vec![act_tex_repeat(
                MAKER_PWD,
                1,
                vec![cell_cond_height_at_least(1), cell_trs_zhu_get(10)],
            )],
        ),
        Some("times must be at least 2"),
    ));
    steps.push(drain("Drain after times=1 rejection"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REJECT.TIMES1.1",
            "TexCellRepeat with times=1 is refused",
            "times=1 is rejected with 'times must be at least 2 (use kind 22 for one-shot execution)' — a one-shot repeat is meaningless duplication of kind 22",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_reject_named_diamond(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_dia_maker";
    const TAKER_PWD: &str = "texrep_dia_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REJECT.DIANAME accounts",
    );
    steps.push(expect_step_failure(
        "Submit kind-23 bundle containing DiaPay (expected reject)",
        submit(
            "Submit kind-23 bundle containing DiaPay",
            TAKER_PWD,
            FEE,
            vec![act_tex_repeat(
                MAKER_PWD,
                2,
                vec![
                    cell_cond_height_at_least(1),
                    cell_dia_pay(&diamonds::next()),
                ],
            )],
        ),
        Some("cannot repeat"),
    ));
    steps.push(drain("Drain after named-diamond repeat rejection"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REJECT.DIANAME.1",
            "Named-diamond cells cannot be packed into a repeat",
            "A kind-23 bundle containing DiaPay is rejected with 'TEX named diamond cell cannot repeat' — with times ≥ 2 a second iteration can never succeed, so the shape is refused before block packing",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_reject_times_cap(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_cap_maker";
    const TAKER_PWD: &str = "texrep_cap_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REJECT.TIMES.CAP accounts",
    );
    steps.push(expect_step_failure(
        "Submit kind-23 act with times=201 (expected reject)",
        submit(
            "Submit kind-23 act with times=201",
            TAKER_PWD,
            FEE,
            vec![act_tex_repeat(
                MAKER_PWD,
                201,
                vec![cell_cond_height_at_least(1), cell_trs_zhu_get(10)],
            )],
        ),
        Some("exceeds max 200"),
    ));
    steps.push(drain("Drain after times-cap rejection"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REJECT.TIMES.CAP.1",
            "times=201 exceeds tex_repeat_times_max (200)",
            "The amplification count is capped at ProtocolParams.tex_repeat_times_max = 200; times=201 is refused at build/precheck with 'times 201 exceeds max 200'",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_reject_expand_cap(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_expand_maker";
    const TAKER_PWD: &str = "texrep_expand_taker";

    let cells: Vec<serde_json::Value> = (1..=6).map(|i| cell_cond_height_at_least(i)).collect();
    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REJECT.EXPAND.CAP accounts",
    );
    steps.push(expect_step_failure(
        "Submit kind-23 act expanding to 1026 cell executions (expected reject)",
        submit(
            "Submit kind-23 act with 6 cells × times=171 = 1026",
            TAKER_PWD,
            FEE,
            vec![act_tex_repeat(MAKER_PWD, 171, cells)],
        ),
        Some("exceeding max 1024"),
    ));
    steps.push(drain("Drain after expansion-cap rejection"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REJECT.EXPAND.CAP.1",
            "6 cells × times=171 exceeds tex_repeat_cells_max (1024)",
            "The expanded cell-execution count per action (cells × times) is capped at ProtocolParams.tex_repeat_cells_max = 1024; 1026 is refused with 'expands to 1026 cell executions per action, exceeding max 1024'",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_reject_diaget_budget(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_dbudget_maker";
    const TAKER_PWD: &str = "texrep_dbudget_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REJECT.DIAGET.BUDGET accounts",
    );
    steps.push(expect_step_failure(
        "Submit kind-23 act with DiaGet 6000 × times=2 (expected reject)",
        submit(
            "Submit kind-23 act with DiaGet 6000 × times=2",
            TAKER_PWD,
            FEE,
            vec![act_tex_repeat(
                MAKER_PWD,
                2,
                vec![cell_cond_height_at_least(1), cell_dia_get_num(6_000)],
            )],
        ),
        Some("DiaGet total"),
    ));
    steps.push(drain("Drain after DiaGet-budget rejection"));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REJECT.DIAGET.BUDGET.1",
            "DiaGet 6000 × times=2 blows the per-tx diamond draw cap",
            "times × Σ dianum (12000) exceeds tex_diamond_get_max_per_tx (10000); the tx is refused up front with 'TexCellRepeat DiaGet total 12000 exceeds per-tx cap 10000' so no cell ever executes",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_revert_mid_loop(registry: &mut TestRegistry) {
    const MAKER_PWD: &str = "texrep_revert_maker";
    const TAKER_PWD: &str = "texrep_revert_taker";

    let mut steps = funding_steps(
        vec![act_hac_to(&addr(TAKER_PWD), FEE_BUFFER_ZHU)],
        "Fund TEXREPEAT.REVERT.MIDLOOP accounts",
    );

    steps.push(expect_step_failure(
        "Submit times=2 repeat whose condition fails in iteration 2 (expected reject)",
        submit(
            "Submit times=2 repeat whose condition fails in iteration 2",
            TAKER_PWD,
            FEE,
            vec![
                act_tex_repeat(
                    MAKER_PWD,
                    2,
                    vec![cell_trs_zhu_get(100), cell_cond_zhu_eq(100)],
                ),
                act_tex(TAKER_PWD, vec![cell_trs_zhu_pay(300)]),
            ],
        ),
        None,
    ));
    steps.push(drain("Drain after mid-loop revert"));

    steps.extend(assert_hac_zhu_steps(
        "Verify maker balance rolled back to zero",
        vec![(MAKER_PWD, 0)],
    ));

    steps.extend(assert_hac_zhu_steps(
        "Verify taker refunded in full after the revert (fee included)",
        vec![(TAKER_PWD, FEE_BUFFER_ZHU)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.REVERT.MIDLOOP.1",
            "A failing iteration reverts the whole repeat transaction",
            "The maker's times=2 bundle draws 100 zhu and asserts the balance stays 100: iteration 1 passes, iteration 2's assertion fails after its draw, and the entire transaction (escrow feed, iteration 1, gas) reverts atomically",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_diff_flat_vs_repeat(registry: &mut TestRegistry) {
    const F_MAKER_PWD: &str = "texdiff_flat_maker";
    const F_TAKER_PWD: &str = "texdiff_flat_taker";
    const R_MAKER_PWD: &str = "texdiff_rep_maker";
    const R_TAKER_PWD: &str = "texdiff_rep_taker";
    const TIMES: u64 = 5;

    let f_maker = addr(F_MAKER_PWD);
    let r_maker = addr(R_MAKER_PWD);

    let bundle = || {
        vec![
            cell_cond_height_at_least(1),
            cell_trs_sat_pay(10),
            cell_trs_zhu_get(20),
        ]
    };
    let counterparty = || vec![cell_trs_zhu_pay(100), cell_trs_sat_get(50)];

    let mut steps = funding_steps(
        vec![
            act_sat_to(&f_maker, 50),
            act_sat_to(&r_maker, 50),
            act_hac_to(&addr(F_TAKER_PWD), FEE_BUFFER_ZHU),
            act_hac_to(&addr(R_TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund TEXREPEAT.DIFF.FLAT22 mirrored accounts",
    );

    let flat_acts = (0..TIMES)
        .map(|_| act_tex(F_MAKER_PWD, bundle()))
        .collect::<Vec<_>>();
    steps.push(submit(
        "Scenario A: submit 5 flat kind-22 copies of the same bundle",
        F_TAKER_PWD,
        FEE,
        {
            let mut acts = flat_acts;
            acts.push(act_tex(F_TAKER_PWD, counterparty()));
            acts
        },
    ));
    steps.push(mint("Mint flat scenario tx"));
    steps.push(submitted_tx_mined(1, "Verify flat scenario tx mined"));
    steps.push(drain("Drain after flat scenario tx"));

    steps.push(submit(
        "Scenario B: submit one kind-23 repeat with times=5",
        R_TAKER_PWD,
        FEE,
        vec![
            act_tex_repeat(R_MAKER_PWD, TIMES, bundle()),
            act_tex(R_TAKER_PWD, counterparty()),
        ],
    ));
    steps.push(mint("Mint repeat scenario tx"));
    steps.push(submitted_tx_mined(0, "Verify repeat scenario tx mined"));
    steps.push(drain("Drain after repeat scenario tx"));

    steps.extend(assert_hac_zhu_steps(
        "Verify flat and repeat makers both drew exactly 5 × 20 zhu",
        vec![(F_MAKER_PWD, 100), (R_MAKER_PWD, 100)],
    ));
    steps.push(balance(&f_maker, "sat", 0));
    steps.push(balance(&r_maker, "sat", 0));
    steps.push(balance(&addr(F_TAKER_PWD), "sat", 50));
    steps.push(balance(&addr(R_TAKER_PWD), "sat", 50));

    let flat_taker_exact = FEE_BUFFER_ZHU - HAC_ZHU - 100;
    steps.extend(assert_hac_zhu_steps(
        "Verify flat payer burned no act gas (exact balance)",
        vec![(F_TAKER_PWD, flat_taker_exact)],
    ));
    steps.extend(assert_hac_zhu_window_steps(
        "Verify repeat payer within (flat − GAS_SLACK, flat]: only the extra repetitions",
        R_TAKER_PWD,
        flat_taker_exact - GAS_SLACK_ZHU,
        flat_taker_exact,
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.DIFF.FLAT22.1",
            "Repeat times=5 is value-equivalent to 5 flat kind-22 copies",
            "Two mirrored scenarios run the same maker bundle: five flat kind-22 acts versus one kind-23 act with times=5, each with identical counterparty legs. Maker zhu/sat and taker sat match exactly across scenarios; the only difference is the documented payer gas (repeat pays (times−1)×payload, flat pays none for non-asset acts)",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_diff_flat_vs_repeat_asset(registry: &mut TestRegistry) {
    const F_MAKER_PWD: &str = "texdiff_af_maker";
    const F_TAKER_PWD: &str = "texdiff_af_taker";
    const R_MAKER_PWD: &str = "texdiff_ar_maker";
    const R_TAKER_PWD: &str = "texdiff_ar_taker";
    const ASSET_SERIAL: u64 = 1001;
    const TIMES: u64 = 3;

    let f_maker = addr(F_MAKER_PWD);
    let r_maker = addr(R_MAKER_PWD);

    let bundle = || {
        vec![
            cell_cond_height_at_least(1),
            cell_trs_asset_pay(ASSET_SERIAL, 10),
        ]
    };
    let counterparty = || vec![cell_trs_asset_get(ASSET_SERIAL, 30)];

    let mut steps = funding_steps(
        vec![
            act_asset_to(&f_maker, ASSET_SERIAL, 30),
            act_asset_to(&r_maker, ASSET_SERIAL, 30),
            act_hac_to(&addr(F_TAKER_PWD), FEE_BUFFER_ZHU),
            act_hac_to(&addr(R_TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund TEXREPEAT.DIFF.FLAT22.ASSET mirrored accounts",
    );

    let mut flat_acts = (0..TIMES)
        .map(|_| act_tex(F_MAKER_PWD, bundle()))
        .collect::<Vec<_>>();
    flat_acts.push(act_tex(F_TAKER_PWD, counterparty()));
    steps.push(submit(
        "Scenario A: submit 3 flat kind-22 asset-pay copies",
        F_TAKER_PWD,
        FEE,
        flat_acts,
    ));
    steps.push(mint("Mint flat asset scenario tx"));
    steps.push(submitted_tx_mined(1, "Verify flat asset scenario tx mined"));
    steps.push(drain("Drain after flat asset scenario tx"));

    steps.push(submit(
        "Scenario B: submit one kind-23 repeat with times=3 (asset)",
        R_TAKER_PWD,
        FEE,
        vec![
            act_tex_repeat(R_MAKER_PWD, TIMES, bundle()),
            act_tex(R_TAKER_PWD, counterparty()),
        ],
    ));
    steps.push(mint("Mint repeat asset scenario tx"));
    steps.push(submitted_tx_mined(
        0,
        "Verify repeat asset scenario tx mined",
    ));
    steps.push(drain("Drain after repeat asset scenario tx"));

    let asset_key = format!("asset:{}", ASSET_SERIAL);
    steps.push(balance(&f_maker, &asset_key, 0));
    steps.push(balance(&r_maker, &asset_key, 0));
    steps.push(balance(&addr(F_TAKER_PWD), &asset_key, 30));
    steps.push(balance(&addr(R_TAKER_PWD), &asset_key, 30));

    let window_low = FEE_BUFFER_ZHU - HAC_ZHU - GAS_SLACK_ZHU;
    let window_high = FEE_BUFFER_ZHU - HAC_ZHU;
    steps.extend(assert_hac_zhu_window_steps(
        "Verify flat asset payer in the fee+extra9 window",
        F_TAKER_PWD,
        window_low,
        window_high,
    ));
    steps.extend(assert_hac_zhu_window_steps(
        "Verify repeat asset payer in the same fee+extra9 window",
        R_TAKER_PWD,
        window_low,
        window_high,
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.DIFF.FLAT22.ASSET.1",
            "Asset-cell repeat times=3 matches 3 flat kind-22 copies",
            "Mirrored scenarios move 30 atoms of Asset #1001: three flat kind-22 AssetPay acts versus one kind-23 repeat with times=3, each closed by a counterparty AssetGet. Final asset balances match exactly; both payers land in the same fee+extra9 gas window",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_diff_revert_equivalence(registry: &mut TestRegistry) {
    const F_MAKER_PWD: &str = "texdiff_rf_maker";
    const F_TAKER_PWD: &str = "texdiff_rf_taker";
    const R_MAKER_PWD: &str = "texdiff_rr_maker";
    const R_TAKER_PWD: &str = "texdiff_rr_taker";
    const TIMES: u64 = 3;

    let bundle = || vec![cell_trs_zhu_get(10), cell_cond_zhu_at_most(20)];
    let escrow_feed = || vec![cell_trs_zhu_pay(300)];

    let mut steps = funding_steps(
        vec![
            act_hac_to(&addr(F_TAKER_PWD), FEE_BUFFER_ZHU),
            act_hac_to(&addr(R_TAKER_PWD), FEE_BUFFER_ZHU),
        ],
        "Fund TEXREPEAT.DIFF.REVERT mirrored accounts",
    );

    let mut flat_acts = vec![act_tex(F_TAKER_PWD, escrow_feed())];
    flat_acts.extend((0..TIMES).map(|_| act_tex(F_MAKER_PWD, bundle())));
    steps.push(expect_step_failure(
        "Scenario A: 3 flat kind-22 copies fail on copy 3 (expected reject)",
        submit(
            "Scenario A: submit 3 flat kind-22 copies, third fails",
            F_TAKER_PWD,
            FEE,
            flat_acts,
        ),
        Some("condition zhu check failed"),
    ));
    steps.push(drain("Drain after flat revert"));

    steps.push(expect_step_failure(
        "Scenario B: kind-23 times=3 fails on iteration 3 (expected reject)",
        submit(
            "Scenario B: submit kind-23 repeat times=3, third iteration fails",
            R_TAKER_PWD,
            FEE,
            vec![
                act_tex(R_TAKER_PWD, escrow_feed()),
                act_tex_repeat(R_MAKER_PWD, TIMES, bundle()),
            ],
        ),
        Some("condition zhu check failed"),
    ));
    steps.push(drain("Drain after repeat revert"));

    steps.extend(assert_hac_zhu_steps(
        "Verify flat scenario reverted to funding balances",
        vec![(F_MAKER_PWD, 0), (F_TAKER_PWD, FEE_BUFFER_ZHU)],
    ));
    steps.extend(assert_hac_zhu_steps(
        "Verify repeat scenario reverted to the same funding balances",
        vec![(R_MAKER_PWD, 0), (R_TAKER_PWD, FEE_BUFFER_ZHU)],
    ));

    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(
            "TEXREPEAT.DIFF.REVERT.1",
            "Failure atomicity is identical flat vs repeat",
            "A bundle that fails on its 3rd execution (draw 10 zhu, assert ≤ 20) produces the same outcome flattened as 3 kind-22 copies and repeated as one kind-23 act with times=3: both submissions fail with 'condition zhu check failed' and both scenarios revert to exactly their funding balances",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn act_asset_to(to: &str, serial: u64, amount: u64) -> ActionData {
    ActionData::new(
        17,
        "AssetToTrs",
        serde_json::json!({ "to": to, "serial": serial, "amount": amount }),
    )
}

fn cell_trs_asset_pay(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 7, "serial": serial, "amount": amount })
}

fn cell_trs_asset_get(serial: u64, amount: u64) -> serde_json::Value {
    serde_json::json!({ "cellid": 8, "serial": serial, "amount": amount })
}

pub fn register(registry: &mut TestRegistry) {
    register_repeat_basic(registry);
    register_repeat_bearer_digest(registry);
    register_reject_times_one(registry);
    register_reject_named_diamond(registry);
    register_reject_times_cap(registry);
    register_reject_expand_cap(registry);
    register_reject_diaget_budget(registry);
    register_revert_mid_loop(registry);
    register_diff_flat_vs_repeat(registry);
    register_diff_flat_vs_repeat_asset(registry);
    register_diff_revert_equivalence(registry);
    matrix::register(registry);
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [&str; 14] = [
        "TEXREPEAT.MATRIX.1",
        "TEXREPEAT.FIFO.1",
        "TEXREPEAT.CAPS.1",
        "TEXREPEAT.BASIC.1",
        "TEXREPEAT.BEARER.DIGEST.1",
        "TEXREPEAT.REJECT.TIMES1.1",
        "TEXREPEAT.REJECT.DIANAME.1",
        "TEXREPEAT.REJECT.TIMES.CAP.1",
        "TEXREPEAT.REJECT.EXPAND.CAP.1",
        "TEXREPEAT.REJECT.DIAGET.BUDGET.1",
        "TEXREPEAT.REVERT.MIDLOOP.1",
        "TEXREPEAT.DIFF.FLAT22.1",
        "TEXREPEAT.DIFF.FLAT22.ASSET.1",
        "TEXREPEAT.DIFF.REVERT.1",
    ];

    #[test]
    fn registers_expected_tex_cell_repeat_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }
}
