//! A candidate can bypass pool preflight. Check the return status again
//! during block execution, including the sibling after a rejected block.
#[path = "support/sealed.rs"]
mod sealed;

use base::CoreStateRead;
use field::{Address, Amount};
use fullnodetest::{
    minter::{
        self,
        mainnet::{AstSelect, TxRef},
    },
    wire,
};
use sys::Account;
use vmwire::rt::Bytecode::{self, *};

fn optional_call(signer: &Account, status: Bytecode, time: u64) -> TxRef {
    let policy = hacash_params::address_policy();
    let call = wire::main_call(vec![status as u8, RET as u8]).unwrap();
    let select = AstSelect::new(0, 1, vec![wire::typed(call)]).unwrap();
    let mut tx = wire::Builder::standard_by(
        3,
        Address::from(*signer.address()),
        Amount::zhu(10_000),
        time,
    )
    .unwrap();
    tx.set_gas_max(64).unwrap();
    tx.push_action(wire::typed(select)).unwrap();
    tx.fill_sign_account(signer, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn optional_selection_catches_true_but_not_integer_one() {
    let signer = Account::create_by_password("optional main status").unwrap();
    let miner = Address::from(*signer.address());
    let (node, pool) = minter::open_unseeded_node(miner).unwrap();
    minter::mine(&node, &pool, miner).unwrap();
    let head = node.reader().head().unwrap();
    let time = wire::curtimes();
    let bad = optional_call(&signer, P1, time);
    let reason = sealed::submit(&node, miner, 1, std::slice::from_ref(&bad)).unwrap_err();
    assert!(reason.contains("main call return error code 1"), "{reason}");
    assert_eq!(node.reader().head().unwrap(), head);

    // The same selection bounds permit a caught Revert or a successful call.
    let good = [PTRUE, PFALSE, P0].map(|s| optional_call(&signer, s, time));
    sealed::submit(&node, miner, 1, &good).unwrap();
    node.reader()
        .read_canonical(|head, state| {
            assert_eq!(head.tip().height, 2);
            let state = CoreStateRead::wrap(state);
            assert!(state.tx_exist(&bad.id())?.is_none());
            for tx in good {
                assert_eq!(state.tx_exist(&tx.id())?.unwrap().uint(), 2);
            }
            Ok(())
        })
        .unwrap();
}
