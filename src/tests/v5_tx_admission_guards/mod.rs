use crate::testing::*;
use field::Address;
use serde_json::json;
use sys::Account;

const GENESIS_PASSWORD: &str = "123457";
const GENESIS_ADDR: &str = "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K";
const USER_A_PASSWORD: &str = "v5_tx_guard_user_a";
const BAD_SIG_USER_A_PASSWORD: &str = "v5_tx_guard_bad_sig_user_a";
const BAD_SIG_USER_B_PASSWORD: &str = "v5_tx_guard_bad_sig_user_b";
const MULTI_USER_A_PASSWORD: &str = "v5_tx_guard_multi_user_a";
const MULTI_USER_B_PASSWORD: &str = "v5_tx_guard_multi_user_b";
const NORMAL_RECEIVER_PASSWORD: &str = "v5_tx_guard_normal_receiver";
const ONLY_INSERT_RECEIVER_PASSWORD: &str = "v5_tx_guard_only_receiver";
const RAW_REPLAY_RECEIVER_PASSWORD: &str = "v5_tx_guard_raw_replay_receiver";
const AUTO_SIGN_RECEIVER_PASSWORD: &str = "v5_tx_guard_auto_sign_receiver";
const HARNESS_RECEIVER_PASSWORD: &str = "v5_tx_guard_harness_receiver";
const BLOCK_ORDER_A_PASSWORD: &str = "v5_tx_guard_block_order_a";
const BLOCK_ORDER_B_PASSWORD: &str = "v5_tx_guard_block_order_b";
const MALLEABLE_SIG_RECEIVER_PASSWORD: &str = "v5_tx_guard_malleable_sig_receiver";
const LOW_FEE_RECEIVER_PASSWORD: &str = "v5_tx_guard_fee_order_low_receiver";
const HIGH_FEE_RECEIVER_PASSWORD: &str = "v5_tx_guard_fee_order_high_receiver";
const FUTURE_TIME_RECEIVER_PASSWORD: &str = "v5_tx_guard_future_time_receiver";
const FEE: &str = "1:248";
const GAS: u8 = 64;
const STORAGE_ASSERT_CONTRACT: &str = "V5HarnessStorageAssert";

fn addr(password: &str) -> String {
    let acc = Account::create_by_password(password).expect("test account");
    Address::from(*acc.address()).to_readable()
}

fn meta(id: &str, name: &str, description: &str, expected: ExpectedOutcome) -> TestMetadata {
    TestMetadata::new(
        id,
        name,
        description,
        TestCategory::Permission,
        expected,
        TestPriority::P0,
    )
    .with_tags(TestTags::new().security().edge())
}

fn hac_to(to: &str, zhu: u64) -> ActionData {
    ActionData::new(1, "HacToTrs", json!({ "to": to, "zhu": zhu }))
}

fn hac_from_to(from: &str, to: &str, zhu: u64) -> ActionData {
    ActionData::new(
        14,
        "HacFromToTrs",
        json!({ "from": from, "to": to, "zhu": zhu }),
    )
}

fn sat_from_to(from: &str, to: &str, satoshi: u64) -> ActionData {
    ActionData::new(
        12,
        "SatFromToTrs",
        json!({ "from": from, "to": to, "satoshi": satoshi }),
    )
}

