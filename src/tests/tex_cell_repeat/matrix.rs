//! Compare explicit settlement with repeated execution. All owners are distinct
//! from the fee payer, so exact balances are independent of gas and fee policy.
use super::*;
use serde_json::{Value, json};

fn commit(steps: &mut Vec<TestStep>, label: &str, actions: Vec<ActionData>) {
    steps.push(TestStep::SubmitTransaction {
        description: label.into(),
        password: MAIN_PWD.into(),
        fee: FEE.into(),
        gas_max: 255,
        actions,
    });
    steps.push(mint(label));
    steps.push(submitted_tx_mined(0, label));
}

fn reject(steps: &mut Vec<TestStep>, actions: Vec<ActionData>, error: &str) {
    steps.push(expect_step_failure(
        error,
        submit(error, MAIN_PWD, FEE, actions),
        Some(error),
    ));
}

fn case(registry: &mut TestRegistry, id: &str, name: &str, steps: Vec<TestStep>) {
    registry.register(Box::new(SimpleTestCase {
        metadata: metadata(id, name, name, ExpectedOutcome::Success),
        contracts: vec![],
        steps,
    }));
}

fn diamond_bounds(actual: u64, projected: u64) -> Vec<Value> {
    let mut cells = vec![json!({"cellid":25,"chainid":1})];
    for (first, n) in [(17, actual), (26, projected)] {
        for id in first..=first + 2 {
            cells.push(json!({"cellid":id,"diamond":n}));
        }
    }
    cells
}

fn balances(zhu: u64, sat: u64, asset: u64) -> Vec<Value> {
    let mut cells = diamond_bounds(0, 0);
    cells.extend([
        json!({"cellid":23,"height":1_000_000_000}),
        cell_cond_height_at_least(1),
        cell_cond_zhu_at_most(zhu),
        cell_cond_zhu_at_least(zhu),
        cell_cond_zhu_eq(zhu),
    ]);
    for id in 14..=16 {
        cells.push(json!({"cellid":id,"satoshi":sat}));
    }
    for id in 20..=22 {
        cells.push(json!({"cellid":id,"serial":1001,"amount":asset}));
    }
    cells
}

fn matrix(registry: &mut TestRegistry) {
    const A: &str = "tex_chain_matrix_a";
    const B: &str = "tex_chain_matrix_b";
    let mut steps = vec![];
    commit(
        &mut steps,
        "Fund independent owners",
        [A, B]
            .into_iter()
            .flat_map(|key| {
                let owner = addr(key);
                [
                    act_hac_to(&owner, 1000),
                    act_sat_to(&owner, 1000),
                    act_asset_to(&owner, 1001, 1000),
                ]
            })
            .collect(),
    );
    // Even an error on the second iteration must undo the preceding direct transfers.
    reject(
        &mut steps,
        vec![act_tex_repeat(
            A,
            2,
            vec![
                json!({"cellid":31,"to":addr(B),"satnum":1}),
                json!({"cellid":15,"satoshi":999}),
            ],
        )],
        "cell condition sat check failed",
    );
    for (bad, text) in [
        (json!({"cellid":11,"haczhu":999}), "zhu check failed"),
        (json!({"cellid":14,"satoshi":999}), "sat check failed"),
        (
            json!({"cellid":20,"serial":1001,"amount":999}),
            "asset <1001> check failed",
        ),
        (json!({"cellid":25,"chainid":0}), "chain id check failed"),
        (
            json!({"cellid":23,"height":1}),
            "cell condition check failed",
        ),
    ] {
        reject(&mut steps, vec![act_tex(A, vec![bad])], text);
    }
    commit(
        &mut steps,
        "Exact pre-state survives all rejected bundles",
        vec![
            act_tex(A, balances(1000, 1000, 1000)),
            act_tex_repeat(B, 2, balances(1000, 1000, 1000)),
        ],
    );
    let pay = vec![
        cell_trs_zhu_pay(11),
        cell_trs_sat_pay(13),
        cell_trs_asset_pay(1001, 17),
        json!({"cellid":29,"to":addr(B),"haczhu":19}),
        json!({"cellid":31,"to":addr(B),"satnum":23}),
        json!({"cellid":35,"to":addr(B),"serial":1001,"amount":29}),
    ];
    let get = vec![
        cell_trs_zhu_get(11),
        cell_trs_sat_get(13),
        cell_trs_asset_get(1001, 17),
        json!({"cellid":30,"from":0,"haczhu":31}),
        json!({"cellid":32,"from":0,"satnum":37}),
        json!({"cellid":36,"from":0,"serial":1001,"amount":41}),
    ];
    commit(
        &mut steps,
        "One round plus two repeats of both signed legs",
        vec![
            act_tex(A, pay.clone()),
            act_tex(B, get.clone()),
            act_tex_repeat(A, 2, pay),
            act_tex_repeat(B, 2, get),
        ],
    );
    // A pays the escrow and B. B also draws from the main account.
    commit(
        &mut steps,
        "Signed checks on both sides after settlement",
        vec![
            act_tex_repeat(A, 2, balances(910, 892, 862)),
            act_tex(B, balances(1183, 1219, 1261)),
        ],
    );
    for (key, sat, asset) in [(A, 892, 862), (B, 1219, 1261)] {
        steps.push(balance(&addr(key), "sat", sat));
        steps.push(balance(&addr(key), "asset:1001", asset));
        steps.push(balance(&addr(key), "asset:1002", 0));
    }
    case(
        registry,
        "TEXREPEAT.MATRIX.1",
        "One-shot and repeated balances, conditions and directed settlement",
        steps,
    );
}

