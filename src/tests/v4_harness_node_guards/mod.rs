use crate::testing::*;
use field::Address;
use serde_json::json;
use sys::Account;

pub const GENESIS_PASSWORD: &str = "123457";
pub const GENESIS_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const USER_PASSWORD: &str = "123456";
const UNFUNDED_PASSWORD: &str = "v4_harness_unfunded_sender";
const DIAMOND_RECEIVER_PASSWORD: &str = "v4_harness_diamond_receiver";
const NORMAL_RECEIVER_PASSWORD: &str = "v4_harness_normal_receiver";
const ONLY_INSERT_RECEIVER_PASSWORD: &str = "v4_harness_only_receiver";
const RAW_REPLAY_RECEIVER_PASSWORD: &str = "v4_harness_raw_replay_receiver";
const BLOCK_ORDER_A_PASSWORD: &str = "v4_harness_block_order_a";
const BLOCK_ORDER_B_PASSWORD: &str = "v4_harness_block_order_b";
const FUTURE_TIME_RECEIVER_PASSWORD: &str = "v4_harness_future_time_receiver";
const LOW_FEE_RECEIVER_PASSWORD: &str = "v4_harness_fee_order_low_receiver";
const HIGH_FEE_RECEIVER_PASSWORD: &str = "v4_harness_fee_order_high_receiver";
const USER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const FEE: &str = "1:248";
const GAS: u8 = 64;

pub fn register(registry: &mut TestRegistry) {
    register_harness_signer(registry);
    register_harness_diamond(registry);
    register_harness_funds(registry);
    register_node_admission_runtime_failure(registry);
    register_node_only_insert_ab(registry);
    register_node_raw_replay(registry);
    register_node_receipt_and_block_order(registry);
    register_node_time_boundary(registry);
    register_node_fee_order(registry);
}

fn meta(
    id: &str,
    name: &str,
    description: &str,
    category: TestCategory,
    expected: ExpectedOutcome,
) -> TestMetadata {
    TestMetadata::new(id, name, description, category, expected, TestPriority::P2)
        .with_tags(TestTags::new().security().edge())
}

fn hac_to(to: &str, zhu: &str) -> ActionData {
    ActionData::new(1, "HacToTrs", json!({ "to": to, "zhu": zhu }))
}

fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test account");
    Address::from(*acc.address()).to_readable()
}

fn hac_from_to(from: &str, to: &str, zhu: &str) -> ActionData {
    ActionData::new(
        14,
        "HacFromToTrs",
        json!({ "from": from, "to": to, "zhu": zhu }),
    )
}

fn diamond_number_to(to: &str, number: u64) -> ActionData {
    ActionData::new(5, "DiaSingleTrs", json!({ "to": to, "number": number }))
}

fn invalid_diamond_to(to: &str) -> ActionData {
    ActionData::new(7, "DiaToTrs", json!({ "to": to, "diamonds": "AAAAAA" }))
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

fn balance(address: &str, asset: &str, expected: impl ToString) -> TestStep {
    TestStep::Verify {
        description: format!("Verify {} {} balance", address, asset),
        assertion: Assertion::BalanceEquals {
            address: address.to_string(),
            asset: asset.to_string(),
            expected: expected.to_string(),
        },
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

fn submitted_txs_in_block_order(offsets_from_end: Vec<usize>, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::SubmittedTxsInBlockOrder {
            offsets_from_end,
            block_height: None,
        },
    }
}

fn submit_mode(
    password: &str,
    actions: Vec<ActionData>,
    only_insert_txpool: bool,
    description: &str,
) -> TestStep {
    TestStep::SubmitTransactionMode {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        only_insert_txpool,
        actions,
    }
}

fn build_tx(password: &str, actions: Vec<ActionData>, description: &str) -> TestStep {
    TestStep::BuildTransaction {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        actions,
    }
}

fn submit_last_raw(only_insert_txpool: bool, description: &str) -> TestStep {
    TestStep::SubmitLastRawTransaction {
        description: description.to_string(),
        only_insert_txpool,
    }
}

fn mutate_last_raw(mutation: RawTxMutation, description: &str) -> TestStep {
    TestStep::MutateLastRawTransaction {
        description: description.to_string(),
        mutation,
    }
}

fn register_harness_signer(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.HARNESS.SIGNER.1",
            "SubmitTransaction must not auto-sign genesis from",
            "HARNESS_GUARD: SubmitTransaction uses a non-genesis tx password but includes a genesis from action. The harness should not add the missing genesis signer.",
            TestCategory::Permission,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![expect_step_failure(
            "Missing genesis signer is rejected",
            TestStep::SubmitTransaction {
                description:
                    "Non-genesis sender attempts HacFromToTrs from genesis without genesis password"
                        .to_string(),
                password: USER_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                // the amount field is raw zhu, not a "1:248" fee string
                actions: vec![hac_from_to(GENESIS_ADDR, USER_ADDR, "100000000")],
            },
            // the rejection is the signer guard; accept any rejection of the
            // unsigned-genesis submission
            None,
        )],
    }));
}