fn submit(password: &str, actions: Vec<ActionData>, description: &str) -> TestStep {
    TestStep::SubmitTransaction {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max: GAS,
        actions,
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

fn build_tx_raw_gas(
    password: &str,
    gas_max: u8,
    actions: Vec<ActionData>,
    description: &str,
) -> TestStep {
    TestStep::BuildTransactionRawGas {
        description: description.to_string(),
        password: password.to_string(),
        fee: FEE.to_string(),
        gas_max,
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

fn storage_equals(contract: &str, key: &str, expected: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::StorageEquals {
            contract: format!("{{{{{}}}}}", contract),
            key: key.to_string(),
            expected: expected.to_string(),
        },
    }
}

fn custom_assert(code: &str, description: &str) -> TestStep {
    TestStep::Verify {
        description: description.to_string(),
        assertion: Assertion::Custom {
            code: code.to_string(),
        },
    }
}

fn storage_assert_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract V5HarnessStorageAssert {
    function external ircode write(k: bytes, v: bytes) -> u64 {
        var old = storage_load(k)
        if old is nil {
            storage_new(k, v, 100)
        } else {
            storage_edit(k, v)
        }
        return 1
    }

    function external ircode read(k: bytes) -> bytes {
        var v = storage_load(k)
        if v is nil {
            return ""
        }
        return v
    }
}
"#
    .to_string()
}

fn fund_users(user_a_password: &str, user_b_password: &str) -> Vec<TestStep> {
    vec![
        drain("Pre-drain before v5 tx admission funding"),
        submit(
            GENESIS_PASSWORD,
            vec![
                hac_to(&addr(user_a_password), 10_000),
                hac_to(&addr(user_b_password), 10_000),
            ],
            "Fund v5 tx admission user accounts",
        ),
        mint("Mint v5 tx admission funding"),
        drain("Drain after v5 tx admission funding"),
    ]
}

fn register_only_insert_ab(registry: &mut TestRegistry) {
    let normal_receiver = addr(NORMAL_RECEIVER_PASSWORD);
    let only_receiver = addr(ONLY_INSERT_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.ONLYINSERT.1",
            "Normal submit and only-insert both mine legal txs",
            "The runner can now submit through normal admission and only-insert; a legal transfer through each path must be mined once.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 only-insert A/B"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&normal_receiver, 101)],
                false,
                "Submit legal transfer through normal fullnode admission",
            ),
            mint("Mint normal admission transfer"),
            drain("Drain after normal admission transfer"),
            balance(&normal_receiver, "hac", "101:240"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&only_receiver, 103)],
                true,
                "Submit legal transfer through only_insert_txpool path",
            ),
            mint("Mint only-insert transfer"),
            drain("Drain after only-insert transfer"),
            balance(&only_receiver, "hac", "103:240"),
        ],
    }));
}

fn register_raw_replay(registry: &mut TestRegistry) {
    let receiver = addr(RAW_REPLAY_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.RAW_REPLAY.1",
            "Identical raw transaction replay is rejected",
            "The same serialized transaction bytes are submitted twice; after the first mined transfer, the second submit must be rejected and cannot double-apply state.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 raw replay"),
            build_tx(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver, 107)],
                "Build raw transaction for replay test",
            ),
            submit_last_raw(false, "Submit raw transaction through normal admission"),
            mint("Mint first raw replay transaction"),
            drain("Drain after first raw replay transaction"),
            balance(&receiver, "hac", "107:240"),
            expect_step_failure(
                "Replay exact same raw transaction bytes",
                submit_last_raw(false, "Submit identical raw transaction again"),
                None,
            ),
            drain("Drain after rejected raw replay"),
            balance(&receiver, "hac", "107:240"),
        ],
    }));
}

fn register_malleable_sig(registry: &mut TestRegistry) {
    let receiver = addr(MALLEABLE_SIG_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.MALLEABLE_SIG.1",
            "Mutated raw signature is rejected",
            "A valid signed raw transfer is modified in its serialized signature bytes; normal fullnode admission must reject the parseable transaction and leave state unchanged.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 malleable signature guard"),
            balance(&receiver, "hac", "0:0"),
            build_tx(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver, 137)],
                "Build valid raw transaction before signature mutation",
            ),
            mutate_last_raw(
                RawTxMutation::FlipSignatureByte,
                "Flip one byte in the raw transaction signature",
            ),
            expect_step_failure(
                "Mutated raw signature must be rejected",
                submit_last_raw(false, "Submit signature-mutated raw transaction"),
                Some("signature"),
            ),
            drain("Drain after rejected V5 malleable signature guard"),
            balance(&receiver, "hac", "0:0"),
        ],
    }));
}