fn fifo(registry: &mut TestRegistry) {
    const A: &str = "tex_fifo_sender";
    const B: &str = "tex_fifo_first";
    const C: &str = "tex_fifo_last";
    let names = diamonds::take(4);
    let all = names.concat();
    let mut steps = vec![];
    commit(
        &mut steps,
        "Fund four named diamonds",
        vec![ActionData::new(
            7,
            "DiaToTrs",
            json!({"to":addr(A),"diamonds":all}),
        )],
    );
    for (id, text) in [
        (19, "actual dia check failed"),
        (28, "projected dia check failed"),
    ] {
        reject(
            &mut steps,
            vec![act_tex(
                A,
                vec![cell_dia_pay(&all), json!({"cellid":id,"diamond":1})],
            )],
            text,
        );
    }
    reject(
        &mut steps,
        vec![
            act_tex(A, vec![cell_dia_pay(&all)]),
            act_tex(B, vec![cell_dia_get_num(3)]),
        ],
        "coin settlement check failed",
    );
    let mut pay = vec![cell_dia_pay(&all)];
    pay.extend(diamond_bounds(4, 0));
    let mut first = vec![cell_dia_get_num(1)];
    first.extend(diamond_bounds(0, 1));
    let mut last = vec![cell_dia_get_num(1)];
    last.extend(diamond_bounds(0, 1));
    commit(
        &mut steps,
        "Deferred delivery in FIFO order across two payees",
        vec![
            act_tex(A, pay),
            act_tex(B, first),
            act_tex_repeat(B, 2, vec![cell_dia_get_num(1)]),
            act_tex(C, last),
            // The first non-TEX action closes the segment.
            act_sat_to(&addr(C), 7),
        ],
    );
    commit(
        &mut steps,
        "Projected and actual counts coincide after settlement",
        vec![
            act_tex(A, diamond_bounds(0, 0)),
            act_tex_repeat(B, 2, diamond_bounds(3, 3)),
            act_tex(C, diamond_bounds(1, 1)),
        ],
    );
    let mut fit_body = String::new();
    for (i, name) in names.iter().enumerate() {
        let owner = addr(if i < 3 { B } else { C });
        fit_body.push_str(&format!(
            "assert hacd_owner_addrs(0x01 ++ \"{name}\") == {owner}\n"
        ));
    }
    fit_body.push_str("return 0");
    steps.push(TestStep::CallContractFitsh {
        description: "Verify the exact four owners by name".into(),
        password: MAIN_PWD.into(),
        fee: FEE.into(),
        gas_max: 128,
        lib_bindings: vec![],
        fit_body,
    });
    steps.push(mint("Verify ownership"));
    steps.push(submitted_tx_mined(0, "Confirm FIFO verification"));
    steps.push(balance(&addr(C), "sat", 7));
    case(
        registry,
        "TEXREPEAT.FIFO.1",
        "Pending counts and FIFO diamond ownership",
        steps,
    );
}

fn caps(registry: &mut TestRegistry) {
    const OWNER: &str = "tex_caps_author";
    let recipient = addr("tex_caps_marker");
    let times = |n| act_tex_repeat(OWNER, n, vec![cell_cond_height_at_least(1)]);
    let batch = || act_tex_repeat(OWNER, 64, vec![cell_cond_height_at_least(1); 8]);
    let mut steps = vec![];
    reject(
        &mut steps,
        vec![batch(), batch(), times(2)],
        "tx repeat cells exceed limit 1026 > 1024",
    );
    reject(
        &mut steps,
        vec![times(200), act_sat_to(&recipient, 1)],
        "tx expanded actions exceed limit 201 > 200",
    );
    reject(
        &mut steps,
        vec![times(2), act_sat_to(&recipient, 1), times(2)],
        "one contiguous segment",
    );
    commit(
        &mut steps,
        "Exactly 1024 repeated cells",
        vec![batch(), batch(), act_sat_to(&recipient, 2)],
    );
    commit(
        &mut steps,
        "Exactly 200 expanded actions",
        vec![times(199), act_sat_to(&recipient, 3)],
    );
    commit(
        &mut steps,
        "Check both legal markers and absence of rejected markers",
        vec![act_tex(
            "tex_caps_marker",
            vec![json!({"cellid":16,"satoshi":5})],
        )],
    );
    steps.push(balance(&recipient, "sat", 5));
    case(
        registry,
        "TEXREPEAT.CAPS.1",
        "Exact cell and expanded action limits",
        steps,
    );
}

pub(super) fn register(registry: &mut TestRegistry) {
    matrix(registry);
    fifo(registry);
    caps(registry);
}
