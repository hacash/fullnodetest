//! Diamond mint height rules on the next architecture's TestChain.
//!
//! TestChain seals a real block header, so the diamond height gate is active.
//! Its unseeded genesis lets the pinned #1 proof test the height gate directly.

#[path = "support/sealed.rs"]
mod sealed;
use base::CoreStateRead;
use field::{Address, Amount, DiamondName, DiamondNumber, Fixed8, Hash};
use fullnodetest::{minter, wire};
use protocol::mainnet::hacd::HacdMint;
use protocol::mainnet::state::MintStateRead;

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

    for _ in 0..3 {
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
    // Pending pool trials cannot enforce the slot. The actual sealed block can.
    let head = node.reader().head().unwrap();
    let error = sealed::submit(&node, caller_addr, 1, std::slice::from_ref(&tx)).unwrap_err();
    assert!(error.contains("divisible by 5"), "{error}");
    assert_eq!(node.reader().head().unwrap(), head);
    node.reader()
        .read_canonical(|_, state| {
            let core = CoreStateRead::wrap(state);
            assert!(core.latest_diamond()?.is_none());
            assert!(core.tx_exist(&tx.id())?.is_none());
            assert!(core.diamond_name(&DiamondNumber::from(1))?.is_none());
            Ok(())
        })
        .unwrap();
    minter::mine(&node, &txs, caller_addr).unwrap();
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
            let core = CoreStateRead::wrap(state);
            assert_eq!(core.latest_diamond()?.unwrap(), smelt);
            assert_eq!(core.tx_exist(&tx.id())?.unwrap().uint(), 5);
            assert_eq!(core.diamond_name(&smelt.number)?, Some(smelt.diamond));
            assert_eq!(core.diamond(&smelt.diamond)?.unwrap().address, caller_addr);
            assert_eq!(smelt.miner_address, caller_addr);
            assert_eq!(smelt.bid_fee, Amount::from("1:244").unwrap());
            assert_eq!(core.balance(&caller_addr)?.unwrap().diamond.uint(), 1);
            assert_eq!(
                core.diamond_owned(&caller_addr)?.unwrap().readable(),
                "TMHTIX"
            );
            assert_eq!(
                MintStateRead::wrap(state)
                    .get_mint_total()?
                    .minted_diamond
                    .uint(),
                1
            );
            Ok(())
        })
        .unwrap();
    // A separately signed MainCall must see the committed name and serial.
    let policy = test_address_policy();
    let code = vm::lang::lang_to_ircode(
        r#"
assert hacd_owner_addrs(0x01 ++ "TMHTIX") == tx_main_addr()
assert hacd_number_batch(0x01 ++ "TMHTIX") == 0x0000000000000001
return 0
"#,
        &policy,
    )
    .unwrap();
    let check = wire::main_call(vm::ir::convert_ir_to_bytecode(&code).unwrap()).unwrap();
    let mut verify =
        wire::Builder::standard_by(3, caller_addr, Amount::zhu(10000), wire::curtimes()).unwrap();
    verify.set_gas_max(128).unwrap();
    verify.push_action(wire::typed(check)).unwrap();
    verify.fill_sign_account(&caller, &policy).unwrap();
    let verify = verify.finalize(policy.context()).unwrap();
    sealed::submit(&node, caller_addr, 1, std::slice::from_ref(&verify)).unwrap();
    node.reader()
        .read_canonical(|head, state| {
            assert_eq!(head.tip().height, 6);
            assert_eq!(
                CoreStateRead::wrap(state)
                    .tx_exist(&verify.id())?
                    .unwrap()
                    .uint(),
                6
            );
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