fn register_low_fee(registry: &mut TestRegistry) {
    let low_receiver = addr(LOW_FEE_RECEIVER_PASSWORD);
    let high_receiver = addr(HIGH_FEE_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.FEE_ORDER.1",
            "Higher fee-purity transaction is packed first",
            "Two legal transfers are submitted low-fee first and high-fee second before one mint. Debug receipts and block tx order must show the higher fee-purity tx is packed before the lower fee-purity tx.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 fee-order guard"),
            balance(&low_receiver, "hac", "0:0"),
            balance(&high_receiver, "hac", "0:0"),
            TestStep::SubmitTransactionMode {
                description: "Submit lower fee-purity transfer first".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: "2:244".to_string(),
                gas_max: GAS,
                only_insert_txpool: true,
                actions: vec![hac_to(&low_receiver, 139)],
            },
            TestStep::SubmitTransactionMode {
                description: "Submit higher fee-purity transfer second".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: "24:244".to_string(),
                gas_max: GAS,
                only_insert_txpool: true,
                actions: vec![hac_to(&high_receiver, 151)],
            },
            mint("Mint V5 fee-order batch"),
            recent_txs_mined(2, true, "Verify V5 fee-order txs mined in one block"),
            submitted_txs_in_block_order(
                vec![0, 1],
                "Verify higher fee-purity tx is before lower fee-purity tx",
            ),
            drain("Drain after V5 fee-order guard"),
            balance(&low_receiver, "hac", "139:240"),
            balance(&high_receiver, "hac", "151:240"),
        ],
    }));
}

fn register_gas_boundary(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.GAS_BOUNDARY.1",
            "Raw gas_max=0 is preserved and rejected for VM gas use",
            "BuildTransactionRawGas preserves gas_max=0 for a ContractMainCall; the fullnode must reject the VM-gas-consuming tx instead of runner-normalizing it to DEFAULT_GAS_MAX.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 raw gas boundary guard"),
            build_tx_raw_gas(
                GENESIS_PASSWORD,
                0,
                vec![ActionData::new(
                    44,
                    "ContractMainCall",
                    json!({ "fit_body": "return 0" }),
                )],
                "Build ContractMainCall raw transaction with exact gas_max=0",
            ),
            expect_step_failure(
                "Raw gas_max=0 ContractMainCall must fail at fullnode execution",
                submit_last_raw(false, "Submit raw gas_max=0 ContractMainCall"),
                Some("gas"),
            ),
            drain("Drain after rejected V5 raw gas boundary guard"),
        ],
    }));
}

fn register_time_boundary(registry: &mut TestRegistry) {
    let receiver = addr(FUTURE_TIME_RECEIVER_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.TIME_BOUNDARY.1",
            "Future timestamp mutation is rejected",
            "A valid signed raw tx has its type3 timestamp moved into the future without re-signing; fullnode admission must reject it and state must stay unchanged.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 future timestamp guard"),
            balance(&receiver, "hac", "0:0"),
            build_tx(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver, 149)],
                "Build valid raw transaction before timestamp mutation",
            ),
            mutate_last_raw(
                RawTxMutation::SetFutureTimestamp { offset_secs: 3600 },
                "Move raw transaction timestamp one hour into the future",
            ),
            expect_step_failure(
                "Future timestamp raw transaction must be rejected",
                submit_last_raw(false, "Submit future timestamp raw transaction"),
                None,
            ),
            drain("Drain after rejected V5 future timestamp guard"),
            balance(&receiver, "hac", "0:0"),
        ],
    }));
}

