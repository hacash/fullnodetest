//! Diamond mint height rules on the next architecture's TestChain.
//!
//! TestChain seals a real block header, so the diamond height gate is active.
//! Its unseeded genesis lets the pinned #1 proof test the height gate directly.

use base::CoreStateRead;
use field::{Address, Amount, DiamondName, DiamondNumber, Fixed8, Hash};
use fullnodetest::{minter, wire};
use protocol::mainnet::hacd::HacdMint;

/// Offline-mined constants for diamond #1 and the original sim caller.
const MINT_PREV_HASH: [u8; 32] = [
    0x00, 0x00, 0x00, 0x00, 0xAC, 0xD7, 0x5B, 0x6D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[test]
fn diamond_mint_succeeds_at_consensus_height_five() {
    let caller = sys::Account::create_by("fitshc-caller").unwrap();
    let caller_addr = Address::from(*caller.address());
    let (node, txs) = minter::open_unseeded_node(caller_addr).unwrap();

    for _ in 0..4 {
        minter::mine(&node, &txs, caller_addr).unwrap();
    }

    let mut mint = HacdMint::with(
        DiamondName::from_readable("TMHTIX").unwrap(),
        DiamondNumber::from(1),
    );
    mint.d.prev_hash = Hash::from(MINT_PREV_HASH);
    mint.d.nonce = Fixed8::from([0; 8]);
    mint.d.address = caller_addr;
    let mut builder = wire::Builder::standard_by(
        2,
        caller_addr,
        Amount::from("1:244").unwrap(),
        wire::curtimes(),
    )
    .unwrap();
    builder
        .push_action(minter::mainnet::MainnetAction::HacdMint(mint))
        .unwrap();
    builder
        .fill_sign_account(&caller, &test_address_policy())
        .unwrap();
    let tx = builder.finalize(test_address_policy().context()).unwrap();
    txs.submit_transaction(&tx, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, caller_addr).unwrap();

    assert_eq!(node.reader().head().unwrap().height, 5);
    node.reader()
        .read_canonical(|_, state| {
            let smelt = CoreStateRead::wrap(state)
                .diamond_smelt(&DiamondName::from_readable("TMHTIX").unwrap())?
                .expect("mint writes the diamond smelt");
            assert_eq!(smelt.number, DiamondNumber::from(1));
            assert_eq!(smelt.born_height.uint(), 5);
            Ok(())
        })
        .unwrap();
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
