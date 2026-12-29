use super::DEVKIT_TEST_GENESIS_HASH;
use base::types::{BlockBuilder, BlockHeader};
use devchain::configured::{DevConfig, open_chain};
use engine::memstore::MemStorage;
use field::{Decode, Fixed16, Hash, Timestamp};

/// Canonical example opening balance of S (§3.2): 10 HAC. NOTE:
/// `Amount::mei(v)` is HAC-denominated (10 = 10 HAC); zhu counts below are
/// exact zhu (10^-8 HAC) for arithmetic assertions only.
const S_FUNDING: &str = "10";
/// Expected post-execution balance of S: 8.749 HAC (874_900_000 zhu).
const S_EXPECTED_FIN: &str = "8749:245";
const S_EXPECTED_ZHU: u128 = 874_900_000;
/// Expected post-execution balance of R: 1.25 HAC (125_000_000 zhu).
const R_EXPECTED_FIN: &str = "125:246";

// --- identity derivation --------------------------------------------------------

/// The frozen devkit identity is re-derived from the canonical assembly on
/// every run: two fresh `DevConfig` assemblies must agree with each other
/// and with the frozen constant (§3.1: identity comes from the real
/// assembly, never learned from traffic).
#[test]
fn devkit_identity_is_frozen() {
    use engine::EngineConfig as _;
    // Chain id: the constant equals both the crate constant and the live
    // assembly's configured id.
    assert_eq!(devchain::DEV_CHAIN_ID, DEVKIT_TEST_CHAIN_ID);
    assert_eq!(devchain::DEV_CHAIN_ID, 56_832);
    let config_a = DevConfig::new(sdk::mainnet_address_policy()).expect("assembly a");
    let config_b = DevConfig::new(sdk::mainnet_address_policy()).expect("assembly b");
    assert_eq!(config_a.chain_id(), DEVKIT_TEST_CHAIN_ID);

    let genesis_a = config_a.genesis().expect("genesis a").hash();
    let genesis_b = config_b.genesis().expect("genesis b").hash();
    assert_eq!(genesis_a, genesis_b, "assembly is deterministic");
    assert_eq!(
        genesis_a.as_array(),
        &DEVKIT_TEST_GENESIS_HASH,
        "frozen genesis hash matches the live assembly"
    );
}

// --- in-process execution fixture ------------------------------------------------

/// T01 core evidence (§4.1 item 1): the exact bytes the wallet policy built
/// and signed are decoded by the independent chain codec, executed in a
/// real block through the devkit chain's standard submission path, and the
/// canonical balances match the §3.2 arithmetic (S 8.749, R 1.25).
///
/// Block-time note: the devkit genesis block carries timestamp 0 and the
/// engine's trial clock only advances +1s per block, so reaching the fixed
/// golden timestamp by mining alone is not possible (1.7e9 blocks). The
/// fixture therefore assembles ONE block with a truthful fixed block time
/// (`GOLDEN_NOW + 1 > tx timestamp`) and submits it through the standard
/// `submit_network_block_with_receipts` path — full protocol prechecks and
/// receipts included; nothing is force-committed. The wallet-side future
/// gate (`tx_time_is_future`) is the production control for this situation
/// on a live chain.
#[test]
fn devkit_engine_executes_the_golden_signed_bytes() {
    use base::corestate::CoreStateRead;
    use base::corestate::hac_add;
    use chain::SubmitOutcome;
    use engine::EngineConfig as _;

    let s = golden_account(11);
    let r = golden_account(12);
    let s_addr = Address::from(*s.address());
    let r_addr = Address::from(*r.address());

    // Assemble the canonical devkit chain with a genesis funding row for S
    // (10 HAC). R needs no row: an absent composite record reads as a zero
    // balance (hac_add rejects zero amounts). Fixture rows are STATE rows:
    // the genesis BLOCK (and therefore the frozen hash) is untouched.
    let mut config = DevConfig::new(sdk::mainnet_address_policy()).expect("devkit assembly");
    config
        .preset(|rows| hac_add(rows, &s_addr, &Amount::from(S_FUNDING).expect("funding")))
        .expect("fund S");
    let genesis = config.genesis().expect("genesis");
    assert_eq!(
        genesis.hash().as_array(),
        &DEVKIT_TEST_GENESIS_HASH,
        "funded fixture keeps the pristine genesis identity"
    );
    let mut chain = open_chain(config, MemStorage::new()).expect("devkit chain opens");
    assert_eq!(
        chain
            .reader()
            .block(None)
            .expect("head read")
            .expect("genesis head")
            .hash()
            .as_array(),
        &DEVKIT_TEST_GENESIS_HASH,
        "engine head equals the frozen genesis"
    );

    // Independent codec: the CHAIN decodes the wallet bytes (not the SDK
    // decoder that produced them).
    let golden = golden_signed_bytes();
    let (tx, used) = <devchain::Transaction as Decode<_>>::decode(
        &golden,
        sdk::mainnet_address_policy().context(),
    )
    .expect("chain decodes");
    assert_eq!(used, golden.len(), "no trailing bytes");
    let tx_id = tx.id();
    let txref =
        devchain::TxRef::from_transaction(tx, sdk::mainnet_address_policy().context()).unwrap();

    // One block at a fixed, truthful block time carrying prelude + golden tx.
    let block_time = GOLDEN_NOW + 1;
    let parent = chain
        .reader()
        .block(None)
        .expect("head read")
        .expect("genesis head");
    let mut header = BlockHeader::default();
    header.height = parent.block().header.height + 1;
    header.timestamp = Timestamp::from(block_time);
    header.prev_hash = parent.hash();
    header.difficulty = 1;
    let mut block = BlockBuilder::new(header);
    let prelude = devchain::Prelude::new(
        devchain::dev_producer(&sdk::mainnet_address_policy()),
        Amount::zero(),
        Fixed16::DEFAULT,
        Hash::DEFAULT,
    );
    block
        .push_transaction(
            devchain::TxRef::from_transaction(
                devchain::Transaction::Prelude(prelude),
                sdk::mainnet_address_policy().context(),
            )
            .unwrap(),
        )
        .expect("prelude fits");
    block.push_transaction(txref).expect("golden tx fits");
    block.update_mrklroot();
    let network_block = chain.codec().seal_block(block.build()).expect("seal");
    let outcome = chain
        .submit_network_block(&network_block, block_time)
        .expect("block submits");
    assert!(
        matches!(outcome, SubmitOutcome::Connected(_)),
        "golden block connects"
    );
    let canonical = chain.reader().block(None).unwrap().unwrap();
    assert!(canonical.block().txs.iter().any(|tx| tx.id() == tx_id));
    // §3.2 canonical example balances at the new head, in exact zhu and in
    // the wire's own finite-decimal form.
    let reader = chain.reader();
    let (s_bal, r_bal) = reader
        .with_head_state(|_, state| {
            let core = CoreStateRead::wrap(state);
            Ok((core.balance_hac(&s_addr)?, core.balance_hac(&r_addr)?))
        })
        .expect("head state read")
        .result;
    assert_eq!(
        s_bal.to_zhu_u128_exact().expect("exact zhu"),
        S_EXPECTED_ZHU,
        "S == 8.749 HAC (10 - 1.25 - 0.001)"
    );
    assert_eq!(s_bal.to_fin_string(), S_EXPECTED_FIN);
    assert_eq!(
        r_bal.to_zhu_u128_exact().expect("exact zhu"),
        R_EXPECTED_ZHU,
        "R == 1.25 HAC"
    );
    assert_eq!(r_bal.to_fin_string(), R_EXPECTED_FIN);
}