fn register_receipt_block_order(registry: &mut TestRegistry) {
    let receiver_a = addr(BLOCK_ORDER_A_PASSWORD);
    let receiver_b = addr(BLOCK_ORDER_B_PASSWORD);

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.HARNESS.BLOCK_ORDER.1",
            "Mined receipts and same-block tx order are observable",
            "Two legal transfers submitted before one mint must have mined receipts in the same block and appear in block tx order through /debug/block/txs.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            drain("Pre-drain before V5 receipt/block-order guard"),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver_a, 127)],
                true,
                "Submit first V5 same-block transfer",
            ),
            submit_mode(
                GENESIS_PASSWORD,
                vec![hac_to(&receiver_b, 131)],
                true,
                "Submit second V5 same-block transfer",
            ),
            mint("Mint V5 receipt/block-order guard"),
            recent_txs_mined(2, true, "Verify V5 txs have mined receipts"),
            recent_txs_in_block_order(2, "Verify V5 txs appear in block order"),
            drain("Drain after V5 receipt/block-order guard"),
            balance(&receiver_a, "hac", "127:240"),
            balance(&receiver_b, "hac", "131:240"),
        ],
    }));
}

fn register_storage_assert(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.HARNESS.STORAGE_ASSERT.1",
            "StorageEquals reads fullnode contract storage",
            "A real fullnode call writes storage, then Assertion::StorageEquals verifies the exact key/value through /debug/contract/storage.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            STORAGE_ASSERT_CONTRACT,
            &storage_assert_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: STORAGE_ASSERT_CONTRACT.to_string(),
                description: "Deploy V5 StorageEquals harness contract".to_string(),
                gas_max: Some(GAS),
            },
            mint("Mint V5 StorageEquals harness deploy"),
            drain("Drain after V5 StorageEquals harness deploy"),
            TestStep::CallContractFitsh {
                description: "Write storage for StorageEquals harness".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                lib_bindings: vec![("S".to_string(), STORAGE_ASSERT_CONTRACT.to_string())],
                fit_body: "S.write(\"sto_key\", \"sto_value\")\nreturn 0".to_string(),
            },
            mint("Mint V5 StorageEquals write"),
            storage_equals(
                STORAGE_ASSERT_CONTRACT,
                "0x73746f5f6b6579:bytes",
                "sto_value",
                "Verify storage value through debug storage assertion",
            ),
            TestStep::SandboxCall {
                description: "Cross-check storage value through sandbox call".to_string(),
                contract_key: STORAGE_ASSERT_CONTRACT.to_string(),
                function: "read".to_string(),
                params: "0x73746f5f6b6579:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify sandbox storage cross-check".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "sto_value".to_string(),
                },
            },
            drain("Drain after V5 StorageEquals harness"),
        ],
    }));
}

fn register_custom_assert(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.HARNESS.CUSTOM_ASSERT.1",
            "Custom assertions execute whitelisted predicates",
            "Assertion::Custom accepts only whitelisted assert:<kind>:... predicates, delegates to structured assertions, and keeps runner-gap placeholders fail-closed.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![make_contract_source(
            STORAGE_ASSERT_CONTRACT,
            &storage_assert_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: STORAGE_ASSERT_CONTRACT.to_string(),
                description: "Deploy V5 Custom assertion harness contract".to_string(),
                gas_max: Some(GAS),
            },
            mint("Mint V5 Custom assertion harness deploy"),
            drain("Drain after V5 Custom assertion harness deploy"),
            TestStep::CallContractFitsh {
                description: "Write storage for Custom assertion harness".to_string(),
                password: GENESIS_PASSWORD.to_string(),
                fee: FEE.to_string(),
                gas_max: GAS,
                lib_bindings: vec![("S".to_string(), STORAGE_ASSERT_CONTRACT.to_string())],
                fit_body: "S.write(\"custom_key\", \"custom_value\")\nreturn 0".to_string(),
            },
            mint("Mint V5 Custom assertion storage write"),
            custom_assert(
                "assert:tx_success",
                "Custom tx_success predicate delegates to TxSuccess",
            ),
            custom_assert(
                &json!({
                    "kind": "storage_equals",
                    "contract": format!("{{{{{}}}}}", STORAGE_ASSERT_CONTRACT),
                    "key": "0x637573746f6d5f6b6579:bytes",
                    "expected": "custom_value"
                })
                .to_string(),
                "Custom storage_equals predicate reads debug storage",
            ),
            TestStep::SandboxCall {
                description: "Read storage for Custom return assertion".to_string(),
                contract_key: STORAGE_ASSERT_CONTRACT.to_string(),
                function: "read".to_string(),
                params: "0x637573746f6d5f6b6579:bytes".to_string(),
            },
            custom_assert(
                "assert:return_equals:custom_value",
                "Custom return_equals predicate delegates to ReturnEquals",
            ),
            drain("Drain after V5 Custom assertion harness"),
        ],
    }));
}