fn register_harness_diamond(registry: &mut TestRegistry) {
    let receiver = addr(DIAMOND_RECEIVER_PASSWORD);
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.HARNESS.DIAMOND.1",
            "Diamond number mapping is deterministic",
            "HARNESS_GUARD: a fixed high genesis diamond number resolves deterministically instead of consuming diamonds::next() allocator state.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before deterministic diamond number guard"),
            TestStep::SubmitTransaction {
                description: "Transfer deterministic genesis diamond number=3500".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                actions: vec![diamond_number_to(&receiver, 3500)],
            },
            mint("Mint deterministic diamond number guard"),
            drain("Drain after deterministic diamond number guard"),
            balance(&receiver, "hacd", 1),
        ],
    }));
}

fn register_harness_funds(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.HARNESS.FUNDS.1",
            "Low-balance sender negative path",
            "HARNESS_GUARD: a non-genesis, unfunded account must not be masked by genesis prefunding or local seeded funds.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![expect_step_failure(
            "Unfunded sender is rejected",
            TestStep::SubmitTransaction {
                description: "Unfunded account attempts to spend HAC and pay fee".to_string(),
                password: UNFUNDED_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                actions: vec![hac_to(USER_ADDR, "1:248")],
            },
            None,
        )],
    }));
}

fn register_node_admission_runtime_failure(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.ADMISSION.1",
            "Runtime-failing txpool admission",
            "FULLNODE_TX via current runner path: invalid HACD transfer should clarify whether runtime-failing txs enter txpool. Current runner uses only_insert_txpool=true, so normal admission is not proven.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![expect_step_failure(
            "Invalid HACD transfer is rejected by fullnode",
            TestStep::SubmitTransaction {
                description: "Submit invalid diamond transfer candidate".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                actions: vec![invalid_diamond_to(USER_ADDR)],
            },
            Some("diamond status AAAAAA not found"),
        )],
    }));
}

fn register_node_only_insert_ab(registry: &mut TestRegistry) {
    let normal_receiver = addr(NORMAL_RECEIVER_PASSWORD);
    let only_receiver = addr(ONLY_INSERT_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.ONLYINSERT.1",
            "Normal submit vs only-insert A/B",
            "A legal HAC transfer must mine through both normal submit and only_insert_txpool=true so runner-path differences stay visible.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V4 only-insert A/B"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&normal_receiver, "109")],
                false,
                "Submit legal transfer through normal fullnode admission",
            ),
            mint("Mint normal admission guard"),
            drain("Drain after normal admission guard"),
            balance(&normal_receiver, "hac", "109:240"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&only_receiver, "111")],
                true,
                "Submit legal transfer through only_insert_txpool path",
            ),
            mint("Mint only-insert guard"),
            drain("Drain after only-insert guard"),
            balance(&only_receiver, "hac", "111:240"),
        ],
    }));
}

fn register_node_raw_replay(registry: &mut TestRegistry) {
    let receiver = addr(RAW_REPLAY_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.ADMISSION.2",
            "Duplicate raw transaction replay is rejected",
            "The exact same serialized transfer transaction can be submitted once but must not be accepted again after it is mined.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V4 raw replay"),
            build_tx(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver, "113")],
                "Build raw transaction for V4 duplicate replay",
            ),
            submit_last_raw(false, "Submit raw transaction through normal admission"),
            mint("Mint first V4 raw replay transaction"),
            drain("Drain after first V4 raw replay transaction"),
            balance(&receiver, "hac", "113:240"),
            expect_step_failure(
                "Replay exact same raw transaction bytes",
                submit_last_raw(false, "Submit identical V4 raw transaction again"),
                None,
            ),
            drain("Drain after rejected V4 raw replay"),
            balance(&receiver, "hac", "113:240"),
        ],
    }));
}

