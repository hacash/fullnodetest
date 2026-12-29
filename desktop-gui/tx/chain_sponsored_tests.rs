use super::DEVKIT_TEST_GENESIS_HASH;
use devchain::configured::{DevConfig, open_chain};
use engine::memstore::MemStorage;
use field::{Decode, Fixed16, Timestamp};

/// §8.4 three-account execution fixture (S 10 / F 1 / R 0 → S 8.75 /
/// F 0.999 / R 1.25): the exact wallet-built and wallet-signed sponsored
/// bytes execute through a real devkit block submission and the canonical
/// balances match. Marks the pending T09/T10 real-chain fixture pattern at
/// the in-process level.
#[test]
fn devkit_executes_the_sponsored_three_account_example() {
    use base::corestate::hac_add;
    use base::types::{BlockBuilder, BlockHeader};
    use engine::EngineConfig as _;

    // Wallet build path: both roles sign the canonical §6.3 bytes.
    let unsigned = sponsored_unsigned();
    let tx =
        decode_transaction(&unsigned, sdk::mainnet_address_policy().context()).expect("decodes");
    let signed = sign_transaction(
        &tx,
        &[&account(F), &account(S)],
        sdk::mainnet_address_policy().context(),
    )
    .expect("signs F then S");
    signed
        .verify_signature(&sdk::mainnet_address_policy())
        .expect("complete before submit");
    let bytes = sdk::txbuild::encode_transaction(&signed);

    // Devkit assembly with genesis funding rows for S (10 HAC) and F
    // (1 HAC); R needs none. State rows only: the frozen genesis identity
    // is untouched.
    let mut config = DevConfig::new(sdk::mainnet_address_policy()).expect("devkit assembly");
    config
        .preset(|rows| {
            hac_add(rows, &addr(S), &Amount::from("10").expect("s funding"))?;
            hac_add(rows, &addr(F), &Amount::from("1").expect("f funding"))
        })
        .expect("fund S and F");
    let genesis = config.genesis().expect("genesis");
    assert_eq!(
        genesis.hash().as_array(),
        &DEVKIT_TEST_GENESIS_HASH,
        "funded fixture keeps the pristine genesis identity"
    );
    let mut chain = open_chain(config, MemStorage::new()).expect("devkit chain opens");

    // Independent chain codec decodes the wallet bytes.
    let (chain_tx, used) = <devchain::Transaction as Decode<_>>::decode(
        &bytes,
        sdk::mainnet_address_policy().context(),
    )
    .expect("chain decodes");
    assert_eq!(used, bytes.len(), "no trailing bytes");
    let tx_id = chain_tx.id();

    // One block at a truthful fixed block time ( genesis clock advances +1s
    // per block; see profile_vectors::devkit_engine_executes_the_golden_
    // signed_bytes for the rationale).
    let block_time = NOW + 1;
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
    block
        .push_transaction(
            devchain::TxRef::from_transaction(chain_tx, sdk::mainnet_address_policy().context())
                .unwrap(),
        )
        .expect("sponsored tx fits");
    block.update_mrklroot();
    let network_block = chain.codec().seal_block(block.build()).expect("seal");
    let outcome = chain
        .submit_network_block(&network_block, block_time)
        .expect("block submits");
    assert!(
        matches!(outcome, chain::SubmitOutcome::Connected(_)),
        "sponsored block connects"
    );
    let canonical = chain.reader().block(None).unwrap().unwrap();
    assert!(canonical.block().txs.iter().any(|tx| tx.id() == tx_id));
    // §8.4 balances at the new head, in exact zhu.
    let reader = chain.reader();
    let (s_bal, f_bal, r_bal) = reader
        .with_head_state(|_, state| {
            let core = base::corestate::CoreStateRead::wrap(state);
            Ok((
                core.balance_hac(&addr(S))?,
                core.balance_hac(&addr(F))?,
                core.balance_hac(&addr(R))?,
            ))
        })
        .expect("head state read")
        .result;
    assert_eq!(
        s_bal.to_zhu_u128_exact().expect("exact"),
        875_000_000,
        "S == 8.75 HAC (10 - 1.25)"
    );
    assert_eq!(
        f_bal.to_zhu_u128_exact().expect("exact"),
        99_900_000,
        "F == 0.999 HAC (1 - 0.001)"
    );
    assert_eq!(
        r_bal.to_zhu_u128_exact().expect("exact"),
        125_000_000,
        "R == 1.25 HAC"
    );
    assert_eq!(super::format_hac(&s_bal), "8.75");
    assert_eq!(super::format_hac(&f_bal), "0.999");
    assert_eq!(super::format_hac(&r_bal), "1.25");
}
