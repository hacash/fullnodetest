//! A rejected signed transaction still consumes one devchain block height.

use base::types::{Transaction, TxBuilder};
use devchain::sim::simchain::{SIM_CALLER_NAME, SimChain, SimProfile};
use devchain::{ChainAction, DevPrelude};
use field::{AddrOrPtr, Address, Amount};
use protocol::TransferHacTo;

fn chain() -> SimChain {
    SimChain::new(SimProfile::new(
        devchain::param_table(),
        [72, 56, 99],
        hvm_address::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    ))
    .unwrap()
}

fn failing_transfer(from: Address) -> devchain::StandardTx {
    let mut builder =
        TxBuilder::<ChainAction, DevPrelude>::standard(1, from, Amount::from("1:244").unwrap())
            .unwrap();
    builder
        .push_action(ChainAction::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(Address::from([1u8; Address::SIZE])),
            Amount::from("1:0").unwrap(),
        )))
        .unwrap();
    let Transaction::Standard(tx) = builder.build() else {
        unreachable!()
    };
    tx
}

#[test]
fn failed_transaction_still_consumes_height() {
    let mut chain = chain();
    let caller = chain.account(SIM_CALLER_NAME).unwrap().clone();
    let caller_addr = Address::from(*caller.address());
    assert_eq!(chain.height(), 0);

    let receipt = chain.execute_signed(failing_transfer(caller_addr), &caller, &[]);
    assert!(!receipt.success);
    assert!(receipt.error.is_some());
    assert_eq!(receipt.height, 1);
    assert_eq!(chain.height(), 1);

    chain.advance(1, None).unwrap();
    assert_eq!(chain.height(), 2);
    let second = chain.execute_signed(failing_transfer(caller_addr), &caller, &[]);
    assert!(!second.success);
    assert_eq!(second.height, 3);
    assert_eq!(chain.height(), 3);
}