fn register_bad_sig(registry: &mut TestRegistry) {
    let user_a = addr(BAD_SIG_USER_A_PASSWORD);
    let user_b = addr(BAD_SIG_USER_B_PASSWORD);
    let mut steps = fund_users(BAD_SIG_USER_A_PASSWORD, BAD_SIG_USER_B_PASSWORD);
    steps.push(balance(&user_a, "hac", "1:244"));
    steps.push(balance(&user_b, "hac", "1:244"));
    steps.push(expect_step_failure(
        "User A cannot spend user B HAC without user B signature",
        submit(
            BAD_SIG_USER_A_PASSWORD,
            vec![hac_from_to(&user_b, &user_a, 1)],
            "User A submits a user-B-from action without user B signature",
        ),
        None,
    ));
    steps.push(drain("Drain after rejected missing-signature transaction"));
    steps.push(balance(&user_a, "hac", "1:244"));
    steps.push(balance(&user_b, "hac", "1:244"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.BAD_SIG.1",
            "Missing action signer is rejected",
            "A tx signed by user A attempts to spend user B HAC through HacFromToTrs; it must not pass without the user B action signer.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_auto_sign_guard(registry: &mut TestRegistry) {
    let receiver = addr(AUTO_SIGN_RECEIVER_PASSWORD);
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.AUTO_SIGN.1",
            "Runner must not auto-fill genesis signer",
            "HARNESS_GUARD: the same genesis-from negative path catches accidental runner auto-signing.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            balance(&receiver, "sat", "0"),
            expect_step_failure(
                "Genesis SAT spend must not be auto-signed",
                submit(
                    USER_A_PASSWORD,
                    vec![sat_from_to(GENESIS_ADDR, &receiver, 1)],
                    "User A submits a genesis SAT-from action without genesis signature",
                ),
                None,
            ),
            drain("Drain after rejected genesis SAT auto-sign guard"),
            balance(&receiver, "sat", "0"),
        ],
    }));
}

fn register_multi_action_missing_signer(registry: &mut TestRegistry) {
    let user_a = addr(MULTI_USER_A_PASSWORD);
    let user_b = addr(MULTI_USER_B_PASSWORD);
    let mut steps = fund_users(MULTI_USER_A_PASSWORD, MULTI_USER_B_PASSWORD);
    steps.push(balance(&user_a, "hac", "1:244"));
    steps.push(balance(&user_b, "hac", "1:244"));
    steps.push(expect_step_failure(
        "One valid action cannot mask a second missing action signer",
        submit(
            MULTI_USER_A_PASSWORD,
            vec![
                hac_from_to(&user_a, &addr(GENESIS_PASSWORD), 1),
                hac_from_to(&user_b, &addr(GENESIS_PASSWORD), 1),
            ],
            "User A signs a multi-action tx that also spends user B funds",
        ),
        None,
    ));
    steps.push(drain(
        "Drain after rejected multi-action missing-signer transaction",
    ));
    steps.push(balance(&user_a, "hac", "1:244"));
    steps.push(balance(&user_b, "hac", "1:244"));

    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1",
            "Every action owner must sign",
            "A tx main signer cannot authorize a second action owner's spend in the same transaction.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps,
    }));
}

