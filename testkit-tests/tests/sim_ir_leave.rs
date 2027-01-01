//! Sign the serialized IR itself so the node must lower the value-carrying
//! IRLEAVE during admission and execution.
#[path = "support/sealed.rs"]
mod sealed;

use base::CoreStateRead;
use field::{Address, Amount, Uint1};
use fullnodetest::{
    minter::{self, mainnet::TxRef},
    wire,
};
use sys::Account;
use vmwire::rt::Bytecode::*;

fn probe(signer: &Account, time: u64, expected: u8) -> TxRef {
    // assert 1 + { while 1 { if 1 { leave 2, 42 } else { break } }; 9 } == expected
    // return 0
    #[rustfmt::skip]
    let ir = vec![
        AST as u8, EQ as u8, ADD as u8, P1 as u8,
        IRBLOCKR as u8, 0, 2,
            IRWHILE as u8, P1 as u8, IRBLOCK as u8, 0, 1,
                IRIF as u8, P1 as u8, IRBLOCK as u8, 0, 1,
                    IRLEAVE as u8, 2, PU8 as u8, 42,
                IRBREAK as u8,
            PU8 as u8, 9,
        PU8 as u8, expected,
        RET as u8, P0 as u8,
    ];
    let mut action = wire::main_call(ir).unwrap();
    action.codeconf = Uint1::from(vm::CodeConf::from_type(vm::CodeType::IRNode).raw());
    let policy = hacash_params::address_policy();
    let mut tx = wire::Builder::standard_by(
        3,
        Address::from(*signer.address()),
        Amount::zhu(10_000),
        time,
    )
    .unwrap();
    tx.set_gas_max(64).unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(signer, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn irleave_carries_value_across_loop_and_preserves_left_operand() {
    let signer = Account::create_by_password("IR leave signer").unwrap();
    let miner = Address::from(*signer.address());
    let (node, pool) = minter::open_unseeded_node(miner).unwrap();
    minter::mine(&node, &pool, miner).unwrap();
    let head = node.reader().head().unwrap();
    let time = wire::curtimes();
    // 10 would mean falling through to 9. 42 would lose the caller's 1.
    let rejected = [10, 42].map(|expected| probe(&signer, time, expected));
    for bad in &rejected {
        let reason = sealed::submit(&node, miner, 1, std::slice::from_ref(bad)).unwrap_err();
        assert!(reason.contains("ThrowAbort(652)"), "{reason}");
        assert_eq!(node.reader().head().unwrap(), head);
    }
    let tx = probe(&signer, time, 43);
    pool.submit_transaction(&tx, minter::SubmissionMode::LocalOnly, time)
        .unwrap();
    minter::mine(&node, &pool, miner).unwrap();
    node.reader()
        .read_canonical(|head, state| {
            assert_eq!(head.tip().height, 2);
            let state = CoreStateRead::wrap(state);
            assert_eq!(state.tx_exist(&tx.id())?.unwrap().uint(), 2);
            for bad in &rejected {
                assert!(state.tx_exist(&bad.id())?.is_none());
            }
            Ok(())
        })
        .unwrap();
}
