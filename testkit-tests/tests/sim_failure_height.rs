//! Decision C-10: a failed transaction still consumes one block height in
//! the simulation. `SimChain::execute_tx` increments `self.height` before
//! execution and never restores it on error, so a failing step occupies a
//! block exactly like a succeeding one — the next transaction (or the
//! fixture's next height assertion) lands at `+2`. This pins the intended
//! semantics; height advance is not conditional on transaction success.

use std::sync::Arc;

use field::{Address, Amount};
use protocol::action_std::TransferHacTo;
use protocol::tx_std::StdTransaction;
use sys::Account;
use testkit::sim::simchain::SimChain;

/// Type-2 transfer of 1 HAC from an account with no funds: the execution
/// must fail (insufficient balance) while the height still advances.
fn failing_transfer_tx(from: &Address) -> StdTransaction {
    let mut tx = StdTransaction::new_by(
        hacash_params::TX_TYPE_2,
        *from,
        Amount::from("1:244").unwrap(),
        0, // timestamp is stamped by `execute_signed`
    );
    tx.push_action_in(Arc::new(TransferHacTo::new(
        Address::from([1u8; 21]),
        Amount::from("1:0").unwrap(),
    )));
    tx
}

#[test]
fn failed_transaction_still_consumes_height() {
    let mut chain = SimChain::new().unwrap();
    let caller = Account::create_by("fitshc-caller").unwrap();
    let caller_addr = Address::from(*caller.address());

    assert_eq!(chain.height(), 0, "fresh sim chain starts at height 0");

    let receipt = chain.execute_signed(failing_transfer_tx(&caller_addr), &caller, &[]);
    assert!(!receipt.success, "zero-balance transfer must fail");
    assert!(
        receipt.error.is_some(),
        "failed transfer must carry the error text"
    );
    // Decision C-10: the failing transaction occupied block 1.
    assert_eq!(receipt.height, 1, "failed tx receipt height is +1");
    assert_eq!(
        chain.height(),
        1,
        "chain height stays incremented after a failed tx"
    );

    // The next block lands at +2: the failed height is not reused.
    chain.advance(1, None).unwrap();
    assert_eq!(chain.height(), 2, "next block follows the consumed height");

    // A second failing tx also advances: heights 3 then 4.
    let receipt2 = chain.execute_signed(failing_transfer_tx(&caller_addr), &caller, &[]);
    assert!(!receipt2.success);
    assert_eq!(receipt2.height, 3);
    assert_eq!(chain.height(), 3);
}