fn register_harness_no_auto_sign(registry: &mut TestRegistry) {
    let receiver = addr(HARNESS_RECEIVER_PASSWORD);
    registry.register(Box::new(SimpleTestCase {
        metadata: meta(
            "V5.HARNESS.NO_AUTO_SIGN.1",
            "No automatic signer masking",
            "HARNESS_GUARD: a missing signer negative path must fail instead of being made valid by test scaffolding.",
            ExpectedOutcome::Success,
        ),
        contracts: vec![],
        steps: vec![
            balance(&receiver, "hac", "0:0"),
            expect_step_failure(
                "Genesis HAC spend must not be auto-signed",
                submit(
                    USER_A_PASSWORD,
                    vec![hac_from_to(GENESIS_ADDR, &receiver, 1)],
                    "Harness no-auto-sign guard",
                ),
                None,
            ),
            drain("Drain after rejected genesis HAC auto-sign guard"),
            balance(&receiver, "hac", "0:0"),
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_only_insert_ab(registry);
    register_bad_sig(registry);
    register_auto_sign_guard(registry);
    register_raw_replay(registry);
    register_malleable_sig(registry);
    register_low_fee(registry);
    register_gas_boundary(registry);
    register_time_boundary(registry);
    register_receipt_block_order(registry);
    register_storage_assert(registry);
    register_custom_assert(registry);
    register_multi_action_missing_signer(registry);
    register_harness_no_auto_sign(registry);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const TX_ADMISSION_ITEMS: [&str; 10] = [
        "V5.TX.ADMISSION.ONLYINSERT.1",
        "V5.TX.ADMISSION.BAD_SIG.1",
        "V5.TX.ADMISSION.AUTO_SIGN.1",
        "V5.TX.ADMISSION.RAW_REPLAY.1",
        "V5.TX.ADMISSION.MALLEABLE_SIG.1",
        "V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1",
        "V5.TX.ADMISSION.FEE_ORDER.1",
        "V5.TX.ADMISSION.GAS_BOUNDARY.1",
        "V5.TX.ADMISSION.TIME_BOUNDARY.1",
        "V5.TX.ADMISSION.NONCE_RACE.1",
    ];

    const FULLNODE_EXECUTABLE_IDS: [&str; 8] = [
        "V5.TX.ADMISSION.ONLYINSERT.1",
        "V5.TX.ADMISSION.BAD_SIG.1",
        "V5.TX.ADMISSION.RAW_REPLAY.1",
        "V5.TX.ADMISSION.MALLEABLE_SIG.1",
        "V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1",
        "V5.TX.ADMISSION.FEE_ORDER.1",
        "V5.TX.ADMISSION.GAS_BOUNDARY.1",
        "V5.TX.ADMISSION.TIME_BOUNDARY.1",
    ];

    const SIGNER_NEGATIVE_IDS: [&str; 2] = [
        "V5.TX.ADMISSION.BAD_SIG.1",
        "V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1",
    ];

    const HARNESS_GUARD_IDS: [&str; 2] =
        ["V5.TX.ADMISSION.AUTO_SIGN.1", "V5.HARNESS.NO_AUTO_SIGN.1"];

    const RUNNER_GAP_TX_IDS: [&str; 1] = ["V5.TX.ADMISSION.NONCE_RACE.1"];

    const IDS: [&str; 13] = [
        "V5.TX.ADMISSION.ONLYINSERT.1",
        "V5.TX.ADMISSION.BAD_SIG.1",
        "V5.TX.ADMISSION.AUTO_SIGN.1",
        "V5.TX.ADMISSION.RAW_REPLAY.1",
        "V5.TX.ADMISSION.MALLEABLE_SIG.1",
        "V5.TX.ADMISSION.FEE_ORDER.1",
        "V5.TX.ADMISSION.GAS_BOUNDARY.1",
        "V5.TX.ADMISSION.TIME_BOUNDARY.1",
        "V5.HARNESS.BLOCK_ORDER.1",
        "V5.HARNESS.STORAGE_ASSERT.1",
        "V5.HARNESS.CUSTOM_ASSERT.1",
        "V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1",
        "V5.HARNESS.NO_AUTO_SIGN.1",
    ];

    fn visit_steps(steps: &[TestStep], out: &mut Vec<TestStep>) {
        for step in steps {
            out.push(step.clone());
            if let TestStep::ExpectStepFailure { step, .. } = step {
                visit_steps(std::slice::from_ref(step.as_ref()), out);
            }
        }
    }

    fn all_steps(test: &dyn TestCase) -> Vec<TestStep> {
        let roots = test.steps();
        let mut out = Vec::new();
        visit_steps(&roots, &mut out);
        out
    }

    fn addr_for_password(password: &str) -> String {
        addr(password)
    }

    #[test]
    fn registers_executable_v5_tx_guard_ids() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in IDS {
            assert!(registry.get(id).is_some(), "missing test id {}", id);
        }
        assert_eq!(registry.count(), IDS.len());
    }

    #[test]
    fn accounts_for_every_v5_tx_admission_plan_item() {
        let all = TX_ADMISSION_ITEMS.into_iter().collect::<BTreeSet<_>>();
        let classified = FULLNODE_EXECUTABLE_IDS
            .into_iter()
            .chain(["V5.TX.ADMISSION.AUTO_SIGN.1"])
            .chain(RUNNER_GAP_TX_IDS)
            .collect::<BTreeSet<_>>();

        assert_eq!(classified, all);
    }

    #[test]
    fn signer_negative_cases_avoid_runner_genesis_auto_sign_path() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in SIGNER_NEGATIVE_IDS {
            let test = registry.get(id).expect("registered executable signer test");
            let steps = all_steps(test);
            let user_a_submit = steps
                .iter()
                .find(|step| {
                    matches!(
                        step,
                        TestStep::SubmitTransaction { password, .. }
                            if password != GENESIS_PASSWORD
                    )
                })
                .expect("test must include a non-genesis submit");

            let TestStep::SubmitTransaction {
                password, actions, ..
            } = user_a_submit
            else {
                panic!("expected SubmitTransaction");
            };
            let signer_addr = addr_for_password(password);

            assert!(
                actions.iter().any(|a| {
                    let from = a.params.get("from").and_then(|v| v.as_str());
                    from.is_some()
                        && from != Some(signer_addr.as_str())
                        && from != Some(GENESIS_ADDR)
                }),
                "{id} must exercise a missing non-genesis action signer"
            );
            assert!(
                actions
                    .iter()
                    .all(|a| a.params.get("from").and_then(|v| v.as_str()) != Some(GENESIS_ADDR)),
                "{id} must not rely on the runner's genesis auto-sign path"
            );
        }
    }

    #[test]
    fn harness_auto_sign_guards_explicitly_target_genesis_auto_signing() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        for id in HARNESS_GUARD_IDS {
            let test = registry.get(id).expect("registered harness guard");
            let meta = test.metadata();
            assert!(meta.description.contains("HARNESS_GUARD"));

            let steps = all_steps(test);
            let uses_genesis_from = steps.iter().any(|step| match step {
                TestStep::SubmitTransaction {
                    password, actions, ..
                } => {
                    password != GENESIS_PASSWORD
                        && actions.iter().any(|a| {
                            a.params.get("from").and_then(|v| v.as_str()) == Some(GENESIS_ADDR)
                        })
                }
                _ => false,
            });
            assert!(
                uses_genesis_from,
                "{id} must exercise genesis missing signer"
            );
        }
    }

    #[test]
    fn custom_assert_guard_uses_whitelisted_predicates() {
        let mut registry = TestRegistry::new();
        register(&mut registry);

        let test = registry
            .get("V5.HARNESS.CUSTOM_ASSERT.1")
            .expect("registered custom assertion guard");
        let steps = all_steps(test);
        let custom_codes = steps
            .iter()
            .filter_map(|step| match step {
                TestStep::Verify {
                    assertion: Assertion::Custom { code },
                    ..
                } => Some(code.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();

        assert!(
            custom_codes.len() >= 3,
            "custom guard must exercise multiple custom predicate kinds"
        );
        assert!(
            custom_codes
                .iter()
                .all(|code| code.starts_with("assert:") || code.starts_with('{'))
        );
        assert!(custom_codes.iter().any(|code| code == &"assert:tx_success"));
        assert!(
            custom_codes
                .iter()
                .any(|code| code.contains("\"kind\":\"storage_equals\""))
        );
        assert!(
            custom_codes
                .iter()
                .any(|code| code == &"assert:return_equals:custom_value")
        );

        // Structure split (IMPC-S1): the runner implementation now spans
        // testing/runner.rs plus the testing/runner/ part modules; the guard
        // reads the whole implementation so its source-text assertions keep
        // guarding the same surface.
        let runner = concat!(
            include_str!("../../testing/runner.rs"),
            include_str!("../../testing/runner/actions.rs"),
            include_str!("../../testing/runner/assertions.rs"),
            include_str!("../../testing/runner/chain.rs"),
            include_str!("../../testing/runner/compile.rs"),
            include_str!("../../testing/runner/deploy.rs"),
            include_str!("../../testing/runner/execute.rs"),
            include_str!("../../testing/runner/gas.rs"),
            include_str!("../../testing/runner/query.rs"),
            include_str!("../../testing/runner/sandbox_parse.rs"),
            include_str!("../../testing/runner/scenarios.rs"),
            include_str!("../../testing/runner/session.rs"),
            include_str!("../../testing/runner/tex.rs"),
            include_str!("../../testing/runner/values.rs"),
        );
        assert!(runner.contains("fn verify_custom_assertion"));
        assert!(runner.contains("fn verify_custom_assertion_json"));
        assert!(runner.contains("Custom assertion must use a whitelisted"));
        assert!(
            !custom_codes
                .iter()
                .any(|code| code.contains("RUNNER_API_REQUIRED"))
        );
    }

    #[test]
    fn runner_limitations_are_tracked_in_report() {
        // Structure split (IMPC-S1): same as above — the guard now reads the
        // whole runner implementation across runner.rs + runner/ parts.
        let runner = concat!(
            include_str!("../../testing/runner.rs"),
            include_str!("../../testing/runner/actions.rs"),
            include_str!("../../testing/runner/assertions.rs"),
            include_str!("../../testing/runner/chain.rs"),
            include_str!("../../testing/runner/compile.rs"),
            include_str!("../../testing/runner/deploy.rs"),
            include_str!("../../testing/runner/execute.rs"),
            include_str!("../../testing/runner/gas.rs"),
            include_str!("../../testing/runner/query.rs"),
            include_str!("../../testing/runner/sandbox_parse.rs"),
            include_str!("../../testing/runner/scenarios.rs"),
            include_str!("../../testing/runner/session.rs"),
            include_str!("../../testing/runner/tex.rs"),
            include_str!("../../testing/runner/values.rs"),
        );
        let types = include_str!("../../testing/types.rs");
        let report = include_str!("REPORT.md");

        assert!(runner.contains("only_insert_txpool=true"));
        assert!(types.contains("SubmitTransactionMode"));
        assert!(types.contains("SubmitLastRawTransaction"));
        assert!(types.contains("MutateLastRawTransaction"));
        assert!(types.contains("BuildTransactionRawGas"));
        assert!(runner.contains("fn verify_custom_assertion"));
        assert!(runner.contains("let normalized_gas = if gas_max == 0"));
        assert!(runner.contains("preserve_zero_gas"));
        assert!(runner.contains("DEFAULT_GAS_MAX"));
        assert!(runner.contains("StdTransaction::new_by(3, addr, fee"));
        assert!(runner.contains("MAIN_ACCOUNT_PASSWORD"));
        assert!(!runner.contains("Signing failed for auto extra signer"));
        assert!(!runner.contains(GENESIS_ADDR));
        for id in TX_ADMISSION_ITEMS.into_iter().chain(HARNESS_GUARD_IDS) {
            assert!(report.contains(id), "REPORT.md must mention {id}");
        }
    }
}
