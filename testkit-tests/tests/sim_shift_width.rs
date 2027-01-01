//! The count is u16. Only the left operand determines the result width
//! and the first invalid shift count.
#[path = "support/sealed.rs"]
mod sealed;

use base::CoreStateRead;
use field::{Address, Amount};
use fullnodetest::{
    minter::{self, mainnet::TxRef},
    wire,
};
use sys::Account;
use vmwire::rt::Bytecode::*;

fn probe(signer: &Account, time: u64, mut code: Vec<u8>, expected: u16) -> TxRef {
    // Assert the numeric result inside the signed transaction.
    code.push(PU16 as u8);
    code.extend(expected.to_be_bytes());
    code.extend([EQ as u8, AST as u8, P0 as u8, RET as u8]);
    let policy = hacash_params::address_policy();
    let mut tx = wire::Builder::standard_by(
        3,
        Address::from(*signer.address()),
        Amount::zhu(10_000),
        time,
    )
    .unwrap();
    tx.set_gas_max(64).unwrap();
    tx.push_action(wire::typed(wire::main_call(code).unwrap()))
        .unwrap();
    tx.fill_sign_account(signer, &policy).unwrap();
    tx.finalize(policy.context()).unwrap()
}

#[test]
fn wider_count_does_not_widen_a_shift() {
    let signer = Account::create_by_password("mixed width shifts").unwrap();
    let miner = Address::from(*signer.address());
    let (node, pool) = minter::open_unseeded_node(miner).unwrap();
    minter::mine(&node, &pool, miner).unwrap();
    let head = node.reader().head().unwrap();
    let time = wire::curtimes();
    let left = vec![PU8 as u8, 128, PU16 as u8, 0, 1, BSHL as u8];
    let right = |n| vec![PU8 as u8, 128, PU16 as u8, 0, n, BSHR as u8];
    let rejected = [
        (probe(&signer, time, left.clone(), 256), "ThrowAbort(652)"),
        (
            probe(&signer, time, right(8), 0),
            "shift amount 8 overflows width 8",
        ),
    ];
    for (bad, label) in &rejected {
        let reason = sealed::submit(&node, miner, 1, std::slice::from_ref(bad)).unwrap_err();
        assert!(reason.contains(label), "{reason}");
        assert_eq!(node.reader().head().unwrap(), head);
    }
    let good = [
        probe(&signer, time, left, 0),
        probe(&signer, time, right(7), 1),
    ];
    sealed::submit(&node, miner, 1, &good).unwrap();
    node.reader()
        .read_canonical(|head, state| {
            assert_eq!(head.tip().height, 2);
            let state = CoreStateRead::wrap(state);
            for (bad, _) in rejected {
                assert!(state.tx_exist(&bad.id())?.is_none());
            }
            for tx in good {
                assert_eq!(state.tx_exist(&tx.id())?.unwrap().uint(), 2);
            }
            Ok(())
        })
        .unwrap();
}