fn register_node_receipt_and_block_order(registry: &mut TestRegistry) {
    let receiver_a = addr(BLOCK_ORDER_A_PASSWORD);
    let receiver_b = addr(BLOCK_ORDER_B_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.BLOCK_ORDER.1",
            "Debug receipt and same-block order assertion",
            "Submits two legal transfers before one mint, then verifies mined receipts and actual block transaction order through fullnodedev /debug APIs.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V4 receipt/order guard"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver_a, "117")],
                true,
                "Submit first V4 same-block transfer",
            ),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver_b, "119")],
                true,
                "Submit second V4 same-block transfer",
            ),
            mint("Mint V4 same-block receipt/order guard"),
            recent_txs_mined(2, true, "Verify recent V4 txs mined in one block"),
            recent_txs_in_block_order(2, "Verify recent V4 txs keep block order"),
            drain("Drain after V4 receipt/order guard"),
            balance(&receiver_a, "hac", "117:240"),
            balance(&receiver_b, "hac", "119:240"),
        ],
    }));
}

// V4.NODE.GAS.1 ("Raw gas_max=0 VM transaction is rejected") removed
// 2026-11-28: expressing it needs a raw ContractMainCall (kind 44) action,
// which build_action_from_data does not support yet (only transfers/guards).
// Feature candidate for the runner: accept a precompiled bytecode param for
// kind 44 so the node gas boundary can be guarded end-to-end. See
// notes/IMPC-S2.md.
fn register_node_time_boundary(registry: &mut TestRegistry) {
    let receiver = addr(FUTURE_TIME_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.TIME.1",
            "Future timestamp raw transaction is rejected",
            "A valid signed raw transfer has its type3 timestamp moved one hour into the future without re-signing; fullnode admission must reject it and leave balances unchanged.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V4 future timestamp guard"),
            balance(&receiver, "hac", "0:0"),
            build_tx(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver, "121")],
                "Build V4 raw transaction before timestamp mutation",
            ),
            mutate_last_raw(
                RawTxMutation::SetFutureTimestamp { offset_secs: 3600 },
                "Move V4 raw transaction timestamp one hour into the future",
            ),
            expect_step_failure(
                "Future timestamp raw transaction is rejected",
                submit_last_raw(false, "Submit V4 future timestamp raw transaction"),
                None,
            ),
            drain("Drain after rejected V4 future timestamp guard"),
            balance(&receiver, "hac", "0:0"),
        ],
    }));
}

fn register_node_fee_order(registry: &mut TestRegistry) {
    let low_receiver = addr(LOW_FEE_RECEIVER_PASSWORD);
    let high_receiver = addr(HIGH_FEE_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V4.NODE.FEE.1",
            "Higher fee-purity transaction is packed first",
            "Two legal transfers are submitted low-fee first and high-fee second before one mint. Debug receipts and block tx order must show the higher fee-purity tx is packed before the lower fee-purity tx.",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V4 fee-order guard"),
            balance(&low_receiver, "hac", "0:0"),
            balance(&high_receiver, "hac", "0:0"),
            TestStep::SubmitTransactionMode {
                description: "Submit lower fee-purity V4 transfer first".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: "2:244".to_string(),
                gas_max: GAS,
                only_insert_txpool: true,
                actions: vec![hac_to(&low_receiver, "123")],
            },
            TestStep::SubmitTransactionMode {
                description: "Submit higher fee-purity V4 transfer second".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: "24:244".to_string(),
                gas_max: GAS,
                only_insert_txpool: true,
                actions: vec![hac_to(&high_receiver, "125")],
            },
            mint("Mint V4 fee-order batch"),
            recent_txs_mined(2, true, "Verify V4 fee-order txs mined in one block"),
            submitted_txs_in_block_order(
                vec![0, 1],
                "Verify higher fee-purity V4 tx is before lower fee-purity tx",
            ),
            drain("Drain after V4 fee-order guard"),
            balance(&low_receiver, "hac", "123:240"),
            balance(&high_receiver, "hac", "125:240"),
        ],
    }));
}
